mod deletion;
mod merge;
mod permissions;
mod repositories;
mod streams;

use crate::support::Journey;
use serde_json::Value;

#[test]
fn code_list_uses_the_manager_and_waits_for_its_response() {
    let mut app = Journey::code();
    let mut chats = app.hold("GET /api/chats");
    assert_eq!(app.received(&mut chats), Value::Null);
    assert!(!app.visible("Quickstart"));
    chats.release();
    assert!(app.wait_for("Quickstart"));
    assert!(app.routes().contains(&"GET /api/chats".to_owned()));
    assert_eq!(app.calls("GET /api/chats"), [Value::Null]);
}

#[test]
fn manager_queries_and_permission_bodies_reach_the_loopback_log() {
    let mut app = Journey::code();
    assert!(app.wait_for("Deny"));
    let reply = "POST /chat/notes-1/session/ses_1/permissions/per_1";
    let mut answer = app.hold(reply);
    app.tap("Quickstart", "Deny");
    app.received(&mut answer);
    assert_eq!(app.calls(reply), [serde_json::json!({"response":"reject"})]);
    answer.release();

    let mut delete = app.hold("DELETE /api/chats/notes-1");
    app.tap("Quickstart", "Delete");
    app.tap("Delete this session?", "Delete");
    app.received(&mut delete);
    assert!(app
        .routes()
        .contains(&"DELETE /api/chats/notes-1?purge=1".to_owned()));
    assert_eq!(app.calls("DELETE /api/chats/notes-1"), [Value::Null]);
    delete.release();
}

#[test]
fn attachments_keep_owner_and_limits() {
    use super::attachments::{check_limits, Destination};

    let open = || {
        let mut app = Journey::code();
        assert!(app.wait_for("Quickstart"));
        app.tap("", "Quickstart");
        assert!(app.wait_for_bubble("A-only"));
        app
    };
    check_limits(
        open,
        Destination::Code("POST /chat/notes-1/session/ses_1/prompt_async"),
    );

    let mut app = open();
    let ready = app.pick_file("ready.txt");
    app.finish_pick(&ready);
    assert!(app.visible("ready.txt"));
    let late = app.pick_file("late.txt");
    app.visit_root("Code");
    assert!(app.wait_for("Other notes"));
    app.tap("", "Other notes");
    assert!(app.wait_for_bubble("Other history"));
    app.type_text("Message the code agent…", "Other chat");
    Destination::Code("POST /chat/notes-2/session/ses_other/prompt_async")
        .check_late_pick(app, &late);
}

include!("code/create.rs");
include!("code/diff.rs");
#[test]
fn invalid_success_cannot_replace_history() {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    let mut history = app.hold("GET /chat/notes-1/session/ses_1/message");
    app.tap("", "Quickstart");
    app.received(&mut history);
    assert!(app.bubble_visible("A-only"));
    history.release_http("{");
    app.wait_for_code_error("History load failed");
    assert!(app.bubble_visible("A-only"));
    drop(app);
}

#[test]
fn invalid_create_restores_the_prompt_and_retry_reuses_the_session() {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    let sessions = "GET /chat/notes-1/session";
    let create = "POST /chat/notes-1/session";
    let mut empty = app.hold(sessions);
    let mut ready = app.hold("GET /chat/notes-1/permission");
    app.tap("", "Quickstart");
    app.received(&mut empty);
    empty.release_http("[]");
    app.received(&mut ready);
    app.type_text("Message the code agent…", "Check notes");
    let file = app.pick_file("notes.txt");
    app.finish_pick(&file);
    let mut invalid = app.hold(create);
    app.tap("", "Send");
    app.received(&mut invalid);
    invalid.release_http("{}");
    app.wait_for_code_error("Session create failed");
    assert_eq!(app.draft(), "Check notes");
    assert!(app.visible("notes.txt"));
    assert!(!app.bubble_visible("Check notes"));
    assert!(!app.routes().iter().any(|r| r.contains("prompt_async")));
    assert_eq!(app.calls(sessions).len(), 1);

    let mut unavailable = app.hold(sessions);
    app.tap("", "Send");
    app.received(&mut unavailable);
    unavailable.release_http("{");
    app.wait_for_code_error("Session lookup failed");
    assert_eq!(app.draft(), "Check notes");
    assert!(app.visible("notes.txt"));
    assert_eq!(app.calls(create).len(), 1);
    assert!(!app.routes().iter().any(|r| r.contains("prompt_async")));

    let mut reconcile = app.hold(sessions);
    let mut prompt = app.hold("POST /chat/notes-1/session/ses_1/prompt_async");
    app.tap("", "Send");
    app.received(&mut reconcile);
    reconcile.release();
    let body = app.received(&mut prompt);
    assert_eq!(body["parts"][0]["text"], "Check notes");
    assert_eq!(body["parts"][1]["filename"], "notes.txt");
    assert_eq!(app.calls(create).len(), 1);
    assert_eq!(
        app.routes()
            .iter()
            .filter(|r| r.contains("prompt_async"))
            .count(),
        1
    );
    prompt.release();
    ready.release();
}

#[test]
fn late_empty_session_list_cannot_authorize_duplicate_creation() {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    let sessions = "GET /chat/notes-1/session";
    let create = "POST /chat/notes-1/session";
    let mut initial = app.hold(sessions);
    let mut ready = app.hold("GET /chat/notes-1/permission");
    app.tap("", "Quickstart");
    app.received(&mut initial);

    let mut lookup = app.hold(sessions);
    let mut invalid = app.hold(create);
    app.send_initial_code_prompt("Check notes");
    app.received(&mut lookup);
    lookup.release_http("[]");
    app.received(&mut invalid);
    invalid.release_http("{}");
    app.wait_for_code_error("Session create failed");
    initial.release_http("[]");
    app.received(&mut ready);
    assert_eq!(app.draft(), "Check notes");

    let mut prompt = app.hold("POST /chat/notes-1/session/ses_1/prompt_async");
    app.tap("", "Send");
    app.received(&mut prompt);
    assert_eq!(app.calls(create).len(), 1);
    assert_eq!(app.calls(sessions).len(), 3);
    prompt.release();
    ready.release();
}

include!("code/turns.rs");
