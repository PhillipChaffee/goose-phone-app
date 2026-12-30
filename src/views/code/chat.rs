use super::{
    agent_choices, code_chip_label, code_mode_label, model_choices, offered_models, withheld_note,
    CODE_CONTEXT_NOTE,
};
use crate::attach::AttachTarget;
use crate::code::catalogue::{
    ensure_code_agents, ensure_code_models, open_chat_allows_free_models, set_code_agent,
    set_code_effort, set_code_model,
};
use crate::code::chat_lifecycle::delete_code_chat_and_workspace;
use crate::code::review::{open_code_diff, open_code_pulls, DiffStatus};
use crate::code::{
    refresh_code_chats, refresh_code_permissions, send_code_prompt, stop_code_turn, CodeScreen,
};
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use crate::views::chat::format_tokens;
use crate::views::composer::{accepted_send, stop_button, Composer};
use crate::views::session_settings::{
    chip_effort, choice_label, mode_icon, ChoicePickerSheet, SessionSettingsSheet, SettingChoice,
    SettingRow,
};
use crate::views::transcript::render_transcript;
use crate::views::{ConfirmDelete, MenuItem, OverflowButton, OverflowSheet, ScrollToBottom};
use dioxus::prelude::*;
use opencode_client::{resolve_agent, ModelInfo, DEFAULT_AGENT};

const ROW_MODEL: &str = "model";

const ROW_EFFORT: &str = "effort";

pub(super) fn code_setting_rows(
    ctx: &AppCtx,
    models: &[ModelInfo],
    loading: bool,
) -> Vec<SettingRow> {
    let (current, effort) = {
        let chat = ctx.code.chat.peek();
        (chat.model.clone(), chat.effort.clone())
    };
    let allow_free = open_chat_allows_free_models(ctx);

    let (offered, withheld) = offered_models(models, allow_free);
    let selected = current
        .as_deref()
        .and_then(|r| models.iter().find(|m| m.reference() == r));
    let unknown = || unknown_model_note(models, loading, current.is_some()).to_owned();

    let model_note = if let Some(note) = withheld_note(withheld) {
        Some(note)
    } else if models.is_empty() {
        Some(unknown())
    } else if current.is_none() {
        Some(
            "Running on the model this chat's container is configured with. \
             The app has not been told its name; picking one here names it \
             from your next message."
                .to_owned(),
        )
    } else {
        None
    };

    let mut rows = vec![SettingRow::select(
        ROW_MODEL,
        "Model",
        current.as_deref(),
        model_choices(&offered),
        model_note,
    )];

    let efforts = selected.map(ModelInfo::efforts).unwrap_or_default();
    let chosen = effort.as_deref().unwrap_or_default();
    let effort_value = if chosen.is_empty() {
        "Default".to_owned()
    } else {
        choice_label(chosen, chosen)
    };
    rows.push(if efforts.is_empty() {
        SettingRow::fact(
            ROW_EFFORT,
            "Thinking effort",
            effort_value,
            selected.map_or_else(unknown, |_| {
                "This model has no thinking-effort tiers.".to_owned()
            }),
        )
    } else {
        let mut choices = vec![SettingChoice::new("", "Default")];
        choices.extend(
            efforts
                .iter()
                .map(|e| SettingChoice::new(*e, choice_label(e, e))),
        );
        SettingRow::select(ROW_EFFORT, "Thinking effort", Some(chosen), choices, None)
    });

    rows.push(match selected.and_then(|m| m.limit.context_tokens()) {
        Some(limit) => SettingRow::fact(
            "context_length",
            "Context length",
            format!("{} tokens", format_tokens(limit)),
            CODE_CONTEXT_NOTE,
        ),
        None => SettingRow::fact("context_length", "Context length", "—", unknown()),
    });
    rows
}
pub(super) const fn unknown_model_note(
    models: &[ModelInfo],
    loading: bool,
    model_chosen: bool,
) -> &'static str {
    if models.is_empty() {
        if loading {
            "Available once the model list has loaded."
        } else {
            "The chat server did not offer a model list."
        }
    } else if model_chosen {
        "This model is not in the chat server's catalogue."
    } else {
        "Pick a model above and this follows from it."
    }
}

const SCROLL_ID: &str = "code-chat-scroll";

pub(super) const fn action_chips(diff: Option<bool>, pulls: Option<bool>) -> (bool, bool) {
    match (diff, pulls) {
        (Some(diff), Some(pulls)) => (diff, pulls),
        _ => (true, true),
    }
}

