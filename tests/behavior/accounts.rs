use crate::support::Journey;

const GOOSE_URL: &str = "https://goose-box.tailnet-name.ts.net";
const KEY: &str = "GOOSE_SERVER__SECRET_KEY value";
const PASSWORD: &str = "OPENCODE_SERVER_PASSWORD value";
const SWITCH_GOOSE: &str = "Use a different account for Goose";
const SWITCH_CODE: &str = "Use a different account for Code";

fn paired_goose() -> Journey {
    let mut app = Journey::goose_accounts();
    app.type_text(GOOSE_URL, &app.url());
    app.type_text(KEY, "synthetic-a");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    app.round_trip();
    app
}

#[test]
fn new_goose_account_isolates_the_same_key_and_session() {
    let mut app = paired_goose();
    app.type_text("Message goose…", "A draft");
    app.open_settings();
    assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 1);
    app.tap("", SWITCH_GOOSE);
    app.tap("", "New account");
    assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 0);
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Reconnect");
    assert!(app.wait_for("A chat"));
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    assert_eq!(app.draft(), "");
    assert_eq!(app.calls("A/session/load").len(), 2);
}

#[test]
fn code_account_switch_restores_only_the_selected_history_and_marks() {
    let mut app = Journey::goose();
    let manager = app.manager();
    app.type_text(GOOSE_URL, &app.url());
    app.type_text(KEY, "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.tap("", "Diff");
    assert!(app.wait_for("0 of 2 files reviewed"));
    app.tap("lib.rs", "Mark reviewed");
    assert!(app.wait_for("1 of 2 files reviewed"));

    for (choice, restored) in [("New account", false), ("Local account 1", true)] {
        app.visit_root("Settings");
        assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 1);
        app.tap("", SWITCH_CODE);
        app.tap("", choice);
        assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 0);
        assert_eq!(app.visible_count("", "value=\"synthetic-secret\""), 1);
        app.type_text(PASSWORD, "synthetic-a");
        app.tap("", "Reconnect");
        assert!(app.wait_for("Quickstart"));
        let mut wake = manager.hold("GET /chat/notes-1/session");
        app.tap("", "Quickstart");
        app.received(&mut wake);
        assert_eq!(app.bubble_visible("A-only"), restored);
        wake.release();
        assert!(app.wait_for_bubble("A-only"));
        app.tap("", "Diff");
        let reviewed = usize::from(restored);
        assert!(app.wait_for(&format!("{reviewed} of 2 files reviewed")));
    }
    assert_eq!(app.calls("session/list").len(), 1);
    assert_eq!(manager.calls("GET /api/health"), 3);
}

#[test]
fn rejected_goose_switch_leaves_the_saved_account_selected() {
    let mut app = paired_goose();
    app.open_settings();
    let saved = app.saved_settings();
    assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 1);
    app.tap("", SWITCH_GOOSE);
    app.tap("", "New account");
    app.type_text(KEY, "synthetic-refused");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Save & Connect"));
    assert!(app.saved_settings().eq(&saved));
    app.relaunch();
    app.visit_root("Settings");
    assert!(app.visible("Local account 1"));
    app.tap("", SWITCH_GOOSE);
    assert!(!app.visible("Local account 2"));
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    drop(app);
}

#[test]
fn editing_the_endpoint_clears_the_pending_choice_and_probing_does_not_save_it() {
    let mut app = paired_goose();
    app.open_settings();
    let saved = app.saved_settings();
    assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 1);
    app.tap("", SWITCH_GOOSE);
    app.tap("", "New account");
    app.type_text(KEY, "synthetic-a");
    app.type_text(GOOSE_URL, &app.probe_target_b());
    assert!(!app.visible("New account"));
    assert!(!app.visible("Local account 1"));
    assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 0);
    app.type_text(KEY, "synthetic-b");
    app.tap("", "Test connection");
    assert!(app.wait_for("Server reachable, secret accepted ✓"));
    assert!(app.saved_settings().eq(&saved));
    app.type_text(GOOSE_URL, &app.url());
    assert_eq!(app.visible_count("", "value=\"synthetic-b\""), 0);
    app.type_text(KEY, "synthetic-a");
    assert!(app.visible("Local account 1"));
    app.open_chats();
    app.refresh_goose();
    assert_eq!(app.calls("A/session/list").len(), 2);
}

#[test]
fn code_only_account_switch_does_not_require_goose() {
    let mut app = Journey::goose();
    let manager = app.manager();
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    assert_eq!(app.visible_count("", "value=\"synthetic-a\""), 1);
    app.tap("", SWITCH_CODE);
    app.tap("", "New account");
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    assert!(app.visible("Local account 2"));
    assert_eq!(manager.calls("GET /api/health"), 2);
    assert!(app.calls("initialize").is_empty());
    drop(app);
}

