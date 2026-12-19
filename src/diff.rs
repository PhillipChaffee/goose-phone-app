//! Turning `OpenCode`'s per-file patch into something reviewable on a phone.
//!
//! `GET /session/:id/diff` does not hand back hunks. `Snapshot.diffFull`
//! builds each patch with `jsdiff`'s `structuredPatch(..., { context:
//! Number.MAX_SAFE_INTEGER })`, which means **one hunk per file spanning the
//! whole file, with every unchanged line present as a context line**. A
//! three-line edit to a 1200-line file arrives as a 1204-line patch. That is
//! the reason the old `.diff-panel` was unreadable: it was not a raw blob by
//! accident, the server hands you the entire repo.
//!
//! So the work here is client-side re-hunking: parse the patch into numbered
//! lines, then decide which of them to show. Everything in this module is
//! pure — no Dioxus, no I/O — so it is unit-testable under
//! `cargo test --workspace`, which is where the parser's edge cases live.

use std::collections::HashMap;

/// Unchanged lines kept either side of a changed run.
pub(crate) const CONTEXT: usize = 3;

/// Lines a tap on a collapsed band reveals, split between its two ends.
///
/// Split rather than revealed from the top because a band sits *between* two
/// changes: you tap it to see the end of the one above or the start of the
/// one below, and one control that grows in both directions serves both
/// without adding a second target to a 402px row.
pub(crate) const EXPAND_STEP: usize = 20;

/// Ceiling on rows rendered for one file.
///
/// Re-hunking puts a typical file at 20–60 rows, so this only bites on a huge
/// *added* file — all `+`, nothing to collapse — which is exactly the case
/// that would otherwise stall the `WebView` for seconds.
pub(crate) const RENDER_CAP: usize = 800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineKind {
    Context,
    Add,
    Del,
}

/// One row of a patch, with the line numbers the collapsed bands need even
/// though no row displays one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiffLine {
    pub kind: LineKind,
    /// Number on the old side; 0 for an added line.
    pub old_no: u32,
    /// Number on the new side; 0 for a removed line.
    pub new_no: u32,
    pub text: String,
    /// The patch carried `\ No newline at end of file` after this line.
    pub no_newline: bool,
}

impl DiffLine {
    pub(crate) const fn changed(&self) -> bool {
        !matches!(self.kind, LineKind::Context)
    }

    /// The glyph in the sign column. This is the primary way a changed line
    /// is told apart: it survives greyscale, every form of colour blindness,
    /// and a screenshot pasted into a chat.
    pub(crate) const fn sign(&self) -> &'static str {
        match self.kind {
            LineKind::Context => " ",
            LineKind::Add => "+",
            LineKind::Del => "-",
        }
    }

    pub(crate) const fn row_class(&self) -> &'static str {
        match self.kind {
            LineKind::Context => "diff-line ctx",
            LineKind::Add => "diff-line add",
            LineKind::Del => "diff-line del",
        }
    }
}

/// A run of unchanged lines far enough from any change to be worth hiding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gap {
    /// Index of the run's first line. Also its identity in the expand map:
    /// it is derived from the parse, so revealing a band from its ends never
    /// moves the key out from under the state that tracks it.
    pub start: usize,
    pub len: usize,
}

/// What to render, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    /// Lines `start..end` shown as rows.
    Rows { start: usize, end: usize },
    /// A collapsed band standing in for `hidden` lines, the first of which is
    /// line `at` on the new side.
    Gap { key: usize, hidden: usize, at: u32 },
}

/// The blocks for one file, plus how many trailing lines the render cap ate.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Rendered {
    pub blocks: Vec<Block>,
    pub dropped: usize,
    /// How many of the dropped rows were actual changes rather than context.
    ///
    /// The cap fills in document order, so a file whose changes are scattered
    /// through it can exhaust the budget early and lose changes at the end.
    /// Saying "too long to render" would describe that as mere overflow; a
    /// reader needs to know the screen is hiding edits, not just lines.
    pub dropped_changes: usize,
}

