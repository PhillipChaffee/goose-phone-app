mod actions;
mod drafts;
mod navigation;
mod replay;

use crate::support::{
    extensions::listed,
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

const LIST: &str = "_goose/unstable/config/extensions/list";
const WRITE: &str = "_goose/unstable/config/upsert";
const ADD: &str = "_goose/unstable/config/extensions/add";
const ENABLE: &str = "_goose/unstable/config/extensions/set-enabled";
const START: &str = "_goose/unstable/session/extensions/add";

fn browse_extension() -> Journey {
    let mut app = connect(Journey::extensions());
    let mut list = app.hold(LIST);
    app.visit_root("Extensions");
    app.received(&mut list);
    app.reply(list, Ok(json!({"extensions":[]})));
    assert!(app.wait_for("No extensions configured yet."));
    app.tap("", "Add extension");
    app.tap("", "Sample");
    assert!(app.visible("Reads notes."));
    assert!(app.visible("read-notes"));
    app
}

#[test]
fn dismissing_add_keeps_the_extension_list_failure() {
    let mut app = connect(Journey::extensions());
    let mut list = app.hold(LIST);
    app.visit_root("Extensions");
    app.received(&mut list);
    app.reply(list, Err(json!({"code":-32603,"message":"retry later"})));
    assert!(app.wait_for("retry later"));
    app.tap("", "Add extension");
    assert!(app.visible("Add an extension"));
    app.tap("", "class=\"modal-backdrop\"");
    assert!(!app.visible("Add an extension"));
    assert!(app.visible("retry later"));
    assert!(!app.visible("No extensions configured yet."));
    drop(app);
}

#[test]
fn partial_extension_setup_is_retryable() {
    extension_setup_waits_for_startup();
    extension_setup_validates_before_writing();
    extension_setup_retries_only_the_rejected_secret();
    extension_setup_reconciles_uncertain_configuration();
    extension_setup_retries_verification_before_enabling();
    extension_setup_retries_startup_without_reconfiguring();
}

fn extension_setup_validates_before_writing() {
    let mut app = browse_extension();
    app.type_text("SAMPLE_USER", "synthetic-user");
    // Deliver the action even though the browser normally disables the button.
    app.tap("", "Connect");
    app.round_trip();
    let writes_for_incomplete_input = app.calls(WRITE).len();
    assert_eq!(writes_for_incomplete_input, 0);
    assert!(app.calls(ADD).is_empty());
    assert!(app.setup_error().contains("SAMPLE_TOKEN"));
    app.type_text("SAMPLE_TOKEN", "synthetic-key-value");
    complete_setup(&mut app);
    drop(app);
}

fn fill_extension() -> Journey {
    let mut app = browse_extension();
    app.type_text("SAMPLE_USER", "synthetic-user");
    app.type_text("SAMPLE_TOKEN", "synthetic-key-value");
    app
}

fn complete_setup(app: &mut Journey) {
    let mut start = app.hold(START);
    app.tap("", "Connect");
    assert_eq!(app.received(&mut start)["sessionId"], "created");
    let connected_before_start = app.visible("Sample connected");
    assert!(!connected_before_start);
    let mut list = app.hold(LIST);
    app.release_and_wait(start);
    app.received(&mut list);
    app.reply(list, Ok(listed(true)));
    assert!(app.wait_for("Sample connected"));
    assert!(app.visible("On · Local command"));
    assert!(!app.visible("SAMPLE_TOKEN"));
    let deleted_credentials = app.calls("_goose/unstable/config/delete").len();
    assert_eq!(deleted_credentials, 0);
    assert!(app
        .calls("_goose/unstable/config/read")
        .iter()
        .all(|p| !matches!(p["key"].as_str(), Some("SAMPLE_USER" | "SAMPLE_TOKEN"))));
}

fn extension_setup_waits_for_startup() {
    let mut app = fill_extension();
    complete_setup(&mut app);
    assert_eq!(
        app.calls(WRITE),
        [
            json!({"key":"SAMPLE_USER","value":"synthetic-user","isSecret":true}),
            json!({"key":"SAMPLE_TOKEN","value":"synthetic-key-value","isSecret":true}),
        ]
    );
    let adds = app.calls(ADD);
    drop(app);
    assert_eq!(adds.len(), 1);
    assert_eq!(adds[0]["enabled"], false);
    assert_eq!(
        adds[0]["extension"]["available_tools"],
        json!(["read-notes"])
    );
}

fn toggle_after_recovery(mut app: Journey) {
    for (action, enabled, state) in [
        ("Disable", false, "Off · Local command"),
        ("Enable", true, "On · Local command"),
    ] {
        let mut list = app.hold(LIST);
        app.tap("", action);
        app.received(&mut list);
        app.reply(list, Ok(listed(enabled)));
        assert!(app.wait_for(state));
    }
    assert_eq!(
        app.calls(ENABLE),
        [
            json!({"configKey":"stored-sample","enabled":true}),
            json!({"configKey":"stored-sample","enabled":false}),
            json!({"configKey":"stored-sample","enabled":true}),
        ]
    );
    app.refresh_feature("extensions");
    assert!(app.wait_for("Off · Local command"));
}

fn fail_extension_setup(method: &str, expected: &str) -> Journey {
    let mut app = fill_extension();
    let first = (method == WRITE).then(|| app.hold(WRITE));
    let mut failed = app.hold(method);
    app.tap("", "Connect");
    if let Some(mut first) = first {
        assert_eq!(app.received(&mut first)["key"], "SAMPLE_USER");
        app.release_and_wait(first);
    }
    let params = app.received(&mut failed);
    if method == WRITE {
        assert_eq!(params["key"], "SAMPLE_TOKEN");
        let writes_before_second_failure = app.calls(WRITE).len();
        assert_eq!(writes_before_second_failure, 2);
    }
    let mut reread = app.hold(LIST);
    app.reply(
        failed,
        Err(json!({"code":-32603,"message":"synthetic-key-value"})),
    );
    app.received(&mut reread);
    let current = match method {
        WRITE | ADD => json!({"extensions":[]}),
        _ => listed(method == START),
    };
    app.reply(reread, Ok(current));
    app.round_trip();
    let error_text = app.setup_error();
    assert!(!error_text.contains("synthetic-key-value"));
    assert!(error_text.contains(expected), "{method}: {error_text}");
    assert!(!app.visible("Sample connected"));
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), usize::from(method != WRITE));
    assert_eq!(app.calls(ENABLE).len(), usize::from(method == START));
    assert_eq!(app.calls(START).len(), usize::from(method == START));
    if method == START {
        assert!(app.visible("On · Local command"));
    }
    app
}

