use super::*;

/// A toggle is named for what it will DO, not for what it is. Getting
/// this backwards is invisible to a sighted pointer user — the tooltip
/// just reads oddly — and actively misleading to a screen reader, where
/// this string is the button's whole identity.
#[test]
fn the_collapse_control_is_named_for_its_action() {
    assert_eq!(super::nav_toggle_label(true), "Hide sidebar");
    assert_eq!(super::nav_toggle_label(false), "Show sidebar");
}

/// THE BAND CARRIES BOTH PANEL CHORDS, AND CARRIES THEM AS THE LEGEND'S
/// OWN ROWS. #138.
///
/// The chip is rendered from `inspector::NAV_CHORD` / `INSP_CHORD` rather
/// than from a literal, so this asks the markup what came out: the keycap
/// beside the sidebar's toggle has to say what the inspector's legend says
/// about the sidebar, character for character. A band that spelled its own
/// `⌘⌥/` would pass every other test in this file and be wrong the day the
/// listener moved.
///
/// REPRODUCED: write the chord out as a literal in `PanelChord` and change
/// one character of it — this fails, naming both strings.
fn nav_keycap() -> Element {
    rsx! { super::PanelChord { chord: super::inspector::NAV_CHORD } }
}

fn insp_keycap() -> Element {
    rsx! { super::PanelChord { chord: super::inspector::INSP_CHORD } }
}

#[test]
fn the_bands_keycaps_are_the_legends_own_chords() {
    let keycap = |view: fn() -> Element, chord: super::inspector::Chord, class: &str| {
        let html = crate::testkit::render(view);
        assert!(
            html.contains(&format!("class=\"{class}\"")),
            "the chip for \"{}\" no longer carries `{class}`, so the sheet \
             that reveals it when its panel collapses matches nothing: \
             {html}",
            chord.what
        );
        assert!(
            html.contains(chord.keys),
            "the band's keycap for \"{}\" does not read `{}`: {html}",
            chord.what,
            chord.keys
        );
    };
    keycap(
        nav_keycap,
        super::inspector::NAV_CHORD,
        "chrome-kbd nav-kbd",
    );
    keycap(
        insp_keycap,
        super::inspector::INSP_CHORD,
        "chrome-kbd insp-kbd",
    );
}

/// AND THE BAND ACTUALLY RENDERS BOTH OF THEM, each beside its own
/// control.
///
/// The test above proves the chip is right; this proves it is there. The
/// slice is the band's own source, so a `PanelChord` that drifted into the
/// sidebar or out of the tree altogether fails here rather than passing as
/// a component nobody mounts.
#[test]
fn the_band_puts_a_keycap_beside_each_panels_control() {
    let band = chrome_band();
    let nav = band
        .find("PanelChord { chord: inspector::NAV_CHORD }")
        .unwrap_or(usize::MAX);
    let insp = band
        .find("PanelChord { chord: inspector::INSP_CHORD }")
        .unwrap_or(usize::MAX);
    assert!(
        nav != usize::MAX && insp != usize::MAX,
        "the window's bar no longer renders both panel chords, so a shut \
         panel is again a panel with nothing on screen saying how to bring \
         it back"
    );
    assert!(
        nav < insp,
        "the two keycaps have swapped ends of the band: the sidebar's \
         belongs beside the sidebar's toggle and the inspector's beside \
         the inspector's, or each one names the panel it is furthest from"
    );
    // The chip is not a control and must not become one. A `<kbd>` with an
    // `onclick` would be the second thing in this strip that looks like a
    // button and does nothing when pressed — the reason it takes the
    // plane badge's outline rather than the toggle's fill.
    let chip = block(
        &band,
        "PanelChord { chord: inspector::NAV_CHORD }",
        "PanelChord { chord: inspector::INSP_CHORD }",
    );
    assert!(
        !chip.contains("onclick"),
        "something between the two keycaps gained a click handler"
    );
}

