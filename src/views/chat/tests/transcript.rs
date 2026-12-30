use super::*;

fn numbered(word: &str, n: usize) -> String {
    let mut out = String::new();
    for i in 0..n {
        out.push_str(word);
        out.push(' ');
        out.push_str(&i.to_string());
        out.push('\n');
    }
    out
}

#[test]
fn a_folded_run_names_what_the_tools_actually_did() {
    assert_eq!(
        tool_run_summary(&[
            tool("a", "Read main.rs", "read", "completed"),
            tool("b", "Read state.rs", "read", "completed"),
            tool("c", "Read chat.rs", "read", "completed"),
        ]),
        "Used 3 tools · read 3 files"
    );
    assert_eq!(
        tool_run_summary(&[
            tool("a", "Read main.rs", "read", "completed"),
            tool("b", "cargo test", "execute", "completed"),
        ]),
        "Used 2 tools",
        "two different kinds cannot be described as one, so the summary \
         must fall back to the count rather than name whichever kind \
         happened to sort first"
    );
    assert_eq!(
        tool_run_summary(&[tool("a", "cargo test", "execute", "completed")]),
        "Used 1 tools · ran 1 command"
    );
    assert_eq!(
        tool_run_summary(&[tool("a", "grep", "search", "completed")]),
        "Used 1 tools · ran 1 search"
    );
    assert_eq!(
        tool_run_summary(&[
            tool("a", "grep", "search", "completed"),
            tool("b", "grep", "search", "completed"),
        ]),
        "Used 2 tools · ran 2 searches",
        "\"searchs\" is the plural this one gets wrong if the rule is a \
         bare 's'"
    );
    assert_eq!(
        tool_run_summary(&[
            tool("a", "edit", "edit", "completed"),
            tool("b", "edit", "edit", "completed"),
        ]),
        "Used 2 tools · edited 2 files"
    );
    assert_eq!(
        tool_run_summary(&[
            tool("a", "fetch", "fetch", "completed"),
            tool("b", "fetch", "fetch", "completed"),
        ]),
        "Used 2 tools · fetched 2 URLs"
    );
    assert_eq!(
        tool_run_summary(&[
            tool("a", "?", "screenshot", "completed"),
            tool("b", "?", "screenshot", "completed"),
        ]),
        "Used 2 tools · screenshot x2"
    );
}

#[test]
fn a_run_the_app_has_no_name_for_is_a_count_and_not_a_placeholder() {
    for nameless in ["other", ""] {
        assert_eq!(
            tool_run_summary(&[
                tool("a", "extensionmanager", nameless, "completed"),
                tool("b", "extensionmanager", nameless, "completed"),
            ]),
            "Used 2 tools",
            "the fold printed {nameless:?} as though it were a tool name, \
             which is the app's own placeholder read back to the reader in \
             the one line that is supposed to say what the tools did"
        );
    }
    assert_eq!(
        tool_kind_phrase("other", 2),
        None,
        "a kind that names no tool has no phrase, and the caller — not \
         this function — decides what a run with no phrase reads as"
    );
    assert_eq!(
        tool_run_summary(&[
            tool("a", "?", "switch_mode", "completed"),
            tool("b", "?", "switch_mode", "completed"),
        ]),
        "Used 2 tools · switch mode x2"
    );
}

#[test]
fn a_time_mark_reads_as_a_clock_at_every_hour_of_the_day() {
    assert_eq!(clock_label(0), "00:00");
    assert_eq!(clock_label(3_661), "01:01");
    assert_eq!(clock_label(86_399), "23:59");
    assert_eq!(clock_label(86_400), "00:00");
    assert_eq!(clock_label(1_800_000_000), "08:00");
    assert_eq!(clock_label(-60), "23:59");
}

