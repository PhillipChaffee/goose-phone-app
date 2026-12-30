use super::is_web_url;

#[test]
fn only_web_addresses_are_handed_out() {
    assert!(is_web_url("https://github.com/me/notes/pull/12"));
    assert!(is_web_url("http://localhost:4300/x"));
    assert!(is_web_url("HTTPS://github.com/me/notes/pull/12"));

    assert!(!is_web_url("javascript:fetch('/settings')"));
    assert!(!is_web_url("file:///etc/passwd"));
    assert!(!is_web_url("data:text/html,<script>x()</script>"));
    assert!(!is_web_url("github.com/me/notes/pull/12"));
    assert!(!is_web_url(""));
}
