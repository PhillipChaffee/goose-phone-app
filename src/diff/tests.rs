use super::{
    between, blocks, fingerprint, gaps, parse, split_path, Block, DiffLine, Gap, LineKind,
    PAIR_BUDGET, RENDER_CAP,
};
use std::collections::HashMap;

/// Byte-exact `jsdiff@8.0.2` `formatPatch` output, which is what
/// `Snapshot.diffFull` produces: four header lines, then one hunk.
const JSDIFF: &str = "Index: src/app.ts\n\
        ===================================================================\n\
        --- src/app.ts\t\n\
        +++ src/app.ts\t\n\
        @@ -1,5 +1,6 @@\n\
        \x20line one\n\
        -line two\n\
        +CHANGED\n\
        \x20line three\n\
        \x20line four\n\
        \x20line five\n\
        +line six\n";

/// What the personal-ai-setup mock server writes: a git-shaped preamble
/// and a short hunk. Different header, same parser.
const GIT_SHAPED: &str = "--- a/README.md\n\
        +++ b/README.md\n\
        @@ -1 +1,3 @@\n\
        -old\n\
        +new line one\n\
        +new line two\n\
        +new line three\n";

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

fn kinds(lines: &[DiffLine]) -> Vec<LineKind> {
    lines.iter().map(|l| l.kind).collect()
}

#[test]
fn skips_the_jsdiff_preamble_and_numbers_both_sides() {
    let lines = parse(JSDIFF);
    assert_eq!(
        kinds(&lines),
        vec![
            LineKind::Context,
            LineKind::Del,
            LineKind::Add,
            LineKind::Context,
            LineKind::Context,
            LineKind::Context,
            LineKind::Add,
        ]
    );
    assert_eq!(lines[0].text, "line one");
    // The removed line keeps its old number and has no new one; the
    // added line the other way round.
    assert_eq!((lines[1].old_no, lines[1].new_no), (2, 0));
    assert_eq!((lines[2].old_no, lines[2].new_no), (0, 2));
    // Context after the change is numbered differently on each side.
    assert_eq!((lines[3].old_no, lines[3].new_no), (3, 3));
    assert_eq!((lines[6].old_no, lines[6].new_no), (0, 6));
}

#[test]
fn takes_a_git_shaped_preamble_too() {
    let lines = parse(GIT_SHAPED);
    assert_eq!(
        kinds(&lines),
        vec![LineKind::Del, LineKind::Add, LineKind::Add, LineKind::Add]
    );
    assert_eq!(lines[0].text, "old");
    assert_eq!(lines[3].new_no, 3);
}

#[test]
fn an_added_file_starts_the_new_side_at_one() {
    let lines = parse("@@ -0,0 +1,2 @@\n+first\n+second\n");
    assert_eq!(lines[0].new_no, 1);
    assert_eq!(lines[1].new_no, 2);
    assert_eq!(lines[0].old_no, 0);
}

#[test]
fn a_deleted_file_starts_the_old_side_at_one() {
    let lines = parse("@@ -1,2 +0,0 @@\n-first\n-second\n");
    assert_eq!((lines[0].old_no, lines[0].new_no), (1, 0));
    assert_eq!((lines[1].old_no, lines[1].new_no), (2, 0));
}

#[test]
fn no_newline_marker_annotates_rather_than_becoming_a_row() {
    let lines = parse(
        "@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n",
    );
    assert_eq!(lines.len(), 2);
    assert!(lines[0].no_newline);
    assert!(lines[1].no_newline);
}

#[test]
fn an_empty_context_line_is_a_line() {
    // jsdiff writes a bare " " for an unchanged empty line; some tools
    // strip the trailing space and write nothing at all.
    let lines = parse("@@ -1,3 +1,3 @@\n a\n\n-b\n+c\n");
    assert_eq!(kinds(&lines)[..2], [LineKind::Context, LineKind::Context]);
    assert_eq!(lines[1].text, "");
}

#[test]
fn a_patch_with_no_hunk_yields_nothing() {
    assert!(parse("").is_empty());
    assert!(parse("Index: assets/icon.png\n").is_empty());
}

fn synth(changed_at: &[usize], total: usize) -> Vec<DiffLine> {
    (0..total)
        .map(|i| DiffLine {
            kind: if changed_at.contains(&i) {
                LineKind::Add
            } else {
                LineKind::Context
            },
            old_no: u32::try_from(i).unwrap_or(0) + 1,
            new_no: u32::try_from(i).unwrap_or(0) + 1,
            text: format!("line {i}"),
            no_newline: false,
        })
        .collect()
}

