//! The stylesheet, assembled at compile time.
//!
//! Embedded rather than served, so styling works identically under
//! `cargo run`, `dx serve` and a mobile bundle — there is no file next to the
//! binary on a phone.
//!
//! It is a `concat!` rather than one file because `assets/shared.css` is one
//! file five branches would all be appending to at once. A feature that needs
//! rules of its own brings `assets/features/<feature>.css` and replaces its
//! own placeholder line below; nothing else in this list moves. The directory
//! is part of the contract: `docs/audit.js` links `shared.css` plus everything
//! in `assets/features/`, so a stylesheet parked anywhere else audits as
//! markup with no rules against it. `assets/platform/` is the one exception,
//! and it is one on purpose — see [`PLATFORM`].

/// Every stylesheet in the app, in cascade order. `shared.css` is the design
/// system — tokens, chrome, the shared components — so it comes first and
/// everything after it is a feature's own additions.
///
/// It is named for its reach, not for a shell: this const is emitted by
/// `src/app.rs` on the phone AND on the desktop, so a rule in `shared.css` is
/// a rule in both. Its own header names the three phone-only exceptions and
/// the rule for changing anything else — an override in `assets/desktop/`,
/// not an edit there.
pub(crate) const STYLES: &str = concat!(
    include_str!("../assets/shared.css"),
    include_str!("../assets/features/recipes.css"),
    include_str!("../assets/features/skills.css"),
    include_str!("../assets/features/scheduler.css"),
    include_str!("../assets/features/extensions.css"),
    // session history (PR 7): the search box above the chats list, and the
    // rename sheet's field
    include_str!("../assets/features/session-history.css"),
);

/// `assets/shared.css` ALONE, which [`STYLES`] is not — that is this sheet
/// plus the five in `assets/features/`.
///
/// `src/inherit.rs` needs the shared design system by itself, because the
/// question it asks is about the sheet BOTH shells link and not about a
/// feature's own additions. Named here rather than `include_str!`'d there so
/// this module stays the one place a stylesheet path is written down, and held
/// to the front of `STYLES` by `the_shared_sheet_is_the_front_of_the_sheet_that_ships`
/// so it cannot become a second copy that drifts.
///
/// `cfg(test)` because only that gate reads it, and a non-test const nothing
/// calls is `dead_code` — which CI sets `-D warnings` against.
#[cfg(test)]
pub(crate) const SHARED: &str = include_str!("../assets/shared.css");

/// `css` with every `/* ... */` taken out.
///
/// The block `the_two_dark_bodies_are_one_palette` reads has a `}` INSIDE a
/// comment — it quotes the mockups' own rule,
/// `mask-image:linear-gradient(...)}` — so a brace scan that counts it ends the
/// block one declaration in and finds neither number. Stripping first is what
/// makes the scan honest, and the selector walk in `src/selfscan/stylesheet.rs` needs it for the
/// same reason at larger scale: `assets/shared.css` carries 30 banner comments
/// naming the classes below them, and a walk that read those would report every
/// name in the prose as a rule.
///
/// Module level rather than inside `mod tests` so both readers share one
/// answer; `cfg(test)` for [`SHARED`]'s reason.
#[cfg(test)]
pub(crate) fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(rest.get(..open).unwrap_or_default());
        let after = rest.get(open + 2..).unwrap_or_default();
        rest = after
            .find("*/")
            .and_then(|close| after.get(close + 2..))
            .unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// The platform-conditional sheet, emitted after [`STYLES`]. One per
/// platform that has one, and never more than one in a binary.
///
/// iOS opts the web view into Dynamic Type through
/// `font: -apple-system-body` — a keyword macOS's WKWebView also parses, and
/// resolves to a flat 13px, which would shrink `dx serve --desktop` by about
/// 19%. Android and the desktop build get an empty string and therefore the
/// browser's own 16px root, which is exactly what `assets/shared.css` was
/// authored against. The `cargo check --target aarch64-apple-ios` gate is what
/// keeps the iOS arm compiling.
///
/// macOS carries the window-chrome reservation instead, because `src/main.rs`
/// hides the titlebar on macOS and nowhere else. [`SHELL`] defaults
/// `--chrome-h` and `--traffic-w` to zero and this is the only thing that
/// raises them — so a Windows or Linux desktop build, which keeps its native
/// frame, does not also hold 52 points empty for traffic lights it does not
/// have. The two sheets are mutually exclusive by construction: nothing is
/// both iOS and macOS.
///
/// A second const rather than another line in the `concat!` above because
/// `concat!` takes literals only, so a `cfg` cannot go inside it.
///
/// Deliberately NOT in `assets/features/`: `docs/audit.js` links that whole
/// directory, and neither sheet must reach it. The audit runs in Chromium,
/// which cannot parse `-apple-system-body` at all — it simulates Dynamic Type
/// by setting the root font-size in px, at four sizes, which is the same claim
/// in the only form that browser can hear; and the macOS sheet describes a
/// window a phone frame does not have.
#[cfg(target_os = "ios")]
pub(crate) const PLATFORM: &str = include_str!("../assets/platform/ios.css");

#[cfg(target_os = "macos")]
pub(crate) const PLATFORM: &str = include_str!("../assets/platform/macos.css");

#[cfg(not(any(target_os = "ios", target_os = "macos")))]
pub(crate) const PLATFORM: &str = "";

