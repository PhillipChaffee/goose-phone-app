use super::*;

// Exercise the public decision path against the actor's actual command
// handler. A closed mailbox and a failing sink have different retry risks.
#[tokio::test]
async fn permission_write_distinguishes_enqueue_failure_from_socket_failure() {
    for broken in [false, true] {
        let (client, mut rx) = detached();
        let mut wire = if broken {
            Wire::broken()
        } else {
            Wire::default()
        };
        let (write, _) = tokio::join!(send_decision(&client), async {
            let cmd = rx.recv().await;
            handle_command(cmd, &mut wire, &mut HashMap::new(), &mut 1).await
        });
        if broken {
            assert!(matches!(write, Err(AcpError::Transport(_))));
        } else {
            assert!(write.is_ok());
            assert_eq!(
                wire.one_frame(),
                json!({"jsonrpc":"2.0","id":7,
                "result":{"outcome":{"outcome":"selected","optionId":"opaque:one"}}})
            );
        }
        drop(rx);
        let closed = send_decision(&client).await;
        assert!(matches!(closed, Err(AcpError::Closed)));
    }
}

async fn send_decision(client: &AcpClient) -> Result<(), AcpError> {
    client
        .write_permission(json!(7), Some("opaque:one".to_owned()))
        .await
}

fn offer(session: &str) -> Value {
    json!({"jsonrpc":"2.0","method":"session/request_permission","id":7,
        "params":{"sessionId":session,"toolCall":{"toolCallId":"repeat"},
        "options":[{"optionId":"opaque:one"},{"optionId":"opaque:no"}]}})
}

fn withdraw() -> Value {
    json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":7}})
}

#[tokio::test]
async fn withdrawal_before_dispatch_invalidates_only_the_queued_response() {
    let (client, mut rx) = detached();
    let (mut tx, _events) = events(4);
    tx.permissions = client.permissions.clone();
    let mut wire = Wire::default();
    let mut pending = HashMap::new();
    handle_incoming(offer("A"), &mut pending, &tx, &mut wire).await;
    let receipt = client
        .enqueue_permission(json!(7), Some("opaque:one".into()))
        .unwrap();
    handle_incoming(withdraw(), &mut pending, &tx, &mut wire).await;
    handle_incoming(offer("B"), &mut pending, &tx, &mut wire).await;
    assert_continues(handle_command(rx.recv().await, &mut wire, &mut pending, &mut 1).await);
    assert!(wire.frames().is_empty());
    assert!(receipt.await.is_err());
    let own = client
        .enqueue_permission(json!(7), Some("opaque:no".into()))
        .unwrap();
    assert_continues(handle_command(rx.recv().await, &mut wire, &mut pending, &mut 1).await);
    assert!(own.await.is_ok());
    assert_eq!(
        wire.one_frame()["result"]["outcome"]["optionId"],
        "opaque:no"
    );
}

#[tokio::test]
async fn later_withdrawal_cannot_retract_a_dispatched_write() {
    let (client, mut rx) = detached();
    let (mut tx, _events) = events(4);
    tx.permissions = client.permissions.clone();
    let mut wire = Wire::default();
    let mut pending = HashMap::new();
    handle_incoming(offer("A"), &mut pending, &tx, &mut wire).await;
    let receipt = client
        .enqueue_permission(json!(7), Some("opaque:one".into()))
        .unwrap();
    // Suspend the sink after it has accepted the frame. No withdrawal
    // can retract bytes once writing starts.
    let mut sink = Box::pin(futures_util::sink::unfold(
        (),
        |(), message: Message| async move {
            let sent: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
            assert_eq!(sent["result"]["outcome"]["optionId"], "opaque:one");
            tokio::task::yield_now().await;
            Ok::<_, ()>(())
        },
    ));
    let mut next = 1;
    let mut write = Box::pin(handle_command(
        rx.recv().await,
        &mut sink,
        &mut pending,
        &mut next,
    ));
    assert!(futures_util::poll!(&mut write).is_pending());
    handle_incoming(withdraw(), &mut HashMap::new(), &tx, &mut wire).await;
    assert_continues(write.await);
    assert!(receipt.await.is_ok());
}

#[tokio::test]
async fn withdrawal_alone_invalidates_a_response_before_dispatch() {
    let (client, mut rx) = detached();
    let (sender, mut events) = mpsc::channel(4);
    let tx = EventTx {
        target: EventTarget::Tracked(sender),
        permissions: client.permissions.clone(),
    };
    let mut wire = Wire::default();
    let mut pending = HashMap::new();
    handle_incoming(offer("A"), &mut pending, &tx, &mut wire).await;
    let (_, token) = events.recv().await.unwrap();
    let token = token.unwrap();
    let receipt = client
        .enqueue_permission_for(json!(7), Some(&token), Some("opaque:one".into()))
        .unwrap();
    handle_incoming(withdraw(), &mut pending, &tx, &mut wire).await;
    assert_continues(handle_command(rx.recv().await, &mut wire, &mut pending, &mut 1).await);
    assert!(wire.frames().is_empty());
    assert!(matches!(receipt.await, Err(AcpError::Config(_))));
    handle_incoming(offer("B"), &mut pending, &tx, &mut wire).await;
    assert!(client
        .enqueue_permission_for(json!(7), Some(&token), Some("opaque:one".into()))
        .is_err());
    assert!(rx.try_recv().is_err());
}