#[test]
fn returning_to_a_saved_goose_account_recovers_its_interrupted_permission() {
    let mut app = paired_goose();
    let mut replay = app.hold("A/session/load");
    app.type_text("Message goose…", "Read the notes");
    app.tap("", "Send");
    app.received(&mut replay);
    replay.release();
    assert!(app.wait_for("Dismiss"));
    app.round_trip();
    for (choice, notices) in [("New account", 0), ("Local account 1", 1)] {
        app.relaunch();
        app.tap("", SWITCH_GOOSE);
        app.tap("", choice);
        app.type_text(KEY, "synthetic-a");
        app.tap("", "Save & Connect");
        assert!(app.wait_for("A chat"));
        app.tap("", "A chat");
        assert!(app.wait_for_history("A-only"));
        assert_eq!(app.visible_count("", "Dismiss"), notices);
    }
    assert_eq!(app.calls("A/session/prompt").len(), 1);
}

#[test]
fn retrying_goose_after_a_combined_switch_does_not_create_another_code_account() {
    let mut app = paired_goose();
    let manager = app.manager();
    app.open_settings();
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    app.tap("", SWITCH_CODE);
    app.tap("", "New account");
    app.type_text(PASSWORD, "synthetic-a");
    app.type_text(KEY, "synthetic-refused");
    let mut chats = manager.hold("GET /api/chats");
    app.tap("", "Reconnect");
    app.received(&mut chats);
    assert!(app.wait_for("Save & Connect"));
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("A chat"));
    chats.release();
    app.round_trip();
    assert_eq!(manager.calls("GET /api/health"), 2);
    app.open_settings();
    assert!(app.visible("Local account 2"));
    drop(app);
}

#[test]
fn changed_live_goose_key_previews_a_new_account_unless_one_is_chosen() {
    let mut app = paired_goose();
    app.open_settings();
    assert!(app.visible("Local account 1"));
    app.type_text(KEY, "synthetic-b");
    assert!(app.visible("New account"));
    app.tap("", SWITCH_GOOSE);
    app.tap("", "Local account 1");
    app.type_text(KEY, "synthetic-b");
    assert!(app.visible("Local account 1"));
    assert!(!app.visible("New account"));
    app.tap("", "Reconnect");
    assert!(app.wait_for("B chat"));
    app.open_settings();
    assert!(app.visible("Local account 1"));
    drop(app);
}

#[test]
fn code_finishing_after_leaving_settings_keeps_the_open_goose_chat() {
    let mut app = paired_goose();
    let manager = app.manager();
    app.open_settings();
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text(PASSWORD, "synthetic-a");
    let mut health = manager.hold("GET /api/health");
    let mut permissions = manager.hold("GET /api/permissions");
    app.tap("", "Reconnect");
    app.received(&mut health);
    app.open_chats();
    app.tap("", "A chat");
    assert!(app.wait_for_history("A-only"));
    health.release();
    app.received(&mut permissions);
    permissions.release();
    app.round_trip();
    assert!(app.history_visible("A-only"));
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    assert_eq!(manager.calls("GET /api/health"), 1);
    drop(app);
}

#[test]
fn goose_finishing_after_settings_reopens_keeps_the_new_form() {
    let mut app = paired_goose();
    app.open_settings();
    let mut initialize = app.hold("A/initialize");
    let mut list = app.hold("A/session/list");
    app.tap("", "Reconnect");
    app.received(&mut initialize);
    app.open_chats();
    app.open_settings();
    app.type_text("/home/you/projects", "/draft");
    initialize.release();
    app.received(&mut list);
    list.release();
    app.round_trip();
    assert!(app.visible("Reconnect"));
    assert_eq!(app.visible_count("", "value=\"/draft\""), 1);
}

#[test]
fn selecting_new_again_during_code_health_preserves_the_newer_choice() {
    let mut app = paired_goose();
    let manager = app.manager();
    app.open_settings();
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    let mut health = manager.hold("GET /api/health");
    let mut permissions = manager.hold("GET /api/permissions");
    app.tap("", SWITCH_CODE);
    app.tap("", "New account");
    app.type_text(PASSWORD, "synthetic-a");
    app.tap("", "Reconnect");
    app.received(&mut health);
    app.tap("", SWITCH_CODE);
    app.tap("", "New account");
    app.type_text(PASSWORD, "synthetic-a");
    health.release();
    app.received(&mut permissions);
    permissions.release();
    app.round_trip();
    assert!(app.visible("New account"));
    app.tap("", "Reconnect");
    assert!(app.wait_for("Quickstart"));
    app.visit_root("Settings");
    assert!(app.visible("Local account 3"));
    assert_eq!(manager.calls("GET /api/health"), 3);
    drop(app);
}