/// Parse a unified patch into numbered lines.
///
/// Everything before the first `@@` is skipped rather than pattern-matched,
/// which is what lets one parser take both preambles in play: upstream's
/// `jsdiff` header (`Index:`, a rule of `=`, `--- <file>\t`, `+++ <file>\t`)
/// and the git-shaped `--- a/… +++ b/…` the personal-ai-setup mock writes.
pub(crate) fn parse(patch: &str) -> Vec<DiffLine> {
    let mut out: Vec<DiffLine> = Vec::new();
    let (mut old_no, mut new_no) = (0_u32, 0_u32);
    let mut in_hunk = false;

    for raw in patch.lines() {
        if let Some(header) = raw.strip_prefix("@@") {
            if let Some((old, new)) = hunk_start(header) {
                old_no = old;
                new_no = new;
            }
            in_hunk = true;
            continue;
        }
        if !in_hunk {
            continue;
        }
        // "\ No newline at end of file" is a note about the line above, not a
        // line of its own — and the patch emits it after *both* halves of a
        // changed last line, so it can land on either.
        if raw.starts_with('\\') {
            if let Some(last) = out.last_mut() {
                last.no_newline = true;
            }
            continue;
        }
        // Indexing at 1 is safe: every arm below matched a one-byte ASCII
        // prefix. An unrecognised prefix is treated as context and kept
        // whole, so a payload change degrades visibly instead of silently
        // dropping lines out of a review.
        let (kind, text) = match raw.as_bytes().first() {
            Some(b'+') => (LineKind::Add, &raw[1..]),
            Some(b'-') => (LineKind::Del, &raw[1..]),
            Some(b' ') => (LineKind::Context, &raw[1..]),
            _ => (LineKind::Context, raw),
        };
        let (old_at, new_at) = match kind {
            LineKind::Add => {
                new_no += 1;
                (0, new_no)
            }
            LineKind::Del => {
                old_no += 1;
                (old_no, 0)
            }
            LineKind::Context => {
                old_no += 1;
                new_no += 1;
                (old_no, new_no)
            }
        };
        out.push(DiffLine {
            kind,
            old_no: old_at,
            new_no: new_at,
            text: text.to_owned(),
            no_newline: false,
        });
    }
    out
}

/// The line numbers a `@@ -a,b +c,d @@` header starts at, as the number
/// *before* the first line of the hunk (so the walk above can pre-increment).
fn hunk_start(header: &str) -> Option<(u32, u32)> {
    let (mut old, mut new) = (None, None);
    for token in header.split_whitespace() {
        if let Some(rest) = token.strip_prefix('-') {
            if old.is_none() {
                old = start_of(rest);
            }
        } else if let Some(rest) = token.strip_prefix('+') {
            if new.is_none() {
                new = start_of(rest);
            }
        }
    }
    // An added file's header is `@@ -0,0 +1,N @@`: saturating, not
    // `- 1`, so the zero side stays at zero.
    Some((old?.saturating_sub(1), new?.saturating_sub(1)))
}

fn start_of(range: &str) -> Option<u32> {
    range.split(',').next()?.parse().ok()
}

/// The most cells the pairing walk below will allocate, as `old x new` lines.
///
/// The table is `(m + 1) * (n + 1)` `u32`s, so 250k cells is a megabyte and
/// bounds both the memory and the time — the walk is O(m x n) and a transcript
/// renders on the main thread. Past it there is nothing to pair: an edit that
/// replaces 500 lines with 500 different ones IS a rewrite, and the fallback
/// says exactly that, in the order a patch would.
const PAIR_BUDGET: usize = 250_000;

