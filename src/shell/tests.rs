use dioxus::prelude::*;

use super::{render_destination, AppShell};
use crate::nav::CODE;
use crate::state::{AppCtx, Tab};
use crate::views::press::{alone, Pressable};

fn code_row() -> Element {
    let ctx: AppCtx = crate::state::use_app_ctx();
    render_destination(&ctx, &CODE)
}

#[test]
fn a_destination_row_wears_the_shells_own_reading_of_here() {
    let _alone = alone();
    let elsewhere = Pressable::mount(|_| {}, code_row).markup();
    assert!(
        elsewhere.contains("class=\"drawer-item\""),
        "a destination nobody is on is painted as where you are: {elsewhere}"
    );

    let pushed = Pressable::mount(
        |ctx| {
            let (mut tab, mut screen) = (ctx.tab, ctx.code.screen);
            tab.set(Tab::Code);
            screen.set(crate::code::CodeScreen::ChatDetail);
        },
        code_row,
    )
    .markup();
    assert!(
        pushed.contains("class=\"drawer-item\""),
        "the drawer should only highlight the list at its root: {pushed}"
    );
    assert!(!pushed.contains("title=\"Code\""), "{pushed}");
    let root = Pressable::mount(CODE.go_root, code_row).markup();
    assert!(root.contains("class=\"drawer-item active\""), "{root}");
    assert!(
        pushed.contains(">Code<"),
        "the row has no label on it at all: {pushed}"
    );
}

/// Pressing a destination does the two things a drawer press is for, and
/// the second one is easy to lose: the phone's drawer is an overlay over
/// the screen it navigates, so a press that moved the tab and left the
/// overlay up would leave the reader looking at the drawer they just used,
/// with the screen they asked for hidden behind it.
#[test]
fn pressing_a_destination_goes_there_and_takes_the_drawer_with_it() {
    let _alone = alone();
    let mut screen = Pressable::mount(
        |ctx| {
            let mut open = ctx.drawer_open;
            open.set(true);
        },
        code_row,
    );
    assert!(
        screen.with(|ctx| (ctx.tab)()) != Tab::Code,
        "the mount started on Code, so arriving there proves nothing"
    );

    screen.press("Code");
    assert!(
        screen.with(|ctx| (ctx.tab)()) == Tab::Code,
        "pressing a destination did not go there, so the drawer is a list \
         of labels that navigate nowhere"
    );
    assert!(
        !screen.with(|ctx| (ctx.drawer_open)()),
        "the drawer stayed open over the screen it was just used to reach"
    );
    let arrived = screen.markup();
    assert!(
        arrived.contains("class=\"drawer-item active\""),
        "the row navigated but did not take the pill with it: {arrived}"
    );
}

#[test]
fn drawer_renders_every_destination_once_in_group_order() {
    let markup = crate::testkit::render(AppShell);
    let labels = markup
        .split("<button class=\"drawer-item")
        .skip(1)
        .map(|button| button.split_once("</button>").unwrap_or_default().0)
        .map(|button| button.rsplit('>').next().unwrap_or_default())
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        [
            "Chats",
            "Code",
            "Recipes",
            "Skills",
            "Scheduler",
            "Extensions",
            "Settings"
        ]
    );
}

#[test]
fn the_shared_views_name_the_machine_the_reader_is_actually_at() {
    let markup = crate::testkit::render(AppShell);
    assert!(
        markup.contains("Tailscale app enabled on this phone."),
        "{markup}"
    );
    assert!(crate::views::schedule_editor::runs_without_you().contains("this phone"));
}

#[test]
fn the_phone_drawer_gains_no_attribute() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery-states.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let states: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&raw).unwrap_or_default();
    assert!(!states.is_empty(), "cannot read {}", path.display());

    for (key, markup) in &states {
        let buttons = markup.split("<button class=\"drawer-item").skip(1);
        assert_eq!(
            buttons.clone().count(),
            crate::nav::DESTINATIONS.len(),
            "{key}"
        );
        for tail in buttons {
            let head: String = tail.chars().take_while(|c| *c != '>').collect();
            assert!(
                head.contains("data-dioxus-id=\"") && !head.contains("title="),
                "a captured destination button reads `<button \
                 class=\"drawer-item{head}>` — the phone's drawer has \
                 gained an attribute it did not ship with"
            );
        }
    }
}

/// Dioxus CLI discovery reads a marker feature even on iOS. Using
/// that feature as a platform switch would also affect phone builds.
#[test]
fn no_cfg_reads_the_dx_marker_feature() {
    // Spelled in halves so this file is not its own first hit; comment
    // lines are dropped below so the prose above is free to say it plainly.
    let quote = '"';
    let needles = [
        format!("feature = {quote}desktop{quote}"),
        format!("feature = {quote}mobile{quote}"),
    ];

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![root.clone()];
    let mut scanned = 0_usize;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            scanned += 1;
            let source = std::fs::read_to_string(&path).unwrap_or_default();
            let code = source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            for needle in &needles {
                assert!(
                    !code.contains(needle.as_str()),
                    "{} reads `{needle}`. Cargo.toml's [features] table is \
                     a marker for dx that is enabled in EVERY build, \
                     phones included, so that cfg is true on an iPhone. \
                     Gate on `target_os` instead.",
                    path.display(),
                );
            }
        }
    }
    assert!(
        scanned > 10,
        "only walked {scanned} files under {} — the scan found nothing to \
         guard, which is a broken test rather than a clean tree",
        root.display(),
    );
}

/// The two manifest lines that only `dx` reads, held in place by the one
/// gate that can see them. Neither has a compiler behind it: every cargo
/// gate in CI passes with both deleted, and the damage only shows up in
/// `dx check` — which CI does not run and a contributor meets as a broken
/// dev loop.
///
/// Both failures were reproduced rather than reasoned about. Delete the
/// featureless `dioxus` entry and `dx check` says "Could not autodetect
/// mobile platform. Use --ios or --android instead.", because
/// `dioxus-cli-0.7.10/src/build/renderer.rs:17` does
/// `dependencies.iter().find(|dep| dep.name == "dioxus")` with no target
/// filter and lands on the `mobile` table instead. Delete `[features]` and
/// it says "Could not automatically detect target triple". The first cost
/// an earlier pass a round; the second is the one that reads as dead
/// weight, since it enables nothing.
#[test]
fn the_manifest_lines_that_only_dx_reads_are_still_there() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let manifest = std::fs::read_to_string(&path).unwrap_or_default();
    let code = manifest
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");

    let first_dioxus = code
        .lines()
        .find(|line| line.trim_start().starts_with("dioxus ="))
        .unwrap_or_default();
    assert!(
        first_dioxus.contains("features = []"),
        "the first `dioxus =` entry in {} is `{first_dioxus}` — dx reads \
         that one entry to autodetect a platform and must find it \
         featureless, or `dx check` and bare `dx build` stop working",
        path.display(),
    );

    let quote = '"';
    assert!(
        code.contains(&format!("default = [{quote}desktop{quote}"))
            && code.contains("desktop = []"),
        "{} has lost the dx marker feature; `dx check` now fails with \
         \"Could not automatically detect target triple\"",
        path.display(),
    );
}
