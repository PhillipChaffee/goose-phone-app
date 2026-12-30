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

#[test]
fn an_unterminated_block_is_left_alone() {
    let source = "---\nname: deploy\n\n# Deploy\n";
    assert_eq!(strip_frontmatter(source), source);
}

#[test]
fn a_leading_horizontal_rule_survives() {
    let source = "---\n\nA rule, then prose.\n";
    assert_eq!(strip_frontmatter(source), source);
    assert_eq!(strip_frontmatter("----\nstuff\n"), "----\nstuff\n");
}

#[test]
fn crlf_frontmatter_is_recognised() {
    assert_eq!(
        strip_frontmatter("---\r\nname: deploy\r\n---\r\n# Deploy\r\n"),
        "# Deploy\r\n"
    );
}
