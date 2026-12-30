use super::*;
use serde_json::json;

#[test]
fn content_block_serializes_to_acp_shape() {
    let block = ContentBlock::text("Hello goose");
    let v = serde_json::to_value(&block).unwrap();
    assert_eq!(v, json!({"type": "text", "text": "Hello goose"}));
}

#[test]
fn attachment_blocks_serialize_to_acp_shapes() {
    assert_eq!(
        serde_json::to_value(ContentBlock::image("QUJD", "image/png")).unwrap(),
        json!({"type": "image", "data": "QUJD", "mimeType": "image/png"})
    );
    assert_eq!(
        serde_json::to_value(ContentBlock::resource_text(
            "file:///notes.md",
            "text/markdown",
            "# hi"
        ))
        .unwrap(),
        json!({"type": "resource", "resource": {
            "uri": "file:///notes.md", "mimeType": "text/markdown", "text": "# hi"}})
    );
    assert_eq!(
        serde_json::to_value(ContentBlock::resource_blob(
            "file:///spec.pdf",
            "application/pdf",
            "QUJD"
        ))
        .unwrap(),
        json!({"type": "resource", "resource": {
            "uri": "file:///spec.pdf", "mimeType": "application/pdf", "blob": "QUJD"}})
    );
}

#[test]
fn a_blob_resource_renders_as_its_name() {
    let block = ContentBlock::resource_blob("file:///spec.pdf", "application/pdf", "QUJD");
    assert_eq!(block.text_repr(), "[file:///spec.pdf]");
    assert!(block.is_attachment());
    assert!(!ContentBlock::text("hi").is_attachment());
}

#[test]
fn parses_agent_message_chunk() {
    let raw = json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "Hi!"},
        "messageId": "msg_20260821_1_ab12",
        "_meta": {"goose": {"created": 1_755_763_200u64, "messageId": "msg_20260821_1_ab12"}}
    });
    match SessionUpdate::from_value(raw) {
        SessionUpdate::AgentMessageChunk(c) => {
            assert_eq!(c.content.text_repr(), "Hi!");
            assert_eq!(c.message_id.as_deref(), Some("msg_20260821_1_ab12"));
        }
        other => panic!("wrong variant: {other:?}"),
    }
}

#[test]
fn parses_tool_call_and_update() {
    let call = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "call_1",
        "title": "shell: ls",
        "kind": "execute",
        "status": "pending",
        "content": [],
        "locations": [],
        "rawInput": {"command": "ls"},
        "_meta": {"goose": {"toolCall": {"toolName": "developer__shell", "extensionName": "developer"}}}
    });
    match SessionUpdate::from_value(call) {
        SessionUpdate::ToolCall(c) => {
            assert_eq!(c.tool_call_id, "call_1");
            assert_eq!(c.kind.as_deref(), Some("execute"));
            assert_eq!(c.tool_name(), Some("developer__shell"));
        }
        other => panic!("wrong variant: {other:?}"),
    }

    let update = json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "call_1",
        "status": "completed",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "file_a\nfile_b"}}
        ],
        "rawOutput": {"stdout": "file_a\nfile_b"}
    });
    match SessionUpdate::from_value(update) {
        SessionUpdate::ToolCallUpdate(c) => {
            assert_eq!(c.status.as_deref(), Some("completed"));
            assert_eq!(c.content_text(), "file_a\nfile_b");
        }
        other => panic!("wrong variant: {other:?}"),
    }
}

#[test]
fn every_block_kind_renders_something_a_reader_can_place() {
    fn block(v: Value) -> ContentBlock {
        serde_json::from_value(v).unwrap()
    }

    assert_eq!(
        ContentBlock::image("QUJD", "image/png").text_repr(),
        "[image: image/png]"
    );
    assert_eq!(
        block(json!({"type": "audio", "data": "QUJD", "mimeType": "audio/wav"})).text_repr(),
        "[audio: audio/wav]"
    );
    assert_eq!(
        block(json!({"type": "resource_link", "uri": "file:///src/a.rs", "name": "a.rs"}))
            .text_repr(),
        "[a.rs](file:///src/a.rs)"
    );
    assert_eq!(
        block(json!({"type": "resource_link", "uri": "file:///src/a.rs"})).text_repr(),
        "[file:///src/a.rs](file:///src/a.rs)"
    );
    assert_eq!(
        ContentBlock::resource_text("file:///n.md", "text/markdown", "# hi").text_repr(),
        "# hi"
    );
    assert_eq!(
        block(json!({"type": "resource", "resource": {}})).text_repr(),
        "[resource]"
    );
}

