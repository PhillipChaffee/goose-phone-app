use crate::support::Journey;
use serde_json::{json, Value};

fn open(app: &mut Journey, session: &str) {
    app.open_chats();
    app.tap("", session);
    app.round_trip();
}

fn completed_outputs(html: &str) -> Vec<&str> {
    assert!(
        html.contains("Used 2 tools"),
        "both tools should be complete"
    );
    html.split("<pre>")
        .skip(1)
        .filter_map(|block| block.split_once("</pre>").map(|(output, _)| output))
        .collect()
}

#[test]
fn structured_output_precedes_raw_fallback() {
    let call = |id: &str| json!({"sessionUpdate":"tool_call","toolCallId":id,"title":"Read notes"});
    let text = |line: &str| -> Value {
        json!({"sessionUpdate":"tool_call_update","toolCallId":"newer",
            "content":[{"type":"content","content":{"type":"text","text":line}}]})
    };
    let updates = [
        call("older"),
        call("newer"),
        json!({"sessionUpdate":"tool_call_update","toolCallId":"older",
            "rawOutput":"kept","status":"completed"}),
        text("first"),
        text("second"),
        json!({"sessionUpdate":"tool_call_update","toolCallId":"newer",
            "rawOutput":"ignore this fallback","status":"completed"}),
    ];

    let mut app = Journey::goose();
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("/home/you/projects", "/demo");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    open(&mut app, "A");
    app.push_history("A", &updates);
    let live = app.transcript_html();
    assert_eq!(completed_outputs(&live), ["kept", "first\nsecond"]);

    open(&mut app, "B");
    let mut load = app.hold("session/load");
    open(&mut app, "A");
    assert_eq!(app.received(&mut load)["sessionId"], "A");
    assert!(!app.transcript_html().contains("first"));
    app.push_history("A", &updates);
    app.release_and_wait(load);
    assert_eq!(
        completed_outputs(&app.transcript_html()),
        completed_outputs(&live)
    );
}