/// The two halves of a file edit, as the numbered rows [`parse`] produces from
/// a patch.
///
/// ACP's `{"type":"diff"}` carries `oldText` and `newText` — whole texts, not
/// hunks — so the client is where the pairing has to happen. `OpenCode` hands
/// back a patch and [`parse`] reads it; goose hands back both files and this
/// reads them. One [`DiffLine`] vocabulary either way, which is what lets
/// [`gaps`] and [`blocks`] collapse a transcript's edit card with the same code
/// that collapses the Diff screen.
///
/// PREFIX AND SUFFIX FIRST, then a pairing walk over what is left. Both halves
/// of an ACP diff are usually the WHOLE file — a three-line edit to a
/// 1200-line file arrives as two 1200-line strings — and trimming the matching
/// ends takes the O(m x n) walk from 1.4M cells to nine. It is also what keeps
/// the budget above from biting on anything but a genuine rewrite.
///
/// `str::lines` cannot tell `"a\n"` from `"a"`, so `no_newline` is `false` on
/// every row this produces. That is a recorded drop rather than an oversight:
/// the flag annotates one side's last line, and the wire gives no way to say
/// which side lost its newline when both texts are present. `parse` gets it
/// because a patch states it as a line of its own.
pub(crate) fn between(old: &str, new: &str) -> Vec<DiffLine> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();

    let head = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();
    // Bounded by what the head already took, so the two never overlap on a
    // file that is one repeated line.
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();

    let mut out = Vec::new();
    let (mut old_no, mut new_no) = (0_u32, 0_u32);
    for line in &old[..head] {
        push(&mut out, LineKind::Context, line, &mut old_no, &mut new_no);
    }

    let mid_old = &old[head..old.len() - tail];
    let mid_new = &new[head..new.len() - tail];
    if mid_old.len().saturating_mul(mid_new.len()) <= PAIR_BUDGET {
        pair(&mut out, mid_old, mid_new, &mut old_no, &mut new_no);
    } else {
        for line in mid_old {
            push(&mut out, LineKind::Del, line, &mut old_no, &mut new_no);
        }
        for line in mid_new {
            push(&mut out, LineKind::Add, line, &mut old_no, &mut new_no);
        }
    }

    for line in &old[old.len() - tail..] {
        push(&mut out, LineKind::Context, line, &mut old_no, &mut new_no);
    }
    out
}

/// One row, numbering the side or sides it belongs to.
///
/// The same arithmetic [`parse`] does inline. It is a function here because
/// three callers in [`between`] need it and a closure would have to hold two
/// `&mut` counters and the output vector at once.
fn push(out: &mut Vec<DiffLine>, kind: LineKind, text: &str, old_no: &mut u32, new_no: &mut u32) {
    let (old_at, new_at) = match kind {
        LineKind::Add => {
            *new_no += 1;
            (0, *new_no)
        }
        LineKind::Del => {
            *old_no += 1;
            (*old_no, 0)
        }
        LineKind::Context => {
            *old_no += 1;
            *new_no += 1;
            (*old_no, *new_no)
        }
    };
    out.push(DiffLine {
        kind,
        old_no: old_at,
        new_no: new_at,
        text: text.to_owned(),
        no_newline: false,
    });
}

/// Interleave two runs on their longest common subsequence.
///
/// The textbook table, filled from the end so the walk back out is forwards
/// and the rows come out in file order. `>=` at the tie rather than `>` is
/// what puts a deletion before the addition that replaces it, which is the
/// order every patch in the world is read in.
fn pair(out: &mut Vec<DiffLine>, old: &[&str], new: &[&str], old_no: &mut u32, new_no: &mut u32) {
    let (m, n) = (old.len(), new.len());
    let stride = n + 1;
    let mut table = vec![0_u32; (m + 1) * stride];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            table[i * stride + j] = if old[i] == new[j] {
                table[(i + 1) * stride + j + 1] + 1
            } else {
                table[(i + 1) * stride + j].max(table[i * stride + j + 1])
            };
        }
    }

    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        if old[i] == new[j] {
            push(out, LineKind::Context, old[i], old_no, new_no);
            i += 1;
            j += 1;
        } else if table[(i + 1) * stride + j] >= table[i * stride + j + 1] {
            push(out, LineKind::Del, old[i], old_no, new_no);
            i += 1;
        } else {
            push(out, LineKind::Add, new[j], old_no, new_no);
            j += 1;
        }
    }
    for line in &old[i..] {
        push(out, LineKind::Del, line, old_no, new_no);
    }
    for line in &new[j..] {
        push(out, LineKind::Add, line, old_no, new_no);
    }
}

