use super::*;

#[test]
fn frontmatter_goes_and_the_body_stays() {
    let source = "---\nname: deploy\ndescription: Ship it\n---\n\n# Deploy\n\nRun it.";
    assert_eq!(strip_frontmatter(source), "# Deploy\n\nRun it.");
}

#[test]
fn a_document_without_frontmatter_is_untouched() {
    let source = "# Deploy\n\nRun it.";
    assert_eq!(strip_frontmatter(source), source);
}

/// An opening fence that never closes is not frontmatter, and treating it
/// as one would swallow the whole document.
#[test]
fn an_unterminated_block_is_left_alone() {
    let source = "---\nname: deploy\n\n# Deploy\n";
    assert_eq!(strip_frontmatter(source), source);
}

/// The reason the closing fence is required: this is a horizontal rule
/// the author wrote on purpose.
#[test]
fn a_leading_horizontal_rule_survives() {
    let source = "---\n\nA rule, then prose.\n";
    assert_eq!(strip_frontmatter(source), source);
    // Four dashes are a rule too, and not a fence this could open on.
    assert_eq!(strip_frontmatter("----\nstuff\n"), "----\nstuff\n");
}

/// goose reads `SKILL.md` off disk verbatim, so a file written on a
/// machine with CRLF endings arrives with them.
#[test]
fn crlf_frontmatter_is_recognised() {
    assert_eq!(
        strip_frontmatter("---\r\nname: deploy\r\n---\r\n# Deploy\r\n"),
        "# Deploy\r\n"
    );
}
