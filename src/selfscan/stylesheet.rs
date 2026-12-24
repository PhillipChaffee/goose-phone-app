//! CSS selectors and Rust class writers must be inspected independently.

use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

/// Every class on the SUBJECT of every rule in one sheet.
pub(crate) fn subjects_of(css: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for selector in selectors(css) {
        for one in split_top(&selector, ',') {
            compound_classes(&subject_of(&one), &mut out);
        }
    }
    out
}

/// Every selector list in `css` that introduces a declaration block.
///
/// At-rules are skipped by their `@` and walked INTO, so a rule inside
/// `@media (min-width: 1200px)` is read like any other — a responsive
/// override is still somebody having decided.
fn selectors(css: &str) -> Vec<String> {
    let stripped = crate::css::without_comments(css);
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut quote: Option<char> = None;
    for c in stripped.chars() {
        if let Some(q) = quote {
            buf.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                buf.push(c);
            }
            '{' => {
                let selector = std::mem::take(&mut buf).trim().to_owned();
                if !selector.is_empty() && !selector.starts_with('@') {
                    out.push(selector);
                }
            }
            '}' => buf.clear(),
            _ => buf.push(c),
        }
    }
    out
}

/// `s` split on every `sep` that sits outside parens, brackets and quotes.
fn split_top(s: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut depth = 0_i32;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        if let Some(q) = quote {
            buf.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        if c == sep && depth == 0 {
            parts.push(std::mem::take(&mut buf));
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        buf.push(c);
    }
    parts.push(buf);
    parts
        .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect()
}

/// The last compound of one comma-free selector — the element its declarations
/// land on.
///
/// Splits on descendant, `>`, `+` and `~` alike: all four say "the thing on the
/// right is the subject and the thing on the left is where it has to be".
fn subject_of(selector: &str) -> String {
    let mut last = String::new();
    let mut buf = String::new();
    let mut depth = 0_i32;
    let mut quote: Option<char> = None;
    for c in selector.chars() {
        if let Some(q) = quote {
            buf.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        if depth == 0 && (c.is_whitespace() || c == '>' || c == '+' || c == '~') {
            if !buf.is_empty() {
                last = std::mem::take(&mut buf);
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        buf.push(c);
    }
    if buf.is_empty() {
        last
    } else {
        buf
    }
}

/// The classes an element matching `compound` has to carry.
///
/// `:is(…)` and `:where(…)` expand, because those ARE the subject, written as
/// an alternation. `:not(…)` and `:has(…)` do not, because a guard is not a
/// subject. Attribute selectors are skipped
/// whole so a `[data-x=".y"]` cannot be read as a class.
fn compound_classes(compound: &str, out: &mut BTreeSet<String>) {
    let chars: Vec<char> = compound.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        match chars.get(at) {
            Some('.') => {
                let start = at + 1;
                let mut end = start;
                while chars
                    .get(end)
                    .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                {
                    end += 1;
                }
                if end > start {
                    out.insert(chars.get(start..end).unwrap_or_default().iter().collect());
                }
                at = end.max(start);
            }
            Some('[') => at = past_group(&chars, at, '[', ']'),
            Some(':') => at = past_pseudo(&chars, at, out),
            _ => at += 1,
        }
    }
}

/// Past the pseudo-class or pseudo-element beginning at `at`, having expanded
/// it if it is a subject alternation.
fn past_pseudo(chars: &[char], at: usize, out: &mut BTreeSet<String>) -> usize {
    let mut end = at + 1;
    if chars.get(end) == Some(&':') {
        end += 1;
    }
    let start = end;
    while chars
        .get(end)
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == '-')
    {
        end += 1;
    }
    if chars.get(end) != Some(&'(') {
        return end.max(at + 1);
    }
    let name: String = chars
        .get(start..end)
        .unwrap_or_default()
        .iter()
        .collect::<String>()
        .to_ascii_lowercase();
    let close = past_group(chars, end, '(', ')');
    if matches!(name.as_str(), "is" | "where") {
        let inner: String = chars
            .get(end + 1..close.saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .collect();
        for alternative in split_top(&inner, ',') {
            compound_classes(&subject_of(&alternative), out);
        }
    }
    close
}

/// The index just past the `close` that matches the `open` at `at`.
fn past_group(chars: &[char], at: usize, open: char, close: char) -> usize {
    let mut depth = 0_i32;
    let mut end = at;
    while let Some(&c) = chars.get(end) {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return end + 1;
            }
        }
        end += 1;
    }
    chars.len()
}

/// Inspect attribute keys independently of the class-value extractor.
/// Literal text and comments cannot supply the identifier and punctuation.
fn writes_class(stream: proc_macro2::TokenStream) -> bool {
    use proc_macro2::TokenTree;
    let mut tokens = stream.into_iter().peekable();
    while let Some(token) = tokens.next() {
        match token {
            TokenTree::Group(group) if writes_class(group.stream()) => return true,
            TokenTree::Ident(key) if key == "class" => {
                let Some(TokenTree::Punct(colon)) = tokens
                    .next_if(|token| matches!(token, TokenTree::Punct(p) if p.as_char() == ':'))
                else {
                    continue;
                };
                // Joint punctuation also occurs in class:*name. Only a
                // second colon makes this a path instead of an attribute.
                let is_path = colon.spacing() == proc_macro2::Spacing::Joint
                    && matches!(tokens.peek(), Some(TokenTree::Punct(p)) if p.as_char() == ':');
                if !is_path {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Independently inventory the files on disk. Even if discovery drops a
/// single production writer, its source still requires an explanation.
pub(crate) fn missing_writers(
    root: &std::path::Path,
    sources: &BTreeMap<String, String>,
) -> std::io::Result<BTreeSet<String>> {
    let mut dirs = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    let excluded = crate::selfscan::production_exclusions(&files)?;
    let mut missing = BTreeSet::new();
    for path in files {
        let name = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if sources.contains_key(&name) || excluded.contains(&path) {
            continue;
        }
        let source = crate::selfscan::mask_source(&path, std::fs::read_to_string(&path)?, false)?;
        let tokens = source
            .parse()
            .map_err(|e: proc_macro2::LexError| std::io::Error::other(e.to_string()))?;
        if writes_class(tokens) {
            missing.insert(name);
        }
    }
    Ok(missing)
}
