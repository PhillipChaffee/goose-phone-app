mod permissions;
mod session_settings;
mod standalone;
use crate::support::Journey;
use serde_json::json;

const KEY: &str = "GOOSE_SERVER__SECRET_KEY value";
const URL: &str = "https://goose-box.tailnet-name.ts.net";

fn connected_goose() -> Journey {
    let mut app = Journey::goose_accounts();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-a");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    app
}

#[test]
fn replacement_never_exposes_previous_account() {
    replace_goose(false);
}

#[test]
fn replacement_on_another_endpoint_loads_the_new_accounts_history() {
    replace_goose(true);
}

fn replace_goose(change_endpoint: bool) {
    let mut app = connected_goose();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.type_text("Message goose…", "A draft");
    assert_eq!(app.draft(), "A draft");
    app.open_settings();
    if change_endpoint {
        let other = app.second_endpoint();
        app.type_text(URL, &other);
    }
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for("B chat"));
    assert_eq!(app.titles(), ["B chat"]);
    app.tap("", "B chat");
    app.round_trip();
    let loads = app.calls("B/session/load");
    let ids: Vec<_> = loads.iter().map(|p| &p["sessionId"]).collect();
    assert_eq!(ids, ["chat_1"]);
    assert!(!app.history_visible("A-only"));
    assert_eq!(app.draft(), "");
    assert!(app.wait_for_history("B-only"));
    drop(app);
}

#[test]
fn invalid_pin_blocks_refresh_to_previous_account() {
    let mut app = connected_goose();
    app.open_settings();
    app.type_text(KEY, "synthetic-b");
    app.type_text("AA:BB:CC:…", "11");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Save & Connect"));
    let before = app.calls("A/session/list").len();
    app.refresh_goose();
    assert_eq!(app.calls("A/session/list").len() - before, 0);
}

#[test]
fn refused_replacement_does_not_commit_settings_or_refresh_a() {
    let mut app = connected_goose();
    app.open_settings();
    let saved = app.saved_settings();
    assert!(saved.is_some());
    app.type_text(KEY, "synthetic-refused");
    app.type_text("/home/you/projects", "/refused");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Save & Connect"));
    let before = app.calls("A/session/list").len();
    app.refresh_goose();
    assert_eq!(app.calls("A/session/list").len() - before, 0);
    assert!(app.saved_settings().eq(&saved));
    drop(app);
}

#[test]
fn older_connection_finishing_last_cannot_replace_newer_account() {
    let mut app = Journey::goose_accounts();
    let mut first = app.hold("A/initialize");
    let a = app.start_dial("synthetic-a");
    app.received(&mut first);
    let b = app.start_dial("synthetic-b");
    assert!(app.finish_dial(b));
    first.release();
    let accepted = app.finish_dial(a);
    app.refresh_goose();
    assert_eq!(app.calls("A/session/list").len(), 0);
    assert_eq!(app.calls("B/session/list").len(), 1);
    assert!(!accepted);
}

#[test]
fn testing_a_draft_endpoint_keeps_saved_and_active_settings() {
    let mut app = connected_goose();
    app.open_settings();
    let saved = app.saved_settings();
    assert!(saved
        .as_ref()
        .is_some_and(|s| s["server_url"] == app.url() && !s.to_string().contains("synthetic-")));
    app.type_text(URL, &app.probe_target_b());
    app.type_text(KEY, "synthetic-b");
    app.type_text("/home/you/projects", "/other");
    app.tap("", "Test connection");
    assert!(app.wait_for("Server reachable, secret accepted ✓"));
    app.open_chats();
    app.tap("", "New chat");
    app.round_trip();
    let calls = app.calls("A/session/new");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["cwd"], "/demo");
    assert!(app.saved_settings().eq(&saved));
    drop(app);
}

#[test]
fn legacy_goose_settings_restore_without_credentials() {
    let (mut app, _) = Journey::legacy_goose();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B chat"));
    app.tap("", "New chat");
    app.round_trip();
    let calls = app.calls("B/session/new");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["cwd"], "/legacy/work");
    app.relaunch();
    assert!(app
        .saved_settings()
        .is_some_and(|settings| settings["server_url"] == app.url()
            && settings["working_dir"] == "/legacy/work"
            && settings.get("secret_key").is_none()
            && settings.get("code_password").is_none()
            && !settings.to_string().contains("synthetic-")));
    drop(app);
}

#[test]
fn restart_preserves_unowned_journal_without_reporting_it_on_b() {
    let (mut app, bytes) = Journey::legacy_goose();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B chat"));
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    let notices = app.visible_count("", "Dismiss");
    app.relaunch();
    assert_eq!((notices, app.journal_matches(&bytes)), (0, true));
}

#[test]
fn reconnect_in_the_same_login_preserves_the_live_draft() {
    let mut app = connected_goose();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    app.type_text("Message goose…", "A draft");
    app.open_settings();
    app.tap("", "Reconnect");
    assert!(app.wait_for("A chat"));
    app.tap("", "A chat");
    app.round_trip();
    assert_eq!(app.calls("A/initialize").len(), 2);
    assert_eq!(app.draft(), "A draft");
    assert!(app.wait_for_history("A-only"));
    drop(app);
}

#[test]
fn explicit_disconnect_ends_the_live_scope_even_with_identical_settings() {
    let mut app = connected_goose();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    app.type_text("Message goose…", "A draft");
    app.open_settings();
    app.tap("", "Disconnect");
    assert!(app.wait_for("Save & Connect"));
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    app.tap("", "A chat");
    app.round_trip();
    assert_eq!(app.draft(), "");
    assert_eq!(app.calls("A/session/load").len(), 2);
}

#[test]
fn interrupted_permission_stays_with_a_after_failed_replacement_then_b() {
    let mut app = connected_goose();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    let mut replay = app.hold("A/session/load");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    assert_eq!(app.received(&mut replay)["sessionId"], "chat_1");
    replay.release();
    assert!(app.wait_for("Dismiss"));
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    assert_eq!(app.calls("A/initialize").len(), 2);
    assert_eq!(app.visible_count("", "Dismiss"), 1);
    app.open_settings();
    app.type_text(KEY, "synthetic-refused");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Save & Connect"));
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B chat"));
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    assert_eq!(app.visible_count("", "Dismiss"), 0);
}

fn pair_with_manager(app: &mut crate::support::Journey, manager: &crate::support::Manager) {
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
}

fn change_manager(
    app: &mut crate::support::Journey,
    manager: &crate::support::Manager,
    action: &str,
) {
    app.visit_root("Settings");
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", action);
    if action == "Save & Connect" {
        assert!(app.wait_for("B"));
    } else {
        assert!(app.wait_for("Second chat"));
    }
    app.visit_root("Code");
    assert!(app.wait_for("Second chat"), "manager B did not replace A");
}

#[test]
fn code_password_change_isolates_live_work_at_the_same_url() {
    let mut app = crate::support::Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Deny"));
    let goose_lists = app.calls("session/list");
    let mut chats = manager.hold("GET /api/chats");
    app.refresh_code_list();
    app.received(&mut chats);
    let mut pulls = manager.hold("GET /api/chats/notes-1/pulls");
    let mut models = manager.hold("GET /chat/notes-1/config/providers");
    app.tap("", "Quickstart");
    app.received(&mut pulls);
    assert!(app.wait_for_bubble("A-only"));
    app.type_text("Message the code agent…", "A draft");
    app.tap("", "Session settings");
    app.received(&mut models);
    change_manager(&mut app, &manager, "Reconnect");
    let mut wake = manager.hold("GET /chat/notes-1/session");
    app.tap("", "Second chat");
    app.received(&mut wake);
    assert!(!app.bubble_visible("A-only"));
    assert_eq!(app.draft(), "");
    wake.release();
    assert!(app.wait_for_bubble("B-only"));
    app.tap("", "Session settings");
    assert!(app.wait_for("Second model"));
    pulls.release();
    models.release();
    chats.release();
    app.round_trip();
    assert!(!app.visible("First model"));
    assert_eq!(manager.calls("GET /chat/notes-1/session/ses_2/message"), 1);
    app.visit_root("Code");
    assert!(app.visible("Second chat"));
    assert!(!app.visible("Quickstart"));
    assert!(!app.visible("Deny"));
    assert!(app.wait_for("#22 open"));
    assert!(!app.visible("#11 open"));
    assert_eq!(app.calls("session/list"), goose_lists);
    app.visit_root("Chats");
    app.tap("", "B");
    assert!(app.wait_for("B"));
    app.round_trip();
    assert_eq!(app.calls("session/load")[0]["sessionId"], "B");
}

