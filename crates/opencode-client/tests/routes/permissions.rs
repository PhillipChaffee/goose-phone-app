use serde_json::{json, Value};

use super::{bodies, lines, stub, Mode, CHAT};

/// The aggregate is the one route that must not be per-chat: `/chat/<id>/…`
/// goes through the wake-on-request proxy, so polling it once per chat would
/// hold every container open and undo the idle spin-down.
#[tokio::test]
async fn the_pending_asks_come_off_one_manager_route() {
    let (client, log) = stub(Mode::Contract).await;
    let report = client.pending_permissions().await.unwrap();
    assert_eq!(lines(&log), ["GET /api/permissions"]);
    assert_eq!(report.permissions.len(), 1);
    assert_eq!(report.permissions[0].chat_id, CHAT);
    assert_eq!(report.permissions[0].permission.title, "Run git push");
    assert_eq!(
        report.unreachable,
        ["scratch-1"],
        "a container that did not answer must be named, not read as having nothing pending"
    );
}

#[tokio::test]
async fn the_reconnect_catch_up_reads_the_chats_pending_asks() {
    let (client, log) = stub(Mode::Contract).await;
    let pending = client.permissions(CHAT).await.unwrap();
    assert_eq!(lines(&log), ["GET /chat/notes-9f2c1a/permission"]);
    let [only] = pending.as_slice() else {
        panic!("expected one ask, got {pending:?}")
    };
    assert_eq!(only.id, "per_1");
    assert_eq!(only.session_id, "ses_1");
    assert_eq!(only.kind, "bash");
    assert_eq!(
        only.metadata.get("command").and_then(Value::as_str),
        Some("git push")
    );
}

/// The answer is a word in a body, and the ask is identified by two ids in the
/// path. Getting either wrong answers a different ask, or none.
#[tokio::test]
async fn answering_an_ask_names_the_session_the_ask_and_the_word() {
    let (client, log) = stub(Mode::Contract).await;
    client
        .reply_permission(CHAT, "ses_1", "per_1", "once")
        .await
        .unwrap();
    assert_eq!(
        lines(&log),
        ["POST /chat/notes-9f2c1a/session/ses_1/permissions/per_1"]
    );
    assert_eq!(bodies(&log)[0], json!({"response": "once"}));
}

#[tokio::test]
async fn permission_report_requires_an_explicit_list() {
    for body in ["{}", r#"{"error":"unavailable"}"#] {
        let (client, _) = stub(Mode::Raw(body)).await;
        assert!(client.pending_permissions().await.is_err(), "{body}");
    }
    let (client, _) = stub(Mode::Raw(r#"{"permissions":[]}"#)).await;
    let report = client.pending_permissions().await.unwrap();
    assert!(report.permissions.is_empty() && report.unreachable.is_empty());
}

#[tokio::test]
async fn permission_report_requires_complete_reply_targets() {
    for body in [
        r#"{"permissions":[{"chatId":" ","id":"p","sessionID":"s"}]}"#,
        r#"{"permissions":[{"chatId":"c","id":"","sessionID":"s"}]}"#,
        r#"{"permissions":[{"chatId":"c","id":"p","sessionID":" "}]}"#,
        r#"{"permissions":[{"id":"p","sessionID":"s"}]}"#,
    ] {
        let (client, _) = stub(Mode::Raw(body)).await;
        assert!(client.pending_permissions().await.is_err(), "{body}");
    }
}

#[tokio::test]
async fn per_chat_permissions_require_permission_and_session_ids() {
    for body in [
        r#"[{"id":"p","sessionID":" "}]"#,
        r#"[{"id":"","sessionID":"s"}]"#,
        r#"[{"id":"p"}]"#,
    ] {
        let (client, _) = stub(Mode::Raw(body)).await;
        assert!(client.permissions(CHAT).await.is_err(), "{body}");
    }
    let (client, _) = stub(Mode::Raw("[]")).await;
    assert!(client.permissions(CHAT).await.unwrap().is_empty());
}