#[test]
fn both_backends_tool_states_are_said_in_the_same_english() {
    assert_eq!(tool_status_label("pending"), "Queued");
    assert_eq!(tool_status_label("in_progress"), "Running");
    assert_eq!(tool_status_label("running"), "Running");
    assert_eq!(tool_status_label("completed"), "Done");
    assert_eq!(tool_status_label("failed"), "Failed");
    assert_eq!(tool_status_label("error"), "Failed");
    assert_eq!(tool_status_label("awaiting_input"), "Awaiting input");
    assert_eq!(
        tool_status_label(""),
        "",
        "an empty status must not panic on the first-character uppercase"
    );
}

#[test]
fn a_tool_card_gets_a_glyph_for_what_it_did() {
    assert_eq!(tool_icon("execute"), "terminal");
    assert_eq!(tool_icon("read"), "file");
    assert_eq!(tool_icon("edit"), "pencil");
    assert_eq!(tool_icon("delete"), "trash");
    assert_eq!(tool_icon("move"), "package");
    assert_eq!(tool_icon("search"), "search");
    assert_eq!(tool_icon("fetch"), "globe");
    assert_eq!(tool_icon("think"), "think");
    assert_eq!(tool_icon("screenshot"), "wrench");
    assert_eq!(tool_icon(""), "wrench");
}

#[test]
fn every_tool_kind_renders_one_glyph_without_a_kind_word() {
    const KINDS: [&str; 12] = [
        "execute",
        "read",
        "edit",
        "delete",
        "move",
        "search",
        "fetch",
        "think",
        "screenshot",
        "switch_mode",
        "other",
        "",
    ];
    let html = render(|| {
        let tools = KINDS.map(|kind| tool(kind, "Example", kind, "running"));
        crate::views::transcript::render_transcript(&tools, &[])
    });
    let cards = html
        .split(r#"class="tool-head""#)
        .skip(1)
        .collect::<Vec<_>>();
    assert_eq!(cards.len(), KINDS.len(), "{html}");
    for (kind, card) in KINDS.iter().zip(cards) {
        assert_eq!(
            card.matches(r#"class="tool-icon""#).count(),
            1,
            "{kind}: {card}"
        );
        assert!(!card.contains("tool-kind"), "{kind}: {card}");
    }
}

fn tool(id: &str, title: &str, kind: &str, status: &str) -> ChatItem {
    ChatItem::Tool {
        id: id.to_owned(),
        title: title.to_owned(),
        kind: kind.to_owned(),
        status: status.to_owned(),
        output: String::new(),
        contents: Vec::new(),
    }
}

#[test]
fn the_chat_header_names_the_open_session() {
    let seed: fn(&crate::state::AppCtx) = |ctx| {
        let mut chat = ctx.chats.chat;
        chat.set(ChatState {
            session_id: Some("s-1".to_owned()),
            title: "Rotate the tailnet certificate".to_owned(),
            ..ChatState::default()
        });
    };
    let html = render_seeded(seed, chat());
    assert!(
        html.contains("<h1 class=\"title ellipsis\">Rotate the tailnet certificate</h1>"),
        "the header lost the open chat title: {}",
        &html[..html.len().min(400)]
    );
}

#[test]
fn each_kind_of_transcript_entry_renders_as_its_own_card() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    ChatItem::User {
                        text: "deploy <prod> & wait".to_owned(),
                        attachments: Vec::new(),
                    },
                    ChatItem::Assistant {
                        message_id: None,
                        text: "# Shipped\n\nIt is out.".to_owned(),
                    },
                    ChatItem::Thought {
                        message_id: None,
                        text: "Checking the *manifest*.".to_owned(),
                    },
                    ChatItem::Tool {
                        id: "t-1".to_owned(),
                        title: "shell · uname -a".to_owned(),
                        kind: "execute".to_owned(),
                        status: "completed".to_owned(),
                        output: "Darwin".to_owned(),
                        contents: Vec::new(),
                    },
                ],
                ..ChatState::default()
            });
        },
        chat(),
    );

    assert!(
        html.contains("<div class=\"bubble-text\">deploy &lt;prod&gt; &amp; wait</div>"),
        "what the user typed reached the DOM unescaped, so a pasted tag \
         is markup rather than text: {html}"
    );
    assert!(
        html.contains("<div class=\"md\"><h1>Shipped</h1>"),
        "the agent's markdown is not being rendered as markdown: {html}"
    );
    assert!(
        html.contains("<details class=\"thought\"><summary>Thinking</summary>")
            && html.contains("<em>manifest</em>"),
        "reasoning is not in a collapsed Thinking block: {html}"
    );
    assert!(
        html.contains("<div class=\"tool status-completed\">"),
        "the tool card lost the raw status the colour rules key off: {html}"
    );
    assert!(
        html.contains("<span class=\"tool-title\">shell · uname -a</span>")
            && html.contains("<span class=\"tool-status\">Done</span>"),
        "the tool card does not name the tool and its state: {html}"
    );
    assert!(
        html.contains("<summary>Output</summary><pre>Darwin</pre>"),
        "a tool with output offers no way to read it: {html}"
    );
}

