use super::*;

#[test]
fn the_modal_answers_one_ask_at_a_time_whichever_button_is_pressed() {
    let _alone = alone();
    for answer in ["Allow once", "Always allow", "Reject"] {
        let mut screen = Pressable::mount(seed_modal, modal_probe);
        assert!(
            screen.markup().contains("modal-tool\">Write a file<"),
            "{answer}: the modal starts on the front of the queue"
        );

        screen.press(answer);
        let html = screen.markup();
        assert!(
            html.contains("modal-tool\">Run cargo test<"),
            "{answer} did not answer the ask it was on: {html:.400}"
        );
        assert!(
            !html.contains("more waiting"),
            "{answer} left the count claiming a backlog that is now the \
                 whole queue: {html:.400}"
        );
    }
}
