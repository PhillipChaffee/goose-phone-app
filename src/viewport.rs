//! Keeping the app aligned with the *visual* viewport.
//!
//! When a field is focused, iOS does not shrink the layout viewport — it
//! offsets the visual one. Measured on iOS 26 with the keyboard accessory bar
//! open: `documentElement.clientHeight` stays 874, `visualViewport.height`
//! becomes 806, and `visualViewport.offsetTop` becomes 68. Everything
//! positioned against the layout viewport — which is all of this app's
//! floating chrome — therefore rides 68px up and the header leaves the screen.
//!
//! `interactive-widget=resizes-content` is the standards answer and is set in
//! the viewport meta, but iOS 26 `WKWebView` ignored it in testing; pinning
//! html/body did not help either, because nothing is scrolling in the first
//! place. So the offset is mirrored into two custom properties and the shell
//! follows it.
//!
//! Deliberately not a `transform`: that would make `.app` a backdrop root and
//! kill `backdrop-filter` on every piece of chrome inside it.

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;

const SYNC: &str = r"
(() => {
  const vv = window.visualViewport;
  if (!vv) return;
  const root = document.documentElement;
  let frame = 0;
  const sync = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      // The bottom inset exists to clear the home indicator. Once the
      // keyboard is over it, reserving it again just parks the composer 42px
      // above the keyboard on a strip of nothing. A shorter visual viewport
      // than layout viewport is the keyboard; '' drops the override and lets
      // env(safe-area-inset-bottom) come back.
      const height = vv.height;
      const covered = height < root.clientHeight - 1;
      root.style.setProperty('--vv-top', vv.offsetTop + 'px');
      root.style.setProperty('--vv-height', height + 'px');
      root.style.setProperty('--safe-bottom', covered ? '0px' : '');
    });
  };
  vv.addEventListener('resize', sync);
  vv.addEventListener('scroll', sync);
  sync();
})();
";

/// Mirror the visual viewport into `--vv-top` and `--vv-height`.
pub(crate) fn use_visual_viewport() {
    use_effect(move || {
        document::eval(SYNC);
    });
}

// The fullscreen attribute used to live here, inferred in JS from
// `innerHeight >= screen.height - 2`, on the reasoning that a fullscreen
// window covers the display exactly while a merely maximised one is short by
// the menu bar. IT NEVER ONCE FIRED. Driven into real fullscreen through
// AXFullScreen, the comparison does not hold — so the reservation the
// inference exists to drop stayed on, and `assets/platform/macos.css`'s
// `[data-fullscreen="true"]` block was dead in every window that ever ran.
//
// It is now read off the window instead, in `src/shell/desktop/mod.rs`, where the
// answer is a fact rather than a guess. Kept as a note because the shape of
// the mistake is worth more than the code was: a heuristic with no test can
// be wrong for the whole life of a feature and look exactly like one that
// works, since both spend all their time saying "not fullscreen".

/// A tap on an open row closes its tray instead of opening the session.
///
/// That is what Mail and Messages do, and the alternative is worse than it
/// sounds: with a tray revealed, most of what your thumb can reach is still
/// the card, so the gesture that ought to dismiss the tray was navigating
/// away instead.
///
/// What it must not swallow is a button. The rule is about the *card* — the
/// part of the row whose only job is to open the session — and a control
/// inside the row is not that. Delete has always been exempt; so is answering
/// a permission ask, which otherwise looked broken on any row you happened to
/// have swiped.
///
/// Done as one capture-phase listener rather than by tracking scroll offset
/// in Rust. The row is a scroll-snap scroller, so "open" is just a non-zero
/// `scrollLeft` — no state to keep, and nothing to keep in sync. It also
/// costs nothing per frame: the native renderer sends every listened-to event
/// through a synchronous XHR, so an `onscroll` handler would put a blocking
/// round-trip on each frame of a drag.
///
/// Phone only, and the `cfg` is the point rather than a tidy-up. This and
/// `PULL_TO_REFRESH` below are the two gestures, and "the desktop shell has no
/// swipe tray and no pull-to-refresh" is a claim worth making structural: a
/// desktop binary does not contain the script, so it cannot install four touch
/// listeners and append a spinner to `document.body` by accident. The only
/// caller of either is `src/shell/mobile.rs`, which is itself compiled for
/// exactly these targets.
#[cfg(any(target_os = "ios", target_os = "android"))]
const CLOSE_OPEN_ROW: &str = r"
document.addEventListener('click', (e) => {
  const row = e.target.closest && e.target.closest('.session-item');
  if (!row || row.scrollLeft <= 4) return;
  // Not a tap on a control in the row — Delete, Approve and Deny all have to
  // keep working while the row is open.
  if (e.target.closest('.session-actions, .session-ask button')) return;
  e.stopPropagation();
  e.preventDefault();
  row.scrollTo({ left: 0, behavior: 'smooth' });
}, true);
";