fn extension_setup_retries_only_the_rejected_secret() {
    let mut app = fail_extension_setup(WRITE, "Could not store SAMPLE_TOKEN");
    app.type_text("SAMPLE_TOKEN", "corrected");
    complete_setup(&mut app);
    let writes = app.calls(WRITE);
    assert_eq!(writes.len(), 3);
    assert_eq!(
        writes[2],
        json!({"key":"SAMPLE_TOKEN","value":"corrected","isSecret":true})
    );
    assert_eq!(app.calls(ADD).len(), 1);
}

fn extension_setup_reconciles_uncertain_configuration() {
    let mut app = fail_extension_setup(ADD, "Could not add Sample");
    // A delayed commit is visible when the user retries.
    complete_setup(&mut app);
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(ENABLE).len(), 1);
}

fn extension_setup_retries_verification_before_enabling() {
    let mut app = fail_extension_setup(LIST, "Could not verify Sample");
    complete_setup(&mut app);
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(ENABLE).len(), 1);
}

fn extension_setup_retries_startup_without_reconfiguring() {
    let mut app = fail_extension_setup(START, "Sample is configured, but would not start");
    complete_setup(&mut app);
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(ENABLE).len(), 1);
    assert_eq!(app.calls(START).len(), 2);
    toggle_after_recovery(app);
}

#[test]
fn extension_retry_only_replaces_an_edited_credential_after_startup_failure() {
    let mut app = fail_extension_setup(START, "Sample is configured, but would not start");
    app.type_text("SAMPLE_USER", "corrected");
    complete_setup(&mut app);
    let writes = app.calls(WRITE);
    assert_eq!(writes.len(), 3);
    assert_eq!(
        writes[2],
        json!({"key":"SAMPLE_USER","value":"corrected","isSecret":true})
    );
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(ENABLE).len(), 1);
}

#[test]
fn extension_retry_reconfigures_only_when_the_write_did_not_land() {
    let mut app = fail_extension_setup(ADD, "Could not add Sample");
    let mut list = app.hold(LIST);
    let mut start = app.hold(START);
    app.tap("", "Connect");
    app.received(&mut list);
    assert_eq!(app.calls(ADD).len(), 1);
    app.reply(list, Ok(json!({"extensions":[]})));
    app.received(&mut start);
    app.release_and_wait(start);
    assert!(app.wait_for("Sample connected"));
    assert!(app.visible("Off · Local command"));
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), 2);
    assert_eq!(app.calls(ENABLE).len(), 1);
}

