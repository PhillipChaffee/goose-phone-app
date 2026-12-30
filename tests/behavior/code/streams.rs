use crate::code::{drain_cache_writes, CacheWriteResult};
use crate::support::Journey;
use serde_json::json;
use std::time::Duration;

const HISTORY: &str = "GET /chat/notes-1/session/ses_1/message";
const STREAM: &str = "GET /chat/notes-1/event";
const PERMISSIONS: &str = "GET /chat/notes-1/permission";
const REPORT: &str = "GET /api/permissions";

fn history(text: &str) -> String {
    json!([{
        "info":{"id":"msg_1","role":"user","sessionID":"ses_1"},
        "parts":[{"id":"prt_1","messageID":"msg_1","type":"text","text":text}]
    }])
    .to_string()
}

fn open(app: &mut Journey, title: &str) {
    app.visit_root("Code");
    assert!(app.wait_for(title));
    app.tap("", title);
}

#[test]
fn old_stream_cleanup_cannot_end_a_new_stream() {
    let mut app = Journey::code();
    assert!(app.wait_for("Deny"));
    let mut old = app.hold(STREAM);
    let mut ready = app.hold(PERMISSIONS);
    app.tap("", "Quickstart");
    app.received(&mut old);
    app.received(&mut ready);
    app.finish_code_response(PERMISSIONS, || ready.release_http("[]"));
    open(&mut app, "Other notes");
    assert!(app.wait_for_bubble("Other history"));
    let mut latest = app.hold(HISTORY);
    let mut live = app.hold(STREAM);
    open(&mut app, "Quickstart");
    app.received(&mut latest);
    assert!(app.bubble_visible("A-only"));
    latest.release_http(&history("latest history"));
    app.received(&mut live);
    live.open_event_stream(concat!(
        "data: {\"type\":\"message.part.updated\",\"properties\":{\"part\":{\"id\":\"prt_1\",\"messageID\":\"msg_1\",\"sessionID\":\"ses_1\",\"type\":\"text\",\"text\":\"latest history\"}}}\n\n",
        "data: {\"type\":\"message.part.updated\",\"properties\":{\"part\":{\"id\":\"prt_2\",\"messageID\":\"msg_1\",\"sessionID\":\"ses_1\",\"type\":\"text\",\"text\":\"next chunk\"}}}\n\n"
    ));
    assert!(app.wait_for_bubble("next chunk"));
    app.finish_code_response(STREAM, || old.release());
    assert_eq!(app.visible_count("", "Stop"), 1);
    assert_eq!(app.code_history_count("latest history"), 1);
    // A live stream retains its own permission card through an older poll.
    app.visit_root("Code");
    let mut report = app.hold(REPORT);
    app.advance_code_clock(Duration::from_secs(11));
    app.received(&mut report);
    app.finish_code_response(REPORT, || {
        report.release_http(r#"{"permissions":[],"unreachable":[]}"#);
    });
    assert!(app.visible("Deny"));
    drop(app);
}

#[test]
fn old_history_and_catch_up_cannot_change_reopened_chat() {
    let mut app = Journey::code();
    let mut report = app.hold(REPORT);
    app.received(&mut report);
    report.release_http(r#"{"permissions":[],"unreachable":[]}"#);
    let mut old = app.hold(HISTORY);
    app.tap("", "Quickstart");
    app.received(&mut old);
    let mut delayed = app.hold(PERMISSIONS);
    open(&mut app, "Quickstart");
    app.received(&mut delayed);
    open(&mut app, "Other notes");
    assert!(app.wait_for_bubble("Other history"));
    let mut latest = app.hold(HISTORY);
    open(&mut app, "Quickstart");
    app.received(&mut latest);
    latest.release_http(&history("latest"));
    assert!(app.wait_for_bubble("latest"));
    app.finish_code_response(HISTORY, || old.release_http_status(503, "{}"));
    app.finish_code_response(PERMISSIONS, || {
        delayed
            .release_http(r#"[{"id":"old","sessionID":"ses_1","type":"bash","title":"Expired"}]"#);
    });
    assert!(!app.error_text().contains("History load failed"));
    assert_eq!(app.code_history_count("latest"), 1);
    app.visit_root("Code");
    assert!(!app.visible("Deny"));
    drop(app);
}

#[test]
fn failed_cache_write_keeps_saved_history_until_a_successful_replacement() -> std::io::Result<()> {
    let mut app = Journey::goose();
    let manager = app.manager();
    app.type_text("https://goose-box.tailnet-name.ts.net", &app.url());
    app.type_text("/home/you/projects", "/demo");
    app.type_text("https://brain.tailnet-name.ts.net:4300", manager.url());
    app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
    app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
    app.tap("", "Save & Connect");
    assert!(app.wait_for("B"));
    app.round_trip();
    let mut initial = manager.hold(HISTORY);
    open(&mut app, "Quickstart");
    app.received(&mut initial);
    initial.release_http(&history("last good"));
    assert!(app.wait_for_bubble("last good"));
    let path = app.account_path("code_cache");
    let key = path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default();
    assert_eq!(
        drain_cache_writes().get(key),
        Some(&CacheWriteResult::Stored)
    );
    let saved = std::fs::read(&path)?;
    let obstruction = crate::testkit::discard_staged_writes(&path)?;
    let mut failed = manager.hold(HISTORY);
    open(&mut app, "Quickstart");
    app.received(&mut failed);
    failed.release_http(&history("unsaved"));
    assert!(app.wait_for_bubble("unsaved"));
    app.emit(
        json!({"jsonrpc":"2.0","id":17,"method":"session/request_permission",
        "params":{"sessionId":"B","toolCall":{"toolCallId":"journal","title":"B request"},
            "options":[{"optionId":"one","name":"allow_once"}]}}),
    );
    app.wait_for_saved_request("B request");
    let result = drain_cache_writes();
    std::fs::remove_file(obstruction)?;
    assert_eq!(result.get(key), Some(&CacheWriteResult::Failed));
    assert_eq!(std::fs::read(&path)?, saved);
    for expected in ["last good", "newly saved"] {
        app.relaunch();
        let mut chats = manager.hold("GET /api/chats");
        app.type_text("GOOSE_SERVER__SECRET_KEY value", "synthetic-secret");
        app.type_text("OPENCODE_SERVER_PASSWORD value", "synthetic-a");
        app.tap("", "Save & Connect");
        app.received(&mut chats);
        chats.release_http(r#"{"chats":[{"id":"notes-1","title":"Quickstart","repo":"notes","status":"stopped","branch":"agent/notes","base":"main"}]}"#);
        assert!(app.wait_for("B"));
        if expected == "last good" {
            app.tap("", "B");
            assert!(app.wait_for("Dismiss"));
        }
        let mut wake = manager.hold("GET /chat/notes-1/session");
        let mut replacement = manager.hold(HISTORY);
        open(&mut app, "Quickstart");
        app.received(&mut wake);
        assert!(app.visible("Waking the container — showing the cached transcript…"));
        assert_eq!(app.code_history_count(expected), 1);
        assert!(!app.bubble_visible("unsaved"));
        if expected == "last good" {
            wake.release();
            app.received(&mut replacement);
            replacement.release_http(&history("newly saved"));
            assert!(app.wait_for_bubble("newly saved"));
            assert_eq!(
                drain_cache_writes().get(key),
                Some(&CacheWriteResult::Stored)
            );
            assert_ne!(std::fs::read(&path)?, saved);
        }
    }
    drop(app);
    Ok(())
}
