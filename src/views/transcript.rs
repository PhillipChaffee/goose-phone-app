//! Transcript cards and tool groups shared by Chats and Code.

use dioxus::prelude::*;
use goose_acp_client::ToolCallContent;

use crate::chats::sessions::Delivery;
use crate::diff::{Block, DiffLine, LineKind};
use crate::icons::Icon;
use crate::markdown;
use crate::state::ChatItem;
use crate::views::attach::attachment_list;

/// Render a whole transcript, folding runs of tool calls into one line.
///
/// An agent that reads four files and runs a command produces five cards in
/// a row, and the reply they were in service of scrolls off the top. A run is
/// collapsed to a single summary the reader can open — unless something in it
/// failed or is still going, in which case it stays open, because that is
/// exactly when you want to see it.
pub(crate) fn render_transcript(items: &[ChatItem], marks: &[(usize, i64)]) -> Element {
    transcript_with_delivery(items, marks, &[])
}

/// Render the Goose delivery annotations at their original item positions.
pub(super) fn transcript_with_delivery(
    items: &[ChatItem],
    marks: &[(usize, i64)],
    deliveries: &[(usize, Delivery)],
) -> Element {
    let mut out: Vec<Element> = Vec::new();
    let mut deliveries = deliveries.iter().peekable();
    let mut i = 0;
    while i < items.len() {
        for (at, secs) in marks.iter().filter(|(at, _)| *at == i) {
            let label = clock_label(*secs);
            out.push(rsx! {
                div { key: "mark-{at}", class: "timemark", span { "{label}" } }
            });
        }
        if !matches!(items[i], ChatItem::Tool { .. }) {
            out.push(item_card(i, &items[i]));
            if let Some((_, Delivery::Refused)) = deliveries.next_if(|(index, _)| *index == i) {
                out.push(rsx! {
                    p { key:"refused-{i}", class:"error-box warn", "Message refused." }
                });
            }
            i += 1;
            continue;
        }
        let count = items[i..]
            .iter()
            .take_while(|item| matches!(item, ChatItem::Tool { .. }))
            .count();
        append_tool_run(&mut out, i, &items[i..i + count]);
        i += count;
    }
    rsx! { {out.into_iter()} }
}

/// An unfinished tool keeps its whole adjacent group open.
fn completed_run(items: &[ChatItem]) -> usize {
    items
        .iter()
        .take_while(|item| matches!(item, ChatItem::Tool { status, .. } if status == "completed"))
        .count()
}

fn append_tool_run(out: &mut Vec<Element>, start: usize, run: &[ChatItem]) {
    let cards = run
        .iter()
        .enumerate()
        .map(|(offset, item)| item_card(start + offset, item));
    if run.len() >= 2 && completed_run(run) == run.len() {
        let summary = tool_run_summary(run);
        out.push(rsx! {
            details { key: "run-{start}", class: "tool-run",
                summary { "{summary}" }
                {cards}
            }
        });
    } else {
        out.extend(cards);
    }
}

/// Wall-clock "HH:MM" for a mark. Local time is not available without a
/// timezone database, so this is UTC — which is what the servers log in too,
/// and the mark exists to say "there was a gap here", not to be a clock.
pub(super) fn clock_label(secs: i64) -> String {
    let mins = secs.div_euclid(60);
    format!(
        "{:02}:{:02}",
        mins.div_euclid(60).rem_euclid(24),
        mins.rem_euclid(60)
    )
}

/// "Used 4 tools" plus what they were, when they were all the same thing.
pub(super) fn tool_run_summary(run: &[ChatItem]) -> String {
    let mut kinds: Vec<&str> = run
        .iter()
        .filter_map(|it| match it {
            ChatItem::Tool { kind, .. } => Some(kind.as_str()),
            _ => None,
        })
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    let n = run.len();
    match kinds.as_slice() {
        [one] => tool_kind_phrase(one, n).map_or_else(
            || format!("Used {n} tools"),
            |phrase| format!("Used {n} tools · {phrase}"),
        ),
        _ => format!("Used {n} tools"),
    }
}