#[test]
fn code_replacement_retires_old_manager_polls() {
    let mut app = crate::support::Journey::goose();
    let first = app.manager();
    let second = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Deny"));
    let mut permissions = first.hold("GET /api/permissions");
    app.refresh_code_list();
    app.received(&mut permissions);
    change_manager(&mut app, &second, "Reconnect");
    let old_requests = first.requests();
    permissions.release();
    let mut refreshed = second.hold("GET /api/chats");
    app.refresh_code_list();
    app.received(&mut refreshed);
    assert!(!app.visible("Deny"));
    refreshed.release();
    app.tap("", "Second chat");
    assert!(app.wait_for_bubble("B-only"));
    assert_eq!(first.requests(), old_requests);
    drop(app);
}

#[test]
fn refused_code_replacement_blocks_old_manager_refresh() {
    let mut app = crate::support::Journey::goose();
    let first = app.manager();
    let refused = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Deny"));
    app.visit_root("Settings");
    app.type_text("https://brain.tailnet-name.ts.net:4300", refused.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-refused");
    let mut health = refused.hold("GET /api/health");
    app.tap("", "Reconnect");
    app.received(&mut health);
    let before = first.requests();
    health.release();
    app.visit_root("Code");
    assert!(app.wait_for("error"));
    app.refresh_code_list();
    app.round_trip();
    assert_eq!(first.requests(), before);
    assert!(!app.visible("Quickstart"));
    assert!(!app.visible("Deny"));
    drop(app);
}

#[test]
fn delayed_code_repository_list_cannot_replace_new_allowlist() {
    let mut app = crate::support::Journey::goose();
    let first = app.manager();
    let second = app.manager();
    let mut repos = first.hold("GET /api/repos");
    pair_with_manager(&mut app, &first);
    app.received(&mut repos);
    change_manager(&mut app, &second, "Reconnect");
    repos.release();
    app.round_trip();
    app.tap("", "New session");
    app.tap("", "Repository");
    assert!(app.wait_for("second"));
    assert!(!app.visible("notes"));
    assert_eq!(first.calls("GET /api/permissions"), 0);
    assert_eq!(second.calls("GET /api/permissions"), 1);
    drop(app);
}

#[test]
fn code_file_pick_stays_with_its_manager() {
    let mut app = crate::support::Journey::goose();
    let first = app.manager();
    let second = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    let file = app.pick_file("first.txt");
    app.finish_pick(&file);
    assert!(app.wait_for("first.txt"));
    let delayed = app.pick_file("delayed.txt");
    assert!(app.wait_for("Reading a file…"));
    change_manager(&mut app, &second, "Reconnect");
    app.tap("", "Second chat");
    assert!(app.wait_for_bubble("B-only"));
    assert!(!app.visible("first.txt"));
    app.finish_pick(&delayed);
    assert!(!app.visible("delayed.txt"));
    assert!(!app.visible("Reading a file…"));
    drop(app);
}

#[test]
fn clearing_both_code_fields_disables_code_independently() {
    let mut app = crate::support::Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Deny"));
    app.visit_root("Settings");
    app.type_text("https://brain.tailnet-name.ts.net:4300", "");
    app.type_text("OPENCODE_SERVER_PASSWORD value", "");
    app.tap("", "Reconnect");
    assert!(app.wait_for("offline"));
    app.refresh_code_list();
    app.round_trip();
    assert_eq!(manager.calls("GET /api/health"), 1);
    assert_eq!(manager.calls("GET /api/chats"), 1);
    assert_eq!(app.calls("session/list").len(), 1);
    drop(app);
}

#[test]
fn code_connection_completing_last_cannot_replace_a_newer_manager() {
    let mut app = crate::support::Journey::goose();
    let first = app.manager();
    let late = app.manager();
    let newest = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    let mut response = late.hold("GET /api/health");
    app.type_text("https://brain.tailnet-name.ts.net:4300", late.url());
    app.tap("", "Reconnect");
    app.received(&mut response);
    app.type_text("https://brain.tailnet-name.ts.net:4300", newest.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Second chat"));
    response.release();
    app.round_trip();
    let mut refresh = newest.hold("GET /api/chats");
    app.refresh_code_list();
    app.received(&mut refresh);
    refresh.release();
    assert!(app.visible("Second chat"));
    assert_eq!(late.calls("GET /api/chats"), 0);
    drop(app);
}

#[test]
fn goose_file_pick_stays_with_its_account() {
    let mut app = connected_goose();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    let file = app.pick_file("first.txt");
    app.finish_pick(&file);
    assert!(app.wait_for("first.txt"));
    let delayed = app.pick_file("delayed.txt");
    assert!(app.wait_for("Reading a file…"));
    app.open_settings();
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for("B chat"));
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    assert!(!app.visible("first.txt"));
    app.finish_pick(&delayed);
    assert!(!app.visible("delayed.txt"));
    assert!(!app.visible("Reading a file…"));
    drop(app);
}

#[test]
fn code_without_a_goose_connection_can_be_replaced() {
    let mut app = Journey::goose();
    let manager = app.manager();
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Second chat"));
    assert!(!app.visible("Quickstart"));
    assert!(app.calls("session/list").is_empty());
    drop(app);
}

#[test]
fn reverting_pending_code_replacement_keeps_a_and_does_not_reconnect_goose() {
    let mut app = Journey::goose();
    let first = app.manager();
    let late = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    let mut pending = late.hold("GET /api/health");
    let url = "https://brain.tailnet-name.ts.net:4300";
    app.type_text(url, late.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", "Reconnect");
    app.received(&mut pending);
    app.type_text(url, first.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Reconnect");
    pending.release();
    assert!(app.wait_for("Quickstart"));
    app.round_trip();
    assert_eq!(app.calls("session/list").len(), 1);
    assert_eq!(late.calls("GET /api/chats"), 0);
    assert!(app
        .saved_settings()
        .is_some_and(|settings| settings["code_server_url"] == first.url()));
    drop(app);
}

#[test]
fn edited_probe_draft_discards_the_old_response() {
    let mut app = Journey::goose();
    let probe = app.goose_probe();
    let mut pending = probe.hold("GET /acp");
    app.type_text(URL, &probe.base_url);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Test connection");
    app.received(&mut pending);
    app.type_text(KEY, "other");
    pending.release();
    assert!(app.wait_for("Test connection"));
    assert!(!app.visible("Server reachable, secret accepted ✓"));
    drop(app);
}

#[test]
fn leaving_settings_cancels_the_pending_probe() {
    let mut app = connected_goose();
    app.open_settings();
    let probe = app.goose_probe();
    let mut pending = probe.hold("GET /acp");
    let mut closed = probe.hold("probe/closed");
    app.type_text(URL, &probe.base_url);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Test connection");
    app.received(&mut pending);
    app.open_chats();
    app.received(&mut closed);
    closed.release();
    pending.release();
    app.round_trip();
    assert!(app.visible("A chat"));
    assert!(!app.visible("Server reachable, secret accepted ✓"));
    drop(app);
}

#[test]
fn resubmitting_saved_code_after_a_refusal_only_reconnects_code() {
    let mut app = Journey::goose();
    let first = app.manager();
    let refused = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    app.type_text("https://brain.tailnet-name.ts.net:4300", refused.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-refused");
    let mut denied = refused.hold("GET /api/health");
    app.tap("", "Reconnect");
    app.received(&mut denied);
    denied.release();
    app.visit_root("Code");
    assert!(app.wait_for("Check Code connection details in Settings."));
    assert_eq!(first.calls("GET /api/health"), 1);
    app.visit_root("Settings");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Quickstart"));
    app.round_trip();
    assert_eq!(first.calls("GET /api/health"), 2);
    assert_eq!(app.calls("session/list").len(), 1);
    drop(app);
}

#[test]
fn code_manager_restart_isolates_equal_chat_ids() {
    let mut app = Journey::goose();
    let a = app.manager();
    let b = app.manager();
    pair_with_manager(&mut app, &a);
    app.visit_root("Code");
    assert!(app.wait_for("Deny"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    assert!(app.wait_for("Diff"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    app.tap("lib.rs", "Mark reviewed");
    assert!(app.wait_for("1 of 2 files reviewed"));
    app.relaunch();
    change_manager(&mut app, &b, "Save & Connect");
    let previous_requests = a.requests();
    let mut wake = b.hold("GET /chat/notes-1/session");
    app.tap("", "Second chat");
    app.received(&mut wake);
    assert!(
        !app.bubble_visible("A-only"),
        "A transcript displayed while B wakes"
    );
    wake.release();
    assert!(app.wait_for_bubble("B-only"));
    assert_eq!(a.requests(), previous_requests);
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    drop(app);
}

#[test]
fn unknown_code_cache_stays_unassigned_and_intact() {
    let mut app = crate::support::Journey::goose();
    let original = app.seed_legacy_code_cache();
    app.relaunch();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    let mut wake = manager.hold("GET /chat/notes-1/session");
    app.tap("", "Quickstart");
    app.received(&mut wake);
    assert!(!app.bubble_visible("Unassigned transcript"));
    wake.release();
    assert!(app.wait_for_bubble("A-only"));
    app.relaunch();
    assert_eq!(app.saved_code_cache(), original);
    drop(app);
}

#[test]
fn goose_reconnect_after_relaunch_recovers_and_dismisses_interrupted_permission() {
    let mut app = connected_goose();
    app.open_settings();
    app.type_text(KEY, "synthetic-refused");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Save & Connect"));
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    let mut interruption = app.hold("A/permission_sent");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    app.received(&mut interruption);
    app.wait_for_saved_request("A-only request");
    for expected in [1, 0] {
        app.relaunch();
        app.assert_no_saved_credentials();
        app.type_text(KEY, "synthetic-a");
        app.tap("", "Save & Connect");
        assert!(app.wait_for("A chat"));
        app.tap("", "A chat");
        assert!(app.wait_for_history("A-only"));
        assert_eq!(app.visible_count("", "Dismiss"), expected);
        if expected == 1 {
            assert!(app.visible("A-only request was waiting on your answer when the app closed. Review the chat before trying again."));
            app.tap("", "Dismiss");
            app.round_trip();
        }
    }
    assert_eq!(app.calls("A/session/prompt").len(), 1);
}

#[test]
fn code_reconnect_after_relaunch_restores_waking_transcript_and_reviewed_patch() {
    let mut app = Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    assert!(app.wait_for("Diff"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    app.tap("lib.rs", "Mark reviewed");
    assert!(app.wait_for("1 of 2 files reviewed"));
    app.relaunch();
    app.assert_no_saved_credentials();
    app.type_text(KEY, "synthetic-secret");
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    let mut wake = manager.hold("GET /chat/notes-1/session");
    app.tap("", "Quickstart");
    app.received(&mut wake);
    assert!(app.bubble_visible("A-only"));
    wake.release();
    assert!(app.wait_for("Diff"));
    app.tap("", "Diff");
    assert!(app.wait_for("1 of 2 files reviewed"));
    drop(app);
}

#[test]
fn unreadable_unassigned_code_cache_is_never_reinitialized() {
    let original = b"partial-cache-file";
    let mut app = Journey::with_unreadable_cache(original);
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.relaunch();
    assert_eq!(app.saved_code_cache(), original);
    drop(app);
}

const CODE_URL: &str = "https://brain.tailnet-name.ts.net:4300";
const PASSWORD: &str = "OPENCODE_SERVER_PASSWORD value";

#[test]
fn returning_to_goose_endpoint_requires_explicit_account_to_recover_notices() {
    let mut app = connected_goose();
    let first = app.url();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    let mut reload = app.hold("A/session/load");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    app.received(&mut reload);
    reload.release();
    assert!(app.wait_for("Dismiss"));
    app.round_trip();
    app.open_settings();
    let second = app.second_endpoint();
    app.type_text(URL, &second);
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Reconnect");
    assert!(app.wait_for("A chat"));
    app.open_settings();
    app.type_text(URL, &first);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for("B chat"));
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    assert_eq!(app.visible_count("", "Dismiss"), 0);
    app.open_settings();
    app.tap("", "Use a different account for Goose");
    app.tap("", "Local account 1");
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Reconnect");
    assert!(app.wait_for("A chat"));
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    assert_eq!(app.visible_count("", "Dismiss"), 1);
}

#[test]
fn returning_to_code_endpoint_does_not_reuse_previous_account() {
    return_to_manager(false);
}

#[test]
fn reconfiguring_cleared_code_does_not_reuse_previous_account() {
    return_to_manager(true);
}

fn return_to_manager(clear: bool) {
    let mut app = Journey::goose();
    let first = app.manager();
    pair_with_manager(&mut app, &first);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    app.tap("lib.rs", "Mark reviewed");
    assert!(app.wait_for("1 of 2 files reviewed"));
    if clear {
        app.visit_root("Settings");
        app.type_text(CODE_URL, "");
        app.type_text(PASSWORD, "");
        app.tap("", "Reconnect");
        assert!(app.wait_for("offline"));
    } else {
        let second = app.manager();
        change_manager(&mut app, &second, "Reconnect");
    }
    change_manager(&mut app, &first, "Reconnect");
    let mut wake = first.hold("GET /chat/notes-1/session");
    app.tap("", "Second chat");
    app.received(&mut wake);
    assert!(!app.bubble_visible("A-only"));
    wake.release();
    assert!(app.wait_for_bubble("B-only"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    drop(app);
}

const UNAVAILABLE: &str =
    "Local recovery is unavailable for this connection. Changes will stay in memory only.";
const UNREADABLE: &[u8] = b"incomplete storage file";

#[test]
fn unreadable_account_directory_is_preserved_during_connection() {
    connect_over_unreadable_goose_file("accounts");
}

#[test]
fn unreadable_scoped_journal_is_preserved_during_connection() {
    connect_over_unreadable_goose_file("lost_asks");
}

#[expect(
    clippy::expect_used,
    reason = "File contents are the preservation contract"
)]
fn connect_over_unreadable_goose_file(resource: &str) {
    let mut app = connected_goose();
    let path = app.account_path(resource);
    std::fs::write(&path, UNREADABLE).expect("interrupted write");
    app.relaunch();
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    assert_eq!(
        std::fs::read(&path).expect("read after connection"),
        UNREADABLE
    );
    assert!(app.visible(UNAVAILABLE));
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    let mut replay = app.hold("A/session/load");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    app.received(&mut replay);
    replay.release();
    assert!(app.wait_for("Dismiss"));
    assert_eq!(
        std::fs::read(&path).expect("read after request"),
        UNREADABLE
    );
    drop(app);
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "File contents are the preservation contract"
)]
fn unreadable_scoped_cache_is_preserved_during_connection() {
    let mut app = Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    let path = app.account_path("code_cache");
    std::fs::write(&path, UNREADABLE).expect("interrupted write");
    app.relaunch();
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.relaunch();
    assert_eq!(std::fs::read(path).expect("read scoped cache"), UNREADABLE);
    drop(app);
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "Advancing file timestamps detects a redundant rewrite"
)]
fn unchanged_reconnect_leaves_account_directory_untouched() {
    let mut app = connected_goose();
    let path = app.account_path("accounts");
    let original = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_hours(24);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("directory file")
        .set_modified(original)
        .expect("timestamp");
    app.open_settings();
    app.tap("", "Reconnect");
    assert!(app.wait_for("A chat"));
    assert_eq!(
        std::fs::metadata(&path)
            .expect("directory file")
            .modified()
            .expect("last write"),
        original
    );
    drop(app);
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "File contents are the preservation contract"
)]
fn unreadable_saved_profile_cannot_change_the_selected_account() {
    let mut app = Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    let path = app.account_path("code_cache");
    change_manager(&mut app, &manager, "Reconnect");
    app.tap("", "Second chat");
    assert!(app.wait_for_bubble("B-only"));
    app.relaunch();
    std::fs::write(&path, UNREADABLE).expect("interrupted write");
    app.tap("", "Use a different account for Code");
    app.tap("", "Local account 1");
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    assert!(app.visible(UNAVAILABLE));
    app.relaunch();
    assert!(app.visible("Local account 2"));
    app.type_text(PASSWORD, "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Second chat"));
    let mut wake = manager.hold("GET /chat/notes-1/session");
    app.tap("", "Second chat");
    app.received(&mut wake);
    assert!(app.bubble_visible("B-only"));
    wake.release();
    assert_eq!(std::fs::read(path).expect("read scoped cache"), UNREADABLE);
    drop(app);
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "Seed a damaged journal for one account only"
)]
fn unavailable_journal_does_not_disable_recovery_on_a_different_endpoint() {
    let mut app = connected_goose();
    let path = app.account_path("lost_asks");
    std::fs::write(&path, UNREADABLE).expect("interrupted write");
    app.relaunch();
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    assert!(app.visible(UNAVAILABLE));
    app.open_settings();
    let other = app.second_endpoint();
    app.type_text(URL, &other);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for("B chat"));
    app.relaunch();
    assert!(app.visible("Local account 1"));
    assert_eq!(
        std::fs::read(path).expect("read scoped journal"),
        UNREADABLE
    );
    drop(app);
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "The saved journal must survive the next permission update"
)]
fn reconnect_preserves_a_journal_damaged_after_opening() {
    let mut app = connected_goose();
    let path = app.account_path("lost_asks");
    interrupt_request(&mut app);
    assert!(path.is_file());
    app.open_settings();
    std::fs::write(&path, UNREADABLE).expect("damage scoped journal");
    app.tap("", "Reconnect");
    assert!(app.wait_for("A chat"));
    let warned = app.visible(UNAVAILABLE);
    interrupt_request(&mut app);
    assert_eq!(app.calls("A/session/prompt").len(), 2);
    assert_eq!(
        std::fs::read(path).expect("read scoped journal"),
        UNREADABLE
    );
    assert!(warned);
    drop(app);
}

fn interrupt_request(app: &mut Journey) {
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    let mut reload = app.hold("A/session/load");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    app.received(&mut reload);
    reload.release();
    assert!(app.wait_for("Dismiss"));
    app.round_trip();
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "An account switch cannot replace a damaged cache"
)]
fn switching_back_preserves_a_cache_damaged_after_opening() {
    let mut app = Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    let path = app.account_path("code_cache");
    assert!(path.is_file());
    change_manager(&mut app, &manager, "Reconnect");
    std::fs::write(&path, UNREADABLE).expect("damage scoped cache");
    app.visit_root("Settings");
    app.tap("", "Use a different account for Code");
    app.tap("", "Local account 1");
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Quickstart"));
    let warned = app.visible(UNAVAILABLE);
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    app.tap("lib.rs", "Mark reviewed");
    assert!(app.wait_for("1 of 2 files reviewed"));
    app.relaunch();
    assert_eq!(std::fs::read(path).expect("read scoped cache"), UNREADABLE);
    assert!(warned);
    drop(app);
}

#[test]
#[expect(
    clippy::expect_used,
    reason = "Closing a request must preserve unreadable storage"
)]
fn reconnect_preserves_a_journal_damaged_while_a_permission_is_open() {
    let mut app = connected_goose();
    let path = app.account_path("lost_asks");
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    let mut interruption = app.hold("A/permission_sent");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    app.received(&mut interruption);
    app.wait_for_saved_request("A-only request");
    app.open_settings();
    std::fs::write(&path, UNREADABLE).expect("damage open journal");
    app.tap("", "Reconnect");
    app.tap("", "Reconnect anyway");
    assert!(app.wait_for("A chat"));
    assert_eq!(
        std::fs::read(path).expect("read scoped journal"),
        UNREADABLE
    );
    assert!(app.visible(UNAVAILABLE));
    drop(app);
}