#[test]
fn extension_retry_refuses_replacement_service_and_unverified_tools() {
    let mut app = fail_extension_setup(LIST, "Could not verify Sample");
    for field in ["command", "available_tools"] {
        let mut list = app.hold(LIST);
        app.tap("", "Connect");
        app.received(&mut list);
        let mut changed = listed(false);
        let extension = &mut changed["extensions"][0]["extension"];
        if field == "command" {
            extension["server"]["command"] = json!("other");
        } else {
            extension["available_tools"] = json!(["synthetic-key-value"]);
        }
        app.reply(list, Ok(changed));
        app.round_trip();
        assert!(app.setup_error().contains("Could not verify Sample"));
        assert!(!app.setup_error().contains("synthetic-key-value"));
        assert!(app.calls(ENABLE).is_empty());
        assert!(app.calls(START).is_empty());
    }
    complete_setup(&mut app);
    assert_eq!(app.calls(ADD).len(), 1);
}

#[test]
fn extension_setup_retires_on_server_switch() {
    let mut app = fill_extension();
    let mut first = app.hold(WRITE);
    app.tap("", "Connect");
    app.received(&mut first);
    let old = app.defer_close();
    let next = app.features_endpoint();
    app.visit_root("Settings");
    app.type_text("https://goose-box.tailnet-name.ts.net", &next);
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-b");
    app.tap("", "Reconnect");
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    app.reply_on(&old, first, Ok(json!({})));
    assert_eq!(old.calls(WRITE).len(), 1);
    assert!(app.calls(WRITE).is_empty());
    assert_eq!(app.calls(LIST).len(), 1);
    assert!(!app.visible("SAMPLE_USER"));
    assert!(!app.visible("Sample connected"));
    drop(app);
}

#[test]
fn extension_reconnect_at_startup_preserves_acknowledged_writes() {
    let mut app = fill_extension();
    let mut startup = app.hold(START);
    app.tap("", "Connect");
    app.received(&mut startup);
    let old = app.defer_close();
    let reconnect = app.start_dial("synthetic-secret");
    assert!(app.finish_dial(reconnect));
    assert!(app.wait_for("Off · Local command"));
    app.reply_on(&old, startup, Ok(json!({})));
    assert!(app.visible("SAMPLE_TOKEN"));
    assert!(!app.visible("Sample connected"));
    complete_setup(&mut app);
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(ENABLE).len(), 1);
    assert_eq!(app.calls(START).len(), 2);
    drop(app);
}

#[test]
fn extension_reconnect_during_final_refresh_keeps_the_startup_result() {
    let mut app = fill_extension();
    let mut startup = app.hold(START);
    app.tap("", "Connect");
    app.received(&mut startup);
    let mut list = app.hold(LIST);
    app.release_and_wait(startup);
    app.received(&mut list);
    let old = app.defer_close();
    let reconnect = app.start_dial("synthetic-secret");
    assert!(app.finish_dial(reconnect));
    assert!(app.wait_for("Off · Local command"));
    app.reply_on(&old, list, Ok(listed(true)));
    assert!(!app.visible("SAMPLE_TOKEN"));
    assert!(app.visible("Off · Local command"));
    assert_eq!(app.calls(START).len(), 1);
    drop(app);
}

#[test]
fn extension_retry_checks_the_current_service_before_replacing_a_secret() {
    let mut app = fail_extension_setup(START, "Sample is configured, but would not start");
    app.type_text("SAMPLE_TOKEN", "corrected");
    for key in ["command", "permissions", "socket"] {
        let mut list = app.hold(LIST);
        app.tap("", "Connect");
        app.received(&mut list);
        let mut changed = listed(true);
        let extension = &mut changed["extensions"][0]["extension"];
        match key {
            "command" => extension["server"]["command"] = json!("other"),
            "permissions" => extension["available_tools"] = json!(["other"]),
            _ => extension["socket"] = json!("/tmp/other.sock"),
        }
        app.reply(list, Ok(changed));
        app.round_trip();
        assert_eq!(app.calls(WRITE).len(), 2, "{key}");
        assert_eq!(app.calls(START).len(), 1);
        assert!(app.setup_error().contains("Could not verify Sample"));
    }
    complete_setup(&mut app);
    assert_eq!(app.calls(WRITE).len(), 3);
    assert_eq!(app.calls(WRITE)[2]["value"], "corrected");
}

