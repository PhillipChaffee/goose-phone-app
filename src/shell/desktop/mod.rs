//! The desktop shell: a pinned nav, a list, and what the list opens.
//!
//! Three columns — nav, list, detail — and `assets/desktop/` reflows them
//! to two and then to one as the window narrows. NONE of that is decided here.
//! The breakpoints are `@media` rules in a stylesheet a phone binary does not
//! contain, so pane count costs zero Rust and nothing in this app listens to a
//! resize. What this file decides is what goes IN the columns, which is a
//! question about the destination rather than about the window.
//!
//! What it does not have, on purpose: no swipe tray (the rows carry their
//! actions inline, `src/views/chrome.rs`), no pull-to-refresh (a mount
//! re-fetch and ⌘R below), no hamburger (the phone's is hidden by
//! `assets/desktop/`; the nav's own toggle is below), and no drag-resize on
//! the nav.
//!
//! The nav DOES collapse, and that is the one thing about it the window gets a
//! say in. It starts open every launch and nothing persists the choice: the
//! default is the feature, and a nav that remembered being shut would open one
//! day into a window with no navigation in it and no explanation.

use dioxus::prelude::*;

pub(super) mod home;
mod inspector;
mod sidebar;

use std::fmt::Write as _;

use crate::icons::Icon;
use crate::nav::{self, Destination, Plane};
use crate::shell::render_destination;
use crate::state::{AppCtx, ConnState};

/// The smallest the window may be dragged to, in logical points.
///
/// A floor, not a preference, and every part of it is derived.
///
/// 480 wide is the rail plus 424 of content. 424 is wider than 402 — the frame
/// every state in `docs/style-gallery.html` is audited in — and wider than the
/// 360 `docs/measure-composer.js` is gated at, so the single content column at
/// the floor is still inside territory this app is measured in. It is also
/// exactly the `minWidth` goose's own desktop app ships
/// (`ui/desktop/src/main.ts`), which is a shipping precedent in this domain
/// arriving at the same number from the other direction.
///
/// 560 tall is the nav's own intrinsic height with slack: seven destinations
/// at `.drawer-item`'s 48px `min-height` is 336, plus the wordmark and the
/// padding is about 440. Shorter than that is survivable — `.drawer-nav` is
/// `overflow-y: auto` and simply scrolls — but it is the first thing to give,
/// so it is where the floor belongs. goose ships 400; the extra is the
/// composer, which that app does not put in a column.
/// No gate of its own: this module is compiled only where a window exists,
/// because `src/shell/mod.rs` declares it under
/// `not(any(target_os = "ios", target_os = "android"))` and `Cargo.toml`
/// gives `dioxus` its `desktop` feature under that same predicate. There is
/// no longer a flag that can put the two out of step.
pub(crate) const MIN_INNER: (f64, f64) = (480.0, 560.0);

/// Refresh what is on screen. ⌘R on a Mac, Ctrl+R everywhere else.
///
/// A JS listener and not a Rust `onkeydown`, for the reason written above
/// `CLOSE_OPEN_ROW` in `src/viewport.rs`: the native renderer sends every
/// listened-to event through a synchronous XHR, and a document-level keydown
/// handler in Rust would put a blocking round trip on every character typed
/// into the composer. JS owns the chord; Rust hears one message per press.
///
/// What it sends is the same `data-refresh` string the pull gesture sends, so
/// `crate::viewport::refresh_named` is one `match` serving both and a list
/// cannot be refreshable by one route and not the other.
///
/// Every mounted scroller, deduplicated: this shell has a list column and a
/// detail column on screen at once, and "refresh this view" means both. The
/// Scheduler is the case that proves it — its list and its job detail both
/// answer to `scheduler`, and the `Set` is what stops that being two fetches.
///
/// `preventDefault` is load-bearing, and it is taken for the WHOLE
/// modifier+`r` family rather than just the plain chord. ⌘R and ⌘⇧R are both
/// the web view's own reload, which would throw away the whole app —
/// connection, drafts and all — to re-fetch a list; swallowing one and letting
/// the other through would mean a stray Shift reloaded the app. So the guard
/// on the other modifiers runs AFTER `preventDefault`, not before it, and the
/// case-insensitive compare is what makes one test cover ⇧ and Caps Lock
/// alike.
///
/// That is enough on macOS, which is what this app targets. On Windows it
/// would not be: `WebView2` handles its browser accelerator keys ahead of web
/// content, so Ctrl+R can reload before this listener is consulted, and the
/// fix there is `AreBrowserAcceleratorKeysEnabled(false)` in the wry config
/// rather than anything in this string. Written down rather than done, because
/// Windows is "if it falls out for free" and there is no Windows run to check
/// it against.
const REFRESH_KEY: &str = r"
(() => {
  if (window.__refreshKeyWired) return;
  window.__refreshKeyWired = true;
  document.addEventListener('keydown', (e) => {
    if (!e.key || e.key.toLowerCase() !== 'r') return;
    if (!e.metaKey && !e.ctrlKey) return;
    e.preventDefault();
    if (e.altKey || e.shiftKey) return;
    const names = new Set();
    for (const el of document.querySelectorAll('[data-refresh]')) {
      if (el.dataset.refresh) names.add(el.dataset.refresh);
    }
    for (const name of names) dioxus.send(name);
  });
})();
";

/// Escape closes what is open over the page.
///
/// The one keyboard expectation a Mac user brings to a dialog, and the app had
/// no answer for it: with "Delete this chat?" up, Escape did nothing at all.
///
/// Entirely in JS, with no message back to Rust, and that is the design rather
/// than a shortcut. Every sheet in this app owns its own `use_signal` in its
/// own view — `ctx.scheduler.sheet`, a `confirm_delete` local, a `menu` local —
/// so a Rust-side Escape would mean a registry of open dialogs for the shell to
/// close, which is state this shell does not have and should not grow. What it
/// does instead is press the control that is already on screen and already
/// means cancel, which is why a dialog that gains a third button gets this for
/// free and a dialog that removes its cancel correctly stops answering.
///
/// WHICH control is the whole care in this string. A `.modal-actions` button
/// cannot be picked by position: the permission prompt's buttons come from the
/// backend in the backend's order, and `views/chat.rs`'s
/// `permission_button_class` paints "Always allow" as `.btn.secondary` — so
/// "click the secondary" would answer a permission request with the broadest
/// possible grant. `p.modal-body` is rendered by `views::mod::Confirm` and by
/// nothing else in the app, so it is the discriminator: inside a Confirm,
/// Cancel is `.btn.secondary` and is the first action; anywhere else the only
/// safe move is the backdrop, which dismisses the sheets that opted into it
/// (rename, the overflow menu, the pickers) and correctly does nothing to a
/// permission prompt, which is a question that has to be answered.
///
/// `preventDefault` only when something was actually dismissed, so Escape
/// keeps whatever meaning it has elsewhere — a native `<select>`, an IME —
/// when no dialog is up.
///
/// AND THE OVERLAID SIDEBAR, which is the second thing in this shell that is
/// over the page rather than on it. Below 628 the two columns do not both fit
/// — `NAV` 268 plus `CONTENT_MIN` 360 is exactly 628 — so `65-responsive.css`
/// floats the panel on the content, and until the scrim landed there was no
/// way out of it but the band toggle it came in by. #215 is that, and 25 of
/// `docs/audit.js`'s 27 occlusion pairs were it.
///
/// It joins this listener rather than bringing its own, and it does so on this
/// one's own terms: no message back to Rust, no registry, just a press on the
/// control already on screen that already means dismiss. `.nav-scrim` has an
/// `onclick` that shuts the nav, so clicking it IS the dismissal — the key and
/// the pointer reach the sidebar through one path, and a scrim that ever stops
/// closing the panel stops answering Escape in the same commit.
///
/// AFTER the dialog and not before, because a confirm raised from the content
/// column can be open with the sidebar over it, and Escape means the innermost
/// thing first. That ordering is why the sidebar's arm lives inside the
/// `!back` branch instead of ahead of it.
///
/// THE COMPUTED VISIBILITY, AND NOT THE ELEMENT'S EXISTENCE. The scrim is
/// rendered in every state — the shell's standing rule, the one the inspector
/// column is rendered under — so `querySelector` finds it at 1440 too, where
/// the sidebar is a COLUMN and Escape must leave it alone. Whether the panel
/// is an overlay is a fact only the sheet has, `nav_open` being `true` in both
/// cases, so this asks the sheet: `65-responsive.css` reveals the scrim in one
/// rule under one width query, and `visibility` is what that rule flips.
const DISMISS_KEY: &str = r"
(() => {
  if (window.__dismissKeyWired) return;
  window.__dismissKeyWired = true;
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    const back = document.querySelector('.modal-backdrop');
    if (!back) {
      const scrim = document.querySelector('.nav-scrim');
      if (!scrim || getComputedStyle(scrim).visibility === 'hidden') return;
      e.preventDefault();
      scrim.click();
      return;
    }
    const dialog = back.querySelector('.modal');
    const cancel = dialog && dialog.querySelector('.modal-body')
      ? dialog.querySelector('.modal-actions > .btn.secondary')
      : null;
    e.preventDefault();
    if (cancel) cancel.click(); else back.click();
  });
})();
";

