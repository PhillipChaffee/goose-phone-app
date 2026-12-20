use super::*;

/// The window is named once, and `assets/desktop/` is what decides which of
/// the two bars says it. That half is invisible to the compiler in BOTH
/// directions: the sheet names classes Rust never writes (`.conn-badge`
/// comes from `views::ConnBadge`, `.title` and `.titlegroup` from six
/// hand-rolled headers and from `views::chrome::TopBar`), and the shell
/// renders a crumb the sheet has to agree about. Lose either and the window
/// shows a chat's name twice, 500pt apart and at two different sizes, with
/// nothing failing anywhere.
///
/// #286 TURNED THE `:has()` ROUND and this test with it. The pane keeps its
/// own heading — it is the ~514px of empty header the reader was looking at
/// — and the BAND's copy is what goes when the pane has one. The band goes
/// on computing a name for every screen, because four of the twenty-one
/// captured desktop states have no pane heading to yield to.
///
/// A rule this cannot check and a reader should not assume: that the rule
/// MATCHES. `.pane .topbar > .conn-badge` is a child combinator, so a
/// header that wrapped its badge one element deeper would keep painting
/// it and this would still pass. `docs/audit.js` on a captured desktop
/// state is what sees that — its TITLE-DOUBLED arm asks the rendered
/// layout the same question this asks the source.
///
/// REPRODUCED, because as shipped it could not fail. Both shell-side
/// assertions read `include_str!` of this very file, which includes this
/// module, so the two needles below were supplied by the two lines
/// containing them: delete `crate::views::ConnBadge {}` from the band and
/// `"data-detail"` from the `.shell` div and all ten tests in this module
/// still passed. Against `chrome_band()` and `shell_attributes()` the same
/// two deletions fail here, one message each — "the window's bar no longer
/// renders the connection badge" and "the `.shell` div no longer sets
/// data-detail" — and putting them back is green again.
#[test]
fn the_pane_gives_up_what_the_window_bar_took() {
    // COMMENTS OUT FIRST, and here it is the difference between a check and
    // its own opposite. `80-measure.css` writes down at length what it used
    // to hide and why the direction reversed, so the raw sheet contains the
    // old selector as prose — and the assertion that the old rule is GONE
    // was answered by the paragraph saying it went. Measured: this test
    // failed on a correct tree until this line went in.
    let sheet = crate::css::without_comments(crate::css::SHELL);

    assert!(
        chrome_band().contains("PlaneConn { plane }"),
        "the window's bar no longer renders the connection badge, so \
         `.pane .topbar > .conn-badge` below now hides the only one there is"
    );
    for rule in [
        ":has(.pane-main .topbar > .title, .pane-main .topbar > .titlegroup)",
        "> :is(.chrome-parent, .chrome-sep, .chrome-heading)",
        ".pane .topbar > .conn-badge",
    ] {
        assert!(
            sheet.contains(rule),
            "assets/desktop/ never mentions `{rule}`, so the window paints \
             two copies of the name of whatever it has open"
        );
    }
    // AND `.chrome-sub` IS NOT IN THAT LIST OF THREE, which is the one
    // asymmetry in the reversal and is easy to lose to a tidy-up. The band
    // cell holds the half's counts as well as the name, and the counts are
    // for a chat open behind a shut sidebar — a screen whose pane names
    // itself, so a rule that hid the cell whole would take them off screen
    // in precisely the arrangement they were added for.
    assert!(
        !sheet.contains(".chrome-sep, .chrome-heading, .chrome-sub"),
        "the band's counts were folded into the spans the pane's heading \
         displaces, so a shut sidebar over an open chat says nothing about \
         the half again — which is the whole of #215 undone"
    );
    // AND THE OLD DIRECTION IS GONE RATHER THAN LEFT BESIDE THE NEW ONE.
    // Both rules matching at once is every pane header hidden AND every
    // band crumb hidden — a window with no name anywhere, which no other
    // check in this repo can see: nothing overflows, nothing collides, and
    // `docs/audit.js`'s TITLE-DOUBLED asks about two titles rather than
    // none.
    assert!(
        !sheet.contains(":has(.chrome-title) .pane-main"),
        "`assets/desktop/` still hides the pane's heading when the band \
         carries one, and it now also hides the band's when the pane does \
         — so the two rules cancel and the window is nameless"
    );

    // The other half of the same decision, and the reason this can be
    // asked of the markup at all. The sheet suppresses the BAND's crumb
    // when the pane header has a heading, so the band has to render
    // `.chrome-title` unconditionally — a crumb that came and went in Rust
    // would be photographed in one arm of `docs/audit.js`'s four shell
    // cells and unmeasurable in the other three.
    //
    // This replaces an assertion on `data-detail`. The attribute is gone:
    // it existed to tell the sheet which of two columns held content, and
    // there is one column now. `:has()` asks the markup directly, so the
    // bar's title and the pane's cannot drift apart — which is the failure
    // the attribute made possible and this test was written for.
    let band = chrome_band();
    assert!(
        band.contains("crumb_parts(") && band.contains("window_title(&crumb)"),
        "the window's bar no longer computes a crumb, so the four screens \
         whose pane header has no heading — the two plane homes and the \
         code composer — are named nowhere, and neither is the window \
         itself in the Window menu"
    );
    // AND THE COUNTS ARE TOLD WHETHER THE SIDEBAR IS SHUT, which is the
    // whole of the half's counts reaching a collapsed window: `band_counts`
    // answers `Some` off the home screen only when the column that
    // otherwise carries the count is closed. Passing a constant here would
    // be a silent no-op — the string would still be computed, the slot
    // would still be filled on the home screen, and the one arrangement
    // this exists for would go on saying nothing.
    assert!(
        band.contains("band_counts(&ctx, plane, on_home, nav_open())"),
        "the band no longer passes the sidebar's state to `band_counts`, \
         so a shut sidebar takes the half's counts off screen with it and \
         nothing puts them back"
    );
}