fn feature_app() -> Journey {
    let mut app = Journey::features();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-a");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app
}

fn switch_server(app: &mut Journey, url: &str, expected: &str) {
    app.visit_root("Settings");
    app.type_text(URL, url);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for(expected));
}

fn pending_turn_after_close(local: bool) -> Journey {
    let mut app = feature_app();
    let old = app.defer_close();
    let b = app.second_endpoint();
    switch_server(&mut app, &b, "B chat");
    app.tap("", "B chat");
    assert!(app.wait_for_history("B-only"));
    app.round_trip();
    let mut next = app.hold("B/next-chunk");
    app.type_text("Message goose…", "B turn");
    app.tap("", "Send");
    app.received(&mut next);
    assert!(app.wait_for("Allow once"));
    app.wait_for_saved_request("B request");
    app.finish_close(&old, local);
    assert_eq!(app.visible_count("", "Stop"), 1);
    assert_eq!(app.visible_count("", "Allow once"), 1);
    next.release();
    assert!(app.wait_for_history("B next chunk"));
    app
}

fn live_turn_after_close(local: bool) {
    let mut app = pending_turn_after_close(local);
    app.tap("", "Allow once");
    app.round_trip();
    let decisions = app.calls("B/decision");
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0]["id"], 7);
    assert_eq!(decisions[0]["result"]["outcome"]["optionId"], "once");
    assert_eq!(app.calls("B/initialize").len(), 1);
    drop(app);
}

