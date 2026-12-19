use serde_json::json;
use std::time::Duration;

const QUICKSTART_PROMPT: &str = "POST /chat/notes-1/session/ses_1/prompt_async";
const OTHER_HISTORY: &str = "GET /chat/notes-2/session/ses_other/message";
const CODE_INPUT: &str = "Message the code agent…";

fn prompt_routes(app: &Journey) -> Vec<String> {
    app.routes()
        .into_iter()
        .filter(|r| r.contains("/prompt_async"))
        .collect()
}

fn attach_file(app: &mut Journey, name: &str) {
    let pick = app.pick_file(name);
    app.finish_pick(&pick);
    assert!(app.visible(name));
}

fn prepared_turn(model: Option<&str>) -> (Journey, crate::serverkit::ReplyGate) {
    let mut app = Journey::code();
    assert!(app.wait_for("Other notes"));
    let stream = app.hold("GET /chat/notes-2/event");
    app.tap("", "Other notes");
    assert!(app.wait_for_bubble("Other history"));
    assert_eq!(app.visible_count("", "Stop"), 0);
    app.choose_code_options(model);
    app.type_text(CODE_INPUT, "Review notes");
    attach_file(&mut app, "a.txt");
    (app, stream)
}

#[expect(
    clippy::expect_used,
    reason = "a file on the wire must have a valid data URL"
)]
fn check_parts(body: &Value, text: &str) {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let parts = body["parts"].as_array().expect("prompt parts");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], json!({"type":"text","text":text}));
    assert_eq!(parts[1]["filename"], "a.txt");
    assert_eq!(parts[1]["type"], "file");
    assert_eq!(parts[1]["mime"], "text/plain");
    let bytes = parts[1]["url"]
        .as_str()
        .and_then(|url| url.strip_prefix("data:text/plain;base64,"))
        .expect("text attachment");
    assert_eq!(STANDARD.decode(bytes).expect("base64"), b"a");
}

fn check_options(body: &Value, model: Option<&str>) {
    check_parts(body, "Review notes");
    assert_eq!(body["agent"], "build");
    assert_eq!(body["variant"], "high");
    if let Some(id) = model {
        assert_eq!(body["model"], json!({"providerID":"p","modelID":id}));
    } else {
        assert!(body.get("model").is_none());
    }
}

#[test]
fn invalid_model_preserves_draft() {
    for (reference, id) in [
        (None, None),
        (Some("p/m"), Some("m")),
        (Some("p/family/name"), Some("family/name")),
    ] {
        let (mut app, _stream) = prepared_turn(reference);
        let mut post = app.hold(PROMPT);
        app.tap("", "Send");
        check_options(&app.received(&mut post), id);
        assert_eq!(prompt_routes(&app), [PROMPT]);
        post.release();
    }

    let outcomes = ["missing-slash", "/m", "p/", ""].map(|reference| {
        let (mut app, _stream) = prepared_turn(Some(reference));
        app.tap("", "Send");
        let mut chats = app.hold("GET /api/chats");
        app.refresh_code_list();
        app.received(&mut chats);
        chats.release();
        (
            prompt_routes(&app).len(),
            app.draft() == "Review notes",
            app.visible("a.txt"),
            !app.bubble_visible("Review notes"),
            app.visible_count("", "Stop") == 0,
        )
    });
    assert_eq!(outcomes, [(0, true, true, true, true); 4]);
}

fn open_quickstart(app: &mut Journey) {
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
}

fn edit_quickstart(app: &mut Journey) {
    app.type_text(CODE_INPUT, "New draft");
    attach_file(app, "b.txt");
}

fn check_quickstart(app: &Journey) {
    assert!(app.bubble_visible("A-only"));
    assert!(!app.bubble_visible("Fix notes"));
    assert!(!app.bubble_visible("Review notes"));
    assert_eq!(app.draft(), "New draft");
    assert!(app.visible("b.txt"));
    assert!(!app.visible("a.txt"));
}

// Replay the actual accepted prompt on the target's history route. The
// assistant reply distinguishes that read from any local optimistic bubble.
fn check_received_history(
    app: &mut Journey,
    history: crate::serverkit::ReplyGate,
    body: &Value,
    text: &str,
) {
    let mut parts = body["parts"].clone();
    for index in 0..2 {
        parts[index]["id"] = json!(format!("part_{index}"));
        parts[index]["messageID"] = json!("received");
    }
    history.release_http(
        &json!([
            {"info":{"id":"received","role":"user","sessionID":"ses_other"}, "parts":parts},
            {"info":{"id":"reply","role":"assistant","sessionID":"ses_other"},
             "parts":[{"id":"answer","messageID":"reply","type":"text","text":"Received notes"}]}
        ])
        .to_string(),
    );
    assert!(app.wait_for_history("Received notes"));
    assert_eq!(app.code_history_count(text), 1);
    assert!(app.visible("a.txt"));
}

