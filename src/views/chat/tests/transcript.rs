use super::*;

/// `n` numbered lines, as a file.
///
/// Built with `push_str` rather than `map(format!).collect()` because
/// clippy's `format_collect` is on: one `format!` allocation per line to
/// build one string is the thing that lint exists to catch.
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

// ---------------------------------------------------------------- pure

/// A folded run says what it folded away. The count alone ("Used 4
/// tools") is the line the reader was already looking at four cards of;
/// what makes the fold safe to leave closed is that it names the KIND, so
/// a run of reads and a run of shell commands are not the same sentence.
/// A mixed run honestly declines to name one.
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
    // Singulars, because "read 1 files" is the kind of thing that makes a
    // reader distrust everything else on the screen.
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
    // A kind this app has never heard of is still reported, because a
    // goose that grows a tool should not make the fold lie about it.
    assert_eq!(
        tool_run_summary(&[
            tool("a", "?", "screenshot", "completed"),
            tool("b", "?", "screenshot", "completed"),
        ]),
        "Used 2 tools · screenshot x2"
    );
}

/// THE APP'S OWN PLACEHOLDER IS NOT A TOOL NAME, and the fold used to
/// print it as one: "Used 2 tools · other x2", seen against a real goose
/// server and reproducible from nothing in this repo.
///
/// `other` reaches here two ways and both mean "none of the above" —
/// `src/state.rs` substitutes it when the wire carries no kind (which is
/// what goose does for an `extensionmanager` call), and base ACP's own
/// `ToolKind` has it as the catch-all, so a server can send the word. The
/// summary line every other kind answers in the app's voice was answering
/// this one by quoting the app back at itself.
///
/// What it says instead is the sentence a MIXED run already gets, which is
/// the same claim: there were two tool calls and nothing true to add.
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
    // And the wire's underscored enum names are not UI copy either, the
    // same way `IN_PROGRESS` is not: `switch_mode` is a real ToolKind.
    assert_eq!(
        tool_run_summary(&[
            tool("a", "?", "switch_mode", "completed"),
            tool("b", "?", "switch_mode", "completed"),
        ]),
        "Used 2 tools · switch mode x2"
    );
}

/// The mark exists to say "there was a gap here", and it is UTC because
/// there is no timezone database on the device. What it must never do is
/// render an impossible clock: a mark past midnight, or one from before
/// the epoch on a device with a wrong clock, still has to read as a time.
#[test]
fn a_time_mark_reads_as_a_clock_at_every_hour_of_the_day() {
    assert_eq!(clock_label(0), "00:00");
    assert_eq!(clock_label(3_661), "01:01");
    assert_eq!(clock_label(86_399), "23:59");
    // The next day, not "24:00".
    assert_eq!(clock_label(86_400), "00:00");
    assert_eq!(clock_label(1_800_000_000), "08:00");
    // A clock set before 1970 wraps rather than printing "-1:-1".
    assert_eq!(clock_label(-60), "23:59");
}

/// The two backends spell the same four states differently, and neither
/// vocabulary is UI copy. If the mapping were dropped the transcript
/// would show `in_progress` to the reader; if a state were missed it
/// would show nothing at all, which is worse — a tool card with no status
/// reads as one that never ran.
#[test]
fn both_backends_tool_states_are_said_in_the_same_english() {
    assert_eq!(tool_status_label("pending"), "Queued");
    assert_eq!(tool_status_label("in_progress"), "Running");
    assert_eq!(tool_status_label("running"), "Running");
    assert_eq!(tool_status_label("completed"), "Done");
    assert_eq!(tool_status_label("failed"), "Failed");
    assert_eq!(tool_status_label("error"), "Failed");
    // Unrecognised is tidied, not dropped.
    assert_eq!(tool_status_label("awaiting_input"), "Awaiting input");
    assert_eq!(
        tool_status_label(""),
        "",
        "an empty status must not panic on the first-character uppercase"
    );
}

/// Every tool kind either has a glyph that says what it did or falls back
/// to the wrench. A missing arm would leave a wrench beside "Read
/// main.rs", which is the whole reason these stopped being emoji.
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

