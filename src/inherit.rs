//! What the desktop INHERITS, and what nobody decided.
//!
//! `assets/shared.css` is the design system and `src/app.rs` emits it into both
//! shells, so every rule in it lands in a 1440pt window as surely as on a 402pt
//! one. `assets/desktop/` is where a rule is meant to land differently. Between
//! those two facts sits the failure this module is the instrument for: a class
//! the desktop renders, styled by the shared sheet, that no desktop rule has
//! ever said anything about. It is not styled wrongly. It is styled by a
//! decision taken for a phone, and nobody has looked.
//!
//! MEASURED AT f386ebb, which is why this exists rather than a note in a
//! design doc: the shared sheet styles 178 leaf classes, the desktop can render
//! 163 of them, and `assets/desktop/` decides 56. **107 have no desktop
//! decision at all.** Eight of the defects found in one week of real-server
//! testing live in that set — `.action-row` (#201), `.scroll-bottom` (#209),
//! `.tool-icon` (#211), `.session-tile` (#63) are four of them — and every one
//! was found by a human hand-injecting markup into a captured state, because
//! nothing in the repo could ask the question.
//!
//! Nothing could ask it because nothing looked in the right place.
//! `every_class_the_desktop_shell_renders_is_in_the_captured_store`
//! (`src/shell/desktop/mod.rs`) scans the desktop files — the shell's own — and
//! `src/views/` is not among them. 102 of the 107 are rendered from
//! `src/views/`. That is the whole of why `.action-row` was invisible, and it
//! is why this check walks all modules reachable from the desktop.
//!
//! # The three sets
//!
//! **styled** — the leaf class of every selector in `assets/shared.css`.
//!
//! **reachable** — every class name written as a `class:` string literal in any
//! `src/**/*.rs` that writes one, minus `src/shell/mobile.rs` (the phone shell,
//! which no desktop binary compiles) and minus every item annotated
//! `#[cfg(any(target_os = "ios", target_os = "android"))]` or `#[cfg(test)]`.
//! The `cfg` arm is not decoration: without it `.drawer-group` reads as desktop
//! surface, and `src/shell/mod.rs`'s `render_group` — the only thing that
//! renders it — is compiled on phones alone.
//!
//! **decided** — the leaf class of every selector in `assets/desktop/`, read
//! through [`crate::css::SHELL_PARTS`], which two other tests already hold
//! equal to the string the binary embeds and to the directory on disk.
//!
//! The gap is `(styled ∩ reachable) − decided`.
//!
//! # What counts as a desktop decision
//!
//! **A rule whose SUBJECT carries the class** — the last compound of the
//! selector, the element the declarations actually land on. `.pane .topbar`
//! decides `.topbar` and says nothing about `.pane`; `.btn.primary` decides
//! both, because both are on the subject.
//!
//! The cheaper definition — "the class appears anywhere in a desktop selector"
//! — was tried and is WRONG, and the four names it differs on are the proof.
//! `80-measure.css` has `.pane-main .scroll:not(.diff)` and `95-transcript.css`
//! has `.pane-main .composer .send:not(.stop)`, whose own comment explains that
//! the `:not` is load-bearing precisely so the rule does NOT reach `.stop`. A
//! definition under which a rule that excludes a class counts as a decision
//! about it is a definition that goes green over the thing it was built to
//! find. The other two are `.insp-chip.off > i` and
//! `.nav-library.open > .icon:first-child`, where the subject is the child and
//! the class is context on its parent — and `.dot.off`, the offline connection
//! badge that #213 is about, would have read as decided on the strength of it.
//!
//! So context does not count, `:not(…)` and `:has(…)` do not count (a guard is
//! not a subject), and `:is(…)`/`:where(…)` DO, because those are the subject
//! written as an alternation. A rule that only sets a custom property on an
//! ancestor — `.pane { --measure: … }` — is a decision about `.pane` and about
//! nothing inside it, which is the same answer both ways round.
//!
//! # What this cannot see, stated rather than papered over
//!
//! **Granularity is the class, not the pair.** `.btn.primary` IS decided, by
//! `40-home-chat.css`'s `.home-compose-row .btn.primary` — and #120 is about
//! the same class in the permission modal, where no desktop rule reaches it.
//! One rule anywhere makes a class decided everywhere. Narrowing that would
//! mean modelling the ancestor chain, which is a cascade resolver and not a
//! test.
//!
//! **A class built at run time is invisible.** Nine `class:` values in the
//! scanned files are a call rather than a literal — `Mark::class`,
//! `TreeState::class`, `RecentState::class` (`src/shell/desktop/`),
//! `tag_class`, `value_class` (`inspector.rs`), `RowAction::class`
//! (`views/chrome.rs`), `ExtState::dot` (`views/extensions.rs`) and
//! `permission_button_class` (`views/chat.rs`) — and the scan reads none of
//! them. Measured, that hides nothing today: every name those helpers return
//! is either styled only by `assets/desktop/` and so outside this question
//! entirely (`mark`, `tree`, `recent`, `insp-tag`, `row-action`, `ok`, `bad`,
//! `accent`, `waiting`, `running`, `idle`, `awake`), or already reachable from
//! a literal somewhere else (`off`, `busy`, `err` from `class: "dot off"` in
//! `inspector.rs`; `btn`, `primary`, `secondary`, `danger-outline` from
//! `src/scheduler.rs`). Resolving them is not free and would be worse: the
//! Mobile arm of `RowAction::class` returns `"swipe-action"`, which is the
//! phone's alone, so a scan that read helper bodies would have to read
//! `Shell::Mobile` too or start reporting phone surface as desktop surface.
//!
//! **Element selectors are not classes.** `.md pre` is a shared rule the
//! desktop inherits and this module has no name to hang it on.
//!
//! **`assets/features/` is out of scope**, deliberately and not by oversight:
//! those five sheets reach the desktop the same way and have the same gap (12
//! classes, measured). They are a second wave, not a second definition — the
//! allowlist below is what Phase 2 triages, and it is long enough.

