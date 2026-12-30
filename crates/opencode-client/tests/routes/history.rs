use super::{lines, stub, Mode, CHAT};

/// The resolved config is the only place the model exists for a chat created
/// without one: its own record says `null` until a turn has been sent.
#[tokio::test]
async fn the_chats_resolved_config_names_the_model_it_runs() {
    let (client, log) = stub(Mode::Contract).await;
    let model = client.default_model(CHAT).await.unwrap();
    assert_eq!(lines(&log), ["GET /chat/notes-9f2c1a/config"]);
    assert_eq!(model.as_deref(), Some("opencode/deepseek-v4-flash"));
}

#[tokio::test]
async fn a_session_arrives_with_the_model_and_agent_its_last_turn_used() {
    let (client, log) = stub(Mode::Contract).await;
    let sessions = client.sessions(CHAT).await.unwrap();
    assert_eq!(lines(&log), ["GET /chat/notes-9f2c1a/session"]);
    let [only] = sessions.as_slice() else {
        panic!("expected one session, got {sessions:?}")
    };
    assert_eq!(only.id, "ses_1");
    assert_eq!(only.title, "Fix the quickstart");
    assert_eq!(only.directory, "/chat/workspace");
    assert_eq!(only.agent(), Some("plan"));
    let model = only.model.clone().unwrap();
    assert_eq!(model.reference().as_deref(), Some("opencode/deepseek-v4"));
    assert_eq!(model.effort(), Some("high"));
}

/// The workspace is not the container's home directory, and a session created
/// anywhere else looks at the wrong tree — no files, no diff, no repo.
#[tokio::test]
async fn a_new_session_is_created_in_the_chats_workspace() {
    let (client, log) = stub(Mode::Contract).await;
    let session = client.create_session(CHAT).await.unwrap();
    assert_eq!(
        lines(&log),
        ["POST /chat/notes-9f2c1a/session?directory=/chat/workspace"]
    );
    assert_eq!(session.id, "ses_new");
}

/// The transcript's own source. Both part shapes have to survive the trip:
/// text, and the file part a re-opened chat gets its thumbnails back from.
#[tokio::test]
async fn a_sessions_messages_arrive_with_their_parts() {
    let (client, log) = stub(Mode::Contract).await;
    let messages = client.messages(CHAT, "ses_1").await.unwrap();
    assert_eq!(
        lines(&log),
        ["GET /chat/notes-9f2c1a/session/ses_1/message"]
    );
    let [only] = messages.as_slice() else {
        panic!("expected one message, got {messages:?}")
    };
    assert_eq!(only.info.id, "msg_1");
    assert_eq!(only.info.role, "user");
    assert_eq!(only.info.session_id, "ses_1");
    assert_eq!(only.parts.len(), 2);
    assert_eq!(only.parts[0].text.as_deref(), Some("hello"));
    assert_eq!(only.parts[1].filename.as_deref(), Some("IMG_0042.jpg"));
    assert_eq!(only.parts[1].data_url_base64(), Some("QUJD"));
}

#[tokio::test]
async fn invalid_success_cannot_replace_history() {
    for mode in [
        Mode::Raw("{"),
        Mode::Raw("null"),
        Mode::Raw("{}"),
        Mode::Raw("[{}]"),
        Mode::Raw(r#"{"ok":false}"#),
        Mode::NoContent,
    ] {
        let (client, log) = stub(mode).await;
        let health = client.health().await;
        let chats = client.chats().await;
        let history = client.messages(CHAT, "ses_1").await;
        assert!(
            health.is_err() && chats.is_err() && history.is_err(),
            "{health:?} {chats:?} {history:?}"
        );
        assert_eq!(lines(&log).len(), 3);
    }
    let (client, _) = stub(Mode::Raw(r#"{"chats":[]}"#)).await;
    assert!(client.chats().await.unwrap().is_empty());
    let (client, _) = stub(Mode::Raw("[]")).await;
    assert!(client.messages(CHAT, "ses_1").await.unwrap().is_empty());
    assert!(client.sessions(CHAT).await.unwrap().is_empty());
    let (client, _) = stub(Mode::NoContent).await;
    client.abort(CHAT, "ses_1").await.unwrap();
}

#[tokio::test]
async fn created_and_listed_targets_require_ids() {
    for body in ["{}", r#"{"id":""}"#, r#"{"id":"  "}"#, r#"["ses_1"]"#] {
        let (client, _) = stub(Mode::Raw(body)).await;
        assert!(client.create_session(CHAT).await.is_err(), "{body}");
        assert!(
            client.create_chat("notes", "go", None, None).await.is_err(),
            "{body}"
        );
    }
    for body in ["[{}]", r#"[{"id":"  "}]"#] {
        let (client, _) = stub(Mode::Raw(body)).await;
        assert!(client.sessions(CHAT).await.is_err(), "{body}");
    }
    let (client, _) = stub(Mode::Raw(r#"{"chats":[{"id":" "}]}"#)).await;
    assert!(client.chats().await.is_err());
    let (client, _) = stub(Mode::Raw(r#"{"id":"ses_1","extra":42}"#)).await;
    assert_eq!(client.create_session(CHAT).await.unwrap().id, "ses_1");
}