#[test]
fn a_file_edit_is_a_diff_card_and_not_a_pre_full_of_new_text() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![ChatItem::Tool {
                    id: "t-2".to_owned(),
                    title: "edit: src/scheduler.rs".to_owned(),
                    kind: "edit".to_owned(),
                    status: "completed".to_owned(),
                    output: "[diff: src/scheduler.rs]\nfn tick() {\n    sleep(2);\n}".to_owned(),
                    contents: vec![ToolCallContent::Diff(FileDiff {
                        path: Some("src/scheduler.rs".to_owned()),
                        old_text: Some("fn tick() {\n    sleep(1);\n}\n".to_owned()),
                        new_text: Some(
                            "fn tick() {\n    sleep(2);\n    log(\"tick\");\n}\n".to_owned(),
                        ),
                    })],
                }],
                ..ChatState::default()
            });
        },
        chat(),
    );

    assert!(
        html.contains("<div class=\"diff-body\">"),
        "an edit did not draw a slab: {html}"
    );
    assert!(
        html.contains(
            "diff-line del\"><span class=\"diff-sign\">-</span>\
                       <span class=\"diff-code\">    sleep(1);</span>"
        ),
        "the line the edit REPLACED is not on screen, which is the half \
         #191 went and fetched: {html}"
    );
    assert!(
        html.contains(
            "diff-line add\"><span class=\"diff-sign\">+</span>\
                       <span class=\"diff-code\">    sleep(2);</span>"
        ),
        "the line the edit wrote is not marked as an addition: {html}"
    );
    assert!(
        html.contains("diff-line ctx\""),
        "the unchanged lines around the change are gone, so the edit has \
         no context at all: {html}"
    );
    assert!(
        html.contains(
            "<span class=\"diff-stat\"><span class=\"add\">+2</span>\
                       <span class=\"del\">\u{2212}1</span></span>"
        ),
        "the head does not carry the edit's counts: {html}"
    );
    assert!(
        !html.contains("Edited src/scheduler.rs"),
        "the path is printed twice on a card whose title already has it: \
         {html}"
    );
    assert!(
        !html.contains("<summary>Output</summary>"),
        "the flat `<pre>` survived beside the slab, so the same edit is on \
         screen twice: {html}"
    );
}