#[test]
fn retired_connection_preserves_interrupted_approval_after_restart() {
    for local in [true, false] {
        let mut app = pending_turn_after_close(local);
        app.relaunch();
        app.assert_no_saved_credentials();
        app.type_text(KEY, "synthetic-b");
        app.tap("", "Save & Connect");
        assert!(app.wait_for("B chat"));
        app.tap("", "B chat");
        assert!(app.wait_for_history("B-only"));
        assert_eq!(app.visible_count("", "Allow once"), 0);
        assert_eq!(app.visible_count("", "Dismiss"), 1);
        assert!(app.visible(
            "B request was waiting on your answer when the app closed. Review the chat before trying again."
        ));
        assert_eq!(app.calls("B/session/prompt").len(), 1);
        assert!(app.calls("B/decision").is_empty());
        drop(app);
    }
}

#[test]
fn retired_connection_cannot_clear_replacement() {
    live_turn_after_close(true);
    live_turn_after_close(false);

    let mut app = feature_app();
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    let mut files = app.hold("sources/list");
    let mut builtins = app.hold("sources/list");
    app.refresh_feature("skills");
    assert_eq!(app.received(&mut files)["type"], "skill");
    app.reply(files, Ok(json!({"sources":[]})));
    assert_eq!(app.received(&mut builtins)["type"], "builtinSkill");
    let mut extensions = app.hold("config/extensions/list");
    app.visit_root("Extensions");
    app.received(&mut extensions);
    let mut poll = app.hold("schedules/list");
    app.poll_scheduler();
    app.received(&mut poll);
    let old = app.defer_close();
    let b = app.features_endpoint();
    switch_server(&mut app, &b, "B");
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    app.reply_on(
        &old,
        builtins,
        Err(json!({"code":-32603,"message":"A partial"})),
    );
    assert!(!app.visible("Some skills are missing: A partial"));
    assert!(app.visible("B skill"));
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    app.reply_on(
        &old,
        extensions,
        Ok(json!({"extensions":[],"warnings":["A warning"]})),
    );
    assert!(!app.visible("A warning"));
    assert!(app.visible("B extension"));
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    app.reply_on(
        &old,
        poll,
        Err(json!({"code":-32601,"message":"Method not found"})),
    );
    assert!(app.visible("B job"));
    drop(app);
}

#[test]
fn scheduling_save_reaches_only_b() {
    let mut app = feature_app();
    app.visit_root("Recipes");
    assert!(app.wait_for("Daily notes"));
    app.tap("", "Daily notes");
    let mut unsupported = app.hold("recipes/schedule");
    app.tap("", "Schedule");
    app.tap("", "Save");
    assert!(app.received(&mut unsupported)["cron_schedule"].is_null());
    let old = app.defer_close();
    let b = app.features_endpoint();
    switch_server(&mut app, &b, "B");
    app.visit_root("Recipes");
    assert!(app.wait_for("Daily notes"));
    app.tap("", "Daily notes");
    app.reply_on(
        &old,
        unsupported,
        Err(json!({
            "code": -32601,
            "message": "Method not found",
            "data": "Scheduled recipe execution is not enabled"
        })),
    );
    assert_eq!(app.visible_count("", "Schedule"), 1);
    app.tap("", "Schedule");
    app.tap("", "Repeat");
    app.tap("", "Every day");
    app.tap("", "Save");
    app.round_trip();
    let method = "_goose/unstable/recipes/schedule";
    assert_eq!(old.calls(method), [json!({"id":"r1","cron_schedule":null})]);
    let saves_on_a = old
        .calls(method)
        .into_iter()
        .filter(|params| params["cron_schedule"].is_string())
        .count();
    let saves_on_b = app.calls(method);
    assert_eq!((saves_on_a, saves_on_b.len()), (0, 1));
    assert_eq!(
        saves_on_b[0],
        json!({"id":"r1","cron_schedule":"0 0 9 * * *"})
    );
    assert!(app.visible("Schedule"));
    drop(app);
}

#[test]
fn reconnect_discards_old_polls_on_either_side_of_the_next_refresh() {
    for old_first in [true, false] {
        let mut app = feature_app();
        let url = app.url();
        switch_server(&mut app, &url, "B");
        app.visit_root("Scheduler");
        assert!(app.wait_for("B job"));
        let mut poll = app.hold("schedules/list");
        app.poll_scheduler();
        app.received(&mut poll);
        let old = app.defer_close();
        let dial = app.start_dial("synthetic-b");
        let mut latest = app.hold("schedules/list");
        assert!(app.finish_dial(dial));
        app.received(&mut latest);
        if old_first {
            app.reply_on(&old, poll, Ok(json!({"jobs":[]})));
            assert!(app.refreshing());
            app.release_and_wait(latest);
        } else {
            app.release_and_wait(latest);
            app.reply_on(&old, poll, Ok(json!({"jobs":[]})));
        }
        assert!(app.visible("B job"));
        assert!(!app.refreshing());
        drop(app);
    }
}