#[test]
fn tool_call_content_joins_every_kind_it_understands() {
    let update: ToolCallUpdate = serde_json::from_value(json!({
        "toolCallId": "call_9",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "first"}},
            {"type": "content", "content": {"type": "text", "text": "second"}},
            {"type": "content", "content": {"type": "not_a_block"}},
            {"type": "content"},
            {"type": "diff", "path": "src/lib.rs", "newText": "fn main() {}"},
            {"type": "diff"},
            {"type": "terminal", "terminalId": "term_1"},
            {"type": "something_new"},
            {"notATypeAtAll": true},
        ]
    }))
    .unwrap();

    assert_eq!(
        update.content_text(),
        "first\nsecond\n[diff: src/lib.rs]\nfn main() {}\n[diff: file]\n[terminal output]",
        "each understood entry gets its own line and an unreadable one is skipped"
    );
    assert_eq!(
        ToolCallUpdate::default().content_text(),
        "",
        "a tool call with no content yet must render as nothing, not as a placeholder"
    );
    assert_eq!(
        update.tool_name(),
        None,
        "no goose _meta means no tool name to show"
    );
}

#[test]
fn a_diff_keeps_the_text_it_replaced_and_not_only_the_text_it_wrote() {
    let update: ToolCallUpdate = serde_json::from_value(json!({
        "toolCallId": "call_edit",
        "content": [
            {"type": "diff", "path": "src/scheduler.rs",
             "oldText": "let n = 1;\n", "newText": "let n = 2;\n"},
            {"type": "diff", "path": "src/new.rs", "newText": "fn main() {}\n"},
        ]
    }))
    .unwrap();

    let diffs: Vec<FileDiff> = update
        .contents()
        .into_iter()
        .filter_map(|item| match item {
            ToolCallContent::Diff(diff) => Some(diff),
            _ => None,
        })
        .collect();
    assert_eq!(
        diffs,
        vec![
            FileDiff {
                path: Some("src/scheduler.rs".to_string()),
                old_text: Some("let n = 1;\n".to_string()),
                new_text: Some("let n = 2;\n".to_string()),
            },
            FileDiff {
                path: Some("src/new.rs".to_string()),
                old_text: None,
                new_text: Some("fn main() {}\n".to_string()),
            },
        ],
        "the edit's old side is what a diff card needs to draw a deletion, \
         and a file with no old side at all is the claim \"this file is \
         new\" — two different things, so neither may collapse into the \
         other"
    );
    assert_eq!(diffs[0].display_path(), "src/scheduler.rs");
    assert_eq!(
        FileDiff::default().display_path(),
        "file",
        "a pathless diff is still shown, under the one name content_text \
         has always given it"
    );
}

#[test]
fn every_content_shape_survives_a_round_trip_through_a_cache() {
    let items = vec![
        ToolCallContent::Content(ContentBlock::Text {
            text: "Linux brain".to_string(),
            annotations: None,
            meta: None,
        }),
        ToolCallContent::Diff(FileDiff {
            path: Some("a.rs".to_string()),
            old_text: Some("was".to_string()),
            new_text: Some("is".to_string()),
        }),
        ToolCallContent::Terminal,
    ];
    let json = serde_json::to_string(&items).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<ToolCallContent>>(&json).unwrap(),
        items
    );
}

