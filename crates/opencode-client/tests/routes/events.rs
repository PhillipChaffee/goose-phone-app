use std::time::Duration;

use opencode_client::CodeEvent;

use super::{lines, next_event, stub, Mode, CHAT, CHATTY_FRAMES};

#[tokio::test]
async fn event_framing_is_chunk_independent() {
    let (client, log) = stub(Mode::Contract).await;
    for chat_id in ["lf", "crlf", "cr", "mixed"] {
        let mut rx = client.events(chat_id);
        let mut observed = Vec::new();
        let mut disconnect_count = 0;
        while let Some(event) = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
        {
            match event {
                CodeEvent::SessionIdle { session_id } => observed.push(session_id),
                CodeEvent::Disconnected { reason } => {
                    assert_eq!(reason, "stream ended");
                    disconnect_count += 1;
                    observed.push("disconnected".to_owned());
                }
                other => panic!("unexpected event for {chat_id}: {other:?}"),
            }
        }
        assert_eq!(observed, ["one", "two", "disconnected"], "{chat_id}");
        assert_eq!(disconnect_count, 1);
        assert_eq!(
            lines(&log).last(),
            Some(&format!("GET /chat/{chat_id}/event"))
        );
    }
}

/// The stream, end to end: frames split across chunk boundaries reassemble, a
/// heartbeat is swallowed rather than delivered — it is not something the UI
/// has any use for and would repaint on ten times a minute — and the socket
/// closing arrives as a `Disconnected` the caller can reconnect from rather
/// than as a channel that just stops.
#[tokio::test]
async fn the_event_stream_reassembles_frames_and_hides_heartbeats() {
    let (client, log) = stub(Mode::Contract).await;
    let mut rx = client.events(CHAT);

    match next_event(&mut rx).await {
        CodeEvent::Connected => {}
        other => panic!("expected Connected first, got {other:?}"),
    }
    match next_event(&mut rx).await {
        CodeEvent::PartUpdated { part, delta } => {
            assert_eq!(part.id, "prt_1");
            assert_eq!(part.text.as_deref(), Some("Hello"));
            assert_eq!(
                delta.as_deref(),
                Some("Hello"),
                "the frame carrying this one was cut in half by the stub"
            );
        }
        other => panic!("expected the part update, got {other:?}"),
    }
    match next_event(&mut rx).await {
        CodeEvent::SessionIdle { session_id } => assert_eq!(session_id, "ses_1"),
        other => panic!("expected session.idle, got {other:?}"),
    }
    match next_event(&mut rx).await {
        CodeEvent::Disconnected { reason } => assert_eq!(reason, "stream ended"),
        other => panic!("expected the disconnect, got {other:?}"),
    }
    assert_eq!(lines(&log), ["GET /chat/notes-9f2c1a/event"]);
}

/// A stream that never opens has to report why. Without the status on the
/// `Disconnected`, a gateway refusing the connection is indistinguishable from
/// a chat that simply went quiet, and the app retries forever against a 503.
#[tokio::test]
async fn a_stream_the_gateway_refuses_arrives_as_a_disconnect_naming_the_status() {
    let (client, _log) = stub(Mode::Contract).await;
    let mut rx = client.events("dead");
    match next_event(&mut rx).await {
        CodeEvent::Disconnected { reason } => {
            assert!(
                reason.starts_with("server said 503"),
                "the disconnect must carry the status, got {reason:?}"
            );
            assert!(reason.contains("chat container is gone"));
        }
        other => panic!("expected a disconnect, got {other:?}"),
    }
}

/// Dropping the receiver is the documented way to detach, and it has to really
/// detach: every open `/chat/<id>/event` holds that chat's container awake
/// through the wake-on-request proxy, so a stream left running for a screen
/// nobody is looking at defeats the idle spin-down the whole code plane is
/// built on — and does it invisibly, because the events go nowhere.
#[tokio::test]
async fn dropping_the_receiver_hangs_up_on_the_stream() {
    let (client, log) = stub(Mode::Contract).await;
    let mut rx = client.events("chatty");
    match next_event(&mut rx).await {
        CodeEvent::SessionIdle { session_id } => assert_eq!(session_id, "ses_0"),
        other => panic!("expected the first frame, got {other:?}"),
    }
    drop(rx);

    // Far less than the stub's whole run (200 frames, 10ms apart) and far more
    // than the couple of frames it takes a write to a hung-up socket to fail.
    tokio::time::sleep(Duration::from_millis(600)).await;

    let written = log
        .lock()
        .unwrap()
        .iter()
        .find_map(|s| {
            s.line
                .strip_prefix("sse-frames-written ")
                .and_then(|n| n.parse::<u32>().ok())
        })
        .expect("the stub was still sending: the stream outlived its receiver");
    assert!(
        written < CHATTY_FRAMES,
        "the stub ran to completion, so nothing hung up on it: {written} frames"
    );
}
