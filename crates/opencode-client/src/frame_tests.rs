use super::take_event_frame;

#[test]
fn retains_only_unfinished_frame() {
    for unfinished in ["data: {}", "data: {}\n", "data: {}\r", "data: {}\r\n"] {
        let mut remaining = unfinished.as_bytes().to_vec();
        assert_eq!(take_event_frame(&mut remaining, true), None);
        assert_eq!(remaining, unfinished.as_bytes());
    }

    let second_prefix = b"data: {";
    for separator in [
        "\n\n", "\r\n\r\n", "\r\r", "\n\r\n", "\r\n\r", "\r\n\n", "\n\r", "\r\r\n",
    ] {
        let first = format!("data: {{}}{separator}");
        for split in 0..=first.len() {
            let mut remaining = first.as_bytes()[..split].to_vec();
            let early = take_event_frame(&mut remaining, false);
            if split < first.len() || first.ends_with('\r') {
                assert_eq!(early, None, "{separator:?} at {split}");
                assert_eq!(remaining, &first.as_bytes()[..split]);
            } else {
                assert_eq!(early.as_deref(), Some(first.as_bytes()));
            }
            remaining.extend_from_slice(&first.as_bytes()[split..]);
            remaining.extend_from_slice(second_prefix);
            let frame = early.or_else(|| take_event_frame(&mut remaining, false));
            assert_eq!(
                frame.as_deref(),
                Some(first.as_bytes()),
                "{separator:?} at {split}"
            );
            assert_eq!(remaining, second_prefix);
            assert_eq!(take_event_frame(&mut remaining, false), None);
            remaining.extend_from_slice(b"}");
            remaining.extend_from_slice(separator.as_bytes());
            assert_eq!(
                take_event_frame(&mut remaining, true).as_deref(),
                Some(first.as_bytes())
            );
            assert!(remaining.is_empty());
        }
    }
}