struct ReviewChips {
    show_diff: bool,
    show_pulls: bool,
    diff_totals: Option<(u32, u32)>,
    pull_count: Option<usize>,
}

fn review_chips(ctx: &AppCtx) -> ReviewChips {
    let (diff_answer, diff_totals) = {
        let d = ctx.code.diff.read();
        let has = (!d.files().is_empty()).then(|| d.totals());
        (
            (matches!(d.status, DiffStatus::Ready | DiffStatus::Refreshing))
                .then_some(has.is_some()),
            has,
        )
    };
    let (pulls_answer, pull_count) = {
        let p = ctx.code.pulls.read();
        let count = p.loaded.then(|| p.pulls.len());
        (count.map(|n| n > 0), count)
    };
    let (show_diff, show_pulls) = action_chips(diff_answer, pulls_answer);
    ReviewChips {
        show_diff,
        show_pulls,
        diff_totals,
        pull_count,
    }
}

#[component]
pub fn CodeChatView() -> Element {
    let ctx = use_app_ctx();
    let chat = (ctx.code.chat)();

    use_effect(move || {
        let _ = ctx.code.chat.read().items.len();
        crate::viewport::pin_transcript(SCROLL_ID);
    });

    let running = chat.turn_in_progress;
    let can_send = !running && !chat.waking && !chat.loading;
    let conversation = chat.chat_id.clone().unwrap_or_default();

    let models = (ctx.code.models)();
    let models_loading = (ctx.code.models_loading)();
    let agents = (ctx.code.agents)();
    let agents_loading = (ctx.code.agents_loading)();
    let mut sheet = use_signal(|| false);
    let mut mode_sheet = use_signal(|| false);
    let epoch = (ctx.code.code_chat_generation)();
    let mut chat_confirm_delete = use_signal(|| None::<u64>);
    let mut menu = use_signal(|| None::<u64>);
    let chip_label = code_chip_label(chat.model.as_deref(), &models);
    let agent = resolve_agent(chat.agent.as_deref(), &agents).map(str::to_owned);
    let mode_label = code_mode_label(agent.as_deref());
    let effort = chip_effort(chat.effort.as_deref());
    let ReviewChips {
        show_diff,
        show_pulls,
        diff_totals,
        pull_count,
    } = review_chips(&ctx);

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    screen.set(CodeScreen::ChatList);
                    crate::code::spawn_code(&ctx, async move {
                        refresh_code_chats(&ctx).await;
                        refresh_code_permissions(&ctx).await;
                    });
                },
                Icon { name: "chevron-left" }
            }
            div { class: "titlegroup",
                h1 { class: "title ellipsis", "{chat.title}" }
                if !chat.repo.is_empty() {
                    span { class: "subtitle ellipsis",
                        "{chat.repo}"
                        if !chat.branch.is_empty() {
                            " · {chat.branch}"
                        }
                    }
                }
            }
            div { class: "topbar-actions",
                button {
                    class: "icon-btn",
                    title: "New session",
                    onclick: move |_| {
                        let mut screen = ctx.code.screen;
                        screen.set(CodeScreen::New);
                    },
                    Icon { name: "plus" }
                }
                OverflowButton { onopen: move |()| menu.set(Some(epoch)) }
            }
        }

        main { class: "scroll chat", id: SCROLL_ID,
            if chat.waking {
                div { class: "banner",
                    "Waking the container — showing the cached transcript…"
                }
            }
            if chat.loading && chat.items.is_empty() {
                p { class: "empty", "Loading history…" }
            }
            {render_transcript(&chat.items, &chat.marks)}
            if running {
                div { class: "typing",
                    span { class: "dot-anim" }
                    span { class: "dot-anim" }
                    span { class: "dot-anim" }
                }
            }
        }

        ScrollToBottom { scroller: SCROLL_ID }

        if show_diff || show_pulls {
            div { class: "action-row",
                if show_diff {
                    button {
                        class: "action-chip",
                        title: "Review the session's changes",
                        onclick: move |_| open_code_diff(&ctx),
                        Icon { name: "diff" }
                        "Diff"
                        if let Some((added, removed)) = diff_totals {
                            span { class: "stat add", "+{added}" }
                            span { class: "stat del", "−{removed}" }
                        }
                    }
                }
                if show_pulls {
                    button {
                        class: "action-chip",
                        title: "Pull requests from this branch",
                        onclick: move |_| open_code_pulls(&ctx),
                        Icon { name: "pull-request" }
                        "Pull requests"
                        if let Some(count) = pull_count {
                            span { class: "stat count", "{count}" }
                        }
                    }
                }
            }
        }

        if chat.delivery_uncertain {
            p { class: "error-box", "Delivery uncertain" }
        }
        CodeCompose {
            conversation,
            waking: chat.waking,
            running,
            can_send,
            chip_label,
            effort,
            agent: agent.clone(),
            mode_label,
            onsettings: move |()| {
                ensure_code_models(&ctx);
                sheet.set(true);
            },
            onmode: move |()| {
                ensure_code_agents(&ctx);
                mode_sheet.set(true);
            },
        }

        if sheet() {
            SessionSettingsSheet {
                backend: "code agent",
                rows: code_setting_rows(&ctx, &models, models_loading),
                onchoose: move |(id, value): (String, String)| match id.as_str() {
                    ROW_MODEL => set_code_model(&ctx, &value),
                    ROW_EFFORT => set_code_effort(
                        &ctx,
                        if value.is_empty() { None } else { Some(value.as_str()) },
                    ),
                    _ => {}
                },
                onclose: move |()| sheet.set(false),
            }
        }

        if mode_sheet() {
            ChoicePickerSheet {
                title: "Select mode",
                backend: "code agent",
                choices: agent_choices(&agents),
                current: agent,
                empty: if agents_loading {
                    "Asking the chat server which agents it has…"
                } else {
                    "This chat server offers no agent you can run a session on."
                },
                onchoose: move |value: String| {
                    set_code_agent(&ctx, &value);
                    mode_sheet.set(false);
                },
                onclose: move |()| mode_sheet.set(false),
            }
        }

        if menu() == Some(epoch) {
            OverflowSheet {
                items: vec![MenuItem { icon: "trash", label: "Delete session", danger: true }],
                onpick: move |_| {
                    menu.set(None);
                    chat_confirm_delete.set(Some(epoch));
                },
                onclose: move |()| menu.set(None),
            }
        }

        if chat_confirm_delete() == Some(epoch) {
            ConfirmDelete {
                title: "Delete this session?",
                body: "The chat and its workspace both go — any work on the \
                       branch that has not been pushed goes with them.",
                on_cancel: move |()| chat_confirm_delete.set(None),
                on_confirm: move |()| {
                    if *ctx.code.code_chat_generation.peek() != epoch || *chat_confirm_delete.peek() != Some(epoch) {
                        return;
                    }
                    chat_confirm_delete.set(None);
                    let Some(id) = ctx.code.chat.peek().chat_id.clone() else {
                        return;
                    };
                    ctx.code.screen.clone().set(CodeScreen::ChatList);
                    delete_code_chat_and_workspace(&ctx, id);
                },
            }
        }
    }
}

