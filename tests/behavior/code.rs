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