#[test]
fn a_short_run_of_context_is_not_worth_hiding() {
    // Changes at 0 and 7: everything between them is within CONTEXT of
    // one or the other, so the only gap is the tail.
    assert_eq!(gaps(&synth(&[0, 7], 20)), vec![Gap { start: 11, len: 9 }]);
    // Changes at 0 and 13 leave a run of exactly 2 * CONTEXT between
    // them. Hiding six lines behind a band that is itself a row saves
    // five and costs a tap, so it stays.
    assert_eq!(gaps(&synth(&[0, 13], 40)), vec![Gap { start: 17, len: 23 }]);
}

#[test]
fn a_long_run_of_context_collapses_with_context_either_side() {
    let lines = synth(&[10, 200], 300);
    let gaps = gaps(&lines);
    assert_eq!(
        gaps,
        vec![
            Gap { start: 0, len: 7 },
            Gap {
                start: 14,
                len: 183
            },
            Gap {
                start: 204,
                len: 96
            },
        ]
    );
    let rendered = blocks(&lines, &gaps, &HashMap::new());
    assert_eq!(
        rendered.blocks,
        vec![
            Block::Gap {
                key: 0,
                hidden: 7,
                at: 1
            },
            Block::Rows { start: 7, end: 14 },
            Block::Gap {
                key: 14,
                hidden: 183,
                at: 15
            },
            Block::Rows {
                start: 197,
                end: 204
            },
            Block::Gap {
                key: 204,
                hidden: 96,
                at: 205
            },
        ]
    );
    assert_eq!(rendered.dropped, 0);
}

#[test]
fn expanding_a_band_gives_lines_back_from_both_ends() {
    let lines = synth(&[10, 200], 300);
    let gaps = gaps(&lines);
    let expanded = HashMap::from([(14_usize, 20_usize)]);
    let rendered = blocks(&lines, &gaps, &expanded);
    // 10 back at the top, 10 at the bottom; the key does not move.
    assert!(rendered.blocks.contains(&Block::Rows { start: 7, end: 24 }));
    assert!(rendered.blocks.contains(&Block::Gap {
        key: 14,
        hidden: 163,
        at: 25
    }));
    assert!(rendered.blocks.contains(&Block::Rows {
        start: 187,
        end: 204
    }));
}

#[test]
fn a_fully_expanded_band_disappears() {
    let lines = synth(&[10, 200], 300);
    let gaps = gaps(&lines);
    let expanded = HashMap::from([(14_usize, 1000_usize)]);
    let rendered = blocks(&lines, &gaps, &expanded);
    assert!(!rendered
        .blocks
        .iter()
        .any(|b| matches!(b, Block::Gap { key: 14, .. })));
    assert!(rendered
        .blocks
        .contains(&Block::Rows { start: 7, end: 204 }));
}

#[test]
fn the_render_cap_truncates_and_says_how_much_it_took() {
    // An added file: every line is a change, so nothing collapses.
    let total = RENDER_CAP + 250;
    let lines = synth(&(0..total).collect::<Vec<_>>(), total);
    let rendered = blocks(&lines, &gaps(&lines), &HashMap::new());
    assert_eq!(
        rendered.blocks,
        vec![Block::Rows {
            start: 0,
            end: RENDER_CAP
        }]
    );
    assert_eq!(rendered.dropped, 250);
}

#[test]
fn a_patch_with_no_changes_at_all_collapses_whole() {
    let lines = synth(&[], 50);
    let rendered = blocks(&lines, &gaps(&lines), &HashMap::new());
    assert_eq!(
        rendered.blocks,
        vec![Block::Gap {
            key: 0,
            hidden: 50,
            at: 1
        }]
    );
}

#[test]
fn the_mark_is_pinned_to_the_bytes_that_were_reviewed() {
    assert_eq!(fingerprint(JSDIFF), fingerprint(JSDIFF));
    assert_ne!(fingerprint(JSDIFF), fingerprint(GIT_SHAPED));
    assert_ne!(fingerprint(""), fingerprint(" "));
}

#[test]
fn the_filename_is_split_off_the_directory() {
    assert_eq!(split_path("src/views/code.rs"), ("src/views/", "code.rs"));
    assert_eq!(split_path("README.md"), ("", "README.md"));
}

