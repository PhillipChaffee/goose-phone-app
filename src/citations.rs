use crate::selfscan::Language;
use std::collections::BTreeSet;
use std::path::PathBuf;

const SCANNED: &[(&str, &str)] = &[("src", "rs"), ("assets", "css"), ("docs", "js")];

const ROOTS: &[&str] = &["src/", "assets/", "docs/", "scripts/", "crates/"];

const NOT_SCANNED: &[&str] = &["src/citations.rs"];

const ANOTHER_REPO: &[(&str, &str)] = &[];

const DELIBERATELY_GONE: &[(&str, &str)] = &[];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Citation {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) path: String,
}

fn scanned_files() -> std::io::Result<Vec<(String, String)>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for &(dir, ext) in SCANNED {
        let mut stack = vec![root.join(dir)];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at)? {
                let path = entry?.path();
                if path.is_dir() {
                    if dir != "docs" {
                        stack.push(path);
                    }
                    continue;
                }
                if path.extension().is_none_or(|it| it != ext) {
                    continue;
                }
                let name = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                if NOT_SCANNED.contains(&name.as_str()) {
                    continue;
                }
                out.push((name, std::fs::read_to_string(&path)?));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn comment_lines(source: &str, language: Language) -> Vec<(usize, String)> {
    crate::selfscan::lex(source, language).comments
}

fn close_up_wraps(lines: &[(usize, String)]) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some((at, first)) = lines.get(i) else {
            break;
        };
        let mut text = first.clone();
        while text.trim_end().ends_with('-') {
            let Some((_, next)) = lines.get(i + 1) else {
                break;
            };
            i += 1;
            text.truncate(text.trim_end().len());
            text.push_str(next.trim().trim_start_matches(['/', '!', '*']).trim());
        }
        out.push((*at, text));
        i += 1;
    }
    out
}

fn cited_paths(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let tail: String = chars.get(i..).unwrap_or_default().iter().collect();
        let Some(root) = ROOTS.iter().find(|it| tail.starts_with(**it)) else {
            i += 1;
            continue;
        };
        if chars
            .get(i.wrapping_sub(1))
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
            && i > 0
        {
            i += 1;
            continue;
        }
        let mut end = i;
        while chars
            .get(end)
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
        {
            end += 1;
        }
        let raw: String = chars.get(i..end).unwrap_or_default().iter().collect();
        let path = raw.trim_end_matches(['.', '/', '-']);
        if path.len() > root.len() - 1 {
            out.push(path.to_owned());
        }
        i = end.max(i + 1);
    }
    out
}

fn comments_of(file: &str, source: &str) -> Vec<(usize, String)> {
    let language = match std::path::Path::new(file).extension() {
        Some(ext) if ext.eq_ignore_ascii_case("css") => Language::Css,
        Some(ext) if ext.eq_ignore_ascii_case("js") => Language::JavaScript,
        _ => Language::Rust,
    };
    close_up_wraps(&comment_lines(source, language))
}

pub(crate) fn broken_citations(files: &[(String, String)]) -> Vec<Citation> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for (file, source) in files {
        for (at, text) in comments_of(file, source) {
            for path in cited_paths(&text) {
                if root.join(&path).exists() {
                    continue;
                }
                out.push(Citation {
                    file: file.clone(),
                    line: at,
                    path,
                });
            }
        }
    }
    out
}

fn covers(found: &Citation, file: &str, path: &str) -> bool {
    found.file == file && found.path == path
}