/// THE BADGE WEARS THE HALF'S GLYPH, and for thirteen captured states it
/// wore nothing — #130.
///
/// `docs/gallery-states.json` has `<span class="plane-badge">Chat</span>`
/// with zero child nodes in every `desktop-` key, against the mockups'
/// `<span class="plane-badge"><svg …/> Chat</span>`. The switch six lines
/// of markup away has drawn `Icon { name: half.icon() }` beside its own
/// label since it was written, so the one strip that is on screen at every
/// width and in every state was the only place this app named a half in
/// words alone.
///
/// NOTHING ELSE IN THE REPO CAN SEE IT, which is why this is here rather
/// than left to the audit. `Icon` renders `class="icon"`, a class the
/// store already holds, so
/// `every_class_the_desktop_shell_renders_is_in_the_captured_store` is
/// silent; `docs/audit.js` renders the STORE, and the store is the
/// photograph that predates the glyph — it would report Clean over a badge
/// with no mark in it and over the two declarations below as no-ops. That
/// was measured, and it is what stopped the last attempt at this issue.
///
/// BOTH DECLARATIONS, because each alone is a defect the other hides.
/// Without `.plane-badge > .icon` the mark is `1em` of the badge's own
/// font-size — 10px, the floor rung the LABEL is set in, against the
/// mockups' 13px svg. Without the `gap` the two flex items touch: measured
/// at 1440x860 against the real sheet list, the chip goes 48.22x19 →
/// 66.22x19 with the glyph, a 13x13 mark at 8px in from its leading edge.
///
/// REPRODUCED: drop the `Icon` line and the first assertion fails; drop
/// either declaration from `assets/desktop/50-band.css` and the matching
/// one does.
#[test]
fn the_bands_badge_wears_its_halfs_glyph() {
    let band = chrome_band();
    // Bounded to the span, not asked of the band: `Icon { … }` appears
    // three times in this bar and a file-wide `contains` would be answered
    // by the nav toggle's.
    //
    // The anchor is the badge's own `class:` line, which is the modifier
    // #57 put there — the span used to open `span { class: "plane-badge",`
    // and that literal is gone.
    let badge = block(&band, "class: if plane == Plane::Chat", "crumb_parts(");
    assert!(
        badge.contains("Icon { name: plane.icon() }"),
        "the window's bar names its half in words alone, so the one strip \
         that is present at every width says nothing a reader can \
         recognise without reading it: {badge}"
    );

    // COMMENTS OUT FIRST, and this is not tidiness — it is the difference
    // between a check and a tautology. Both declarations are ARGUED FOR in
    // prose beside themselves, and one of those comments quotes the
    // mockups' own `.plane-badge{…;gap:5px}` verbatim, so a `contains`
    // over the raw sheet is answered by the paragraph explaining the rule
    // rather than by the rule. Measured: delete both declarations and this
    // test still passed until this line went in. `crate::css` keeps the
    // stripper for exactly this class of mistake.
    let sheet = crate::css::without_comments(crate::css::SHELL);
    assert!(
        sheet.contains(".plane-badge > .icon"),
        "assets/desktop/ never sizes the badge's glyph, so it draws at the \
         10px floor its label is set in rather than the mockups' 13px"
    );
    let rule = sheet
        .split_once("\n.plane-badge {")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .map_or("", |(body, _)| body);
    assert!(
        rule.contains("gap:"),
        "`.plane-badge` is a flex box with two items in it and no gap, so \
         the branch mark touches the C of CODE: {rule}"
    );
}

