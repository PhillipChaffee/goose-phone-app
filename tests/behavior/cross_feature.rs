use crate::support::Journey;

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
            assert!(app.visible("A-only request was waiting on your answer while the app was closed. goose discarded the reply it was working on — your message is still above. Ask again to retry."));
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