#[test]
fn extension_retry_waits_for_a_clean_list_before_repeating_an_add() {
    let mut app = fail_extension_setup(ADD, "Could not add Sample");
    let mut list = app.hold(LIST);
    app.tap("", "Connect");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"extensions":[],"warnings":["cannot parse sample"]})),
    );
    app.round_trip();
    assert_eq!(app.calls(ADD).len(), 1);
    assert!(app.calls(ENABLE).is_empty());
    assert!(app.setup_error().contains("Could not verify Sample"));
    complete_setup(&mut app);
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(WRITE).len(), 2);
}

#[test]
fn extension_reconnect_after_secret_ack_retries_only_the_pending_secret() {
    let mut app = fill_extension();
    let mut first = app.hold(WRITE);
    let mut second = app.hold(WRITE);
    app.tap("", "Connect");
    assert_eq!(app.received(&mut first)["key"], "SAMPLE_USER");
    app.release_and_wait(first);
    assert_eq!(app.received(&mut second)["key"], "SAMPLE_TOKEN");
    let old = app.defer_close();
    let reconnect = app.start_dial("synthetic-secret");
    assert!(app.finish_dial(reconnect));
    assert!(app.wait_for("Off · Local command"));
    app.reply_on(&old, second, Ok(json!({})));
    assert!(app.calls(ADD).is_empty());
    complete_setup(&mut app);
    let writes = app.calls(WRITE);
    drop(app);
    assert_eq!(writes.len(), 3);
    assert_eq!(writes[2]["key"], "SAMPLE_TOKEN");
}

#[test]
fn extension_reconnect_during_cleanup_keeps_the_successful_start() {
    let mut app = fill_extension();
    let mut cleanup = app.hold("session/delete");
    app.tap("", "Connect");
    assert_eq!(app.received(&mut cleanup), json!({"sessionId":"created"}));
    assert_eq!(app.calls(START).len(), 1);
    let old = app.defer_close();
    let reconnect = app.start_dial("synthetic-secret");
    assert!(app.finish_dial(reconnect));
    assert!(app.wait_for("Off · Local command"));
    app.reply_on(&old, cleanup, Ok(json!({})));
    // Exercise the retry if the interrupted cleanup has reopened the form.
    if app.visible("SAMPLE_TOKEN") {
        complete_setup(&mut app);
    }
    assert_eq!(app.calls(START).len(), 1);
    assert_eq!(
        app.calls("session/delete"),
        [json!({"sessionId":"created"})]
    );
    assert_eq!(app.calls(WRITE).len(), 2);
    assert_eq!(app.calls(ADD).len(), 1);
    assert_eq!(app.calls(ENABLE).len(), 1);
    assert!(!app.visible("SAMPLE_TOKEN"));
    assert!(app.visible("Off · Local command"));
    drop(app);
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

pub(super) fn chat_app(mut app: Journey) -> Journey {
    let url = app.url();
    pair(&mut app, &url, "");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("second"));
    app
}

