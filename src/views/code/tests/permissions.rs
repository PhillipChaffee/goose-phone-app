use super::*;

fn queued(entries: &[(&str, &str)]) -> Vec<(String, CodePermission)> {
    entries
        .iter()
        .map(|(chat, id)| {
            (
                (*chat).to_owned(),
                CodePermission {
                    id: (*id).to_owned(),
                    ..CodePermission::default()
                },
            )
        })
        .collect()
}

/// A card shows the front of its own queue and counts the rest of its
/// own — not the rest of the list's, which is what a global count would
/// be now that every running chat's asks share one queue.
#[test]
fn a_card_counts_only_its_own_backlog() {
    let queue = queued(&[
        ("chat_a", "per_1"),
        ("chat_b", "per_2"),
        ("chat_a", "per_3"),
        ("chat_a", "per_4"),
    ]);
    assert_eq!(
        chat_ask(&queue, "chat_a").map(|(front, more)| (front.id, more)),
        Some(("per_1".to_owned(), 2)),
        "the front of this chat's queue, in arrival order, and its own count"
    );
    assert_eq!(chat_ask(&queue, "chat_b").map(|(_, n)| n), Some(0));
    assert!(chat_ask(&queue, "chat_c").is_none());
}

// -------------------------------------------------- the permission modal

/// The modal interrupts, so it is scoped to the conversation you are IN.
/// With no chat open, or with a queue full of other containers' asks, it
/// renders nothing at all — those are answered on their own cards.
#[test]
fn the_modal_stays_out_of_the_way_of_other_chats_asks() {
    assert_eq!(
        render(|| rsx! { CodePermissionModal {} }),
        "",
        "with no chat open there is nothing to be interrupted about"
    );

    let elsewhere = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                ..CodeChatState::default()
            });
            let mut asks = ctx.code_permissions;
            asks.set(vec![("c2".to_owned(), permission("p1", "Push the branch"))]);
        },
        || rsx! { CodePermissionModal {} },
    );
    assert_eq!(
        elsewhere, "",
        "an ask from a chat you are not in threw a modal over the one you \
             are"
    );
}

/// The open chat's ask, with the three answers, the session named the way
/// the list names it, the tool's own arguments available, and the rest of
/// THAT chat's queue counted.
#[test]
fn the_open_chats_ask_gets_the_modal_and_all_three_answers() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c1".to_owned()),
                ..CodeChatState::default()
            });
            let mut chats = ctx.code_chats;
            chats.set(vec![chat_meta(
                "c1",
                "Rotate the cert",
                "acme/infra",
                "agent/c1",
                "running",
            )]);
            let mut asks = ctx.code_permissions;
            let mut first = permission("p1", "Write a file");
            first.metadata = serde_json::json!({ "target": "Cargo.toml" });
            asks.set(vec![
                ("c1".to_owned(), first),
                ("c1".to_owned(), permission("p2", "Run cargo test")),
            ]);
        },
        || rsx! { CodePermissionModal {} },
    );
    assert!(
        html.contains("Session: Rotate the cert"),
        "the sheet names the session by its title, not by its id: {html:.400}"
    );
    assert!(
        html.contains("modal-tool\">Write a file<"),
        "the ask's own title is what the sheet is about: {html:.400}"
    );
    assert!(
        html.contains("Cargo.toml") && html.contains("<pre>"),
        "the tool's arguments are the difference between approving a write \
             and approving A write: {html:.400}"
    );
    assert!(
        html.contains("Allow once") && html.contains("Always allow") && html.contains("Reject"),
        "all three answers belong here: {html:.400}"
    );
    assert!(
        html.contains("+1 more waiting"),
        "answering one of two must not look like answering the last: {html:.400}"
    );
}

/// A chat the index has not caught up with is still nameable, an ask with
/// no title of its own is still named by the tool it is for, and an ask
/// carrying no arguments must not render an empty disclosure triangle.
#[test]
fn an_ask_degrades_to_the_ids_it_has_rather_than_to_blanks() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.code_chat;
            chat.set(CodeChatState {
                chat_id: Some("c9".to_owned()),
                ..CodeChatState::default()
            });
            let mut asks = ctx.code_permissions;
            let mut bare = permission("p1", "");
            bare.kind = "bash".to_owned();
            asks.set(vec![("c9".to_owned(), bare)]);
        },
        || rsx! { CodePermissionModal {} },
    );
    assert!(
        html.contains("Session: c9"),
        "a chat missing from the index falls back to its id rather than to \
             \"Session: \": {html:.400}"
    );
    assert!(
        html.contains("modal-tool\">bash<"),
        "an untitled ask is named by its tool kind: {html:.400}"
    );
    assert!(
        !html.contains("<details"),
        "null metadata must not render an empty Details disclosure: {html:.400}"
    );
    assert!(!html.contains("more waiting"), "one ask is not a backlog");
}
