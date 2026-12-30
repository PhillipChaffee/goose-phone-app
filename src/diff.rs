use std::collections::HashMap;

pub(crate) const CONTEXT: usize = 3;

pub(crate) const EXPAND_STEP: usize = 20;

pub(crate) const RENDER_CAP: usize = 800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineKind {
    Context,
    Add,
    Del,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiffLine {
    pub kind: LineKind,
    pub old_no: u32,
    pub new_no: u32,
    pub text: String,
    pub no_newline: bool,
}

impl DiffLine {
    pub(crate) const fn changed(&self) -> bool {
        !matches!(self.kind, LineKind::Context)
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gap {
    pub start: usize,
    pub len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Rows { start: usize, end: usize },
    Gap { key: usize, hidden: usize, at: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Rendered {
    pub blocks: Vec<Block>,
    pub dropped: usize,
    pub dropped_changes: usize,
}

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
        } else if in_hunk {
            push_patch_line(&mut out, raw, &mut old_no, &mut new_no);
        }
    }
    out
}

fn push_patch_line(out: &mut Vec<DiffLine>, raw: &str, old_no: &mut u32, new_no: &mut u32) {
    if raw.starts_with('\\') {
        if let Some(last) = out.last_mut() {
            last.no_newline = true;
        }
        return;
    }

    let (kind, text) = match raw.as_bytes().first() {
        Some(b'+') => (LineKind::Add, &raw[1..]),
        Some(b'-') => (LineKind::Del, &raw[1..]),
        Some(b' ') => (LineKind::Context, &raw[1..]),
        _ => (LineKind::Context, raw),
    };
    push(out, kind, text, old_no, new_no);
}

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
    Some((old?.saturating_sub(1), new?.saturating_sub(1)))
}

fn start_of(range: &str) -> Option<u32> {
    range.split(',').next()?.parse().ok()
}

const PAIR_BUDGET: usize = 250_000;

pub(crate) fn between(old: &str, new: &str) -> Vec<DiffLine> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();

    let head = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();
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

fn suffix_lengths(old: &[&str], new: &[&str]) -> Vec<u32> {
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
    table
}

fn pair(out: &mut Vec<DiffLine>, old: &[&str], new: &[&str], old_no: &mut u32, new_no: &mut u32) {
    let (m, n) = (old.len(), new.len());
    let stride = n + 1;
    let table = suffix_lengths(old, new);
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
            continue;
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

pub(crate) const fn expand_to(revealed: usize, hidden: usize) -> usize {
    if hidden <= 2 * EXPAND_STEP {
        revealed + hidden
    } else {
        revealed + EXPAND_STEP
    }
}

pub(crate) fn fingerprint(patch: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in patch.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) fn split_path(path: &str) -> (&str, &str) {
    path.rfind('/')
        .map_or(("", path), |i| (&path[..=i], &path[i + 1..]))
}

#[cfg(test)]
mod alignment;

#[cfg(test)]
mod tests;
