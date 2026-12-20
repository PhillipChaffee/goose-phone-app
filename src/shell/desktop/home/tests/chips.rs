use super::*;

/// The chips say what the session WILL be, from sources that exist.
///
/// The "no context window" half of this test was WRONG and is corrected
/// here: it forbade the string "context" on the strength of a comment
/// saying `Usage` is tokens in and out. `src/state.rs:178` declares it
/// `(tokens used, context limit)`, so the limit is exactly the mockup's
/// "1M context" — and a test asserting a real source stays unused is worse
/// than no test, because it makes the next reader believe the source is
/// gone. What survives is the half that was right: money, which neither
/// wire reports and which must never appear.
///
/// AND THE HOST IS FORBIDDEN NOW, which is the reverse of what this
/// asserted before #287. It required the chip and required it to carry
/// neither scheme nor path; the configured URL is set here still, with the
/// scheme and the path on it, so the assertion is that no part of it
/// reaches the row — a chip that dropped only the scheme would pass a
/// weaker test and fail this one.
#[test]
fn the_composer_chips_come_from_real_sources_only() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut settings = ctx.settings;
            settings.write().server_url = "https://tail-mini.ts.net:3285/acp".to_owned();
            let mut ext = ctx.extensions.list;
            ext.write().items = vec![extension("developer"), extension("memory")];
        },
        |ctx| compose_chips(ctx, Plane::Chat, None),
    );
    let text: Vec<&str> = chips.iter().map(|c| c.text.as_str()).collect();
    assert!(
        !text.iter().any(|t| t.contains("tail-mini")),
        "the composer is naming the server again — the band above it says \
         which host this half is on, per plane, and this row is the one \
         that is short of width: {text:?}"
    );
    assert!(
        text.contains(&"2 extensions"),
        "extensions not counted: {text:?}"
    );
    for chip in &chips {
        assert!(
            !chip.text.contains('$'),
            "a chip is quoting money, which no endpoint reports: {}",
            chip.text
        );
    }
    assert!(
        !text.iter().any(|t| t.contains("context")),
        "a context chip appeared with no `usage_update` received — before the \
         first turn the app does not know the window, and a guessed one is \
         the wrong kind of confident: {text:?}"
    );
}

/// AND THE CONTEXT WINDOW IS ON THE WIRE, which this file said twice that
/// it was not.
///
/// The companion to the correction above, and the one that would catch the
/// mistake coming back: it fails if the chip is dropped OR if it is
/// rendered from something other than the limit. `format_tokens` is
/// `views::chat`'s, so the composer and the transcript say a token figure
/// the same way.
#[test]
fn the_context_window_is_quoted_once_the_server_has_said_what_it_is() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut usage = ctx.usage;
            usage.set(Some((83_000, 1_000_000)));
        },
        |ctx| compose_chips(ctx, Plane::Chat, None),
    );
    let text: Vec<&str> = chips.iter().map(|c| c.text.as_str()).collect();
    assert!(
        text.contains(&"1.0M context"),
        "the context window is on the wire and the composer is not saying it: {text:?}"
    );
}

/// A LIMIT OF ZERO IS NOT A CONTEXT WINDOW.
///
/// `Usage` is two `u64`s and nothing stops a server sending `contextLimit:
/// 0`. Rendered, that is "0 context", which reads as a window with no room
/// in it rather than as a server that did not say — and it is also the
/// value `crowding` already guards against for the same reason.
#[test]
fn a_zero_limit_is_treated_as_no_answer_rather_than_as_no_room() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut usage = ctx.usage;
            usage.set(Some((0, 0)));
        },
        |ctx| compose_chips(ctx, Plane::Chat, None),
    );
    assert!(
        !chips.iter().any(|c| c.text.contains("context")),
        "a zero context limit was printed as though it were a window"
    );
}

/// An address gets the monospace face; a word does not.
#[test]
fn only_the_address_is_set_in_mono() {
    let chips = crate::testkit::with_ctx(
        |ctx| {
            let mut settings = ctx.settings;
            settings.write().server_url = "http://127.0.0.1:3285".to_owned();
            let mut ext = ctx.extensions.list;
            ext.write().items = vec![extension("developer")];
        },
        |ctx| compose_chips(ctx, Plane::Chat, None),
    );
    for chip in &chips {
        assert_eq!(
            chip.mono,
            chip.text.contains(':'),
            "{:?} is set in the wrong face — mono is for addresses",
            chip.text
        );
    }
}

/// A blank or unset server contributes no chip rather than an empty one.
#[test]
fn an_unset_server_adds_no_chip() {
    assert_eq!(super::host_of(""), None);
    assert_eq!(super::host_of("   "), None);
    assert_eq!(super::host_of("https://"), None);
    assert_eq!(
        super::host_of("https://brain.ts.net:4300/x?y=1").as_deref(),
        Some("brain.ts.net:4300")
    );
    // No scheme at all is what a half-typed field holds.
    assert_eq!(
        super::host_of("localhost:3285").as_deref(),
        Some("localhost:3285")
    );
}
