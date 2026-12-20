use super::{empty_state, lost_ask_phrase, session_icon, session_meta};
use goose_acp_client::{SessionInfo, SessionKind};
use serde_json::json;

fn session(kind: Option<&str>, messages: u64) -> SessionInfo {
    let mut meta = json!({ "messageCount": messages });
    if let Some(kind) = kind {
        meta["sessionType"] = json!(kind);
    }
    SessionInfo {
        session_id: "3f2b7c1e-9a44-4f0e-8e2d-5c6a1b0d7e88".to_owned(),
        cwd: None,
        title: Some("Standup".to_owned()),
        updated_at: None,
        meta: Some(meta),
    }
}

#[test]
fn a_scheduled_run_is_the_one_row_that_changes_tile() {
    assert_eq!(session_icon(Some(SessionKind::Scheduled)), "clock");
    assert_eq!(session_icon(Some(SessionKind::User)), "message");
    assert_eq!(session_icon(Some(SessionKind::Acp)), "message");
    assert_eq!(session_icon(None), "message");
}

/// The whole point of the line: it is read, so it holds words.
#[test]
fn the_meta_line_never_prints_an_identifier() {
    let info = session(Some("scheduled"), 12);
    let parts = session_meta(&info);
    assert_eq!(
        parts,
        Some(vec!["12 msgs".to_owned(), "Scheduled".to_owned()])
    );
    assert!(
        !parts
            .into_iter()
            .flatten()
            .any(|part| part.contains(&info.session_id)),
        "the uuid is back"
    );
}

#[test]
fn only_the_unusual_kinds_are_named() {
    assert_eq!(
        session_meta(&session(Some("user"), 3)),
        Some(vec!["3 msgs".to_owned()])
    );
    assert_eq!(
        session_meta(&session(Some("acp"), 3)),
        Some(vec!["3 msgs".to_owned(), "Agent".to_owned()])
    );
    // A goose old enough not to send the type still lists.
    assert_eq!(
        session_meta(&session(None, 3)),
        Some(vec!["3 msgs".to_owned()])
    );
}

/// An empty `.session-meta` still carries its `margin-top`, so a row with
/// nothing to put on the line must render no wrapper rather than an empty
/// one.
#[test]
fn a_row_with_nothing_to_say_gets_no_line() {
    let mut bare = session(None, 0);
    bare.meta = None;
    assert_eq!(session_meta(&bare), None);
}

#[test]
fn a_lost_answer_is_reported_as_something_that_already_happened() {
    assert_eq!(lost_ask_phrase(0), None);
    let one = lost_ask_phrase(1).unwrap_or_default();
    assert_eq!(one, "Permission request interrupted.");
    let many = lost_ask_phrase(3).unwrap_or_default();
    assert_eq!(many, "3 permission requests interrupted.");
}

#[test]
fn an_empty_search_is_not_an_empty_account() {
    let no_chats = empty_state(&[], false, "").unwrap_or_default();
    assert!(no_chats.contains("start a new chat"), "{no_chats}");

    let no_hits = empty_state(&[], false, " deploy ").unwrap_or_default();
    assert!(no_hits.contains("deploy"), "{no_hits}");
    assert!(!no_hits.contains("start a new chat"), "{no_hits}");

    assert_eq!(empty_state(&[], true, ""), None, "still loading");
    assert_eq!(
        empty_state(&[session(None, 1)], false, "deploy"),
        None,
        "a list with rows in it says nothing"
    );
}
