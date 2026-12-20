use super::*;

/// Every class name the shell renders that only a stylesheet gives
/// meaning to. Rust writes them, CSS is the only thing that reads them,
/// and nothing in the compiler connects the two — so a rename on either
/// side leaves a control that visibly does nothing, with no error
/// anywhere. `.window-drag` is the worst of them: rename it and the
/// window silently stops being draggable, because `src/main.rs` has taken
/// the titlebar away and that strip is the only replacement.
///
/// The one scan in this module that could already fail, and it was
/// checked rather than assumed: `class: "traffic-slotz"` in the render
/// fails it with "src/shell/desktop/mod.rs no longer renders .traffic-slot",
/// because the needle is `class: "…"` and the list below holds the bare
/// name. It reads `shell_code()` all the same, so that this stays true of
/// the next name somebody adds to that list.
#[test]
fn every_class_the_shell_renders_is_styled_somewhere() {
    let shell = shell_code();
    // `format!` and not `concat!`: `concat!` takes literals only, and the
    // desktop sheet is now thirteen files joined by a `concat!` of its own
    // in `src/css.rs`, which is a const rather than a literal.
    let sheets = format!(
        "{}{}",
        crate::css::SHELL,
        include_str!("../../../../assets/platform/macos.css"),
    );
    // A selector, not a substring. `.contains(".window-drag")` is
    // satisfied by `.window-draggg`, so the first draft of this test
    // passed against a deliberately broken stylesheet — proved by
    // renaming the class and watching it go green. A class name ends
    // where a CSS identifier ends.
    let styled = |name: &str| {
        let needle = format!(".{name}");
        sheets.match_indices(&needle).any(|(at, _)| {
            sheets[at + needle.len()..]
                .chars()
                .next()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_'))
        })
    };

    for class in [
        "shell-chrome",
        "traffic-slot",
        "window-drag",
        "nav-toggle",
        "chrome-title",
        "chrome-heading",
        "chrome-sub",
        "navcard",
        "navpane",
    ] {
        assert!(
            shell.contains(&format!("class: \"{class}\"")),
            "src/shell/desktop/mod.rs no longer renders .{class}"
        );
        assert!(
            styled(class),
            "nothing styles .{class}, which the shell still renders"
        );
    }
}

// ---- is the store still a description of this app? -------------------
//
// `docs/gallery-states.json` is 69 states of real markup, and everything
// visual this repo checks reads it: `docs/audit.js` measures those states
// and `docs/style-gallery.html` renders them. A capture REPLACES it, so
// between captures it is a photograph — and the one thing a photograph
// cannot show is that the thing it is of has changed. Markup lands, the
// store keeps saying what the app said on the day it was driven, and the
// audit goes on reporting Clean over it. That is not hypothetical: it has
// already produced a Clean audit over a sidebar the app no longer
// rendered.
//
// ONE DIRECTION IS DECIDABLE AND THE OTHER IS NOT, which is the whole
// shape of this check. `src/selfscan.rs` rejects captured markup as
// evidence and is right to: "the shell has stopped rendering this" cannot
// be read off a capture, because a stale answer is still an answer. The
// question here is the reverse one — the shell renders `.tree-branch`, is
// there any captured state that contains it — and that one the source
// settles, because the source is what ships. Source is authoritative for
// what the app emits; the store is then measured against it, never the
// other way round.

fn rendered_classes() -> std::collections::BTreeMap<String, String> {
    crate::selfscan::classes(
        crate::selfscan::desktop()
            .iter()
            .filter(|(file, _)| file.starts_with("shell/desktop/")),
    )
}

/// Every class name any captured DESKTOP state contains.
///
/// The desktop's half of the store alone. A phone state is markup from the
/// other shell, and counting it would let `.warn` be "covered" by a phone
/// banner while no desktop frame the audit measures has ever contained
/// one — which is a state this app does not have, answering a question
/// about a state it does.
fn captured_classes() -> std::collections::BTreeSet<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery-states.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let states: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&raw).unwrap_or_default();
    assert!(!states.is_empty(), "cannot read {}", path.display());

    let mut out = std::collections::BTreeSet::new();
    let mut seen = 0_usize;
    for markup in states
        .iter()
        .filter(|(key, _)| key.starts_with(crate::shell::DUMP_PREFIX_DESKTOP))
        .map(|(_, markup)| markup)
    {
        seen += 1;
        for tail in markup.split("class=\"").skip(1) {
            let value = tail.split('"').next().unwrap_or_default();
            out.extend(value.split_whitespace().map(str::to_owned));
        }
    }
    assert!(
        seen > 0,
        "docs/gallery-states.json holds no `{}` state at all, so every \
         assertion below would be a claim about an empty set",
        crate::shell::DUMP_PREFIX_DESKTOP
    );
    out
}

