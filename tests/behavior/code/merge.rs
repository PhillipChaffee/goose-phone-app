use crate::{serverkit::ReplyGate, support::Journey};
use serde_json::{json, Value};

const PULLS: &str = "GET /api/chats/notes-1/pulls";
const MERGE: &str = "POST /api/chats/notes-1/pulls/42/merge";
const CONFIRM: &str = "Merge #42?";

fn pull(number: u64, state: &str) -> Value {
    json!({"number":number,"state":state,"base":"main","title":format!("Change {number}"),
        "draft":false,"mergeable":true,"checks":"passing"})
}

fn open(rows: &Value) -> Journey {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    let mut initial = app.hold(PULLS);
    app.tap("", "Quickstart");
    app.received(&mut initial);
    assert!(app.wait_for_bubble("A-only"));
    let mut list = app.hold(PULLS);
    app.tap("", "Pull requests");
    app.received(&mut list);
    initial.release();
    list.release_http(&json!({"pulls":rows}).to_string());
    assert!(app.wait_for("Change 42"));
    app
}

#[test]
fn merge_is_offered_only_for_eligible_pulls_and_cancel_never_posts() {
    let mut draft = pull(44, "open");
    draft["draft"] = json!(true);
    let mut failing = pull(45, "open");
    failing["checks"] = json!("failing");
    let mut pending = pull(46, "open");
    pending["checks"] = json!("pending");
    let mut app = open(&json!([
        pull(42, "open"),
        pull(43, "closed"),
        draft,
        failing,
        pending,
        pull(47, "merged")
    ]));
    for word in [
        "open",
        "closed",
        "draft",
        "checks failing",
        "checks running",
        "merged",
    ] {
        assert!(app.visible(word), "{word}");
    }
    for number in [43, 44, 45, 47] {
        assert_eq!(app.visible_count(&format!("Change {number}"), "Merge"), 0);
    }
    assert_eq!(app.visible_count("Change 46", "Merge"), 1);
    app.tap("Change 42", "Merge");
    app.tap(CONFIRM, "Cancel");
    assert!(!app.visible(CONFIRM));
    assert!(app.calls(MERGE).is_empty());
    drop(app);
}

fn confirm() -> (Journey, ReplyGate) {
    let mut app = open(&json!([pull(42, "open"), pull(43, "closed")]));
    let mut post = app.hold(MERGE);
    app.tap("Change 42", "Merge");
    assert!(app.calls(MERGE).is_empty());
    app.tap(CONFIRM, "Merge");
    assert_eq!(app.received(&mut post), json!({}));
    assert!(app.visible("Merging…"));
    (app, post)
}

#[test]
fn unconfirmed_merge_never_reports_success() {
    for (status, body) in [
        (200, r#"{"merged":false}"#),
        (
            200,
            r#"{"merged":false,"sha":"abc","pull":{"number":42,"state":"merged"}}"#,
        ),
        (200, r#"{"merged":true,"sha":" "}"#),
        (
            200,
            r#"{"merged":true,"pull":{"number":42,"state":"merged"}}"#,
        ),
        (
            200,
            r#"{"merged":true,"sha":"abc","pull":{"number":43,"state":"merged"}}"#,
        ),
        (
            200,
            r#"{"merged":true,"sha":"abc","pull":{"number":42,"state":"open"}}"#,
        ),
        (200, "{"),
        (409, r#"{"error":"branch moved"}"#),
        (422, r#"{"error":"review required"}"#),
        (0, ""),
    ] {
        let (mut app, post) = confirm();
        let mut refresh = app.hold(PULLS);
        if status == 0 {
            drop(post);
        } else {
            post.release_http_status(status, body);
        }
        app.received(&mut refresh);
        assert!(!app.visible("Merged #42"), "{body}");
        assert!(app.visible("Change 42"));
        assert!(app.visible("closed"));
        refresh.release_http(
            r#"{"pulls":[{"number":42,"state":"open","title":"Still open","mergeable":true}]}"#,
        );
        assert!(app.wait_for("Still open"));
        assert!(app.visible("open"));
        assert!(app.visible("Change 43"));
        assert!(!app.visible("Merged #42"));
        let expected = match status {
            409 => "branch moved",
            422 => "review required",
            _ => "Merge #42 unconfirmed",
        };
        assert!(app.visible(expected), "{body}");
        assert_eq!(app.calls(MERGE), [json!({})]);
    }
}

#[test]
fn positive_merge_with_sha_updates_only_the_selected_pull() {
    for body in [
        r#"{"merged":true,"sha":"abc"}"#,
        r#"{"merged":true,"sha":"abc","pull":{"number":42,"state":"merged","title":"Change 42"}}"#,
    ] {
        let (mut app, post) = confirm();
        post.release_http(body);
        assert!(app.wait_for("Merged #42"));
        assert!(app.visible("merged"));
        assert_eq!(app.visible_count("Change 42", "Merge"), 0);
        assert!(app.visible("Change 43"));
        assert!(app.visible("closed"));
        assert_eq!(app.calls(MERGE), [json!({})]);
    }
}

#[test]
fn a_missing_sha_waits_for_the_specific_merged_pull() {
    for body in [
        r#"{"merged":true}"#,
        r#"{"merged":true,"pull":{"number":42,"state":"merged"}}"#,
    ] {
        let (mut app, post) = confirm();
        let mut refresh = app.hold(PULLS);
        post.release_http(body);
        app.received(&mut refresh);
        assert!(!app.visible("Merged #42"));
        refresh.release_http(&json!({"pulls":[pull(42,"merged")]}).to_string());
        assert!(app.wait_for("Merged #42"));
        assert!(app.visible("merged"));
        assert!(app.visible("Change 43"));
        assert_eq!(app.calls(MERGE), [json!({})]);
    }
}

#[test]
fn refusal_remains_visible_during_and_after_a_failed_reread() {
    let (mut app, post) = confirm();
    let mut refresh = app.hold(PULLS);
    post.release_http_status(409, r#"{"error":"branch moved"}"#);
    app.received(&mut refresh);
    assert!(app.wait_for("branch moved"));
    refresh.release_http_status(503, "{}");
    assert!(app.wait_for("Merge"));
    assert!(app.visible("branch moved"));
    assert!(app.visible("open"));
    assert_eq!(app.calls(MERGE), [json!({})]);
}

#[test]
fn refreshing_eligibility_hides_stale_merge_actions() {
    let mut app = open(&json!([pull(42, "open")]));
    let mut refresh = app.hold(PULLS);
    app.refresh_feature("pulls");
    app.received(&mut refresh);
    assert!(!app.visible("Merge"));
    refresh.release_http(&json!({"pulls":[pull(42,"closed")]}).to_string());
    assert!(app.wait_for("closed"));
    assert!(!app.visible("Merge"));
    assert!(app.calls(MERGE).is_empty());
    drop(app);
}

#[test]
fn ambiguous_or_malformed_rereads_cannot_confirm_a_merge() {
    for rows in [
        json!([pull(42, "merged"), pull(42, "open")]),
        json!([[42, "Title", "merged"]]),
        json!([pull(43, "merged")]),
    ] {
        let (mut app, post) = confirm();
        let mut refresh = app.hold(PULLS);
        post.release_http(r#"{"merged":true}"#);
        app.received(&mut refresh);
        refresh.release_http(&json!({"pulls":rows}).to_string());
        assert!(app.wait_for("Merge"), "{rows}");
        assert!(app.visible("Merge #42 unconfirmed"));
        assert!(!app.visible("Merged #42"));
        assert!(app.visible("open"));
        assert_eq!(app.calls(MERGE), [json!({})]);
    }
}
