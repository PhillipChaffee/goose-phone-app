use crate::code::review::{
    expand_diff_gap, mark_all_diff_reviewed, refresh_code_diff, reveal_removed_lines,
    toggle_diff_file, toggle_diff_reviewed, DiffFile, DiffState, DiffStatus,
};
use crate::code::CodeScreen;
use crate::diff::Block;
use crate::icons::Icon;
use crate::state::{use_app_ctx, AppCtx};
use dioxus::prelude::*;
use opencode_client::FileStatus;
use std::collections::HashMap;

fn diff_subtitle(ctx: &AppCtx) -> String {
    let diff = ctx.code.diff.read();
    let total = diff.files().len();
    let (added, removed) = diff.totals();
    if total == 0 {
        ctx.code.chat.read().title.clone()
    } else if total == 1 {
        format!("1 file · +{added} −{removed}")
    } else {
        format!("{total} files · +{added} −{removed}")
    }
}

#[component]
pub fn CodeDiffView() -> Element {
    let ctx = use_app_ctx();
    let diff = (ctx.code.diff)();
    let wrap = (ctx.code.diff_wrap)();

    let total = diff.files().len();
    let reviewed = diff.reviewed_file_count();
    let subtitle = diff_subtitle(&ctx);
    let percent = (reviewed * 100).checked_div(total).unwrap_or(0);
    let loading = matches!(diff.status, DiffStatus::Loading | DiffStatus::Refreshing);
    let show_empty = diff.status == DiffStatus::Ready && diff.files().is_empty();
    let cards = diff
        .files()
        .iter()
        .map(|file| render_diff_file(&ctx, &diff, file, wrap));

    rsx! {
        header { class: "topbar",
            button {
                class: "icon-btn back",
                onclick: move |_| {
                    let mut screen = ctx.code.screen;
                    screen.set(CodeScreen::ChatDetail);
                },
                Icon { name: "chevron-left" }
            }
            div { class: "titlegroup",
                h1 { class: "title ellipsis", "Review" }
                span { class: "subtitle ellipsis", "{subtitle}" }
            }
            div { class: "topbar-actions",
                button {
                    class: "icon-btn",
                    title: if wrap { "Scroll long lines instead of wrapping" } else { "Wrap long lines" },
                    "aria-pressed": "{wrap}",
                    onclick: move |_| {
                        let mut w = ctx.code.diff_wrap;
                        let next = !*w.peek();
                        w.set(next);
                    },
                    Icon { name: "wrap-text" }
                }
            }
        }

        main {
            class: "scroll diff",
            id: "code-diff-scroll",
            "data-refresh": "diff",
            "data-refreshing": "{loading}",
            if let DiffStatus::Failed(error) = &diff.status {
                p { class: "error-box", "{error}" }
                button { class: "btn", onclick: move |_| refresh_code_diff(&ctx), "Retry" }
            }
            if diff.status == DiffStatus::Loading {
                p { class: "empty", "Reading the working tree — waking the container if it was asleep…" }
            }
            if show_empty {
                p { class: "empty", "Nothing has changed on this branch yet." }
            }
            if total > 1 {
                div { class: "diff-progress",
                    span { class: "diff-progress-label", "{reviewed} of {total} files reviewed" }
                    if reviewed < total {
                        button {
                            class: "btn small secondary",
                            onclick: move |_| mark_all_diff_reviewed(&ctx),
                            "Mark all"
                        }
                    }
                }
                div { class: "diff-progress-track",
                    div { class: "diff-progress-fill", style: "width: {percent}%" }
                }
            }
            {cards}
        }
    }
}

pub(super) const DIFF_SEEN_TITLE: &str = "Reviewed — tap to unmark";

