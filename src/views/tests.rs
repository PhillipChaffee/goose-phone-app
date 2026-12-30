use dioxus::prelude::*;

use super::press::{alone, Js, Pressable};
use crate::state::AppCtx;

thread_local! {
    static RECORDER: Js = Js::default();
}

fn swipe_row() -> Element {
    let ctx: AppCtx = crate::state::use_app_ctx();
    let delete = super::chrome::RowAction::delete(EventHandler::new(move |()| {
        let mut asked = ctx.chats.sessions_query;
        asked.set("delete was asked for".to_owned());
    }));
    rsx! {
        super::chrome::ListRow {
            icon: "code",
            title: "Quickstart",
            actions: vec![delete],
            on_open: move |()| ctx.chats.chat_draft.clone().set("the row opened it".to_owned()),
        }
    }
}

#[test]
fn deleting_a_row_does_not_also_open_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(|_| {}, swipe_row);
    screen.press("Delete");

    assert_eq!(
        screen.with(|ctx| ctx.chats.sessions_query.peek().clone()),
        "delete was asked for",
        "pressing the tray's button never reached `on_delete`, so the only \
             delete a Code session has does nothing at all"
    );
    assert!(
        screen.with(|ctx| ctx.chats.chat_draft.peek().is_empty()),
        "the tap went through the tray and opened the row behind it as \
             well, so deleting a session also navigates into it"
    );
}

fn scroll_button() -> Element {
    use_hook(|| RECORDER.with(Js::clone)).install();
    rsx! { super::ScrollToBottom { scroller: "chat-scroll" } }
}

#[test]
fn the_jump_button_scrolls_the_transcript_it_was_named() {
    let _alone = alone();
    RECORDER.with(Js::clear);
    let mut screen = Pressable::mount(|_| {}, scroll_button);
    assert!(
        RECORDER.with(Js::scripts).is_empty(),
        "the button scrolled the transcript before anyone pressed it"
    );

    screen.press("class=\"scroll-bottom\"");
    let script = RECORDER.with(|js| js.script_with("getElementById"));
    assert!(
        script.contains("getElementById('chat-scroll')"),
        "the jump went to some element other than the transcript the \
             button was given: {script}"
    );
    assert!(
        script.contains("el.scrollTop = el.scrollHeight"),
        "the script the button ran does not take the transcript to its \
             bottom: {script}"
    );
    assert!(
        script.contains("window.__atBottom = true"),
        "the jump left `__atBottom` alone, so the pin will not follow new \
             content and the button that was just pressed stays on screen: \
             {script}"
    );
}

fn rename_sheet() -> Element {
    let ctx: AppCtx = crate::state::use_app_ctx();
    rsx! {
        super::RenameSheet {
            heading: "Rename chat",
            value: "Rotate the certificate",
            on_save: move |name: String| {
                let mut saved = ctx.chats.chat_draft;
                saved.set(name);
            },
            on_cancel: move |()| {
                let mut toast = ctx.toast;
                toast.set(Some("cancelled".to_owned()));
            },
        }
    }
}

#[test]
fn the_return_key_saves_the_name_that_was_typed() {
    let _alone = alone();
    let mut screen = Pressable::mount(|_| {}, rename_sheet);
    let opened = screen.markup();
    assert!(
        opened.contains("Rotate the certificate"),
        "the sheet opened on something other than the name it was given, \
             so every rename starts by retyping the title: {opened}"
    );

    screen.type_into("class=\"field\"", "  Rotate the wildcard certificate  ");
    screen.enter("class=\"field\"");
    assert_eq!(
        screen.with(|ctx| ctx.chats.chat_draft.peek().clone()),
        "Rotate the wildcard certificate",
        "Enter in the field did not save the name that was typed, trimmed"
    );
}

#[test]
fn a_blank_title_is_not_a_rename_from_the_keyboard_either() {
    let _alone = alone();
    let mut screen = Pressable::mount(|_| {}, rename_sheet);
    screen.type_into("class=\"field\"", "   ");
    let blank = screen.markup();
    assert!(
        blank.contains("disabled"),
        "Save is still pressable over a blank title: {blank}"
    );

    screen.enter("class=\"field\"");
    assert!(
        screen.with(|ctx| ctx.chats.chat_draft.peek().is_empty()),
        "Enter saved a blank title, so the session is left with no name at \
             all and the button's disabled state was decoration"
    );
}

#[test]
fn a_tap_outside_the_rename_sheet_cancels_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(|_| {}, rename_sheet);
    screen.press("class=\"modal-backdrop\"");
    assert_eq!(
        screen.with(|ctx| ctx.toast.peek().clone()),
        Some("cancelled".to_owned()),
        "tapping outside the sheet did not dismiss it"
    );
    assert!(
        screen.with(|ctx| ctx.chats.chat_draft.peek().is_empty()),
        "the dismissal saved the name on its way out as well"
    );
}

#[test]
fn a_tap_inside_the_rename_sheet_keeps_it_open() {
    let _alone = alone();
    let mut screen = Pressable::mount(|_| {}, rename_sheet);
    screen.press("class=\"modal sheet rename\"");
    assert_eq!(
        screen.with(|ctx| ctx.toast.peek().clone()),
        None,
        "a tap on the sheet bubbled out to the backdrop and dismissed the \
             rename the reader was in the middle of typing"
    );
}
