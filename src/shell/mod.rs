//! Which shell the app wears.
//!
//! PLATFORM decides this, and only platform. A desktop window dragged narrow
//! is a narrow DESKTOP app: its rows keep their inline action icons, it still
//! has no swipe tray and no pull-to-refresh, and the nav stays pinned. It does
//! not become the phone. The mobile shell is not compiled into a Mac binary at
//! all, so it cannot appear there by accident, and the desktop shell cannot
//! appear on a phone.
//!
//! WIDTH decides one thing, and it is not decided here: how many columns
//! `assets/desktop/` draws. Those sheets are desktop-only (see [`crate::css`]),
//! so their `@media (min-width: …)` rules are physically unreachable from a phone
//! binary — which is why no Rust in this app observes a window resize. The rule
//! in `src/viewport.rs` (the native renderer sends every listened-to event
//! through a synchronous XHR) is honoured here by having nothing to listen to.
//!
//! `target_os` rather than `feature`, following `src/css.rs`: the
//! `cargo check --target aarch64-apple-ios` gate runs with DEFAULT features,
//! so a `feature`-gated mobile arm would compile nowhere that gate can see.
//! `Cargo.toml` now says the same thing about the renderer itself — the
//! `dioxus/desktop` feature is turned on by a target-conditional dependency
//! table rather than by a flag on the command line — so there is no
//! configuration in which the two disagree.

use dioxus::prelude::*;

use crate::icons::Icon;
use crate::nav::Destination;
// `render_group` is the only reader of both, and it is compiled on phones
// alone — see the `cfg` on it below.
#[cfg(any(target_os = "ios", target_os = "android"))]
use crate::nav::{Group, DESTINATIONS};
use crate::state::AppCtx;

#[cfg(any(target_os = "ios", target_os = "android"))]
mod mobile;
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(crate) use mobile::AppShell;

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod desktop;
#[cfg(all(test, not(any(target_os = "ios", target_os = "android"))))]
pub(crate) use desktop::home::Home;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) use desktop::AppShell;
/// The window's floor, re-exported for `main.rs`, which is where a window is
/// built. The number and its derivation live beside the breakpoints it has to
/// agree with — and beside the test that checks that it does.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) use desktop::MIN_INNER;

/// Which shell is compiled in, as a VALUE.
///
/// The component above is `cfg`-gated, because only one shell is ever built.
/// The presentation rules that hang off the platform are not: they are total
/// functions of this enum, so `cargo test` runs BOTH arms in one process on
/// any host. A `#[cfg]` at each of those leaves would mean the mobile arm was
/// verified by nothing at all — `cargo test` builds for the host, which is a
/// desktop target, and the iOS gate is a `cargo check`, which proves only
/// that the arm parses.
///
/// That matters more here than it usually would: the promise this whole branch
/// makes is that mobile rendering does not change, and a claim no test can
/// execute is a claim nobody can check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shell {
    Mobile,
    Desktop,
}

impl Shell {
    /// The one platform `cfg` in the shell.
    pub(crate) const CURRENT: Self = if cfg!(any(target_os = "ios", target_os = "android")) {
        Self::Mobile
    } else {
        Self::Desktop
    };
}

// Not decoration. `cargo check --target aarch64-apple-ios` proves the mobile
// arm compiles and nothing else in this repo proves it was SELECTED — and the
// list above is a list, so the failure mode is a target quietly missing from
// it. Android is exactly that case: nothing in CI builds for Android today, so
// if `target_os = "android"` were dropped here the Android build would take
// the desktop shell and no gate would say so. These make the check say it.
#[cfg(any(target_os = "ios", target_os = "android"))]
const _: () = assert!(matches!(Shell::CURRENT, Shell::Mobile));
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const _: () = assert!(matches!(Shell::CURRENT, Shell::Desktop));

/// What this shell's DOM dumps are keyed under, prefixed onto the destination
/// key in `src/app.rs`.
///
/// `docs/gallery-states.json` is ONE store and both shells write into it. The
/// key `src/domdump.rs` emits is `Destination::key`, which is a fact about the
/// destination and identical on both — so a desktop `chats` and a phone
/// `chats` are the same string, and whichever log was read last would win.
/// Nothing would say so: the store would still hold 49 plausible states and
/// `docs/audit.js` would go on reporting them clean while auditing one shell's
/// markup against the other's list of screens.
///
/// It cannot be done in `DUMP_JS`. That string is installed by a hook `app.rs`
/// calls ABOVE the shell split — deliberately, because which markup a
/// destination produces is the shell's business and what the dump is called is
/// not — and the browser has no way to ask which binary it is running in. So
/// the one thing the JS cannot know is handed to it as a value, from the one
/// module that is `cfg`'d on exactly that question.
///
/// The phone's prefix is the empty string and that is load-bearing, not a
/// default: the 49 keys already in the store, the `LABELS` table in
/// `scripts/capture-gallery.py` and every phone finding `docs/audit.js` has
/// ever reported are all keyed on the bare name. A prefix on that side would
/// silently retire all of them.
///
/// `debug_assertions` only, following `src/domdump.rs` — a release build
/// contains no dump machinery and would carry this as dead code.
#[cfg(debug_assertions)]
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(crate) const DUMP_PREFIX: &str = "";