#[test]
fn a_new_file_and_a_deleted_one_say_which_they_are() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![ChatItem::Tool {
                    id: "t-3".to_owned(),
                    title: "edit".to_owned(),
                    kind: "edit".to_owned(),
                    status: "completed".to_owned(),
                    output: "[diff: src/new.rs]".to_owned(),
                    contents: vec![
                        ToolCallContent::Diff(FileDiff {
                            path: Some("src/new.rs".to_owned()),
                            old_text: None,
                            new_text: Some("fn main() {}\n".to_owned()),
                        }),
                        ToolCallContent::Diff(FileDiff {
                            path: Some("src/old.rs".to_owned()),
                            old_text: Some("gone\n".to_owned()),
                            new_text: None,
                        }),
                        ToolCallContent::Diff(FileDiff::default()),
                    ],
                }],
                ..ChatState::default()
            });
        },
        chat(),
    );

    assert!(
        html.contains("<p class=\"diff-note\">New file src/new.rs</p>"),
        "a file that did not exist before is captioned as an ordinary \
         edit: {html}"
    );
    assert!(
        html.contains("<p class=\"diff-note\">Deleted src/old.rs</p>"),
        "a file that does not exist after is captioned as an ordinary \
         edit: {html}"
    );
    assert!(
        html.contains("<span class=\"add\">+1</span>")
            && html.contains("<span class=\"del\">\u{2212}1</span>"),
        "the head's counts do not add up across the call's two files: \
         {html}"
    );
    assert!(
        html.contains("<summary>Output</summary>"),
        "one content entry drew nothing, so the flat output is the only \
         account of it and has to stay: {html}"
    );
}

#[test]
fn an_edit_the_card_had_to_cut_keeps_the_flat_output_beside_it() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            let old = numbered("old", 200);
            let new = numbered("new", 200);
            let mut chat_state = ChatState {
                session_id: Some("s-1".to_owned()),
                ..ChatState::default()
            };
            chat_state.items.push(ChatItem::Tool {
                id: "t-4".to_owned(),
                title: "edit: src/big.rs".to_owned(),
                kind: "edit".to_owned(),
                status: "completed".to_owned(),
                output: "[diff: src/big.rs]".to_owned(),
                contents: vec![ToolCallContent::Diff(FileDiff {
                    path: Some("src/big.rs".to_owned()),
                    old_text: Some(old),
                    new_text: Some(new),
                })],
            });
            chat.set(chat_state);
        },
        chat(),
    );

    assert!(
        html.contains("more lines — too long to render in a transcript card."),
        "the card silently stopped drawing rather than saying it had: \
         {html}"
    );
    assert!(
        html.contains("<summary>Output</summary>"),
        "the card is an incomplete account of the edit and the disclosure \
         that would complete it was dropped anyway: {html}"
    );
    assert!(
        html.contains("<span class=\"add\">+200</span>"),
        "the head's count was taken after the cut, so it under-reports \
         the edit it is summarising: {html}"
    );
}

#[test]
fn an_edit_inside_a_long_file_collapses_what_did_not_change() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            let old = numbered("line", 60);
            let new = old.replace("line 30\n", "LINE 30\n");
            let mut chat_state = ChatState {
                session_id: Some("s-1".to_owned()),
                ..ChatState::default()
            };
            chat_state.items.push(ChatItem::Tool {
                id: "t-5".to_owned(),
                title: "edit: src/long.rs".to_owned(),
                kind: "edit".to_owned(),
                status: "completed".to_owned(),
                output: "[diff: src/long.rs]".to_owned(),
                contents: vec![ToolCallContent::Diff(FileDiff {
                    path: Some("src/long.rs".to_owned()),
                    old_text: Some(old),
                    new_text: Some(new),
                })],
            });
            chat.set(chat_state);
        },
        chat(),
    );

    assert!(
        html.contains("<p class=\"diff-note\">⋯ 27 unchanged lines</p>"),
        "a 60-line file drew all 60 rows into a transcript card: {html}"
    );
    assert!(
        !html.contains("<button class=\"diff-skip\""),
        "the band is a control that reveals nothing: {html}"
    );
    assert!(
        !html.contains("<summary>Output</summary>"),
        "the whole edit is drawn, so the flat `<pre>` is the same bytes \
         twice: {html}"
    );
}

