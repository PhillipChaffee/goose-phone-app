use crate::ChatStat;
use serde_json::json;

#[test]
fn diff_counts_require_both_halves() {
    for (fields, pair, total) in [
        (json!({}), None, None),
        (json!({"additions": 3}), None, None),
        (json!({"deletions": 2}), None, None),
        (
            json!({"additions": 0, "deletions": 0}),
            Some((0, 0)),
            Some((0, 0)),
        ),
        (
            json!({"additions": 3, "deletions": 2}),
            Some((3, 2)),
            Some((3, 2)),
        ),
        (
            json!({"additions": 3, "deletions": 2, "truncated": true}),
            Some((3, 2)),
            None,
        ),
    ] {
        let tree: ChatStat = serde_json::from_value(fields.clone()).unwrap();
        let pull = super::pull(&fields);
        assert_eq!(tree.diffstat(), pair, "{fields}");
        assert_eq!(tree.total_diffstat(), total, "{fields}");
        assert_eq!(pull.diffstat(), pair, "{fields}");
    }
}
