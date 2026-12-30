use super::*;

#[test]
fn a_chunk_for_another_session_never_reaches_the_open_chat() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            notify(
                "s2",
                json!({"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": "not yours"}}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": "yours"}}),
            ),
        ],
    );
    assert_eq!(app.items(), ["assistant:-:yours"]);
}

#[test]
fn streamed_chunks_of_one_message_are_one_bubble() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    let chunk = |id: Option<&str>, text: &str| {
        notify(
            "s1",
            json!({"sessionUpdate": "agent_message_chunk",
                   "content": {"type": "text", "text": text},
                   "messageId": id}),
        )
    };
    pump_events(
        &app,
        vec![
            chunk(Some("m1"), "The deploy "),
            chunk(Some("m1"), "is green."),
            chunk(Some("m1"), ""),
            chunk(Some("m2"), "Anything else?"),
            chunk(None, " (I'll wait.)"),
        ],
    );
    assert_eq!(
        app.items(),
        [
            "assistant:m1:The deploy is green.",
            "assistant:m2:Anything else? (I'll wait.)"
        ]
    );
}

#[test]
fn a_thought_and_a_reply_do_not_share_a_bubble() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    let of = |tag: &str, text: &str| {
        notify(
            "s1",
            json!({"sessionUpdate": tag,
                   "content": {"type": "text", "text": text},
                   "messageId": "m1"}),
        )
    };
    pump_events(
        &app,
        vec![
            of("agent_thought_chunk", "check the logs "),
            of("agent_thought_chunk", "first"),
            of("agent_message_chunk", "Logs look fine."),
            of("agent_thought_chunk", "done"),
        ],
    );
    assert_eq!(
        app.items(),
        [
            "thought:m1:check the logs first",
            "assistant:m1:Logs look fine.",
            "thought:m1:done"
        ]
    );
}

#[test]
fn a_replayed_photo_hangs_off_the_message_rather_than_becoming_its_text() {
    let app = App::mount();
    app.run(|ctx| {
        ctx.chats.chat.clone().set(ChatState {
            session_id: Some("s1".to_owned()),
            attach_replay: vec![crate::attach::Attachment {
                name: "roof.jpg".to_owned(),
                mime: "image/jpeg".to_owned(),
                size: 3,
                thumb: "THUMB".to_owned(),
            }],
            ..ChatState::default()
        });
    });
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "user_message_chunk",
                       "content": {"type": "text", "text": "what is "}}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "user_message_chunk",
                       "content": {"type": "text", "text": "this?"}}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "user_message_chunk",
                       "content": {"type": "image", "data": "QUJD", "mimeType": "image/jpeg"}}),
            ),
        ],
    );
    assert_eq!(
        app.items(),
        ["user:what is this?:[roof.jpg]"],
        "the photo either became text of its own or opened a second turn"
    );
    assert_eq!(
        app.run(|ctx| ctx.chats.chat.peek().items.len()),
        1,
        "one message with a photo is one turn, not two"
    );

    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": "a roof"}}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "user_message_chunk",
                       "content": {"type": "image", "data": "REVG", "mimeType": "image/png"}}),
            ),
        ],
    );
    assert_eq!(
        app.items(),
        [
            "user:what is this?:[roof.jpg]",
            "assistant:-:a roof",
            "user::[Image]"
        ]
    );
}

#[test]
fn a_tool_call_and_its_updates_are_one_row() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "call_1"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "call_2",
                       "title": "shell: uname -a", "kind": "execute", "status": "pending"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_2",
                       "status": "completed",
                       "content": [{"type": "content",
                                    "content": {"type": "text", "text": "Linux brain"}}]}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_2",
                       "title": "shell", "kind": "other",
                       "content": [{"type": "content",
                                    "content": {"type": "text", "text": "6.1.0"}}]}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "ghost",
                       "status": "failed"}),
            ),
        ],
    );
    assert_eq!(
        app.items(),
        [
            "tool:call_1:tool:other:pending:",
            "tool:call_2:shell:other:completed:Linux brain\n6.1.0"
        ]
    );
}