#[component]
fn CodeCompose(
    conversation: String,
    waking: bool,
    running: bool,
    can_send: bool,
    chip_label: String,
    effort: Option<String>,
    agent: Option<String>,
    mode_label: String,
    onsettings: EventHandler<()>,
    onmode: EventHandler<()>,
) -> Element {
    let ctx = use_app_ctx();
    let draft = ctx.code.draft;
    let tray = ctx.code.attachments;
    Composer {
        draft,
        tray,
        target: AttachTarget::Code,
        conversation,
        ready: can_send,
        stop: running.then(|| stop_button(false, move || stop_code_turn(&ctx))),
        waking,
        leading: rsx! {},
        chips: rsx! {
            button {
                class: "composer-chip action model",
                title: "Session settings",
                onclick: move |_| onsettings.call(()),
                span { class: "chip-label",
                    span { class: "chip-model", "{chip_label}" }
                    if let Some(effort) = effort {
                        span { class: "chip-effort", "{effort}" }
                    }
                }
                Icon { name: "chevron-down" }
            }
            button {
                class: "composer-chip action mode",
                title: "Mode",
                onclick: move |_| onmode.call(()),
                Icon { name: mode_icon(agent.as_deref().unwrap_or(DEFAULT_AGENT)) }
                span { class: "chip-label", "{mode_label}" }
            }
        },
    }
    .render(move || {
        let text = draft.peek().trim().to_owned();
        let files = tray.peek().clone();
        if send_code_prompt(&ctx, text, &files) {
            accepted_send(draft, SCROLL_ID);
            ctx.code.attachments.clone().set(Vec::new());
        }
    })
}
