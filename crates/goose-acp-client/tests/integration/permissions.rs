use super::*;

/// Ask the client for tool permission and wait for its answer. A client that
/// goes away without answering counts as allowing, as in the `Stream` case.
pub(super) async fn ask_permission(tx: &mut WsTx, rx: &mut WsRx, session_id: &str) -> bool {
    send(
        tx,
        json!({
            "jsonrpc": "2.0", "id": "perm-1",
            "method": "session/request_permission",
            "params": {
                "sessionId": session_id,
                "toolCall": {"toolCallId": "tc1", "title": "shell: ls"},
                "options": [
                    {"optionId": "allow_once", "name": "allow_once", "kind": "allow_once"},
                    {"optionId": "reject_once", "name": "reject_once", "kind": "reject_once"}
                ]
            }
        }),
    )
    .await;
    while let Some(Ok(Message::Text(t))) = rx.next().await {
        let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
        if v.get("id").and_then(Value::as_str) == Some("perm-1") {
            return v
                .pointer("/result/outcome/optionId")
                .and_then(Value::as_str)
                == Some("allow_once");
        }
    }
    true
}

#[tokio::test]
async fn permission_request_is_surfaced_and_answered() {
    let addr = spawn_ws_stub(PromptBehavior::AskPermission).await;
    let (client, mut events, _) = AcpClient::connect(&config(addr, SECRET)).await.unwrap();
    let session = client.session_new("/home/demo").await.unwrap();

    let c = client.clone();
    let sid = session.session_id.clone();
    let turn =
        tokio::spawn(async move { c.prompt(&sid, &[ContentBlock::text("run a tool")]).await });

    let mut answered = false;
    let mut tool_status = None;
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(5), events.recv()).await {
        match event {
            AcpEvent::Permission(req) => {
                assert_eq!(req.options.len(), 2);
                assert_eq!(req.options[0].option_id, "allow_once");
                client.respond_permission(req.request_id, Some("allow_once".into()));
                answered = true;
            }
            AcpEvent::Update {
                update: SessionUpdate::ToolCallUpdate(t),
                ..
            } => {
                tool_status = t.status;
                break;
            }
            _ => {}
        }
    }

    assert!(answered, "no permission request was surfaced");
    assert_eq!(
        tool_status.as_deref(),
        Some("completed"),
        "allowing should let the tool run"
    );
    assert_eq!(turn.await.unwrap().unwrap(), "end_turn");
    client.close();
}

async fn read_frame(rx: &mut WsRx) -> Value {
    let msg = tokio::time::timeout(Duration::from_secs(3), rx.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(msg.to_text().unwrap()).unwrap()
}

#[tokio::test]
async fn malformed_permission_is_answered_with_a_protocol_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (mut tx, mut rx) = tokio_tungstenite::accept_async(socket)
            .await
            .unwrap()
            .split();
        let init = read_frame(&mut rx).await;
        send(
            &mut tx,
            json!({"jsonrpc":"2.0","id":init["id"],"result":{}}),
        )
        .await;

        let good = json!({"jsonrpc":"2.0","method":"session/request_permission","id":"7",
            "params":{"sessionId":"A","toolCall":{"toolCallId":"repeat","_meta":{"future":17}},
            "options":[{"optionId":" opaque ","kind":"future","extra":true}],"extension":"unknown"}});
        send(&mut tx, good.clone()).await;
        assert_eq!(
            read_frame(&mut rx).await,
            json!({"jsonrpc":"2.0","id":"7",
            "result":{"outcome":{"outcome":"selected","optionId":" opaque "}}})
        );
        for (path, value, code) in [
            ("/params/sessionId", json!("  "), -32602),
            ("/params/sessionId", json!(13), -32602),
            ("/params/toolCall", json!(null), -32602),
            ("/params/toolCall", json!({}), -32602),
            ("/params/toolCall/toolCallId", json!(" "), -32602),
            ("/params/options", json!([]), -32602),
            (
                "/params/options",
                json!([{"optionId":"x"},{"optionId":"x"}]),
                -32602,
            ),
            ("/params/options/0/optionId", json!(""), -32602),
            ("/params/options/0/optionId", json!(0), -32602),
            ("/id", json!(false), -32600),
            ("/id", json!(1.5), -32600),
            ("/id", json!(" "), -32600),
            ("/id", Value::Null, -32600),
        ] {
            let mut bad = good.clone();
            bad["id"] = json!(7);
            *bad.pointer_mut(path).unwrap() = value;
            send(&mut tx, bad).await;
            let reply = read_frame(&mut rx).await;
            assert_eq!(reply["error"]["code"], code);
            assert_eq!(
                reply.get("id"),
                Some(&if path == "/id" { Value::Null } else { json!(7) })
            );
            assert!(reply.get("result").is_none());
        }
    });
    let (client, mut events, _) = AcpClient::connect(&ConnectConfig {
        base_url,
        ..ConnectConfig::default()
    })
    .await
    .unwrap();
    let Some(AcpEvent::Permission(req)) = events.recv().await else {
        panic!("missing valid request")
    };
    assert_eq!(req.tool_call.meta, Some(json!({"future":17})));
    assert_eq!(req.options[0].kind.as_deref(), Some("future"));
    client
        .write_permission(req.request_id, Some(req.options[0].option_id.clone()))
        .await
        .unwrap();
    assert!(
        matches!(events.recv().await, Some(AcpEvent::Disconnected { .. })),
        "invalid request reached the queue"
    );
    server.await.unwrap();
}