/// Install the tap-to-close behaviour for swiped-open rows.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(crate) fn use_close_open_row() {
    use_effect(move || {
        document::eval(CLOSE_OPEN_ROW);
    });
}

/// Whether the reader is still at the bottom of the open transcript.
///
/// Two things follow from the answer: whether new content pins the transcript
/// to its bottom, and whether the scroll-to-bottom button is on screen. Both
/// are the same question, so they are one piece of state rather than two that
/// can disagree.
///
/// It is answered in JS for the reason written above `CLOSE_OPEN_ROW`: an
/// `onscroll` handler in Rust would put a blocking round trip on every frame
/// of every scroll. Rust owns the button and its tap; this owns whether the
/// button is there to be tapped.
///
/// Three pieces of script share two globals. `window.__transcript` names the
/// scroller the answer is about and is claimed by [`pin_transcript`] when a
/// chat screen mounts, so this listener matches nothing until a transcript
/// exists and a second transcript replaces the first rather than both being
/// watched. `window.__atBottom` is the answer: written here as the reader
/// scrolls, and overridden by the other two only where the reader's position
/// is not in question — a transcript too short to scroll, one that has just
/// replaced another, or a tap on the button. It is deliberately read as
/// `!== false`, because before this listener has run there is nothing to have
/// scrolled away from and the pin must not wait on it.
///
/// Scrolling is not the only thing that moves the bottom of a transcript
/// away from the reader, which is why there is a `ResizeObserver` here as
/// well as a scroll listener. The scroller losing *height* at a fixed
/// `scrollTop` has exactly the same effect and fires no scroll event at all:
/// the keyboard shrinks `.app` to `--vv-height` — 68px for the accessory bar
/// alone, far more once the keys are up — and a draft growing to several
/// lines takes the same room out of the transcript from the other end.
const TRANSCRIPT_BOTTOM: &str = r"
(() => {
  if (window.__tbWired) return;
  window.__tbWired = true;
  // Slack, so the button cannot flicker. Content appended to a transcript
  // that was already at its bottom leaves it a few pixels short until the
  // next frame pins it again, and an exact test would flash the button on
  // for that frame of every streamed part.
  const NEAR = 48;
  const pinned = new WeakMap();
  window.__tbPin = (el) => {
    el.scrollTop = el.scrollHeight;
    pinned.set(el, { top: el.scrollTop, height: el.clientHeight });
  };
  const clampedByResize = (el, last) => {
    if (!last || el.clientHeight <= last.height) return false;
    const limit = Math.max(0, last.top + last.height - el.clientHeight);
    return Math.abs(el.scrollTop - limit) <= 1;
  };
  const settle = (el) => {
    const away = el.scrollHeight - el.scrollTop - el.clientHeight > NEAR;
    window.__atBottom = !away;
    document.body.classList.toggle('away-from-bottom', away);
  };
  document.addEventListener('scroll', (e) => {
    if (e.target !== window.__transcript) return;
    const last = pinned.get(e.target);
    if (window.__atBottom && last) {
      if (clampedByResize(e.target, last)) return window.__tbPin(e.target);
      if (last.top === e.target.scrollTop) return;
    }
    pinned.delete(e.target);
    settle(e.target);
  }, { capture: true, passive: true });
  // A shorter transcript, same scrollTop. Being at the bottom is a place
  // rather than an offset, so a reader who was there is taken there again —
  // that is what every native chat does when the keyboard covers the last
  // message, and it beats the other reading of the same event, which is to
  // tell them they have left a place they never moved from. A reader who was
  // somewhere else is left where they are and only the answer is recomputed,
  // since the distance to the bottom has just changed under them in whichever
  // direction the box moved.
  const observer = new ResizeObserver(() => {
    const el = window.__transcript;
    if (!el) return;
    const last = pinned.get(el);
    const movedUp = last && el.scrollTop < last.top && !clampedByResize(el, last);
    if (window.__atBottom === false || movedUp) return settle(el);
    window.__tbPin(el);
    const position = pinned.get(el);
    requestAnimationFrame(() => {
      if (el === window.__transcript && window.__atBottom && pinned.get(el) === position
          && el.scrollTop === position.top && el.scrollHeight > el.clientHeight + position.top + 1) {
        window.__tbPin(el);
      }
    });
  });
  window.__tbWatch = (el) => {
    if (window.__tbWatched === el) return;
    window.__tbWatched = el;
    observer.disconnect();
    observer.observe(el);
  };
  // The pin claims the transcript from an effect, and whether that effect
  // has already run by the time this one does is not something to depend on.
  if (window.__transcript) window.__tbWatch(window.__transcript);
})();
";

/// Wire the transcript-bottom listener. Once, for the whole app.
pub(crate) fn use_transcript_bottom() {
    use_effect(move || {
        document::eval(TRANSCRIPT_BOTTOM);
    });
}