/// THE GAP, NAMED. Classes the desktop shell renders that no captured
/// state contains — so the audit has never measured one, and the gallery
/// has never shown one.
///
/// THIS LIST MAY ONLY SHRINK. It is not a set of exemptions: it is the
/// unmeasured surface of this shell, written down at the size it was on
/// the day the check landed, and the test below fails if an entry stops
/// being needed — either because a capture reached it or because the shell
/// stopped rendering it. Adding to it is how the gate this whole block
/// exists to build gets given away one name at a time; the answer to a new
/// name is a capture that drives the screen it is on, not a line here.
///
/// What is left on it is ONE name, and it is unreachable rather than
/// merely undriven — which is the distinction that matters, because the
/// other forty-nine went away by being driven. The capture that removed
/// them ran both fakes, connected both halves, opened a code session, a
/// review, a pull request and a goose turn that called two tools, and
/// parked a permission on the board so the tiles could be seen counting
/// one.
///
/// It was four until #249. `pane-empty` and its two children were
/// `empty_detail`, whose arm ran for a destination with `root: None` and
/// no detail — and `src/nav.rs` has exactly one `root: None` row, Settings,
/// whose `detail` closure takes `_` and returns `Some`. Three of these four
/// lines were therefore this list's own evidence that a function was dead,
/// which is a use it was never meant to be put to: a ledger of what a
/// CAPTURE has not reached had become the only record that a piece of the
/// app could not be reached at all. The function went, the argument moved
/// to the pane's own arms, and the ledger went back to holding one thing.
///
/// `insp-empty` is the inspector saying it has nothing, and
/// `inspector::plane_facts` returns empty only when the plane's server URL
/// is *unset* — not when it is set and unreachable, which is what a killed
/// fake gives you. A `dev_seed!` build has both URLs compiled in, so the
/// only route to it is a first launch with an untouched Settings screen,
/// and that is a launch whose every other state is emptier than the one
/// already in the store. It went uncaptured because the state that used to
/// carry it — `desktop-code-list` against a gateway that was not connected
/// — is precisely the defect #140 asked to fix. One class' worth of
/// coverage was the price of the whole Code board, and it is written here
/// rather than argued again.
const UNCAPTURED: &[&str] = &[
    // The inspector with no server URL to describe. See above: a seeded
    // build cannot reach it, and the state that used to was the bug.
    "insp-empty",
];

/// The store still describes the app — or says exactly where it does not.
///
/// REPRODUCED, because a check that cannot fail is worse than none and
/// this repo has shipped two of those. Both directions were measured on
/// this tree.
///
/// ADDITIVE, which is the campaign's standing rule for markup and so the
/// staleness this will actually meet: one `span { class: "chrome-nonce" }`
/// added to the window's bar and nothing else touched. This fails with
/// ".chrome-nonce (mod.rs)" — and `node docs/audit.js both` on the very
/// same tree reports **Clean**, because the audit reads the store and the
/// stylesheets and no Rust at all. There is nothing else in the repo that
/// can see an element the app gained and the store never did.
///
/// A RENAME, the other shape: `class="navcard"` renamed across all
/// thirteen desktop states, which is what a store one generation behind a
/// renamed class looks like. This fails with ".navcard (mod.rs)". The
/// audit reports 14,728 findings on that one — but that is the sidebar's
/// layout collapsing without its panel rule, not the audit noticing a
/// stale name, and it is a number a purely cosmetic class would not have
/// produced. The audit measures what it is given; only this can ask
/// whether it was given the right thing.
///
/// It fails in the other direction too, which is what makes [`UNCAPTURED`]
/// a ledger rather than a suppression: add a name to that list which is
/// already in the store and the second assertion names it back.
#[test]
fn every_class_the_desktop_shell_renders_is_in_the_captured_store() {
    let rendered = rendered_classes();
    // The floor, `src/shell/mod.rs`'s habit: say out loud that the scan
    // found something. A scan that matched nothing would pass forever.
    assert!(
        rendered.len() > 120,
        "the class scan found only {} names across the files of the \
         desktop shell, which is fewer than the shell has — has `class:` \
         stopped being how an attribute is written?",
        rendered.len()
    );
    let captured = captured_classes();

    let missing: Vec<String> = rendered
        .iter()
        .filter(|(class, _)| !captured.contains(class.as_str()))
        .filter(|(class, _)| !UNCAPTURED.contains(&class.as_str()))
        .map(|(class, file)| format!(".{class} ({file})"))
        .collect();
    assert!(
        missing.is_empty(),
        "the desktop shell renders {} class(es) that no captured state in \
         docs/gallery-states.json contains: {}. The store is a photograph \
         of the app and this is the app having changed since it was taken \
         — re-capture (`scripts/capture-gallery.py --only {} <log>` drives \
         the desktop half alone), because until then every audit and every \
         gallery frame is measuring markup that no longer ships.",
        missing.len(),
        missing.join(", "),
        crate::shell::DUMP_PREFIX_DESKTOP
    );

    let landed: Vec<&&str> = UNCAPTURED
        .iter()
        .filter(|class| captured.contains(**class))
        .collect();
    assert!(
        landed.is_empty(),
        "UNCAPTURED names {landed:?}, which the store now contains. The \
         list may only shrink: delete them from it, so that the next class \
         to go uncaptured is a failure and not a line in a list that has \
         stopped being true."
    );

    let gone: Vec<&&str> = UNCAPTURED
        .iter()
        .filter(|class| !rendered.contains_key(**class))
        .collect();
    assert!(
        gone.is_empty(),
        "UNCAPTURED names {gone:?}, which the desktop shell no longer \
         renders. Same rule: delete them. An entry that names nothing is \
         an entry nobody can check."
    );
}
