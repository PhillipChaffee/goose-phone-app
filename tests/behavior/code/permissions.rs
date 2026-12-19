use crate::{serverkit::ReplyGate, support::Journey};
use serde_json::json;

const POST: &str = "POST /chat/notes-1/session/ses_1/permissions/per_1";
const PENDING: &str = "GET /chat/notes-1/permission";
const EVENTS: &str = "GET /chat/notes-1/event";
const REPORT: &str = "GET /api/permissions";
const ASK: &str = r#"[{"id":"per_1","sessionID":"ses_1","type":"bash","title":"Run build"}]"#;

fn streaming() -> (Journey, ReplyGate) {
    let mut app = Journey::code_with_modal();
    assert!(app.wait_for("Approve"));
    let mut events = app.hold(EVENTS);
    let mut pending = app.hold(PENDING);
    app.tap("", "Quickstart");
    app.received(&mut events);
    app.received(&mut pending);
    app.finish_code_response(PENDING, || pending.release_http(ASK));
    assert!(app.wait_for("Allow once"));
    (app, events)
}

fn refresh(app: &mut Journey, body: &str) {
    let mut report = app.hold(REPORT);
    app.refresh_code_list();
    app.received(&mut report);
    app.finish_code_response(REPORT, || report.release_http(body));
}