use crate::selfscan::stylesheet::{missing_writers, subjects_of};
use std::collections::{BTreeMap, BTreeSet};

/// THE GAP, NAMED: every class `assets/shared.css` styles, the desktop
/// renders, and `assets/desktop/` says nothing about.
///
/// THIS LIST MAY ONLY SHRINK. It is not a set of exemptions — it is the
/// unreviewed inherited surface of this shell, written down at the size it was
/// on the day the gate landed, and the test below fails if an entry stops being
/// needed as loudly as it fails when a new one appears. Adding to it is how the
/// gate gets given away one name at a time; the answer to a new name is a rule
/// in `assets/desktop/` that decides how the class should look in a 1440pt
/// window, or a decision — recorded — that the phone's value is already right
/// there, which is a rule too (`70-overrides.css` is full of them).
///
/// Grouped by the file that renders each one, because that is the unit of
/// triage: 102 of the 107 come out of `src/views/`, the shared views the two
/// shells wear differently, and the four biggest groups are the code plane's
/// diff viewer, the chat composer's chips and modals, the attachment tray and
/// the extensions/settings rows. None of those four has ever been reviewed at
/// desktop width.
const UNDECIDED: &[&str] = &[
    // src/views/code.rs — the diff viewer, the review actions, the code
    // plane's own lists. 43, the largest single block, and one shorter than it
    // was: `.action-row` came off it when `80-measure.css` put the code chat's
    // Diff/Pull-requests row on the same gutter as the composer it sits above
    // (#201).
    "action-chip",
    "banner",
    "bare",
    "btn-row",
    "busy",
    "cbox",
    "chip",
    "chip-name",
    "compose-field",
    "count",
    "diff",
    "diff-badge",
    // `diff-body` came off this list with #256, which put the Diff screen's own
    // row vocabulary inside a transcript's edit card and gave the slab a
    // hairline in `95-transcript.css` — the card's head and the slab measured
    // 1.06:1 apart in this window, and the rule beside it was already doing
    // exactly that for `.tool-output`.
    "diff-code",
    "diff-dir",
    "diff-file",
    "diff-file-head",
    "diff-name",
    "diff-note",
    "diff-path",
    "diff-progress",
    "diff-progress-fill",
    "diff-progress-label",
    "diff-progress-track",
    "diff-seen",
    "diff-sign",
    "diff-skip",
    "diff-skip-at",
    "diff-skip-label",
    "diff-stat",
    "err",
    "grow",
    "has-fab",
    "needed",
    "nowrap",
    "pull-actions",
    "session-ask",
    "session-ask-actions",
    "session-ask-more",
    "session-ask-title",
    "session-list",
    "session-meta",
    "stat",
    // src/views/chat.rs — the composer's model and effort chips and the
    // permission modal.
    "chip-effort",
    "chip-label",
    "chip-model",
    "chip-row",
    "dot-anim",
    "ellipsis",
    "error-box",
    "lost-ask",
    "modal-actions",
    "modal-pending",
    "modal-session",
    "modal-tool",
    "mode",
    "small",
    "stop",
    // src/views/attach.rs — the attachment tray above the composer.
    "attach",
    "attach-chip",
    "attach-icon",
    "attach-image",
    "attach-list",
    "attach-meta",
    "attach-name",
    "attach-remove",
    "attach-thumb",
    "attach-tray",
    "composer-chip",
    "reading",
    // src/views/extensions.rs — the extension cards and the setting rows the
    // settings screens share.
    "card",
    "fact",
    "field-label",
    "hint",
    "setting-list",
    "setting-main",
    "setting-name",
    "setting-note",
    "setting-row",
    "setting-value",
    "sheet-head",
    // src/views/chrome.rs — the session row's parts. `session-tile` came off
    // this list in #223: `70-overrides.css` gives it and `.session-quote` the
    // hairline the desktop's `--bg-secondary` remap left them without.
    // `session-title` came off in #224, when `80-measure.css` §7 took the
    // content column's row down to one line of title over one of preview.
    "attention",
    "session-age",
    "session-main",
    "subtitle",
    // src/views/recipes.rs — the recipe chooser.
    "choice",
    "choice-list",
    "choice-name",
    "selected",
    // src/views/session_settings.rs — the per-session sheet.
    "choice-lead",
    "choice-main",
    "choice-note",
    "sheet-search",
    // src/views/mod.rs — the scroll-to-bottom affordance's slot (#209 decided
    // the button itself) and the modal body every sheet is built from.
    "modal-body",
    "scroll-bottom-slot",
    // src/scheduler.rs — two of the three button faces.
    "danger-outline",
    "secondary",
    // src/views/settings.rs — the About block.
    "about",
    "about-conn",
    // src/shell/desktop/inspector.rs — `.dot.off`, the offline badge #213 is
    // about, and the one name on this list the desktop shell renders itself.
    "off",
    // src/shell/desktop/mod.rs — the disclosure state on the sidebar's
    // Library group.
    "open",
];