/// A CHIP IS ON SCREEN ONLY WHILE ITS PANEL IS NOT, and the sheet is the
/// whole of that decision.
///
/// Both chips are in the markup unconditionally, which is what lets
/// `docs/audit.js` measure all four of its shell cells — it flips
/// `data-nav` and `data-insp` on captured markup and cannot add an element
/// Rust declined to render. So the rules below are load-bearing in a way
/// nothing else can check: without them the band names both chords in
/// every state, which is the permanent legend #244's width argument
/// rejected.
///
/// REPRODUCED: delete the `display: none` from `.chrome-kbd` and the first
/// assertion fails; delete either reveal rule and its own does.
#[test]
fn a_keycap_shows_only_while_its_panel_is_collapsed() {
    let sheet = crate::css::SHELL;
    let base = sheet
        .split_once(".chrome-kbd {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(body, _)| body)
        .expect("assets/desktop/ no longer declares `.chrome-kbd` at all");
    assert!(
        base.contains("display: none"),
        "`.chrome-kbd` no longer rests hidden, so the band names both \
         chords in every state and spends the width #244 measured"
    );
    for rule in [
        ".shell[data-nav=\"closed\"] .nav-kbd {",
        ".shell[data-insp=\"closed\"] .insp-kbd {",
    ] {
        assert!(
            sheet.contains(rule),
            "assets/desktop/ never mentions `{rule}`, so that panel's \
             chord is in the markup and on screen in no state at all"
        );
    }
}

/// AND IT DOES NOT NAME A CHORD THE WIDTH HAS TAKEN AWAY.
///
/// Under 704px `90-inspector.css` hides `.insp` and the toggle both, so
/// ⌘⌥/ flips an attribute and nothing moves. A band that went on naming it
/// there would be doing the thing `inspector::CHORDS` refuses on the other
/// axis — listing a chord that does nothing — so the chip goes at exactly
/// the breakpoint the control does.
///
/// The two numbers are read out of the sheet rather than typed here, which
/// is what makes this a test about them AGREEING rather than a second copy
/// of one of them.
#[test]
fn the_inspector_keycap_goes_at_the_width_its_control_does() {
    let sheet = crate::css::SHELL;
    // The `@media (max-width: N)` a rule sits directly inside, or `None`
    // when it sits in none. `rfind` finds the nearest one BEFORE the rule,
    // and a `\n}` between the two is a media block that has already closed
    // — which is what tells "inside this query" from "after it".
    let breakpoint = |needle: &str| -> Option<String> {
        const OPEN: &str = "@media (max-width: ";
        let at = sheet.find(needle)?;
        let query = sheet[..at].rfind(OPEN)? + OPEN.len();
        if sheet[query..at].contains("\n}") {
            return None;
        }
        Some(sheet[query..].split(')').next()?.to_owned())
    };
    let toggle = breakpoint(".shell-chrome > .insp-toggle {\n    display: none;");
    let chip = breakpoint(".shell[data-insp=\"closed\"] .insp-kbd {\n    display: none;");
    assert!(
        toggle.is_some() && chip.is_some(),
        "one of the two rules is gone or is no longer inside a width \
         query: the inspector's control is {toggle:?} and its keycap is \
         {chip:?}"
    );
    assert_eq!(
        chip, toggle,
        "the inspector's keycap and the control it names now disappear at \
         different widths, so there is a band of window sizes where the \
         band promises ⌘⌥/ and pressing it moves nothing"
    );
}

/// The scrim arrives at exactly the width the panel starts overlaying at,
/// it covers the whole window, and it stays one rung under the panel.
///
/// Three facts the compiler cannot see, each of which fails by looking
/// right.
///
/// THE SAME WIDTH QUERY. The scrim is declared at rest and revealed by one
/// rule; if that rule drifted into a different `@media` there would be a
/// band of windows where the panel sits on the content with nothing behind
/// it, or a band where a column has a wash over the page beside it. Read
/// the same way `the_inspector_keycap_goes_at_the_width_its_control_does`
/// reads its pair, and for the same reason.
///
/// THE WHOLE WINDOW, which is read off the check rather than chosen.
/// `docs/audit.js`'s occlusion walk exempts a covered control only when
/// something between it and its blocker spans the viewport in BOTH axes —
/// "the page as a WHOLE has gone behind something". A scrim inset to
/// `--chrome-h`, which is where the panel itself starts, is 45px short of
/// that: it photographs identically and leaves all 25 pairs on the ledger.
///
/// ONE RUNG UNDER THE PANEL. `.navpane` came off a bare `z-index: 3` onto
/// `--z-modal` in the same change, because a scrim at `--z-modal - 1` over
/// a panel at 3 would have dimmed the panel it belongs to. The pair is the
/// phone's, `.drawer` and `.drawer-scrim` in `assets/shared.css`.
#[test]
fn the_scrim_arrives_with_the_overlay_and_stays_under_the_panel() {
    let sheet = crate::css::SHELL;
    // The `@media (max-width: N)` a rule sits directly inside, or `None`
    // when it sits in none — `the_inspector_keycap_goes_at_the_width_its_control_does`'s
    // reader, which the comment above it explains in full.
    let breakpoint = |needle: &str| -> Option<String> {
        const OPEN: &str = "@media (max-width: ";
        let at = sheet.find(needle)?;
        let query = sheet[..at].rfind(OPEN)? + OPEN.len();
        if sheet[query..at].contains("\n}") {
            return None;
        }
        Some(sheet[query..].split(')').next()?.to_owned())
    };
    let panel = breakpoint(".navpane {\n    position: absolute;");
    let reveal = breakpoint(".shell[data-nav=\"open\"] .nav-scrim {");
    assert!(
        panel.is_some() && reveal.is_some(),
        "one of the two rules is gone or has left its width query: the \
         panel becomes an overlay at {panel:?} and the scrim appears at \
         {reveal:?}"
    );
    assert_eq!(
        reveal, panel,
        "the scrim now appears at a different width from the one the panel \
         starts overlaying at, so there is a band of windows with a panel \
         on the content and nothing behind it — or a wash over a page \
         beside a column"
    );

    let scrim = sheet
        .split_once(".nav-scrim {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(body, _)| body)
        .unwrap_or_default();
    assert!(
        scrim.contains("position: absolute;") && scrim.contains("inset: 0;"),
        "the scrim no longer covers the whole window. docs/audit.js's \
         occlusion walk exempts a covered control only when what is between \
         it and its blocker spans the viewport in both axes, so a scrim \
         inset to the band's height looks identical and clears nothing"
    );
    assert!(
        scrim.contains("z-index: calc(var(--z-modal) - 1);"),
        "the scrim has left the rung directly under the panel, so it is \
         either over the sidebar it belongs to or under content it is \
         supposed to dim"
    );
    assert!(
        sheet.contains("z-index: var(--z-modal);"),
        "the overlaid panel is no longer at --z-modal. It was a bare \
         `z-index: 3` — below every rung this app declares for something \
         over the page, which is what let a static .topbar's 20 paint \
         across it (#214) — and a scrim at --z-modal minus one would now \
         cover the panel itself"
    );
}

/// The glyph the toggle asks for has to exist. `Icon` renders nothing at
/// all for a name it does not know (`src/icons.rs`), so a typo here is an
/// invisible button in an empty corner rather than a compile error — and
/// with the nav shut that button is the only way back to the navigation.
#[test]
fn the_collapse_control_has_a_glyph() {
    assert!(crate::icons::path_for("sidebar").is_some());
}