#[test]
fn competing_refreshes_keep_the_latest_result_and_spinner() {
    let mut app = feature_app();
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    let mut early = app.hold("config/extensions/list");
    app.refresh_feature("extensions");
    app.received(&mut early);
    let mut latest = app.hold("config/extensions/list");
    app.refresh_feature("extensions");
    app.received(&mut latest);
    app.reply(
        early,
        Ok(json!({"extensions":[],"warnings":["stale warning"]})),
    );
    assert!(app.refreshing());
    assert!(!app.visible("stale warning"));
    assert!(app.visible("B extension"));
    app.release_and_wait(latest);
    assert!(!app.refreshing());

    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    let mut files = app.hold("sources/list");
    let mut builtins = app.hold("sources/list");
    app.refresh_feature("skills");
    app.received(&mut files);
    app.reply(files, Ok(json!({"sources":[]})));
    app.received(&mut builtins);
    let mut fresh_files = app.hold("sources/list");
    let mut fresh_builtin = app.hold("sources/list");
    app.refresh_feature("skills");
    app.received(&mut fresh_files);
    fresh_files.release();
    assert_eq!(app.received(&mut fresh_builtin)["type"], "builtinSkill");
    app.release_and_wait(fresh_builtin);
    app.reply(
        builtins,
        Err(json!({"code":-32603,"message":"stale skill"})),
    );
    assert!(!app.visible("Some skills are missing: stale skill"));
    assert!(app.visible("B skill"));
    drop(app);
}

#[test]
fn scheduler_poll_and_same_job_history_cannot_overwrite_a_pull() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut poll = app.hold("schedules/list");
    app.poll_scheduler();
    app.received(&mut poll);
    let mut history = app.hold("schedules/sessions/list");
    app.tap("", "B job");
    app.received(&mut history);
    app.refresh_feature("scheduler");
    assert!(app.wait_for("B run"));
    app.reply(history, Ok(json!({"sessions":[]})));
    assert!(app.visible("B run"));
    app.reply(poll, Ok(json!({"jobs":[]})));
    assert!(app.visible("B run"));
    drop(app);
}

#[test]
fn feature_lists_retry_initial_and_refresh_failures_and_accept_empty_success() {
    let cases = [
        (
            "Recipes", "recipes", "recipes/list", "Daily notes", json!({"recipes":[]}),
            "No recipes yet. Ask goose in a chat to save one, or add one in goose Desktop.",
        ),
        (
            "Scheduler", "scheduler", "schedules/list", "B job", json!({"jobs":[]}),
            "Open Recipes",
        ),
        (
            "Skills", "skills", "sources/list", "B skill", json!({"sources":[]}),
            "No skills yet. goose loads them from SKILL.md files under ~/.agents/skills/ or .agents/skills/ in your project.",
        ),
        (
            "Extensions", "extensions", "config/extensions/list", "B extension",
            json!({"extensions":[]}), "No extensions configured yet.",
        ),
    ];
    for (destination, feature, method, row, empty, message) in cases {
        let mut app = feature_app();
        let failure = Err(json!({"code":-32603,"message":"retry later"}));
        for initial in [true, false] {
            let mut reply = app.hold(method);
            let builtin = (feature == "skills").then(|| app.hold(method));
            if initial {
                app.visit_root(destination);
            } else {
                app.refresh_feature(feature);
            }
            app.received(&mut reply);
            assert!(app.refreshing(), "{destination}");
            assert_eq!(app.visible(row), !initial, "{destination}");
            app.reply(reply, failure.clone());
            if let Some(mut second) = builtin {
                app.received(&mut second);
                app.reply(second, failure.clone());
            }
            assert!(app.wait_for("retry later"), "{destination}");
            assert_eq!(app.visible(row), !initial, "{destination}");
            assert!(!app.visible(message), "{destination}");
            assert!(!app.refreshing());
            if initial {
                app.refresh_feature(feature);
                assert!(app.wait_for(row), "{destination}");
            }
        }
        let mut reply = app.hold(method);
        app.refresh_feature(feature);
        app.received(&mut reply);
        app.reply(reply, Ok(empty));
        assert!(app.wait_for(message), "{destination}");
        assert!(!app.visible(row));
        assert!(!app.refreshing());
        drop(app);
    }
}

#[test]
fn retired_feature_edits_cannot_refresh_or_warn_on_the_replacement() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut pause = app.hold("schedules/pause");
    app.tap("B job", "Pause");
    app.received(&mut pause);
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    let mut enable = app.hold("config/extensions/set-enabled");
    app.tap("", "Enable");
    app.received(&mut enable);
    let old = app.defer_close();
    let b = app.features_endpoint();
    switch_server(&mut app, &b, "B");
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    app.reply_on(&old, pause, Ok(json!({})));
    app.reply_on(
        &old,
        enable,
        Err(json!({"code":-32603,"message":"A refused"})),
    );
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 1);
    assert!(app
        .calls("_goose/unstable/config/extensions/list")
        .is_empty());
    assert!(app.visible("B job"));
    drop(app);
}

#[test]
fn reconnect_retires_an_active_pull_before_the_new_handshake_finishes() {
    let mut app = feature_app();
    app.visit_root("Extensions");
    assert!(app.wait_for("B extension"));
    let mut pull = app.hold("config/extensions/list");
    app.refresh_feature("extensions");
    app.received(&mut pull);
    assert!(app.refreshing());
    let mut handshake = app.hold("initialize");
    let dial = app.start_dial("synthetic-a");
    app.received(&mut handshake);
    assert!(!app.refreshing(), "the closed socket still owns a spinner");
    assert!(app.visible("B extension"));
    pull.release();
    handshake.release();
    assert!(app.finish_dial(dial));
    assert!(app.wait_for("B extension"));
    drop(app);
}

#[test]
fn scheduler_pause_supersedes_a_pull_with_a_pre_edit_snapshot() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut before = app.hold("schedules/list");
    app.refresh_feature("scheduler");
    app.received(&mut before);
    assert!(app.refreshing());
    app.poll_scheduler();
    app.round_trip();
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 2);

    let mut pause = app.hold("schedules/pause");
    let mut after = app.hold("schedules/list");
    app.tap("B job", "Pause");
    assert_eq!(app.received(&mut pause)["scheduleId"], "B job");
    app.release_and_wait(pause);
    app.round_trip();
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 3);
    app.received(&mut after);
    app.reply(after, Ok(json!({"jobs":[{
        "id":"B job","source":"/demo/r1.yaml","cron":"0 0 2 * * *","currentlyRunning":false,"paused":true
    }]})));
    assert_eq!(app.visible_count("B job", "Resume"), 1);
    app.release_and_wait(before);
    assert!(!app.refreshing());
    assert_eq!(app.visible_count("B job", "Resume"), 1);
    assert_eq!(app.visible_count("B job", "Pause"), 0);
    drop(app);
}

#[test]
fn scheduler_stale_unsupported_poll_cannot_disable_the_next_pull() {
    let mut app = feature_app();
    app.visit_root("Scheduler");
    assert!(app.wait_for("B job"));
    let mut poll = app.hold("schedules/list");
    app.poll_scheduler();
    app.received(&mut poll);
    let mut foreground = app.hold("schedules/list");
    app.refresh_feature("scheduler");
    app.received(&mut foreground);
    app.release_and_wait(foreground);
    assert!(app.visible("B job"));
    app.reply(
        poll,
        Err(json!({"code":-32601,"message":"Method not found"})),
    );
    assert!(app.visible("B job"));

    let mut next = app.hold("schedules/list");
    app.refresh_feature("scheduler");
    app.round_trip();
    app.round_trip();
    assert_eq!(app.calls("_goose/unstable/schedules/list").len(), 4);
    app.received(&mut next);
    app.release_and_wait(next);
    assert!(app.visible("B job"));
    assert!(!app.refreshing());
    drop(app);
}

const SET_CONFIG: &str = "session/set_config_option";

fn config_options(model: &str, mode: &str) -> serde_json::Value {
    json!({"configOptions":[
        {"id":"provider","name":"Provider","type":"select","currentValue":"anthropic",
         "options":[{"value":"anthropic","name":"Anthropic"},{"value":"local/v2","name":"Local"}]},
        {"id":"thinking_effort","name":"Thinking effort","type":"select","currentValue":"low",
         "options":[{"value":"low","name":"Low"},{"value":"high","name":"High"}]},
        {"id":"model","name":"Model","type":"select","currentValue":model,
         "options":[{"value":"sonnet","name":"sonnet"},{"value":"opus","name":"opus"}]},
        {"id":"mode","name":"Mode","type":"select","currentValue":mode,
         "options":[{"value":"auto","name":"Auto"},{"value":"approve","name":"Approve"},
                    {"value":"chat","name":"Chat"}]}
    ]})
}

