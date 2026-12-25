use super::{code_of, stylesheet};

/// The bug, in miniature, on a fixture rather than on a real file.
///
/// A test module must not supply evidence for its own production assertion.
#[test]
fn the_scan_cannot_be_answered_by_the_test_module() {
    let source = concat!(
        "fn shell() {}\n",
        "\n",
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    #[test]\n",
        "    fn t() { assert!(s.contains(\"data-fullscreen\")); }\n",
        "}\n",
    );
    assert!(source.contains("data-fullscreen"), "the fixture is the bug");
    assert!(
        !code_of("fixture.rs", source).contains("data-fullscreen"),
        "the needle came back out of the test module, which is the whole \
         defect this function exists to close"
    );
}

/// Prose is not code. The doc comment above an attribute is about that
/// attribute and will quote it eventually; a scan that reads comments is a
/// scan a comment can satisfy.
#[test]
fn a_comment_cannot_answer_a_question_about_code() {
    let source = "/// sets \"data-nav\" on the shell\nfn shell() {}\n";
    assert!(!code_of("fixture.rs", source).contains("data-nav"));
}

/// The cut is a heuristic; the post-condition is the guarantee. A file
/// that puts its tests first, or reaches them by an attribute this does
/// not split on, has to fail loudly here rather than quietly go back to
/// handing assertions their own source.
///
/// `should_panic` on the MESSAGE and not on the panic alone, because the
/// two asserts in `code_of` fail for opposite reasons and a test that
/// accepted either would be satisfied by the wrong one.
#[test]
#[should_panic(expected = "supply its own needle")]
fn test_code_left_in_the_region_is_a_failure_and_not_a_scan() {
    let _ = code_of("fixture.rs", "#[test]\nfn t() {}\nfn shell() {}\n");
}

/// The other half of that: a cut that landed on nothing says so rather
/// than reporting a clean scan of an empty string. The floor is
/// `src/shell/mod.rs`'s `assert!(scanned > 10, …)` habit.
#[test]
#[should_panic(expected = "holds no function")]
fn a_region_with_no_code_in_it_is_not_a_clean_scan() {
    let _ = code_of("fixture.rs", "// all prose\n#[cfg(test)]\nmod tests {}\n");
}

/// #225, on a fixture in the shape of the file it was found on.
///
/// `src/views/mod.rs` declares `#[cfg(test)] pub(crate) mod press;` at
/// line 8 and its real test module at line 338, and the truncation this
/// replaces kept the seven lines above the first one — no `fn `, so the
/// floor fired and the file could not be scanned at all. What has to
/// survive is the code BETWEEN and AFTER the test items, which is where
/// `ScrollToBottom` lives, and with it `.scroll-bottom`: #209.
#[test]
fn a_test_only_item_above_the_code_does_not_take_the_code_with_it() {
    let source = concat!(
        "mod attach;\n",
        "\n",
        "#[cfg(test)]\n",
        "pub(crate) mod press;\n",
        "\n",
        "fn scroll_to_bottom() -> &'static str { \"scroll-bottom\" }\n",
        "\n",
        "#[cfg(test)]\n",
        "mod tests {\n",
        "    #[test]\n",
        "    fn t() { assert!(x.contains(\"never-shipped\")); }\n",
        "}\n",
    );
    let code = code_of("fixture.rs", source);
    assert!(
        code.contains("scroll-bottom"),
        "the code below a test-only `mod` declaration went with it, which \
         is #225: {code}"
    );
    assert!(
        !code.contains("press"),
        "the test-only module declaration itself survived the cut: {code}"
    );
    assert!(
        !code.contains("never-shipped"),
        "the second test module came back, so an assertion in it could \
         still answer a question about the shell: {code}"
    );
}

/// A `#[cfg(test)]` an `impl` block puts on one method is indented, so the
/// line walk cannot see where it ends — and everything under it would be
/// read as shipping code. Nothing in `src/` is written that way today;
/// this is what says so the day one is.
#[test]
#[should_panic(expected = "INDENTED")]
fn an_indented_test_attribute_is_a_cut_this_walk_cannot_make() {
    let source = concat!(
        "impl Shell {\n",
        "    #[cfg(test)]\n",
        "    fn only_for_tests() {}\n",
        "}\n",
    );
    let _ = code_of("fixture.rs", source);
}