#[test]
fn a_tool_call_carrying_a_diff_keeps_the_old_side_of_it() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "e1",
                       "title": "edit", "kind": "edit", "status": "in_progress",
                       "content": [{"type": "diff", "path": "src/scheduler.rs",
                                    "oldText": "fn tick() {}",
                                    "newText": "fn tick() { run(); }"}]}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1",
                       "status": "completed",
                       "content": [{"type": "diff", "path": "src/main.rs",
                                    "newText": "fn main() {}"},
                                   {"type": "terminal", "terminalId": "term_1"}]}),
            ),
        ],
    );

    let diffs = app.run(|ctx| {
        let items = ctx.chats.chat.peek().items.clone();
        let ChatItem::Tool { contents, .. } = items.first().expect("the tool item") else {
            panic!("the first item is not a tool call")
        };
        contents.clone()
    });
    assert_eq!(
        diffs,
        [
            ToolCallContent::Diff(goose_acp_client::FileDiff {
                path: Some("src/scheduler.rs".to_owned()),
                old_text: Some("fn tick() {}".to_owned()),
                new_text: Some("fn tick() { run(); }".to_owned()),
            }),
            ToolCallContent::Diff(goose_acp_client::FileDiff {
                path: Some("src/main.rs".to_owned()),
                old_text: None,
                new_text: Some("fn main() {}".to_owned()),
            }),
            ToolCallContent::Terminal,
        ],
        "the update replaced the call's entries instead of appending to them, \
         or a half of an edit was dropped"
    );
    assert_eq!(
        app.items(),
        ["tool:e1:edit:edit:completed:[diff: src/scheduler.rs]\n\
          fn tick() { run(); }\n[diff: src/main.rs]\nfn main() {}\n[terminal output]"]
    );
}

#[test]
fn a_tool_item_cached_before_this_field_existed_still_decodes() {
    let older = json!({"Tool": {
        "id": "a", "title": "read", "kind": "read",
        "status": "completed", "output": "Cargo.toml"
    }});
    let item: ChatItem = serde_json::from_value(older).expect("an older cache entry");
    assert_eq!(
        transcript(std::slice::from_ref(&item)),
        ["tool:a:read:read:completed:Cargo.toml"]
    );
    let ChatItem::Tool { contents, .. } = &item else {
        panic!("an older cache entry decoded as something other than a tool")
    };
    assert!(contents.is_empty());
    let with = ChatItem::Tool {
        id: "b".to_owned(),
        title: "edit".to_owned(),
        kind: "edit".to_owned(),
        status: "completed".to_owned(),
        output: "[diff: a.rs]".to_owned(),
        contents: vec![ToolCallContent::Diff(goose_acp_client::FileDiff {
            path: Some("a.rs".to_owned()),
            old_text: Some("was".to_owned()),
            new_text: Some("is".to_owned()),
        })],
    };
    let json = serde_json::to_string(&with).expect("serialize");
    assert!(
        serde_json::from_str::<ChatItem>(&json).expect("deserialize") == with,
        "a cached edit lost a half on the way through the store: {json}"
    );
}

#[test]
fn a_tool_with_no_readable_content_falls_back_to_its_raw_result() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "a", "title": "read"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                       "rawOutput": "just a string"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "b", "title": "list"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "b",
                       "rawOutput": {"count": 2}}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "c", "title": "grep"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "c",
                       "rawOutput": true}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "d", "title": "find"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "d",
                       "rawOutput": ["a", "b"]}),
            ),
        ],
    );
    assert_eq!(
        app.items(),
        [
            "tool:a:read:other:pending:just a string",
            "tool:b:list:other:pending:{\n  \"count\": 2\n}",
            "tool:c:grep:other:pending:",
            "tool:d:find:other:pending:[\n  \"a\",\n  \"b\"\n]"
        ]
    );
}

#[test]
fn a_generated_title_reaches_both_the_chat_and_its_row() {
    let app = App::mount();
    app.open_chat("s1", "quick question");
    app.run(|ctx| {
        ctx.chats.sessions.clone().set(vec![
            session("s1", Some("quick question")),
            session("s2", None),
        ]);
    });
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "session_info_update", "title": "Tailscale cert rotation"}),
            ),
            notify(
                "s2",
                json!({"sessionUpdate": "session_info_update", "title": "Nightly standup"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "session_info_update", "updatedAt": "2026-08-29T09:00:00Z"}),
            ),
        ],
    );
    app.run(|ctx| {
        assert_eq!(ctx.chats.chat.peek().title, "Tailscale cert rotation");
        let titles: Vec<Option<String>> = ctx
            .chats
            .sessions
            .peek()
            .iter()
            .map(|s| s.title.clone())
            .collect();
        assert_eq!(
            titles,
            vec![
                Some("Tailscale cert rotation".to_owned()),
                Some("Nightly standup".to_owned())
            ],
            "a rename reached the bar but not the list, or the wrong row"
        );
    });
}