/// The desktop shell's sheet, emitted after [`PLATFORM`].
///
/// Everything the pinned nav, the panes and the pointer tier need — hover,
/// focus rings, inline row actions — and, in two `@media (min-width: …)`
/// rules, the whole of the width story: three columns become two and then
/// one as the window narrows.
///
/// That those rules live HERE is the reason no Rust in this app observes a
/// window resize. This string is only concatenated into a desktop binary, so
/// a width breakpoint inside it is physically unreachable from a phone — which
/// means pane count needs no bridge, no `document::eval` and no extension to
/// `src/viewport.rs`, and the rule that every listened-to event costs a
/// synchronous XHR is honoured by having nothing to listen to.
///
/// A separate const rather than another line in the `concat!` above for
/// [`PLATFORM`]'s reason: `concat!` takes literals only, so a `cfg` cannot go
/// inside it.
///
/// Deliberately NOT in `assets/features/`, also for [`PLATFORM`]'s reason:
/// `docs/audit.js` links that whole directory into 402x874 PHONE frames. A
/// desktop sheet there would restyle every audited phone state into a layout
/// no phone binary can produce, and the audit would then report on it.
/// Measured rather than feared: copying the desktop sheets into
/// `assets/features/` makes a Clean tree audit at 716 findings.
///
/// `target_os` and not `feature`, following [`PLATFORM`] again: the
/// `cargo check --target aarch64-apple-ios` gate runs with default features,
/// which is `desktop`.
///
/// A `concat!` of `assets/desktop/` rather than one file, for [`STYLES`]'s
/// reason at a larger scale: one 4278-line sheet is one file every branch of a
/// wide redesign appends to at once, and parallel appends have already left it
/// carrying the same declaration twice. A region that needs rules of its own
/// brings its own `assets/desktop/<nn>-<region>.css` and nothing else in this
/// list moves. It was fifteen files and is thirteen: `60-sidebar-extra.css`
/// and `98-home-sched.css` were named for where their rules SAT rather than
/// for a region — the split cut the old sheet in filename order, so rules
/// appended late to it landed late — and #154 and #155 put them back beside
/// what they style, in `30-sidebar-list.css` and `40-home-chat.css`. Moving a
/// rule between these files moves it in the cascade, which is why that was two
/// commits after the split and not part of it, and why each carries the
/// computed-style diff that proved nothing moved.
/// **The filename prefixes ARE the cascade order**: they are
/// zero-padded so that Rust's `sort`, JS's `Array.prototype.sort` and Python's
/// `sorted` all produce this same sequence, because the two other places that
/// link these sheets — `docs/audit.js` and `scripts/capture-gallery.py` — read
/// the directory rather than restating the list, and a sheet that sorts to a
/// different slot there is a different cascade from the one that ships.
/// Renumber nothing without renumbering everything after it.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(crate) const SHELL: &str = "";

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(crate) const SHELL: &str = concat!(
    include_str!("../assets/desktop/00-tokens.css"),
    include_str!("../assets/desktop/10-sidebar-frame.css"),
    include_str!("../assets/desktop/20-plane-switch.css"),
    include_str!("../assets/desktop/30-sidebar-list.css"),
    include_str!("../assets/desktop/40-home-chat.css"),
    include_str!("../assets/desktop/50-band.css"),
    include_str!("../assets/desktop/55-panes.css"),
    include_str!("../assets/desktop/65-responsive.css"),
    include_str!("../assets/desktop/70-overrides.css"),
    include_str!("../assets/desktop/80-measure.css"),
    include_str!("../assets/desktop/90-inspector.css"),
    include_str!("../assets/desktop/95-transcript.css"),
    include_str!("../assets/desktop/97-home-code.css"),
);

/// [`SHELL`]'s parts, named, in the same order — so a test that finds a fault
/// in the concatenated string can say WHICH file carries it. A whole-sheet
/// assertion that reports "unbalanced braces" against 165k characters names
/// nothing; the same assertion over this array names one 124-line file.
///
/// `cfg(test)` because only tests read it, and a non-test const nothing calls
/// is `dead_code` — which CI sets `-D warnings` against.
#[cfg(test)]
pub(crate) const SHELL_PARTS: &[(&str, &str)] = &[
    (
        "00-tokens.css",
        include_str!("../assets/desktop/00-tokens.css"),
    ),
    (
        "10-sidebar-frame.css",
        include_str!("../assets/desktop/10-sidebar-frame.css"),
    ),
    (
        "20-plane-switch.css",
        include_str!("../assets/desktop/20-plane-switch.css"),
    ),
    (
        "30-sidebar-list.css",
        include_str!("../assets/desktop/30-sidebar-list.css"),
    ),
    (
        "40-home-chat.css",
        include_str!("../assets/desktop/40-home-chat.css"),
    ),
    ("50-band.css", include_str!("../assets/desktop/50-band.css")),
    (
        "55-panes.css",
        include_str!("../assets/desktop/55-panes.css"),
    ),
    (
        "65-responsive.css",
        include_str!("../assets/desktop/65-responsive.css"),
    ),
    (
        "70-overrides.css",
        include_str!("../assets/desktop/70-overrides.css"),
    ),
    (
        "80-measure.css",
        include_str!("../assets/desktop/80-measure.css"),
    ),
    (
        "90-inspector.css",
        include_str!("../assets/desktop/90-inspector.css"),
    ),
    (
        "95-transcript.css",
        include_str!("../assets/desktop/95-transcript.css"),
    ),
    (
        "97-home-code.css",
        include_str!("../assets/desktop/97-home-code.css"),
    ),
];

// The phone's stylesheet is exactly what it was, and this is the whole of that
// claim in one line: `STYLES` and `PLATFORM` are untouched by the desktop
// branch, so if `SHELL` is empty on a phone then the string the web view is
// handed is byte-for-byte the one it was handed before. Checked at COMPILE
// time on the targets it is about, which is the only place it can be checked —
// `cargo test` runs the desktop arm.
#[cfg(any(target_os = "ios", target_os = "android"))]
const _: () = assert!(SHELL.is_empty());

#[cfg(test)]
mod tests;