/// What a run of `n` tools of one kind DID, or `None` when the kind names no
/// tool.
///
/// With no name, the summary falls back to a count. "Used 2 tools" is the sentence a
/// mixed run gets, and a run whose one kind is not a name is in exactly that
/// position — it has a count and nothing else that is true.
///
/// THE KIND THAT IS NOT A NAME IS `other`, and it arrives by two routes.
/// `src/chats/transcript.rs` manufactures it — `call.kind.clone().unwrap_or_else(|| "other"
/// .to_string())` — when the wire carries no kind at all, which is what a real
/// goose does for an `extensionmanager` call; and base ACP's own `ToolKind`
/// enum has `other` as its catch-all, so a server can send the string too. Both
/// routes mean "none of the above". Neither is a tool, and the fallback arm
/// below printed whichever one arrived as though it were: **"Used 2 tools ·
/// other x2"**, which is the app quoting its own placeholder back at the
/// reader in a line every other kind answers in the app's voice ("read 3
/// files", "ran 2 searches"). The empty string is the same claim written a
/// third way — a transcript cached by an older build could hold one — and gets
/// the same answer.
///
/// UNREACHABLE FROM THE WHOLE LOCAL STACK, which is why a screenshot was the
/// first sighting: `crates/mock-goose-server` sends `"kind":"execute"` on every
/// call it emits and `src/code/mod.rs` hard-codes the same, so nothing here can
/// produce a kind-less tool call. The tests below are the only thing that can.
///
/// A KIND THIS APP HAS NEVER HEARD OF IS STILL REPORTED, because a goose that
/// grows a tool should not make the fold lie about it — but it is reported as a
/// word and not as a wire enum. `switch_mode` is a real `ToolKind` with no
/// phrase of its own, and `switch_mode x2` reads as debug output for the reason
/// [`tool_status_label`] gives about `IN_PROGRESS`; underscores come out there
/// and they come out here.
pub(super) fn tool_kind_phrase(kind: &str, n: usize) -> Option<String> {
    let plural = if n == 1 { "" } else { "s" };
    Some(match kind {
        "execute" => format!("ran {n} command{plural}"),
        "read" => format!("read {n} file{plural}"),
        "edit" => format!("edited {n} file{plural}"),
        "search" => format!("ran {n} search{}", if n == 1 { "" } else { "es" }),
        "fetch" => format!("fetched {n} URL{plural}"),
        "other" | "" => return None,
        other => format!("{} x{n}", other.replace('_', " ")),
    })
}

/// One transcript item, keyed by its position, for [`render_transcript`] and
/// only for it.
///
/// The key is here rather than inside [`TranscriptItem`] because a key is a
/// statement about SIBLINGS — it tells the fragment diff which of last frame's
/// nodes this one continues — and the siblings are the time
/// marks and the folded runs this function's caller interleaves. Putting the
/// index on the component's props instead would be a different thing entirely
/// and a worse one: inserting an item at the front would renumber every item
/// after it, so every card's props would differ and nothing would be memoised.
/// The index decides IDENTITY here and content decides EQUALITY there, which is
/// exactly the split dioxus's keyed diff wants.
fn item_card(index: usize, item: &ChatItem) -> Element {
    rsx! {
        TranscriptItem { key: "{index}", item: item.clone() }
    }
}