/// ⌘/ shows and hides the nav. Ctrl+/ everywhere else.
///
/// The chord is goose's own: `toggleNavigation: 'CommandOrControl+/'`
/// (`ui/desktop/src/utils/settings.ts`), bound there to a View ▸ Toggle
/// Navigation menu item. Two apps that look like one product should not
/// disagree about the key that hides the same panel.
///
/// JS rather than a Rust `onkeydown`, for `REFRESH_KEY`'s reason — a
/// document-level keydown handler in Rust puts a blocking synchronous XHR on
/// every character typed into the composer.
///
/// `e.code` is not consulted and `e.key` is, deliberately: on a US layout the
/// slash is `Slash`, but on AZERTY it is Shift+colon and on a German layout it
/// is Shift+7. Matching the CHARACTER is what makes the chord the same chord
/// on every keyboard, and it is why the shift guard the other two listeners
/// carry is absent here — reaching `/` at all requires Shift on most of
/// Europe.
///
/// `preventDefault` only after the chord has been recognised, which is the
/// same shape `REFRESH_KEY` uses and for a weaker reason: nothing in a web
/// view claims ⌘/ today, so there is probably nothing to swallow. It is taken
/// anyway because the alternative is a key that both toggles the nav and does
/// whatever the platform decides ⌘/ means next.
const NAV_KEY: &str = r"
(() => {
  if (window.__navKeyWired) return;
  window.__navKeyWired = true;
  document.addEventListener('keydown', (e) => {
    if (e.key !== '/') return;
    if (!e.metaKey && !e.ctrlKey) return;
    // LOAD-BEARING, not defensive. `INSP_KEY` below is this chord with
    // Option added, so without this line the one press would toggle both
    // panels and the reader would never see the inspector move on its own.
    if (e.altKey) return;
    e.preventDefault();
    dioxus.send('toggle');
  });
})();
";

/// Cmd-Option-slash shows and hides the inspector. Ctrl+Alt+/ elsewhere.
///
/// The nav's chord with Option added, because the two panels are the same
/// gesture on opposite sides of the window and goose's own
/// `CommandOrControl+/` is already spent on the left one. `NAV_KEY`'s
/// `altKey` guard is what keeps the two apart, and its comment now says so.
///
/// JS rather than a Rust `onkeydown`, for `REFRESH_KEY`'s reason. BOTH
/// characters are matched because on macOS Option+/ produces a division sign,
/// so the event's `key` is not a slash at all once Option is down.
const INSP_KEY: &str = r"
(() => {
  if (window.__inspKeyWired) return;
  window.__inspKeyWired = true;
  document.addEventListener('keydown', (e) => {
    if (e.key !== '/' && e.key !== '÷') return;
    if (!e.metaKey && !e.ctrlKey) return;
    if (!e.altKey) return;
    e.preventDefault();
    dioxus.send('toggle-insp');
  });
})();
";

/// Wire the inspector chord to its own open signal.
fn use_insp_key(mut open: Signal<bool>) {
    use_effect(move || {
        let mut eval = document::eval(INSP_KEY);
        spawn(async move {
            while eval.recv::<String>().await.is_ok() {
                let now = *open.peek();
                open.set(!now);
            }
        });
    });
}

/// Wire the nav chord to the nav's own open signal.
fn use_nav_key(mut nav_open: Signal<bool>) {
    use_effect(move || {
        let mut eval = document::eval(NAV_KEY);
        spawn(async move {
            while eval.recv::<String>().await.is_ok() {
                let now = *nav_open.peek();
                nav_open.set(!now);
            }
        });
    });
}

/// Whether the window is fullscreen, as the window itself reports it.
///
/// `src/main.rs` hides the macOS titlebar, so `assets/platform/macos.css`
/// reserves a 34pt band with a 76pt indent for the traffic lights. Fullscreen
/// takes those lights away — `AppKit` hides them and re-draws them in an overlay
/// on hover near the top edge — so the indent becomes 76pt of nothing at the
/// top left of a window someone has just asked to be as large as possible.
///
/// REPORTED, not inferred, and that is the whole change. This was a JS test of
/// `innerHeight >= screen.height - 2`, on the reasoning that a fullscreen
/// window covers the display exactly while a maximised one is short by the
/// menu bar. Driven into real fullscreen it never once fired, so the block it
/// exists to switch on was dead for the life of the feature — and a heuristic
/// that is always wrong looks exactly like one that works, because both spend
/// all their time saying "not fullscreen". `tao` knows the answer; asking it
/// cannot be wrong.
///
/// A `Resized` and not a fullscreen event, because tao publishes no such
/// event: the transition arrives as a resize and the flag is read back off the
/// window. So this is a trigger, not a measurement — the 2px slack that made
/// the old inference a guess has nothing to be slack about here.
///
/// NOT A BREACH OF THE RULE IN `src/viewport.rs`. That rule is about DOM
/// events, each of which costs a synchronous XHR to reach Rust, which is why a
/// resize stream must be JS-owned. A `tao` event is not a DOM event: it is
/// already in the event loop, in this process, and reaches this closure by a
/// function call. The stream is free; only the writes are not, and `peek`
/// means the signal is written on the transition rather than on the frame.
fn use_fullscreen() -> Signal<bool> {
    use dioxus::desktop::tao::event::{Event, WindowEvent};
    use dioxus::desktop::use_wry_event_handler;

    let mut full = use_signal(|| dioxus::desktop::window().fullscreen().is_some());
    use_wry_event_handler(move |event, _| {
        if matches!(
            event,
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            }
        ) {
            let now = dioxus::desktop::window().fullscreen().is_some();
            if *full.peek() != now {
                full.set(now);
            }
        }
    });
    full
}

/// What the collapse control says it will do, which is never what it is.
///
/// A toggle's name is its ACTION, not its state — "Hide sidebar" while the
/// sidebar is showing. Both `title` (the pointer's tooltip) and `aria-label`
/// (the screen reader's name) take it, because with the nav shut the button
/// is an unlabelled glyph in an empty corner and it is the only thing on
/// screen that can bring the navigation back.
///
/// Data rather than a branch inside the component, following [`nav_tooltip`]
/// and [`nav_is_active`] in `src/shell/mod.rs`: a rule taken as a value is a
/// rule a test can hold.
///
/// [`nav_tooltip`]: crate::shell::nav_tooltip
/// [`nav_is_active`]: crate::shell::nav_is_active
/// What the New button says, per half.
///
/// The two halves keep their own vocabulary all the way down — a goose thread
/// is a chat, an `OpenCode` job is a working tree with a branch under it — and
/// the button that makes one is the last place to blur that. Data rather than
/// a branch inside the component, following [`nav_toggle_label`] below and
/// `Plane::label`: a rule taken as a value is a rule a test can hold.
const fn new_label(plane: Plane) -> &'static str {
    match plane {
        Plane::Chat => "New chat",
        Plane::Code => "New code session",
    }
}

/// What the inspector control says it will do.
///
/// "Inspector" and deliberately NOT "details": `nav::Destination`'s `Detail`
/// is already this shell's word for the CONTENT column and its `Crumb` is what
/// the band's title is drawn from, so "Show details" would name two different
/// columns in one window.
const fn insp_toggle_label(open: bool) -> &'static str {
    if open {
        "Hide inspector"
    } else {
        "Show inspector"
    }
}

const fn nav_toggle_label(open: bool) -> &'static str {
    if open {
        "Hide sidebar"
    } else {
        "Show sidebar"
    }
}