/// The cut takes an item's stacked attributes with it. `src/views/code/mod.rs`
/// writes `#[cfg(test)]` and then a four-line `#[expect(…)]` above
/// `mod pressing`, and an attribute line ends no item — so the walk has to
/// run past all of them to the module's own closing brace.
#[test]
fn stacked_attributes_belong_to_the_item_under_them() {
    let source = concat!(
        "fn shipped() {}\n",
        "#[cfg(test)]\n",
        "#[expect(\n",
        "    clippy::panic,\n",
        "    reason = \"test scaffolding\"\n",
        ")]\n",
        "mod pressing {\n",
        "    fn helper() {}\n",
        "}\n",
        "fn also_shipped() {}\n",
    );
    let code = code_of("fixture.rs", source);
    assert!(
        !code.contains("pressing") && !code.contains("scaffolding"),
        "the walk stopped at one of the attribute lines and let the test \
         module back in: {code}"
    );
    assert!(
        code.contains("shipped") && code.contains("also_shipped"),
        "the walk ran past the module's closing brace and ate the code \
         after it: {code}"
    );
}

/// A file with no test module at all is not an error: the whole of it is
/// code, and the post-conditions are what decide whether that was true.
#[test]
fn a_file_with_no_tests_in_it_is_all_code() {
    let source = "fn shell() {}\nfn other() {}\n";
    assert_eq!(code_of("fixture.rs", source), source.trim_end());
}

use std::{collections::BTreeSet, fs, io, path::Path};

#[test]
fn nested_sources_exclude_test_decoys() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::create_dir(root.join("code"))?;
    fs::write(
        root.join("mod.rs"),
        "mod code; #[cfg(test)] #[path = \"fixture.rs\"] mod checks;",
    )?;
    fs::write(
        root.join("fixture.rs"),
        r#"fn fake() { rsx! { div { class: "only-in-tests" } } }"#,
    )?;
    fs::write(
        root.join("code/mod.rs"),
        "mod view; #[cfg(test)] mod cases;",
    )?;
    fs::write(
        root.join("code/cases.rs"),
        r#"fn decoy() { rsx! { div { class: "only-in-tests", "data-refresh": "decoy" } } }"#,
    )?;
    fs::write(
        root.join("code/view.rs"),
        r#"// src/main.rs
const COPY: &str = "escaped \" /* src/quoted.rs //";
// src/missing.rs
fn CodeDiffView() { rsx! {
    h1 { class: "title ellipsis", "Review" }
    div { "data-refresh": "code" }
    div { "data-refresh": "diff" }
    div { "data-refresh": "pulls" }
} }
#[cfg(test)] mod helpers { fn fake() { rsx! { div { class: "only-in-tests" } } } }
"#,
    )?;
    let sources = super::production_files(root)?
        .into_iter()
        .map(|path| Ok((path.display().to_string(), super::production_source(&path)?)))
        .collect::<io::Result<Vec<_>>>()?;
    let refresh = sources
        .iter()
        .flat_map(|(_, source)| super::attributes(source, r#""data-refresh""#))
        .map(|(_, name)| name)
        .collect::<Vec<_>>();
    let classes = super::classes(sources.iter().map(|(file, source)| (file, source)))
        .into_keys()
        .collect::<BTreeSet<_>>();
    let found = crate::citations::broken_citations(&sources);
    let broken: Vec<_> = found
        .iter()
        .map(|c| {
            (
                Path::new(&c.file)
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or_default(),
                c.line,
            )
        })
        .collect();
    assert_eq!(refresh, ["code", "diff", "pulls"], "{classes:?}");
    assert!(!classes.contains("only-in-tests"));
    assert_eq!(
        classes,
        stylesheet::subjects_of(".title, .ellipsis { display: block; }")
    );
    assert_eq!(broken, [("view.rs", 3)]);
    Ok(())
}

#[test]
fn test_gates_follow_modules_and_mask_inline_items() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::create_dir_all(root.join("nested"))?;
    fs::write(
        root.join("main.rs"),
        r#"
mod nested {
    #[cfg(test)] pub(crate) mod decoy;
    #[cfg(any(target_os = "ios", target_os = "android"))]
    mod mobile;
    #[cfg(not(test))] mod shared;
}
#[cfg(all(test, feature = "sample"))]
fn fixture() { let s = "}"; }
fn shipped() {}"#,
    )?;
    fs::write(root.join("nested/decoy.rs"), "mod child;")?;
    fs::write(root.join("nested/mobile.rs"), "fn mobile() {}")?;
    fs::write(root.join("nested/shared.rs"), "fn shared() {}")?;
    let files = super::production_files(root)?;
    assert_eq!(
        files,
        ["main.rs", "nested/mobile.rs", "nested/shared.rs"].map(|p| root.join(p))
    );
    let source = super::production_source(&root.join("main.rs"))?;
    assert!(!source.contains("fixture"));
    assert!(!source.contains("decoy"));
    assert_eq!(source.lines().nth(9), Some("fn shipped() {}"));
    let sources = super::writer_sources(root)?;
    assert!(sources.contains_key("nested/mobile.rs"));
    assert!(!super::modules(root, true)?.contains(&root.join("nested/mobile.rs")));
    Ok(())
}