/// ONE CARD, AND ITS OWN COMPONENT SO AN APPENDED TOKEN DOES NOT RE-PARSE THE
/// CONVERSATION.
///
/// The Code tab reaches this through the same [`render_transcript`]
/// (`src/views/code/chat.rs`), so both transcripts are this.
///
/// `push_chunk` (`src/chats/transcript.rs`) appends a streamed chunk to the trailing
/// bubble inside a `chat.write()`, which marks the signal dirty; the item COUNT
/// does not even change. That re-ran [`render_transcript`], which called this
/// for every item — and this calls `markdown::to_html` on every Assistant and
/// every Thought. It was a plain `fn` called in a loop inside one component's
/// body, so dioxus's props memo had nothing to hold: it memoises COMPONENTS,
/// and there were none here.
///
/// As a component with `ChatItem` by value it has something to hold, because
/// `ChatItem` already derives `Clone, PartialEq, Eq` for the Code tab's
/// on-device cache. Measured, dev profile, best of 32 renders on a mounted
/// `VirtualDom`, a chunk landing on the trailing bubble of a transcript of this
/// repo's own markdown split into paragraph-sized items: **12.49 ms → 4.63 ms
/// at 600 items**, 4.14 → 1.57 at 200, 0.98 → 0.48 at 50. Instrumented over the
/// same run, the count that says what happened: **one** item body runs per
/// chunk at every one of those sizes, where all of them used to.
///
/// TWO THINGS THAT SURVIVED THE MEASUREMENT, and both are worth having in
/// writing.
///
/// The per-render clone is NOT the memcpy #316 called it — `ChatItem` is made
/// of `String`s, so it is a heap allocation per item — and it is also not the
/// cost. Cloning all 600 items and comparing all 600 for equality, which is
/// exactly what building and memoising this component's props does, is
/// **0.055 ms**: about one part in eighty of the frame it sits in.
///
/// So the 4.63 ms that is left is not the parse and not the props. It is
/// [`render_transcript`] rebuilding six hundred `rsx!` nodes and dioxus keyed-
/// diffing them, every frame, to hand back a list whose last entry is the only
/// one that changed. That is the next thing to take, and it is a different
/// change from this one.
///
/// IT DOES NOT MAKE THE GROWING BUBBLE FREE either. Appending to a 40 KB
/// assistant message still re-parses 40 KB — that item's props really did
/// change. What it takes out of every frame is the other 599.
///
/// WHAT MAKES THE MOVE SAFE is that this markup is already pinned as text: 26
/// calls to `crate::testkit::render_seeded` in this file's test module read the
/// rendered HTML back as a string. A Dioxus `#[component]` emits its returned
/// nodes with no wrapper element, so a correct refactor changes no bytes and
/// all of them pass unedited — and `docs/gallery-states.json` is the second
/// net.
#[component]
fn TranscriptItem(item: ChatItem) -> Element {
    match &item {
        ChatItem::User { text, attachments } => {
            let html = markdown::escape_text(text);
            rsx! {
                div { class: "bubble user",
                    if !attachments.is_empty() {
                        {attachment_list(attachments)}
                    }
                    // An empty text node still draws a line box, which is a
                    // blank strip under a photo sent with nothing to say.
                    if !text.is_empty() {
                        div { class: "bubble-text", dangerous_inner_html: "{html}" }
                    }
                }
            }
        }
        ChatItem::Assistant { text, .. } => {
            let html = markdown::to_html(text);
            rsx! {
                div { class: "bubble assistant",
                    div { class: "md", dangerous_inner_html: "{html}" }
                }
            }
        }
        ChatItem::Thought { text, .. } => {
            let html = markdown::to_html(text);
            rsx! {
                details { class: "thought",
                    summary { "Thinking" }
                    div { class: "md", dangerous_inner_html: "{html}" }
                }
            }
        }
        ChatItem::Tool {
            title,
            kind,
            status,
            output,
            contents,
            ..
        } => {
            let icon = tool_icon(kind);
            let edits = tool_edits(contents, title);
            let counts = edit_counts(&edits);
            // THE FLAT `<pre>` GOES AWAY EXACTLY WHEN THE CARD HAS ALREADY
            // DRAWN EVERYTHING, and not one case earlier. `output` for an edit
            // is `content_text`'s `[diff: src/scheduler.rs]` followed by the
            // NEW side — the same bytes the slab above it is now showing in
            // colour, and showing them twice is the transcript arguing with
            // itself. Three conditions, each of which is a way for the card to
            // be an incomplete account of the result: no edit was drawn, some
            // content entry was not a diff (a text block, a terminal), or a
            // row budget cut one of them short. In all three the disclosure is
            // the fallback and stays.
            let drawn_it_all = !edits.is_empty()
                && edits.len() == contents.len()
                && edits.iter().all(|edit| edit.cut == 0);
            let has_output = !output.is_empty() && !drawn_it_all;
            rsx! {
                div { class: "tool status-{status}",
                    div { class: "tool-head",
                        span { class: "tool-icon", Icon { name: "{icon}" } }
                        span { class: "tool-title", "{title}" }
                        // `.diff-stat` and its two children are the Diff
                        // screen's own head counts, unchanged: `flex-shrink:
                        // 0` so a number never ellipsises (`+12…` is a number
                        // that lies), `--text-success` / `--text-danger` at
                        // weight 600, and the same U+2212 minus the review
                        // screen sets. It sits between the title and the
                        // status because the title is the only shrinkable item
                        // in this row and both of the others are counts of
                        // what the tool did.
                        if let Some((add, del)) = counts {
                            span { class: "diff-stat",
                                span { class: "add", "+{add}" }
                                span { class: "del", "\u{2212}{del}" }
                            }
                        }
                        span { class: "tool-status", "{tool_status_label(status)}" }
                    }
                    if !edits.is_empty() {
                        div { class: "diff-body", {edit_rows(&edits).into_iter()} }
                    }
                    if has_output {
                        details { class: "tool-output",
                            summary { "Output" }
                            pre { "{output}" }
                        }
                    }
                }
            }
        }
    }
}

