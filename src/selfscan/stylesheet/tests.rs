use super::{compound_classes, selectors, split_top, subject_of, BTreeSet};

#[test]
fn only_the_subject_of_a_selector_is_a_decision_about_it() {
    let classes = |selector: &str| {
        let mut out = BTreeSet::new();
        for one in split_top(selector, ',') {
            compound_classes(&subject_of(&one), &mut out);
        }
        out.into_iter().collect::<Vec<_>>()
    };

    assert_eq!(
        classes(".btn.primary"),
        ["btn", "primary"],
        "both classes are on the subject, so a rule for the compound decides \
         both"
    );
    assert_eq!(
        classes(".pane .topbar > .conn-badge"),
        ["conn-badge"],
        "context is not a decision: this rule moves the badge and says nothing \
         about the bar it is in"
    );
    assert_eq!(
        classes(".pane-main .scroll:not(.diff)"),
        ["scroll"],
        "80-measure.css's rule EXCLUDES .diff. Counting a guard as a decision \
         is the definition under which a rule written to miss a class reports \
         it as handled."
    );
    assert_eq!(
        classes(".pane-main:has(.scroll.diff) .topbar"),
        ["topbar"],
        ":has() is a question about a descendant, not a claim about it"
    );
    assert_eq!(
        classes(".nav-row:is(.on, :hover) :is(.nav-row-sub, .nav-row-age)"),
        ["nav-row-age", "nav-row-sub"],
        ":is() in the SUBJECT is an alternation of subjects and both are \
         decided; the :is() before it is context and is not"
    );
    assert_eq!(
        classes(".insp-chip.off > i"),
        Vec::<String>::new(),
        "an element subject carries no class, so this decides nothing this gate \
         can name — and .off, which it only mentions, stays undecided"
    );
    assert_eq!(
        classes(".a::before, .b:hover, .c[data-x=\".notaclass\"]"),
        ["a", "b", "c"],
        "pseudo-elements, plain pseudo-classes and attribute values are not \
         classes, and a comma is a list of subjects"
    );

    assert_eq!(
        classes(".a > "),
        ["a"],
        "a selector ending in a combinator has no subject after it, so the last \
         complete compound is the subject"
    );
    assert_eq!(
        classes(".a:is(.b"),
        ["a"],
        "an unclosed :is() runs to the end of the selector and stops there \
         rather than off it: the alternation it was going to expand never \
         closed, so it contributes nothing and the compound before it still \
         does"
    );
    assert_eq!(
        crate::selfscan::attributes("class: \"nav-row\"", "class"),
        [(1, "nav-row".to_owned())],
        "an attribute value with no comma after it is the rest of the source, \
         which is what a `class:` as the last thing in a file would give"
    );
}

#[test]
fn the_selector_walk_reads_nested_rules_and_ignores_strings() {
    let css = "@media (min-width: 900px) { .pane { gap: 1rem } }\n\
               .x { content: \"} .not-a-rule {\" }\n\
               @keyframes spin { from { opacity: 0 } }\n\
               .y, .z > .w { color: red }";
    assert_eq!(
        selectors(css),
        [".pane", ".x", "from", ".y, .z > .w"],
        "the at-rule conditions are skipped and their contents are not; the \
         braces inside a string are not rules"
    );
    let mut out = BTreeSet::new();
    for selector in selectors(css) {
        for one in split_top(&selector, ',') {
            compound_classes(&subject_of(&one), &mut out);
        }
    }
    assert_eq!(
        out.into_iter().collect::<Vec<_>>(),
        ["pane", "w", "x", "y"],
        "`from` contributes no class, `.z` is context, and `.not-a-rule` was \
         never a selector"
    );
}

#[test]
fn the_shared_sheet_is_the_front_of_the_sheet_that_ships() {
    assert!(
        crate::css::STYLES.starts_with(crate::css::SHARED),
        "assets/shared.css is no longer the first part of STYLES, so the \
         inheritance gate is measuring a stylesheet the app does not emit first \
         — or does not emit at all"
    );
    assert!(
        crate::css::STYLES.len() > crate::css::SHARED.len(),
        "STYLES is no longer than SHARED, so the assets/features/ sheets have \
         gone missing from it"
    );
}