fn load_config(app: &mut Journey, session: &str, model: &str) {
    let mut load = app.hold("session/load");
    app.tap("", session);
    assert_eq!(app.received(&mut load)["sessionId"], session);
    app.reply(load, Ok(config_options(model, "auto")));
    assert!(app.wait_for(model));
    assert!(app.visible("Auto"));
}

fn choose_mode(
    app: &mut Journey,
    session: &str,
    label: &str,
    value: &str,
) -> crate::serverkit::ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Mode");
    app.tap("", label);
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":session,"configId":"mode","type":"id","value":value})
    );
    choice
}

#[test]
fn late_config_preserves_newer_selection() {
    let mut app = feature_app();
    load_config(&mut app, "A", "opus");
    let first = choose_mode(&mut app, "A", "Approve", "approve");
    app.reply(first, Ok(config_options("opus", "approve")));
    assert!(app.wait_for("Approve"));

    let late = choose_mode(&mut app, "A", "Chat", "chat");
    app.open_chats();
    load_config(&mut app, "B", "sonnet");
    app.push_config("A", config_options("opus", "chat"));
    app.reply(late, Ok(config_options("opus", "chat")));
    assert!(app.visible("sonnet"));
    assert!(app.visible("Auto"));

    let older = choose_mode(&mut app, "B", "Approve", "approve");
    let newer = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(newer, Ok(config_options("sonnet", "chat")));
    assert!(app.wait_for("Chat"));
    app.push_config("B", config_options("sonnet", "approve"));
    app.reply(older, Ok(config_options("sonnet", "approve")));
    assert!(app.visible("Chat"));

    app.push_config("A", config_options("opus", "approve"));
    assert!(app.wait_for("Approve"));
    assert!(app.visible("opus"));
    assert_eq!(app.calls(SET_CONFIG).len(), 4);
}

fn choose_model(app: &mut Journey) -> crate::serverkit::ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Model");
    app.tap("", "Opus");
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":"B","configId":"model","type":"id","value":"opus"})
    );
    app.tap("", "class=\"modal-backdrop\"");
    choice
}

#[test]
fn independent_option_replies_do_not_rollback_a_newer_choice() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("sonnet", "chat")));
    assert!(app.wait_for("Chat"));
    app.reply(model, Ok(config_options("opus", "auto")));
    assert!(app.visible("opus"));
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_timeout_reads_effective_model_once_without_replay() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    app.type_text("Message goose…", "unsent text");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    assert!(app.visible("sonnet"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"anthropic","modelId":"opus","messageCount":0}}})),
    );
    assert!(app.wait_for("opus"));
    app.reply(model, Ok(config_options("sonnet", "chat")));
    assert!(app.visible("opus"));
    assert!(app.visible("Auto"));
    assert_eq!(app.draft(), "unsent text");
    assert_eq!(app.calls("session/load").len(), 1);
    assert_eq!(app.calls("_goose/unstable/session/info").len(), 1);
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[test]
fn config_timeout_leaves_missing_mode_unconfirmed_until_a_fresh_choice() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let old = choose_mode(&mut app, "B", "Approve", "approve");
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"anthropic","modelId":"sonnet","messageCount":0}}})),
    );
    assert!(app.visible("Auto"));
    assert!(app.visible("Mode change unconfirmed"));
    let fresh = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(fresh, Ok(config_options("sonnet", "chat")));
    app.reply(old, Ok(config_options("sonnet", "approve")));
    assert!(app.visible("Chat"));
    assert!(!app.visible("Mode change unconfirmed"));
    assert_eq!(app.calls(SET_CONFIG).len(), 2);
}

#[test]
fn config_timeout_read_cannot_rollback_a_fresh_snapshot() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("opus", "chat")));
    assert!(app.wait_for("opus"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"anthropic","modelId":"sonnet","messageCount":0}}})),
    );
    app.reply(model, Ok(config_options("sonnet", "auto")));
    assert!(app.visible("opus"));
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_timeout_recovers_a_providers_selected_model_before_the_next_turn() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let mut provider = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Provider");
    app.tap("", "Local");
    assert_eq!(
        app.received(&mut provider),
        json!({"sessionId":"B","configId":"provider","value":"local/v2","type":"id"})
    );
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"local/v2","modelId":"local-model","messageCount":0}}})),
    );
    assert!(app.visible("Local"));
    assert!(app.visible("local-model"));
    let mut effort = app.hold(SET_CONFIG);
    app.tap("", "Thinking effort");
    app.tap("", "High");
    assert_eq!(
        app.received(&mut effort),
        json!({"sessionId":"B","configId":"thinking_effort","value":"high","type":"id"})
    );
    app.reply(
        effort,
        Err(json!({"code":-32602,"message":"Invalid params","data":"unsupported effort"})),
    );
    assert!(app.wait_for("Could not switch: unsupported effort"));
    assert!(app.visible("Low"));
    app.tap("", "class=\"modal-backdrop\"");
    app.reply(provider, Ok(config_options("sonnet", "auto")));
    app.type_text("Message goose…", "check");
    let mut turn = app.hold("session/prompt");
    app.tap("", "Send");
    assert_eq!(
        app.received(&mut turn),
        json!({"sessionId":"B",
        "prompt":[{"type":"text","text":"check"}]})
    );
    app.release_and_wait(turn);
    assert_eq!(app.calls(SET_CONFIG).len(), 2);
}

#[test]
fn config_timeout_late_notification_and_reply_cannot_replace_a_newer_selection() {
    for navigate in [false, true] {
        let mut app = feature_app();
        load_config(&mut app, "A", "opus");
        let old = choose_mode(&mut app, "A", "Approve", "approve");
        let mut read = app.hold("session/info");
        app.advance_config_deadline();
        assert_eq!(app.received(&mut read), json!({"sessionId":"A"}));
        app.reply(
            read,
            Ok(json!({"session":{"sessionId":"A","cwd":"/demo/A",
            "_meta":{"providerId":"anthropic","modelId":"opus","messageCount":0}}})),
        );
        if navigate {
            app.open_chats();
            load_config(&mut app, "B", "sonnet");
        }
        let (session, model) = if navigate {
            ("B", "sonnet")
        } else {
            ("A", "opus")
        };
        let fresh = choose_mode(&mut app, session, "Chat", "chat");
        app.push_config(session, config_options(model, "chat"));
        app.reply(fresh, Ok(config_options(model, "chat")));
        assert!(app.visible("Chat"));
        app.push_config("A", config_options("opus", "approve"));
        app.reply(old, Ok(config_options("opus", "approve")));
        assert!(
            app.visible("Chat"),
            "late notification, navigate={navigate}"
        );
        assert!(app.visible(model));
        app.push_config("A", config_options("opus", "auto"));
        assert!(app.wait_for("Auto"));
        assert_eq!(app.calls(SET_CONFIG).len(), 2);
    }
}

fn refuse_mode(app: &mut Journey, gate: crate::serverkit::ReplyGate) {
    app.reply(
        gate,
        Err(json!({"code":-32602,"message":"Invalid params","data":"unsupported mode"})),
    );
    assert!(app.visible("Could not switch: unsupported mode"));
}

fn choose_provider(app: &mut Journey) -> crate::serverkit::ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Provider");
    app.tap("", "Local");
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":"B","configId":"provider","type":"id","value":"local/v2"})
    );
    app.tap("", "class=\"modal-backdrop\"");
    choice
}

fn local_options() -> serde_json::Value {
    let mut options = config_options("local-model", "auto");
    options["configOptions"][0]["currentValue"] = json!("local/v2");
    options["configOptions"][1]["currentValue"] = json!("high");
    options
}

#[test]
fn config_push_does_not_retire_an_open_chats_pending_choice() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let choice = choose_mode(&mut app, "B", "Chat", "chat");
    app.push_config("A", config_options("opus", "auto"));
    assert!(app.visible("opus"));
    app.push_config("B", config_options("opus", "chat"));
    app.reply(choice, Ok(config_options("opus", "chat")));
    assert!(app.visible("Chat"));
    let refused = choose_mode(&mut app, "B", "Approve", "approve");
    app.push_config("A", config_options("sonnet", "chat"));
    refuse_mode(&mut app, refused);
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_push_does_not_silence_a_timeout_or_cancel_its_read() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let choice = choose_model(&mut app);
    app.push_config("A", config_options("sonnet", "approve"));
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.push_config("A", config_options("sonnet", "chat"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","_meta":{"modelId":"opus"}}})),
    );
    assert!(app.visible("opus"));
    assert!(app.visible("Chat"));
    app.reply(choice, Ok(config_options("opus", "auto")));
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_refusal_preserves_the_last_successful_choice() {
    for refused_first in [false, true] {
        let mut app = feature_app();
        load_config(&mut app, "B", "sonnet");
        let accepted = choose_mode(&mut app, "B", "Approve", "approve");
        let refused = choose_mode(&mut app, "B", "Chat", "chat");
        let confirm = |app: &mut Journey| {
            app.push_config("B", config_options("sonnet", "approve"));
            app.reply(accepted, Ok(config_options("sonnet", "approve")));
        };
        if refused_first {
            refuse_mode(&mut app, refused);
            confirm(&mut app);
        } else {
            confirm(&mut app);
            refuse_mode(&mut app, refused);
        }
        assert!(app.visible("Approve"));
        drop(app);
    }
}

#[test]
fn config_provider_refreshes_the_model_and_effort_despite_a_refused_mode() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let provider = choose_provider(&mut app);
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    refuse_mode(&mut app, mode);
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("local-model"));
    assert!(app.visible("High"));
    assert!(app.visible("Auto"));
    drop(app);
}

