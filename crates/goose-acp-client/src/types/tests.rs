use super::*;
use serde_json::json;

#[test]
fn content_block_serializes_to_acp_shape() {
    let block = ContentBlock::text("Hello goose");
    let v = serde_json::to_value(&block).unwrap();
    assert_eq!(v, json!({"type": "text", "text": "Hello goose"}));
}

/// The three shapes an attachment can take on the wire. `data` and `blob`
/// are base64; ACP takes MCP's resource contents verbatim, so an embedded
/// resource is `{uri, mimeType, text|blob}` and nothing else.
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

/// A blob has no text to render, so the transcript falls back to naming
/// the file — "[resource]" for every attached PDF said nothing about
/// which one.
#[test]
fn a_blob_resource_renders_as_its_name() {
    let block = ContentBlock::resource_blob("file:///spec.pdf", "application/pdf", "QUJD");
    assert_eq!(block.text_repr(), "[file:///spec.pdf]");
    assert!(block.is_attachment());
    assert!(!ContentBlock::text("hi").is_attachment());
}

#[test]
fn parses_agent_message_chunk() {
    // Shape taken from goose 1.47 `session/update` notifications.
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

/// Every block a transcript can be handed has to render as *something* a
/// reader recognises. These strings are what stands in the message body
/// beside the attachment itself, so an empty or misleading one is a hole
/// in the conversation.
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
    // A link renders as the name it was given...
    assert_eq!(
        block(json!({"type": "resource_link", "uri": "file:///src/a.rs", "name": "a.rs"}))
            .text_repr(),
        "[a.rs](file:///src/a.rs)"
    );
    // ...and falls back to the URI when the server sent no name, rather
    // than an empty pair of brackets.
    assert_eq!(
        block(json!({"type": "resource_link", "uri": "file:///src/a.rs"})).text_repr(),
        "[file:///src/a.rs](file:///src/a.rs)"
    );
    // An embedded resource with text shows the text.
    assert_eq!(
        ContentBlock::resource_text("file:///n.md", "text/markdown", "# hi").text_repr(),
        "# hi"
    );
    // Neither text nor a uri leaves nothing to name it by.
    assert_eq!(
        block(json!({"type": "resource", "resource": {}})).text_repr(),
        "[resource]"
    );
}

/// What a tool call shows once it has run. Every entry `ToolCallContent`
/// can hold has to contribute, separated so two results never run
/// together into one line — and an entry this crate does not understand
/// must be skipped silently rather than emptying the whole block.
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

/// BOTH HALVES OF AN EDIT SURVIVE THE DECODE, which is the whole of #191.
///
/// `content_text` flattens a diff to `[diff: path]` plus the new text, and
/// the old text was read nowhere in the workspace — so a transcript could
/// not colour a deleted line even in principle, because there was no
/// deleted line left to colour. This is the assertion that says it is
/// there. The same walk also has to keep the ORDER the server sent, since
/// two edits to one file are only a story in sequence.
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

/// Every shape survives the store the app keeps it in.
///
/// `ChatItem::Tool` carries a `Vec<ToolCallContent>` and that item is what
/// the Code tab's on-device transcript cache holds, so these three go to
/// disk and come back. The serde here is the CACHE's, not the wire's — the
/// decode from a `content` array is [`ToolCallUpdate::contents`], by hand
/// and per field — which is why this asserts a round trip rather than a
/// spelling.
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

/// The structure and the display string are one walk, so they cannot
/// disagree about what a tool call contained.
///
/// `content_text` is written over `contents`, and the fixture is the same
/// one `tool_call_content_joins_every_kind_it_understands` pins the string
/// of — nine entries, of which four are unreadable. What this adds is that
/// the five that ARE readable come back as five values a renderer can
/// match on, in order, and that the four dropped ones are dropped here too
/// rather than arriving as some empty variant.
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

/// A DIFF WHOSE PATH IS THE WRONG TYPE STILL SHOWS ITS NEW TEXT, which is
/// the leniency the flatten had and a whole-struct `from_value` would not.
///
/// The old code read `path` and `newText` off the JSON object one at a
/// time, so a server that sent a number where a string belonged lost that
/// one field and nothing else. Decoding the block as a struct in one call
/// would have failed the whole parse and dropped the edit — a strictly
/// worse answer, arrived at by accident while making the type nicer.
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

/// The three chunk tags are three different things on screen — what the
/// user said, what the agent said, and what it was thinking — so mixing
/// them up puts the agent's reasoning in the user's own bubble.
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

/// A payload whose tag this crate knows but whose body it cannot read is
/// still kept whole. Dropping it would lose a message with no trace; the
/// app can log or display the raw JSON instead, and the tag says which
/// shape changed under us.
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
        // Wrong types for the one field each of those three shapes needs.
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
