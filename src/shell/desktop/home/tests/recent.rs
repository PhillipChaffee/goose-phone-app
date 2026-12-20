use super::*;

/// THE QUOTE IS THE POINT OF THIS BLOCK, and it is what the sidebar has
/// no room for.
///
/// The section was cut once on the reasoning that the sidebar lists the
/// same sessions. This is the assertion that reasoning could not have
/// survived: the sidebar's row is a title, a count and an age, and the
/// last thing SAID in the conversation appears nowhere else in the
/// desktop shell. `last_message_snippet` is on the wire, the mock serves
/// it, and `views/sessions.rs` has been rendering it on the phone the
/// whole time.
///
/// REPRODUCED: drop `quote` from `recent_for` and this fails; drop the
/// whole section and `the_recent_rows_are_pressable` fails as well.
#[test]
fn a_recent_row_carries_what_was_last_said_in_it() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![said(
                "s1",
                "Certificate rotation",
                "2026-09-02T10:00:00Z",
                "Re-issued the certificate and restarted the listener.",
                6,
            )]);
        },
        |ctx| recent_for(ctx, 2_000_000_000),
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].quote.as_deref(),
        Some("Re-issued the certificate and restarted the listener."),
        "the row is not carrying the last message"
    );
    assert_eq!(rows[0].turns.as_deref(), Some("6 turns"));
}

/// Three, newest first, whatever order the server sent them in.
///
/// The cap is what keeps this a shortcut rather than a second copy of the
/// sidebar; the sort is because `session/list` makes no ordering promise
/// and "pick up where you left off" is a claim about recency.
#[test]
fn the_recent_rows_are_the_three_newest() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![
                said("old", "Old", "2026-08-01T10:00:00Z", "x", 1),
                said("newest", "Newest", "2026-09-02T10:00:00Z", "x", 1),
                said("mid", "Mid", "2026-09-01T10:00:00Z", "x", 1),
                said("older", "Older", "2026-07-01T10:00:00Z", "x", 1),
            ]);
        },
        |ctx| recent_for(ctx, 2_000_000_000),
    );
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        ["newest", "mid", "old"],
        "not the three newest, in order"
    );
}

/// A QUESTION WAITING ON THE READER OUTRANKS AN AGENT THAT IS BUSY.
///
/// The same precedence `sidebar::Mark` applies, and deliberately the same:
/// one conversation shows a mark in two columns of one window, and the two
/// disagreeing about what it is would be worse than either being wrong.
/// Of the three states it is the only one that is about the READER.
#[test]
fn a_blocked_conversation_says_so_even_while_it_is_running() {
    let rows = crate::testkit::with_ctx(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![said("s1", "Busy", "2026-09-02T10:00:00Z", "x", 2)]);
            let mut running = ctx.running_sessions;
            running.write().insert("s1".to_owned());
            let mut perms = ctx.goose_pending_permissions;
            perms.set(vec![goose_acp_client::PermissionRequest {
                request_id: serde_json::Value::from(7),
                session_id: "s1".to_owned(),
                tool_call: goose_acp_client::ToolCallUpdate {
                    tool_call_id: "call-1".to_owned(),
                    ..goose_acp_client::ToolCallUpdate::default()
                },
                options: Vec::new(),
            }]);
        },
        |ctx| recent_for(ctx, 2_000_000_000),
    );
    assert_eq!(rows[0].state, RecentState::Waiting);
    assert_eq!(rows[0].state.word(), Some("needs you"));
}

/// An idle conversation gets no word at all.
///
/// Most of them are idle. A row that labelled every finished conversation
/// "done" would spend a colour and a word on the default case, which is
/// what makes the two states that matter stop being visible.
#[test]
fn a_finished_conversation_is_not_labelled() {
    assert_eq!(RecentState::Idle.word(), None);
    assert_eq!(RecentState::Running.word(), Some("streaming"));
}

/// With nothing on the server there is no section, by `no_starters_means_
/// no_section`'s rule: a heading over an empty list is a promise the app
/// cannot keep.
#[test]
fn no_conversations_means_no_pick_up_section() {
    let html = crate::testkit::render(|| rsx! { Home { plane: Plane::Chat } });
    assert!(
        !html.contains("Pick up where you left off"),
        "an empty server still offered somewhere to pick up from"
    );
}

/// AND THE ROWS ACTUALLY GO SOMEWHERE.
///
/// The sidebar shipped its rows with no `onclick` at all, and every test
/// on them passed — they all asked what the list PAINTS. This asks what a
/// press DOES, and it asks it of the same two-step the sidebar needed:
/// `open_session` sets `ctx.screen` and not `ctx.tab`, and `nav::current`
/// reads the tab first, so a row pressed from anywhere but the chat plane
/// would set a screen the window was not looking at and do visibly
/// nothing.
///
/// REPRODUCED: delete the `(nav::primary)(...)` line and this fails on the
/// tab; delete the `open_session` call and it fails on the session id.
#[test]
fn the_recent_rows_are_pressable() {
    let _guard = crate::views::press::alone();
    let mut screen = crate::views::press::Pressable::mount(
        |ctx| {
            let mut sessions = ctx.sessions;
            sessions.set(vec![said(
                "s1",
                "Certificate rotation",
                "2026-09-02T10:00:00Z",
                "x",
                2,
            )]);
            // Somewhere else entirely, which is the case the two-step is
            // for and the one a chat-plane-only harness cannot see.
            let mut tab = ctx.tab;
            tab.set(crate::state::Tab::Skills);
        },
        ChatHome,
    );

    screen.press("Certificate rotation");
    screen.settle();

    assert!(
        screen.with(|ctx| (ctx.tab)() == crate::state::Tab::Home),
        "the press did not enter the chat plane, so `nav::current` kept \
         answering Skills and the row did visibly nothing"
    );
    assert_eq!(
        screen.with(|ctx| (ctx.chat)().session_id),
        Some("s1".to_owned()),
        "the press did not open the session it names"
    );
}

/// A `SessionInfo` with a snippet and a turn count on it, built through
/// serde for `recipe`'s reason — `_meta` is a JSON bag and a literal here
/// would be a second place to spell its keys.
fn said(
    id: &str,
    title: &str,
    updated: &str,
    snippet: &str,
    turns: u64,
) -> goose_acp_client::SessionInfo {
    serde_json::from_value(serde_json::json!({
        "sessionId": id,
        "title": title,
        "updatedAt": updated,
        "_meta": { "messageCount": turns, "lastMessageSnippet": snippet },
    }))
    .expect("a session row this test wrote")
}
