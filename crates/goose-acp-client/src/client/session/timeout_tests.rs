use super::*;
use futures_util::FutureExt as _;

#[tokio::test(start_paused = true)]
#[expect(clippy::panic, reason = "a missing request fails the protocol check")]
async fn config_timeout_does_not_retry() {
    let (client, mut requests) = tests::detached();
    let prompt = [ContentBlock::text("long turn")];
    let mut turn = std::pin::pin!(client.prompt("A", &prompt));
    assert!(turn.as_mut().now_or_never().is_none());
    let Ok(Cmd::Request {
        method,
        reply: end_turn,
        ..
    }) = requests.try_recv()
    else {
        panic!("missing prompt");
    };
    assert_eq!(method, "session/prompt");

    let mut config = std::pin::pin!(client.set_config_option("B", "model", "sonnet"));
    assert!(config.as_mut().now_or_never().is_none());
    let Ok(Cmd::Request {
        method,
        reply: held,
        ..
    }) = requests.try_recv()
    else {
        panic!("missing config request");
    };
    assert_eq!(method, "session/set_config_option");

    tokio::time::advance(Duration::from_secs(29)).await;
    tokio::task::yield_now().await;
    assert!(config.as_mut().now_or_never().is_none());
    tokio::time::advance(Duration::from_secs(1)).await;
    tokio::task::yield_now().await;
    assert!(matches!(
        config.as_mut().now_or_never(),
        Some(Err(AcpError::Timeout))
    ));
    assert!(turn.as_mut().now_or_never().is_none());
    assert!(held.send(Ok(json!({"configOptions":[]}))).is_err());
    assert!(requests.is_empty(), "configuration was retried");
    assert!(end_turn.send(Ok(json!({"stopReason":"end_turn"}))).is_ok());
    assert_eq!(turn.await.as_deref().ok(), Some("end_turn"));
}
