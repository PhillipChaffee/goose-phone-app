mod notice;
mod stop;

use super::{Journey, KEY, URL};
use serde_json::{json, Value};

fn connected() -> Journey {
    let mut app = Journey::goose();
    app.type_text(URL, &app.url());
    app.type_text(KEY, "synthetic-a");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app.tap("", "B");
    app.round_trip();
    app
}

fn ask(session: &str, id: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"session/request_permission",
        "params":{"sessionId":session,"toolCall":{"toolCallId":"repeat","title":format!("{session} request")},
        "options":[{"optionId":"opaque:one","name":"allow_once"},
                   {"optionId":"opaque:always","name":"allow_always"},
                   {"optionId":"opaque:no","name":"reject_once"}]}})
}

fn pair(app: &mut Journey) {
    app.emit(json!([ask("A", &json!(7)), ask("B", &json!("7"))]));
    assert!(app.wait_for("Session: A"));
    assert!(app.visible("A request"));
    assert!(app.visible("+1 more waiting"));
}

fn relaunch(app: &mut Journey) {
    app.relaunch();
    app.type_text(KEY, "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app.round_trip();
}

fn interrupted_chats(app: &mut Journey) -> Vec<&'static str> {
    let mut labels = vec![];
    for label in ["A", "B"] {
        app.open_chats();
        app.tap("", label);
        app.round_trip();
        if app.visible_count("", "Dismiss") == 1 {
            labels.push(label);
        }
    }
    labels
}

#[test]
fn decisions_preserve_request_types_and_opaque_options() {
    let mut app = connected();
    pair(&mut app);
    let repeat = app.hold_click("Always allow");
    app.tap("", "Allow once");
    assert!(app.wait_for("B request"));
    repeat(&mut app);
    app.tap("", "Reject");
    app.round_trip();
    let replies = app.calls("test/response");
    let ids: Vec<_> = replies.iter().map(|r| r["id"].clone()).collect();
    assert_eq!(ids, [json!(7), json!("7")]);
    let choices: Vec<_> = replies
        .iter()
        .map(|r| &r["result"]["outcome"]["optionId"])
        .collect();
    assert_eq!(choices, ["opaque:one", "opaque:no"]);
    relaunch(&mut app);
    assert!(interrupted_chats(&mut app).is_empty());
    drop(app);
}

#[test]
fn permission_delivery_retains_unresolved_owner() {
    let mut app = connected();
    pair(&mut app);
    app.emit(json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":7}}));
    assert!(app.wait_for("B request"));
    relaunch(&mut app);
    assert_eq!(interrupted_chats(&mut app), ["B"]);
    assert!(app.calls("test/response").is_empty());
    drop(app);
}

#[test]
fn dismiss_only_one_interrupted_chat() {
    let mut app = connected();
    pair(&mut app);
    relaunch(&mut app);
    assert_eq!(interrupted_chats(&mut app), ["A", "B"]);
    app.tap("", "Dismiss");
    relaunch(&mut app);
    assert_eq!(interrupted_chats(&mut app), ["A"]);
    assert!(app.calls("test/response").is_empty());
    drop(app);
}

#[test]
fn retired_click_cannot_answer_reused_request_id() {
    let mut app = connected();
    app.emit(ask("A", &json!(7)));
    assert!(app.wait_for("A request"));
    let retired = app.hold_click("Allow once");
    let next = app.start_dial("synthetic-b");
    assert!(app.finish_dial(next));
    app.emit(ask("B", &json!(7)));
    assert!(app.wait_for("B request"));
    retired(&mut app);
    app.round_trip();
    let before = app.calls("test/response").len();
    if app.visible("B request") {
        app.tap("", "Always allow");
        app.round_trip();
    }
    let replies = app.calls("test/response");
    assert_eq!((before, replies.len()), (0, 1));
    assert_eq!(replies[0]["result"]["outcome"]["optionId"], "opaque:always");
    drop(app);
}

#[test]
fn unsent_answer_survives_as_an_interruption() {
    let mut app = connected();
    app.emit(ask("B", &json!(7)));
    assert!(app.wait_for("B request"));
    app.tap_without_client("Allow once");
    assert!(app.visible("Dismiss"));
    relaunch(&mut app);
    assert_eq!(interrupted_chats(&mut app), ["B"]);
    assert!(app.calls("test/response").is_empty());
    drop(app);
}

#[test]
fn unoffered_choice_leaves_the_request_actionable() {
    let mut app = connected();
    app.emit(ask("A", &json!(7)));
    assert!(app.wait_for("A request"));
    app.unoffered_answer();
    app.round_trip();
    assert!(app.calls("test/response").is_empty());
    assert!(app.visible("A request"));
    drop(app);
}

#[test]
fn cancelled_permission_ignores_a_late_answer() {
    let mut app = connected();
    pair(&mut app);
    let late = app.hold_click("Allow once");
    app.emit(json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":7}}));
    assert!(app.wait_for("B request"));
    late(&mut app);
    app.round_trip();
    assert!(app.calls("test/response").is_empty());
    assert!(app.visible("B request"));
    drop(app);
}

#[test]
fn closed_actor_cannot_consume_a_permission() {
    let mut app = connected();
    app.emit(ask("B", &json!(7)));
    assert!(app.wait_for("B request"));
    app.close_socket_before_pump();
    app.tap("", "Reject");
    assert!(app.visible("Dismiss"));
    relaunch(&mut app);
    assert_eq!(interrupted_chats(&mut app), ["B"]);
    assert!(app.calls("test/response").is_empty());
    drop(app);
}

#[test]
fn disconnect_with_a_write_outstanding_keeps_an_unknown_outcome() {
    let mut app = connected();
    app.emit(ask("B", &json!(7)));
    assert!(app.wait_for("B request"));
    app.disconnect_before_receipt("Reject");
    relaunch(&mut app);
    assert_eq!(interrupted_chats(&mut app), ["B"]);
    assert!(app.visible(
        "The permission reply for B request was interrupted. Check the result before trying again."
    ));
    assert!(app.calls("test/response").len() <= 1);
    drop(app);
}

#[test]
fn withdrawn_click_cannot_answer_reuse_on_the_same_connection() {
    let mut app = connected();
    app.emit(ask("A", &json!(7)));
    assert!(app.wait_for("A request"));
    let withdrawn = app.hold_click("Allow once");
    app.emit(json!([
        {"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":7}},
        ask("B", &json!(7))
    ]));
    assert!(app.wait_for("B request"));
    withdrawn(&mut app);
    app.round_trip();
    assert!(app.calls("test/response").is_empty());
    assert!(app.visible("B request"));
    app.tap("", "Reject");
    app.round_trip();
    let replies = app.calls("test/response");
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0]["result"]["outcome"]["optionId"], "opaque:no");
    drop(app);
}