/// THE FILL IS THE CODE HALF'S, AND THE CHAT HALF WEARS AN AMBER TINT —
/// #57, then #292.
///
/// The mockups are unanimous: 10-home-chat is the only Chat-plane file
/// among them and the only one that emits `class="plane-badge chat"`, and
/// every Code-plane file emits the bare class and takes the accent fill.
/// The app painted the fill in both halves — byte-identical on
/// `desktop-chats` and `desktop-code-list` — so the badge named the APP
/// rather than the HALF, which is the one thing it is there to say.
///
/// #292 gave the Chat half a colour of its own without giving it a second
/// saturated fill: a tint, an amber line and the warning ink. The values
/// and the two measurements behind them are in
/// `assets/desktop/50-band.css`; what is pinned here is that all four
/// declarations are present, that NO `border` is, and that the two dark
/// bodies say the same thing.
///
/// NO BORDER IS AN ASSERTION AND NOT AN OMISSION. `box-sizing: border-box`
/// only caps a DECLARED length, and this chip declares `height`, so a 1px
/// border comes out of the 19px and leaves a 17px interior where the filled
/// chip has 19 — measured, that 1px is the whole of the "the code pill has
/// slightly more vertical padding" the badge was reported for, since the
/// padding, the height and the y are identical in both halves. The line is
/// an inset shadow for exactly that reason, and a border added back beside
/// it would restore the defect while the tint hid it.
///
/// THE LAST TWO ASSERTIONS ARE THE POINT, and they are here because the
/// declarations they name look deletable and are not. `chat` is also the
/// app's transcript: `assets/shared.css` styles `.chat` as a flex COLUMN
/// with a `::before` that grows a conversation upward from the composer,
/// and both rules land on this chip the moment it carries that name.
/// Measured against the real sheet list with only the three face
/// declarations in place: the chip laid out glyph-over-word, 49.58x19
/// against the Code chip's 65.97x19, with 28px of content in a 19px box.
/// With the two guards: 65.58x19 against 65.97x19, one row, one gap, both
/// y 7.50..26.50 and both interiors 19px.
///
/// IT FAILS IN BOTH DIRECTIONS, which is what stops the guards rotting
/// into cargo cult. The last assertion asks `assets/shared.css` whether
/// the collision is still there; if `.chat` ever stops being a column, it
/// names the guards and says to delete them.
///
/// REPRODUCED: drop either arm of the `class:` and the first assertion
/// fails; drop any of the four declarations from `.plane-badge.chat`, put
/// a `border` back, or change either dark body alone, and the one that
/// names it does.
#[test]
fn the_chat_halfs_badge_is_tinted_where_the_code_halfs_is_filled() {
    let band = chrome_band();
    let badge = block(&band, "class: if plane == Plane::Chat", "crumb_parts(");
    assert!(
        band.contains("\"plane-badge chat\"") && badge.contains("\"plane-badge\""),
        "the window's bar flies the same chip in both halves, so the one \
         strip that is present at every width says which app you are in \
         rather than which half of it: {badge}"
    );

    // Comments out first, for `the_bands_badge_wears_its_halfs_glyph`'s
    // reason one test up: this rule is argued for in prose that quotes the
    // mockups' own declarations, so a `contains` over the raw sheet is
    // answered by the paragraph rather than by the rule.
    let sheet = crate::css::without_comments(crate::css::SHELL);
    let rule = sheet
        .split_once("\n.plane-badge.chat {")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .map_or("", |(body, _)| body);
    for (decl, why) in [
        (
            "background: #f3eddd",
            "the Chat chip keeps the accent fill the mockups reserve for Code",
        ),
        (
            "box-shadow: inset 0 0 0 1px #c9ab62",
            "the Chat chip has no edge, and a tint one rung off the band with no line \
             around it is a word floating in the band",
        ),
        (
            "color: var(--text-warning)",
            "the Chat chip keeps --accent-ink, which is near-black on nothing",
        ),
        (
            "flex-direction: row",
            "assets/shared.css's `.chat` is a flex COLUMN and this chip now carries that name, \
             so the glyph stacks over the word inside a 19px box",
        ),
    ] {
        assert!(
            rule.contains(decl),
            "`.plane-badge.chat` has no `{decl}`: {why}. The rule reads: {rule}"
        );
    }
    assert!(
        !rule.contains("border:"),
        "`.plane-badge.chat` draws its edge as a border again, which comes \
         out of the declared 19px height and leaves the chip a 17px \
         interior beside the filled one's 19 — the defect #292 was reported \
         as, with the tint now hiding it. The rule reads: {rule}"
    );

    // The two dark bodies, which docs/audit.js walks as separate axes:
    // `prefers-color-scheme` and `data-theme` are different questions, and
    // 00-tokens.css's own history is what one body drifting costs.
    for anchor in [
        ":root:not([data-theme=\"light\"]) .plane-badge.chat {",
        ":root[data-theme=\"dark\"] .plane-badge.chat {",
    ] {
        let body = sheet
            .split_once(anchor)
            .and_then(|(_, rest)| rest.split_once('}'))
            .map_or("", |(body, _)| body);
        for decl in ["background: #3a2f14", "box-shadow: inset 0 0 0 1px #5c4a1f"] {
            assert!(
                body.contains(decl),
                "`{anchor}` has no `{decl}`, so one of the two dark arms \
                 paints the light tint on a dark band. The body reads: {body}"
            );
        }
    }

    assert!(
        sheet.contains(".plane-badge.chat::before"),
        "assets/shared.css's `.chat::before` joins this chip's flex row as \
         a zero-width item and spends one of its 5px gaps on nothing — \
         `assets/desktop/` has to cancel it, and does not"
    );

    let shared = crate::css::without_comments(crate::css::SHARED);
    let transcript = shared
        .split_once("\n.chat {")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .map_or("", |(body, _)| body);
    assert!(
        transcript.contains("flex-direction: column"),
        "`assets/shared.css`'s `.chat` is no longer a column, so the two \
         guards above are cancelling a rule that has gone: delete them \
         rather than leaving declarations nobody can explain"
    );
}
