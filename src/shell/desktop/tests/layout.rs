use super::*;

/// The window minimum and the stylesheet's breakpoint are one decision
/// held in two languages, and only one of them can be compiled. Raise the
/// floor above the breakpoint and the overlay tier becomes unreachable —
/// designed, styled, and impossible to see; lower it past the measure and
/// the window opens onto a content column narrower than anything this app
/// is gated at.
#[test]
fn the_window_floor_lands_inside_the_narrowest_tier() {
    let (width, height) = MIN_INNER;
    assert!(
        width < f64::from(OVERLAY),
        "a {width}pt floor is at or above the {OVERLAY}pt breakpoint, so \
         the overlay tier can never be reached"
    );
    // The whole window is the content column below the breakpoint — the
    // sidebar floats over it rather than taking a share — so the floor has
    // only to clear the measure itself. That is the change the overlay
    // bought: under the old rail the sidebar kept 72pt at every width, and
    // this assertion had to add them.
    assert!(
        width >= f64::from(CONTENT_MIN),
        "a {width}pt floor leaves the one content column narrower than \
         the {CONTENT_MIN}pt this app is measured at"
    );
    assert!(height > 0.0);
}

/// THE HOME SCREEN MUST NOT COST THE CONTROLS IT REPLACED.
///
/// The pane used to render the plane's primary root — the full list view,
/// which carried rename, delete and search. Now it renders `home::Home`
/// instead, and those three exist on the desktop only because
/// `sidebar.rs` took them first.
///
/// That ordering was not free. An earlier draft put a "Nothing open" card
/// in this arm while the controls still lived only in the root, and took
/// all three off the desktop silently — measured on the captured markup at
/// the time, `desktop-chats` held three `nav-row`s, zero `session-item`s
/// and zero `row-action`s. A restructure may move a control; it may not
/// drop one in passing.
///
/// So this is a COUPLING check across two files, which is the only shape
/// that can state the rule: the moment the pane grows a home arm, the
/// sidebar owes the controls. Reading both sources rather than rendering,
/// because `AppShell` cannot be mounted (it calls
/// `dioxus::desktop::window()`) and the two halves are in different
/// components — `sidebar.rs`'s own tests assert the controls RENDER; this
/// asserts they are required to.
///
/// Shown to fail: delete the search field from `sidebar.rs` and this goes
/// red naming it, while every test in that file still passes except its
/// own.
#[test]
fn the_home_screen_does_not_cost_the_controls_it_replaced() {
    let code = shell_code();
    // It ended at `fn empty_detail` until #249 deleted that function, and
    // the replacement is TIGHTER rather than equivalent: the third column
    // is the next thing the shell renders, so the slice is now the content
    // column and nothing else. A comment would not have done — `shell_code`
    // drops every comment line before the cut (`selfscan::code_of` explains
    // why), so a prose terminator is a terminator this scan cannot see.
    let pane = block(
        &code,
        "section { class: \"pane pane-main\",",
        "inspector::Inspector",
    );
    assert!(
        pane.contains("home::Home"),
        "the content pane no longer renders a home screen, so this check \
         is asserting a coupling that has stopped existing"
    );

    let sidebar = crate::selfscan::code_of(
        "src/shell/desktop/sidebar.rs",
        include_str!("../sidebar.rs"),
    );
    for (needle, what) in [
        ("nav-row-actions", "rename and delete"),
        ("SearchField", "the search field"),
    ] {
        assert!(
            sidebar.contains(needle),
            "the pane renders a home screen instead of the plane's list, \
             and the sidebar does not carry {what} — so it is reachable \
             nowhere on the desktop. That is the regression the home arm \
             was held back for."
        );
    }
}

/// EVERY TOKEN THE DESKTOP SHEET SPENDS IS ONE THAT EXISTS.
///
/// `var(--nope)` is not an error. It resolves to nothing, the declaration
/// is dropped, and the element inherits — so a mistyped token is a rule
/// that silently does not apply, which is the same failure mode as the
/// stray brace above and just as invisible.
///
/// Found by writing four of them at once. The home screen was drafted
/// against `--text-3xl`, `--lh-3xl` and `--lh-2xl`, none of which exist:
/// `assets/shared.css`'s scale stops at `--text-2xl` and its own comment
/// explains why there is no `--lh-lg`. The greeting would have rendered at
/// whatever it inherited, on every window, and nothing would have said so.
///
/// Definitions are collected from BOTH sheets because the desktop declares
/// its own (`--nav-w`, `--shell-gap`, `--chrome-h`, `--nav-fill`) and
/// inherits the rest. A `var()` with a fallback is skipped: that is the
/// one form where an undefined name is deliberate.
#[test]
fn the_desktop_sheet_spends_no_token_that_does_not_exist() {
    let main = include_str!("../../../../assets/shared.css");
    let desktop = crate::css::SHELL;
    let macos = include_str!("../../../../assets/platform/macos.css");

    let defined: std::collections::HashSet<&str> = [main, desktop, macos]
        .iter()
        .flat_map(|sheet| {
            sheet.match_indices("--").filter_map(|(at, _)| {
                let rest = &sheet[at..];
                let end = rest.find(':')?;
                let name = &rest[..end];
                // A definition is `--x:`; a use is `var(--x)`. Only the
                // former has a colon before any bracket or space.
                if name.contains([' ', ')', '(', ',', ';', '\n']) {
                    return None;
                }
                Some(name)
            })
        })
        .collect();
    assert!(
        defined.contains("--text-2xl"),
        "the definition scan found nothing recognisable, so the check \
         below would pass over any name at all"
    );

    let mut missing: Vec<&str> = Vec::new();
    for (at, _) in desktop.match_indices("var(--") {
        let rest = &desktop[at + 4..];
        let Some(end) = rest.find([')', ',']) else {
            continue;
        };
        // A comma means a fallback was given, which is the one form where
        // an undefined name is a deliberate choice.
        if rest.as_bytes().get(end) == Some(&b',') {
            continue;
        }
        let name = rest[..end].trim();
        if !defined.contains(name) && !missing.contains(&name) {
            missing.push(name);
        }
    }
    assert!(
        missing.is_empty(),
        "assets/desktop/ spends {} token(s) nothing defines: {}. \
         `var()` on an undefined name resolves to nothing and the whole \
         declaration is dropped, so those rules are silently not applying",
        missing.len(),
        missing.join(", ")
    );
}

