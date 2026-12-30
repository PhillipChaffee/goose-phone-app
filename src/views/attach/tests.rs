use super::{attachment_list, AttachButton, AttachTarget, AttachTray, Attachment};
use crate::attach::PendingAttachment;
use crate::state::AppCtx;
use crate::testkit::{render, render_seeded};

use dioxus::html::{
    set_event_converter, PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData,
};
use dioxus::prelude::*;
use std::any::Any;
use std::rc::Rc;

fn pending(name: &str, mime: &str, size: u64, thumb: &str) -> PendingAttachment {
    PendingAttachment {
        record: Attachment {
            name: name.to_owned(),
            mime: mime.to_owned(),
            size,
            thumb: thumb.to_owned(),
        },
        data: "QUJD".to_owned(),
        text: None,
    }
}

fn two_files(ctx: &AppCtx) {
    let mut tray = ctx.chats.attachments;
    tray.set(vec![
        pending("IMG_0042.jpg", "image/jpeg", 18_003, "THUMBBYTES"),
        pending("spec.pdf", "application/pdf", 1_200, ""),
    ]);
}

fn goose_tray() -> Element {
    rsx! { AttachTray { target: AttachTarget::Goose, conversation: String::new() } }
}

const EVERY_ELEMENT: u32 = 60;

fn tap(app: fn() -> Element, target: u32) -> String {
    let _ = crate::testkit::storage_dir();
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let data: Box<dyn Any> = Box::new(SerializedMouseData::default());
    let event: Rc<dyn Any> = Rc::new(PlatformEventData::new(data));
    dom.runtime().handle_event(
        "click",
        dioxus::dioxus_core::Event::new(event, false),
        dioxus::dioxus_core::ElementId(target as usize),
    );
    dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
    dioxus_ssr::render(&dom)
}

fn tray_of_two() -> Element {
    let ctx = crate::state::use_app_ctx_provider();
    use_hook(|| two_files(&ctx));
    goose_tray()
}

#[test]
fn the_attach_button_carries_the_address_the_picker_reads_off_it() {
    let html = render(|| {
        rsx! {
            AttachButton { target: AttachTarget::Code, conversation: "chat-7".to_owned() }
        }
    });
    assert!(
        html.contains("class=\"composer-chip action attach\""),
        "the attach button has lost the class the capture-phase listener \
             finds it by, so tapping it opens no picker at all"
    );
    assert!(
        html.contains("data-attach=\"code\""),
        "the button does not say which composer asked, so the read lands \
             in the other one's tray"
    );
    assert!(
        html.contains("data-conversation=\"chat-7\""),
        "the button does not say which conversation asked, so a pick that \
             finishes after you walk out lands in whatever chat is open then"
    );
    assert!(
        html.contains("aria-label=\"Attach an image or a file\""),
        "the picker button is an unlabelled icon"
    );
}

#[test]
fn the_goose_composers_button_is_addressed_as_goose() {
    let html = render(|| {
        rsx! {
            AttachButton { target: AttachTarget::Goose, conversation: "s-1".to_owned() }
        }
    });
    assert!(
        html.contains("data-attach=\"goose\""),
        "both composers' buttons claim to be the same one"
    );
}

#[test]
fn an_empty_tray_takes_no_room_above_the_composer() {
    let html = render(goose_tray);
    assert!(
        html.is_empty(),
        "the tray rendered something with nothing in it, so the composer \
             sits higher than it should on every screen that has never \
             attached anything"
    );
}

#[test]
fn a_photo_shows_its_picture_and_a_document_shows_an_icon() {
    let html = render_seeded(two_files, goose_tray);
    assert!(
        html.contains(
            "<img class=\"attach-thumb\" src=\"data:image/jpeg;base64,THUMBBYTES\" \
                 alt=\"IMG_0042.jpg\"/>"
        ),
        "the photo in the tray is not showing its thumbnail, so two camera \
             captures in one message are indistinguishable"
    );
    assert!(
        html.contains("<span class=\"attach-icon\">") && html.contains("spec.pdf"),
        "a file with no picture got no icon, leaving a nameless gap where \
             the chip should be"
    );
    assert_eq!(
        html.matches("attach-thumb").count(),
        1,
        "the document is being rendered as an image too, so its chip is a \
             broken picture"
    );
    assert!(
        html.contains("<span class=\"attach-size\">18 kB</span>")
            && html.contains("<span class=\"attach-size\">1 kB</span>"),
        "a chip does not say what its file weighs, which is the only \
             warning before a message is refused for being too heavy"
    );
    assert!(
        html.contains("aria-label=\"Remove IMG_0042.jpg\"")
            && html.contains("aria-label=\"Remove spec.pdf\""),
        "a chip's remove control does not name the file it removes, so on \
             a screen reader the tray is a row of identical buttons"
    );
}

