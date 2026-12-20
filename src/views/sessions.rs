use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use goose_acp_client::{SessionInfo, SessionKind};

use crate::icons::Icon;
use crate::state::{
    open_session, refresh_sessions, relative_time, rename_session, rfc3339_to_epoch,
    search_sessions, start_chat, use_app_ctx,
};
use crate::views::chrome::{ListRow, RowAction, RowFace, SearchField, TopBar};
use crate::views::{ConfirmDelete, RenameSheet};

#[component]
pub fn SessionsView() -> Element {
    let ctx = use_app_ctx();
    let sessions = ctx.listed_sessions();
    let loading = (ctx.sessions_loading)();
    let query = (ctx.sessions_query)();
    let has_more = ctx.sessions_next.read().is_some();
    let mut confirm_delete = use_signal(|| None::<String>);
    let mut rename = use_signal(|| None::<(String, String)>);

    // Which row the desktop's detail column is showing. Ignored on the phone,
    // where the list is not on screen beside it
    // (`views::chrome::row_is_marked`).
    //
    // A memo and not a plain read, and that is the whole reason this line is
    // three: `ctx.chat` is one signal holding the entire transcript, so reading
    // any part of it here would re-render every row of this list on every
    // streamed delta — and on the desktop the chat is streaming in the column
    // next door. The memo re-runs on each of those and wakes this screen only
    // when the id it returns actually changes, which is once per open.
    let open_chat = use_memo(move || ctx.chat.read().session_id.clone());

    // A search box on a list with nothing in it and nothing searched is a
    // control offering to filter zero rows. It stays once a search is running,
    // though — otherwise the field that emptied the list disappears with it,
    // and there is no way back except reconnecting.
    let searchable = !sessions.is_empty() || !query.trim().is_empty();

    rsx! {
        TopBar { title: "Chats", conn: true }
        main {
            class: "scroll has-fab",
            // Named, so the three things that refresh a list know this one
            // has something to fetch and which fetch it is: the phone's pull
            // gesture, and on the desktop ⌘R and arriving here. They meet in
            // `viewport::refresh_named`.
            "data-refresh": "chats",
            "data-refreshing": "{loading}",
            if searchable {
                div { class: "session-search",
                    SearchField {
                        // goose searches message text, not titles, so the
                        // placeholder says messages. A box labelled "Search
                        // chats" that misses a chat named for the thing you
                        // typed reads as a broken search rather than a
                        // different one.
                        placeholder: "Search messages",
                        // The filter lives on the context and the box does
                        // not: opening a chat unmounts this screen, so the
                        // field has to be told what is already being searched
                        // or it comes back blank over a filtered list.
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
                        selected: open_chat.read().as_deref() == Some(info.session_id.as_str()),
                        attention: crate::ask_journal::loss_count(
                            &ctx.journal().read(),
                            &info.session_id,
                        ) > 0,
                        // Rename before Delete because the tray is a
                        // scroller: a short drag reveals the first button and
                        // a full one reaches the last, so the destructive
                        // action is the deeper pull.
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
                        // The `if let` is outside the wrapper, not inside it:
                        // both halves of the line are optional, and a server
                        // that omits `messageCount` on an ordinary chat would
                        // otherwise leave an empty .session-meta whose
                        // `margin-top` still opens a gap above the quote.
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
                        // The row summarizes interruptions. Opening the chat
                        // shows the cause and the Dismiss action.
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
                    crate::state::delete_session(&ctx, session_id);
                },
            }
        }
    }
}

/// The tile a row wears.
///
/// A scheduled run is the one entry in the list nobody was present for, and
/// the clock says that at a glance. The others keep the conversation tile:
/// an ACP session was opened by another client, but it is still a chat with a
/// transcript you can read, and its "Agent" word carries the difference
/// without a second glyph having to be learned.
const fn session_icon(kind: Option<SessionKind>) -> &'static str {
    match kind {
        Some(SessionKind::Scheduled) => "clock",
        _ => "message",
    }
}

/// The small line under a row's title.
///
/// It used to end with the raw `session_id`. That is a uuid — 36 characters of
/// machine identifier on a list read with a thumb, which is design rule 8's
/// example of what not to do — and it was there because the row had nothing
/// else to say. Now it has: what kind of session this is, on the two kinds
/// where that is not obvious. An ordinary chat gets no word, because a label
/// every row carries is a label that distinguishes nothing.
///
/// `None`, not an empty `Vec`, when there is nothing to say — an ordinary chat
/// from a server that omits `messageCount` has neither half. The caller wants
/// that to mean *no wrapper at all*, because `.session-meta` keeps its
/// `margin-top` when it is empty and opens a gap above the quote.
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

/// The summary covers both unanswered requests and replies with uncertain
/// delivery.
fn lost_ask_phrase(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("Permission request interrupted.".to_owned()),
        n => Some(format!("{n} permission requests interrupted.")),
    }
}

/// What an empty list says, or `None` when it is not empty.
///
/// Two different silences: a search with no hits is not an empty account, and
/// saying "start a new chat" to somebody looking at the word they just typed
/// is the screen answering a question nobody asked.
///
/// There is deliberately no third one for a server that cannot list at all.
/// `session/list` is base ACP rather than a goose extension, so its absence is
/// a broken server and not a feature switched off, and the app has no way to
/// tell the two apart — see the `-32601` note in `refresh_sessions`.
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

/// Pressing this screen, with a server behind it.
///
/// `crate::testkit` renders a view and reads its markup back, which reaches
/// every arm the context can be put into. It reaches none of this file's
/// HANDLERS: the search box, the two row actions, the row itself, "Load more",
/// the FAB and the four buttons on the two sheets are closures a render never
/// runs, and they were 33 of this file's lines — every one of them something a
/// thumb does, and three of them destructive.
///
/// Half of them do not finish without a server, so there is one: a plain
/// `ws://` JSON-RPC listener on a loopback port, the technique
/// `src/scheduler.rs` established (`ws_url` only reaches for TLS on an
/// `https://` base, so no certificate is involved). It is what turns "the row
/// leaves the list only after the server has agreed" from a hope into a check
/// — the failure it guards against is a list that reports a chat as deleted
/// while the server still has it.
///
/// `pub(crate)` because `views/settings.rs` mounts on it too. Settings is the
/// screen that CREATES the connection this one spends, its Save & Connect ends
/// on the chats list, and a second copy of the socket and the press machinery
/// would be a second copy to keep in step. It is deliberately not in
/// `crate::testkit`: that is the render-only harness the whole suite shares,
/// and folding the three private press harnesses (`views/chat.rs`,
/// `views/recipes.rs`, this one) into it would touch files this change does
/// not own.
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