/// The most source rows one edit card draws.
///
/// The Diff screen's own ceiling is [`crate::diff::RENDER_CAP`] at 800, and it
/// is a ceiling for a different object: that screen IS the diff, and 800 rows
/// there is a long scroll on a page whose only job is to be scrolled. This is a
/// card in a conversation, between the thing that asked for the edit and the
/// thing the agent said afterwards, and a 200-row card is a transcript nobody
/// can get past. 60 clears an ordinary edit whole — the collapse below has
/// already taken the unchanged runs out — and what it cuts, it says it cut.
const CARD_ROWS: usize = 60;

/// One file edit out of a tool call's structured contents, laid out.
struct Edit {
    /// The caption over the slab, when the card owes the reader one.
    note: Option<String>,
    /// Every row of the edit, in file order.
    lines: Vec<DiffLine>,
    /// The runs to draw and the bands that stand in for the rest, after
    /// [`CARD_ROWS`].
    blocks: Vec<Block>,
    /// Rows neither drawn nor stood in for by a band.
    cut: usize,
}

/// The file edits in a tool call's result, as rows to draw.
///
/// THE HEAD IS THE CARD'S HEAD AND THERE IS NOT A SECOND ONE. The mockups draw
/// an edit with a header carrying the path; this card already has a header
/// carrying the path, because `ChatItem::Tool.title` for a real goose edit is
/// `edit: src/scheduler.rs`. Repeating it would print the path twice on every
/// edit in the transcript. So the caption is conditional and the condition is
/// stated rather than guessed: it appears when the title does NOT already
/// contain the path, when one call edited more than one file, and always for
/// the two claims a title never makes — a file that did not exist before and a
/// file that does not exist after.
///
/// THOSE TWO ARE WHY [`goose_acp_client::FileDiff`] KEEPS ITS `Option`s. Its
/// own comment says it: `old_text: None` is a file that did not exist, which is
/// a different claim from `Some("")` — a file that existed and was empty — and
/// a renderer that wants to say "new file" has to be able to tell them apart.
/// This is that renderer, and the match below is the first thing in the
/// workspace that reads the distinction.
fn tool_edits(contents: &[ToolCallContent], title: &str) -> Vec<Edit> {
    let files: Vec<_> = contents
        .iter()
        .filter_map(|entry| match entry {
            ToolCallContent::Diff(file) => Some(file),
            _ => None,
        })
        .collect();
    let expanded = std::collections::HashMap::new();
    files
        .iter()
        .filter_map(|file| {
            // Neither half means nothing to draw at all — `{"type":"diff"}`
            // with only a path, which `content_text` renders as `[diff: file]`
            // and which the disclosure is still the right home for.
            let lines = crate::diff::between(
                file.old_text.as_deref().unwrap_or_default(),
                file.new_text.as_deref().unwrap_or_default(),
            );
            if lines.is_empty() {
                return None;
            }
            let path = file.display_path();
            let note = match (&file.old_text, &file.new_text) {
                (None, Some(_)) => Some(format!("New file {path}")),
                (Some(_), None) => Some(format!("Deleted {path}")),
                _ if files.len() > 1 || !title.contains(path) => Some(format!("Edited {path}")),
                _ => None,
            };

            // The Diff screen's collapse, with no expansion state: a
            // transcript card has no band to tap, so every gap stays shut and
            // says how much it is holding.
            let rendered = crate::diff::blocks(&lines, &crate::diff::gaps(&lines), &expanded);
            let mut blocks = Vec::new();
            let mut budget = CARD_ROWS;
            let mut covered = 0_usize;
            for block in rendered.blocks {
                if budget == 0 {
                    break;
                }
                match block {
                    Block::Rows { start, end } => {
                        let take = (end - start).min(budget);
                        blocks.push(Block::Rows {
                            start,
                            end: start + take,
                        });
                        budget -= take;
                        covered += take;
                    }
                    Block::Gap { hidden, .. } => {
                        blocks.push(block);
                        covered += hidden;
                    }
                }
            }
            let cut = lines.len() - covered;
            Some(Edit {
                note,
                lines,
                blocks,
                cut,
            })
        })
        .collect()
}

