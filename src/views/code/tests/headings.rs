use super::*;

/// The window's bar and the pane below it must call a screen the same
/// thing, and for three of this file's screens nothing in the compiler
/// makes them.
///
/// The code chat is safe by construction — its heading reads `chat_crumb`
/// directly. These three are literals written twice on purpose: promoting
/// the headers' static text nodes to interpolated ones would change the
/// phone's captured markup for screens this work is not about (see
/// `diff_crumb`), and the New screen's name lives on an `aria-label`
/// rather than in a heading at all.
///
/// What this proves, exactly: each string the window's bar paints is the
/// argument to a `Crumb` constructor AND the text of the pane's own name
/// node — its `h1.title`, or for the New screen the `aria-label` that
/// stands in for one. Two named halves, one assertion each, either of
/// which can fail on its own.
///
/// COUNTING WAS TRIED AND IT DOES NOT WORK, twice over. The first version
/// read `include_str!("code.rs")` and asked for two occurrences of the
/// title, one for the crumb and one for the header — but `include_str!` of
/// this file includes this module, so `"Review".to_owned()` on the line
/// below was one of the two it counted: delete
/// `h1 { class: "title ellipsis", "Review" }` from `CodeDiffView` and the
/// test passed. Scanning `code_of` fixes that one and not the general
/// case, because a count is the wrong question: "Pull requests" is also
/// the label on the chip that opens the screen, so it stands at three
/// occurrences with the tests cut off and survives losing its heading at
/// two. Naming the node is what a count was standing in for.
///
/// The cost is that it is coupled to how the header is written. Change
/// `h1.title.ellipsis` to something else and this goes red on a screen
/// that is fine — red on a refactor, which is the direction a guard is
/// allowed to be wrong in, and the message says which of the two shapes
/// it was looking for.
#[test]
fn the_window_bar_names_a_screen_the_way_the_pane_does() -> std::io::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
    let mut functions = Vec::new();
    for path in crate::selfscan::production_files(&root)? {
        let source = crate::selfscan::production_source(&path)?;
        let items = crate::selfscan::functions(&path, &source)?;
        functions.push((path, items));
    }
    for (pane, crumb, title) in [
        ("CodeNewView", "new_crumb", new_crumb().title),
        ("CodeDiffView", "diff_crumb", "Review".to_owned()),
        ("CodePullsView", "pulls_crumb", "Pull requests".to_owned()),
    ] {
        let lookup = |name: &str| {
            let matches = functions
                .iter()
                .filter_map(|(path, items)| items.get(name).map(|body| (path, body)))
                .collect::<Vec<_>>();
            assert_eq!(matches.len(), 1, "expected one production function {name}");
            matches[0]
        };
        let (path, body) = lookup(crumb);
        assert!(
            body.tokens
                .contains(&format!("Crumb :: detailed ({title:?}"))
                || body.tokens.contains(&format!("Crumb :: plain ({title:?}")),
            "{}:{}: {crumb} no longer names {title:?}",
            path.display(),
            body.line
        );
        let (path, body) = lookup(pane);
        let heading = if pane == "CodeNewView" {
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
