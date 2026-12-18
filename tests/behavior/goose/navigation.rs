use super::{connect, Journey};

#[test]
fn named_back_button_returns_from_a_goose_chat_to_chats() {
    let mut app = connect(Journey::goose());
    app.tap("", "A");
    app.round_trip();
    assert_eq!(app.visible_count("", r#"class="icon-btn back""#), 1);
    assert_eq!(app.visible_count("", r#"aria-label="Back to Chats""#), 1);

    app.tap("", "Back to Chats");
    assert_eq!(app.titles(), ["A", "B"]);
    assert_eq!(app.visible_count("", "Back to Chats"), 0);
}
