use super::without_comments;

fn declarations(css: &str, opens: &str) -> Vec<(String, String)> {
    let after = css.split_once(opens).map(|(_, rest)| rest);
    assert!(
        after.is_some(),
        "no `{opens}` in the sheet — the block this test reads is not there \
         to be read, so it is asserting nothing"
    );
    let body = after
        .unwrap_or_default()
        .split_once('}')
        .map_or("", |(body, _)| body);
    body.split(';').filter_map(split_declaration).collect()
}

fn split_declaration(decl: &str) -> Option<(String, String)> {
    let (prop, value) = decl.split_once(':')?;
    let prop = prop.trim();
    if prop.is_empty()
        || !prop
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some((prop.to_owned(), value.split_whitespace().collect()))
}

#[test]
fn only_a_real_declaration_is_read_as_one() {
    assert_eq!(
        split_declaration("  --accent :  #13bbaf "),
        Some(("--accent".to_owned(), "#13bbaf".to_owned())),
        "a declaration with slack around it is still a declaration, and the \
         value is compared after whitespace, so `var( --x )` and `var(--x)` \
         are one value"
    );
    assert_eq!(
        split_declaration("--text-code: min(var(--text-xs), 20px)"),
        Some((
            "--text-code".to_owned(),
            "min(var(--text-xs),20px)".to_owned()
        )),
        "a value with its own spaces must survive as one string, or every \
         calc() and clamp() in the sheet compares unequal to itself"
    );
    for not_a_declaration in [
        "@media (max-width: 900px)",
        "url(data:image/svg+xml,x)",
        ": #13bbaf",
        "--accent",
        "  ",
    ] {
        assert_eq!(
            split_declaration(not_a_declaration),
            None,
            "`{not_a_declaration}` is not a declaration and must not be read \
             as one — a scan that accepts it can report a duplicate property \
             that does not exist"
        );
    }
}

#[test]
fn ios_dynamic_type_applies_to_the_root_alone() {
    let css = without_comments(include_str!("../../assets/platform/ios.css"));
    assert_eq!(
        declarations(&css, "html {"),
        [("font".to_owned(), "-apple-system-body".to_owned())]
    );
    assert_eq!(css.matches('{').count(), 1);
}

#[test]
fn every_feature_sheet_is_embedded_once_and_comments_close() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/features");
    let mut bytes = super::SHARED.len();
    for entry in std::fs::read_dir(root)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "css") {
            let sheet = std::fs::read_to_string(&path)?;
            assert_eq!(super::STYLES.matches(&sheet).count(), 1, "{path:?}");
            bytes += sheet.len();
        }
    }
    assert_eq!(super::STYLES.len(), bytes);
    for sheet in [super::STYLES, include_str!("../../assets/platform/ios.css")] {
        let mut open = false;
        for pair in sheet.as_bytes().windows(2) {
            if pair == b"/*" || pair == b"*/" {
                assert_eq!(open, pair == b"*/");
                open = !open;
            }
        }
        assert!(!open);
    }
    Ok(())
}

#[test]
fn phone_gestures_and_drawer_have_their_own_rules() {
    let classes = crate::selfscan::stylesheet::subjects_of(&without_comments(super::SHARED));
    for name in [
        "ptr",
        "drawer",
        "drawer-scrim",
        "drawer-brand",
        "drawer-group",
    ] {
        assert!(classes.contains(name), "missing phone rule for {name}");
    }
}
