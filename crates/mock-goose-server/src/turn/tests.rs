use super::*;

/// Each paragraph gives WebKit a separate last line. Keep the regular
/// slow answer as one continuous paragraph for the other stream checks.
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
