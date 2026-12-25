use super::permission_click;
use crate::code::chat_lifecycle::{delete_code_chat_and_workspace, open_code_chat};
use crate::code::review::{row_checks_label, row_pull_word};
use crate::code::{ask_label, start_code_poll, status_label, CodeDecision, CodeScreen};
use crate::icons::Icon;
use crate::state::{relative_time_secs, use_app_ctx, AppCtx, ConnState};
use crate::views::{ConfirmDelete, SwipeDelete};
use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use opencode_client::{ChatMeta, CodePermission, PullRequest};

#[component]
pub fn CodeChatListView() -> Element {
    let ctx = use_app_ctx();
    let chats = (ctx.code.chats)();
    let loading = (ctx.code.chats_loading)();
    let conn = (ctx.code.conn)();
    let mut confirm_delete = use_signal(|| None::<String>);

    // First visit: connect with saved settings and start the list poll.
    use_hook(|| {
        if ctx.code.client.peek().is_none()
            && !ctx.settings.peek().code_server_url.trim().is_empty()
        {
            spawn_forever(async move {
                if crate::code::connect_code(&ctx).await {
                    start_code_poll(&ctx);
                }
            });
        }
    });

    let selected_chat_id = ctx.code.chat.read().chat_id.clone();
    let turn_in_progress = ctx.code.chat.read().turn_in_progress;
    let asks = (ctx.code.permissions)();
    // Read once for the whole list rather than once per row, and read here
    // rather than inside `render_code_row` so that the row stays a function of
    // its arguments. This is also what subscribes the list to the plane-wide
    // sweep, so a build that turns red repaints the rows without a navigation.
    let plane_pulls = (ctx.code.pulls)();

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn menu",
                onclick: move |_| {
                    let mut open = ctx.drawer_open;
                    open.set(true);
                },
                Icon { name: "menu" }
            }
            h1 { class: "title", "Code" }
            span { class: "conn-badge",
                match &conn {
                    ConnState::Connected { agent } => rsx! {
                        span { class: "dot on" }
                        span { class: "conn-label", "{agent}" }
                    },
                    ConnState::Connecting => rsx! {
                        span { class: "dot busy" }
                        span { class: "conn-label", "connecting…" }
                    },
                    ConnState::Failed(_) => rsx! {
                        span { class: "dot err" }
                        span { class: "conn-label", "error" }
                    },
                    ConnState::Disconnected => rsx! {
                        span { class: "dot off" }
                        span { class: "conn-label", "offline" }
                    },
                }
            }
        }
        main {
            class: "scroll has-fab",
            "data-refresh": "code",
            "data-refreshing": "{loading}",
            if let ConnState::Failed(error) = &conn {
                p { class: "error-box", "{error}" }
                if crate::code::needs_code_settings(&ctx) {
                    p { class: "hint", "Check Code connection details in Settings." }
                } else {
                    div { class: "btn-row",
                        button {
                            class: "btn primary grow",
                            onclick: move |_| {
                                spawn_forever(async move {
                                    if crate::code::connect_code(&ctx).await {
                                        start_code_poll(&ctx);
                                    }
                                });
                            },
                            "Retry"
                        }
                    }
                }
            }
            if matches!(conn, ConnState::Disconnected) {
                p { class: "empty",
                    "Set the code server URL and password in Settings, then come back."
                }
            }

            if conn.is_connected() {
                if chats.is_empty() && !loading {
                    p { class: "empty", "No code sessions yet — start one against a repo." }
                }

                ul { class: "session-list",
                    {
                        chats.iter().map(|meta| {
                            let turn = selected_chat_id.as_deref() == Some(meta.id.as_str())
                                && turn_in_progress;
                            render_code_row(
                                &ctx,
                                meta,
                                turn,
                                chat_ask(&asks, &meta.id),
                                plane_pulls.plane_pull(&meta.id),
                                confirm_delete,
                            )
                        })
                    }
                }
            }
        }

        if conn.is_connected() {
            button {
                class: "fab",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    screen.set(CodeScreen::New);
                },
                Icon { name: "plus" }
                "New session"
            }
        }

        if let Some(chat_id) = confirm_delete() {
            ConfirmDelete {
                title: "Delete this session?",
                body: "The chat and its workspace both go — any work on the \
                       branch that has not been pushed goes with them.",
                on_cancel: move |()| confirm_delete.set(None),
                on_confirm: move |()| {
                    confirm_delete.set(None);
                    delete_code_chat_and_workspace(&ctx, chat_id.clone());
                },
            }
        }
    }
}

