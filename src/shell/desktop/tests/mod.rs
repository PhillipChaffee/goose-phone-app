use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

use dioxus::document::{Document, Eval, EvalError, Evaluator};
use dioxus::prelude::*;

use super::MIN_INNER;
use super::{band_after, band_counts, conn_of, crumb_parts, seg_count, standing_line};
use super::{
    inspector, nav_toggle_label, use_arrival, use_arrival_refresh, use_dismiss_key, use_nav_key,
    use_refresh_key, PanelChord, DISMISS_KEY, NAV_KEY, REFRESH_KEY,
};
use super::{window_title, CrumbParts};
use crate::nav::Plane;
use crate::nav::{Destination, DESTINATIONS};
use crate::state::{AppCtx, ConnState};

mod badges;
mod band;
mod chrome;
mod coverage;
mod layout;
mod panels;
mod shortcuts;
mod sidebar;

// The layout's numbers. None of them appears in the binary — the
// columns are drawn by `assets/desktop/` and nothing else, which is
// exactly what keeps every resize listener out of this app. They live
// here because being checkable is the only job they have.
/// The sidebar's width, and the mockups' number — read out of their CSS
/// (`grid-template-columns: 268px minmax(0,1fr) 344px`) rather than off
/// the picture.
///
/// It grew from 212 when the plane's list moved into it. That was not a
/// preference: measured in Chromium against the real sheets, the old list
/// view's title box renders 0px wide at 212 and 25px at 270, and reaches
/// its former parity only near 390. 268 is the design's answer, and it is
/// wide enough for the compact row `sidebar.rs` renders instead. Still
/// inside goose's own 160..400 band for the same panel
/// (`ui/desktop/src/components/Layout/constants.ts`).
const NAV: u32 = 268;

/// The narrowest a content column is allowed to get.
///
/// The app's own floor, not a guess: `docs/design.md` records that "320pt is a
/// defensive width rather than a device; the narrowest this app really meets
/// is 360", and `node docs/measure-composer.js 360` is a gate. Below it the
/// composer's chip row is documented to fail.
const CONTENT_MIN: u32 = 360;

/// Where the sidebar stops reserving a column and starts floating over
/// one.
///
/// The sum of the two above, and the only breakpoint this shell has left.
/// There used to be two — a three-column sum and a two-column one — because
/// there used to be three columns; the list moved into the sidebar and took
/// the middle one with it.
///
/// Below this the sidebar becomes an overlay rather than a 72px rail. The
/// rail is gone with the same restructure: it worked while the sidebar
/// held seven destination icons and cannot survive it holding a list,
/// because 14px of content box is not a session title. `MIN_INNER` is
/// unchanged at 480 — a content column with an overlay available is a
/// usable window, so nothing forces the floor up.
pub(crate) const OVERLAY: u32 = NAV + CONTENT_MIN;

// ---- reading the shell's source, without reading these tests ---------
//
// Four of the assertions below are of the form "the shell still writes the
// thing the stylesheet reads", which is a question no compiler in this
// build can answer: Rust writes an attribute or a class, CSS is the only
// thing that reads it, and nothing connects them. They were written as
// `include_str!` of the shell's own file and a `contains` — and the file that pulls
// in is THIS one, test module and all, so each needle was supplied by the
// assertion asking for it and the suite could not fail. Measured: with
// `use_fullscreen`, its call site and the `data-fullscreen` attribute all
// deleted, `cargo test --package goose-mobile` reported 231 passed, 0
// failed; with the band's `ConnBadge` and the `data-detail` attribute
// deleted, the ten tests in this module were ten passes.
//
// `crate::selfscan::code_of` is the repair and its module comment carries
// the whole argument, including the two stronger mechanisms that were
// tried and rejected. What is left here is the two slices, which ask a
// sharper question than the old scans did: not whether the file mentions
// the attribute but which ELEMENT carries it.
//
// That is not a hypothetical distinction. `data-fullscreen` has already
// moved element once in this feature's short life — it was on `.app`,
// written by JS, with `assets/platform/macos.css` selecting
// `.app[data-fullscreen="true"] > .shell` to match, and both halves came
// across to `.shell` together in ece4857. A move is exactly what a
// file-wide `contains` cannot see: it goes on finding the string wherever
// it lands, so a half-finished move — render across, sheet not, or the
// reverse — reads as a working feature. Nothing else in the repo asks
// either, `docs/audit.js` least of all: the audit sets `data-nav` and
// `data-fullscreen` on `.shell` itself before it measures, so it would
// report a clean grid against a shell that writes neither.

