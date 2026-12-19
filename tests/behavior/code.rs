mod deletion;
mod repositories;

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
