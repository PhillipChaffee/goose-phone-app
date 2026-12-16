use super::{ask, connected, relaunch};
use serde_json::json;

const MESSAGE: &str = "Read the synthetic notes";
const NOTICE: &str =
    "B request was waiting on your answer when the app closed. Review the chat before trying again.";

fn check_unanswered_notice(replays_message: bool) {
    let mut app = connected();
    let mut pending = app.hold("session/prompt");
    app.type_text("Message goose…", MESSAGE);
    app.tap("", "Send");
    let sent = app.received(&mut pending);
    assert_eq!(sent["sessionId"], "B");
    assert_eq!(sent["prompt"][0]["text"], MESSAGE);

    app.emit(ask("B", &json!(7)));
    assert!(app.wait_for("B request"));
    app.wait_for_saved_request("B request");
    relaunch(&mut app);
    drop(pending);

    let mut load = app.hold("session/load");
    app.open_chats();
    app.tap("", "B");
    assert_eq!(app.received(&mut load)["sessionId"], "B");
    if replays_message {
        app.push_history(
            "B",
            &[json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":MESSAGE}})],
        );
    }
    app.release_and_wait(load);

    let transcript = app.transcript_html();
    assert_eq!(
        transcript.matches(MESSAGE).count(),
        usize::from(replays_message),
        "{transcript}"
    );
    assert_eq!(app.visible_count("", "Dismiss"), 1);
    assert_eq!(app.visible_count("", "Allow once"), 0);
    assert_eq!(app.calls("session/prompt"), [sent]);
    assert!(app.calls("test/response").is_empty());
    assert!(app.visible(NOTICE), "{transcript}");

    app.tap("", "Dismiss");
    app.round_trip();
    assert_eq!(app.visible_count("", "Dismiss"), 0);
    assert_eq!(app.calls("session/prompt").len(), 1);
    assert!(app.calls("test/response").is_empty());
    drop(app);
}

#[test]
fn unanswered_permission_notice_without_replayed_message() {
    check_unanswered_notice(false);
}

#[test]
fn unanswered_permission_notice_with_replayed_message() {
    check_unanswered_notice(true);
}

#[test]
fn chats_reports_interruption_when_permission_delivery_is_unknown() {
    let mut app = connected();
    app.emit(ask("B", &json!(7)));
    assert!(app.wait_for("B request"));
    app.disconnect_before_receipt("Reject");
    relaunch(&mut app);

    assert!(app.visible("Permission request interrupted."));
    app.open_chats();
    app.tap("", "B");
    app.round_trip();
    assert!(app.visible(
        "The permission reply for B request was interrupted. Check the result before trying again."
    ));
    assert_eq!(app.visible_count("", "Dismiss"), 1);
    assert!(app.calls("session/prompt").is_empty());
    let responses = app.calls("test/response");
    drop(app);
    assert!(responses.len() <= 1);
    assert!(responses
        .iter()
        .all(|reply| reply["result"]["outcome"]["optionId"] == "opaque:no"));
}