/// THE SHEET IS BALANCED, which nothing else in this toolchain checks.
///
/// A stray `}` in CSS is not a parse error a browser reports — it silently
/// ends the enclosing block and everything after it is reinterpreted. That
/// happened here: deleting the three-column media block left one closing
/// brace behind, and the rules below it stopped applying. The visible
/// symptom was the pane's own heading painted ON TOP of the screen's first
/// element, because `.topbar { position: static }` was one of the rules
/// that stopped winning and the phone's floating `position: absolute` took
/// over.
///
/// Nothing caught it. `cargo` does not read CSS; `docs/audit.js` renders
/// the sheet and measures boxes, and a shell whose header floats is a
/// layout it will happily measure. It was found by eye, in a screenshot,
/// which is the slowest possible route to a one-character defect.
///
/// Comments are stripped first because they contain braces — this file's
/// own prose quotes rules — and a counter that read them would answer
/// about the wrong thing.
///
/// PART BY PART, not over the concatenation. `crate::css::SHELL` is thirteen
/// files joined, so an unbalanced one reported against the whole string
/// names 165k characters and a line number that belongs to no file on disk.
/// Walking [`crate::css::SHELL_PARTS`] costs nothing and names the file —
/// and it is strictly stronger, because a `}` too many in one region and a
/// `{` too many in the next cancel out in the concatenation and are two
/// failures here.
#[test]
fn the_stylesheet_closes_every_block_it_opens() {
    let sheets = crate::css::SHELL_PARTS
        .iter()
        .map(|&(name, raw)| (name, raw))
        .chain(std::iter::once((
            "assets/platform/macos.css",
            include_str!("../../../../assets/platform/macos.css"),
        )));
    for (name, raw) in sheets {
        let mut code = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some((before, after)) = rest.split_once("/*") {
            code.push_str(before);
            rest = after.split_once("*/").map_or("", |(_, tail)| tail);
        }
        code.push_str(rest);

        let mut depth: i32 = 0;
        let mut line = 1;
        for ch in code.chars() {
            match ch {
                '\n' => line += 1,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    assert!(
                        depth >= 0,
                        "{name} closes a block it never opened, at about line \
                         {line} of the comment-stripped sheet — every rule \
                         after it is being read at the wrong nesting level"
                    );
                }
                _ => {}
            }
        }
        assert_eq!(
            depth, 0,
            "{name} leaves {depth} block(s) open at the end of the file, so \
             the rules inside them apply under a selector or a media query \
             nobody wrote"
        );
    }
}

/// Where the sidebar stops taking a column is decided entirely inside
/// `assets/desktop/`, which is exactly what keeps every resize listener
/// out of this app — and it is also what puts the number out of the
/// compiler's reach. This is the only thing that notices when the
/// arithmetic above and the sheet stop agreeing.
///
/// One breakpoint where there were two. The three-column sum went with the
/// list column; the sheet is asserted to hold neither of the old ones, so
/// a media query left behind by a half-finished revert is a failure rather
/// than dead CSS nobody reads.
#[test]
fn the_stylesheet_breaks_where_the_arithmetic_says() {
    // Comments stripped first. This file's own prose explains which tiers
    // were deleted and why, so it names them — and a `contains` over the
    // whole sheet would read that explanation as the thing it forbids.
    // `crate::selfscan::code_of` drops comment lines from Rust for exactly
    // this reason; CSS has one comment form and it is easier.
    let raw = crate::css::SHELL;
    let mut sheet = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some((before, after)) = rest.split_once("/*") {
        sheet.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, tail)| tail);
    }
    sheet.push_str(rest);
    assert!(
        sheet.contains(".navpane"),
        "the comment stripper ate the rules as well as the prose"
    );
    let rule = format!("@media (max-width: {}px)", OVERLAY - 1);
    assert!(
        sheet.contains(&rule),
        "assets/desktop/ has no `{rule}`, so the sidebar does not start \
         floating where src/shell/desktop/mod.rs says it does"
    );
    for stale in ["max-width: 901px", "max-width: 571px"] {
        assert!(
            !sheet.contains(stale),
            "assets/desktop/ still has a `{stale}` query — that is a \
             tier from the three-column layout, and the columns it reflowed \
             no longer exist"
        );
    }
}