/// Keep `id`'s transcript pinned to its bottom as it grows — unless the reader
/// has scrolled up, in which case leave them where they put themselves.
///
/// It used to pin unconditionally, which meant a streaming turn dragged you
/// back to the bottom on every part and reading back during a turn was
/// impossible.
///
/// Everything happens inside the frame callback, the element lookup included:
/// the eval is dispatched from an effect and can reach the webview before it
/// has applied the mutations that render the transcript.
pub(crate) fn pin_transcript(id: &str) {
    document::eval(&pin_script(id));
}

fn pin_script(id: &str) -> String {
    format!(
        "requestAnimationFrame(() => {{ \
           const el = document.getElementById('{id}'); \
           if (!el) return; \
           const fresh = window.__transcript !== el; \
           window.__transcript = el; \
           /* Watched for height as well as listened to for scrolling: a \
              transcript that loses height under a reader who was at its \
              bottom fires no scroll event, and the answer would go stale \
              with the button hidden. */ \
           if (window.__tbWatch) window.__tbWatch(el); \
           /* A transcript with nothing to scroll is at its bottom by \
              definition, and a transcript that has just replaced another has \
              not been read back from. Either way the answer is stale, and \
              nothing else will correct it: the listener only hears about \
              scrolling, and a screen with none never scrolls. That is the \
              state 'New chat' leaves behind when it empties the transcript \
              under a reader who had scrolled up. */ \
           if (fresh || el.scrollHeight - el.clientHeight < 8) {{ \
             window.__atBottom = true; \
             document.body.classList.remove('away-from-bottom'); \
           }} \
           if (window.__atBottom === false) return; \
           if (window.__tbPin) window.__tbPin(el); else el.scrollTop = el.scrollHeight; \
         }});"
    )
}

/// Take `id`'s transcript back to its bottom, whatever the reader did — the
/// scroll-to-bottom button's tap.
///
/// A jump rather than a smooth scroll, for the same reason the pin above is
/// one: a transcript is thousands of pixels tall, an animation over that is a
/// blur, and it would fire a scroll event per frame — each of which would put
/// the button back on screen until the animation caught up with it.
pub(crate) fn scroll_to_bottom(id: &str) {
    document::eval(&jump_script(id));
}

fn jump_script(id: &str) -> String {
    // An IIFE, not a bare statement: a top-level `const` is a global lexical
    // binding that outlives the script, so the second tap would throw
    // "Identifier has already been declared" and do nothing at all.
    format!(
        "(() => {{ \
           const el = document.getElementById('{id}'); \
           if (!el) return; \
           window.__atBottom = true; \
           document.body.classList.remove('away-from-bottom'); \
           if (window.__tbPin) window.__tbPin(el); else el.scrollTop = el.scrollHeight; \
         }})();"
    )
}

/// Pull a list down to refresh it.
///
/// The gesture lives here rather than on the elements for the reason given
/// above `CLOSE_OPEN_ROW`: a Rust `ontouchmove` costs a blocking round trip
/// per frame of every drag. JS owns the whole gesture and Rust is told once,
/// when it has actually been completed.
///
/// Two things this has to avoid fighting:
///
/// The rows swipe. A `.session-item` is a horizontal scroll-snap scroller
/// inside the vertical one, so a drag that starts on a row is ambiguous until
/// it has moved far enough to have a direction. The gesture is abandoned
/// unless the movement is decisively vertical.
///
/// And the spinner does not move the content. Translating the list would
/// double up with iOS's own elastic overscroll and leave the rows somewhere
/// the swipe handler does not expect them; instead the indicator animates down
/// from behind the chrome on its own, which also works for a list too short to
/// rubber-band at all.
#[cfg(any(target_os = "ios", target_os = "android"))]
const PULL_TO_REFRESH: &str = r#"
(() => {
  if (window.__ptrWired) return;
  window.__ptrWired = true;

  const THRESHOLD = 64;   // how far to pull before it arms
  const MAX = 96;         // how far the indicator can travel
  const SLOP = 8;         // movement before a direction is credited

  let el = null, startY = 0, startX = 0, pull = 0, armed = false, decided = false;

  const spinner = document.createElement('div');
  spinner.className = 'ptr';
  spinner.innerHTML =
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"'
    + ' stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'
    + '<path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6"></path></svg>';
  document.body.appendChild(spinner);

  const place = (y, on) => {
    spinner.style.setProperty('--ptr-y', y + 'px');
    spinner.classList.toggle('on', on);
  };

  const reset = () => {
    el = null; pull = 0; armed = false; decided = false;
    spinner.classList.remove('armed');
    place(0, false);
  };

  document.addEventListener('touchstart', (e) => {
    if (spinner.classList.contains('run') || e.touches.length !== 1) return;
    const scroller = e.target.closest && e.target.closest('.scroll');
    // Only a list refreshes. A transcript is pinned to its bottom and a
    // settings form has nothing to fetch.
    if (!scroller || !scroller.dataset.refresh) return;
    if (scroller.scrollTop > 0) return;
    el = scroller;
    startY = e.touches[0].clientY;
    startX = e.touches[0].clientX;
  }, { passive: true });

  document.addEventListener('touchmove', (e) => {
    if (!el || e.touches.length !== 1) return;
    const dy = e.touches[0].clientY - startY;
    const dx = e.touches[0].clientX - startX;
    if (!decided) {
      if (Math.abs(dy) < SLOP && Math.abs(dx) < SLOP) return;
      // Sideways, or upwards: that is a swipe or a scroll, not a pull.
      if (dy <= 0 || Math.abs(dx) > Math.abs(dy)) { el = null; return; }
      decided = true;
    }
    // Resisted, so it slows as it goes — the pull should feel like it is
    // costing something rather than tracking the finger one to one.
    pull = Math.min(MAX, dy * 0.5);
    armed = pull >= THRESHOLD;
    spinner.classList.toggle('armed', armed);
    place(pull, true);
  }, { passive: true });

  const release = () => {
    if (!el) return reset();
    if (!armed) return reset();
    const scroller = el;
    reset();
    spinner.classList.add('run');
    place(THRESHOLD, true);
    dioxus.send(scroller.dataset.refresh);
    // The app clears data-refreshing when the fetch settles. The timeout is
    // the backstop for a fetch that never does, so the spinner cannot be left
    // turning forever over a list that has given up.
    const started = Date.now();
    const watch = setInterval(() => {
      const busy = scroller.isConnected && scroller.dataset.refreshing === 'true';
      if (busy && Date.now() - started < 20000) return;
      clearInterval(watch);
      spinner.classList.remove('run');
      place(0, false);
    }, 120);
  };

  document.addEventListener('touchend', release, { passive: true });
  document.addEventListener('touchcancel', release, { passive: true });
})();
"#;