/// A COLLAPSED PANEL'S CHORD, in the one strip neither chord can hide. #138.
///
/// THE DEFECT. ⌘/ hides the sidebar and ⌘⌥/ hides the inspector, and the only
/// place either is written down is `inspector::CHORDS`, rendered as
/// `.insp-keys` INSIDE `<aside class="insp">`. So shutting the inspector took
/// both chords off screen, including the one that brings the inspector back —
/// the legend hidden by the thing it documents.
///
/// THE RULE THIS SETTLES ON: **a panel that is not on screen has its chord
/// named in the band, beside the control that also opens it.** One sentence,
/// symmetric, and it is the mockups' own behaviour stated rather than copied —
/// 30, 31 and 32 are the collapse states and each carries a `.kbd` chip beside
/// its toggle, while the uncollapsed 10-home-chat carries neither. The chips
/// are introduced BY the collapse, and this is what that means as a rule.
///
/// WHAT IT COSTS AND WHY THAT IS THE PRICE THAT WAS AFFORDABLE. A permanent
/// legend spends band width in every state, and #244 has just finished
/// arguing over that width — the crumb at 972 is a truncation because the
/// badge takes 162px, and #216 records it. Scoped to the collapse, a chip is
/// on screen only where it has something to say, and the state the issue is
/// actually about (inspector shut, nothing documenting ⌘⌥/) is exactly the
/// state that draws one.
///
/// THE ALTERNATIVE THAT WAS REJECTED, and it was rejected once before in this
/// issue's own comments: putting the chord in the toggles' `title`. It reads
/// well and adds no class, and it is not this — a tooltip is not on screen at
/// rest, `docs/audit.js` renders a static DOM and can never hover one, and the
/// width where the issue says the loss is worst is the width where the toggle
/// itself is gone and has no tooltip to show.
///
/// AND THE BAND DOES NOT NAME ⌘⌥/ BELOW 704px, which corrects the issue rather
/// than satisfying it. `90-inspector.css` hides `.insp` outright under 972 and
/// restores it only in 704..971; under 704 the toggle is hidden too. So down
/// there the chord is not merely undiscoverable, it is INERT — it flips
/// `data-insp` and nothing moves — and a band that named it would be promising
/// a key that does nothing. `50-band.css` takes the inspector's chip away at
/// the same breakpoint the toggle goes, and the sidebar's stays, because ⌘/
/// works at every width and below 628 the sidebar it opens is an overlay over
/// the whole window.
///
/// THE CHORD IS NOT SPELLED HERE. `inspector::NAV_CHORD` and
/// `INSP_CHORD` are the legend's own rows, so the two records of one chord
/// cannot drift; the class is derived from which chord it is for the same
/// reason. NOT a `class: "{…}"` interpolation, which would take this markup
/// out of `every_class_the_desktop_shell_renders_is_in_the_captured_store`'s
/// scan — dodging that gate rather than meeting it is the ground `.plane-badge`
/// rejected a `data-plane` attribute on.
///
/// `aria-hidden`, and this is the one part of the chip that is a judgement
/// rather than a rule. The chord is an accelerator for a control that is
/// already there, and that control's `aria-label` is its whole identity to a
/// screen reader — "Show inspector", eleven characters, immediately followed
/// by a keycap read as "command option slash" is noise in front of the name
/// that matters. The reader who needs the chip is the one who can see the
/// panel is gone.
#[component]
fn PanelChord(chord: inspector::Chord) -> Element {
    rsx! {
        kbd {
            class: if chord == inspector::INSP_CHORD { "chrome-kbd insp-kbd" } else { "chrome-kbd nav-kbd" },
            "aria-hidden": "true",
            "{chord.keys}"
        }
    }
}

/// THE CONNECTION THAT BELONGS TO THIS HALF.
///
/// `home::Home` already switches on exactly this and the band did not, so the
/// band spent the whole of the code plane naming the chat server.
/// `docs/gallery-states.json`'s `desktop-code-list` is the proof: a green dot
/// and "goose-mock 1.47.0" over a pane whose every row comes from the other
/// wire. It is the worst kind of wrong a status indicator can be — confidently
/// green about a thing nobody asked.
///
/// One function, because the pill, the band's counts and the plane switch's
/// counts all have to answer the same question and three copies of a `match`
/// is three chances for two of them to disagree.
pub(crate) fn conn_of(ctx: &AppCtx, plane: Plane) -> ConnState {
    match plane {
        Plane::Chat => (ctx.conn)(),
        Plane::Code => (ctx.code_conn)(),
    }
}

/// The server this half is configured against, host and port only.
fn plane_host(ctx: &AppCtx, plane: Plane) -> Option<String> {
    let settings = ctx.settings.peek();
    home::host_of(match plane {
        Plane::Chat => &settings.server_url,
        Plane::Code => &settings.code_server_url,
    })
}

/// The connection, as the mockups draw it: a dot, a word, and the host in mono.
///
/// NOT `views::ConnBadge`, and `assets/shared.css` is not edited for it: that
/// component is the phone's and reads `ctx.conn` outright, which is right on a
/// phone where there is one connection on screen at a time. It keeps the
/// `conn-badge` class, so `.pane .topbar > .conn-badge` goes on hiding every
/// pane's copy and `docs/audit.js` goes on finding this one.
#[component]
pub(crate) fn PlaneConn(plane: Plane) -> Element {
    let ctx = crate::state::use_app_ctx();
    let (class, label) = match conn_of(&ctx, plane) {
        ConnState::Disconnected => ("dot off", "offline".to_owned()),
        ConnState::Connecting => ("dot busy", "connecting\u{2026}".to_owned()),
        ConnState::Connected { agent } => ("dot on", agent),
        ConnState::Failed(_) => ("dot err", "error".to_owned()),
    };
    rsx! {
        span { class: "conn-badge",
            span { class: "{class}" }
            span { class: "conn-label", "{label}" }
            if let Some(host) = plane_host(&ctx, plane) {
                code { class: "conn-host", "{host}" }
            }
        }
    }
}

/// What the window has open: a parent, a leaf, and a qualifier.
///
/// The mockups' crumb is `goose server / **All conversations**` followed by a
/// line of counts. The band rendered only the middle of that, and only when
/// something was open — six of thirteen captured states had a plane badge, a
/// comment node, and a drag strip.
///
/// TWO CONSUMERS NOW, and only one of them is on screen at a time (#286). The
/// band paints this where the pane below it has no heading of its own, and
/// [`window_title`] hands it to macOS in every state — so a screen whose name
/// the band gives back to the pane still names the window in the Window menu
/// and under its own thumbnail in Mission Control.
pub(crate) struct CrumbParts {
    /// `None` on a destination's own root, where the parent and the leaf would
    /// be the same word.
    pub parent: Option<&'static str>,
    pub leaf: String,
    /// What the open thing calls itself beyond its name — where it lives, what
    /// state it is in.
    ///
    /// NOT IN THE BAND ANY MORE, and that is #286 rather than an omission: it
    /// is the same string the pane header's own `.subtitle` carries, from the
    /// same expression (`nav::Crumb`), and the pane header is on screen. What
    /// reads it here is [`window_title`], where it is the only qualifier there
    /// is.
    pub qualifier: Option<String>,
}

/// What the plane's home screen is called — the mockups' own leaf words, in
/// the vocabulary each half already uses everywhere else.
const fn home_leaf(plane: Plane) -> &'static str {
    match plane {
        Plane::Chat => "All conversations",
        Plane::Code => "Working trees",
    }
}

/// WHAT THE HALF'S HOME IS INSIDE — the thing you are connected to, not the
/// row in the nav table that got you there.
///
/// The home arm used to answer `dest.label`, which is the badge's own word one
/// character apart: the Code band read `CODE  Code / Working trees`, saying
/// "Code" twice, 10px from itself, once as a chip and once as a path segment.
/// Chat read `CHAT  Chats / All conversations`, a near-repeat rather than a
/// path. The detail arm has guarded against exactly this since the
/// `Settings / Settings` stutter — `(crumb.title != dest.label)` — and the home
/// arm had no equivalent guard against the badge beside it.
///
/// The mockups' own words, and they are deliberate rather than incidental:
/// 10-home-chat is `<span>goose server</span> / <b>All conversations</b>` and
/// 11-home-code is `<span>code plane</span> / <b>Working trees</b>`. Neither
/// names the destination; both name what the half IS. 11 says "code plane"
/// rather than "Code" for this issue's reason in the mockup's own hand — the
/// badge beside it already says Code.
///
/// NOT A CLAIM ABOUT STATE, which is what keeps it inside `CLAUDE.md`'s rule.
/// It is a static description of the half, not a fact read off a wire: the
/// connection's own name, version and host are the pill's, three inches to the
/// right, and they stay there. Saying "goose server" over a dead socket is
/// saying what this screen lists, not that anything answered.
///
/// Data rather than a branch inside the component, following [`home_leaf`]
/// above and [`new_label`]: a rule taken as a value is a rule a test can hold.
const fn home_parent(plane: Plane) -> &'static str {
    match plane {
        Plane::Chat => "goose server",
        Plane::Code => "code plane",
    }
}

