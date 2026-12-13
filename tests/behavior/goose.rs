use crate::support::Journey;
use serde_json::json;

fn connect(mut app: Journey) -> Journey {
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    assert_eq!(app.titles(), ["A", "B"]);
    app
}

#[test]
fn confirmed_delete_targets_only_the_selected_chat() {
    let mut app = connect(Journey::goose());
    let mut older = app.hold("session/list");
    app.type_text("Search messages", "deploy");
    assert_eq!(app.received(&mut older)["_meta"]["query"], "deploy");
    app.type_text("Search messages", "rollback");
    assert!(app.wait_for("Recent"));
    assert_eq!(app.titles(), ["Recent", "Earlier"]);
    app.release_and_wait(older);
    assert_eq!(app.titles(), ["Recent", "Earlier"]);
    app.type_text("Search messages", "");
    assert!(app.wait_for("A"));
    assert_eq!(app.titles(), ["A", "B"]);
    let searches: Vec<_> = app
        .calls("session/list")
        .into_iter()
        .filter_map(|p| p["_meta"].get("query").cloned())
        .collect();
    assert_eq!(searches, ["deploy", "rollback"]);

    app.tap("A", "Delete");
    app.tap("Delete this chat?", "Cancel");
    app.round_trip();
    assert_eq!(app.titles(), ["A", "B"]);
    app.tap("B", "Delete");
    let before_confirm = app.calls("session/delete").len();
    let mut deletion = app.hold("session/delete");
    app.tap("Delete this chat?", "Delete");
    app.received(&mut deletion);
    let deletes = app.calls("session/delete");
    let deleted_ids: Vec<_> = deletes.iter().map(|p| &p["sessionId"]).collect();
    assert_eq!(before_confirm, 0);
    assert_eq!(deleted_ids, ["B"]);
    assert_eq!(deletes, [json!({"sessionId":"B"})]);
    assert_eq!(app.titles(), ["A", "B"]);
    app.release_and_wait(deletion);
    assert!(app.visible("A"));
    assert!(!app.visible("B"));
    assert_eq!(app.calls("session/delete"), deletes);
}

#[test]
fn refused_delete_keeps_both_chats_and_shows_the_reason() {
    let mut app = connect(Journey::read_only_goose());
    app.tap("B", "Delete");
    app.tap("Delete this chat?", "Delete");
    assert!(app.wait_for("Delete failed: read-only session store"));
    assert_eq!(app.calls("session/delete"), [json!({"sessionId":"B"})]);
    assert_eq!(app.titles(), ["A", "B"]);
}

#[test]
fn paging_appends_in_order_and_resumes_the_selected_session() {
    let mut app = connect(Journey::goose());
    app.tap("", "Load more");
    assert!(app.wait_for("D"));
    assert_eq!(app.titles(), ["A", "B", "C", "D"]);
    assert_eq!(app.visible_count("", "Load more"), 0);
    let cursors: Vec<_> = app
        .calls("session/list")
        .into_iter()
        .filter_map(|p| p.get("cursor").cloned())
        .collect();
    assert_eq!(cursors, ["older"]);
    let mut load = app.hold("session/load");
    app.tap("", "D");
    app.received(&mut load);
    assert_eq!(
        app.calls("session/load"),
        [json!({"sessionId":"D", "cwd":"/demo/D", "mcpServers":[]})]
    );
    assert!(app.visible("Loading history…"));
    app.release_and_wait(load);
    assert!(app.visible("D"));
    assert!(!app.visible("Loading history…"));
    assert_eq!(app.visible_count("", "Send"), 1);
}

#[test]
fn rename_changes_only_the_saved_title() {
    let mut app = connect(Journey::goose());
    app.tap("A", "Rename");
    app.type_text("What this chat is about", "Discard");
    app.tap("Rename chat", "Cancel");
    app.round_trip();
    assert_eq!(app.titles(), ["A", "B"]);
    assert!(app.calls("_goose/unstable/session/rename").is_empty());
    app.tap("B", "Rename");
    app.type_text("What this chat is about", "  Release notes  ");
    app.tap("Rename chat", "Save");
    assert!(app.wait_for("Release notes"));
    assert_eq!(
        app.calls("_goose/unstable/session/rename"),
        [json!({"sessionId":"B", "title":"Release notes"})]
    );
    assert_eq!(app.titles(), ["A", "Release notes"]);
}

#[test]
fn first_prompt_goes_to_the_new_session() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    assert_eq!(
        app.calls("session/new"),
        [json!({"cwd":"/demo", "mcpServers":[], "_meta":{"client":"goose-mobile"}})]
    );
    app.type_text("Message goose…", "Review notes");
    assert_eq!(app.draft(), "Review notes");
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    app.received(&mut prompt);
    assert_eq!(
        app.calls("session/prompt"),
        [json!({"sessionId":"created", "prompt":[{"type":"text", "text":"Review notes"}]})]
    );
    app.release_and_wait(prompt);
    assert_eq!(app.draft(), "");
}

#[test]
fn relaunch_keeps_the_endpoint_and_drops_the_open_chat() {
    let mut app = connect(Journey::goose());
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    app.type_text("Message goose…", "unsent");
    app.relaunch();
    assert!(app.visible("Save & Connect"));
    assert_eq!(app.draft(), "");
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    assert_eq!(app.titles(), ["A", "B"]);
}
