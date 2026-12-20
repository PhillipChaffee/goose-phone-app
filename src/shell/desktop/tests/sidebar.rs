use super::*;

/// The sidebar slice is BOUNDED, which is the half `block`'s own asserts
/// cannot check.
///
/// `block` proves both anchors were found, so it catches a slice that is
/// empty and a slice that runs to the end of the file. It cannot catch a
/// slice that merely grew — and a `nav_card()` that quietly swallowed the
/// panes would make every assertion above it vacuously true, which is the
/// same failure `crate::selfscan` exists to prevent, one level along. The
/// three sidebar tests would then go on passing with the sidebar deleted,
/// as long as the strings appeared anywhere in the render.
///
/// So this names things that live AFTER the sidebar and requires them to
/// be outside it. It is the check that let the terminator be changed
/// through the restructure — and that will let it be changed again —
/// without anyone having to re-derive by hand what the slice now covers.
///
/// `pane-detail` and `pane-empty` in the list below are classes this shell
/// no longer emits anywhere: the restructure replaced
/// `.pane-list`/`.pane-detail` with the single `.pane-main`, and #249
/// deleted `empty_detail` and `.pane-empty` with it. Their assertions are
/// therefore vacuous today and are kept as names that must not come back
/// INSIDE the sidebar rather than as live boundary checks — the live ones
/// are `shell-chrome` and `conn-badge`, both of which the shell renders
/// after the sidebar.
#[test]
fn the_sidebar_slice_stops_at_the_sidebar() {
    let card = nav_card();
    for inside in ["plane-switch", "plane-seg", "nav-footer"] {
        assert!(
            card.contains(inside),
            "the sidebar slice no longer covers `{inside}`, so the tests \
             that assert on it are asking about the wrong region"
        );
    }
    for outside in ["pane-detail", "pane-empty", "shell-chrome", "conn-badge"] {
        assert!(
            !card.contains(outside),
            "the sidebar slice has widened far enough to include \
             `{outside}`, which is not in the sidebar — every assertion \
             made against this slice is now weaker than it reads"
        );
    }
}

/// The sidebar writes the three class names `assets/desktop/` styles,
/// and the sheet still styles all three.
///
/// Two halves of one decision in two languages, which is the class of rule
/// `crate::selfscan` exists for: Rust emits a class, CSS is the only thing
/// that reads it, and a rename on either side leaves a control that is
/// visibly unstyled with nothing in the compiler to say so. The switch is
/// the worst case in this shell — unstyled, `.plane-seg` is two bare
/// buttons with no track, which reads as a layout bug rather than as a
/// missing rule, and it is the only route between the app's two halves.
///
/// Shown to fail, both ways: renaming `plane-switch` to `plane-tabs` in
/// the rsx fails on the first assertion; deleting the `.plane-seg.active`
/// block from the sheet still passes (the base rule remains) but deleting
/// every `.plane-seg` rule fails on the second.
#[test]
fn the_sidebar_writes_the_classes_the_sheet_styles() {
    let card = nav_card();
    let sheet = crate::css::SHELL;
    for class in [
        "plane-switch",
        "plane-seg",
        "nav-footer",
        "nav-new",
        "nav-library",
    ] {
        assert!(
            card.contains(&format!("\"{class}")),
            "the sidebar no longer renders `{class}`, which assets/desktop/ \
             still has rules for"
        );
        assert!(
            sheet.contains(&format!(".{class}")),
            "assets/desktop/ has no rule for `.{class}`, which the sidebar \
             renders — so the control ships unstyled"
        );
    }
}

/// Every half is reachable from the switch, and the one row that belongs
/// to neither half is reachable from the footer.
///
/// Both are spelled as a loop over the table rather than as two literal
/// buttons, and this is what holds that: a third plane, or a second
/// plane-free destination, then arrives as a row in `src/nav.rs` and
/// appears here on its own. Written out because the failure is silent —
/// a hard-coded pair goes on rendering two perfectly good segments while
/// the third half of the app has no way in.
///
/// Shown to fail: replace the `for half in Plane::ALL` loop with two
/// literal `Plane::Chat` / `Plane::Code` buttons and the first assertion
/// goes; drop the footer's loop and the second does.
#[test]
fn the_sidebar_is_generated_from_the_table_and_not_from_a_list() {
    let card = nav_card();
    assert!(
        card.contains("Plane::ALL"),
        "the plane switch no longer iterates `Plane::ALL`, so a half added \
         to the table would have no control that reaches it"
    );
    assert!(
        card.contains("nav::plane_free()"),
        "the sidebar footer no longer iterates `nav::plane_free()`, so \
         Settings — the one destination in neither half — has no way in"
    );
}