/// A free function beside the table rather than rsx inside `AppShell`, for
/// `sidebar::chat_rows`' reason: `AppShell` calls `dioxus::desktop::window()`
/// and cannot be mounted in a test.
///
/// STILL TOTAL, and it has to be for a reason that has inverted. The band used
/// to render a title only when something was OPEN, so six of thirteen captured
/// states put a plane badge, a comment node and a drag strip in the window's
/// bar and nothing else. Every screen has a name; this is where it is computed.
///
/// WHAT CHANGED IN #286 IS WHO PAINTS IT. The pane's own header carries the
/// name again — it is `.topbar > .title` between the back chevron and the
/// screen's controls, which is the ~514px of empty header the reader was
/// looking at — and `assets/desktop/55-panes.css` hides the BAND's copy when
/// the pane is showing one. That inverts `80-measure.css`'s old
/// `:has(.chrome-title)` and keeps its property: neither side is a
/// hand-maintained attribute, so the two cannot drift.
///
/// Totality is what makes the inversion safe. Four of the twenty-one captured
/// desktop states render no pane heading at all — `desktop-chats` and
/// `desktop-code-list` (the two plane homes; `home::Home` has no `.topbar`)
/// and `desktop-code-new` (a `.topbar` with a chevron, no title and no
/// actions) — so a band that named only what a pane could not would still have
/// to name those, and a band that named nothing would leave them unnamed. The
/// band goes on computing a name for every screen and the sheet decides which
/// of the two shows it.
pub(crate) fn crumb_parts(
    dest: &'static Destination,
    plane: Plane,
    on_home: bool,
    crumb: Option<crate::nav::Crumb>,
) -> CrumbParts {
    if let Some(crumb) = crumb {
        return CrumbParts {
            // NOT WHEN THEY ARE THE SAME WORD. Settings is its own detail and
            // its crumb's title is "Settings", so a parent taken blindly from
            // the table made the band read "Settings / Settings" — which is a
            // stutter rather than a path, the same defect the third arm below
            // avoids by answering `None`.
            parent: (crumb.title != dest.label).then_some(dest.label),
            leaf: crumb.title,
            // THE OPEN THING'S OWN QUALIFIER, AND IT NO LONGER SHARES A SLOT
            // WITH THE HALF'S COUNTS.
            //
            // It used to: `after` was `crumb.subtitle.or(counts when the
            // sidebar is shut)`, one band slot arbitrated by a priority, and
            // the priority was right for as long as both strings wanted the
            // same 287px of band. They no longer do. The subtitle is on screen
            // in the pane header's own `.titlegroup > .subtitle`, from this
            // very expression, so a second copy in the band is the duplication
            // #286 exists to remove — and it leaves `.chrome-sub` to the counts
            // alone ([`band_counts`]), which is what makes it safe for
            // `55-panes.css` to hide the three NAME spans and not the cell
            // they share.
            qualifier: crumb.subtitle,
        };
    }
    if on_home {
        return CrumbParts {
            parent: Some(home_parent(plane)),
            leaf: home_leaf(plane).to_owned(),
            // The half's counts are not a qualifier of its home screen's name,
            // they are a fact about the half — so they are `band_counts`', and
            // the window's title does not carry them. "All conversations — 12
            // conversations · nothing waiting on you" in the Window menu is a
            // number in a place nothing can act on it.
            qualifier: None,
        };
    }
    // A destination's own root — the Recipes grid, the Skills grid. Naming it
    // twice either side of a slash is not a path, it is a stutter.
    CrumbParts {
        parent: None,
        leaf: dest.label.to_owned(),
        qualifier: None,
    }
}

/// What macOS is told this window is, since the band is no longer always
/// saying it.
///
/// THIS IS THE ANSWER TO "WHAT NAMES THE WINDOW". Moving the name into the
/// pane header answers the reader in front of the screen and nothing else: the
/// Window menu, ⌘-tab's list, Mission Control's thumbnail caption and a
/// screenshot of the whole desktop all read the window's own title, and
/// `src/main.rs` set that to the constant `"Goose"` at launch and never touched
/// it again. So the crumb keeps its whole route — `nav::Crumb` travels as data
/// on `nav::Destination` because Dioxus has no portal — and lands here instead
/// of in `.shell-chrome`.
///
/// `document::Title` and not a `use_effect` calling `window().set_title()`.
/// Dioxus's own component does exactly that call on the desktop renderer
/// (`dioxus-document-0.7.10/src/elements/title.rs` sets it on first render and
/// again on every change of the string), it renders no DOM node — so it adds
/// no class, nothing for `src/domdump.rs` to photograph and nothing for the
/// capture gate to hold — and `src/app.rs` already builds this app's three
/// stylesheets out of the same family (`document::Style`).
///
/// LEAF FIRST, which inverts the crumb's own order deliberately. A crumb is a
/// path and reads `goose server / All conversations`; a window title is a
/// document name and macOS lists it beside dozens of others, so the word that
/// distinguishes this window has to be the first one. The tail is the MORE
/// SPECIFIC of the two things that place it, which is `crumb_parts`' own
/// priority restated: where the open thing qualifies itself — "goose-phone-app
/// · agent/…", "paused", "Global" — that is a better placement than the table
/// row it was reached through.
///
/// NO APP NAME. macOS puts it in the menu bar and beside every window in every
/// list that shows one, and a third segment is what pushes the first one out of
/// a truncated menu item.
///
/// Data in, string out, so the rule is one a test can hold — `home_leaf` and
/// `home_parent` above are tables for the same reason.
pub(crate) fn window_title(crumb: &CrumbParts) -> String {
    match crumb.qualifier.as_deref().or(crumb.parent) {
        Some(tail) => format!("{} \u{2014} {tail}", crumb.leaf),
        None => crumb.leaf.clone(),
    }
}

/// The half's standing counts, where the sidebar is not already saying them.
///
/// A FUNCTION OF ITS OWN SINCE #286, and that is the point rather than a
/// tidy-up. This was a term inside [`crumb_parts`], sharing `.chrome-sub` with
/// the open thing's subtitle and losing to it — which was fine while the band
/// always painted a name to qualify. It does not: `assets/desktop/55-panes.css`
/// takes the name back out wherever the pane header has one. Separating the two
/// is what lets that rule hide the three NAME spans and leave this string
/// standing, so the arrangement the counts were added for (#215 — a chat open
/// behind a collapsed sidebar, which is a detail screen and therefore exactly
/// where the name yields) still shows them.
///
/// THE SET IS EXACTLY THE ONE THE OLD ARRANGEMENT PRODUCED, restated as a
/// single condition. `.plane-seg-count` in the sidebar says the same thing
/// whenever the sidebar is open, and the band used to pass `after` on the home
/// screen unconditionally and elsewhere only with the column shut. So: the
/// home screen, or a shut sidebar. Everywhere else the fact is already three
/// inches to the left.
///
/// The `is_connected` gate is [`band_after`]'s and stays there — a count over a
/// socket nobody opened is the one thing worse than no count.
pub(crate) fn band_counts(
    ctx: &AppCtx,
    plane: Plane,
    on_home: bool,
    nav_open: bool,
) -> Option<String> {
    if nav_open && !on_home {
        return None;
    }
    band_after(ctx, plane)
}

/// The half's standing counts, or `None` when the half is not connected.
///
/// The gate is `home::standing`'s rule in its own words — "saying 12
/// conversations over a dead socket is the kind of confident wrongness that
/// makes a reader stop trusting the whole screen" — and it matters more here
/// than there. On the desktop the code half is not connected until something
/// mounts `views::code::CodeSessionsView`, and the band is on screen the
/// entire time.
pub(crate) fn band_after(ctx: &AppCtx, plane: Plane) -> Option<String> {
    if !conn_of(ctx, plane).is_connected() {
        return None;
    }
    match plane {
        Plane::Chat => {
            let total = (ctx.sessions)().len();
            let streaming = (ctx.running_sessions)().len();
            let waiting: std::collections::HashSet<String> = (ctx.goose_pending_permissions)()
                .iter()
                .map(|p| p.session_id.clone())
                .collect();
            let mut out = if total == 1 {
                "1 conversation".to_owned()
            } else {
                format!("{total} conversations")
            };
            if streaming > 0 {
                let _ = write!(out, " \u{b7} {streaming} streaming");
            }
            // Said either way round, because "nothing waiting on you" is the
            // answer to the question the reader is actually asking and an
            // absent clause is not an answer.
            if waiting.is_empty() {
                out.push_str(" \u{b7} nothing waiting on you");
            } else {
                let _ = write!(out, " \u{b7} {} waiting on you", waiting.len());
            }
            Some(out)
        }
        Plane::Code => {
            let chats = (ctx.code_chats)();
            let running = chats.iter().filter(|c| c.is_running()).count();
            let repos = {
                let mut names: Vec<&str> = chats
                    .iter()
                    .map(|c| c.repo.as_str())
                    .filter(|r| !r.trim().is_empty())
                    .collect();
                names.sort_unstable();
                names.dedup();
                names.len()
            };
            let waiting: std::collections::HashSet<String> = (ctx.code_permissions)()
                .iter()
                .map(|(chat, _)| chat.clone())
                .collect();
            let trees = if chats.len() == 1 {
                "1 working tree".to_owned()
            } else {
                format!("{} working trees", chats.len())
            };
            let mut out = format!("{trees} across {repos} repos");
            if !waiting.is_empty() {
                let _ = write!(out, " \u{b7} {} waiting on you", waiting.len());
            }
            if running > 0 {
                let _ = write!(out, " \u{b7} {running} running");
            }
            Some(out)
        }
    }
}