#[test]
fn every_path_a_comment_names_still_resolves() -> std::io::Result<()> {
    let files = scanned_files()?;
    let found = broken_citations(&files);

    assert!(
        files.len() > 50,
        "only {} files were read, which is fewer than this app has screens — \
         the walk found nothing to scan",
        files.len()
    );
    let listed: BTreeSet<(&str, &str)> = ANOTHER_REPO
        .iter()
        .chain(DELIBERATELY_GONE)
        .copied()
        .collect();
    assert_eq!(
        listed.len(),
        ANOTHER_REPO.len() + DELIBERATELY_GONE.len(),
        "the two ledgers name {} citations and {} of them are distinct. A \
         duplicate is a line nobody can delete, because deleting either one \
         leaves the list still naming it and the gate still green.",
        ANOTHER_REPO.len() + DELIBERATELY_GONE.len(),
        listed.len()
    );

    let unlisted: Vec<String> = found
        .iter()
        .filter(|it| !listed.iter().any(|&(file, path)| covers(it, file, path)))
        .map(|it| format!("{}:{} cites {}", it.file, it.line, it.path))
        .collect();
    assert!(
        unlisted.is_empty(),
        "{} comment(s) name a path that is not in this tree: {}. Fix the \
         citation — a reader who follows two dead ones stops following any of \
         them, which is how `src/shell/desktop.rs` stayed in twelve comments \
         for five months after #40 turned it into a directory. If the path is \
         in ANOTHER repository, say which in the same sentence and add it to \
         ANOTHER_REPO; if it names something this tree deliberately no longer \
         has, add it to DELIBERATELY_GONE. Both are read by a reviewer, and \
         neither is the cheap answer to a red build.",
        unlisted.len(),
        unlisted.join("; ")
    );

    let gone: Vec<&(&str, &str)> = listed
        .iter()
        .filter(|&&(file, path)| !found.iter().any(|it| covers(it, file, path)))
        .collect();
    assert!(
        gone.is_empty(),
        "the ledgers name {gone:?}, which the scan no longer finds — the \
         comment has been reworded, moved, or the path now resolves. Delete \
         those lines, so the list goes on being a list of what is really there."
    );
    Ok(())
}

#[test]
fn the_scan_reads_everything_but_its_own_ledger() -> std::io::Result<()> {
    let itself = file!().replace('\\', "/");
    assert_eq!(
        NOT_SCANNED,
        [itself.as_str()],
        "NOT_SCANNED is meant to hold this module and nothing else — it quotes \
         dead paths on purpose, and every other file's citations are the \
         question"
    );

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert!(
        root.join(&itself).exists(),
        "{itself} is exempt from a scan of a tree that no longer holds it"
    );
    assert!(
        !scanned_files()?.iter().any(|(file, _)| *file == itself),
        "{itself} is on NOT_SCANNED and the walk read it anyway"
    );
    Ok(())
}

#[test]
fn a_block_comment_is_read_across_every_line_it_spans() {
    let css = "/* one\n * assets/desktop/50-band.css\n */\n.x { color: red }\n";
    let lines = comment_lines(css, Language::Css);
    assert_eq!(
        lines.len(),
        3,
        "a three-line block is three lines of comment"
    );
    assert_eq!(
        lines.get(1).map(|(at, _)| *at),
        Some(2),
        "the number is the file's, not the comment's"
    );
    assert!(
        comment_lines(".x { color: red }\n", Language::Css).is_empty(),
        "a declaration is not a comment"
    );
}

#[test]
fn a_slash_comment_is_rust_and_javascript_and_not_css() {
    let source = "let x = 1; // docs/audit.js\n";
    assert_eq!(
        comment_lines(source, Language::Rust)
            .first()
            .map(|(_, text)| text.trim().to_owned()),
        Some("docs/audit.js".to_owned()),
        "a trailing comment is comment text"
    );
    assert!(
        comment_lines(source, Language::Css).is_empty(),
        "`//` is not a comment in CSS, and reading it as one would scan a URL"
    );
}

#[test]
fn a_citation_that_wrapped_is_one_citation() {
    let wrapped = vec![
        (10, "/ the case (docs/permission-".to_owned()),
        (11, "/ durability.md section 0)".to_owned()),
    ];
    let joined = close_up_wraps(&wrapped);
    assert_eq!(
        joined.first().map(|(at, _)| *at),
        Some(10),
        "the line reported is the first of the pair"
    );
    assert_eq!(
        joined
            .first()
            .map(|(_, text)| cited_paths(text))
            .unwrap_or_default(),
        vec!["docs/permission-durability.md".to_owned()],
        "the halves close up the way the reader's eye closes them"
    );
}

#[test]
fn a_path_is_taken_without_the_punctuation_around_it() {
    assert_eq!(
        cited_paths("see `src/state.rs:557` and src/nav.rs."),
        vec!["src/state.rs".to_owned(), "src/nav.rs".to_owned()],
        "a line number and a full stop are the sentence's, not the path's"
    );
    assert_eq!(
        cited_paths("every src/views/*.rs is shared"),
        vec!["src/views".to_owned()],
        "a glob resolves to the directory it globs, which is the real claim"
    );
    assert_eq!(
        cited_paths("crates/goose-acp-client/src/lib.rs"),
        vec!["crates/goose-acp-client/src/lib.rs".to_owned()],
        "the inner `src/` is part of the whole and not a second citation"
    );
    assert!(
        cited_paths("no paths here, just prose about assets and docs").is_empty(),
        "a root word without a slash is prose"
    );
}