#[cfg(debug_assertions)]
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) const DUMP_PREFIX: &str = DUMP_PREFIX_DESKTOP;

/// What a DESKTOP state's key starts with, whatever this binary is.
///
/// [`DUMP_PREFIX`] answers "what do MY dumps get called", which is a different
/// question from "which of these captured states is the desktop's" — and the
/// tests that read `docs/gallery-states.json` ask the second one. They run on
/// this host, which is a desktop target, so asking them through `DUMP_PREFIX`
/// would work today and mean the wrong thing: it would resolve to `""` in a
/// build for a phone and filter the whole store away.
///
/// `scripts/capture-gallery.py` and `docs/audit.js` both partition on this
/// same string, and neither can be reached from here — so it is a literal in
/// three places, and the two of them that are checkable by a compiler are the
/// two in this file.
///
/// Dead on a phone, and it has to stay compiled there anyway. `DUMP_PREFIX` is
/// the only non-test reader and on iOS it resolves to `""` from the arm above,
/// so the constant is reachable from nothing but `#[cfg(test)]` code — which
/// `cargo check --package goose-mobile --target aarch64-apple-ios` does not
/// build. CI runs that command with `RUSTFLAGS: -D warnings`, so `dead_code`
/// there is a red build. Deleting it is not the fix: the tests that read
/// `docs/gallery-states.json` have to ask "which of these is the desktop's"
/// on every target, and the answer must not depend on which one they are
/// compiled for.
#[cfg(debug_assertions)]
#[cfg_attr(
    any(target_os = "ios", target_os = "android"),
    expect(
        dead_code,
        reason = "read only by tests and by the desktop arm of DUMP_PREFIX; \
                  the iOS check builds neither"
    )
)]
pub(crate) const DUMP_PREFIX_DESKTOP: &str = "desktop-";

// The phone's half of that claim, checked at COMPILE time on the targets it is
// about, in the shape `src/css.rs` already uses for the same kind of promise.
// A phone binary that started prefixing would rename all 49 captured states at
// once, and the only symptom would be an audit that has quietly stopped
// covering the screens it says it covers.
#[cfg(debug_assertions)]
#[cfg(any(target_os = "ios", target_os = "android"))]
const _: () = assert!(DUMP_PREFIX.is_empty());

/// The machine the reader is at, named as the reader would name it.
///
/// THE GENERAL ONE. Six shared sentences need this noun and they are spread
/// over four files, three of which compose their copy a layer below the view
/// that renders it — so it cannot live in a view. It started as
/// `views::settings::tailscale_host`, which is #145's fix, and moved here whole
/// when #161 turned up nine more sites for it.
///
/// TAKES THE SHELL, and deliberately does not read [`Shell::CURRENT`] itself.
/// `cargo test` runs on a host, where `CURRENT` is always [`Shell::Desktop`],
/// so a phone assertion against an ambient read would be an assertion about the
/// desktop arm passing under a phone's name. The call site passes the `const`,
/// so the choice is still made at compile time with no `cfg` and no branch in
/// the binary, and `src/views/` keeps its zero `cfg(target_os)`.
///
/// "computer" and not "Mac": [`Shell::Desktop`] is every target that is not iOS
/// or Android (see the top of this file), so naming the hardware would just be
/// a different wrong answer on Linux and Windows.
///
/// Not every phone word is a device word, and this is not the answer to all of
/// them. Three of #161's sites turned out to be claims about this CLIENT rather
/// than about hardware — what can reach an OAuth consent screen, what a form
/// can edit, where a secret is not stored — and the honest wording there drops
/// the device instead of renaming it. `src/voice.rs` is the gate that asks the
/// question; it does not answer it.
pub(crate) const fn this_device(shell: Shell) -> &'static str {
    match shell {
        Shell::Mobile => "this phone",
        Shell::Desktop => "this computer",
    }
}