/// How much is in a half, or `None` when the half has not answered.
///
/// The gate is not decoration. The desktop never mounts
/// `views::code::CodeSessionsView` while it is on the Code half's home — the
/// pane renders `home::Home` instead — so `ctx.code_chats` is empty until
/// something connects. An ungated count paints a confident `0` beside "Code"
/// for a server nobody has asked.
pub(crate) fn seg_count(ctx: &AppCtx, plane: Plane) -> Option<usize> {
    conn_of(ctx, plane).is_connected().then(|| match plane {
        Plane::Chat => (ctx.sessions)().len(),
        Plane::Code => (ctx.code_chats)().len(),
    })
}

/// The half's standing fact, under the list.
///
/// The mockups' footer is an avatar, a name and a line, and only the line has
/// a source: `Settings` is `server_url` / `secret_key` / `working_dir` /
/// `code_server_url` / `code_password`, and neither wire carries a user.
///
/// It says what the band says on the home screen, from the same expression,
/// and that is the point rather than a duplication — the band's counts are
/// replaced by the open thing's name the moment you open one, and this is the
/// number that stays put.
fn standing_line(ctx: &AppCtx, plane: Plane) -> Option<String> {
    let n = seg_count(ctx, plane)?;
    Some(match plane {
        Plane::Chat if n == 1 => "1 conversation kept".to_owned(),
        Plane::Chat => format!("{n} conversations kept"),
        Plane::Code if n == 1 => "1 working tree".to_owned(),
        Plane::Code => format!("{n} working trees"),
    })
}

/// Wire Escape to the cancel that is already on screen.
fn use_dismiss_key() {
    use_effect(|| {
        document::eval(DISMISS_KEY);
    });
}

/// Wire ⌘R to the same dispatch the pull gesture uses.
fn use_refresh_key() {
    let ctx = crate::state::use_app_ctx();
    use_effect(move || {
        let mut eval = document::eval(REFRESH_KEY);
        spawn(async move {
            while let Ok(which) = eval.recv::<String>().await {
                crate::viewport::refresh_named(&ctx, &which);
            }
        });
    });
}

/// Re-fetch a destination's list when you arrive at it.
///
/// This is the desktop's whole answer to refresh, and it is goose's own
/// desktop app's answer too: `ui/desktop/src/components/sessions/
/// SessionListView.tsx` has no refresh control anywhere and does not poll the
/// session list — it re-fetches from an effect on mount. A button in the bar
/// is a control that is wrong most of the time it is on screen, which is the
/// policy `src/views/extensions.rs` already states for the phone; the phone
/// answers it with a gesture and the desktop answers it with arrival.
///
/// Keyed on the destination and gated on the connection, which is the same
/// shape four of the six lists already use for their own mount effects
/// (`views/skills.rs`, `views/recipes.rs`, `views/extensions.rs`,
/// `views/scheduler.rs`): re-run when you arrive somewhere new, and re-run
/// when a connection finally arrives under a screen that was already up.
///
/// One rule rather than a list of the destinations that need it. Skills and
/// Scheduler reach the server through `ensure_loaded`, which is a cache and
/// deliberately does NOT re-fetch, so for those this is the only re-fetch
/// there is; Extensions fetches on its own mount as well and will therefore
/// ask twice on arrival. A duplicate GET over Tailscale is cheaper than a
/// hand-kept list of exceptions that goes stale the first time a feature adds
/// a destination.
///
/// WHAT #317 CHANGED IS WHAT "ONCE" IS SCOPED TO, and none of the above.
/// `ensure_loaded` is still a cache and still does not re-fetch; what it now
/// caches is a CONNECTION rather than a process, because
/// `state::forget_server_lists` empties all four `RemoteList`s in `establish`.
/// This hook is still the only re-fetch Skills and Scheduler get *within* a
/// connection, and it is still the reason there is no list of exceptions here.
/// The asymmetry this paragraph accepts was never the bug; a skills list that
/// outlived the goose it came from was.
fn use_arrival_refresh(dest: &'static Destination) {
    let ctx = crate::state::use_app_ctx();
    use_arrival(dest.id, move |id| {
        if (ctx.conn)().is_connected() {
            crate::viewport::refresh_named(&ctx, id);
        }
    });
}

/// Run `arrive` with the destination's id whenever the destination changes —
/// and whenever anything `arrive` itself reads changes.
///
/// The mirror into a signal is the whole hook, and it is not ceremony.
/// `AppShell` is an unkeyed child of `.app` (`src/app.rs`), so it mounts once
/// for the life of the process and navigating only re-renders it; a Dioxus
/// effect re-runs only when a signal READ INSIDE THE CLOSURE changes
/// (`dioxus-hooks-0.7.10/src/use_effect.rs` subscribes a `ReactiveContext` to
/// exactly those reads). A `&'static str` captured by move is not a signal, so
/// an effect that closed over the id directly would fire once, at launch, on
/// whichever destination happened to be up — `state.rs` starts every run on
/// Settings, which is the one id `refresh_named` has no arm for — and then
/// never again. Arrival would refresh nothing, ever, with nothing to say so.
///
/// `src/domdump.rs` carries the same three lines for the same reason, and its
/// comment is the one this hook was written from. The four views with mount
/// effects of their own get away with capturing by move because those effects
/// live in the VIEW, which really is unmounted and remounted on arrival.
///
/// It takes the closure rather than returning the signal so that the whole
/// mechanism is in one place: the test below drives this function through a
/// mount and three navigations with a recording closure, which is the only
/// thing that can notice the bug above coming back.
fn use_arrival(id: &'static str, mut arrive: impl FnMut(&'static str) + 'static) {
    let mut current = use_signal(|| id);
    if *current.peek() != id {
        current.set(id);
    }
    use_effect(move || arrive(current()));
}

