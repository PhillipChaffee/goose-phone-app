use crate::support::Journey;

const REPOS: &str = "GET /api/repos";
const NOTES: &str = "GET /api/repos/notes/branches";

#[test]
fn pending_repositories_are_not_an_empty_allowlist() {
    let mut app = Journey::code();
    let mut repos = app.hold(REPOS);
    app.received(&mut repos);
    app.tap("", "New session");
    app.tap("", "Repository");
    assert!(app.visible("Loading repositories…"));
    repos.release();
    assert!(app.wait_for("Repositories (1)"));
    drop(app);
}

#[test]
fn unsupported_branches_allow_the_repository_default() {
    let mut app = Journey::code();
    let mut branches = app.hold(NOTES);
    assert!(app.wait_for("Quickstart"));
    app.tap("", "New session");
    app.received(&mut branches);
    app.tap("", "Base branch");
    assert!(app.visible("Asking GitHub for this repo's branches…"));
    branches.release();
    assert!(app
        .wait_for("This manager cannot list branches — the session starts on the repo's default."));
    assert_eq!(app.visible_count("", "Retry"), 0);
}

const TWO: &str = r#"{"repos":[{"name":"notes"},{"name":"other"}]}"#;

#[test]
fn failed_repositories_retry_to_a_genuinely_empty_allowlist() {
    let mut app = Journey::code();
    let mut repos = app.hold(REPOS);
    app.received(&mut repos);
    app.tap("", "New session");
    app.tap("", "Repository");
    repos.release_http_status(503, "{}");
    assert!(app.wait_for("Could not load repositories."));
    let mut retry = app.hold(REPOS);
    app.tap("Repositories (0)", "Retry");
    app.received(&mut retry);
    assert!(app.visible("Loading repositories…"));
    retry.release_http(r#"{"repos":[]}"#);
    assert!(app.wait_for("The manager's allowlist is empty — nothing to start a session on."));
    assert_eq!(app.visible_count("", "Retry"), 0);
}

#[test]
fn failed_branches_retry_on_the_selected_repository() {
    let mut app = Journey::code();
    let mut branches = app.hold(NOTES);
    assert!(app.wait_for("Quickstart"));
    app.tap("", "New session");
    app.received(&mut branches);
    app.tap("", "Base branch");
    branches.release_http_status(503, "{}");
    assert!(app.wait_for("Could not load branches."));
    let mut retry = app.hold(NOTES);
    app.tap("Choose base branch", "Retry");
    app.received(&mut retry);
    assert!(app.visible("Asking GitHub for this repo's branches…"));
    retry.release_http(r#"{"branches":[],"default":"","truncated":false}"#);
    assert!(app.wait_for("This repository has no branches."));
    assert_eq!(app.visible_count("", "Retry"), 0);
}

#[test]
fn late_branches_cannot_replace_the_selected_repository() {
    let mut app = Journey::code();
    let mut repos = app.hold(REPOS);
    let mut notes = app.hold(NOTES);
    let mut other = app.hold("GET /api/repos/other/branches");
    app.received(&mut repos);
    repos.release_http(TWO);
    app.tap("", "New session");
    app.received(&mut notes);
    app.tap("", "Repository");
    app.tap("Repositories (2)", "other");
    app.received(&mut other);
    app.tap("", "Base branch");
    notes.release_http(r#"{"default":"stale","branches":[],"truncated":false}"#);
    other.release_http(r#"{"default":"stable","branches":[],"truncated":false}"#);
    assert!(app.wait_for("stable"));
    assert!(!app.visible("stale"));
    app.tap("Choose base branch", "stable");
    assert!(app.visible("stable"));
    drop(app);
}

#[test]
fn late_repositories_cannot_replace_another_managers_allowlist() {
    let mut app = Journey::goose();
    let first = app.manager();
    let next = app.manager();
    let mut repos = first.hold(REPOS);
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.type_text("https://brain.tailnet-name.ts.net:4300", first.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Save & Connect");
    app.received(&mut repos);
    app.visit_root("Settings");
    app.type_text("https://brain.tailnet-name.ts.net:4300", next.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", "Reconnect");
    assert!(app.wait_for("Second chat"));
    app.visit_root("Code");
    app.tap("", "New session");
    assert!(app.wait_for("second"));
    repos.release_http(TWO);
    app.round_trip();
    app.tap("", "Repository");
    assert!(app.visible("Repositories (1)"));
    assert_eq!(app.visible_count("Repositories (1)", "second"), 1);
    assert!(!app.visible("other"));
    drop(app);
}

#[test]
fn branches_wait_for_a_repository_before_judging_manager_support() {
    let mut app = Journey::code();
    let mut repos = app.hold(REPOS);
    app.received(&mut repos);
    app.tap("", "New session");
    app.tap("", "Base branch");
    assert!(app.visible("Choose a repository first."));
    drop(app);
    repos.release();
}