/// The word beside the glyph's slot, and the two halves have to agree:
/// every kind [`tool_icon`] knows a glyph for is a kind this names, and
/// the fallback is `None` rather than a word — because `None` is what puts
/// the glyph back.
///
/// The one that would rot silently is the `execute`/`shell` pair. It is
/// the only entry whose word is not its key, so an arm added later by
/// copying its neighbour would give the mockups' shell row the backend's
/// enum name and nothing would say so.
#[test]
fn a_tool_kind_has_a_word_only_when_the_word_says_something() {
    let desk = |kind| tool_kind_word(Shell::Desktop, kind);
    assert_eq!(desk("execute"), Some("shell"));
    assert_eq!(desk("read"), Some("read"));
    assert_eq!(desk("edit"), Some("edit"));
    assert_eq!(desk("delete"), Some("delete"));
    assert_eq!(desk("move"), Some("move"));
    assert_eq!(desk("search"), Some("search"));
    assert_eq!(desk("fetch"), Some("fetch"));
    assert_eq!(desk("think"), Some("think"));
    // A kind this app has no word for keeps the wrench rather than
    // shouting the wire's own vocabulary in the accent colour.
    assert_eq!(desk("screenshot"), None);
    assert_eq!(desk("switch_mode"), None);
    assert_eq!(desk("other"), None);
    assert_eq!(desk(""), None);

    // THE PHONE'S ARM, which is the branch a `cargo test` on this host can
    // reach no other way — `Shell::CURRENT` is `Desktop` here, and
    // `TranscriptItem` renders whichever mark this returns. `None` for every
    // kind is the whole statement that the phone's tool card did not
    // change: it keeps the glyph, in the slot it has always been in.
    for kind in [
        "execute",
        "read",
        "edit",
        "delete",
        "move",
        "search",
        "fetch",
        "think",
        "screenshot",
        "",
    ] {
        assert_eq!(
            tool_kind_word(Shell::Mobile, kind),
            None,
            "the phone's `{kind}` card gained the desktop's kind word, so \
             a shared view has stopped rendering the same markup on the \
             phone that it always did"
        );
    }

    // Both functions are total over the same set, which is the invariant
    // that keeps a row from carrying two leading marks or none.
    for kind in [
        "execute", "read", "edit", "delete", "move", "search", "fetch", "think",
    ] {
        assert_ne!(
            tool_icon(kind),
            "wrench",
            "`{kind}` has a word but falls through to the wrench, so a \
             desktop row and a phone row disagree about what it did"
        );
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

/// The pane's own header and — on a desktop build — the window bar both
/// name the open chat, and `crumb` is the single expression they share
/// (`src/shell/desktop/mod.rs` reads it; `assets/desktop/` takes the
/// heading back out of the pane). If they stopped agreeing the window
/// would title itself one thing while the pane said another, with nothing
/// on screen to say which was stale. The subtitle half matters too: the
/// bar renders one when a crumb carries one, and a chat has no "where it
/// lives" to offer, so a subtitle here would be a second line of chrome
/// with nothing in it.
#[test]
fn the_window_bar_and_the_pane_take_the_chats_name_from_one_expression() {
    fn probe() -> Element {
        let ctx = crate::state::use_app_ctx();
        let crumb = super::crumb(&ctx);
        let subtitled = crumb.subtitle.is_some();
        rsx! {
            p { class: "probe-title", "{crumb.title}" }
            p { class: "probe-sub", "{subtitled}" }
        }
    }
    let seed: fn(&crate::state::AppCtx) = |ctx| {
        let mut chat = ctx.chat;
        chat.set(ChatState {
            session_id: Some("s-1".to_owned()),
            title: "Rotate the tailnet certificate".to_owned(),
            ..ChatState::default()
        });
    };
    let crumbed = render_seeded(seed, probe);
    assert!(
        crumbed.contains("<p class=\"probe-title\">Rotate the tailnet certificate</p>"),
        "the crumb the window bar reads is not the chat's title: {crumbed}"
    );
    assert!(
        crumbed.contains("<p class=\"probe-sub\">false</p>"),
        "a chat crumb grew a subtitle, which the window bar would paint \
         as a second line about nothing: {crumbed}"
    );

    let html = render_seeded(seed, chat());
    assert!(
        html.contains("<h1 class=\"title ellipsis\">Rotate the tailnet certificate</h1>"),
        "the pane's own header is not the crumb's title, so the window \
         and the pane have started naming the chat differently: {}",
        &html[..html.len().min(400)]
    );
}

/// Every shape a transcript can hold, rendered as its own card. The
/// interesting part is not that four divs appear: it is that user text is
/// ESCAPED and assistant text is not. Both go through
/// `dangerous_inner_html`, so the day `escape_text` stops being applied
/// to what the user typed, a pasted `<script>` is a script.
#[test]
fn each_kind_of_transcript_entry_renders_as_its_own_card() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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

/// `crates/mock-goose-server`'s own edit, end to end: the shape a real
/// goose puts on the wire for a `developer__text_editor` call, through
/// `ToolCallUpdate::contents` and `ChatItem::Tool.contents`, to the card.
///
/// WHAT THIS USED TO RENDER is the reason it is worth a test rather than a
/// screenshot: `content_text` flattens a diff to `[diff: src/scheduler.rs]`
/// followed by the NEW side only, so an edit was a closed disclosure whose
/// contents were the file as it now stands — no deletions, no counts, and
/// nothing to say which of those lines the agent had touched.
#[test]
fn a_file_edit_is_a_diff_card_and_not_a_pre_full_of_new_text() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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
    // The title already names the file, so the card does not name it
    // twice.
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

/// The two claims a tool title never makes, and the one case where the
/// path has to be repeated: a call that edited more than one file.
///
/// `FileDiff` keeps `old_text` and `new_text` as `Option`s precisely so a
/// renderer can tell "did not exist" from "existed and was empty", and its
/// own comment says a renderer that wants to say "new file" needs that.
/// This is the only reader of that distinction in the workspace.
#[test]
fn a_new_file_and_a_deleted_one_say_which_they_are() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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
                        // Neither half: nothing to draw, and the card must
                        // not manufacture a row for it.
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

/// The card is a summary and the disclosure is the fallback, so the two
/// are coupled: an edit the row budget cut short keeps its `<pre>`, and so
/// does a call whose result was not all diffs.
#[test]
fn an_edit_the_card_had_to_cut_keeps_the_flat_output_beside_it() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
            // Every line different, so there is nothing to collapse and
            // the budget is what stops it.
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

/// A long unchanged run inside an edit collapses into the same band the
/// Diff screen draws — as prose rather than as a button, because there is
/// nothing in a transcript to press.
#[test]
fn an_edit_inside_a_long_file_collapses_what_did_not_change() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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

/// A photo sent with nothing to say is a real message, and an empty text
/// node under it still draws a line box — a blank strip below the
/// picture. So the text div is omitted rather than rendered empty.
#[test]
fn a_photo_sent_without_words_draws_no_empty_strip_under_it() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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

/// EXACTLY ONE LEADING MARK ON A TOOL ROW, whichever kind arrives.
///
/// The desktop's card opens with the mockups' accent word and the phone's
/// with a glyph, and the failure this pins is the one that shipped: the
/// sheet hid the glyph and the rule meant to replace it produced nothing,
/// so the row began with 38px of empty accent column. Two marks is the
/// other side of the same fault and is just as invisible — both are
/// `<span>`s in a flex row that would simply lay out.
///
/// It runs on the desktop shell, which is what `cargo test` builds here;
/// the `Shell::Mobile` half of
/// `a_tool_kind_has_a_word_only_when_the_word_says_something` is the other
/// side, and asserts the branch a phone binary takes.
#[test]
fn a_tool_row_carries_a_kind_word_or_a_glyph_and_never_both() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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
    assert!(
        html.contains("<span class=\"tool-kind\">shell</span>"),
        "the desktop tool card has no kind token, so a run of tool calls \
         has nothing to scan down and the 38px accent column the sheet \
         reserves is empty: {html}"
    );
    assert_eq!(
        html.matches("class=\"tool-kind\"").count(),
        1,
        "a kind with no word of its own was given one anyway, which puts \
         the wire's enum name in the loudest colour on the page: {html}"
    );
    assert_eq!(
        html.matches("class=\"tool-icon\"").count(),
        1,
        "the row that has no word did not fall back to the glyph, so the \
         desktop says less about that tool than the phone does: {html}"
    );
    // And the two never land on the same card.
    assert!(
        !html.contains("class=\"tool-kind\">shell</span><span class=\"tool-icon\""),
        "one card carries both marks: {html}"
    );
}

/// Four cards in a row push the reply they were in service of off the
/// top of the screen, so a settled run collapses to one line the reader
/// can open. The cards must still be inside it — a fold that dropped
/// them would be a transcript that quietly lost four tool calls.
#[test]
fn a_run_of_finished_tools_folds_into_one_openable_line() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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

/// The one time you want a run open is the time something in it went
/// wrong or is still going — which is exactly when folding it would hide
/// the only thing on screen worth reading.
#[test]
fn a_run_holding_a_failure_stays_open() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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

/// Folding one card gains nothing and costs a click, so a lone tool call
/// — and a run interrupted by a message — is rendered flat.
#[test]
fn a_single_tool_call_is_not_worth_folding() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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

/// A gap in a conversation is a fact about it — the difference between
/// "the agent answered that" and "you came back the next morning". The
/// mark is keyed to the index of the item AFTER the pause, so a mark that
/// stopped being placed would silently join two days into one thread.
#[test]
fn a_pause_in_the_conversation_is_marked_with_the_time_it_resumed() {
    let html = render_seeded(
        |ctx| {
            let mut chat = ctx.chat;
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
