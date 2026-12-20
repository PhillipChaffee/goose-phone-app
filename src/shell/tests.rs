use dioxus::prelude::*;

use super::{
    nav_is_active, nav_tooltip, render_destination, this_device, Shell, DUMP_PREFIX_DESKTOP,
};
use crate::nav::{primary, Plane};
use crate::state::{AppCtx, Tab};
use crate::views::press::{alone, Pressable};

/// ONE destination row — Code's — with a real context under it.
///
/// `primary` rather than a search of `DESTINATIONS`, because a search
/// answers with an `Option` and this crate cannot unwrap one.
fn code_row() -> Element {
    let ctx: AppCtx = crate::state::use_app_ctx();
    render_destination(&ctx, primary(Plane::Code))
}

/// The row is the piece both shells share, and the class on it is the one
/// rule they answer differently. This host runs the desktop arm, so what
/// it must show is the desktop reading: one push into Code — a chat open
/// in the column beside the list — is still "here". The phone's reading of
/// the same state is "back", and the arm above proves the two are told
/// apart; this proves the answer actually reaches the button's class,
/// which is the half a pure-function test cannot see.
///
/// Without it the pill goes out exactly when you open something, which is
/// the bug `nav_is_active` was written for: no destination marked in the
/// nav while the list one column over marks the open row.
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
            let (mut tab, mut screen) = (ctx.tab, ctx.code_screen);
            tab.set(Tab::Code);
            screen.set(crate::code::CodeScreen::Chat);
        },
        code_row,
    )
    .markup();
    assert!(
        pushed.contains("class=\"drawer-item active\""),
        "one push into Code and the nav says you are nowhere, while the \
         list beside it is marking the row you opened: {pushed}"
    );
    assert!(
        pushed.contains("title=\"Code\""),
        "the row lost the tooltip that is the only way to read a collapsed \
         56px icon rail: {pushed}"
    );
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
///
/// The close lives in this shared row rather than at the phone's call
/// site, which is what makes it reachable from a test at all — and what
/// makes it worth one: on the desktop it writes false over false, so the
/// only shell it can break on is the one no test run on this host renders.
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

    screen.press("title=\"Code\"");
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

/// Both arms, in one process, which is the whole reason this is a function
/// of the enum rather than a `cfg` at the leaf: `cargo test` builds for the
/// host and the host is `Shell::Desktop`, so the phone's answer is the one
/// nothing else in this repo executes.
///
/// The words are asserted rather than merely told apart. "computer" is a
/// decision — `Shell::Desktop` is every target that is not iOS or Android,
/// so "Mac" would be a different wrong answer on Linux — and a test that
/// only checked the two differ would go green on it.
#[test]
fn the_shared_views_name_the_machine_the_reader_is_actually_at() {
    assert_eq!(this_device(Shell::Mobile), "this phone");
    assert_eq!(this_device(Shell::Desktop), "this computer");
}

/// The phone's rule is `at_root` and only `at_root` — a destination one
/// push deep is somewhere to go back to, not where you are — and the
/// desktop's is "this stack is the one on screen", at any depth. The
/// interesting row is the last one: one push into a destination, which is
/// where the two shells part company and where the desktop's pill used to
/// go out.
#[test]
fn the_phone_marks_a_root_and_the_desktop_marks_a_section() {
    // Somewhere else entirely: neither marks it.
    assert!(!nav_is_active(Shell::Mobile, false, false));
    assert!(!nav_is_active(Shell::Desktop, false, false));

    // At this destination's root: both mark it.
    assert!(nav_is_active(Shell::Mobile, true, true));
    assert!(nav_is_active(Shell::Desktop, true, true));

    // Here, one push deep. The phone says "back", the desktop says "here".
    assert!(!nav_is_active(Shell::Mobile, false, true));
    assert!(nav_is_active(Shell::Desktop, false, true));
}

/// The drawer's markup is frozen: `None` is how a Dioxus attribute is
/// omitted entirely, so the phone's destination buttons gain nothing.
///
/// Checked against the SHIPPED markup and not only against this file.
/// `docs/gallery-states.json` is 49 phone states dumped out of the app on
/// a device and never hand-edited; every destination button in it opens
/// `class="drawer-item…" data-dioxus-id=` with nothing between, so an
/// added attribute — which is precisely what the desktop arm adds — has
/// nowhere to hide.
///
/// The PHONE's half of the store, since it now holds both shells. The
/// desktop's own states are full of exactly the attribute this forbids,
/// which is the whole reason the desktop arm returns `Some`: reading them
/// here would fail the test by finding the feature working.
#[test]
fn the_phone_drawer_gains_no_attribute() {
    assert_eq!(nav_tooltip(Shell::Mobile, "Chats"), None);
    assert_eq!(nav_tooltip(Shell::Desktop, "Chats"), Some("Chats"));

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery-states.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let states: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&raw).unwrap_or_default();
    assert!(!states.is_empty(), "cannot read {}", path.display());

    let mut seen = 0_usize;
    for (_, markup) in states
        .iter()
        .filter(|(key, _)| !key.starts_with(DUMP_PREFIX_DESKTOP))
    {
        for tail in markup.split("<button class=\"drawer-item").skip(1) {
            seen += 1;
            let head: String = tail.chars().take_while(|c| *c != '>').collect();
            assert!(
                head.contains("data-dioxus-id=\"") && !head.contains("title="),
                "a captured destination button reads `<button \
                 class=\"drawer-item{head}>` — the phone's drawer has \
                 gained an attribute it did not ship with"
            );
        }
    }
    assert!(seen > 0, "no captured state contains a destination button");
}

/// The host runs the desktop arm, so every rule keyed off the shell has to
/// take it as a PARAMETER rather than read `Shell::CURRENT` — otherwise
/// the mobile assertions in `views::chrome` silently assert about desktop
/// and pass. This test is here to say that out loud where the enum is
/// defined; it is the one place `CURRENT` is read in a test on purpose.
#[test]
fn a_test_run_is_the_desktop_arm_so_mobile_rules_must_be_passed_the_shell() {
    assert_eq!(Shell::CURRENT, Shell::Desktop);
}

/// `Cargo.toml`'s `[features]` table is a MARKER for `dx`, not a switch,
/// and it is enabled in every build — phones included. Measured two ways:
/// a `compile_error!` under `cfg(all(feature = <marker>, target_os =
/// "ios"))` fires under `cargo check --target aarch64-apple-ios`, and
/// `dx build --platform ios --verbose` reports
/// `features: ["desktop", "dioxus/mobile"]`. So a `cfg` on that feature
/// name is TRUE on an iPhone: it says the opposite of what it reads as.
///
/// That is a trap with precedent baked in. Until this commit, eight
/// `cfg`s in this crate were spelled with exactly that feature name, so
/// `git log` makes the wrong thing look like house style — and the arm it
/// would silently enable is the window-building one. The name cannot be
/// changed out of the trap either: `dioxus-cli-0.7.10/src/platform.rs:188`
/// matches only `web`/`desktop`/`mobile`/`native`/`liveview`/`server`, and
/// renaming the key to anything else breaks `dx check` outright. A test is
/// the only ceiling on offer, and this is it — platform is `target_os`,
/// full stop.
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
