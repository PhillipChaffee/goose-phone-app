use super::{between, blocks, gaps, parse, Block, Gap, LineKind};
use std::collections::HashMap;

#[test]
fn alignment_preserves_delete_first() {
    let middle = "same\n".repeat(15);
    let old = format!("before\nleft\n{middle}right\nafter\n");
    let new = format!("before\nLEFT\n{middle}RIGHT\nafter\n");
    let lines = between(&old, &new);
    let edits: Vec<_> = lines
        .iter()
        .filter(|line| line.changed())
        .map(|line| (line.kind, line.old_no, line.new_no, line.text.as_str()))
        .collect();
    assert_eq!(
        edits,
        [
            (LineKind::Del, 2, 0, "left"),
            (LineKind::Add, 0, 2, "LEFT"),
            (LineKind::Del, 18, 0, "right"),
            (LineKind::Add, 0, 18, "RIGHT"),
        ]
    );
    let bands = gaps(&lines);
    assert_eq!(bands, [Gap { start: 6, len: 9 }]);
    let expanded = blocks(&lines, &bands, &HashMap::from([(6, 2)]));
    assert!(expanded.blocks.contains(&Block::Gap {
        key: 6,
        hidden: 7,
        at: 7,
    }));

    let rows = parse("@@ -2 +2 @@\n-left\n+LEFT\n@@ -31,2 +42,2 @@\n same\n-right\n+RIGHT\n\\ No newline at end of file\n");
    let numbered: Vec<_> = rows
        .iter()
        .map(|row| (row.kind, row.old_no, row.new_no, row.no_newline))
        .collect();
    assert_eq!(
        numbered,
        [
            (LineKind::Del, 2, 0, false),
            (LineKind::Add, 0, 2, false),
            (LineKind::Context, 31, 42, false),
            (LineKind::Del, 32, 0, false),
            (LineKind::Add, 0, 43, true),
        ]
    );
}