/// The runs of unchanged lines worth collapsing.
///
/// A run of `2 * CONTEXT` or fewer is left alone: the band that would hide it
/// is itself a row, so hiding four lines behind it saves three and costs the
/// reader a tap.
pub(crate) fn gaps(lines: &[DiffLine]) -> Vec<Gap> {
    let mut keep = vec![false; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        if line.changed() {
            let lo = i.saturating_sub(CONTEXT);
            let hi = (i + CONTEXT + 1).min(lines.len());
            for slot in keep.iter_mut().take(hi).skip(lo) {
                *slot = true;
            }
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if keep[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < lines.len() && !keep[i] {
            i += 1;
        }
        if i - start > 2 * CONTEXT {
            out.push(Gap {
                start,
                len: i - start,
            });
        }
    }
    out
}

/// Lay a file out: rows, collapsed bands, and the render cap.
///
/// `expanded` maps a gap's `start` to how many of its lines the reader has
/// asked for; those are given back from the band's two ends, so the context
/// grows towards the changes either side of it.
pub(crate) fn blocks(
    lines: &[DiffLine],
    gaps: &[Gap],
    expanded: &HashMap<usize, usize>,
) -> Rendered {
    let mut blocks = Vec::new();
    let mut budget = RENDER_CAP;
    let mut cursor = 0_usize;

    for gap in gaps {
        let revealed = expanded.get(&gap.start).copied().unwrap_or(0).min(gap.len);
        let top = revealed.div_ceil(2);
        let hidden_start = gap.start + top;
        let hidden_end = gap.start + gap.len - (revealed - top);
        if hidden_end <= hidden_start {
            continue; // fully revealed: its lines fall into the run around it
        }
        take_rows(&mut blocks, &mut cursor, hidden_start, &mut budget);
        if budget == 0 {
            break;
        }
        blocks.push(Block::Gap {
            key: gap.start,
            hidden: hidden_end - hidden_start,
            at: lines[hidden_start].new_no,
        });
        cursor = hidden_end;
    }
    take_rows(&mut blocks, &mut cursor, lines.len(), &mut budget);

    Rendered {
        blocks,
        dropped: lines.len() - cursor,
        dropped_changes: lines[cursor..]
            .iter()
            .filter(|l| l.kind != LineKind::Context)
            .count(),
    }
}

fn take_rows(out: &mut Vec<Block>, cursor: &mut usize, end: usize, budget: &mut usize) {
    if end <= *cursor {
        return;
    }
    let take = (end - *cursor).min(*budget);
    if take > 0 {
        out.push(Block::Rows {
            start: *cursor,
            end: *cursor + take,
        });
        *cursor += take;
        *budget -= take;
    }
}

/// How much of a band one tap gives back. A band worth two steps or less
/// opens in one, rather than making the reader tap twice for 30 lines.
pub(crate) const fn expand_to(revealed: usize, hidden: usize) -> usize {
    if hidden <= 2 * EXPAND_STEP {
        revealed + hidden
    } else {
        revealed + EXPAND_STEP
    }
}

/// FNV-1a over a patch, so "reviewed" can be pinned to the exact bytes that
/// were reviewed: the agent touching the file again changes the patch and
/// the mark clears itself, which is the rule `GitHub`'s "Viewed" checkbox
/// uses.
///
/// Hand-rolled rather than `DefaultHasher` because this is persisted in
/// `CodeCache` and has to survive an app restart — `DefaultHasher`'s output
/// is explicitly not stable across releases.
pub(crate) fn fingerprint(patch: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in patch.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Split a path into the part that may be truncated and the part that may
/// not — the filename is what a reader scans for, the directory is context.
pub(crate) fn split_path(path: &str) -> (&str, &str) {
    path.rfind('/')
        .map_or(("", path), |i| (&path[..=i], &path[i + 1..]))
}

#[cfg(test)]
mod tests;