/// Wire the composer's attach button to iOS's file sheet.
///
/// Installed once at the app root rather than per composer, for the reason
/// given above `CLOSE_OPEN_ROW`: the gesture has to be owned by JavaScript.
/// The script itself, and why the reading and resizing happen there too, is
/// in `crate::attach`.
pub(crate) fn use_file_picker() {
    let ctx = crate::state::use_app_ctx();
    use_effect(move || {
        let mut eval = document::eval(&crate::attach::picker_js());
        spawn(async move {
            while let Ok(payload) = eval.recv::<String>().await {
                crate::attach::receive(&ctx, &payload);
            }
        });
    });
}

/// Wire pull-to-refresh, dispatching on whichever list was pulled.
///
/// The scroller names its own refresh in `data-refresh`, so a list that has
/// nothing to fetch simply does not set it and the gesture never starts.
#[cfg(any(target_os = "ios", target_os = "android"))]
pub(crate) fn use_pull_to_refresh() {
    let ctx = crate::state::use_app_ctx();
    use_effect(move || {
        let mut eval = document::eval(PULL_TO_REFRESH);
        spawn(async move {
            while let Ok(which) = eval.recv::<String>().await {
                refresh_named(&ctx, &which);
            }
        });
    });
}

/// Re-fetch the list a scroller's `data-refresh` names.
///
/// Three routes arrive here and there is one `match` for exactly that reason:
/// the phone's pull gesture above, and on the desktop ⌘R and arriving at a
/// destination (`src/shell/desktop/mod.rs`). A list that could be refreshed by one
/// route and not the others is a list that is stale depending on how you
/// asked.
///
/// An unrecognised name is deliberately not an error: `.scroll` elements that
/// set no `data-refresh` at all are the majority, and a destination with
/// nothing to fetch — Settings — reaches this by id and should do nothing.
/// What catches a name with no arm is the test at the bottom of this file,
/// which reads the views for the names they emit and this file for the arms
/// that answer them.
pub(crate) fn refresh_named(ctx: &crate::state::AppCtx, which: &str) {
    let ctx = *ctx;
    match which {
        "chats" => {
            spawn_forever(async move { crate::state::refresh_sessions(&ctx, false).await });
        }
        "code" => {
            crate::code::spawn_code(&ctx, async move {
                crate::code::refresh_code_chats(&ctx).await;
                // The asks are part of what this list says, so a pull
                // refreshes them too rather than leaving the cards up to ten
                // seconds behind the rows.
                crate::code::refresh_code_permissions(&ctx).await;
            });
        }
        "diff" => crate::code::refresh_code_diff(&ctx),
        "pulls" => crate::code::refresh_pulls(&ctx),
        // The extensions list has no refresh button on purpose
        // (`views/extensions.rs` says why), so this arm is the only way back
        // to the server that a reader has. `refresh` drives both the list and
        // the warnings through `load_remote`, so `loading` toggles and the
        // spinner clears itself.
        "extensions" => {
            spawn_forever(async move { crate::extensions::refresh(&ctx).await });
        }
        "skills" => crate::skills::refresh(&ctx),
        // ---- one arm per feature that owns a list ----
        //
        // A feature's scroller sets `data-refresh` to its own name and claims
        // that name here. The gesture and the lists it serves were written on
        // different branches: the name is the whole contract between them, and
        // an unclaimed one is a pull that spins and fetches nothing.
        "recipes" => crate::recipes::refresh(&ctx),
        // The Scheduler has two scrollers and one name: pulling on a job's
        // detail refreshes that job's runs *and* the list behind it, because
        // the dot on the row it came from is the same fact as the buttons on
        // the screen it is on.
        "scheduler" => crate::scheduler::pull_refresh(&ctx),
        _ => {}
    }
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test scaffolding: a harness that cannot stand up its socket has \
              nothing to assert, so failing loudly there IS the check"
)]
mod tests {
    use std::sync::{Arc, Mutex};