/// `src/shell/desktop/mod.rs` with this test module, and every comment, taken
/// out of it.
fn shell_code() -> String {
    crate::selfscan::code_of("src/shell/desktop/mod.rs", include_str!("../mod.rs"))
}

/// The attributes on the `.shell` div — the element `assets/desktop/`
/// and `assets/platform/macos.css` key every state rule they have off.
fn shell_attributes() -> String {
    let code = shell_code();
    block(&code, "class: \"shell\",", "header {").to_owned()
}

/// What the window's own bar renders. The other half of the same
/// question: `.shell-chrome` is where the connection badge has to be,
/// because `assets/desktop/` hides every pane's copy of it
/// unconditionally.
fn chrome_band() -> String {
    let code = shell_code();
    block(
        &code,
        "header { class: \"shell-chrome\",",
        "div { class: \"shell-body\",",
    )
    .to_owned()
}

/// What the sidebar renders: everything inside `.navcard`.
///
/// The third slice, and the same question the other two ask — not whether
/// the file mentions a class but which ELEMENT carries it. The switch,
/// the destination list and the footer are three siblings whose ORDER is
/// the layout (`.drawer-nav` is the only one of the three that scrolls, so
/// a switch that drifted inside it would scroll away), and a file-wide
/// `contains` cannot tell any of them apart.
///
/// It ends at `section { class: "pane`, and the choice of terminator is
/// the whole care here — a care that has since been collected, which is
/// why this reads in the past tense. It used to end at
/// `if let Some(root) = dest.root` — the line that guarded the list column
/// — and the three-column restructure (#40) deleted exactly that line:
/// the list moved into the sidebar and the content area stopped being
/// conditional. Ending there would have taken three tests red at once with
/// a message about a slice that ran to the end of the file, naming no
/// feature and pointing at nothing.
///
/// `section { class: "pane` survived it, because it is a prefix of what
/// followed the sidebar before (`pane pane-list`) AND of what follows it
/// now (`pane pane-main`, the only pane left — `.pane-list` and
/// `.pane-detail` were both deleted with the middle column). It is also
/// not `chrome_band`'s terminator, which `div { class: "shell-body",`
/// already is — two slices sharing an end anchor is two slices that
/// cannot both be right once anything moves between them.
fn nav_card() -> String {
    let code = shell_code();
    block(
        &code,
        "div { class: \"navcard\",",
        "section { class: \"pane",
    )
    .to_owned()
}

/// One rsx block: what lies between the thing that opens it and the thing
/// that opens whatever comes next.
///
/// Deliberately crude — it counts no braces, and does not need to. Both
/// call sites bound a run of attributes or of children by the element that
/// follows it, and rustfmt keeps each of those on a line of its own. The
/// failure modes of a crude slice are a slice that is empty and a slice
/// that runs to the end of the file, and both of them would make every
/// assertion below vacuous rather than wrong, so both ends assert.
fn block<'a>(code: &'a str, opens: &str, ends_before: &str) -> &'a str {
    let after = code.split_once(opens).map(|(_, rest)| rest);
    assert!(
        after.is_some(),
        "src/shell/desktop/mod.rs no longer contains `{opens}`, so the block \
         this test reads is not there to be read"
    );
    let after = after.unwrap_or_default();
    let body = after.split_once(ends_before).map(|(body, _)| body);
    assert!(
        body.is_some(),
        "`{opens}` is no longer followed by `{ends_before}`, so this slice \
         would run to the end of the file and stop saying anything about \
         where anything is"
    );
    body.unwrap_or_default()
}
