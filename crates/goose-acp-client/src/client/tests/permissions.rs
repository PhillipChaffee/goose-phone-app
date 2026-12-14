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