#[test]
fn config_provider_timeout_recovers_model_even_after_a_refused_mode() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let provider = choose_provider(&mut app);
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    refuse_mode(&mut app, mode);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B",
        "_meta":{"providerId":"local/v2","modelId":"local-model"}}})),
    );
    assert!(app.visible("local-model"));
    assert!(app.visible("Thinking effort change unconfirmed"));
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("Auto"));
    drop(app);
}

#[test]
fn config_model_reply_cannot_overwrite_a_newer_providers_selection() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let provider = choose_provider(&mut app);
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("local-model"));
    app.reply(model, Ok(config_options("opus", "auto")));
    assert!(app.visible("local-model"));
    assert!(app.visible("High"));
    drop(app);
}

#[test]
fn config_delayed_notification_after_rpc_cannot_replace_a_different_chat() {
    let mut app = feature_app();
    load_config(&mut app, "A", "opus");
    let choice = choose_mode(&mut app, "A", "Chat", "chat");
    app.open_chats();
    load_config(&mut app, "B", "sonnet");
    app.reply(choice, Ok(config_options("opus", "chat")));
    app.push_config("A", config_options("opus", "chat"));
    assert!(app.visible("sonnet"));
    assert!(app.visible("Auto"));
    app.push_config("A", config_options("opus", "approve"));
    assert!(app.visible("Approve"));
    drop(app);
}

#[test]
fn config_loading_a_chat_does_not_offer_the_previous_chats_choices() {
    for response in [
        Ok(json!({})),
        Err(json!({"code":-32000,"message":"load failed"})),
    ] {
        let mut app = feature_app();
        load_config(&mut app, "A", "opus");
        app.open_chats();
        let mut load = app.hold("session/load");
        app.tap("", "B");
        assert_eq!(app.received(&mut load)["sessionId"], "B");
        assert!(!app.visible("opus"));
        assert_eq!(app.visible_count("", "Mode"), 0);
        app.reply(load, response);
        assert!(!app.visible("opus"));
        assert_eq!(app.visible_count("", "Mode"), 0);
        assert_eq!(app.calls(SET_CONFIG).len(), 0);
    }
}

#[test]
fn config_held_load_cannot_replace_a_confirmed_selection() {
    let mut app = feature_app();
    let mut load = app.hold("session/load");
    app.tap("", "B");
    assert_eq!(app.received(&mut load)["sessionId"], "B");
    app.push_config("B", config_options("sonnet", "auto"));
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("sonnet", "chat")));
    assert!(app.visible("Chat"));
    app.reply(load, Ok(config_options("opus", "auto")));
    assert!(app.visible("Chat"));
    assert!(app.visible("sonnet"));
    drop(app);
}

#[test]
fn config_recovered_provider_model_survives_an_older_timed_out_models_notification() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","_meta":{"modelId":"sonnet"}}})),
    );
    let provider = choose_provider(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B",
        "_meta":{"providerId":"local/v2","modelId":"local-model"}}})),
    );
    assert!(app.visible("local-model"));
    app.push_config("B", config_options("opus", "auto"));
    app.reply(model, Ok(config_options("opus", "auto")));
    assert!(app.visible("local-model"));
    app.push_config("B", local_options());
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("High"));
    assert!(!app.visible("Thinking effort change unconfirmed"));
    drop(app);
}

#[test]
fn config_unrelated_model_update_that_keeps_the_mode_is_not_a_mode_echo() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("sonnet", "chat")));
    assert!(app.visible("Chat"));
    app.push_config("B", config_options("opus", "chat"));
    assert!(app.visible("opus"));
    drop(app);
}

#[test]
fn config_effort_choices_update_does_not_consume_a_delayed_mode_notification() {
    let mut app = feature_app();
    load_config(&mut app, "A", "opus");
    let mode = choose_mode(&mut app, "A", "Chat", "chat");
    app.reply(mode, Ok(config_options("opus", "chat")));
    assert!(app.visible("Chat"));
    app.open_chats();
    load_config(&mut app, "B", "sonnet");

    // Goose can independently refresh effort support without changing
    // any of the selected values in the earlier RPC's snapshot.
    let mut updated = config_options("opus", "chat");
    updated["configOptions"][1]["options"] = json!([
        {"value":"low","name":"Low"}, {"value":"medium","name":"Medium"}
    ]);
    app.push_config("A", updated);
    app.tap("", "Session settings");
    app.tap("", "Thinking effort");
    assert!(app.visible("Medium"));
    assert!(!app.visible("High"));
    app.push_config("A", config_options("opus", "chat"));
    assert!(app.visible("Medium"));
    assert!(!app.visible("High"));
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
}

#[test]
fn skill_drafts_reuse_an_open_chat_or_start_one() {
    let use_skill = |active: bool| {
        let mut app = feature_app();
        if active {
            app.tap("", "A");
        }
        app.visit_root("Skills");
        assert!(app.wait_for("B skill"));
        app.tap("", "B skill");
        app.tap("", "Use this skill");
        assert!(app.wait_for(if active { "A" } else { "Session" }));
        assert_eq!(app.draft(), "Use the B skill skill: ");
        app.type_text("Message goose…", "edited");
        assert_eq!(app.draft(), "edited");
        app.round_trip();
        (
            app.calls("session/new").len(),
            app.calls("session/prompt").len(),
        )
    };
    let (skill_reuse_creates, reuse_prompts) = use_skill(true);
    let (skill_fresh_creates, fresh_prompts) = use_skill(false);
    let draft_prompts = reuse_prompts + fresh_prompts;
    assert_eq!(
        (skill_reuse_creates, skill_fresh_creates, draft_prompts),
        (0, 1, 0)
    );
}

fn recipe_chat(with_prompt: bool) -> Journey {
    let mut app = super::goose::chat_app(Journey::chat_start());
    app.tap("", "original");
    app.type_text("Message goose…", "keep me");
    let pick = app.pick_file("a.txt");
    app.finish_pick(&pick);
    let mut listing = app.hold("recipes/list");
    app.visit_root("Recipes");
    app.received(&mut listing);
    let mut recipe = json!({"title":"Daily notes","description":"Summary"});
    if with_prompt {
        recipe["prompt"] = json!("recipe prompt");
    }
    app.reply(
        listing,
        Ok(json!({"recipes":[{
            "id":"r1","recipe":recipe,"file_path":"/demo/r1.yaml",
            "last_modified":"2026-08-23T18:42:11Z","schedule_cron":null
        }]})),
    );
    assert!(app.wait_for("Daily notes"));
    app.tap("", "Daily notes");
    app.round_trip();
    assert!(app.wait_for("Run"));
    app
}

#[test]
fn recipe_starts_an_editable_draft_and_never_submits_it() {
    let recipe_drafts = [true, false].map(|with_prompt| {
        let mut app = recipe_chat(with_prompt);
        app.tap("", "Run");
        assert!(app.wait_for("Session"));
        let draft = app.draft();
        app.type_text("Message goose…", "edited");
        assert_eq!(app.draft(), "edited");
        app.round_trip();
        let expected = json!({
            "cwd":"/demo", "mcpServers":[], "_meta":{"client":"goose-mobile","recipeId":"r1"}
        });
        assert_eq!(app.calls("session/new"), [expected]);
        assert!(app.calls("session/prompt").is_empty());
        assert_eq!(app.visible_count("", "Remove a.txt"), 0);
        draft
    });
    assert_eq!(recipe_drafts, ["recipe prompt", ""]);
}