#[test]
fn the_decoded_entries_are_the_entries_the_display_string_is_built_from() {
    let update: ToolCallUpdate = serde_json::from_value(json!({
        "toolCallId": "call_9",
        "content": [
            {"type": "content", "content": {"type": "text", "text": "first"}},
            {"type": "content", "content": {"type": "not_a_block"}},
            {"type": "content"},
            {"type": "diff", "path": "src/lib.rs", "newText": "fn main() {}"},
            {"type": "diff"},
            {"type": "terminal", "terminalId": "term_1"},
            {"type": "something_new"},
            {"notATypeAtAll": true},
        ]
    }))
    .unwrap();

    assert_eq!(
        update.contents(),
        vec![
            ToolCallContent::Content(ContentBlock::text("first")),
            ToolCallContent::Diff(FileDiff {
                path: Some("src/lib.rs".to_string()),
                old_text: None,
                new_text: Some("fn main() {}".to_string()),
            }),
            ToolCallContent::Diff(FileDiff::default()),
            ToolCallContent::Terminal,
        ],
        "a `content` entry with no readable block, and an entry with a \
         type this crate has never heard of, must contribute nothing at \
         all — a newer goose adding one must not empty the tool result"
    );
    assert_eq!(
        ToolCallUpdate::default().contents(),
        vec![],
        "a tool call with no content yet decodes to nothing, not to one \
         empty entry"
    );
}

#[test]
fn one_bad_field_of_a_diff_does_not_take_the_rest_of_it_down() {
    let update: ToolCallUpdate = serde_json::from_value(json!({
        "toolCallId": "call_odd",
        "content": [{"type": "diff", "path": 42, "oldText": null,
                     "newText": "fn main() {}"}]
    }))
    .unwrap();
    assert_eq!(
        update.contents(),
        vec![ToolCallContent::Diff(FileDiff {
            path: None,
            old_text: None,
            new_text: Some("fn main() {}".to_string()),
        })],
    );
    assert_eq!(update.content_text(), "[diff: file]\nfn main() {}");
}

#[test]
fn each_chunk_tag_lands_in_its_own_variant() {
    let chunk = |tag: &str| {
        SessionUpdate::from_value(json!({
            "sessionUpdate": tag,
            "content": {"type": "text", "text": tag},
        }))
    };
    match chunk("user_message_chunk") {
        SessionUpdate::UserMessageChunk(c) => {
            assert_eq!(c.content.text_repr(), "user_message_chunk");
        }
        other => panic!("wrong variant: {other:?}"),
    }
    match chunk("agent_thought_chunk") {
        SessionUpdate::AgentThoughtChunk(c) => {
            assert_eq!(c.content.text_repr(), "agent_thought_chunk");
            assert!(c.message_id.is_none() && c.meta.is_none());
        }
        other => panic!("wrong variant: {other:?}"),
    }

    let renamed = SessionUpdate::from_value(json!({
        "sessionUpdate": "session_info_update",
        "title": "Refactoring the parser",
        "updatedAt": "2026-08-25T09:34:12Z",
    }));
    match renamed {
        SessionUpdate::SessionInfoUpdate(info) => {
            assert_eq!(info.title.as_deref(), Some("Refactoring the parser"));
            assert_eq!(info.updated_at.as_deref(), Some("2026-08-25T09:34:12Z"));
        }
        other => panic!("wrong variant: {other:?}"),
    }
}

#[test]
fn a_typed_tag_with_an_unreadable_body_survives_as_unknown() {
    for tag in [
        "user_message_chunk",
        "agent_message_chunk",
        "agent_thought_chunk",
        "tool_call",
        "tool_call_update",
        "session_info_update",
    ] {
        let raw = json!({
            "sessionUpdate": tag,
            "content": 42,
            "toolCallId": 7,
            "title": 9,
        });
        match SessionUpdate::from_value(raw.clone()) {
            SessionUpdate::Unknown {
                tag: seen,
                raw: kept,
            } => {
                assert_eq!(seen, tag, "the tag must survive so the loss is traceable");
                assert_eq!(kept, raw, "the payload must be kept byte for byte");
            }
            other => panic!("a malformed {tag} must not parse: {other:?}"),
        }
    }
}

#[test]
fn unknown_update_is_preserved() {
    let raw = json!({"sessionUpdate": "brand_new_thing", "x": 1});
    match SessionUpdate::from_value(raw.clone()) {
        SessionUpdate::Unknown { tag, raw: r } => {
            assert_eq!(tag, "brand_new_thing");
            assert_eq!(r, raw);
        }
        other => panic!("wrong variant: {other:?}"),
    }
}
