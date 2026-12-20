use super::*;

/// THE WINDOW HAS MORE THAN ONE SURFACE IN IT.
///
/// This is the defect the surface ramp was written for, and it is worth
/// stating plainly because it is invisible to every other check in this
/// file: the sheet parsed, balanced its braces, spent no token that did
/// not exist and cleared every contrast floor `docs/audit.js` measures —
/// while painting the window's bar, the sidebar and the content column
/// the SAME colour. Nothing in a stylesheet is wrong about that. It is
/// only wrong about the design, and the design's whole first move is four
/// rungs (`--win / --panel / --canvas / --surface`, `10-home-chat.html`).
///
/// So the check is on the VALUES and on their being different from each
/// other, not on any rule spending them. Light is exempt by construction
/// and says so on `--surface-panel`: it separates its columns with fills
/// that shared.css already provides, and the 1.3% wash that makes a card in
/// dark makes an invisible one on white.
///
/// REPRODUCED four ways, one per rung: set any one of the four dark
/// values equal to any other — the state this shipped in, where panel and
/// canvas were both `--bg-primary` — and this fails naming the pair. Put
/// it back and it is green. It does NOT fail for a merely small step: two
/// rungs one hex apart are two rungs, and telling "too close" from
/// "deliberately subtle" is what the audit's contrast sweep is for.
///
/// The needle is `.app` and was `.app > .shell`: #254 moved the whole
/// palette up one element, because `.modal-backdrop` is a SIBLING of the
/// shell and so inherited none of it. `block` asserts its needle is
/// present, so that rename could not leave this reading an empty string.
#[test]
fn the_shell_paints_more_than_one_surface() {
    let sheet = crate::css::SHELL;
    let dark = block(sheet, ":root[data-theme=\"dark\"] .app {", "\n}");

    let rungs = [
        "--surface-panel",
        "--surface-canvas",
        "--surface-card",
        "--surface-raise",
    ];
    let mut painted: Vec<(&str, &str)> = Vec::new();
    for rung in rungs {
        let decl = dark.split(&format!("{rung}:")).nth(1).unwrap_or_default();
        assert!(
            !decl.is_empty(),
            "the dark shell block gives no value for `{rung}`, so it falls back to \
             the light declaration — which is shared.css's own two backgrounds, and \
             the window goes back to one fill from edge to edge"
        );
        painted.push((rung, decl.split(';').next().unwrap_or_default().trim()));
    }

    for (i, (rung, value)) in painted.iter().enumerate() {
        for (other, other_value) in &painted[i + 1..] {
            assert_ne!(
                value, other_value,
                "`{rung}` and `{other}` are both {value} in dark, so two of the four \
                 planes this shell is built out of are one plane. That is the state \
                 the desktop shipped in — the band, the sidebar and the content \
                 column were all #22252a — and it is why the columns did not read \
                 as columns"
            );
        }
    }
}

/// AND THE TWO THAT FRAME CONTENT DO NOT PAINT THE RUNG CONTENT PAINTS.
///
/// The rung values being distinct is half of it; the other half is that
/// the chrome and the canvas actually spend different ones. Both of these
/// lines were missing rather than wrong — `.shell-chrome` declared no
/// background at all and inherited the page, and `.pane` named
/// `--bg-primary`, which the dark block now remaps to the canvas anyway.
/// The second is the subtler failure of the two: it would keep working
/// until someone remapped `--bg-primary` for a nested view and silently
/// took the content column with it.
///
/// REPRODUCED: delete either `background` declaration, or point `.pane`
/// back at `--bg-primary`, and this fails naming the element.
#[test]
fn the_chrome_and_the_canvas_are_told_apart_by_name() {
    let sheet = crate::css::SHELL;
    for (rule, rung) in [
        (".shell-chrome {", "--surface-panel"),
        (".pane {", "--surface-canvas"),
    ] {
        let body = block(sheet, rule, "\n}");
        assert!(
            body.contains(&format!("background: var({rung})")),
            "`{rule}` does not paint `{rung}`. The rung it should be naming is the \
             one thing that tells this element apart from the column beside it, and \
             an inherited or aliased background puts them back on the same plane"
        );
    }
}