/// Pressing a segment NAVIGATES; it does not set a mode beside the
/// navigation.
///
/// The distinction is the whole reason `plane` is derived from
/// `dest.plane` rather than held in a signal, and getting it wrong is not
/// a visible bug on the day it is written: a switch that only set a local
/// signal would look right on every click and then say "Code" over a chat
/// the moment anything else navigated — ⌘R, the palette, an arrival
/// effect. Two sources for one fact, and the render is the one that loses.
///
/// A source scan because there is nothing else to ask: the alternative is
/// mounting `AppShell`, which needs a `DesktopContext` and an `AppCtx`
/// with a live storage provider under it, and `crate::selfscan`'s module
/// comment records why faking those renders a component that is not the
/// one that ships.
///
/// Shown to fail: replace the `onclick` with `plane_signal.set(half)` and
/// this goes red while every other test in the file stays green.
#[test]
fn the_switch_navigates_rather_than_setting_a_mode() {
    let card = nav_card();
    assert!(
        card.contains("(nav::primary(half).go)(&ctx)"),
        "a plane segment no longer navigates to that half's own \
         destination, so the switch and the pane can disagree about which \
         half the window is in"
    );
}

/// New MAKES ONE; it does not restore the one you had.
///
/// The sidebar's two navigating controls press the two halves of
/// `src/nav.rs`'s pair and it matters which is which. The switch presses
/// `go`, because "show me the other half" has nothing to reset. This
/// presses `go_root`, because a control called "New code session" that
/// lands you back in an old one is worse than one that is missing.
///
/// It shipped pressing `go`, and #197 is what that cost: `CODE.go` is one
/// `tab.set(Tab::Code)`, the button renders only when `on_home` is false,
/// and on the Code half that means the tab is already `Tab::Code` — so
/// every press from a code chat, the review screen or the pull list wrote
/// `Tab::Code` over `Tab::Code` and re-rendered the same screen. The Chat
/// half worked by accident, because `CHATS.go` shares `ctx.screen` with
/// Settings and so has to name a root on the way in.
///
/// A source scan for `the_switch_navigates_rather_than_setting_a_mode`'s
/// reason, written out there: `AppShell` calls
/// `dioxus::desktop::window()` and cannot be mounted. What `go_root` DOES
/// is held on the table itself, by `opening_a_destination_lands_on_its_own_root`
/// in `src/nav.rs`, from a pushed screen; this is what says the button
/// reaches for it.
///
/// Shown to fail: put `.go` back in that `onclick` and this goes red while
/// every other test in both files stays green — which is exactly the state
/// the shell shipped in.
#[test]
fn the_new_button_resets_the_half_rather_than_restoring_it() {
    let card = nav_card();
    assert!(
        card.contains("(nav::primary(plane).go_root)(&ctx)"),
        "the sidebar's New button no longer resets the half to its own \
         root, so on the Code plane — where it only ever renders with the \
         tab already `Tab::Code` — it writes the tab it is already on and \
         does nothing at all"
    );
    assert!(
        !card.contains("(nav::primary(plane).go)(&ctx)"),
        "something in the sidebar still navigates with `go` where the \
         plane is already the one on screen, which is the shape of #197"
    );
}

/// The scrim is rendered in every state, it is the first thing in the
/// body, and pressing it shuts the nav.
///
/// All three are load-bearing and none is visible to the compiler.
///
/// UNCONDITIONAL, which is the shell's standing rule and here is also what
/// keeps the gate that measures this feature honest. `docs/audit.js` flips
/// `data-nav` on captured markup rather than re-capturing, so a scrim Rust
/// rendered only while the nav was open would still be in the DOM in the
/// `nav closed` cells — full-screen, above everything, and exempting every
/// control in the window from the occlusion walk in a state where nothing
/// is overlaid at all. The check would go on reporting Clean while saying
/// nothing.
///
/// AHEAD OF THE PANEL, so that DOM order agrees with the z-index rather
/// than fighting it: `65-responsive.css` puts the panel one rung above the
/// scrim, and a scrim written after it would need that rung to be right to
/// avoid dimming the thing it belongs to.
///
/// AND IT WRITES `nav_open`, because `DISMISS_KEY` dismisses the sidebar by
/// CLICKING this element. Escape sends nothing back to Rust by design, so
/// this `onclick` is the whole of what the key does; a scrim that stopped
/// closing the panel would take Escape with it silently.
#[test]
fn the_overlay_scrim_is_unconditional_and_ahead_of_the_panel() {
    let code = shell_code();
    let head = block(
        &code,
        "div { class: \"shell-body\",",
        "aside { class: \"navpane\",",
    );
    assert!(
        head.contains("class: \"nav-scrim\""),
        "the shell body no longer renders a scrim before the sidebar. \
         Below 628 the panel overlays the content unconditionally, so \
         without it there is no dim, no click-away and — because \
         `DISMISS_KEY` presses this element — no Escape either, which is \
         the whole of #215"
    );
    assert!(
        head.contains("nav_open.set(false)"),
        "the scrim no longer closes the nav, so clicking it does nothing \
         and Escape, which works by clicking it, does nothing either"
    );
    assert!(
        !head.contains("if "),
        "something between the body and the panel is now conditional. The \
         scrim must be rendered in every state: docs/audit.js flips \
         `data-nav` on captured markup, so a scrim present only while the \
         nav is open would sit full-screen over the `nav closed` cells and \
         exempt the whole window from the occlusion walk"
    );
}
