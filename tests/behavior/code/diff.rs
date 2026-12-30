const DIFF: &str = "GET /chat/notes-1/session/ses_1/diff";
const EMPTY: &str = "Nothing has changed on this branch yet.";

fn open_diff_chat(app: &mut Journey) {
    assert!(app.wait_for("Quickstart"));
    let mut counts = app.hold(DIFF);
    app.tap("", "Quickstart");
    app.received(&mut counts);
    app.finish_code_response(DIFF, || counts.release_http("{"));
    assert!(app.wait_for_bubble("A-only"));
}

fn diff_files(change: &str) -> String {
    let context = (0..20)
        .map(|i| format!(" context {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::json!([{"file":"a.rs", "patch":format!("@@ -1,20 +1,22 @@\n+{change}\n{context}\n+bottom\n"),"additions":2,"deletions":0,"status":"modified"},
    {"file":"logo.png","status":"added"}]).to_string()
}

#[test]
fn diff_refresh_keeps_last_good_files() {
    let mut app = Journey::code();
    open_diff_chat(&mut app);
    let mut initial = app.hold(DIFF);
    app.tap("", "Diff");
    app.received(&mut initial);
    app.finish_code_response(DIFF, || {
        initial.release_http_status(503, r#"{"error":"Cannot load files"}"#);
    });
    assert!(app.visible("Cannot load files"));
    assert!(!app.visible(EMPTY) && !app.refreshing());
    assert_eq!(app.visible_count("", "Retry"), 1);
    let mut retry = app.hold(DIFF);
    app.tap("", "Retry");
    app.received(&mut retry);
    retry.release_http(&diff_files("first"));
    assert!(app.wait_for("a.rs"));
    let mut refresh = app.hold(DIFF);
    app.refresh_feature("diff");
    app.received(&mut refresh);
    assert!(app.refreshing() && app.visible("first"));
    app.finish_code_response(DIFF, || {
        refresh.release_http_status(503, r#"{"error":"Cannot refresh files"}"#);
    });
    assert!(app.visible("Cannot refresh files"));
    assert!(app.visible("a.rs") && !app.refreshing());
    assert_eq!(app.visible_count("", "Retry"), 1);
    let mut empty = app.hold(DIFF);
    app.tap("", "Retry");
    app.received(&mut empty);
    empty.release_http("[]");
    assert!(app.wait_for(EMPTY));
    assert!(!app.visible("a.rs") && !app.refreshing());
    drop(app);
}

#[test]
fn diff_review_follows_the_patch_across_refresh_and_reopen() {
    let mut app = Journey::code();
    open_diff_chat(&mut app);
    let mut initial = app.hold(DIFF);
    app.tap("", "Diff");
    app.received(&mut initial);
    initial.release_http(&diff_files("first"));
    assert!(app.wait_for("a.rs"));
    app.tap("", "a.rs");
    assert!(!app.visible("first"));
    app.tap("", "a.rs");
    assert!(app.visible("first") && !app.visible("context 10"));
    app.tap("", "⋯ 14 unchanged lines");
    assert!(app.visible("context 10") && app.visible("0 of 2 files reviewed"));
    app.tap("a.rs", "Mark reviewed");
    assert!(app.visible("1 of 2 files reviewed") && !app.visible("first"));
    app.visit_root("Code");
    open_diff_chat(&mut app);
    let mut reopen = app.hold(DIFF);
    app.tap("", "Diff");
    app.received(&mut reopen);
    reopen.release_http(&diff_files("first"));
    assert!(app.wait_for("1 of 2 files reviewed"));
    let mut old = app.hold(DIFF);
    app.refresh_feature("diff");
    app.received(&mut old);
    let mut new = app.hold(DIFF);
    app.refresh_feature("diff");
    app.received(&mut new);
    new.release_http(&diff_files("second"));
    assert!(app.wait_for("second"));
    app.finish_code_response(DIFF, || old.release_http(&diff_files("first")));
    assert!(app.visible("0 of 2 files reviewed") && !app.visible("context 10"));
    drop(app);
}

#[test]
fn diff_refresh_does_not_navigate() {
    let mut app = Journey::code();
    open_diff_chat(&mut app);
    let mut refresh = app.hold(DIFF);
    app.refresh_feature("diff");
    app.received(&mut refresh);
    refresh.release_http(&diff_files("first"));
    assert!(app.bubble_visible("A-only"));
    drop(app);
}

#[test]
fn diff_from_previous_manager_cannot_replace_review() {
    let mut app = Journey::code();
    open_diff_chat(&mut app);
    let mut initial = app.hold(DIFF);
    app.tap("", "Diff");
    app.received(&mut initial);
    initial.release_http(&diff_files("first"));
    assert!(app.wait_for("a.rs"));
    app.tap("a.rs", "Mark reviewed");
    let mut old = app.hold(DIFF);
    app.refresh_feature("diff");
    app.received(&mut old);

    let next = app.manager();
    app.visit_root("Settings");
    app.type_text("https://brain.tailnet-name.ts.net:4300", next.url());
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-b");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("Second chat"));
    app.tap("", "Second chat");
    assert!(app.wait_for_bubble("B-only"));
    app.tap("", "Diff");
    assert!(app.wait_for("lib.rs"));
    old.release_http(&diff_files("late"));
    let mut latest = next.hold("GET /chat/notes-1/session/ses_2/diff");
    app.refresh_feature("diff");
    app.received(&mut latest);
    assert!(!app.visible("a.rs") && app.visible("lib.rs"));
    latest.release_http(&diff_files("first"));
    assert!(app.wait_for("first"));
    assert!(app.visible("0 of 2 files reviewed") && !app.refreshing());
    drop(app);
}

#[test]
fn diff_after_failed_session_lookup_does_not_claim_a_clean_tree() {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    let mut lookup = app.hold("GET /chat/notes-1/session");
    app.tap("", "Quickstart");
    app.received(&mut lookup);
    lookup.release_http("{");
    app.wait_for_code_error("Chat unreachable");
    app.tap("", "Diff");
    assert!(app.visible("Cannot read changes until the session is available."));
    assert!(app.visible("Diff") && !app.visible(EMPTY));
    assert!(app.calls(DIFF).is_empty());
    drop(app);
}

#[test]
fn large_diff_rejects_the_wrong_file() {
    let files = (1..=100)
        .map(|number| {
            let file = format!("fixture-{number:03}.txt");
            let lines = (1..=20)
                .map(|line| format!("+File {number} line {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            serde_json::json!({
                "file": file,
                "patch": format!("Index: {file}\n===================================================================\n--- {file}\n+++ {file}\n@@ -0,0 +1,20 @@\n{lines}\n"),
                "additions": 20, "deletions": 0, "status": "added"
            })
        })
        .collect::<Vec<_>>();
    let mut app = Journey::code();
    open_diff_chat(&mut app);
    let mut initial = app.hold(DIFF);
    app.tap("", "Diff");
    app.received(&mut initial);
    initial.release_http(&Value::Array(files).to_string());
    assert!(app.wait_for("0 of 100 files reviewed"));

    // Both names remain on screen when the bodies are folded.
    let target_open = |app: &Journey| {
        app.visible("fixture-100.txt")
            && app.visible("File 100 line 1")
            && app.visible("File 100 line 20")
    };
    app.tap("", "fixture-099.txt");
    app.tap("", "fixture-100.txt");
    assert!(!app.visible("File 99 line 20") && !app.visible("File 100 line 20"));
    app.tap("", "fixture-099.txt");
    assert!(app.visible("File 99 line 20"));
    assert!(!target_open(&app), "opening file 99 satisfied file 100");
    app.tap("", "fixture-099.txt");
    app.tap("", "fixture-100.txt");
    assert!(target_open(&app));
    assert!(!app.visible("File 99 line 20"));
    drop(app);
}
