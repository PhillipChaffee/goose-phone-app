use super::*;

#[tokio::test]
async fn only_the_numbered_paragraph_stream_breaks_between_chunks() {
    for prompt in ["slow notool", "slow notool paragraphs"] {
        let (out, _receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut turn = Turn {
            out,
            sid: "test".into(),
            cancel: Arc::default(),
            delay: Duration::ZERO,
            record: Vec::new(),
            attachments: 0,
        };
        let script = Script::from_prompt(prompt);
        assert!(turn.script(&Pending::default(), &script).await.is_ok());
        let chunks: Vec<_> = turn
            .record
            .iter()
            .filter(|update| update["sessionUpdate"] == "agent_message_chunk")
            .collect();
        assert_eq!(chunks.len(), 40);
        for (i, chunk) in (1..=40).zip(chunks) {
            let expected = if prompt == "slow notool" {
                format!("chunk {i} of a very long streaming answer… ")
            } else {
                format!("Line {i}\n\n")
            };
            assert_eq!(chunk["content"]["text"], expected);
        }
    }
}

#[tokio::test]
async fn stop_between_paragraphs_survives_until_the_next_pause() {
    let cancels = TurnCancellations::default();
    let (out, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let mut turn = Turn {
        out,
        sid: "chat".into(),
        cancel: cancels.begin("chat"),
        delay: Duration::ZERO,
        record: Vec::new(),
        attachments: 0,
    };
    turn.step().await.ok().expect("first paragraph");
    turn.emit(json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Line 24\n\n"}}));
    cancels.stop("chat");
    assert!(turn.step().await.is_err(), "stream continued after Stop");
}

#[tokio::test]
async fn finishing_the_previous_turn_preserves_the_current_stop_target() {
    let cancels = TurnCancellations::default();
    let old = cancels.begin("chat");
    let current = cancels.begin("chat");
    cancels.finish("chat", &old);
    let mut waiting = Box::pin(current.notified());
    assert!(futures_util::poll!(&mut waiting).is_pending());
    cancels.stop("chat");
    assert!(futures_util::poll!(&mut waiting).is_ready());
}

#[tokio::test]
async fn stop_interrupts_the_pending_measured_batch() {
    for batch in [1, 10] {
        let (out, _receiver) = tokio::sync::mpsc::unbounded_channel();
        let cancel = Arc::new(Notify::new());
        let mut turn = Turn {
            out,
            sid: "chat".into(),
            cancel: Arc::clone(&cancel),
            delay: Duration::ZERO,
            record: Vec::new(),
            attachments: 0,
        };
        let mut answer =
            Box::pin(turn.answer(Answer::Paragraphs, batch, Some(Duration::from_secs(1))));
        assert!(futures_util::poll!(&mut answer).is_pending());
        cancel.notify_one();
        assert!(matches!(
            futures_util::poll!(&mut answer),
            std::task::Poll::Ready(Err(_))
        ));
        drop(answer);
        assert!(turn.record.is_empty());
    }
}
