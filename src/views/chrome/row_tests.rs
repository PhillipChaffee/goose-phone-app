use crate::support::Journey;
use serde_json::json;

#[test]
fn approving_a_row_does_not_open_it() {
    {
        let mut goose = Journey::goose();
        goose.type_text("https://goose-box.tailnet-name.ts.net", &goose.url());
        goose.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
        goose.type_text("/home/you/projects", "/demo");
        goose.tap("", "Save & Connect");
        assert!(goose.wait_for("B"));
        assert_eq!(goose.connection_message("conn-label"), "mock 0");
        goose.visit_root("Code");
        assert_eq!(goose.connection_message("conn-label"), "offline");
    }

    let mut app = Journey::code();
    assert!(app.wait_for("Approve"));
    assert_eq!(
        app.connection_message("conn-label"),
        "code agents (1 active)"
    );
    app.visit_root("Chats");
    assert_eq!(app.connection_message("conn-label"), "offline");
    app.visit_root("Code");

    let permission = "POST /chat/notes-1/session/ses_1/permissions/per_1";
    let mut answer = app.hold(permission);
    app.tap("Quickstart", "Approve");
    assert_eq!(app.titles(), ["Quickstart", "Other notes"]);
    assert_eq!(app.received(&mut answer), json!({"response":"once"}));
    app.finish_code_response(permission, || answer.release());

    app.tap("Other notes", "Delete");
    assert!(app.visible("Delete this session?"));
    app.tap("Delete this session?", "Cancel");
    assert_eq!(app.titles(), ["Quickstart", "Other notes"]);
    assert!(!app
        .routes()
        .iter()
        .any(|route| route.starts_with("DELETE ")));

    app.tap("", "Other notes");
    assert!(app.wait_for_bubble("Other history"));
    assert_eq!(app.calls(permission).len(), 1);
    assert!(app.calls("GET /chat/notes-1/session").is_empty());
    assert_eq!(app.calls("GET /chat/notes-2/session").len(), 1);
}