/// The first production location of each class reachable on desktop.
fn rendered_classes() -> BTreeMap<String, String> {
    crate::selfscan::classes(crate::selfscan::desktop().iter())
}

// ---- what a stylesheet decides -----------------------------------------

/// The classes `assets/shared.css` styles.
fn styled_classes() -> BTreeSet<String> {
    subjects_of(crate::css::SHARED)
}

/// The classes `assets/desktop/` decides.
fn decided_classes() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for &(_, body) in crate::css::SHELL_PARTS {
        out.extend(subjects_of(body));
    }
    out
}

// ---- the gates ---------------------------------------------------------

/// THE GATE. A class the desktop renders, the shared sheet styles, and
/// `assets/desktop/` has never mentioned, is a phone's decision shipping in a
/// 1440pt window with nobody's name on it.
///
/// Three assertions, and the second and third are what make [`UNDECIDED`] a
/// ledger rather than a suppression — it fails as loudly when an entry stops
/// being true as when a new name appears.
///
/// REPRODUCED, both directions, on this tree:
///
/// - Delete `80-measure.css`'s `.pane-main .fab` rule — the ONLY desktop
///   decision about `.fab`, and the one that moves the button off the pane's
///   edge onto the measure's — and this fails with `.fab (src/views/code.rs)`.
///   Nothing else in the repo does: `node docs/audit.js both` on that same
///   tree reports Clean over 98 phone states and 26 desktop states, because
///   the audit measures the captured store and no captured desktop state has
///   a `.fab` in it.
/// - Add `"topbar"` to [`UNDECIDED`] and the second assertion names it back:
///   `70-overrides.css` decides `.topbar`, so the line is a claim that has
///   stopped being true. Add a name nothing renders and the third does.
#[test]
fn every_shared_class_the_desktop_renders_has_a_desktop_decision() {
    let styled = styled_classes();
    let decided = decided_classes();
    let rendered = rendered_classes();

    // The floors, `src/shell/mod.rs`'s habit: say out loud that each scan found
    // something. A scan that matched nothing would pass forever, and all three
    // of these read a format — a selector, a `class:` attribute — that a tool
    // or a framework could change under them.
    assert!(
        styled.len() > 150,
        "assets/shared.css styles only {} leaf classes, which is far fewer than \
         it has — has the selector scan stopped recognising rules?",
        styled.len()
    );
    assert!(
        decided.len() > 150,
        "assets/desktop/ decides only {} leaf classes, which is far fewer than \
         it has",
        decided.len()
    );
    assert!(
        rendered.len() > 250,
        "the class scan found only {} names across the {} files of desktop \
         surface — has `class:` stopped being how an attribute is written?",
        rendered.len(),
        crate::selfscan::desktop().len()
    );

    let listed: BTreeSet<&str> = UNDECIDED.iter().copied().collect();
    assert_eq!(
        listed.len(),
        UNDECIDED.len(),
        "UNDECIDED names {} classes and {} of them are distinct. A duplicate is \
         a line nobody can delete, because deleting either one leaves the list \
         still naming it and the gate still green.",
        UNDECIDED.len(),
        listed.len()
    );

    let gap: BTreeMap<&str, &str> = rendered
        .iter()
        .filter(|(class, _)| styled.contains(class.as_str()))
        .filter(|(class, _)| !decided.contains(class.as_str()))
        .map(|(class, file)| (class.as_str(), file.as_str()))
        .collect();

    let unlisted: Vec<String> = gap
        .iter()
        .filter(|(class, _)| !listed.contains(*class))
        .map(|(class, file)| format!(".{class} ({file})"))
        .collect();
    assert!(
        unlisted.is_empty(),
        "{} class(es) the desktop renders are styled by assets/shared.css and \
         decided by nothing in assets/desktop/: {}. That is the phone's answer \
         shipping in a 1440pt window with nobody's name on it — the sheet is \
         emitted into BOTH shells, so a value chosen against a 402pt frame is \
         in force here until a desktop rule says otherwise. Write the rule, or \
         write the rule that says the phone's value is right (70-overrides.css \
         is full of those). Adding a line to UNDECIDED is not the answer: that \
         list may only shrink.",
        unlisted.len(),
        unlisted.join(", ")
    );

    let landed: Vec<&&str> = UNDECIDED
        .iter()
        .filter(|class| decided.contains(**class))
        .collect();
    assert!(
        landed.is_empty(),
        "UNDECIDED names {landed:?}, which assets/desktop/ now decides. The \
         list may only shrink: delete them, so that the next class to go \
         undecided is a failure and not a line in a list that has stopped \
         being true."
    );

    let gone: Vec<&&str> = UNDECIDED
        .iter()
        .filter(|class| !decided.contains(**class))
        .filter(|class| !gap.contains_key(**class))
        .collect();
    assert!(
        gone.is_empty(),
        "UNDECIDED names {gone:?}, which is not in the gap at all — either \
         assets/shared.css no longer styles it, or nothing the desktop \
         compiles renders it. Same rule: delete them. An entry that names \
         nothing is an entry nobody can check."
    );
}

