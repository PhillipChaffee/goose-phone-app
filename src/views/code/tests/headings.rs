#[test]
fn the_code_screens_keep_their_headings_and_new_session_label() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
    let mut functions = Vec::new();
    for path in crate::selfscan::production_files(&root)? {
        let source = crate::selfscan::production_source(&path)?;
        let items = crate::selfscan::functions(&path, &source)?;
        functions.push((path, items));
    }
    for (pane, title) in [
        ("NewCodeChatView", "New code session"),
        ("CodeDiffView", "Review"),
        ("CodePullsView", "Pull requests"),
    ] {
        let lookup = |name: &str| {
            let matches = functions
                .iter()
                .filter_map(|(path, items)| items.get(name).map(|body| (path, body)))
                .collect::<Vec<_>>();
            assert_eq!(matches.len(), 1, "expected one production function {name}");
            matches[0]
        };
        let (path, body) = lookup(pane);
        let heading = if pane == "NewCodeChatView" {
            format!("\"aria-label\" : {title:?}")
        } else {
            format!("h1 {{ class : \"title ellipsis\" , {title:?} }}")
        };
        assert!(
            body.tokens.contains(&heading),
            "{}:{}: {pane} lacks {heading}",
            path.display(),
            body.line
        );
    }
    Ok(())
}
