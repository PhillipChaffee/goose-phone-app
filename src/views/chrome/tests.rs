use super::*;

#[test]
fn mobile_delete_action_uses_delete_label_trash_icon_and_danger_class() {
    let face = RowFace::DELETE;
    assert_eq!(face.label, "Delete");
    assert_eq!(face.icon, "trash");
    assert!(face.danger);
    assert_eq!(face.class(), "swipe-action danger");
}

/// The saturated fill is the destructive exemption, not the default: a
/// tray button that only archives must not wear it.
#[test]
fn an_ordinary_tray_button_is_not_painted_as_a_danger() {
    let face = RowFace::plain("Archive", "archive");
    assert!(!face.danger);
    assert_eq!(face.class(), "swipe-action");
}

#[test]
fn the_phone_row_action_is_exactly_what_shipped() {
    let delete = RowFace::DELETE;
    let rename = RowFace::plain("Rename", "pencil");
    assert_eq!(delete.class(), "swipe-action danger");
    assert_eq!(rename.class(), "swipe-action");
    assert_eq!(delete.label, "Delete");
    assert_eq!(rename.label, "Rename");
}

/// Check actual rendered tray buttons as well as the captured gallery.
#[test]
fn the_phone_row_action_still_matches_the_markup_that_shipped() {
    let gallery = shipped_markup();
    for face in [RowFace::DELETE, RowFace::plain("Rename", "pencil")] {
        let word = face.label;
        let class = face.class();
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
        "a row-action class reached the captured markup"
    );
}

fn shipped_markup() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/gallery-states.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(!raw.is_empty(), "cannot read {}", path.display());
    let states: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&raw).unwrap_or_default();
    let phone: Vec<String> = states.into_values().collect();
    assert!(
        !phone.is_empty(),
        "{} holds no phone state — every claim below would pass vacuously",
        path.display()
    );
    phone.join("\n")
}

/// The last open id can outlive the detail screen. A list must still
/// render ordinary swipe rows with their actions visible as text.
#[test]
fn the_phone_has_no_selected_row() {
    let html = crate::testkit::render(|| {
        let actions = vec![
            RowAction::delete(EventHandler::new(|()| {})),
            RowAction::new(
                RowFace::plain("Rename", "pencil"),
                EventHandler::new(|()| {}),
            ),
        ];
        rsx! {
            ListRow { icon: "book", title: "Example", actions, on_open: move |()| {},
                span { "Example" }
            }
        }
    });
    assert!(html.contains(r#"class="session-item""#), "{html}");
    for face in [RowFace::DELETE, RowFace::plain("Rename", "pencil")] {
        assert!(
            html.contains(&format!(r#"<button class="{}">"#, face.class())),
            "unexpected swipe attributes: {html}"
        );
        assert!(
            html.contains(&format!("</svg>{}</button>", face.label)),
            "{html}"
        );
    }
    assert!(
        !shipped_markup().contains("session-item on"),
        "a selected row reached the phone's captured markup"
    );
}