#[test]
fn delayed_first_prompt_keeps_its_target() {
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    let mut sessions = app.hold("GET /chat/notes-2/session");
    let mut post = app.hold(PROMPT);
    app.tap("", START);
    app.received(&mut create);
    create
        .release_http(r#"{"id":"notes-2","repo":"notes","title":"Fix notes","status":"running"}"#);
    app.received(&mut sessions);
    open_quickstart(&mut app);
    edit_quickstart(&mut app);
    app.advance_code_clock(Duration::from_millis(1100));
    assert!(prompt_routes(&app).is_empty(), "{:?}", app.routes());
    sessions.release();
    let body = app.received(&mut post);
    check_parts(&body, "Fix notes");
    assert_eq!(
        body["model"],
        json!({"providerID":"opencode","modelID":"model"})
    );
    assert_eq!(body["agent"], "plan");
    app.finish_code_response(PROMPT, || post.release());
    check_quickstart(&app);
    assert_eq!(app.visible_count("", "Stop"), 0);
    let mut history = app.hold(OTHER_HISTORY);
    app.visit_root("Code");
    assert!(app.wait_for("Other notes"));
    app.tap("", "Other notes");
    app.received(&mut history);
    check_received_history(&mut app, history, &body, "Fix notes");
    assert!(!app.bubble_visible("A-only"));
    assert_eq!(prompt_routes(&app), [PROMPT]);
    drop(app);
}

#[test]
fn existing_session_keeps_the_choices_at_dispatch() {
    let (mut app, _stream) = prepared_turn(Some("p/family/name"));
    let mut post = app.hold(PROMPT);
    app.send_then_switch_before_dispatch();
    check_options(&app.received(&mut post), Some("family/name"));
    assert!(app.wait_for_bubble("A-only"));
    assert_eq!(prompt_routes(&app), [PROMPT]);
    post.release();
}

#[test]
fn refused_prompt_recovers_text_and_files_beside_new_edits() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut post);
    app.type_text(CODE_INPUT, "More notes");
    attach_file(&mut app, "later.txt");
    post.release_http_status(400, r#"{"error":"refused"}"#);
    app.wait_for_code_error("Prompt failed");
    app.advance_code_clock(Duration::from_secs(4));
    assert_eq!(app.draft(), "Review notes\nMore notes");
    assert!(app.visible("a.txt") && app.visible("later.txt"));
    assert!(!app.bubble_visible("Review notes"));
    assert_eq!(prompt_routes(&app), [PROMPT]);
}

#[test]
fn lost_prompt_reply_reconciles_history_without_resending() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    let mut history = app.hold(OTHER_HISTORY);
    app.tap("", "Send");
    let body = app.received(&mut post);
    drop(post);
    app.received(&mut history);
    check_received_history(&mut app, history, &body, "Review notes");
    assert_eq!(app.draft(), "");
    assert_eq!(prompt_routes(&app), [PROMPT]);
}

fn start_quickstart_turn(app: &mut Journey) -> crate::serverkit::ReplyGate {
    let mut running = app.hold(QUICKSTART_PROMPT);
    open_quickstart(app);
    app.type_text(CODE_INPUT, "Quickstart turn");
    app.tap("", "Send");
    app.received(&mut running);
    edit_quickstart(app);
    assert_eq!(app.visible_count("", "Stop"), 1);
    running
}