    use dioxus::prelude::*;
    use futures_util::{SinkExt as _, StreamExt as _};
    use goose_acp_client::{AcpClient, AcpEvent, ConnectConfig};
    use serde_json::{json, Value};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message;

    use super::{jump_script, pin_script, refresh_named, TRANSCRIPT_BOTTOM};
    use crate::views::press::{alone, Js, Pressable};

    /// Both scripts are `format!` over a wall of escaped braces, and getting
    /// one wrong fails silently on a device: the JS either does not parse or
    /// looks up an element called `{id}`, and the transcript simply stops
    /// following the agent with nothing to say why.
    #[test]
    fn each_script_addresses_the_scroller_it_was_given() {
        for script in [pin_script("chat-scroll"), jump_script("chat-scroll")] {
            assert!(script.contains("getElementById('chat-scroll')"), "{script}");
            assert!(!script.contains("{{") && !script.contains("}}"), "{script}");
        }
        assert!(jump_script("code-chat-scroll").contains("'code-chat-scroll'"));
    }

    /// Every transcript is watched for height, not only listened to for
    /// scrolling. The keyboard shrinking the shell moves the bottom of a
    /// transcript away from a reader who has not scrolled at all, and a
    /// scroller that nothing observes answers "still at the bottom" for as
    /// long as the keyboard is up — with the button that would take them back
    /// down hidden, because that is the same answer.
    ///
    /// `docs/measure-scroll-bottom.js` drives these scripts in a browser and
    /// is where the behaviour itself is checked; this is only the wiring, and
    /// the wiring is the half that fails silently.
    #[test]
    fn a_transcript_is_watched_for_height_as_well_as_for_scrolling() {
        assert!(
            TRANSCRIPT_BOTTOM.contains("ResizeObserver"),
            "{TRANSCRIPT_BOTTOM}"
        );
        assert!(
            TRANSCRIPT_BOTTOM.contains("window.__tbWatch = "),
            "{TRANSCRIPT_BOTTOM}"
        );
        let script = pin_script("chat-scroll");
        assert!(script.contains("window.__tbWatch(el)"), "{script}");
    }

