use super::permissions::ask_permission;
use super::*;

/// Send a `session/update` notification carrying `update`.
async fn notify(tx: &mut WsTx, session_id: &str, update: Value) {
    send(
        tx,
        json!({"jsonrpc":"2.0","method":"session/update",
               "params":{"sessionId": session_id, "update": update}}),
    )
    .await;
}

/// Stream one turn — thought, tool call, assistant text — and answer the
/// pending `session/prompt` request. Returns `false` when the stub should drop
/// the connection mid-turn instead.
pub(super) async fn serve_prompt(
    tx: &mut WsTx,
    rx: &mut WsRx,
    frame: &Value,
    id: Option<Value>,
    behavior: PromptBehavior,
) -> bool {
    let sid = frame
        .pointer("/params/sessionId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    if behavior == PromptBehavior::Completion {
        let mut reply: Value =
            serde_json::from_str(frame["params"]["prompt"][0]["text"].as_str().unwrap()).unwrap();
        reply["jsonrpc"] = json!("2.0");
        reply["id"] = json!(id);
        send(tx, reply).await;
        return true;
    }
    if behavior == PromptBehavior::Disconnect {
        return false;
    }

    if behavior == PromptBehavior::EchoPrompt {
        echo_prompt(tx, &sid, frame, id).await;
        return true;
    }

    notify(
        tx,
        &sid,
        json!({
            "sessionUpdate": "agent_thought_chunk",
            "messageId": "th1",
            "content": {"type": "text", "text": "thinking"}
        }),
    )
    .await;
    notify(
        tx,
        &sid,
        json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "tc1",
            "title": "shell: ls",
            "kind": "execute",
            "status": "pending",
            "_meta": {"goose": {"toolCall": {"toolName": "developer__shell"}}}
        }),
    )
    .await;

    let allowed = if behavior == PromptBehavior::AskPermission {
        ask_permission(tx, rx, &sid).await
    } else {
        true
    };

    notify(
        tx,
        &sid,
        json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "tc1",
            "status": if allowed { "completed" } else { "failed" },
            "content": [{"type": "content",
                         "content": {"type": "text", "text": "file_a"}}]
        }),
    )
    .await;
    notify(
        tx,
        &sid,
        json!({
            "sessionUpdate": "agent_message_chunk",
            "messageId": "m1",
            "content": {"type": "text", "text": "Hello "}
        }),
    )
    .await;
    notify(
        tx,
        &sid,
        json!({
            "sessionUpdate": "agent_message_chunk",
            "messageId": "m1",
            "content": {"type": "text", "text": "world"}
        }),
    )
    .await;
    send(
        tx,
        json!({
            "jsonrpc": "2.0", "id": id,
            "result": {"stopReason": "end_turn"}
        }),
    )
    .await;
    true
}

/// Answer a turn by handing the `prompt` array straight back as assistant
/// text. Nothing else can observe the frame the client sent.
async fn echo_prompt(tx: &mut WsTx, session_id: &str, frame: &Value, id: Option<Value>) {
    let prompt = frame
        .pointer("/params/prompt")
        .cloned()
        .unwrap_or(Value::Null);
    notify(
        tx,
        session_id,
        json!({
            "sessionUpdate": "agent_message_chunk",
            "messageId": "echo",
            "content": {"type": "text", "text": prompt.to_string()}
        }),
    )
    .await;
    send(
        tx,
        json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}),
    )
    .await;
}

#[tokio::test]
async fn prompt_completion_requires_a_string_reason_and_preserves_unknown_reasons() {
    let addr = spawn_ws_stub(PromptBehavior::Completion).await;
    let (client, _events, _) = AcpClient::connect(&config(addr, SECRET)).await.unwrap();
    for reason in [
        "end_turn",
        "cancelled",
        "refusal",
        "max_tokens",
        "max_turn_requests",
        "future_reason",
    ] {
        let response = json!({"result":{"stopReason":reason, "future":true}});
        assert_eq!(
            client
                .prompt("A", &[ContentBlock::text(response.to_string())])
                .await
                .unwrap(),
            reason
        );
    }
    for response in [
        json!({}),
        json!({"result":null}),
        json!({"result":{}}),
        json!({"result":"end_turn"}),
        json!({"result":{"stopReason":4}}),
        json!({"result":{"stopReason":null}}),
    ] {
        let outcome = client
            .prompt("A", &[ContentBlock::text(response.to_string())])
            .await;
        assert!(
            matches!(outcome, Err(AcpError::Transport(_))),
            "{response} gave {outcome:?}"
        );
    }
    client.close();
}

