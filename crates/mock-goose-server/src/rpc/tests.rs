use super::*;

#[test]
fn an_error_carries_its_reason_in_data() {
    let frame = error_frame(&json!(7), -32602, "cwd must be an absolute path");
    assert_eq!(frame["error"]["message"], "Invalid params");
    assert_eq!(frame["error"]["data"], "cwd must be an absolute path");
}