/// Compare the actual Code surface on both sides of a module split.
#[test]
fn moving_code_preserves_classes_literals_and_headings() -> io::Result<()> {
    fn snapshot(root: &Path) -> io::Result<[BTreeSet<String>; 3]> {
        let sources = super::writer_sources(root)?;
        let classes = super::classes(sources.iter()).into_keys().collect();
        let mut literals = BTreeSet::new();
        let mut headings = BTreeSet::new();
        for (name, source) in &sources {
            literals.extend(super::literals(source).into_iter().map(|(_, text)| text));
            let functions = super::functions(&root.join(name), source)?;
            for (name, heading) in [
                ("NewCodeChatView", r#""aria-label" : "New code session""#),
                (
                    "CodeDiffView",
                    r#"h1 { class : "title ellipsis" , "Review" }"#,
                ),
                (
                    "CodePullsView",
                    r#"h1 { class : "title ellipsis" , "Pull requests" }"#,
                ),
            ] {
                if functions
                    .get(name)
                    .is_some_and(|body| body.tokens.contains(heading))
                {
                    headings.insert(name.to_owned());
                }
            }
        }
        Ok([classes, literals, headings])
    }
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::write(root.join("mod.rs"), "mod views;")?;
    let views = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
    for path in super::production_files(&views)? {
        let relative = path.strip_prefix(&views).map_err(io::Error::other)?;
        let dest = root.join("views").join(relative);
        fs::create_dir_all(dest.parent().unwrap_or(root))?;
        fs::copy(path, dest)?;
    }
    let before = snapshot(root)?;
    assert!(before[0].contains("title"));
    assert!(before[1].contains("Review"));
    assert_eq!(before[2].len(), 3);
    fs::create_dir(root.join("group"))?;
    fs::rename(root.join("views"), root.join("group/views"))?;
    fs::write(root.join("mod.rs"), "mod group;")?;
    fs::write(root.join("group/mod.rs"), "mod views;")?;
    assert_eq!(snapshot(root)?, before);
    Ok(())
}

#[test]
fn path_modules_resolve_children_beside_the_override() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::create_dir(root.join("region"))?;
    fs::write(
        root.join("main.rs"),
        r#"#[path="region/view.rs"] mod screen; mod private;"#,
    )?;
    fs::write(root.join("region/view.rs"), "mod detail;")?;
    fs::write(root.join("region/detail.rs"), "fn detail() {}")?;
    fs::write(root.join("private.rs"), "#![cfg(test)]\nmod fixtures;")?;
    let paths = super::production_files(root)?;
    assert_eq!(
        paths,
        ["main.rs", "region/detail.rs", "region/view.rs"].map(|name| root.join(name))
    );
    assert!(super::production_source(&root.join("private.rs"))?
        .trim()
        .is_empty());
    Ok(())
}

#[test]
fn quoted_comment_delimiters_do_not_create_citations() {
    let files = [
        (
            "widget.js".to_owned(),
            "const x = '/* src/missing.rs */'; const y = `// src/missing.rs`;".to_owned(),
        ),
        (
            "widget.css".to_owned(),
            ".label {content: '/* src/missing.rs */'}".to_owned(),
        ),
        (
            "widget.rs".to_owned(),
            r##"const S: &str = r#" " // src/missing.rs "#;"##.to_owned(),
        ),
    ];
    assert!(crate::citations::broken_citations(&files).is_empty());
}

#[test]
fn module_directory_does_not_promote_test_only_crate_names() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::write(
        root.join("mod.rs"),
        "#[cfg(test)] mod main; #[cfg(test)] mod lib;",
    )?;
    for name in ["main.rs", "lib.rs"] {
        fs::write(
            root.join(name),
            r#"fn fake() { rsx! { div { class: "only-in-tests" } } }"#,
        )?;
    }
    assert_eq!(super::production_files(root)?, [root.join("mod.rs")]);
    Ok(())
}

