use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use goose_acp_client::{SessionInfo, SessionKind};

use crate::chats::sessions::{
    open_session, refresh_sessions, rename_session, search_sessions, start_chat,
};
use crate::icons::Icon;
use crate::state::{relative_time, rfc3339_to_epoch, use_app_ctx};
use crate::views::chrome::{ListRow, RowAction, RowFace, SearchField, TopBar};
use crate::views::{ConfirmDelete, RenameSheet};

#[component]
pub fn SessionsView() -> Element {
    let ctx = use_app_ctx();
    let sessions = ctx.listed_sessions();
    let loading = (ctx.chats.sessions_loading)();
    let query = (ctx.chats.sessions_query)();
    let has_more = ctx.chats.sessions_next.read().is_some();
    let mut confirm_delete = use_signal(|| None::<String>);
    let mut rename = use_signal(|| None::<(String, String)>);

    let searchable = !sessions.is_empty() || !query.trim().is_empty();

    rsx! {
        TopBar { title: "Chats", connection: (ctx.conn)() }
        main {
            class: "scroll has-fab",
            "data-refresh": "chats",
            "data-refreshing": "{loading}",
            if searchable {
                div { class: "session-search",
                    SearchField {
                        placeholder: "Search messages",
                        value: query.clone(),
                        on_search: move |text: String| {
                            spawn_forever(async move { search_sessions(&ctx, text).await });
                        },
                    }
                }
            }

            if let Some(sentence) = empty_state(&sessions, loading, &query) {
                p { class: "empty", "{sentence}" }
            }

            ul { class: "session-list",
                for info in sessions {
                    ListRow {
                        key: "{info.session_id}",
                        icon: session_icon(info.kind()),
                        title: info.display_title(),
                        trailing: info.updated_at.as_deref()
                            .and_then(rfc3339_to_epoch)
                            .map(relative_time),
                        attention: crate::ask_journal::loss_count(
                            &ctx.journal().read(),
                            &info.session_id,
                        ) > 0,
                        actions: vec![
                            RowAction::new(RowFace::plain("Rename", "pencil"), EventHandler::new({
                                let row = (info.session_id.clone(), info.display_title());
                                move |()| rename.set(Some(row.clone()))
                            })),
                            RowAction::delete(EventHandler::new({
                                let session_id = info.session_id.clone();
                                move |()| confirm_delete.set(Some(session_id.clone()))
                            })),
                        ],
                        on_open: EventHandler::new({
                            let info = info.clone();
                            move |()| open_session(&ctx, info.clone())
                        }),
                        if let Some(parts) = session_meta(&info) {
                            div { class: "session-meta",
                                for part in parts {
                                    span { key: "{part}", "{part}" }
                                }
                            }
                        }
                        if let Some(snippet) = info.last_message_snippet() {
                            div { class: "session-quote", "{snippet}" }
                        }
                        if let Some(phrase) = lost_ask_phrase(
                            crate::ask_journal::loss_count(
                                &ctx.journal().read(),
                                &info.session_id,
                            ),
                        ) {
                            div { class: "session-ask",
                                p { class: "session-ask-title", "{phrase}" }
                            }
                        }
                    }
                }
            }

            if has_more {
                div { class: "btn-row",
                    button {
                        class: "btn secondary grow",
                        disabled: loading,
                        onclick: move |_| {
                            spawn_forever(async move { refresh_sessions(&ctx, true).await });
                        },
                        "Load more"
                    }
                }
            }
        }

        button {
            class: "fab",
            onclick: move |_| start_chat(&ctx),
            Icon { name: "plus" }
            "New chat"
        }

        if let Some((session_id, title)) = rename() {
            RenameSheet {
                key: "{session_id}",
                heading: "Rename chat",
                value: title,
                on_cancel: move |()| rename.set(None),
                on_save: move |title: String| {
                    let session_id = session_id.clone();
                    rename.set(None);
                    spawn_forever(async move { rename_session(&ctx, &session_id, &title).await });
                },
            }
        }

        if let Some(session_id) = confirm_delete() {
            ConfirmDelete {
                title: "Delete this chat?",
                body: "The whole conversation goes from the goose server. \
                       This cannot be undone.",
                on_cancel: move |()| confirm_delete.set(None),
                on_confirm: move |()| {
                    let session_id = session_id.clone();
                    confirm_delete.set(None);
                    crate::chats::sessions::delete_session(&ctx, session_id);
                },
            }
        }
    }
}

pub(crate) const fn session_icon(kind: Option<SessionKind>) -> &'static str {
    match kind {
        Some(SessionKind::Scheduled) => "clock",
        _ => "message",
    }
}

fn session_meta(info: &SessionInfo) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    if let Some(count) = info.message_count() {
        parts.push(format!("{count} msgs"));
    }
    if let Some(label) = info.kind_label() {
        parts.push(label.to_owned());
    }
    (!parts.is_empty()).then_some(parts)
}

fn lost_ask_phrase(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("Permission request interrupted.".to_owned()),
        n => Some(format!("{n} permission requests interrupted.")),
    }
}

fn empty_state(sessions: &[SessionInfo], loading: bool, query: &str) -> Option<String> {
    if !sessions.is_empty() || loading {
        return None;
    }
    let query = query.trim();
    if query.is_empty() {
        return Some("No sessions yet — start a new chat.".to_owned());
    }
    Some(format!("No chats match “{query}”."))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test scaffolding: a press that cannot find its control, or a \
              socket that will not open, has nothing left to assert — failing \
              loudly there IS the check"
)]
#[expect(
    clippy::significant_drop_tightening,
    reason = "a mounted screen holds the one-at-a-time guard, and it has to \
              hold it until the dom is gone — dropping it at the last \
              assertion is exactly what would let the next test's dom start \
              rendering into the same process-wide storage subscription"
)]
pub(crate) mod pressing;