/// `crates/mock-goose-server`'s own edit, which is the shape a real goose
/// puts on the wire for `developer__text_editor`: one line changed, one
/// added, unchanged lines either side. The rows have to come out in file
/// order with the deletion ahead of the addition that replaces it, because
/// that is the order every patch is read in and the order `parse` produces
/// from one.
#[test]
fn both_halves_of_an_edit_become_rows_in_file_order() {
    let lines = between(
        "fn tick() {\n    sleep(1);\n}\n",
        "fn tick() {\n    sleep(2);\n    log(\"tick\");\n}\n",
    );
    assert_eq!(
        kinds(&lines),
        vec![
            LineKind::Context,
            LineKind::Del,
            LineKind::Add,
            LineKind::Add,
            LineKind::Context,
        ],
        "the edit did not come out as one deletion, two additions and the \
             two lines that did not move"
    );
    assert_eq!(lines[1].text, "    sleep(1);");
    assert_eq!(lines[2].text, "    sleep(2);");
    // Numbered like a patch: the removed line keeps its old number and has
    // no new one, and the closing brace moved down a line.
    assert_eq!((lines[1].old_no, lines[1].new_no), (2, 0));
    assert_eq!((lines[2].old_no, lines[2].new_no), (0, 2));
    assert_eq!((lines[4].old_no, lines[4].new_no), (3, 4));
}

/// The two claims a title never makes, and the reason `FileDiff` keeps its
/// fields optional: a file that did not exist is every line added, a file
/// that does not exist any more is every line removed.
#[test]
fn an_absent_half_is_a_whole_file_added_or_removed() {
    assert_eq!(kinds(&between("", "fn main() {}\n")), vec![LineKind::Add]);
    assert_eq!(
        kinds(&between("gone\naway\n", "")),
        vec![LineKind::Del, LineKind::Del]
    );
    assert!(
        between("", "").is_empty(),
        "two empty halves are not an edit and must not draw a slab"
    );
    assert_eq!(
        kinds(&between("same\n", "same\n")),
        vec![LineKind::Context],
        "a diff that changed nothing is still the file, all context"
    );
}

/// The prefix and suffix trim is what makes this affordable at all — ACP
/// sends whole files, so a one-line edit to a long file would otherwise be
/// a table the size of the file squared. It is also load-bearing for
/// correctness at the edges: a file that is one repeated line must not have
/// the same lines counted into both ends.
#[test]
fn the_matching_ends_are_trimmed_before_anything_is_paired() {
    let old = "x\nx\nx\nx\n";
    let new = "x\nx\n";
    assert_eq!(
        kinds(&between(old, new)),
        vec![
            LineKind::Context,
            LineKind::Context,
            LineKind::Del,
            LineKind::Del
        ],
        "the head and the tail overlapped and lines were emitted twice"
    );
    // A change in the middle of a long run keeps its context on both sides
    // and pairs only what is between them.
    let long = numbered("line", 40);
    let edited = long.replace("line 20\n", "LINE 20\n");
    let lines = between(&long, &edited);
    assert_eq!(
        lines.len(),
        41,
        "a one-line edit produced {} rows",
        lines.len()
    );
    assert_eq!(
        lines.iter().filter(|l| l.changed()).count(),
        2,
        "one line changed, so exactly one deletion and one addition"
    );
}

/// Past the budget there is nothing to pair, and saying so in patch order
/// is the honest fallback: an edit that replaces N lines with N different
/// ones IS a rewrite. The guard exists because the table is O(m x n) and a
/// transcript renders on the main thread.
#[test]
fn a_rewrite_too_big_to_pair_comes_out_as_a_rewrite() {
    // 501 x 501 = 251_001 cells, one over the budget, with no shared line
    // at either end for the trim to take.
    let side = 501;
    assert!(side * side > PAIR_BUDGET);
    let old = numbered("old", side);
    let new = numbered("new", side);
    let lines = between(&old, &new);
    assert_eq!(lines.len(), side * 2);
    assert!(
        lines[..side].iter().all(|l| l.kind == LineKind::Del)
            && lines[side..].iter().all(|l| l.kind == LineKind::Add),
        "the fallback interleaved instead of writing every removal then \
             every addition"
    );
}

/// The Diff screen's collapse works on these rows too, which is the whole
/// point of producing `DiffLine` rather than a second row type: one edit
/// card in a transcript gets the same bands the review screen gets.
#[test]
fn the_screens_own_collapse_reads_these_rows() {
    let long = numbered("line", 60);
    let edited = long.replace("line 30\n", "LINE 30\n");
    let lines = between(&long, &edited);
    let gaps = gaps(&lines);
    assert_eq!(
        gaps.len(),
        2,
        "one change in the middle of a long file has a run to collapse on \
             each side of it"
    );
    let rendered = blocks(&lines, &gaps, &HashMap::new());
    assert!(
        rendered
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Gap { .. })),
        "the collapse produced no band: {:?}",
        rendered.blocks
    );
}