#[test]
fn gated_statements_do_not_supply_production_classes() -> io::Result<()> {
    let source = r#"fn shipped() {
    #[cfg(test)] let fixture = rsx! { div { class: "only-in-tests" } };
    #[cfg(test)] rsx! { div { class: "test-macro" } }
    #[cfg(test)] { rsx! { div { class: "test-block" } } }
    rsx! { div { class: "shipped" } }
}"#;
    let code = super::mask_source(Path::new("view.rs"), source.to_owned(), false)?;
    assert_eq!(
        super::attributes(&code, "class"),
        [(5, "shipped".to_owned())]
    );
    Ok(())
}

#[test]
fn every_class_writer_must_be_accounted_for() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::create_dir(root.join("views"))?;
    fs::create_dir_all(root.join("shell/mobile"))?;
    fs::write(root.join("main.rs"), "mod views; mod shell;")?;
    fs::write(root.join("shell/mod.rs"), "mod mobile;")?;
    let writer = r#"fn render() { rsx! { div { class: "shared" } } }"#;
    fs::write(root.join("shell/mobile/mod.rs"), writer)?;
    let mut declarations = vec![String::from("#[cfg(test)] mod fixture;")];
    fs::write(root.join("views/fixture.rs"), writer)?;
    for i in 0..17 {
        declarations.push(format!("mod view{i};"));
        fs::write(root.join(format!("views/view{i}.rs")), writer)?;
    }
    fs::write(root.join("views/mod.rs"), declarations.join("\n"))?;
    let mut sources = super::writer_sources(root)?;
    assert!(stylesheet::missing_writers(root, &sources)?.is_empty());
    sources.remove("views/view8.rs");
    assert_eq!(
        stylesheet::missing_writers(root, &sources)?,
        BTreeSet::from(["views/view8.rs".to_owned()])
    );
    Ok(())
}

#[test]
fn class_writer_inventory_reads_spaced_attributes() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::write(root.join("main.rs"), "mod view; mod decoy;")?;
    fs::write(
        root.join("view.rs"),
        r#"fn render() { rsx! { div { class : "shared" } } }"#,
    )?;
    fs::write(
        root.join("decoy.rs"),
        r#"fn other() { let _ = "class : quoted"; }"#,
    )?;
    let missing = stylesheet::missing_writers(root, &std::collections::BTreeMap::new())?;
    assert_eq!(missing, BTreeSet::from(["view.rs".to_owned()]));
    Ok(())
}

#[test]
fn production_paths_override_test_aliases_in_the_class_inventory() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::create_dir(root.join("shared"))?;
    fs::write(
        root.join("main.rs"),
        r#"#[cfg(test)] #[path="shared.rs"] mod fixture; mod shared;"#,
    )?;
    let writer = r#"fn render() { rsx! { div { class: "shared" } } }"#;
    fs::write(root.join("shared.rs"), format!("mod child; {writer}"))?;
    fs::write(root.join("shared/child.rs"), writer)?;
    let mut sources = super::writer_sources(root)?;
    sources.remove("shared.rs");
    sources.remove("shared/child.rs");
    assert_eq!(
        stylesheet::missing_writers(root, &sources)?,
        BTreeSet::from(["shared.rs".to_owned(), "shared/child.rs".to_owned()])
    );
    Ok(())
}

#[test]
fn class_writer_inventory_distinguishes_dereferences_from_paths() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::write(root.join("main.rs"), "mod view; mod other;")?;
    fs::write(
        root.join("view.rs"),
        "fn render(name: &&str) { rsx! { div { class:*name } } }",
    )?;
    fs::write(
        root.join("other.rs"),
        "fn render() { let _ = class::lookup(); }",
    )?;
    let missing = stylesheet::missing_writers(root, &std::collections::BTreeMap::new())?;
    assert!(!missing.contains("other.rs"));
    assert!(missing.contains("view.rs"), "missed class:*name");
    Ok(())
}
#[test]
fn the_scan_reads_every_file_that_writes_a_class() -> std::io::Result<()> {
    let sources = crate::selfscan::writer_sources_cached();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let missing = stylesheet::missing_writers(&root, sources)?;
    assert!(missing.is_empty(), "unscanned class writers: {missing:?}");
    let writers = sources
        .iter()
        .filter(|(_, source)| !crate::selfscan::attributes(source, "class").is_empty())
        .collect::<Vec<_>>();
    assert!(writers.len() > 15, "only {} class writers", writers.len());
    for prefix in ["views/", "shell/"] {
        assert!(
            writers.iter().any(|(name, _)| name.starts_with(prefix)),
            "no class writers in {prefix}"
        );
    }
    Ok(())
}