#[test]
fn blank_chat_clears_only_after_creation() {
    let mut app = chat_app(Journey::chat_start());
    app.tap("", "original");
    app.type_text("Message goose…", "keep me");
    let pick = app.pick_file("a.txt");
    app.finish_pick(&pick);
    let mut creation = app.hold("session/new");
    app.tap("", "New chat");
    app.received(&mut creation);
    assert_eq!(app.draft(), "keep me");
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
    app.release_and_wait(creation);
    assert!(app.visible("New chat"));
    let blank_text = app.draft();
    let blank_files = app.visible_count("", "Remove a.txt");
    assert_eq!((blank_text, blank_files), (String::new(), 0));
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod desktop {
    mod first_model;

    use super::*;

    fn desktop_app() -> Journey {
        let mut app = chat_app(Journey::desktop_home());
        assert!(app.wait_for("default"));
        app.tap("", "Model");
        assert!(app.wait_for("Picked"));
        app.tap("", "Picked");
        app.type_text("Ask goose anything…", "keep me");
        app
    }

    fn model_refused() -> Result<serde_json::Value, serde_json::Value> {
        Err(json!({"code":-32602,"message":"unknown model"}))
    }

    #[test]
    fn first_send_keeps_the_created_session() {
        for (response, navigate) in [
            (Ok(crate::support::chat_start::model_reply("picked")), false),
            (model_refused(), false),
            (model_refused(), true),
            (Ok(crate::support::chat_start::model_reply("picked")), true),
        ] {
            let mut app = desktop_app();
            let mut selection = app.hold("session/set_config_option");
            let mut prompt = app.hold("session/prompt");
            app.tap("", "Start a chat");
            assert_eq!(
                app.received(&mut selection),
                json!({"sessionId":"s_new","configId":"model","type":"id","value":"picked"})
            );
            assert_eq!(app.calls("session/new").len(), 1);
            assert!(app.calls("session/prompt").is_empty());
            if navigate {
                app.tap("", "second");
                assert!(app.wait_for("second model"));
                app.type_text("Message goose…", "B");
            }
            let refused = response.is_err();
            app.reply(selection, response);
            assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
            if refused {
                assert!(app.visible("Could not start on picked: unknown model"));
            }
            if navigate {
                let second_draft = app.draft();
                assert_eq!(second_draft, "B");
                assert!(app.visible("second model"));
                assert!(!app.visible("keep me"));
                assert_eq!(app.visible_count("", "Send"), 1);
            }
            app.release_and_wait(prompt);
            let prompts = app.calls("session/prompt");
            drop(app);
            let model_refusal_targets: Vec<_> = prompts.iter().map(|p| &p["sessionId"]).collect();
            assert_eq!(model_refusal_targets, ["s_new"]);
            assert_eq!(
                prompts[0]["prompt"],
                json!([{"type":"text","text":"keep me"}])
            );
        }
    }

    #[test]
    fn refused_desktop_create_protects_new_input_and_recovers_the_original() {
        for newer in [false, true] {
            let mut app = desktop_app();
            let mut creation = app.hold("session/new");
            app.tap("", "Start a chat");
            app.received(&mut creation);
            if newer {
                app.type_text("Ask goose anything…", "newer");
            }
            app.reply(creation, Err(json!({"code":-32000,"message":"refused"})));
            assert!(app.visible("Failed to create session: refused"));
            assert!(app.calls("session/prompt").is_empty());
            if newer {
                assert_eq!(app.visible_count("", r#"value="newer""#), 1);
                app.tap("", "Restore unsent message");
                assert_eq!(app.visible_count("", r#"value="keep me""#), 1);
                app.tap("", "Restore unsent message");
                assert_eq!(app.visible_count("", r#"value="newer""#), 1);
                continue;
            }
            assert_eq!(app.visible_count("", r#"value="keep me""#), 1);
        }
    }

    #[test]
    fn delayed_create_keeps_the_second_chat_open() {
        let mut app = desktop_app();
        let mut creation = app.hold("session/new");
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Start a chat");
        app.received(&mut creation);
        app.tap("", r#"title="second""#);
        assert!(app.wait_for("second model"));
        app.type_text("Message goose…", "B");
        app.release_and_wait(creation);
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        assert_eq!(app.draft(), "B");
        assert!(app.visible("second model"));
        app.release_and_wait(prompt);
    }

    #[test]
    fn interrupted_model_selection_recovers_the_unsent_message() {
        for (key, expected_draft) in [("synthetic-secret", "keep me"), ("another-account", "")] {
            let mut app = desktop_app();
            let mut selection = app.hold("session/set_config_option");
            app.tap("", "Start a chat");
            app.received(&mut selection);
            let old = app.defer_close();
            let reconnect = app.start_dial(key);
            assert!(app.finish_dial(reconnect));
            app.reply_on(
                &old,
                selection,
                Ok(crate::support::chat_start::model_reply("picked")),
            );
            assert_eq!(app.draft(), expected_draft);
            assert_eq!(app.visible_count("", "Restore unsent message"), 0);
            assert!(app.calls("session/prompt").is_empty());
            drop(app);
        }
    }

    #[test]
    fn model_selection_reserves_the_first_turn_even_after_reopening() {
        for reopen in [false, true] {
            for response in [
                Ok(crate::support::chat_start::model_reply("picked")),
                model_refused(),
            ] {
                let mut app = desktop_app();
                let mut selection = app.hold("session/set_config_option");
                app.tap("", "Start a chat");
                assert_eq!(app.received(&mut selection)["sessionId"], "s_new");
                if reopen {
                    app.tap("", "second");
                    assert!(app.wait_for("second model"));
                    open_first_chat(&mut app);
                }
                app.type_text("Message goose…", "follow-up");
                // The mounted driver can call a disabled control. Both the
                // control and the action must keep this draft in place.
                app.tap("", "Send");
                app.round_trip();
                assert_eq!(app.calls("session/prompt"), Vec::<serde_json::Value>::new());
                assert_eq!(app.draft(), "follow-up");
                let mut first = app.hold("session/prompt");
                app.reply(selection, response);
                assert_eq!(
                    app.received(&mut first),
                    json!({
                        "sessionId":"s_new","prompt":[{"type":"text","text":"keep me"}]
                    })
                );
                assert_eq!(app.visible_count("", "Stop"), 1);
                assert_eq!(app.draft(), "follow-up");
                app.release_and_wait(first);
                let mut next = app.hold("session/prompt");
                app.tap("", "Send");
                assert_eq!(
                    app.received(&mut next),
                    json!({
                        "sessionId":"s_new","prompt":[{"type":"text","text":"follow-up"}]
                    })
                );
                app.release_and_wait(next);
                assert_eq!(app.calls("session/prompt").len(), 2);
            }
        }
    }

    #[test]
    fn an_unlisted_first_prompt_can_be_recovered_when_load_fails() {
        let mut app = desktop_app();
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Start a chat");
        app.received(&mut prompt);
        app.tap("", "second");
        assert!(app.wait_for("second model"));
        app.reply(
            prompt,
            Err(json!({"code":-32000,"message":"session unavailable"})),
        );
        app.refresh_goose();
        assert_eq!(app.visible_count("", "Draft · s_new"), 1);
        let mut load = app.hold("session/load");
        app.tap("", "Draft · s_new");
        app.received(&mut load);
        app.reply(
            load,
            Err(json!({"code":-32000,"message":"session unavailable"})),
        );
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), "keep me");
        app.open_chats();
        let mut other = app.hold("session/new");
        app.tap("", "New chat");
        app.received(&mut other);
        app.reply(other, Ok(json!({"sessionId":"another"})));
        assert_eq!(app.draft(), "");
        open_first_chat(&mut app);
        assert_eq!(app.draft(), "keep me");
        assert_eq!(app.calls("session/prompt").len(), 1);
    }

    #[test]
    fn deleting_the_reserved_chat_retires_its_late_model_reply() {
        let mut app = desktop_app();
        let mut selection = app.hold("session/set_config_option");
        app.tap("", "Start a chat");
        app.received(&mut selection);
        app.tap("", "More");
        app.tap("", "Delete chat");
        let mut delete = app.hold("session/delete");
        app.tap("Delete this chat?", "Delete");
        assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
        app.release_and_wait(delete);
        app.reply(selection, model_refused());
        app.round_trip();
        assert!(app.calls("session/prompt").is_empty());
        assert_eq!(app.visible_count("", "Draft · s_new"), 0);
        drop(app);
    }

    #[test]
    fn refused_first_prompt_recovers_only_on_its_own_session() {
        let mut app = desktop_app();
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Start a chat");
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        app.tap("", "second");
        assert!(app.wait_for("second model"));
        app.type_text("Message goose…", "B");
        app.reply(prompt, Err(json!({"code":-32000,"message":"refused"})));
        assert_eq!(app.draft(), "B");
        assert_eq!(app.visible_count("", "Restore unsent message"), 0);
        open_first_chat(&mut app);
        app.tap("", "Restore unsent message");
        assert_eq!(app.draft(), "keep me");
        assert_eq!(app.calls("session/prompt").len(), 1);
    }
}

#[test]
fn reopening_a_chat_without_history_keeps_its_tray() {
    let mut app = chat_app(Journey::chat_start());
    app.tap("", "original");
    app.type_text("Message goose…", "keep me");
    let pick = app.pick_file("a.txt");
    app.finish_pick(&pick);
    app.open_chats();
    app.tap("", "original");
    assert_eq!(app.draft(), "keep me");
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
}

pub(super) fn open_first_chat(app: &mut Journey) {
    // Goose only lists sessions containing messages. The fixture lists
    // original and second, never the still-empty s_new.
    app.refresh_goose();
    assert_eq!(app.visible_count("", "Draft · s_new"), 1);
    let mut load = app.hold("session/load");
    app.tap("", "Draft · s_new");
    assert_eq!(
        app.received(&mut load),
        json!({
            "sessionId":"s_new","cwd":"/demo","mcpServers":[]
        })
    );
    app.release_and_wait(load);
}
