use super::*;

/// The client reads `data` first and falls back to `message`, because
/// that is how goose reports what actually went wrong. A mock that
/// reversed the two would let a client bug pass.
#[test]
fn an_error_carries_its_reason_in_data() {
    let frame = error_frame(&json!(7), -32602, "cwd must be an absolute path");
    assert_eq!(frame["error"]["message"], "Invalid params");
    assert_eq!(frame["error"]["data"], "cwd must be an absolute path");
}