#[test]
fn delayed_session_creation_preserves_the_target_and_isolates_refusal() {
    let mut app = Journey::code();
    assert!(app.wait_for("Other notes"));
    let mut empty = app.hold("GET /chat/notes-2/session");
    let mut ready = app.hold("GET /chat/notes-2/permission");
    app.tap("", "Other notes");
    app.received(&mut empty);
    empty.release_http("[]");
    app.received(&mut ready);
    app.choose_code_options(Some("p/family/name"));
    app.type_text(CODE_INPUT, "Review notes");
    attach_file(&mut app, "a.txt");
    let mut create = app.hold("POST /chat/notes-2/session");
    let mut post = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut create);
    let stream = app.hold("GET /chat/notes-1/event");
    let running = start_quickstart_turn(&mut app);
    create.release_http(r#"{"id":"ses_other","title":"Other notes"}"#);
    check_options(&app.received(&mut post), Some("family/name"));
    app.finish_code_response(PROMPT, || {
        post.release_http_status(400, r#"{"error":"refused"}"#);
    });
    check_quickstart(&app);
    assert_eq!(app.visible_count("", "Stop"), 1);
    assert_eq!(app.calls("POST /chat/notes-2/session").len(), 1);
    assert_eq!(prompt_routes(&app), [QUICKSTART_PROMPT, PROMPT]);
    running.release();
    stream.release();
    ready.release();
}

#[test]
fn delayed_abort_cannot_stop_another_chat() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    let abort_route = "POST /chat/notes-2/session/ses_other/abort";
    let mut abort = app.hold(abort_route);
    app.tap("", "Send");
    app.received(&mut post);
    app.tap("", "Stop");
    app.received(&mut abort);
    post.release();
    let stream = app.hold("GET /chat/notes-1/event");
    let running = start_quickstart_turn(&mut app);
    app.finish_code_response(abort_route, || abort.release_http_status(204, ""));
    check_quickstart(&app);
    assert_eq!(app.visible_count("", "Stop"), 1);
    let aborts: Vec<_> = app
        .routes()
        .into_iter()
        .filter(|r| r.contains("/abort"))
        .collect();
    assert_eq!(aborts, [abort_route]);
    running.release();
    stream.release();
}

#[test]
fn unmatched_lost_reply_keeps_a_visible_delivery_warning() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    let mut history = app.hold(OTHER_HISTORY);
    app.tap("", "Send");
    app.received(&mut post);
    drop(post);
    app.received(&mut history);
    history.release();
    assert!(app.wait_for("Delivery uncertain"));
    app.advance_code_clock(Duration::from_secs(4));
    assert!(app.visible("Delivery uncertain"));
    assert_eq!(prompt_routes(&app), [PROMPT]);
}

#[test]
fn refusal_does_not_displace_newer_files_in_a_full_tray() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut post);
    let files = [
        "one.txt",
        "two.txt",
        "three.txt",
        "four.txt",
        "five.txt",
        "six.txt",
    ];
    for name in files {
        attach_file(&mut app, name);
    }
    post.release_http_status(400, r#"{"error":"refused"}"#);
    app.wait_for_code_error("Prompt failed");
    assert!(app.error_text().contains("composer is full"));
    assert_eq!(app.draft(), "Review notes");
    assert_eq!(app.visible_count("", "Remove a.txt"), 0);
    for name in files {
        assert_eq!(app.visible_count("", &format!("Remove {name}")), 1);
    }
    assert_eq!(prompt_routes(&app), [PROMPT]);
}

#[test]
fn refused_turn_is_recoverable_when_its_own_session_reopens() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    app.tap("", "Send");
    app.received(&mut post);
    open_quickstart(&mut app);
    edit_quickstart(&mut app);
    app.finish_code_response(PROMPT, || {
        post.release_http_status(400, r#"{"error":"refused"}"#);
    });
    check_quickstart(&app);
    let mut ready = app.hold("GET /chat/notes-2/permission");
    app.visit_root("Code");
    assert!(app.wait_for("Other notes"));
    app.tap("", "Other notes");
    app.received(&mut ready);
    assert_eq!(app.draft(), "Review notes");
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
    assert!(!app.visible("b.txt"));
    assert!(!app.bubble_visible("Review notes"));
    assert_eq!(prompt_routes(&app), [PROMPT]);
    ready.release();
}

#[test]
fn lost_reply_requires_a_new_message_with_all_the_sent_parts() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    let mut history = app.hold(OTHER_HISTORY);
    app.tap("", "Send");
    let body = app.received(&mut post);
    drop(post);
    app.received(&mut history);
    let replay = |id: &str| {
        let mut parts = body["parts"].clone();
        for index in 0..2 {
            parts[index]["messageID"] = json!(id);
            parts[index]["id"] = json!(format!("{id}_{index}"));
        }
        json!({"info":{"role":"user","id":id,"sessionID":"ses_other"},"parts":parts})
    };
    let mut wrong_file = replay("similar");
    wrong_file["parts"][1]["url"] = json!("data:text/plain;base64,Yg==");
    history.release_http(&json!([replay("msg_2"),wrong_file]).to_string());
    assert!(app.wait_for("Delivery uncertain"));
    assert_eq!(app.draft(), "Review notes");
    assert_eq!(app.visible_count("", "Remove a.txt"), 1);
    assert_eq!(prompt_routes(&app), [PROMPT]);
}