/// Show the first pending permission for this chat and count the others.
pub(super) fn chat_ask(
    queue: &[(String, CodePermission)],
    chat_id: &str,
) -> Option<(CodePermission, usize)> {
    let mut mine = queue.iter().filter(|(cid, _)| cid == chat_id);
    let front = mine.next()?.1.clone();
    Some((front, mine.count()))
}

/// Render the chat with the latest pull request from the manager's cached
/// branch sweep. Fetching diffs here would wake parked containers.
fn render_code_row(
    ctx: &AppCtx,
    meta: &ChatMeta,
    turn_in_progress: bool,
    ask: Option<(CodePermission, usize)>,
    pull: Option<&PullRequest>,
    mut confirm_delete: Signal<Option<String>>,
) -> Element {
    let ctx = *ctx;
    let meta = meta.clone();
    let id = meta.id.clone();
    let waiting = ask.is_some();
    let (dot, label) = status_label(&meta, turn_in_progress, waiting);
    let build = pull.and_then(row_checks_label);
    let pull_word = pull.map(row_pull_word);

    rsx! {
        li {
            key: "{meta.id}",
            class: "session-item",
            onclick: {
                let meta = meta.clone();
                move |_| open_code_chat(&ctx, meta.clone())
            },
            div { class: "session-swipe",
                div {
                    // Rule 8: state is a dot. On the tile rather than in the
                    // panel below it so a scroll down the list answers "which
                    // one wants me" without reading a word.
                    class: if waiting { "session-tile attention" } else { "session-tile" },
                    Icon { name: "code" }
                }
                div { class: "session-main",
                    div { class: "session-head",
                        div { class: "session-title", "{meta.title}" }
                        span { class: "session-age", {relative_time_secs(meta.last_active)} }
                    }
                    div { class: "session-meta",
                        span { class: "chip",
                            span { class: "{dot}" }
                            "{label}"
                        }
                        // The build, ahead of the repo and the branch on
                        // purpose: a red one is the only thing on this line
                        // that is asking for something, and `.session-meta`
                        // wraps, so a row that has one does not push anything
                        // off the end — it gains a second line.
                        if let Some((build_dot, build_word)) = build {
                            span { class: "chip",
                                span { class: "{build_dot}" }
                                "{build_word}"
                            }
                        }
                        span { "{meta.repo}" }
                        if !meta.branch.is_empty() {
                            span { "{meta.branch}" }
                        }
                        if let Some(word) = pull_word {
                            span { "{word}" }
                        }
                    }
                    if let Some((perm, more)) = ask {
                        {render_ask_panel(&ctx, &id, &perm, more)}
                    }
                }
            }
            SwipeDelete {
                on_delete: move |()| confirm_delete.set(Some(id.clone()))
            }
        }
    }
}

/// The card offers a one-time answer. Persistent approval requires opening
/// the conversation to inspect the request.
fn render_ask_panel(ctx: &AppCtx, chat_id: &str, perm: &CodePermission, more: usize) -> Element {
    let label = ask_label(perm);
    let answer = |choice| permission_click(ctx, chat_id, perm, choice);

    rsx! {
        div { class: "session-ask",
            p { class: "session-ask-title", "Approve or deny {label}" }
            div { class: "session-ask-actions",
                button { class: "btn small danger-outline", onclick: answer(CodeDecision::Reject), "Deny" }
                button { class: "btn small primary", onclick: answer(CodeDecision::Once), "Approve" }
            }
            if more > 0 {
                p { class: "session-ask-more", "+{more} more waiting" }
            }
        }
    }
}