#[test]
fn a_photo_sent_without_words_draws_no_empty_strip_under_it() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![ChatItem::User {
                    text: String::new(),
                    attachments: vec![crate::attach::Attachment {
                        name: "receipt.png".to_owned(),
                        mime: "image/png".to_owned(),
                        size: 2_048,
                        thumb: String::new(),
                    }],
                }],
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(
        html.contains("<span class=\"attach-name\">receipt.png</span>"),
        "the attachment sent with the message is not in the transcript: {html}"
    );
    assert!(
        !html.contains("bubble-text"),
        "a message with no words rendered an empty text node, which draws \
         a blank strip under the photo: {html}"
    );
}

#[test]
fn each_tool_row_keeps_its_glyph_when_an_unknown_kind_arrives() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    tool("a", "cargo test", "execute", "running"),
                    tool("b", "screenshot", "screenshot", "running"),
                ],
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(!html.contains("tool-kind"), "{html}");
    assert_eq!(html.matches(r#"class="tool-icon""#).count(), 2, "{html}");
}

#[test]
fn a_run_of_finished_tools_folds_into_one_openable_line() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    tool("a", "Read main.rs", "read", "completed"),
                    tool("b", "Read state.rs", "read", "completed"),
                    tool("c", "Read chat.rs", "read", "completed"),
                ],
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(
        html.contains("<details class=\"tool-run\"><summary>Used 3 tools · read 3 files</summary>"),
        "a settled run of three tools did not fold, so the reply they \
         served is three cards further up the screen: {html}"
    );
    assert_eq!(
        html.matches("class=\"tool status-completed\"").count(),
        3,
        "the fold swallowed the cards it was supposed to be hiding \
         behind a summary: {html}"
    );
}

#[test]
fn a_run_holding_a_failure_stays_open() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    tool("a", "Read main.rs", "read", "completed"),
                    tool("b", "Read gone.rs", "read", "failed"),
                    tool("c", "Read chat.rs", "read", "completed"),
                ],
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(
        !html.contains("tool-run"),
        "a run with a failure in it folded away, hiding the failure: {html}"
    );
    assert!(
        html.contains("<div class=\"tool status-failed\">")
            && html.contains("<span class=\"tool-status\">Failed</span>"),
        "the failed call is not on screen as a failure: {html}"
    );
    assert_eq!(
        html.matches("class=\"tool status-").count(),
        3,
        "all three cards should be open on their own: {html}"
    );
}

#[test]
fn a_single_tool_call_is_not_worth_folding() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    tool("a", "Read main.rs", "read", "completed"),
                    ChatItem::Assistant {
                        message_id: None,
                        text: "Reading.".to_owned(),
                    },
                    tool("b", "Read state.rs", "read", "completed"),
                ],
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(
        !html.contains("tool-run"),
        "two tool calls with a message between them were folded as one \
         run, which reorders the conversation: {html}"
    );
    assert_eq!(html.matches("class=\"tool status-completed\"").count(), 2);
    assert!(html.contains("<p>Reading.</p>"));
}

#[test]
fn a_pause_in_the_conversation_is_marked_with_the_time_it_resumed() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chats.chat;
            chat.set(ChatState {
                session_id: Some("s-1".to_owned()),
                items: vec![
                    ChatItem::Assistant {
                        message_id: None,
                        text: "Before.".to_owned(),
                    },
                    ChatItem::Assistant {
                        message_id: None,
                        text: "After.".to_owned(),
                    },
                ],
                marks: vec![(1, 3_661)],
                ..ChatState::default()
            });
        },
        chat(),
    );
    assert!(
        html.contains("<div class=\"timemark\"><span>01:01</span></div>"),
        "the pause between the two messages is unmarked: {html}"
    );
    let mark = html.find("timemark").unwrap_or(0);
    let before = html.find("<p>Before.</p>").unwrap_or(0);
    let after = html.find("<p>After.</p>").unwrap_or(0);
    assert!(
        before < mark && mark < after,
        "the mark is not between the messages it separates, so it dates \
         the wrong side of the pause: {html}"
    );
}