#[tokio::test]
async fn prompt_streams_updates_and_ends_the_turn() {
    let addr = spawn_ws_stub(PromptBehavior::Stream).await;
    let (client, mut events, _) = AcpClient::connect(&config(addr, SECRET)).await.unwrap();
    let session = client.session_new("/home/demo").await.unwrap();

    let c = client.clone();
    let sid = session.session_id.clone();
    let turn = tokio::spawn(async move { c.prompt(&sid, &[ContentBlock::text("hi")]).await });

    let mut text = String::new();
    let mut saw_thought = false;
    let mut tool_status = None;

    // Collect until the turn's updates have all arrived.
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(5), events.recv()).await {
        if let AcpEvent::Update { update, .. } = event {
            match update {
                SessionUpdate::AgentThoughtChunk(_) => saw_thought = true,
                SessionUpdate::AgentMessageChunk(c) => text.push_str(&c.content.text_repr()),
                SessionUpdate::ToolCall(t) => {
                    assert_eq!(t.tool_name(), Some("developer__shell"));
                    assert_eq!(t.title.as_deref(), Some("shell: ls"));
                }
                SessionUpdate::ToolCallUpdate(t) => {
                    tool_status = t.status.clone();
                    assert_eq!(t.content_text(), "file_a");
                }
                _ => {}
            }
        }
        if text == "Hello world" && tool_status.is_some() {
            break;
        }
    }

    assert_eq!(turn.await.unwrap().unwrap(), "end_turn");
    assert!(saw_thought, "no thought chunk received");
    assert_eq!(text, "Hello world", "assistant chunks should accumulate");
    assert_eq!(tool_status.as_deref(), Some("completed"));

    client.close();
}

/// An attachment is another entry in the `prompt` array, and the array is the
/// only thing the agent ever sees — so what matters is the wire shape, not the
/// Rust type that produced it.
#[tokio::test]
async fn attachments_ride_in_the_prompt_array_beside_the_text() {
    let addr = spawn_ws_stub(PromptBehavior::EchoPrompt).await;
    let (client, mut events, _) = AcpClient::connect(&config(addr, SECRET)).await.unwrap();
    let session = client.session_new("/home/demo").await.unwrap();

    let c = client.clone();
    let sid = session.session_id.clone();
    let turn = tokio::spawn(async move {
        c.prompt(
            &sid,
            &[
                ContentBlock::text("what is in this"),
                ContentBlock::image("QUJD", "image/jpeg"),
                ContentBlock::resource_text("file:///notes.md", "text/markdown", "# notes"),
                ContentBlock::resource_blob("file:///spec.pdf", "application/pdf", "QUJD"),
            ],
        )
        .await
    });

    let mut echoed = String::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(5), events.recv()).await {
        if let AcpEvent::Update {
            update: SessionUpdate::AgentMessageChunk(c),
            ..
        } = event
        {
            echoed = c.content.text_repr();
            break;
        }
    }
    assert_eq!(turn.await.unwrap().unwrap(), "end_turn");

    let sent: Value = serde_json::from_str(&echoed).unwrap();
    assert_eq!(
        sent,
        json!([
            {"type": "text", "text": "what is in this"},
            {"type": "image", "data": "QUJD", "mimeType": "image/jpeg"},
            {"type": "resource", "resource": {
                "uri": "file:///notes.md", "mimeType": "text/markdown", "text": "# notes"}},
            {"type": "resource", "resource": {
                "uri": "file:///spec.pdf", "mimeType": "application/pdf", "blob": "QUJD"}},
        ]),
        "the prompt array must be ACP's ContentBlock shapes verbatim"
    );

    client.close();
}

/// A turn with nothing in it is refused here rather than at the agent, which
/// answers `invalid_params` and leaves the caller guessing.
#[tokio::test]
async fn an_empty_prompt_is_refused_before_it_is_sent() {
    let addr = spawn_ws_stub(PromptBehavior::EchoPrompt).await;
    let (client, _events, _) = AcpClient::connect(&config(addr, SECRET)).await.unwrap();
    let err = client.prompt("20260821_1", &[]).await.unwrap_err();
    assert!(err.to_string().contains("no content"), "got: {err}");
    client.close();
}
