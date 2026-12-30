use super::{pump_events, StreamKey};
use crate::code::target::CodeChatId;
use crate::state::{AppCtx, ChatItem};
use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use futures_util::FutureExt as _;
use opencode_client::{CodeEvent, Part};

fn deliver(
    ctx: &AppCtx,
    key: &StreamKey,
    id: &str,
    message: &str,
    text: &str,
    delta: Option<&str>,
) {
    let (sender, receiver) = tokio::sync::mpsc::channel(1);
    let part = Part {
        id: id.to_owned(),
        session_id: "session".to_owned(),
        message_id: message.to_owned(),
        kind: "text".to_owned(),
        text: Some(text.to_owned()),
        ..Part::default()
    };
    assert!(sender
        .try_send(CodeEvent::PartUpdated {
            part,
            delta: delta.map(str::to_owned),
        })
        .is_ok());
    drop(sender);
    assert!(pump_events(ctx, receiver, key).now_or_never().is_some());
}

fn texts(ctx: &AppCtx) -> Vec<String> {
    ctx.code
        .chat
        .peek()
        .items
        .iter()
        .filter_map(|item| match item {
            ChatItem::Assistant { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn late_snapshot_does_not_double_count_deltas() {
    crate::testkit::with_ctx(
        |ctx| {
            let mut chat = ctx.code.chat;
            let mut chat = chat.write();
            chat.chat_id = Some("notes".to_owned());
            chat.session_id = Some("session".to_owned());
        },
        |ctx| {
            let chat = CodeChatId("notes".to_owned());
            let old = StreamKey::begin(ctx, chat.clone());
            deliver(ctx, &old, "a", "first", "", Some("he"));
            deliver(ctx, &old, "a", "first", "", Some("llo"));
            assert_eq!(texts(ctx), ["hello"]);
            deliver(ctx, &old, "a", "first", "hello", None);
            assert_eq!(texts(ctx), ["hello"]);
            deliver(ctx, &old, "a", "first", "he", None);
            assert_eq!(texts(ctx), ["he"]);

            let current = StreamKey::begin(ctx, chat);
            deliver(ctx, &current, "b", "second", "he", None);
            deliver(ctx, &old, "a", "first", "late old text", None);
            assert_eq!(texts(ctx), ["he", "he"]);
        },
    );
}