#[test]
fn refused_recipe_keeps_the_source_session_and_tray() {
    let mut app = recipe_chat(true);
    let mut create = app.hold("session/new");
    app.tap("", "Run");
    app.received(&mut create);
    assert_eq!(app.draft(), "keep me");
    app.reply(create, Err(json!({"code":-32000,"message":"refused"})));
    assert!(app.visible("Failed to create session: refused"));
    let creation_refusal_prompts = app.calls("session/prompt").len();
    assert!(app.visible("original"));
    let restored_text = app.draft();
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    let sent = app.received(&mut prompt);
    app.release_and_wait(prompt);
    drop(app);
    let session_after_refusal = sent["sessionId"].as_str().unwrap_or_default();
    assert_eq!(
        (creation_refusal_prompts, session_after_refusal),
        (0, "original")
    );
    let restored_files: Vec<_> = sent["prompt"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|block| {
            block["resource"]["uri"]
                .as_str()?
                .strip_prefix("attachment:")
        })
        .collect();
    assert_eq!(
        (restored_text.as_str(), restored_files.as_slice()),
        ("keep me", ["a.txt"].as_slice())
    );
    assert_eq!(sent["prompt"][0]["text"], "keep me");
}

fn select_skill(app: &mut Journey) {
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    app.tap("", "B skill");
    app.tap("", "Use this skill");
}

#[test]
fn skill_preparation_supersedes_a_pending_chat_start() {
    for recipe in [false, true] {
        let mut app = if recipe {
            recipe_chat(true)
        } else {
            let mut app = super::goose::chat_app(Journey::chat_start());
            app.tap("", "original");
            let pick = app.pick_file("a.txt");
            app.finish_pick(&pick);
            app
        };
        let mut create = app.hold("session/new");
        app.tap("", if recipe { "Run" } else { "New chat" });
        app.received(&mut create);
        select_skill(&mut app);
        assert_eq!(app.draft(), "Use the B skill skill: ");
        app.release_and_wait(create);
        assert_eq!(app.draft(), "Use the B skill skill: ");
        assert!(app.visible("original"));
        assert_eq!(app.visible_count("", "Remove a.txt"), 1);
        assert_eq!(app.calls("session/new").len(), 1);
        assert!(app.calls("session/prompt").is_empty());
        drop(app);
    }
}

#[test]
fn delayed_prepared_drafts_open_only_in_the_created_session() {
    for (recipe, expected) in [(true, "recipe prompt"), (false, "Use the B skill skill: ")] {
        let mut app = if recipe {
            recipe_chat(true)
        } else {
            super::goose::chat_app(Journey::chat_start())
        };
        let mut creation = app.hold("session/new");
        if recipe {
            app.tap("", "Run");
        } else {
            select_skill(&mut app);
        }
        app.received(&mut creation);
        app.open_chats();
        app.tap("", "second");
        assert!(app.wait_for("second model"));
        app.type_text("Message goose…", "B");
        let pick = app.pick_file("b.txt");
        app.finish_pick(&pick);
        app.release_and_wait(creation);
        assert_eq!(app.draft(), "B");
        assert!(app.visible("second"));
        assert_eq!(app.visible_count("", "Remove b.txt"), 1);
        assert_eq!(app.visible_count("", "Restore unsent message"), 0);
        app.open_chats();
        super::goose::open_first_chat(&mut app);
        assert_eq!(app.draft(), expected);
        assert_eq!(app.visible_count("", "Remove b.txt"), 0);
        assert_eq!(app.calls("session/new").len(), 1);
        assert!(app.calls("session/prompt").is_empty());
        drop(app);
    }
}

fn delayed_recipe() -> Journey {
    let mut app = recipe_chat(true);
    let mut creation = app.hold("session/new");
    app.tap("", "Run");
    app.received(&mut creation);
    app.open_chats();
    app.tap("", "second");
    app.release_and_wait(creation);
    assert!(app.visible("second"));
    app
}

#[test]
fn a_reused_session_id_never_recovers_the_previous_recipe() {
    let mut app = delayed_recipe();
    // An external deletion is invisible until Goose returns the same ID
    // for a distinct create. Both session/new replies return s_new.
    let mut creation = app.hold("session/new");
    app.tap("", "New chat");
    app.received(&mut creation);
    app.release_and_wait(creation);
    assert_eq!(app.draft(), "");
    app.type_text("Message goose…", "replacement");
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
    app.release_and_wait(prompt);
    app.open_chats();
    app.tap("", "second");
    app.open_chats();
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"replacement","cwd":"/demo","_meta":{"messageCount":1}}
        ]})),
    );
    assert_eq!(app.titles(), ["replacement"]);
    app.tap("", "replacement");
    app.round_trip();
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
}

#[test]
fn deleting_an_unlisted_draft_removes_its_local_row_and_text() {
    let mut app = delayed_recipe();
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.visible_count("", "Draft · s_new"), 1);
    app.tap("Draft · s_new", "Delete");
    let mut delete = app.hold("session/delete");
    app.tap("Delete this chat?", "Delete");
    assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
    app.release_and_wait(delete);
    app.refresh_goose();
    assert_eq!(app.visible_count("", "Draft · s_new"), 0);
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"replacement","cwd":"/demo","_meta":{"messageCount":1}}
        ]})),
    );
    app.tap("", "replacement");
    assert_eq!(app.draft(), "");
}

#[test]
fn a_reused_open_id_replaces_the_old_composer_and_tray() {
    let mut app = recipe_chat(true);
    let mut creation = app.hold("session/new");
    app.tap("", "Run");
    app.received(&mut creation);

    // Goose reuses this ID after an external deletion. We can still open
    // the earlier conversation before the new session reply reaches us.
    app.open_chats();
    let mut list = app.hold("session/list");
    app.refresh_feature("chats");
    app.received(&mut list);
    app.reply(
        list,
        Ok(json!({"sessions":[
            {"sessionId":"s_new","title":"older chat","cwd":"/demo","_meta":{"messageCount":1}}
        ]})),
    );
    app.tap("", "older chat");
    app.round_trip();
    app.type_text("Message goose…", "old text");
    let pick = app.pick_file("old.txt");
    app.finish_pick(&pick);
    assert_eq!(app.visible_count("", "Remove old.txt"), 1);
    app.release_and_wait(creation);
    assert_eq!(app.draft(), "recipe prompt");
    assert_eq!(app.visible_count("", "Remove old.txt"), 0);
    app.open_chats();
    super::goose::open_first_chat(&mut app);
    assert_eq!(app.draft(), "recipe prompt");
    app.open_chats();
    app.tap("", "second");
    assert_eq!(app.draft(), "");
    app.open_chats();
    super::goose::open_first_chat(&mut app);
    assert_eq!(app.draft(), "recipe prompt");
    assert_eq!(app.visible_count("", "Remove old.txt"), 0);
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[test]
fn a_delete_after_the_first_prompt_still_closes_the_same_chat() {
    for replaced in [false, true] {
        let mut app = recipe_chat(true);
        app.tap("", "Run");
        assert!(app.wait_for("Session"));
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Send");
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        app.tap("", "More");
        app.tap("", "Delete chat");
        let mut delete = app.hold("session/delete");
        app.tap("Delete this chat?", "Delete");
        assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
        app.release_and_wait(prompt);
        if replaced {
            let mut next = app.hold("session/new");
            app.tap("", "New chat");
            app.received(&mut next);
            app.release_and_wait(next);
            app.type_text("Message goose…", "replacement");
        }
        app.release_and_wait(delete);
        if replaced {
            assert_eq!(app.draft(), "replacement");
            assert_eq!(app.visible_count("", "Send"), 1);
        } else {
            assert!(app.visible("second"));
            assert_eq!(app.visible_count("", "Send"), 0);
            assert_eq!(app.visible_count("", "Draft · s_new"), 0);
        }
        assert_eq!(app.calls("session/prompt").len(), 1);
    }
}

#[test]
fn replaced_manager_cannot_restore_a_turn_into_the_same_chat_id() {
    let mut app = Journey::goose();
    let manager = app.manager();
    pair_with_manager(&mut app, &manager);
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    let file = app.pick_file("first.txt");
    app.finish_pick(&file);
    app.type_text("Message the code agent…", "First prompt");
    let route = "POST /chat/notes-1/session/ses_1/prompt_async";
    let mut post = manager.hold(route);
    app.tap("", "Send");
    app.received(&mut post);
    change_manager(&mut app, &manager, "Reconnect");
    app.tap("", "Second chat");
    assert!(app.wait_for_bubble("B-only"));
    app.type_text("Message the code agent…", "Second draft");
    post.release_http_status(400, r#"{"error":"refused"}"#);
    app.round_trip();
    assert_eq!(app.draft(), "Second draft");
    assert!(!app.visible("first.txt"));
    assert!(!app.bubble_visible("First prompt"));
    drop(app);
    assert_eq!(manager.calls(route), 1);
    assert_eq!(
        manager.calls("POST /chat/notes-1/session/ses_2/prompt_async"),
        0
    );
}