fn render_diff_file(ctx: &AppCtx, state: &DiffState, file: &DiffFile, wrap: bool) -> Element {
    let ctx = *ctx;
    let path = file.info.file.clone();
    let (dir, name) = crate::diff::split_path(&file.info.file);
    let (dir, name) = (dir.to_owned(), name.to_owned());
    let fingerprint = file.fingerprint;
    let seen = state.is_reviewed(file);
    let open = state.is_open(file);
    let binary = file.info.is_binary();
    let deleted = file.info.status == FileStatus::Deleted;

    let rows = if open {
        Some(diff_rows(&ctx, state, file))
    } else {
        None
    };

    rsx! {
        details {
            key: "{path}",
            class: "diff-file",
            open,
            summary {
                class: "diff-file-head",
                onclick: {
                    let path = path.clone();
                    move |e: Event<MouseData>| {
                        e.prevent_default();
                        toggle_diff_file(&ctx, &path);
                    }
                },
                div { class: "diff-path",
                    if !dir.is_empty() {
                        span { class: "diff-dir", "{dir}" }
                    }
                    span { class: "diff-name", "{name}" }
                }
                div { class: "diff-stat",
                    if binary {
                        span { class: "diff-badge", "binary" }
                    } else {
                        if deleted {
                            span { class: "diff-badge", "deleted" }
                        }
                        if file.info.status == FileStatus::Added {
                            span { class: "diff-badge", "added" }
                        }
                        span { class: "add", "+{file.info.additions}" }
                        span { class: "del", "−{file.info.deletions}" }
                    }
                }
                button {
                    class: "diff-seen",
                    "aria-pressed": "{seen}",
                    title: if seen { DIFF_SEEN_TITLE } else { "Mark reviewed" },
                    onclick: move |e: Event<MouseData>| {
                        e.stop_propagation();
                        e.prevent_default();
                        toggle_diff_reviewed(&ctx, &path, fingerprint);
                    },
                    span { class: "cbox",
                        if seen {
                            Icon { name: "check" }
                        }
                    }
                    span { "Viewed" }
                }
            }
            if open {
                div { class: if wrap { "diff-body" } else { "diff-body nowrap" },
                    {rows.into_iter().flatten()}
                }
            }
        }
    }
}

fn diff_rows(ctx: &AppCtx, state: &DiffState, file: &DiffFile) -> Vec<Element> {
    let ctx = *ctx;
    let path = file.info.file.clone();
    let view = state.view.get(&path);
    let no_expansions = HashMap::new();
    let expanded = view.map_or(&no_expansions, |v| &v.expanded);

    let mut rows: Vec<Element> = Vec::new();
    if file.info.is_binary() {
        rows.push(rsx! {
            p { key: "binary-{path}", class: "diff-note", "Binary file — not shown." }
        });
        return rows;
    }
    if file.info.status == FileStatus::Deleted && !view.is_some_and(|v| v.show_removed) {
        rows.push(rsx! {
            p { key: "deleted-{path}", class: "diff-note",
                "File deleted · {file.info.deletions} lines removed"
            }
        });
        rows.push(rsx! {
            button {
                key: "reveal-{path}",
                class: "diff-skip",
                onclick: {
                    let path = path.clone();
                    move |_| reveal_removed_lines(&ctx, &path)
                },
                span { class: "diff-skip-label", "Show removed lines" }
            }
        });
        return rows;
    }
    if file.lines.is_empty() {
        rows.push(rsx! {
            p { key: "empty-{path}", class: "diff-note", "No line changes — file metadata only." }
        });
        return rows;
    }

    let rendered = crate::diff::blocks(&file.lines, &file.gaps, expanded);
    for block in &rendered.blocks {
        match *block {
            Block::Rows { start, end } => {
                for (offset, line) in file.lines[start..end].iter().enumerate() {
                    let index = start + offset;
                    rows.push(rsx! {
                        div { key: "l{index}", class: "{line.row_class()}",
                            span { class: "diff-sign", "{line.sign()}" }
                            span { class: "diff-code", "{line.text}" }
                        }
                    });
                    if line.no_newline {
                        rows.push(rsx! {
                            p { key: "n{index}", class: "diff-note", "No newline at end of file" }
                        });
                    }
                }
            }
            Block::Gap { key, hidden, at } => rows.push(rsx! {
                button {
                    key: "g{key}",
                    class: "diff-skip",
                    onclick: {
                        let path = path.clone();
                        move |_| expand_diff_gap(&ctx, &path, key, hidden)
                    },
                    span { class: "diff-skip-label", "⋯ {hidden} unchanged lines" }
                    span { class: "diff-skip-at", "{at}" }
                }
            }),
        }
    }
    if rendered.dropped > 0 {
        rows.push(rsx! {
            p { key: "capped-{path}", class: "diff-note",
                if rendered.dropped_changes > 0 {
                    "{rendered.dropped} more lines, {rendered.dropped_changes} of them changes — too long to render in one screen."
                } else {
                    "{rendered.dropped} more unchanged lines — too long to render in one screen."
                }
            }
        });
    }
    rows
}
