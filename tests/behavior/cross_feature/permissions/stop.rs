use super::{ask, connected, pair, Journey};
use crate::serverkit::ReplyGate;
use serde_json::{json, Value};

fn turn(app: &mut Journey, session: &str) -> ReplyGate {
    let mut prompt = app.hold("session/prompt");
    app.type_text("Message goose…", &format!("prompt for {session}"));
    app.tap("", "Send");
    assert_eq!(app.received(&mut prompt)["sessionId"], session);
    prompt
}

fn cancelled(id: &Value) -> (String, Value) {
    (
        "test/response".to_owned(),
        json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}}),
    )
}

#[test]
fn completed_stop_cannot_cancel_a_later_turn_in_the_same_chat() {
    let mut app = connected();
    let first = turn(&mut app, "B");
    let stop = app.hold_click("Stop");
    app.reply(first, Ok(json!({"stopReason":"end_turn"})));
    assert!(app.send_enabled());
    stop(&mut app);
    app.round_trip();
    let after_completion = app.stop_traffic();

    let next = turn(&mut app, "B");
    app.emit(ask("B", &json!(9)));
    assert!(app.wait_for("B request"));
    stop(&mut app);
    app.round_trip();
    assert_eq!((after_completion, app.stop_traffic()), (vec![], vec![]));
    assert!(app.visible("B request"));
    assert_eq!(app.visible_count("", "Stop"), 1);
    // Prompt completion queues a permission reply on the client. Fence the
    // socket after the server receives it so extra frames count too.
    let mut response = app.hold("response");
    app.queue_reply(next, Ok(json!({"stopReason":"end_turn"})));
    app.received(&mut response);
    app.round_trip();
    assert_eq!(app.stop_traffic(), [cancelled(&json!(9))]);
}

#[test]
fn stale_stop_and_late_replay_leave_the_open_chats_permission_actionable() {
    let mut app = connected();
    app.open_chats();
    app.tap("", "A");
    app.round_trip();
    let first = turn(&mut app, "A");
    let stale = app.hold_click("Stop");
    app.open_chats();
    app.tap("", "B");
    app.round_trip();
    let second = turn(&mut app, "B");

    let mut replay = app.hold("session/load");
    app.open_chats();
    app.tap("", "A");
    assert_eq!(app.received(&mut replay)["sessionId"], "A");
    let mut current = app.hold("session/load");
    app.open_chats();
    app.tap("", "B");
    assert_eq!(app.received(&mut current)["sessionId"], "B");
    assert!(app.visible("Loading history…"));
    app.type_text("Message goose…", "keep B draft");
    pair(&mut app);
    let late_approval = app.hold_click("Allow once");
    stale(&mut app);
    app.round_trip();
    assert_eq!(app.stop_traffic(), []);
    assert!(app.visible("+1 more waiting"));

    app.push_history(
        "A",
        &[json!({"sessionUpdate":"agent_message_chunk",
        "content":{"type":"text","text":"late A history"}})],
    );
    app.release_and_wait(replay);
    assert_eq!(app.stop_traffic(), []);
    assert!(app.visible("+1 more waiting"));
    assert!(app.visible("Loading history…"));
    app.release_and_wait(current);
    assert!(!app.visible("Loading history…"));
    app.reply(first, Ok(json!({"stopReason":"end_turn"})));
    assert!(app.wait_for("B request"));
    late_approval(&mut app);
    stale(&mut app);
    app.round_trip();
    assert_eq!(app.stop_traffic(), [cancelled(&json!(7))]);
    assert!(app.visible("B request"));
    assert_eq!(app.draft(), "keep B draft");
    assert!(!app.transcript_html().contains("late A history"));
    assert_eq!(app.visible_count("", "Stop"), 1);

    let stop = app.hold_click("Stop");
    stop(&mut app);
    stop(&mut app);
    app.round_trip();
    let expected = [
        cancelled(&json!(7)),
        cancelled(&json!("7")),
        ("session/cancel".to_owned(), json!({"sessionId":"B"})),
    ];
    assert_eq!(app.stop_traffic(), expected);
    assert!(!app.visible("Permission request"));
    app.reply(second, Ok(json!({"stopReason":"cancelled"})));
    assert_eq!(app.stop_traffic(), expected);
    assert!(app.send_enabled());
    assert_eq!(app.draft(), "keep B draft");
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[test]
fn desktop_stop_cannot_follow_a_sidebar_switch() {
    let mut app = crate::behavior::goose::chat_app(Journey::desktop_home());
    app.tap("original", "original");
    app.round_trip();
    let first = turn(&mut app, "original");
    let stale = app.hold_click("Stop");
    app.tap("second", "second");
    app.round_trip();
    let second = turn(&mut app, "second");
    stale(&mut app);
    app.round_trip();
    assert_eq!(app.stop_traffic(), []);
    app.release_and_wait(first);
    app.tap("", "Stop");
    app.reply(second, Ok(json!({"stopReason":"cancelled"})));
    assert_eq!(app.calls("session/cancel"), [json!({"sessionId":"second"})]);
}