/// The desktop shell.
#[component]
pub(crate) fn AppShell() -> Element {
    let ctx = crate::state::use_app_ctx();
    let dest = nav::current(&ctx);

    // The nav's own state, held HERE rather than on `AppCtx`, and not
    // `ctx.drawer_open`.
    //
    // Reusing the phone's signal was the obvious move and it is wrong twice.
    // `shell::render_group` closes the drawer on every destination click, so
    // the nav would shut itself the moment you navigated with it; and
    // `views/scheduler.rs` treats an open drawer as an overlay and stops
    // polling underneath it, so a pinned-open nav would silently freeze the
    // schedule list for the life of the window. Both are correct readings of
    // what that signal means on a phone — it is a panel COVERING the screen —
    // and neither is true of a column beside one.
    //
    // A local `use_signal` and not a field on `AppCtx` because `AppShell`
    // mounts once for the life of the process (`src/app.rs`) and nothing
    // outside this file reads it: the toggle, the keyboard chord and the
    // attribute the sheet keys off are all below.
    let mut nav_open = use_signal(|| true);

    use_arrival_refresh(dest);
    use_refresh_key();
    use_nav_key(nav_open);
    use_insp_key(ctx.inspector_open);
    use_dismiss_key();
    // The chrome strip is only real while the traffic lights are on screen;
    // fullscreen takes them away. Read off the window rather than guessed at —
    // see `use_fullscreen`.
    let fullscreen = use_fullscreen();

    // The destination's own answer to "is anything open", which is the fact
    // the third column needs and needs no new state to hold. A destination
    // with no list of its own (Settings) is one screen, so its detail is
    // unconditional: it takes the content area whole and the shell draws two
    // columns rather than three.
    //
    // It arrives with its own name (`nav::Detail`): Dioxus has no portal, so
    // no header rendered inside a pane can be MOVED anywhere — but a `String`
    // travels. Since #286 that name is the WINDOW's (`window_title`, handed to
    // macOS by `document::Title`) and the band's only where the pane below has
    // no heading of its own; the pane's own copy is what the reader sees.
    let detail = (dest.detail)(&ctx);
    let crumb = detail.as_ref().map(|detail| detail.crumb.clone());

    // WHICH HALF THE SIDEBAR IS SHOWING, derived rather than held.
    //
    // The destination already knows — `nav::Destination::plane` is a fact
    // about the row — so holding the plane as state beside it would be two
    // sources for one thing, and the failure mode is a switch that says Chat
    // while a code session fills the pane. Every route into a plane goes
    // through a destination: the switch below, the ⌘K palette later, and a
    // deep link if one ever arrives.
    //
    // The signal is not that second source. It is memory for the ONE row that
    // belongs to neither half — Settings — so that leaving Code for Settings
    // and coming back does not silently land on Chat. The peek-then-set is
    // `use_arrival`'s pattern below, and for its reason: `set` inside a render
    // is only safe because the value is compared first.
    let mut remembered = use_signal(|| Plane::Chat);
    let plane = match dest.plane {
        Some(plane) => {
            if *remembered.peek() != plane {
                remembered.set(plane);
            }
            plane
        }
        None => remembered(),
    };

    // WHAT THE CONTENT COLUMN IS SHOWING, as one fact rather than two.
    //
    // The pane and the New button both turn on it, and they used to be able to
    // disagree: a button conditioned on `detail.is_none()` alone would come
    // back on the Recipes grid, where there is no composer to be a second door
    // onto. Computed once, read twice.
    //
    // "Home" is the plane's own opening destination with nothing pushed on it.
    // Settings is deliberately not home for either half — it belongs to
    // neither plane, its detail is unconditional, and it takes the first arm.
    let on_home = detail.is_none() && dest.id == nav::primary(plane).id;
    // WHAT THE INSPECTOR IS INSPECTING, and it is not `on_home` inverted:
    // Settings, Recipes and Skills all produce a `detail` while belonging to
    // NEITHER plane, and each plane's own signals (`ctx.chat`,
    // `ctx.code_chat`) keep their last value after you leave — so an inspector
    // keyed on `detail` alone would confidently describe a conversation nobody
    // is looking at.
    let on_subject = dest.plane == Some(plane) && detail.is_some();
    let insp_open = ctx.inspector_open;

    // The half's library, computed once: the disclosure needs to know whether
    // it has anything before it decides to exist, and then needs the rows.
    let library = nav::library(plane);

    // Shut every launch, and nothing persists the choice — the nav toggle's
    // rule (see the module comment) for the same reason one level down. The
    // sidebar's body is the session list; a library that remembered being open
    // would push it below the fold in a window that never asked.
    let mut library_open = use_signal(|| false);

    rsx! {
        // THREE ATTRIBUTES, and they are the whole of what the sheet cannot
        // work out for itself. Each is a fact about the app or the window that
        // no `@media` query can reach: which way the nav toggle was last
        // pressed, whether the window is fullscreen, whether the reader wants
        // the inspector. Width decides everything else, in `assets/desktop/`.
        //
        // THERE WERE FOUR. `data-detail` said which of two columns held
        // content, and it went out with the list column — one column does not
        // need telling, and a `:has()` asks the markup directly
        // (`the_pane_gives_up_what_the_window_bar_took` is the check that
        // replaced the assertion on it). This comment described that attribute
        // until #143's sweep, above a `div` that had stopped writing it.
        //
        // #286 turned that `:has()` around and did not bring the attribute
        // back: the pane keeps its own heading and the BAND hides its copy
        // where the pane has one, which is still a question asked of the
        // markup rather than of a fact Rust would have to remember to write.
        div {
            class: "shell",
            // The whole of the collapse, as far as Rust is concerned. Width
            // still decides nothing here and neither does this: the sheet
            // slides the column shut and slides the button across, and the
            // only fact it cannot work out for itself is which way the toggle
            // was last pressed.
            "data-nav": if nav_open() { "open" } else { "closed" },
            // ON `.shell`, beside the other two facts the sheet reads, and not
            // on `.app` where the JS used to put it. `.app` is the phone's
            // element too, and an attribute set from a desktop-only hook had
            // no business there; here it sits with `data-nav` and
            // `data-insp`, set the same way, by the same render.
            "data-fullscreen": if fullscreen() { "true" } else { "false" },
            "data-insp": if insp_open() { "open" } else { "closed" },

            // THE WINDOW'S OWN BAR, full width, above the columns.
            //
            // The first draft did not have one: the traffic lights were left
            // where macOS puts them, at logical (9, 9), and the nav card was
            // inset 8 — so the lights landed ON the card's 16px corner radius,
            // tangled in the curve. There is no arrangement of paddings that
            // fixes that, because two things were claiming the same corner.
            // A band that spans the window is what gives the lights a place of
            // their own, and it is also the structure the reference has:
            // goose's own app puts the lights, the sidebar toggle AND the
            // current view's title in one strip across the top
            // (`ui/desktop/src/components/Layout/AppLayout.tsx:99-122`).
            //
            // It exists on every platform, not only where the titlebar is
            // hidden: `--traffic-w` is zero elsewhere, so the bar simply
            // starts with the toggle. That is what keeps the toggle in one
            // place — the property that matters most about the control that
            // brings the navigation back — instead of it moving per platform.
            header { class: "shell-chrome",
                // Empty, sized, and not a spacer for spacing's sake: it is the
                // room the traffic lights are painted in. They are drawn by
                // AppKit over the web view, so nothing here renders them and
                // nothing here may cover them.
                div { class: "traffic-slot" }

                button {
                    class: "nav-toggle",
                    title: nav_toggle_label(nav_open()),
                    "aria-label": nav_toggle_label(nav_open()),
                    "aria-expanded": if nav_open() { "true" } else { "false" },
                    onclick: move |_| {
                        let now = *nav_open.peek();
                        nav_open.set(!now);
                    },
                    Icon { name: "sidebar" }
                }

                // AND WHAT BRINGS THE SIDEBAR BACK, while it is away. See
                // `PanelChord`: rendered in every state and shown by the sheet
                // in one, so that `data-nav` decides this the same way it
                // decides the column itself — and so the audit's four shell
                // cells exercise the rule rather than photographing one arm
                // of it.
                PanelChord { chord: inspector::NAV_CHORD }

                // WHAT THE WINDOW HAS OPEN, in the window's own bar.
                //
                // The reference does exactly this and nothing more: its band
                // is an empty drag strip, and the one thing painted into the
                // middle of it is the open session's name, contributed by
                // whatever is mounted (`SessionActionsHeader.tsx` returns
                // `null` when there is no session). A LIST keeps its heading
                // on the canvas there, and it keeps it here — so the list
                // column never moves, at any width, in any state, and the one
                // thing that travels is the name of the thing you opened.
                //
                // Leading-aligned rather than centred on the window, and that
                // is measured rather than preferred. The reference's window
                // centre IS its content centre because it has no list column;
                // ours is not. At a 902pt window the detail column's own
                // measure centres 271pt from the window's centre, and with the
                // nav shut at 1400 it is 210pt out — so a centred title names
                // the pane it is not over. Anchored to the toggle it is in one
                // place at every width, which is the same property the toggle
                // itself is placed for.
                //
                // `if let` and not a `title` prop with an empty string: an
                // empty flex item still takes its gap, and the bar with
                // nothing open should be exactly what it was before this —
                // the lights, the toggle, and a drag strip.
                // WHICH HALF THE WINDOW IS IN, in the window's own bar.
                //
                // The switch says it too, and that is not a duplication: the
                // switch can be off screen. It is inside the sidebar, and the
                // sidebar collapses — by the toggle, by the chord, and on its
                // own below the two-column width. The band is the one strip
                // that is present at every width and in every state, which is
                // the same argument that put the connection badge here.
                //
                // AND IT SAYS IT WITH THE GLYPH TOO, which is #130's other
                // half. This shipped as a bare word in all 13 captured
                // `desktop-` states while the switch six lines of markup away
                // drew `Icon { name: half.icon() }` beside its own — so the
                // one strip that is always on screen was the one place the
                // half was named in words only, and the mockups put the mark
                // in all three places they name it. No new class: `Icon`
                // renders `class="icon"`, which
                // `every_class_the_desktop_shell_renders_is_in_the_captured_store`
                // already has.
                //
                // AND WHICH HALF IT IS DECIDES THE CHIP'S FACE, which is #57.
                // The mockups spend the accent FILL on the Code plane and
                // outline the Chat one — 10-home-chat.html is the only Chat
                // file among them and it is the only one that emits
                // `class="plane-badge chat"` — so a badge that is teal in both
                // halves says which app you are in rather than which half,
                // which is the one thing it exists to say.
                //
                // No new class here either, and that is checked rather than
                // hoped: `selfscan::attributes` walks BOTH arms of a
                // `class: if … { "a" } else { "b" }` on purpose, so this
                // yields the tokens `plane-badge` and `chat`, and the store's
                // twenty `desktop-` states already carry both — `chat` as
                // `class="scroll chat"` on the transcript. The rule that reads
                // it is `assets/desktop/50-band.css`'s `.plane-badge.chat`.
                span {
                    class: if plane == Plane::Chat { "plane-badge chat" } else { "plane-badge" },
                    Icon { name: plane.icon() }
                    "{plane.label()}"
                }

                {
                    let crumb = crumb_parts(dest, plane, on_home, crumb);
                    let title = window_title(&crumb);
                    rsx! {
                    // THE WINDOW'S OWN NAME, which is what the crumb was for
                    // and is now the only thing that always has it. See
                    // `window_title`: this renders no node at all, it sets the
                    // tao window's title, and it is on screen in the Window
                    // menu and under the Mission Control thumbnail in every
                    // state — including the ones where the sheet gives the
                    // band's copy of the name back to the pane below.
                    document::Title { "{title}" }

                    // AND THE BAND'S MIDDLE CELL, whose three NAME spans
                    // `assets/desktop/55-panes.css` hides wherever the pane
                    // header is carrying a heading. Rendered unconditionally
                    // and decided by the sheet, which is this shell's standing
                    // rule and is load-bearing twice here: `docs/audit.js`
                    // renders captured markup, so a name whose presence Rust
                    // decided would be photographed in one arm of its four
                    // shell cells and unmeasurable in the other three; and the
                    // question "is the pane showing a heading" is one only
                    // `:has()` can ask, because that heading belongs to the
                    // view and this file never sees it.
                    //
                    // `.chrome-sub` is NOT one of the three, and that is the
                    // one place this is not a mirror of the rule it replaces.
                    // It is the half's counts (`band_counts`), and the
                    // arrangement they exist for is a chat open behind a shut
                    // sidebar — a screen whose pane names itself — so hiding
                    // the cell whole would take them off screen in exactly the
                    // state they were added in.
                    div { class: "chrome-title",
                        if let Some(parent) = crumb.parent {
                            span { class: "chrome-parent", "{parent}" }
                            span { class: "chrome-sep", "/" }
                        }
                        h1 { class: "chrome-heading", "{crumb.leaf}" }
                        if let Some(counts) = band_counts(&ctx, plane, on_home, nav_open()) {
                            span { class: "chrome-sub", "{counts}" }
                        }
                    }
                    }
                }

                // Everything to the right of the toggle drags the window.
                //
                // `src/main.rs` takes the titlebar away, and that takes
                // AppKit's own drag region with it: with `fullsize_content_view`
                // the web view owns every pixel, so a window with no
                // replacement cannot be moved at all.
                // `-webkit-app-region: drag` is the web answer and is not
                // available to us — that is a Chromium property, and wry on
                // macOS is WKWebView. `drag_window()` is, and dioxus-desktop
                // documents this exact call site (`desktop_context.rs:160`).
                //
                // A Rust `onmousedown` is allowed here where a Rust `onscroll`
                // is not: the rule in `src/viewport.rs` is about events that
                // fire per FRAME, because each costs a synchronous XHR. This is
                // one press, after which the drag is AppKit's own.
                //
                // A SIBLING of the toggle rather than the bar itself, so that
                // pressing the toggle cannot also start a drag — the reference
                // needs a `no-drag` class for exactly this and we get it from
                // the box tree instead.
                div {
                    class: "window-drag",
                    onmousedown: move |_| {
                        // Dropped rather than handled: the only `Err` tao
                        // returns is "this platform cannot start a window
                        // drag", and the response to that is the one already
                        // taken — the native frame is still on there, so the
                        // window has a titlebar of its own to drag by.
                        let _ = dioxus::desktop::window().drag_window();
                    },
                }

                // ONE GREEN DOT PER WINDOW, and now structurally rather than
                // by a media query.
                //
                // `TopBar { conn: true }` is a fact about a SCREEN, so at
                // three columns two screens each painted one and
                // `assets/desktop/` hid the detail's above 902px. The
                // consequence was a badge that jumped columns when the window
                // was dragged across that width — the state of the connection
                // moving because the layout reflowed. In the bar it belongs to
                // the window, there is exactly one of it, and it never moves.
                // The reference puts its `EnvironmentBadge` in the same place
                // for the same reason (`BaseChat.tsx`).
                //
                // Rendered directly rather than passed through a prop:
                // `ConnBadge` reads `ctx.conn` and nothing else, so the shell
                // can ask for it as it stands.
                PlaneConn { plane }

                // AND WHAT BRINGS THE INSPECTOR BACK. Before the toggle, the
                // way the mockups' `.band-right` puts its chip before the
                // right-hand control — the chord is read on the way to the
                // button, not after it.
                PanelChord { chord: inspector::INSP_CHORD }

                button {
                    class: "insp-toggle",
                    title: insp_toggle_label(insp_open()),
                    "aria-label": insp_toggle_label(insp_open()),
                    "aria-expanded": if insp_open() { "true" } else { "false" },
                    onclick: move |_| {
                        let now = *insp_open.peek();
                        insp_open.clone().set(!now);
                    },
                    Icon { name: "inspector" }
                }
            }

            div { class: "shell-body",

            // THE DIM BEHIND THE PANEL, AND THE WAY OUT OF IT.
            //
            // Below 628 the sidebar cannot be a column — 268 + 360 is exactly
            // 628 — so `65-responsive.css` floats it on the content. That is
            // forced and stays; what was missing was everything that makes an
            // overlay an overlay rather than 268px parked over the reader's
            // work. There was no dim, no click-away and no Escape, so the only
            // way out was the band toggle it came in by, and 25 of
            // `docs/audit.js`'s 27 occlusion pairs were that one fact (#215).
            //
            // RENDERED IN EVERY STATE and shown by the sheet in one, which is
            // this shell's standing rule and is the same reason the inspector
            // column is unconditional: width decides how many columns and Rust
            // never listens to a resize. It also keeps the check honest —
            // `docs/audit.js` flips `data-nav` on captured markup, so a scrim
            // that Rust rendered only while the nav was open would still be in
            // the DOM in the `nav closed` cells and would silence the
            // occlusion walk in a state where nothing is overlaid at all.
            //
            // A `div` and not `.drawer-scrim`, though the phone's is the same
            // element doing the same job. `assets/shared.css`'s header names
            // `.drawer-scrim` as one of the four classes that are the phone's
            // alone, and `src/inherit.rs`'s
            // `the_scan_agrees_with_the_sheet_about_what_is_the_phones_alone`
            // holds it to that: rendering it here would fail that test, and
            // rightly — the claim would have stopped being true.
            //
            // A Rust `onclick` is allowed where a Rust `onkeydown` is not:
            // `REFRESH_KEY`'s rule is about events that fire per frame or per
            // keystroke, because each costs a synchronous XHR. This is one
            // press, and it is the press `DISMISS_KEY` reaches for so that the
            // key and the pointer cannot disagree.
            //
            // WHAT IT DELIBERATELY IS NOT is auto-close-on-selection. Picking
            // a conversation from the overlay still leaves the panel over the
            // conversation it just opened — one scrim click away now, where it
            // used to be a hunt for the toggle. Closing it from the row would
            // mean `nav_open` leaving this file, and the signal is local
            // precisely because nothing outside it reads it (see its own
            // comment above); that is a change to where the shell keeps its
            // state, not a scrim.
            div {
                class: "nav-scrim",
                onclick: move |_| nav_open.set(false),
            }

            // NOT `.drawer.open`. Three reasons, all load-bearing: `.drawer`
            // is `position: absolute` with `translateX(-100%)` and would have
            // to be fought rather than reused; `src/domdump.rs` files any dump
            // containing `.drawer.open` under a `-drawer` suffix, so every
            // desktop capture would be named as if a panel were over it; and
            // nothing has to move out of `assets/shared.css`, because
            // `.drawer-brand`, `.drawer-nav`, `.drawer-item` and
            // `.drawer-group` are all independent of `.drawer` itself.
            //
            // Two elements where the first draft had one, and the inner one is
            // what carries the look. `.navpane` is the COLUMN — it is what
            // animates to zero width, and it clips — while `.navcard` is the
            // rounded, outlined panel inside it, at a width that does not
            // change while the column closes. One element cannot do both: a
            // panel that shrinks reflows its own destination labels on the way
            // out, so "Session History" rewraps to four lines and back again
            // over 200ms. Clipping a card that never moves is the same slide
            // with none of that, and it is the arrangement goose's own desktop
            // app uses for this panel, down to the 8px of padding.
            aside { class: "navpane",
                div { class: "navcard",
                    // NO WORDMARK. `h2.drawer-brand` was the first child here
                    // and it was the largest type in the column — 22px on a
                    // 32px line with 24 below it, 56px of a 252px-wide panel
                    // spent saying the name of the app the reader just
                    // launched. It is the phone's, where the drawer is a
                    // panel that slides over the page and has to announce
                    // whose panel it is; a window's title is the window's.
                    //
                    // It also appears in none of the eight E-option mockups:
                    // every one of them starts `.side` with the plane switch.
                    // The first thing in this column is now the choice the
                    // whole shell is organised around.
                    //
                    // THE PLANE SWITCH, and the top-level shape of this shell.
                    //
                    // Chat is goose's own things, where nothing touches a repo;
                    // Code is the OpenCode plane and its working trees. The two
                    // halves are separate all the way down — own list, own
                    // library, own vocabulary — so this is the only control in
                    // the app that crosses between them.
                    //
                    // `radiogroup` and not `tablist`, and the distinction is
                    // the design's rather than the markup's: there are no tabs
                    // anywhere in this shell, and a screen reader told these
                    // were tabs would announce a tab panel that does not exist.
                    // Two mutually exclusive modes IS a radio group, and it is
                    // what the pattern is for.
                    div { class: "plane-switch", role: "radiogroup", "aria-label": "Half",
                        for half in Plane::ALL {
                            button {
                                key: "{half.label()}",
                                class: if half == plane { "plane-seg active" } else { "plane-seg" },
                                role: "radio",
                                "aria-checked": if half == plane { "true" } else { "false" },
                                // Go to the half's own opening destination
                                // rather than setting a mode beside the
                                // navigation: the plane is READ back off
                                // whatever is on screen (see `plane` above), so
                                // a switch that only set a signal would say
                                // Code while a chat was open.
                                onclick: move |_| (nav::primary(half).go)(&ctx),
                                Icon { name: half.icon() }
                                "{half.label()}"
                                // HOW MUCH IS IN THE OTHER HALF, which is the
                                // only thing this control can say about the
                                // side you are not looking at.
                                if let Some(n) = seg_count(&ctx, half) {
                                    span { class: "plane-seg-count", "{n}" }
                                }
                            }
                        }
                    }

                    // NEW, and only while something is open.
                    //
                    // The owner's rule, and the composer is the reason: "I
                    // don't think we need a new chat button when the big chat
                    // box is visible in the middle." On the plane's own home
                    // screen the composer IS the new-session affordance, so a
                    // button here would be a second door onto the same room.
                    // It comes back the moment the main column is showing
                    // something else, because then there is no composer to
                    // press.
                    //
                    // It falls out of `on_home` rather than being its own
                    // condition, so the button and the pane cannot disagree
                    // about which screen is up.
                    //
                    // `go_root` AND NOT `go`, and the difference is the whole
                    // of #197. `go` means "restore this destination's stack
                    // where you left it" (`src/nav.rs`), which for Code is one
                    // `tab.set(Tab::Code)` — and the condition above means this
                    // button is only ever on screen where the tab is ALREADY
                    // `Tab::Code`. So the press wrote `Tab::Code` over
                    // `Tab::Code` and the conversation the reader was trying to
                    // leave re-rendered: a control labelled "New code session"
                    // that did nothing from the chat, the review screen and the
                    // pull list alike, and from Settings reopened an old
                    // session. The Chat half worked by accident — `CHATS.go`
                    // has to name a screen because Chats and Settings share
                    // `ctx.screen`, and the screen it names is the root.
                    if !on_home {
                        button {
                            class: "nav-new",
                            title: new_label(plane),
                            onclick: move |_| (nav::primary(plane).go_root)(&ctx),
                            Icon { name: "plus" }
                            "{new_label(plane)}"
                        }
                    }

                    // THE LIBRARY, behind one row.
                    //
                    // What the half has SAVED, as against what it is doing —
                    // recipes, skills, schedules, extensions on the chat side;
                    // nothing yet on the code side, because the gateway has no
                    // commands, skills or MCP endpoints to list. An empty
                    // library renders no row at all rather than a row that
                    // expands onto nothing.
                    //
                    // A disclosure and not the flat list this shell had until
                    // now, because the sidebar's body is the session list
                    // beneath it: setup you visit weekly must not push aside
                    // the thing you scan every minute. Shut by default for the
                    // same reason.
                    if !library.is_empty() {
                        button {
                            class: if library_open() { "nav-library open" } else { "nav-library" },
                            "aria-expanded": if library_open() { "true" } else { "false" },
                            onclick: move |_| {
                                let now = *library_open.peek();
                                library_open.set(!now);
                            },
                            Icon { name: "chevron-right" }
                            span { class: "nav-library-icon", Icon { name: "grid" } }
                            span { class: "nav-library-label", "Library" }
                            span { class: "nav-library-count", "{library.len()}" }
                        }
                        if library_open() {
                            nav { class: "drawer-nav",
                                for dest in library.iter().copied() {
                                    {render_destination(&ctx, dest)}
                                }
                            }
                        }
                    }

                    // THE PLANE'S OWN LIST, and the sidebar's body.
                    //
                    // Its own component rather than more rsx here, because
                    // `AppShell` cannot be mounted in a test — it calls
                    // `dioxus::desktop::window()`, which panics without an
                    // event loop — and `SidebarList` reads `AppCtx` and
                    // nothing else. See `sidebar.rs` for why it is not the
                    // list VIEW that already exists.
                    sidebar::SidebarList { plane }

                    // Below the fold, and outside the scroller: what belongs to
                    // neither half. Settings configures BOTH servers, so filing
                    // it under a plane would hide the code gateway's fields
                    // behind the chat half.
                    div { class: "nav-footer",
                        // The one line of the mockups' `.ident` that has a
                        // source. See `standing_line`.
                        if let Some(line) = standing_line(&ctx, plane) {
                            p { class: "nav-standing", "{line}" }
                        }
                        for dest in nav::plane_free() {
                            {render_destination(&ctx, dest)}
                        }
                    }
                }
            }

            // ONE CONTENT COLUMN, where there were two.
            //
            // The list moved into the sidebar, so the pane that used to hold
            // it is gone and with it `data-detail` — the attribute existed
            // only so the sheet could tell which of two columns had something
            // in it, and one column does not need telling.
            //
            // Three arms, and the order is the rule: whatever the destination
            // has pushed, else the plane's HOME when nothing is pushed and you
            // are on its primary, else the destination's own root — the
            // Recipes grid, the Skills grid, screens the sidebar does not
            // carry.
            //
            // The home arm was held back until the sidebar could take the
            // controls the primary's root was carrying. It is not a cosmetic
            // ordering: an earlier draft put a "Nothing open" card here while
            // rename, delete and search still lived only in that root, and
            // took all three off the desktop without a word. `sidebar.rs` now
            // has them, which is what makes this switch safe —
            // `the_home_screen_does_not_cost_the_controls_it_replaced` is the
            // check that keeps it that way.
            //
            // THREE ARMS, AND THERE WAS A FOURTH (#249). `empty_detail` drew a
            // "Nothing open" card for a destination with no root, no detail
            // and no home, and the comment that stood here argued for keeping
            // it while also proving it dead: `src/nav.rs` has exactly one
            // `root: None` row — Settings — and Settings' `detail` closure
            // takes `_` and returns `Some`, so no state of the app reaches
            // that arm. It was drawn by nothing, its three class names were
            // three of the four entries on `UNCAPTURED`, and no capture could
            // ever have photographed it.
            //
            // Deleted rather than made reachable, and the phone is why the
            // trade is cheap: `Destination::screen` collapses the same pair
            // with `.unwrap_or_else(|| rsx! {})`, so a row with neither a
            // detail nor a root has ALWAYS rendered a blank screen on iOS and
            // nobody has ever called that a defect. This shell now answers the
            // impossible case the way the other shell already did, and
            // `nav.rs`'s `every_destination_but_settings_lists_something` is
            // what says the case stays impossible: it holds every `root: None`
            // row to a detail that is `Some` in every navigation state.
            section { class: "pane pane-main",
                if let Some(detail) = detail {
                    {detail.view}
                } else if on_home {
                    home::Home { plane }
                } else if let Some(root) = dest.root {
                    {root(&ctx)}
                }
            }

            // THE THIRD COLUMN. Rendered unconditionally and hidden by the
            // sheet, not by Rust: `data-insp` on `.shell` above is the one
            // fact, and `assets/desktop/` decides both whether the column
            // has a width and whether the window is wide enough for it. That
            // is this shell's standing rule — width decides only how many
            // columns, entirely inside the stylesheet, so nothing in Rust ever
            // listens to a DOM resize.
            inspector::Inspector { plane, on_subject }

            }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test scaffolding: a harness that cannot start is the failing check"
)]
mod tests;
