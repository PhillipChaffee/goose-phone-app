use super::*;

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