#[test]
fn a_file_of_unknown_size_says_nothing_rather_than_zero() {
    fn sizeless(ctx: &AppCtx) {
        let mut tray = ctx.chats.attachments;
        tray.set(vec![pending("linked.txt", "text/plain", 0, "")]);
    }
    let html = render_seeded(sizeless, goose_tray);
    assert!(html.contains("linked.txt"), "the chip is missing entirely");
    assert!(
        !html.contains("attach-size"),
        "a file whose size is unknown is being described as 0 B"
    );
}

#[test]
fn each_chips_remove_control_takes_that_chip_and_no_other() {
    let after: Vec<String> = (1..=EVERY_ELEMENT)
        .map(|target| tap(tray_of_two, target))
        .filter(|html| !html.contains("IMG_0042.jpg") || !html.contains("spec.pdf"))
        .collect();
    assert_eq!(
        after.len(),
        2,
        "a two-file tray does not have exactly two controls that remove \
             something — a chip has stopped being removable, or something that \
             is not a remove button removes one"
    );
    assert!(
        after
            .iter()
            .any(|html| html.contains("spec.pdf") && !html.contains("IMG_0042.jpg")),
        "no control removes the photo while leaving the document"
    );
    assert!(
        after
            .iter()
            .any(|html| html.contains("IMG_0042.jpg") && !html.contains("spec.pdf")),
        "both remove controls take the same chip off, so the file you meant \
             to drop is still in the message"
    );
}

#[test]
fn a_read_in_flight_is_announced_in_the_composer_that_started_it() {
    fn one(ctx: &AppCtx) {
        crate::attach::receive(
            ctx,
            r#"{"pick":1,"target":"goose","conversation":"","reading":1}"#,
        );
    }
    fn several(ctx: &AppCtx) {
        crate::attach::receive(
            ctx,
            r#"{"pick":1,"target":"goose","conversation":"","reading":3}"#,
        );
    }
    let single = render_seeded(one, goose_tray);
    assert!(
        single.contains("Reading a file…"),
        "a read in flight leaves the composer silent, so the picker closing \
             looks like nothing happened"
    );
    assert!(
        single.contains("aria-live=\"polite\""),
        "the progress row is not announced, so a screen reader user is told \
             nothing at all"
    );
    let many = render_seeded(several, goose_tray);
    assert!(
        many.contains("Reading 3 files…"),
        "three files being read are announced as one"
    );
}

#[test]
fn a_read_started_in_another_conversation_is_not_announced_here() {
    fn elsewhere(ctx: &AppCtx) {
        crate::attach::receive(
            ctx,
            r#"{"pick":1,"target":"goose","conversation":"s-other","reading":2}"#,
        );
    }
    let html = render_seeded(elsewhere, goose_tray);
    assert!(
        html.is_empty(),
        "this composer is announcing a read belonging to a conversation the \
             reader has already left, so the row never resolves"
    );
}

#[test]
fn the_other_composers_read_is_not_announced_here() {
    fn code_side(ctx: &AppCtx) {
        crate::attach::receive(
            ctx,
            r#"{"pick":1,"target":"code","conversation":"","reading":2}"#,
        );
    }
    let html = render_seeded(code_side, goose_tray);
    assert!(
        html.is_empty(),
        "a pick made in the Code composer is being reported over the goose \
             one"
    );
}

#[test]
fn a_sent_photo_is_shown_and_a_sent_document_is_named() {
    let html = render(|| {
        attachment_list(&[
            Attachment {
                name: "IMG_0042.jpg".to_owned(),
                mime: "image/jpeg".to_owned(),
                size: 18_003,
                thumb: "THUMBBYTES".to_owned(),
            },
            Attachment {
                name: "spec.pdf".to_owned(),
                mime: "application/pdf".to_owned(),
                size: 1_200,
                thumb: String::new(),
            },
        ])
    });
    assert!(
        html.contains(
            "<img class=\"attach-image\" src=\"data:image/jpeg;base64,THUMBBYTES\" \
                 alt=\"IMG_0042.jpg\"/>"
        ),
        "a photo in the transcript rendered as a chip, which throws away \
             the whole reason a thumbnail is kept at all"
    );
    assert!(
        html.contains("<span class=\"attach-file\">")
            && html.contains("<span class=\"attach-name\">spec.pdf</span>"),
        "a document the agent was sent is not named in the bubble, so there \
             is no record of what it read"
    );
    assert!(
        html.contains("<span class=\"attach-size\">1 kB</span>"),
        "a named file does not say what it weighed"
    );
    assert_eq!(
        html.matches("<img").count(),
        1,
        "the document is being rendered as a picture as well"
    );
}

#[test]
fn a_replayed_file_with_no_known_size_is_named_and_nothing_more() {
    let html = render(|| {
        attachment_list(&[Attachment {
            name: "notes.md".to_owned(),
            mime: "text/markdown".to_owned(),
            size: 0,
            thumb: String::new(),
        }])
    });
    assert!(
        html.contains("<span class=\"attach-name\">notes.md</span>"),
        "the replayed file lost its name"
    );
    assert!(
        !html.contains("attach-size"),
        "a file goose replayed without a size is being given one"
    );
}
