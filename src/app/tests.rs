use std::any::Any;
use std::rc::Rc;
use std::time::Duration;

use crate::state::show_toast;
use crate::views::{press, sessions::pressing::Mounted};
use dioxus::html::{PlatformEventData, SerializedFocusData};
use dioxus::prelude::Event;

fn notice() -> Mounted {
    let mut screen = Mounted::mount(|_| {}, super::toast);
    screen.runtime().block_on(async { tokio::time::pause() });
    screen.with(|ctx| show_toast(ctx, "Schedule not saved"));
    screen.settle_for(3);
    screen
}

fn advance(screen: &mut Mounted, seconds: u64) {
    screen
        .runtime()
        .block_on(tokio::time::advance(Duration::from_secs(seconds)));
    screen.settle_for(3);
}

fn focus_event(screen: &mut Mounted, event: &str) {
    let controls = press::controls(screen.dom(), "", event, "Schedule not saved");
    assert_eq!(controls.len(), 1, "the status handles {event}");
    let id = controls[0];
    let payload: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(
        SerializedFocusData::default(),
    )));
    {
        let _timer = screen.runtime().enter();
        screen
            .dom()
            .runtime()
            .handle_event(event, Event::new(payload, true), id);
    }
    screen.settle_for(3);
}

#[test]
fn toast_is_announced_and_keyboard_reachable_without_taking_focus() {
    let screen = notice();
    let html = screen.html();
    drop(screen);
    let status = html
        .split("</div>")
        .find(|part| part.contains(r#"role="status""#));
    assert_eq!(html.matches(r#"role="status""#).count(), 1, "{html}");
    assert!(
        status.is_some_and(|part| {
            part.contains("Schedule not saved")
                && part.contains(r#"id="toast-status""#)
                && !part.contains("tabindex")
                && !part.contains(r#"class="toast""#)
        }),
        "the live status must survive making the visible notice inert: {html}"
    );
    assert!(
        html.split("</div>").any(|part| {
            part.contains(r#"class="toast""#)
                && part.contains(r#"tabindex="0""#)
                && part.contains(r#"aria-describedby="toast-status""#)
                && part.contains(r#"<span aria-hidden="true">"#)
                && part.contains("Schedule not saved")
        }),
        "{html}"
    );
    assert!(!html.contains("autofocus"), "{html}");
}

#[test]
fn toast_stays_while_focused_and_restarts_its_timeout_on_blur() {
    let mut screen = notice();
    advance(&mut screen, 3);
    focus_event(&mut screen, "focusin");
    advance(&mut screen, 8);
    assert!(screen.html().contains("Schedule not saved"));
    screen.with(|ctx| show_toast(ctx, "Schedule not saved"));
    screen.settle_for(3);
    advance(&mut screen, 5);
    assert!(screen.html().contains("Schedule not saved"));
    focus_event(&mut screen, "focusout");
    advance(&mut screen, 3);
    assert!(screen.html().contains("Schedule not saved"));
    advance(&mut screen, 1);
    assert!(!screen.html().contains("Schedule not saved"));
    let empty = screen.html();
    drop(screen);
    assert!(empty.contains(r#"role="status""#));
    assert!(!empty.contains(r#"tabindex="0""#));
}

#[test]
fn toast_replacement_gets_its_own_four_seconds_even_when_the_text_repeats() {
    let mut screen = notice();
    advance(&mut screen, 3);
    screen.with(|ctx| show_toast(ctx, "Schedule not saved"));
    screen.settle_for(3);
    advance(&mut screen, 3);
    assert!(screen.html().contains("Schedule not saved"));
    advance(&mut screen, 1);
    assert!(!screen.html().contains("Schedule not saved"));
    drop(screen);
}

#[test]
fn new_names_preserve_rendered_states() -> Result<(), Box<dyn std::error::Error>> {
    use dioxus::prelude::*;

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery-states.json");
    let captures: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&std::fs::read(path)?)?;
    let mut screen = Mounted::mount(
        |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.code.screen);
            tab.set(crate::state::Tab::Code);
            screen.set(crate::code::CodeScreen::New);
        },
        || rsx! { super::AppShell {} {super::toast()} },
    );
    let key = screen
        .with(|ctx| (crate::nav::current(ctx).key)(ctx))
        .ok_or("missing active Code destination")?;
    assert_eq!(key, "code-new");

    let check = |suffix: &str, html: &str, markers: &[&str]| {
        let state = format!("{key}{suffix}");
        for marker in [
            r#"aria-label="New code session""#,
            r#"aria-label="Discard this session""#,
        ]
        .into_iter()
        .chain(markers.iter().copied())
        {
            assert!(html.contains(marker), "mounted {state} lost {marker}");
            assert!(
                captures[&state].contains(marker),
                "captured {state} lost {marker}"
            );
        }
    };

    check(
        "",
        &screen.html(),
        &[r#"title="Model — pick one to start""#],
    );
    screen.press_in("", r#"title="Model"#);
    check("-picker", &screen.html(), &["<h2>Select model</h2>"]);
    screen.press_in("", r#"class="modal-backdrop""#);
    assert!(!screen.html().contains("<h2>Select model</h2>"));
    screen.with(|ctx| show_toast(ctx, "Check the session list"));
    screen.settle_for(3);
    let notice = screen.html();
    drop(screen);
    assert!(notice.contains("Check the session list"));
    check("-toast", &notice, &[r#"aria-describedby="toast-status""#]);
    Ok(())
}