#[test]
fn retry_after_opening_lookup_failure_follows_the_resolved_session() {
    let mut app = new_chat_form();
    let mut create = app.hold(CREATE);
    let mut sessions = app.hold("GET /chat/notes-2/session");
    app.tap("", START);
    app.received(&mut create);
    create.release_http(r#"{"id":"notes-2","repo":"notes","title":"Fix notes","status":"running"}"#);
    app.received(&mut sessions);
    sessions.release_http_status(503, "{}");
    app.wait_for_code_error("Session lookup failed");
    assert_eq!(app.draft(), "Fix notes");
    assert!(app.visible("a.txt"));
    let mut events = app.hold("GET /chat/notes-2/event");
    let mut ready = app.hold("GET /chat/notes-2/permission");
    let mut post = app.hold(PROMPT);
    app.tap("", "Send");
    check_parts(&app.received(&mut post), "Fix notes");
    app.received(&mut ready);
    app.received(&mut events);
    assert_eq!(app.visible_count("", "Stop"), 1);
    post.release();
    events.release_http("data: {\"type\":\"session.idle\",\"properties\":{\"sessionID\":\"ses_other\"}}\n\n");
    ready.release();
    app.wait_for_code_idle();
    assert_eq!(prompt_routes(&app), [PROMPT]);
    drop(app);
}

#[test]
fn failed_delivery_check_waits_for_fresh_history_before_retry() {
    let (mut app, _stream) = prepared_turn(Some("p/m"));
    let mut post = app.hold(PROMPT);
    let mut history = app.hold(OTHER_HISTORY);
    app.tap("", "Send");
    let body = app.received(&mut post);
    drop(post);
    app.received(&mut history);
    history.release_http_status(503, "{}");
    assert!(app.wait_for("Delivery uncertain"));
    assert_eq!(app.draft(), "");
    open_quickstart(&mut app);
    let mut history = app.hold(OTHER_HISTORY);
    app.visit_root("Code");
    assert!(app.wait_for("Other notes"));
    app.tap("", "Other notes");
    app.received(&mut history);
    check_received_history(&mut app, history, &body, "Review notes");
    assert!(!app.visible("Delivery uncertain"));
    assert_eq!(app.draft(), "");
    assert_eq!(prompt_routes(&app), [PROMPT]);
    drop(app);
}

fn cached_turn_after_failed_session_list() -> Journey {
    let mut app = Journey::code();
    assert!(app.wait_for("Quickstart"));
    app.tap("", "Quickstart");
    assert!(app.wait_for_bubble("A-only"));
    app.visit_root("Code");
    assert!(app.wait_for("Quickstart"));
    let mut sessions = app.hold("GET /chat/notes-1/session");
    app.tap("", "Quickstart");
    app.received(&mut sessions);
    sessions.release_http_status(503, "{}");
    app.wait_for_code_error("Chat unreachable");
    assert!(app.bubble_visible("A-only"));
    app.type_text(CODE_INPUT, "Review cached notes");
    attach_file(&mut app, "a.txt");
    app
}

#[test]
fn cached_turn_revalidates_its_session_when_the_list_order_changes() {
    let mut app = cached_turn_after_failed_session_list();
    let mut sessions = app.hold("GET /chat/notes-1/session");
    let mut post = app.hold(QUICKSTART_PROMPT);
    app.tap("", "Send");
    app.received(&mut sessions);
    sessions.release_http(r#"[{"id":"ses_2"},{"id":"ses_1"}]"#);
    check_parts(&app.received(&mut post), "Review cached notes");
    assert_eq!(prompt_routes(&app), [QUICKSTART_PROMPT]);
    post.release();
    drop(app);
}

#[test]
fn missing_cached_session_restores_input_without_selecting_another() {
    let mut app = cached_turn_after_failed_session_list();
    let mut sessions = app.hold("GET /chat/notes-1/session");
    app.tap("", "Send");
    app.received(&mut sessions);
    sessions.release_http(r#"[{"id":"ses_2"}]"#);
    app.wait_for_code_error("Session lookup failed");
    assert!(app.bubble_visible("A-only"));
    assert_eq!(app.draft(), "Review cached notes");
    assert!(app.visible("a.txt"));
    assert!(prompt_routes(&app).is_empty());
    assert!(app.calls("POST /chat/notes-1/session").is_empty());
    drop(app);
}