    /// A scroller names its own refresh in `data-refresh` and the JS sends
    /// that string back verbatim, so the name is a contract between a view
    /// and the `match` in `use_pull_to_refresh` — and nothing else enforces
    /// it. A view whose name has no arm still gets the whole gesture: the
    /// spinner arms, drops, and the list is never re-fetched. No compiler
    /// error, no clippy warning, because the fallthrough arm is legitimately
    /// there for the scrollers that set no name at all.
    ///
    /// This lives on the shared scaffolding rather than on the branch that
    /// first tripped over it, because the gesture and the lists it serves are
    /// written on different branches: every feature that arrives with a list
    /// of its own has to claim its name here, and only a test on the base can
    /// tell all of them so.
    #[test]
    fn every_scroller_that_names_a_refresh_has_an_arm_that_answers_to_it() -> std::io::Result<()> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
        let path = dir.with_file_name("viewport.rs");
        let dispatch =
            crate::selfscan::functions(&path, &crate::selfscan::production_source(&path)?)?;
        let mut names = Vec::new();
        for path in crate::selfscan::production_files(&dir)? {
            let source = crate::selfscan::production_source(&path)?;
            for (line, name) in crate::selfscan::attributes(&source, "\"data-refresh\"") {
                assert!(
                    dispatch["refresh_named"]
                        .tokens
                        .contains(&format!("{name:?} =>")),
                    "{}:{line} emits data-refresh={name:?} without a refresh_named arm",
                    path.display()
                );
                names.push(name);
            }
        }
        names.sort();
        assert_eq!(
            names,
            [
                "chats",
                "code",
                "diff",
                "extensions",
                "pulls",
                "recipes",
                "scheduler",
                "scheduler",
                "skills"
            ]
        );
        Ok(())
    }

    // ------------------------------------------------ what the hooks install
    //
    // Everything above this line reads a string. Everything below MOUNTS the
    // hooks that ship those strings to the webview, over a document that
    // records what it was handed — because the failure this file is most
    // exposed to is not a malformed script, it is a hook that quietly stopped
    // installing one. Dioxus falls back to `NoOpDocument` when no renderer has
    // provided one, and a `NoOpDocument` throws every script away without
    // complaint, so a test that only called these functions would pass over a
    // `use_effect` with its body deleted.

    thread_local! {
        /// The document the probes below install, reachable from the test that
        /// mounted them. A `fn() -> Element` cannot capture, so the two ends
        /// meet here.
        static RECORDER: Js = Js::default();
    }

    /// The app root's three standing pieces of JavaScript, mounted together
    /// the way `src/app.rs` mounts them.
    fn app_root_hooks() -> Element {
        use_hook(|| RECORDER.with(Js::clone)).install();
        super::use_visual_viewport();
        super::use_transcript_bottom();
        super::use_file_picker();
        rsx! { div {} }
    }

    /// The keyboard opening is the whole reason this hook exists: iOS offsets
    /// the visual viewport instead of shrinking the layout one, so every piece
    /// of floating chrome rides 68px up and the header leaves the screen. The
    /// two custom properties the shell follows are written by this script and
    /// by nothing else — a hook that installed no listener would leave them
    /// unset forever, and the symptom on a device is a header that vanishes
    /// the moment you tap the composer.
    #[test]
    fn the_shell_is_wired_to_follow_the_visual_viewport() {
        let _alone = alone();
        let script = mount_the_root_hooks().script_with("--vv-top");
        assert!(
            script.contains("window.visualViewport"),
            "the mirror reads something other than the visual viewport, which \
             is the only object that reports the keyboard's offset: {script}"
        );
        assert!(
            script.contains("--vv-height"),
            "only the offset is mirrored, so the shell knows where the visible \
             viewport starts but not how tall it is: {script}"
        );
        assert!(
            script.contains("vv.addEventListener('resize'")
                && script.contains("vv.addEventListener('scroll'"),
            "the properties are written once at mount and never again, so they \
             are right until the first time the keyboard moves: {script}"
        );
        assert!(
            script.contains("--safe-bottom"),
            "the bottom inset is never dropped, so the composer parks 42px \
             above the keyboard on a strip of nothing: {script}"
        );
    }

    /// The scroll-to-bottom button and the pin are the same fact, and this is
    /// the listener that keeps it true. Uninstalled, `window.__atBottom` is
    /// never written, the pin reads it as "still at the bottom" forever, and a
    /// reader trying to look back through a streaming turn is dragged to the
    /// end on every part.
    #[test]
    fn the_transcript_bottom_listener_is_installed_once_for_the_whole_app() {
        let _alone = alone();
        let script = mount_the_root_hooks().script_with("__tbWired");
        assert!(
            script.contains("window.__tbWired") && script.contains("if (window.__tbWired) return"),
            "nothing guards the listener, so every chat screen adds another \
             copy of it: {script}"
        );
        assert!(
            script.contains("ResizeObserver"),
            "the transcript is listened to for scrolling but not watched for \
             height, so the keyboard shrinking the shell moves the bottom away \
             from a reader who never scrolled: {script}"
        );
        assert!(
            script.contains("away-from-bottom"),
            "the answer never reaches the class the button's visibility is \
             keyed off: {script}"
        );
    }

    /// The composer's attach button is a JavaScript file sheet, and the only
    /// way anything the reader picked gets back into Rust is the `recv` loop
    /// in `use_file_picker`. A loop that stopped calling `attach::receive`
    /// would look exactly like a working picker right up to the point where
    /// the tray stays empty after choosing a photo.
    ///
    /// Provoked with a payload the app cannot parse, because that is the one
    /// branch of `receive` that says so out loud — and saying so is itself the
    /// contract: a picker that sent nonsense used to leave the reader watching
    /// a tray that never filled.
    #[test]
    fn what_the_file_picker_sends_back_reaches_the_code_that_reads_it() {
        let _alone = alone();
        RECORDER.with(|js| {
            js.clear();
            js.will_send("{ not a payload this app knows }");
        });
        let mut screen = Pressable::mount(|_| {}, app_root_hooks);
        screen.settle();

        assert!(
            RECORDER
                .with(Js::scripts)
                .contains(&crate::attach::picker_js()),
            "the picker hook installed something other than `attach::picker_js`, \
             so the limits it is compiled with are not the ones the sheet \
             enforces"
        );
        assert_eq!(
            screen.with(|ctx| ctx.toast.peek().clone()),
            Some("The file picker sent something this app cannot read".to_owned()),
            "the payload the picker sent up never reached `attach::receive`, \
             so nothing the reader chooses can ever land in the tray"
        );
    }

    /// Mount the root's hooks and hand back the recorder they wrote into.
    fn mount_the_root_hooks() -> Js {
        RECORDER.with(Js::clear);
        let mut screen = Pressable::mount(|_| {}, app_root_hooks);
        screen.settle();
        RECORDER.with(Js::clone)
    }

    // ------------------------------------------------- where a pull ends up
    //
    // `refresh_named` is a `match` over strings that three routes arrive at —
    // the phone's pull, the desktop's ⌘R and arriving at a destination — and
    // `every_scroller_that_names_a_refresh_has_an_arm_that_answers_to_it`
    // above proves only that each name HAS an arm. What it cannot see is
    // whether the arm fetches the right thing: swap the bodies of two arms and
    // that test still passes, while pulling on Recipes re-lists the Scheduler.
    //
    // So this half puts a goose on a loopback socket and asserts on the method
    // that came out the other end. `AcpClient` has no constructor but
    // `connect`, and `ws_url` only reaches for TLS on an `https://` base, so
    // an `http://` server here means no certificate and no fingerprint.

    /// A goose that answers every list with an empty one. The union of the
    /// fields the five responses need, so one reply parses as all of them and
    /// no arm is left asserting about a deserialisation failure instead of a
    /// request.
    fn empty_lists() -> Value {
        json!({
            "sessions": [],
            "sources": [],
            "recipes": [],
            "jobs": [],
            "extensions": [],
            "warnings": [],
        })
    }

    /// Every JSON-RPC method the server was asked for, in order.
    #[derive(Clone, Default)]
    struct Asked(Arc<Mutex<Vec<String>>>);

    impl Asked {
        /// The handshake is the harness's own and is left out; what is left is
        /// what the app asked for.
        fn methods(&self) -> Vec<String> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter(|method| *method != "initialize")
                .cloned()
                .collect()
        }
    }

    /// A mounted app with a live connection to a server that logs what it was
    /// asked, on the one runtime `press::settle` drives.
    struct Wire {
        screen: Pressable,
        asked: Asked,
        /// The connection's event stream, parked here for its lifetime: the
        /// client's actor gives up the socket when this end goes away.
        _events: tokio::sync::mpsc::Receiver<AcpEvent>,
    }

    impl Wire {
        fn connect() -> Self {
            let rt = crate::views::press::runtime();
            let listener = rt.block_on(async { TcpListener::bind("127.0.0.1:0").await.unwrap() });
            let port = listener.local_addr().unwrap().port();
            let asked = Asked::default();
            let log = asked.clone();
            rt.spawn(async move {
                while let Ok((socket, _)) = listener.accept().await {
                    let log = log.clone();
                    tokio::spawn(async move { session_loop(socket, log).await });
                }
            });

            let cfg = ConnectConfig {
                base_url: format!("http://127.0.0.1:{port}"),
                secret: String::new(),
                fingerprint: None,
            };
            let (client, events, _info) = rt
                .block_on(AcpClient::connect(&cfg))
                .expect("the mock goose accepted the handshake");
            let screen = Pressable::mount(|_| {}, || rsx! { div {} });
            screen.with(|ctx| ctx.client.clone().set(Some(client)));
            Self {
                screen,
                asked,
                _events: events,
            }
        }

        /// Pull the list `which` names, and let the fetch reach the socket.
        fn pull(&mut self, which: &'static str) -> Vec<String> {
            self.screen.with(|ctx| refresh_named(ctx, which));
            self.screen.settle();
            self.asked.methods()
        }
    }

    async fn session_loop(socket: tokio::net::TcpStream, log: Asked) {
        let Ok(ws) = tokio_tungstenite::accept_async(socket).await else {
            return;
        };
        let (mut sink, mut stream) = ws.split();
        while let Some(Ok(msg)) = stream.next().await {
            let Message::Text(text) = msg else { continue };
            let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
                continue;
            };
            let Some(id) = frame.get("id").cloned() else {
                continue;
            };
            let method = frame
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let result = if method == "initialize" {
                json!({
                    "protocolVersion": 1,
                    "agentInfo": { "name": "mock", "version": "0" },
                })
            } else {
                empty_lists()
            };
            log.0.lock().unwrap().push(method);
            let reply = json!({ "jsonrpc": "2.0", "id": id, "result": result });
            // A send that fails means the client hung up, and the `while` above
            // is about to notice; there is nothing for this end to do about it.
            let _ = sink.send(Message::Text(reply.to_string().into())).await;
        }
    }

    /// Each name fetches ITS OWN list, and nothing else does.
    ///
    /// The names are a contract between a scroller's `data-refresh` and this
    /// `match`, written on different branches, and the compiler has nothing to
    /// say about either end of it. Two arms whose bodies were swapped compile,
    /// pass the name-has-an-arm test above, and leave a reader pulling on
    /// Recipes to re-list the Scheduler — with the spinner turning correctly
    /// the whole time, because the fetch really did happen.
    ///
    /// Asserted on the method that reached the server rather than on a signal,
    /// because a list that arrives empty is indistinguishable from one that
    /// was never asked for.
    #[test]
    fn every_name_fetches_the_list_it_names_and_no_other() {
        let _alone = alone();
        let mut wire = Wire::connect();

        for (which, method) in [
            ("chats", "session/list"),
            ("extensions", "_goose/unstable/config/extensions/list"),
            ("skills", "_goose/unstable/sources/list"),
            ("recipes", "_goose/unstable/recipes/list"),
            ("scheduler", "_goose/unstable/schedules/list"),
        ] {
            let before = wire.asked.methods();
            let after = wire.pull(which);
            let fresh: Vec<&String> = after.iter().skip(before.len()).collect();
            assert!(
                fresh.iter().any(|m| *m == method),
                "pulling {which:?} asked goose for {fresh:?}, and {method} is \
                 not among them — that list is refreshed by no route at all, \
                 or by the wrong one"
            );
            assert!(
                !fresh.is_empty() && fresh.iter().all(|m| m.as_str() == method),
                "pulling {which:?} also asked for {fresh:?}; one pull fetches \
                 one list"
            );
        }
    }

    /// A name with no arm is silence, and it has to be: most `.scroll`
    /// elements set no `data-refresh` at all, and Settings reaches this by
    /// destination id with nothing to fetch. An arm that fell through to a
    /// fetch would put a request on the wire every time anyone opened
    /// Settings.
    #[test]
    fn a_name_this_match_does_not_know_asks_for_nothing() {
        let _alone = alone();
        let mut wire = Wire::connect();
        assert!(
            wire.pull("settings").is_empty(),
            "a destination with nothing to fetch went to the server anyway"
        );
        assert!(
            wire.pull("").is_empty(),
            "a scroller that names no refresh went to the server anyway"
        );
    }

    /// The two arms that belong to the OTHER server. They are in the same
    /// `match` as the goose lists and reach a different plane entirely, so the
    /// wire test above cannot see them — and with no code gateway configured
    /// each has a sentence it owes the reader, which is what this holds in
    /// place. A pull that reported nothing leaves someone staring at an empty
    /// screen with no way to find out that Settings is where the answer is.
    #[test]
    fn the_code_planes_pulls_say_why_when_there_is_no_code_plane() {
        let _alone = alone();
        let screen = Pressable::mount(
            |ctx| {
                let mut chat = ctx.code_chat;
                chat.write().chat_id = Some("chat-1".to_owned());
                chat.write().session_list_empty = true;
            },
            || rsx! { div {} },
        );

        screen.with(|ctx| refresh_named(ctx, "pulls"));
        assert_eq!(
            screen.with(|ctx| ctx.code_pulls.peek().error.clone()),
            Some("Code plane not connected — check Settings".to_owned()),
            "pulling on the pull-request list with no gateway configured left \
             the screen empty and silent"
        );

        screen.with(|ctx| refresh_named(ctx, "diff"));
        assert_eq!(
            screen.with(|ctx| ctx.toast.peek().clone()),
            Some("No changes yet — the chat has no session".to_owned()),
            "pulling on the diff of a chat that has never run said nothing at \
             all"
        );
    }

    /// The Code list is the third arm on that plane and the only one that
    /// fetches through a client rather than refusing before it has one. With a
    /// gateway configured but unreachable — which is every pull made outside
    /// the tailnet — the pull has to come back with the reason rather than
    /// leaving the spinner to stop over an unchanged list.
    #[test]
    fn pulling_the_code_list_reports_a_gateway_it_cannot_reach() {
        let _alone = alone();
        let mut screen = Pressable::mount(
            |ctx| {
                // Port 1 is privileged and unbound, so the connection is
                // refused at once rather than waiting out a timeout.
                let client = opencode_client::CodeClient::new(&opencode_client::CodeConfig {
                    base_url: "http://127.0.0.1:1".to_owned(),
                    password: String::new(),
                })
                .expect("a client for a base URL that is not blank");
                let mut code = ctx.code_client;
                code.set(Some(client));
            },
            || rsx! { div {} },
        );

        screen.with(|ctx| refresh_named(ctx, "code"));
        screen.settle();
        let toast = screen
            .with(|ctx| ctx.toast.peek().clone())
            .unwrap_or_default();
        assert!(
            toast.starts_with("Failed to list code chats:"),
            "pulling the Code list against an unreachable gateway said {toast:?} \
             — the arm either fetched nothing or swallowed the reason"
        );
        assert!(
            !screen.with(|ctx| (ctx.code_chats_loading)()),
            "the spinner is still turning after the fetch came back"
        );
    }
}