/// The tooltip on a destination button.
///
/// `None` on the phone, where nothing hovers and the label is right there.
///
/// `Some` on the desktop, and it is not decoration there: at the narrowest
/// width the pinned nav collapses to a 56px icon rail, and a column of glyphs
/// with no way to ask what they are is a navigation you have to learn. The
/// label itself stays in the DOM at that width — `assets/desktop/`
/// collapses it to a zero-size box rather than removing it — so the button's
/// accessible name is unchanged and this is the pointer's copy of it.
///
/// Returned as data so the phone's answer is a thing a test can hold. `None`
/// is what keeps the drawer's markup byte-identical: Dioxus omits an attribute
/// whose value is `None`, so the phone's button gains nothing at all.
pub(crate) const fn nav_tooltip(shell: Shell, label: &'static str) -> Option<&'static str> {
    match shell {
        Shell::Mobile => None,
        Shell::Desktop => Some(label),
    }
}

/// Whether a destination paints itself as where you are.
///
/// Two shells, two questions, because the two shells put the nav in different
/// relationships to the screen.
///
/// On the PHONE the drawer is an overlay over one screen, and the rule
/// `src/nav.rs` states is that a destination is "here" only when its stack is
/// at its root: from a chat, Chats is somewhere to go *back* to. Unchanged —
/// the mobile arm is `at_root` and nothing else, which is the expression this
/// replaces, verbatim.
///
/// On the DESKTOP the nav is pinned beside the columns it navigates, and
/// `at_root` said something false there. Open anything and the pill went out:
/// Chats' own list was still on screen, the chat it opened was in the column
/// beside it, and NO destination in the nav was marked — while the list, one
/// column over, was marking the open row. Highlight where you are not, no
/// highlight where you are. So the desktop asks the question its layout can
/// answer: is this destination's stack the one on screen, at whatever depth.
/// That is `Destination::key`, which is already the app's answer to "which
/// destination is showing" (`nav::current` finds the current one with it), so
/// the pill cannot disagree with the columns.
///
/// Two `bool`s rather than the destination and the context, for
/// [`nav_tooltip`]'s reason: a rule taken as data is a rule a test can hold,
/// and the promise this branch is under is about the arm that no test run on
/// this host ever executes.
pub(crate) const fn nav_is_active(shell: Shell, at_root: bool, on_screen: bool) -> bool {
    match shell {
        Shell::Mobile => at_root,
        Shell::Desktop => on_screen,
    }
}

/// One labelled band of destinations, for the phone drawer.
///
/// THE PHONE'S ALONE now, and compiled only there. It used to serve both
/// shells — the overlay drawer and the pinned desktop nav painted the same
/// list off the same table — but the desktop arranges its nav by
/// [`crate::nav::Plane`] rather than by [`Group`], so it iterates a plane's
/// own destinations and calls [`render_destination`] directly. What the two
/// shells still share is the ROW, which is where the two-copies-would-disagree
/// argument moved with it.
///
/// The `cfg` rather than nothing: an ungated helper whose only caller is behind
/// a `cfg` is dead code on every other target, which is the reasoning
/// `nav::screen` already carries — and `cargo clippy -D warnings` is right to
/// say so.
///
/// An empty group renders nothing at all, header included: until the features
/// land there is no Library to head, and a heading over a gap is the app
/// promising something it does not have.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(crate) fn render_group(ctx: &AppCtx, group: Group) -> Element {
    let items: Vec<&'static Destination> = DESTINATIONS
        .iter()
        .filter(|dest| dest.group == group)
        .collect();
    if items.is_empty() {
        return rsx! {};
    }
    let ctx = *ctx;

    rsx! {
        if let Some(header) = group.header() {
            div { class: "drawer-group", "{header}" }
        }
        for dest in items {
            {render_destination(&ctx, dest)}
        }
    }
}

/// ONE destination, as a row you can press.
///
/// Extracted from `render_group` when the desktop stopped arranging its nav
/// by [`crate::nav::Group`] and started arranging it by [`crate::nav::Plane`]. The two
/// shells now choose DIFFERENT rows in a different order, and this is the part
/// that has to stay identical: a second copy of this markup is how one shell
/// grows a hover state, an `aria-current` or a keyboard affordance the other
/// silently lacks.
///
/// The drawer close stays in here rather than moving to the phone's call site.
/// It reads as phone-shaped and it is — but `ctx.drawer_open` is false on the
/// desktop at all times and nothing there can open it, so this writes false
/// over false. Hoisting it into `render_group` would put the one line two
/// shells share in the one function only one of them calls.
pub(crate) fn render_destination(ctx: &AppCtx, dest: &'static Destination) -> Element {
    let ctx = *ctx;
    rsx! {
        button {
            key: "{dest.id}",
            class: if nav_is_active(
                Shell::CURRENT,
                (dest.at_root)(&ctx),
                (dest.key)(&ctx).is_some(),
            ) { "drawer-item active" } else { "drawer-item" },
            title: nav_tooltip(Shell::CURRENT, dest.label),
            onclick: move |_| {
                (dest.go)(&ctx);
                let mut open = ctx.drawer_open;
                open.set(false);
            },
            Icon { name: dest.icon }
            "{dest.label}"
        }
    }
}

#[cfg(test)]
mod tests;
