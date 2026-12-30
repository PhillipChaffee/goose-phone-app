use dioxus::prelude::*;
use goose_acp_client::ToolCallContent;

use crate::chats::sessions::Delivery;
use crate::diff::{Block, DiffLine, LineKind};
use crate::icons::Icon;
use crate::markdown;
use crate::state::ChatItem;
use crate::views::attach::attachment_list;

pub(crate) fn render_transcript(items: &[ChatItem], marks: &[(usize, i64)]) -> Element {
    transcript_with_delivery(items, marks, &[])
}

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

pub(super) fn clock_label(secs: i64) -> String {
    let mins = secs.div_euclid(60);
    format!(
        "{:02}:{:02}",
        mins.div_euclid(60).rem_euclid(24),
        mins.rem_euclid(60)
    )
}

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

fn item_card(index: usize, item: &ChatItem) -> Element {
    rsx! {
        TranscriptItem { key: "{index}", item: item.clone() }
    }
}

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
            let drawn_it_all = !edits.is_empty()
                && edits.len() == contents.len()
                && edits.iter().all(|edit| edit.cut == 0);
            let has_output = !output.is_empty() && !drawn_it_all;
            rsx! {
                div { class: "tool status-{status}",
                    div { class: "tool-head",
                        span { class: "tool-icon", Icon { name: "{icon}" } }
                        span { class: "tool-title", "{title}" }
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

const CARD_ROWS: usize = 60;

struct Edit {
    note: Option<String>,
    lines: Vec<DiffLine>,
    blocks: Vec<Block>,
    cut: usize,
}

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