#[test]
fn only_a_reachable_valid_report_can_clear_the_card() {
    let mut app = Journey::code();
    assert!(app.wait_for("Approve"));
    for body in [
        r#"{"version":1}"#,
        r#"{"permissions":[{"chatId":"notes-1","id":"per_1"}]}"#,
        r#"{"permissions":[],"unreachable":["notes-1"]}"#,
    ] {
        refresh(&mut app, body);
        assert!(app.visible("Approve or deny Run build"));
    }
    refresh(&mut app, r#"{"version":1,"permissions":[]}"#);
    assert!(!app.visible("Approve"));
    drop(app);
}

#[test]
fn rejected_list_decision_stays_actionable() {
    let (mut app, _events) = streaming();
    app.visit_root("Code");
    let mut reply = app.hold(POST);
    let mut check = app.hold(PENDING);
    app.tap("Quickstart", "Approve");
    assert_eq!(app.received(&mut reply), json!({"response":"once"}));
    reply.release_http_status(409, "{}");
    app.received(&mut check);
    app.finish_code_response(PENDING, || check.release_http(ASK));
    assert!(app.wait_for("Approve or deny Run build"));
    assert!(!app.visible("Allow once"));
    assert_eq!(app.calls(POST).len(), 1);
    assert_eq!(app.calls("GET /chat/notes-1/session").len(), 1);
}

#[test]
fn modal_choices_target_the_parked_request_once() {
    for (button, response) in [
        ("Allow once", "once"),
        ("Always allow", "always"),
        ("Reject", "reject"),
    ] {
        let (mut app, _events) = streaming();
        let mut reply = app.hold(POST);
        app.tap("", button);
        assert_eq!(app.received(&mut reply), json!({"response":response}));
        app.finish_code_response(POST, || reply.release());
        assert!(!app.visible("Allow once"));
        assert_eq!(app.calls(POST).len(), 1);
    }
}

fn remote_reply(app: &mut Journey, events: ReplyGate) {
    const REPLY: &str = concat!(
        r#"data: {"type":"permission.replied","properties":{"permissionID":"per_1"}}"#,
        "\n\n"
    );
    app.finish_code_response(EVENTS, || events.release_http(REPLY));
}

fn stale_report_after_switch(app: &mut Journey) {
    app.visit_root("Code");
    let _events = app.hold("GET /chat/notes-2/event");
    let mut ready = app.hold("GET /chat/notes-2/permission");
    app.tap("", "Other notes");
    app.received(&mut ready);
    app.finish_code_response("GET /chat/notes-2/permission", || ready.release_http("[]"));
    app.visit_root("Code");
    refresh(
        app,
        &json!({"permissions":[
            {"chatId":"notes-1","id":"per_1","sessionID":"ses_1","title":"Run build"},
            {"chatId":"notes-1","id":"per_2","sessionID":"ses_1","title":"Later request"}
        ]})
        .to_string(),
    );
    assert!(app.visible("Approve or deny Later request"));
    assert!(!app.visible("Approve or deny Run build"));
}

#[test]
fn remote_answer_before_a_local_failure_survives_a_stale_poll() {
    let (mut app, events) = streaming();
    let mut reply = app.hold(POST);
    app.tap("", "Reject");
    app.received(&mut reply);
    remote_reply(&mut app, events);
    app.finish_code_response(POST, || reply.release_http_status(409, "{}"));
    stale_report_after_switch(&mut app);
    assert_eq!(app.calls(PENDING).len(), 1);
    assert_eq!(app.calls(POST).len(), 1);
}

#[test]
fn remote_answer_wins_over_a_stale_permission_check() {
    let (mut app, events) = streaming();
    let mut reply = app.hold(POST);
    let mut check = app.hold(PENDING);
    app.tap("", "Reject");
    app.received(&mut reply);
    reply.release_http_status(409, "{}");
    app.received(&mut check);
    remote_reply(&mut app, events);
    app.finish_code_response(PENDING, || check.release_http(ASK));
    stale_report_after_switch(&mut app);
    assert_eq!(app.calls(POST).len(), 1);
}

#[test]
fn disconnected_answer_remains_unresolved_when_the_check_is_invalid() {
    let (mut app, _events) = streaming();
    let mut reply = app.hold(POST);
    let mut check = app.hold(PENDING);
    app.tap("", "Allow once");
    app.received(&mut reply);
    drop(reply);
    app.received(&mut check);
    app.finish_code_response(PENDING, || check.release_http("{}"));
    assert!(app.wait_for("Allow once"));
    assert_eq!(app.calls(POST).len(), 1);
}

#[test]
fn expired_or_replaced_requests_do_not_return() {
    for pending in ["[]", r#"[{"id":"per_1","sessionID":"other"}]"#] {
        let (mut app, _events) = streaming();
        let mut reply = app.hold(POST);
        let mut check = app.hold(PENDING);
        app.tap("", "Allow once");
        app.received(&mut reply);
        reply.release_http_status(409, "{}");
        app.received(&mut check);
        app.finish_code_response(PENDING, || check.release_http(pending));
        assert!(!app.visible("Allow once"));
        assert_eq!(app.calls(POST).len(), 1);
    }
}

#[test]
fn a_background_list_answer_uses_the_request_session() {
    let mut app = Journey::code_with_modal();
    assert!(app.wait_for("Approve"));
    let _events = app.hold("GET /chat/notes-2/event");
    app.tap("", "Other notes");
    assert!(app.wait_for_bubble("Other history"));
    assert!(!app.visible("Allow once"));
    app.visit_root("Code");
    let mut reply = app.hold(POST);
    app.tap("Quickstart", "Deny");
    assert_eq!(app.received(&mut reply), json!({"response":"reject"}));
    app.finish_code_response(POST, || reply.release_http_status(404, "{}"));
    assert!(!app.visible("Approve"));
    assert!(app.calls(PENDING).is_empty());
    assert_eq!(
        app.routes()
            .iter()
            .filter(|route| route.starts_with("POST "))
            .count(),
        1
    );
}

#[test]
fn a_reused_request_id_belongs_to_the_new_session() {
    for failed in [false, true] {
        let mut app = Journey::code();
        assert!(app.wait_for("Approve"));
        if failed {
            let mut reply = app.hold(POST);
            let mut check = app.hold(PENDING);
            app.tap("Quickstart", "Deny");
            app.received(&mut reply);
            reply.release_http_status(409, "{}");
            app.received(&mut check);
            app.finish_code_response(PENDING, || {
                check.release_http(r#"[{"id":"per_1","sessionID":"other"}]"#);
            });
        }
        refresh(
            &mut app,
            r#"{"permissions":[{"chatId":"notes-1","id":"per_1","sessionID":"other","title":"New request"}]}"#,
        );
        assert!(app.visible("Approve or deny New request"));
        let mut next = app.hold("POST /chat/notes-1/session/other/permissions/per_1");
        app.tap("Quickstart", "Approve");
        assert_eq!(app.received(&mut next), json!({"response":"once"}));
        assert_eq!(app.calls(POST).len(), usize::from(failed));
        next.release();
    }
}

#[test]
fn a_partial_event_cannot_hide_the_complete_ask() {
    let (mut app, events) = streaming();
    let frames = concat!(
        r#"data: {"type":"permission.replied","properties":{"permissionID":"per_1"}}"#,
        "\n\n",
        r#"data: {"type":"permission.updated","properties":{"id":"per_2","title":"Incomplete"}}"#,
        "\n\n",
        r#"data: {"type":"permission.asked","properties":{"id":"per_2","sessionID":"ses_1","title":"Complete"}}"#,
        "\n\n"
    );
    app.finish_code_response(EVENTS, || events.release_http(frames));
    assert!(app.wait_for("Complete"));
    assert!(!app.visible("Incomplete"));
}

#[test]
fn reconnect_checks_pending_answers_without_sending_again() {
    let mut app = Journey::code();
    assert!(app.wait_for("Approve"));
    let mut reply = app.hold(POST);
    app.tap("Quickstart", "Approve");
    app.received(&mut reply);
    app.reconnect_code_manager();
    assert!(app.wait_for("Approve"));
    assert_eq!(app.calls(POST).len(), 1);
    reply.release();
}
