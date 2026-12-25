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

/// The review screen: the session's cumulative diff, one collapsible band
/// per file.
///
/// **Unified, not split.** At 402px the two columns of a split view get
/// `(402 − 2×18 − 8) ÷ 2 = 179px`, about 24 monospace columns each.
/// `pub(crate) fn open_code_diff(` is 30 characters, so every real line wraps
/// on both sides — and to *different* heights on each side, which stops the
/// rows lining up. Lining the before and after up on one visual row is the
/// entire value of split view, so at this width it is not merely cramped, it
/// is self-defeating.
///
/// **Full width, and the only screen that is.** The scroller gives up the
/// page's gutter so each file's body can run edge to edge — 52 monospace
/// columns at 402pt where a card allowed 47 — while the head keeps that
/// gutter, because the head is chrome and the code is content. The soft-wrap
/// toggle is unaffected: a no-wrap body is still its own horizontal
/// scrollport, now one that starts at the screen's edge.
/// What the review screen counts under its own name.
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

/// One file's band: a head you can scan, and a body that folds away
/// independently of every other file's.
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

    // Only for a band that is actually showing them. Re-hunking every file on
    // every render meant a session touching twenty files paid for twenty
    // parses to display one — and <details open=false> does not render its
    // children, so the work was thrown away.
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
                // The native <summary> toggle is suppressed so `open` stays
                // the app's to decide: marking a file reviewed folds it, and
                // a DOM that had toggled itself would not hear about it.
                onclick: {
                    let path = path.clone();
                    move |e: Event<MouseData>| {
                        e.prevent_default();
                        toggle_diff_file(&ctx, &path);
                    }
                },
                // One line, GitLab's: chevron, path, counts, checkbox. The path
                // is the only thing that gives way — everything else is either
                // a fixed control or a number that cannot be shortened.
                //
                // The status badge rides in .diff-stat rather than in
                // .diff-path for two reasons. For a binary file the badge *is*
                // the stat — there are no counts — so putting it there keeps
                // every head the same three-part shape and the checkbox column
                // never moves down the list. And .diff-path's whole shrink
                // budget is promised to the filename by .diff-name's measured
                // max-width; an unshrinkable badge sharing that line would
                // overflow it.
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
                // A trailing control inside a row-sized target: it stops the
                // click reaching the summary, the same way the list's trash
                // button does (design rule 9).
                //
                // Labelled, not a bare circle: a checked circle beside a
                // filename is the app's word for "reviewed" and nothing on
                // screen says so, which is a thing to be learned rather than
                // read. This screen borrows its whole grammar from GitLab's
                // review view, and GitLab writes the word beside a plain box —
                // which is exactly what this is.
                //
                // A real checkbox, not a lone tick: unchecked is an empty box,
                // so the unreviewed state carries no checkmark at all. A bare
                // tick that is present either way is what this replaced — it
                // read as decoration rather than as a control with a state.
                //
                // The box is drawn by CSS and only the tick is an icon. Drawing
                // the box as an SVG too put its fill somewhere the contrast
                // audit cannot follow — it walks up for the first opaque
                // background, and an SVG fill is not one, so it compared the
                // white tick against the head behind it and called 3.48:1
                // 1.08:1. A CSS background is a background, and measures.
                //
                // The tick is absent rather than transparent when unchecked:
                // an element held at opacity 0 is still measured, and it has
                // nothing to be measured against.
                //
                // The word is a <span> rather than a bare text node because
                // the button is a flex container: a bare node becomes an
                // anonymous flex item, which the gap does reach but no rule
                // ever can. It needs no class — .diff-seen styles it.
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
            // Rendered only when open: a closed band costs nothing, which is
            // what keeps a twenty-file diff cheap.
            if open {
                div { class: if wrap { "diff-body" } else { "diff-body nowrap" },
                    {rows.into_iter().flatten()}
                }
            }
        }
    }
}

/// The contents of one file's body: rows, collapsed bands, and the notes
/// that stand in for a body there is no point rendering.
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
    // Nobody reviews a deletion line by line, and its patch is one `-` row
    // per line of the file that used to be there.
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