#[test]
fn the_context_meter_follows_the_open_chat_only() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    let goose = |session_id: &str, update: Value| AcpEvent::GooseUpdate {
        session_id: session_id.to_owned(),
        update,
    };
    pump_events(
        &app,
        vec![goose(
            "s1",
            json!({"sessionUpdate": "usage_update", "used": 12_000, "contextLimit": 200_000}),
        )],
    );
    assert_eq!(
        app.run(|ctx| *ctx.chats.usage.peek()),
        Some((12_000, 200_000))
    );

    pump_events(
        &app,
        vec![
            goose(
                "s2",
                json!({"sessionUpdate": "usage_update", "used": 1, "contextLimit": 2}),
            ),
            goose("s1", json!({"sessionUpdate": "status", "text": "thinking"})),
            goose("s1", json!({"sessionUpdate": "usage_update", "used": 99})),
        ],
    );
    assert_eq!(
        app.run(|ctx| *ctx.chats.usage.peek()),
        Some((12_000, 200_000)),
        "the meter moved for something that was not this chat's usage"
    );
}

#[test]
fn a_pushed_option_set_replaces_the_picker_and_an_empty_one_does_not() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![notify(
            "s1",
            json!({"sessionUpdate": "config_option_update", "configOptions": [
                {"id": "model", "name": "Model", "type": "select", "currentValue": "sonnet",
                 "options": [{"value": "sonnet", "name": "Sonnet"},
                             {"value": "opus", "name": "Opus"}]}
            ]}),
        )],
    );
    app.run(|ctx| {
        let opts = ctx.chats.config_options.peek();
        assert_eq!(opts.len(), 1);
        assert_eq!(opts[0].config_id, "model");
        assert_eq!(opts[0].current_label(), Some("Sonnet"));
    });

    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "config_option_update", "configOptions": []}),
            ),
            notify(
                "s2",
                json!({"sessionUpdate": "config_option_update", "configOptions": [
                    {"id": "mode", "name": "Mode", "type": "select"}]}),
            ),
        ],
    );
    app.run(|ctx| {
        let opts = ctx.chats.config_options.peek();
        assert_eq!(opts.len(), 1);
        assert_eq!(
            opts[0].config_id, "mode",
            "an empty push emptied the picker, or a push from another \
             session was ignored"
        );
    });
}

#[test]
fn a_generated_title_reaches_the_bar_with_no_row_to_put_it_in() {
    let app = App::mount();
    app.open_chat("s1", "New chat");
    pump_events(
        &app,
        vec![notify(
            "s1",
            json!({"sessionUpdate": "session_info_update", "title": "Tailscale cert rotation"}),
        )],
    );
    app.run(|ctx| {
        assert_eq!(ctx.chats.chat.peek().title, "Tailscale cert rotation");
        assert!(
            ctx.chats.sessions.peek().is_empty(),
            "a row was invented in a list that has never been fetched"
        );
    });
}

#[test]
fn an_untagged_thought_chunk_continues_the_one_being_written() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "agent_thought_chunk", "messageId": "m1",
                       "content": {"type": "text", "text": "check the logs"}}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "agent_thought_chunk",
                       "content": {"type": "text", "text": " first"}}),
            ),
        ],
    );
    assert_eq!(app.items(), ["thought:m1:check the logs first"]);
}

#[test]
fn a_tool_update_carrying_no_output_leaves_the_row_as_it_was() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call", "toolCallId": "a", "title": "read"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                       "status": "in_progress"}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                       "content": [{"type": "content",
                                    "content": {"type": "text", "text": "Cargo.toml"}}]}),
            ),
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                       "status": "completed", "rawOutput": {"lines": 3}}),
            ),
        ],
    );
    assert_eq!(app.items(), ["tool:a:read:other:completed:Cargo.toml"]);
}
