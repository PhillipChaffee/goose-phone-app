use crate::support::{
    trust::{Origin, PIN},
    Journey,
};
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

fn pair(app: &mut Journey, url: &str, pin: &str) {
    app.type_text("https://goose-box.tailnet-name.ts.net", url);
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("AA:BB:CC:…", pin);
    app.type_text("/home/you/projects", "/demo");
}

fn accepted(mut app: Journey, server: &Origin) {
    let before = server.credentials();
    app.tap("", "Test connection");
    assert!(app.wait_for("Server reachable, secret accepted ✓"));
    assert_eq!(server.credentials(), before + 1);
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    assert_eq!(server.credentials(), before + 2);
    assert_eq!(app.calls("session/list").len(), 1);
}

fn rejected(app: &mut Journey) -> (String, String) {
    app.tap("", "Test connection");
    let toast = app.connection_message("toast");
    app.tap("", "Save & Connect");
    let error = app.connection_message("error-box");
    (toast, error)
}

#[test]
fn settings_accepts_an_unpinned_http_server() {
    let mut app = Journey::goose();
    let server = app.origin(false, None);
    pair(&mut app, &server.url, "");
    accepted(app, &server);
}

#[test]
fn settings_rejects_an_invalid_fingerprint_before_contacting_the_server() {
    for (tls, pin) in [(true, "zz"), (false, ":"), (false, PIN)] {
        let mut app = Journey::goose();
        let server = app.origin(tls, None);
        pair(&mut app, &server.url, pin);
        let (toast, error) = rejected(&mut app);
        assert!(app.calls("session/list").is_empty());
        drop(app);
        assert_eq!((server.connections(), server.credentials()), (0, 0));
        assert!(toast.contains("fingerprint"), "{toast}");
        assert!(error.contains("fingerprint"), "{error}");
    }
}

#[test]
fn settings_rejects_an_untrusted_certificate_and_recovers_with_the_matching_fingerprint() {
    for pin in ["", &"00".repeat(32)] {
        let mut app = Journey::goose();
        let server = app.origin(true, None);
        pair(&mut app, &server.url, pin);
        let (toast, error) = rejected(&mut app);
        assert_eq!(server.credentials(), 0);
        assert!(server.connections() >= 2);
        assert!(toast.starts_with("Unreachable:"), "{toast}");
        assert!(error.contains("certificate"), "{error}");
        if !pin.is_empty() {
            assert!(toast.contains("fingerprint mismatch"), "{toast}");
            assert!(error.contains("fingerprint mismatch"), "{error}");
        }
        app.type_text("AA:BB:CC:…", PIN);
        accepted(app, &server);
    }
}

#[test]
fn settings_reports_a_rejected_secret_and_recovers_after_correction() {
    for wrong in ["synthetic-unauthorized", "synthetic-forbidden"] {
        let mut app = Journey::goose();
        let server = app.origin(true, None);
        pair(&mut app, &server.url, PIN);
        app.type_text("GOOSE_SERVER__SECRET_KEY value", wrong);
        let (toast, error) = rejected(&mut app);
        assert_eq!(server.credentials(), 2);
        assert!(toast.contains("secret key was rejected"), "{toast}");
        assert!(error.contains("authentication failed"), "{error}");
        app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
        accepted(app, &server);
    }
}

#[test]
fn settings_recovers_after_an_unavailable_server() {
    let mut app = Journey::goose();
    let server = app.origin(true, None);
    pair(&mut app, "https://127.0.0.1:1", PIN);
    let (toast, error) = rejected(&mut app);
    assert!(toast.starts_with("Unreachable:"), "{toast}");
    assert!(error.starts_with("connection failed:"), "{error}");
    let empty_fields = app.visible_count("", "value=\"\"");
    assert_eq!(app.visible_count("", "value=\"synthetic-secret\""), 1);
    app.type_text("https://goose-box.tailnet-name.ts.net", &server.url);
    assert_eq!(app.visible_count("", "value=\"synthetic-secret\""), 0);
    assert_eq!(app.visible_count("", "value=\"\""), empty_fields + 1);
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    accepted(app, &server);
}

#[test]
fn settings_refuses_to_follow_an_authenticated_redirect() {
    let mut app = Journey::goose();
    let target = app.origin(true, None);
    let server = app.origin(true, Some(&target));
    pair(&mut app, &server.url, PIN);
    let (toast, error) = rejected(&mut app);
    assert!(app.calls("session/list").is_empty());
    drop(app);
    assert_eq!(server.credentials(), 2);
    assert_eq!((target.connections(), target.credentials()), (0, 0));
    assert!(toast.contains("307"), "{toast}");
    assert!(error.contains("307"), "{error}");
}

#[test]
fn attachments_keep_owner_and_limits() {
    use super::attachments::{check_limits, Destination};

    let open = || {
        let mut app = connect(Journey::goose());
        let mut load = app.hold("session/load");
        app.tap("", "A");
        app.received(&mut load);
        app.release_and_wait(load);
        app
    };
    check_limits(open, Destination::Goose("A"));

    let mut app = open();
    let ready = app.pick_file("ready.txt");
    app.finish_pick(&ready);
    assert!(app.visible("ready.txt"));
    let late = app.pick_file("late.txt");
    app.open_chats();
    app.tap("", "New chat");
    assert!(app.wait_for("Session"));
    assert!(app.calls("session/prompt").is_empty());
    app.type_text("Message goose…", "Other chat");
    Destination::Goose("created").check_late_pick(app, &late);
}