/// `(additions, deletions)` over every edit in one tool call, or `None` when
/// the call edited nothing.
///
/// Counted off the rows that were BUILT and not the rows that are DRAWN, which
/// is the only way the head can be true: [`CARD_ROWS`] cuts a long edit short
/// and a count taken after that cut would under-report the change it is
/// summarising. The line that says something was cut is the card's, not the
/// head's.
fn edit_counts(edits: &[Edit]) -> Option<(usize, usize)> {
    if edits.is_empty() {
        return None;
    }
    let count = |kind: LineKind| {
        edits
            .iter()
            .flat_map(|edit| edit.lines.iter())
            .filter(|line| line.kind == kind)
            .count()
    };
    Some((count(LineKind::Add), count(LineKind::Del)))
}

/// Every row of every edit on one card, in one slab.
///
/// ONE `.diff-body` FOR THE WHOLE CALL rather than one per file. Two slabs
/// abutting inside a card with no rule between them read as one slab with a
/// seam, and the caption each edit already carries is a better separator than
/// a second border.
fn edit_rows(edits: &[Edit]) -> Vec<Element> {
    let mut rows: Vec<Element> = Vec::new();
    for (e, edit) in edits.iter().enumerate() {
        if let Some(note) = edit.note.clone() {
            rows.push(rsx! {
                p { key: "c{e}", class: "diff-note", "{note}" }
            });
        }
        for block in &edit.blocks {
            match *block {
                Block::Rows { start, end } => {
                    for (offset, line) in edit.lines[start..end].iter().enumerate() {
                        let index = start + offset;
                        rows.push(rsx! {
                            div { key: "l{e}-{index}", class: "{line.row_class()}",
                                span { class: "diff-sign", "{line.sign()}" }
                                span { class: "diff-code", "{line.text}" }
                            }
                        });
                    }
                }
                // A `<p>` and not the Diff screen's `<button>`: there is
                // nothing here to press. `.diff-skip` is a control that reveals
                // what it hides, and a control that does nothing is worse than
                // the sentence it would have been.
                // And the band's `at` — the new-side line number it resumes
                // at, which that screen right-aligns in `.diff-skip-at` — is
                // dropped rather than run into the sentence. It is an anchor
                // for a reader working through a file, and nobody works through
                // a file inside a chat bubble; set as prose it read
                // `27 unchanged lines · 1`, which is a number with nothing
                // saying what it counts.
                Block::Gap { key, hidden, .. } => rows.push(rsx! {
                    p { key: "g{e}-{key}", class: "diff-note", "⋯ {hidden} unchanged lines" }
                }),
            }
        }
        if edit.cut > 0 {
            rows.push(rsx! {
                p { key: "x{e}", class: "diff-note",
                    "⋯ {edit.cut} more lines — too long to render in a transcript card."
                }
            });
        }
    }
    rows
}

/// Human wording for a tool's status.
///
/// The two backends speak different vocabularies — ACP emits
/// `pending`/`in_progress`/`completed`/`failed`, `OpenCode` emits
/// `pending`/`running`/`completed`/`error` — and neither is UI copy. The
/// class name still carries the raw value, so the colour rules keep working
/// on both. Anything unrecognised is tidied rather than dropped: a backend
/// that grows a new state shows that state instead of nothing.
pub(crate) fn tool_status_label(status: &str) -> String {
    match status {
        "pending" => "Queued".to_owned(),
        "in_progress" | "running" => "Running".to_owned(),
        "completed" => "Done".to_owned(),
        "failed" | "error" => "Failed".to_owned(),
        other => {
            let mut words = other.replace('_', " ");
            if let Some(first) = words.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            words
        }
    }
}

/// Icon name for a tool kind. These were emoji; see `crate::icons` for why
/// they are not any more.
pub(crate) fn tool_icon(kind: &str) -> &'static str {
    match kind {
        "execute" => "terminal",
        "read" => "file",
        "edit" => "pencil",
        "delete" => "trash",
        "move" => "package",
        "search" => "search",
        "fetch" => "globe",
        "think" => "think",
        _ => "wrench",
    }
}

#[cfg(test)]
mod tests;