/// THE SIDEBAR DOES NOT SPEND ITS WIDTH ON THE NAME OF THE APP.
///
/// `h2.drawer-brand` was the first child of `.navcard`: 22px on a 32px
/// line with 24 below it, which is 56px of a 252px-wide panel and the
/// largest type in the column. It belongs to the phone, where the drawer
/// slides over the page and has to say whose panel it is. A window's name
/// is the window's, and none of the eight E-option mockups draws one —
/// every `.side` in them opens with the plane switch.
///
/// Asserted on `nav_card()` rather than on the file, because the question
/// is which ELEMENT is first in that column and a file-wide `contains`
/// cannot see order. `assets/shared.css` keeps the rule; the phone still
/// renders it.
///
/// REPRODUCED: put the `h2` back and this fails; take it out and it is
/// green. The `starts_with` half fails on its own if the switch is merely
/// displaced — inserting any element above it is the failure this guards,
/// and a wordmark is only the one it shipped with.
#[test]
fn the_sidebar_opens_with_the_choice_and_not_with_the_wordmark() {
    let card = nav_card();
    assert!(
        !card.contains("drawer-brand"),
        "the sidebar renders `.drawer-brand` again — 56px of a 252px column \
         spent saying the name of the app the reader has already launched"
    );
    let first = card
        .split("class: \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default();
    assert_eq!(
        first, "plane-switch",
        "the first thing in the sidebar is `.{first}`, not the plane switch. \
         This column is organised around one choice and that choice is what \
         should be at the top of it"
    );
}

/// The chrome reservation is macOS's alone, because `src/main.rs` hides
/// the titlebar there and nowhere else. Defaulted to zero in the shared
/// desktop sheet and raised only by the platform sheet — otherwise a
/// native-frame build gets its own titlebar AND a 76pt slot held empty
/// for traffic lights it does not have.
///
/// REPRODUCED, and it is the reason `shell_code()` exists. Delete
/// `use_fullscreen`, its call site and the attribute — the whole feature,
/// leaving nothing but the doc comment — and the version of this test that
/// read the shell's own source passed, along with the other 230:
/// both of its needles were on the two assertion lines below. Reading the
/// `.shell` div's own attributes instead, that same deletion fails here
/// with "the `.shell` div must SET the attribute the sheet reads"
/// (measured: 234 passed, 1 failed); restoring the feature is green again.
#[test]
fn the_window_chrome_is_reserved_only_where_the_titlebar_is_hidden() {
    let desktop = crate::css::SHELL;
    let macos = include_str!("../../../../assets/platform/macos.css");
    assert!(
        desktop.contains("--traffic-w: 0px"),
        "assets/desktop/ must default the traffic-light slot to zero — \
         only the platform sheet may claim room for lights"
    );
    assert!(
        macos.contains("--traffic-w: 76px"),
        "assets/platform/macos.css is the only thing that may raise it"
    );
    assert!(
        macos.contains(r#".shell[data-fullscreen="true"]"#),
        "fullscreen hides the traffic lights, so it must drop the reservation \
         — and the attribute is on `.shell`, beside data-nav and data-insp"
    );
    // BOTH HALVES, because for the whole life of this feature only one of
    // them existed. The sheet had its rule and the attribute was set by a
    // JS heuristic that never once matched a real fullscreen window, so the
    // block above was dead and every check in the repo was green. A test
    // that asks only "does the sheet mention it" cannot tell that apart
    // from a working feature; this is the other half of the question.
    //
    // ON THE `.shell` DIV, and not merely somewhere in the file, because
    // the assertion above names an element too. This attribute was on
    // `.app` until ece4857 and the sheet's selector was
    // `.app[data-fullscreen="true"] > .shell` to match it; the two halves
    // moved together, and the only thing that says they still agree is
    // that both of these read the same element. Reproduced rather than
    // reasoned: put the attribute back on `.shell-chrome`, leaving the
    // string in the file and the sheet untouched, and this fails.
    assert!(
        shell_attributes().contains(r#""data-fullscreen": if fullscreen()"#),
        "the `.shell` div must SET the attribute the sheet reads, in the \
         render — an attribute nothing writes is a stylesheet rule nothing \
         reaches"
    );
    let shell = shell_code();
    assert!(
        shell.contains("fn use_fullscreen()") && shell.contains(".fullscreen().is_some()"),
        "the flag must be read off the window; inferring it from geometry \
         is what shipped a feature that never engaged"
    );
}

/// THE BAND'S HEIGHT AND THE ROW'S OFFSET ARE ONE NUMBER TWICE, and until
/// this test nothing in the repo held them together.
///
/// `--chrome-pad` in the fullscreen block is not a taste, it is
/// `(--chrome-h - 32) / 2` — the room left over after the 32pt control the
/// band's whole content is. Change one and the other is silently wrong,
/// and it is silent in the worst way: the arithmetic still parses, the
/// sheet still applies, and the fault only appears in a `fullscreen` frame,
/// which is the one shell state a human never renders by accident.
///
/// MEASURED, on this tree. Taking `--chrome-h` from 52 to 34 and leaving
/// the fullscreen pad at its old `(52 - 32) / 2 = 10px` makes
/// `node docs/audit.js both` report **572 findings — 468 FULLSCREEN and 104
/// SQUARE** — a 32pt control starting at y=10 in a 33px content box, i.e.
/// nine points past the bottom of the band that contains it. At 1px the
/// same run is Clean. So the audit CAN see it; what the audit cannot do is
/// tell anyone which of the two numbers was the one that moved, and it only
/// runs where a browser does.
///
/// The 52 -> 34 move also invalidated four comments that quote the band's
/// height as prose and two that quote a y-offset derived from it, in three
/// files and in Rust. Nothing in the tree can check prose; this at least
/// makes the number itself impossible to move quietly, which is the hook a
/// reader needs to go and look for the sentences.
///
/// Shown to fail: set the fullscreen pad back to 10px and this reports the
/// value it found beside the value the height implies.
#[test]
fn the_fullscreen_pad_is_derived_from_the_band_height() {
    // COMMENTS FIRST, and that is not tidiness. Both blocks below argue
    // their number in prose that names the property, so a plain `find`
    // reads the argument rather than the declaration — measured while
    // writing this: it returned four lines of the comment above
    // `--chrome-h`. Only a real declaration has the colon attached.
    let macos = include_str!("../../../../assets/platform/macos.css");
    let mut bare = String::with_capacity(macos.len());
    let mut rest = macos;
    while let Some(open) = rest.find("/*") {
        bare.push_str(&rest[..open]);
        let Some(close) = rest[open..].find("*/") else {
            break;
        };
        rest = &rest[open + close + 2..];
    }
    bare.push_str(rest);
    let value = |after: &str, prop: &str| -> Option<String> {
        let at = bare.find(after)?;
        let tail = &bare[at..];
        let start = tail.find(prop)? + prop.len();
        let end = tail[start..].find(';')? + start;
        Some(tail[start..end].trim().to_owned())
    };
    let height = value(".app > .shell {", "--chrome-h:");
    assert_eq!(
        height.as_deref(),
        Some("34px"),
        "assets/platform/macos.css gives the band's height as {height:?}. \
         It is 34 by derivation, not by taste: the row is a 32pt control \
         pinned to the traffic lights' own y, so every point past 34 falls \
         BELOW the row rather than around it. If it is meant to move, move \
         the fullscreen pad below with it and re-read the four comments \
         that quote the number as prose."
    );
    let pad = value(r#"[data-fullscreen="true"] {"#, "--chrome-pad:");
    assert_eq!(
        pad.as_deref(),
        Some("1px"),
        "the fullscreen block gives `--chrome-pad` as {pad:?}, and the band \
         above it is {height:?}. The pad is (--chrome-h - 32) / 2 — the room \
         left after the 32pt control the band holds — and a pad that no \
         longer matches the height puts that control outside its own band in \
         every fullscreen frame. Measured on this tree: 34px against a 10px \
         pad is 572 findings from `node docs/audit.js both`, 468 of them \
         FULLSCREEN."
    );
}

/// The collapse is two decisions in two languages again: Rust sets
/// `data-nav` and the sheet is the only thing that reads it. Nothing in
/// the compiler connects them, so a rename on either side leaves a button
/// that toggles an attribute nobody styles — a control that visibly does
/// nothing, with no error anywhere.
///
/// EITHER SIDE, which this test's name has always claimed and only half of
/// it did. It read the stylesheet and stopped there: delete
/// `"data-nav": if nav_open()` from the render — the toggle still on
/// screen, still flipping a signal, `[data-nav="closed"]` now matching
/// nothing ever — and `cargo test --package goose-mobile` reported 231
/// passed, 0 failed. Nothing else in the repo covered it either.
/// `docs/audit.js` walks a closed nav, but it sets `data-nav` on `.shell`
/// itself from `DESKTOP_SHELL`, so the audit measures a collapsed column
/// whether or not the app can ever produce one. With the Rust half below,
/// that deletion fails here with "the `.shell` div no longer sets
/// data-nav" (measured: 234 passed, 1 failed); restored, it is green.
#[test]
fn the_stylesheet_acts_on_the_attribute_the_shell_sets() {
    let sheet = crate::css::SHELL;
    for rule in [r#"[data-nav="closed"]"#, ".nav-toggle", ".navcard"] {
        assert!(
            sheet.contains(rule),
            "assets/desktop/ never mentions `{rule}`, so the nav's \
             collapse control changes an attribute nothing styles"
        );
    }
    assert!(
        shell_attributes().contains(r#""data-nav": if nav_open()"#),
        "the `.shell` div no longer sets data-nav, so the rules above \
         match nothing: the toggle flips a signal, the sheet is never \
         reached, and the nav cannot be collapsed at all"
    );
}