/// Check both halves of the desktop surface, including shared views.
#[test]
fn the_scan_reads_every_file_that_writes_a_class() -> std::io::Result<()> {
    let sources = crate::selfscan::desktop();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let missing = missing_writers(&root, sources)?;
    assert!(missing.is_empty(), "unscanned class writers: {missing:?}");
    let writers = sources
        .iter()
        .filter(|(_, source)| !crate::selfscan::attributes(source, "class").is_empty())
        .collect::<Vec<_>>();
    assert!(writers.len() > 15, "only {} class writers", writers.len());
    for prefix in ["views/", "shell/desktop/"] {
        assert!(
            writers.iter().any(|(name, _)| name.starts_with(prefix)),
            "no class writers in {prefix}"
        );
    }
    assert!(!sources.contains_key("shell/mobile.rs"));
    Ok(())
}

/// THE PHONE CUT DOES SOMETHING, AND NOT TOO MUCH.
///
/// `assets/shared.css`'s own header names the phone-only classes: `.ptr`, the
/// drawer panel head (`.drawer`, `.drawer-scrim`, `.drawer-brand`) and
/// `.drawer-group`. Three different mechanisms keep them out of the reachable
/// set — `.ptr` is written by `src/viewport.rs` in JavaScript and never as a
/// `class:` attribute at all, the drawer head comes from the un-compiled
/// `src/shell/mobile.rs`, and `.drawer-group` comes from `render_group` in
/// `src/shell/mod.rs`, which is `cfg`'d to phones inside a file the scan does
/// read. Only the third exercises the item mask, and it is the one
/// that would fail silently: a cut that did nothing would put five classes the
/// desktop cannot render into the gap, and 107 unreviewed names is not a number
/// anyone would notice five wrong ones in.
///
/// The other half is the opposite risk — ending LATE
/// and eating real code. `render_destination` sits directly below
/// `render_group` in the same file and is NOT `cfg`'d, because both shells
/// render a nav row; `.drawer-item` is what it writes, and if the cut ran on
/// past the closing brace it would go missing.
#[test]
fn the_scan_agrees_with_the_sheet_about_what_is_the_phones_alone() {
    let styled = styled_classes();
    let rendered = rendered_classes();
    for class in [
        "ptr",
        "drawer",
        "drawer-scrim",
        "drawer-brand",
        "drawer-group",
    ] {
        assert!(
            styled.contains(class),
            "assets/shared.css no longer styles .{class}, which its own header \
             lists as one of the phone's own — the header and the sheet have \
             come apart"
        );
        assert!(
            !rendered.contains_key(class),
            "the scan reads .{class} as desktop surface. assets/shared.css's \
             header says it is the phone's alone, so either the header is now \
             wrong or the cut that is supposed to drop it — the phone `cfg`, \
             src/shell/mobile.rs, or JavaScript — has stopped dropping it. \
             Every rule in shared.css about it would then be counted as \
             inherited surface nobody decided."
        );
    }
    assert_eq!(
        rendered
            .get("drawer-item")
            .and_then(|s| s.split_once(':'))
            .map(|(file, _)| file),
        Some("src/shell/mod.rs"),
        "src/shell/mod.rs no longer offers .drawer-item to the desktop. \
         `render_destination` writes it and is deliberately NOT `cfg`'d — the \
         two shells share the row — so this going missing most likely means the \
         phone cut above it ran past `render_group`'s closing brace and ate the \
         rest of the file."
    );
}
