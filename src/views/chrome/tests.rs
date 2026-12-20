use super::*;

#[test]
fn mobile_delete_action_uses_delete_label_trash_icon_and_danger_class() {
    let face = RowFace::DELETE;
    assert_eq!(face.label, "Delete");
    assert_eq!(face.icon, "trash");
    assert!(face.danger);
    assert_eq!(face.class(Shell::Mobile), "swipe-action danger");
}

/// The saturated fill is the destructive exemption, not the default: a
/// tray button that only archives must not wear it.
#[test]
fn an_ordinary_tray_button_is_not_painted_as_a_danger() {
    let face = RowFace::plain("Archive", "archive");
    assert!(!face.danger);
    assert_eq!(face.class(Shell::Mobile), "swipe-action");
}

/// The phone's arm is FROZEN. These four strings are what
/// `assets/shared.css` styles, what `src/viewport.rs`'s tap-to-close handler
/// and `src/domdump.rs`'s `swiped` detector look for, and what all 49
/// captured gallery states contain. A change to any of them is a change to
/// mobile rendering, which is the one thing the desktop shell promised not
/// to make — so this is the assertion that turns the promise into a gate.
#[test]
fn the_phone_row_action_is_exactly_what_shipped() {
    let delete = RowFace::DELETE;
    let rename = RowFace::plain("Rename", "pencil");
    assert_eq!(delete.class(Shell::Mobile), "swipe-action danger");
    assert_eq!(rename.class(Shell::Mobile), "swipe-action");
    // A labelled button and no `title`, exactly as before: the tray's
    // buttons have always carried their word, and they have never carried
    // an attribute.
    assert_eq!(row_action_words(Shell::Mobile, delete), ("Delete", None));
    assert_eq!(row_action_words(Shell::Mobile, rename), ("Rename", None));
}

/// The desktop's arm: an icon with the label as its accessible name, and
/// no word in the row.
#[test]
fn the_desktop_row_action_names_itself_without_a_word_in_the_row() {
    for face in [RowFace::DELETE, RowFace::plain("Rename", "pencil")] {
        let (word, title) = row_action_words(Shell::Desktop, face);
        assert_eq!(word, "");
        assert_eq!(
            title,
            Some(face.label),
            "an icon-only button with no accessible name is a control \
                 nobody can identify"
        );
    }
}

/// The literals above are pinned to this file. This pins them to the
/// SHIPPED MARKUP: `docs/gallery-states.json` is 49 states dumped out of
/// the running app on a device, it is what `docs/audit.js` measures, and
/// it is never hand-edited. So the phone's tray button is reconstructed
/// here from what the code says it emits and looked up in what the phone
/// actually emitted — which is as close to "mobile rendering did not
/// change" as anything can get without a device in the room.
///
/// What each half actually proves, stated exactly, because a test whose
/// comment overclaims is a test a future reader trusts for the wrong
/// reason. `docs/gallery-states.json` was captured before this branch
/// existed and is never hand-edited, so NOTHING the new code emits can
/// change what is in it — the two `contains` are one-directional: they say
/// the strings this file builds are still findable in what the phone
/// shipped. What guards against a `title` reaching the phone is the plain
/// `assert_eq!(title, None, …)` below, and what guards against the desktop
/// class reaching it is the `!contains("row-action")` at the end. The
/// opening tag pins the class and the attribute that follows it; the
/// closing pins the word to the row, directly after the icon.
#[test]
fn the_phone_row_action_still_matches_the_markup_that_shipped() {
    let gallery = shipped_markup();
    for face in [RowFace::DELETE, RowFace::plain("Rename", "pencil")] {
        let (word, title) = row_action_words(Shell::Mobile, face);
        let class = face.class(Shell::Mobile);
        assert_eq!(title, None, "the tray has never carried an attribute");
        let opening = format!("<button class=\"{class}\" data-dioxus-id=\"");
        assert!(
            gallery.contains(&opening),
            "no captured state contains `{opening}` — the phone's tray \
                 button is no longer the one the gallery was captured from"
        );
        let closing = format!("</svg>{word}</button>");
        assert!(
            gallery.contains(&closing),
            "no captured state contains `{closing}` — the phone's tray \
                 button has lost its word, or gained something between the \
                 icon and it"
        );
    }
    assert!(
        !gallery.contains("row-action"),
        "a desktop class reached the phone's captured markup"
    );
}

/// The 49 states the PHONE was captured in, unescaped.
///
/// Read from disk rather than `include_str!`ed, following
/// `src/viewport.rs`'s own fixture test: it is 352K, and a test does not
/// need it in the binary.
///
/// The phone's half of the store, and the filter is the point rather than
/// housekeeping. `docs/gallery-states.json` holds both shells now — a
/// desktop dump's key carries `shell::DUMP_PREFIX` — and every assertion
/// below is of the form "no captured state contains this desktop class",
/// which the desktop's own states would answer for the phone and fail.
/// Keyed rather than pattern-matched on the markup for the reason the
/// prefix exists at all: which shell drew a state is a fact about the
/// capture, not something to infer from what is in it.
fn shipped_markup() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery-states.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(!raw.is_empty(), "cannot read {}", path.display());
    let states: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&raw).unwrap_or_default();
    let phone: Vec<String> = states
        .into_iter()
        .filter(|(key, _)| !key.starts_with(crate::shell::DUMP_PREFIX_DESKTOP))
        .map(|(_, markup)| markup)
        .collect();
    // Not `!raw.is_empty()` twice. A store that had lost its phone half
    // entirely would leave every `contains` assertion below trivially
    // satisfied and every `!contains` one vacuously true, which is a test
    // that has stopped testing rather than one that fails.
    assert!(
        !phone.is_empty(),
        "{} holds no phone state — every claim below would pass vacuously",
        path.display()
    );
    phone.join("\n")
}

/// The phone has no selected row, whatever a list passes.
///
/// Not a tidiness point. The state the lists read — `ctx.chat.session_id`,
/// `ctx.scheduler.open`, `ctx.skills.open` — outlives the screen that set
/// it, so on the phone a row would come back from a chat wearing a
/// highlight the phone has never shipped, in the one place `docs/audit.js`
/// measures. The class string is the frozen literal, and this is the gate
/// on it.
#[test]
fn the_phone_has_no_selected_row() {
    assert!(!row_is_marked(Shell::Mobile, true));
    assert!(!row_is_marked(Shell::Mobile, false));
    assert!(row_is_marked(Shell::Desktop, true));
    assert!(!row_is_marked(Shell::Desktop, false));

    assert!(
        !shipped_markup().contains("session-item on"),
        "a selected row reached the phone's captured markup"
    );
}

/// A desktop row must not borrow the tray's class, or the tray's 84px
/// min-width, its full-row height and the card's curve on its trailing
/// edge all follow it onto a row that does not swipe.
///
/// Iterating the faces rather than naming two is the habit that keeps this
/// honest: a `RowFace` added later is one line in this array away from
/// being covered.
#[test]
fn no_desktop_row_class_is_a_phone_class() {
    for face in [RowFace::DELETE, RowFace::plain("Archive", "archive")] {
        assert_ne!(face.class(Shell::Desktop), face.class(Shell::Mobile));
        assert!(!face.class(Shell::Desktop).contains("swipe"));
    }
}
