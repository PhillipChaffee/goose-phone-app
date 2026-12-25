use super::*;

// ------------------------------------------- the pump: folding a stream

/// The stream carries every session the agent is running, not just the one
/// on screen. Folding another chat's words into this transcript would put
/// a stranger's conversation in front of the reader.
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

/// goose streams a reply a token at a time. Each chunk becoming a bubble
/// of its own is the difference between a paragraph and forty stacked
/// cards; a new `messageId` starting a bubble is what keeps two answers
/// apart.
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
            // An empty chunk is not a bubble and not a break in one.
            chunk(Some("m1"), ""),
            chunk(Some("m2"), "Anything else?"),
            // No id at all: goose's older shape, which appends to whatever
            // is being written rather than starting a new bubble.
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

/// Reasoning and reply are two different things on screen — one is folded
/// away, the other is the answer — so a thought must never land in the
/// bubble beside it even when the two share a message id.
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

/// Replaying a session hands back the reader's own turns. A photo comes
/// back as bytes and a mime type, and hanging it off the message is what
/// keeps the transcript from reading "[image: image/jpeg]" where a picture
/// used to be — with the name and the thumbnail this device still holds.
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
            // goose splits a replayed message into blocks, and an
            // untagged second one belongs to the turn already open — a
            // bubble per block would break one sentence into two.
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

    // A message that is nothing but a photo has no bubble to hang off, so
    // it opens one — with an empty text, not a placeholder.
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

/// A tool call and everything that happens to it are one row that changes,
/// not a row per notification. goose sends the title, the kind, the status
/// and the output in separate updates, and a row that failed to find its
/// call would leave the transcript showing "pending" forever.
#[test]
fn a_tool_call_and_its_updates_are_one_row() {
    let app = App::mount();
    app.open_chat("s1", "Deploy");
    pump_events(
        &app,
        vec![
            // Only the id: everything else falls back.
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
            // A second batch of output is appended, on its own line.
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_2",
                       "title": "shell", "kind": "other",
                       "content": [{"type": "content",
                                    "content": {"type": "text", "text": "6.1.0"}}]}),
            ),
            // And an update for a call that never arrived changes nothing.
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

/// A FILE EDIT KEEPS BOTH HALVES ALL THE WAY TO THE ITEM.
///
/// `content_text` renders a diff as `[diff: path]` and the NEW text only —
/// that is what the phone's `<pre>` has always shown and it does not move
/// here. The deletions are what a reader opens a diff for, and until this
/// field existed they were decoded by the client (#191) and then dropped
/// again by the item, one layer from the view.
///
/// Both arrival routes are exercised, because they are different code: the
/// call carries the array on the way in, and an update appends to it
/// beat by beat.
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
            // A file that did not exist before: `old_text: None` is a
            // different claim from `Some("")` and both survive.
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
    // And the flat string is byte for byte what it always was.
    assert_eq!(
        app.items(),
        ["tool:e1:edit:edit:completed:[diff: src/scheduler.rs]\n\
          fn tick() { run(); }\n[diff: src/main.rs]\nfn main() {}\n[terminal output]"]
    );
}

/// A transcript cached by a build that predates `contents` still loads.
///
/// The Code tab's cache holds `ChatItem`s as JSON, so an upgrade meets its
/// own older writes. Without `serde(default)` the missing field is a parse
/// error, and a parse error here takes the WHOLE cached transcript down,
/// not one item — the same reason the attribute is on `User::attachments`.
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
    // And a round trip of the structured half is lossless, which is what
    // makes caching one worth doing at all.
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

/// When a tool reports no readable content, the raw result is better than
/// a blank row — it is the only thing on screen that says what happened.
/// And a later real output must not be replaced by it.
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
            // Neither a string nor a container: there is nothing worth
            // putting in a transcript, so the row stays empty.
            "tool:c:grep:other:pending:",
            "tool:d:find:other:pending:[\n  \"a\",\n  \"b\"\n]"
        ]
    );
}

/// goose names a session from its first message and then changes its mind.
/// The name has to reach both places it is shown at once — the bar over the
/// open chat and the row in the list — because a refetch of the list would
/// take the reader's scroll position with it.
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
            // Another session's rename reaches its row and stops there.
            notify(
                "s2",
                json!({"sessionUpdate": "session_info_update", "title": "Nightly standup"}),
            ),
            // An update with no title at all leaves both alone.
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

/// The context meter. It is the only warning a reader gets before a long
/// chat starts dropping its own history, so a usage update from a chat
/// they are not looking at must not move it.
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
            // The right session, but a different kind of goose update.
            goose("s1", json!({"sessionUpdate": "status", "text": "thinking"})),
            // The right kind, but only half the numbers: a meter with no
            // limit has nothing to draw.
            goose("s1", json!({"sessionUpdate": "usage_update", "used": 99})),
        ],
    );
    assert_eq!(
        app.run(|ctx| *ctx.chats.usage.peek()),
        Some((12_000, 200_000)),
        "the meter moved for something that was not this chat's usage"
    );
}

/// The agent pushes the option set after every change, including changes
/// made from another client — but an empty push is goose saying nothing,
/// not goose saying "no options", and taking it literally would empty the
/// model picker mid-conversation.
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
            // And one for a session that is not open, which the picker
            // still takes: the options belong to the agent, not the screen.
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

/// A generated title has to reach the bar over the open chat even when the
/// list behind it holds no row for that session — walking into a chat from
/// a recipe or a scheduled run does exactly that, and a title that only
/// ever arrived through the list would leave the bar reading "New chat"
/// for the rest of the conversation.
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

/// goose's older shape sends a chunk with no message id at all, and it
/// belongs to whatever is being written. The reply arm already relies on
/// that; the reasoning arm has to agree, or a stream of untagged thought
/// chunks becomes one folded card per token.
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

/// An update that carries no output must leave the row's output alone.
/// goose sends one of these the moment a call starts running, and again
/// when it finishes with a raw result beside output that is already there —
/// a row that took either as "here is the output" would blank what the call
/// had printed.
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
            // Nothing but a status, over a row with no output yet.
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
            // And a raw result over a row that already has output.
            notify(
                "s1",
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                       "status": "completed", "rawOutput": {"lines": 3}}),
            ),
        ],
    );
    assert_eq!(app.items(), ["tool:a:read:other:completed:Cargo.toml"]);
}
