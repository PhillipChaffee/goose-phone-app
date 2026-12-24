//! Reading a source file for something no compiler can check — without the
//! read answering itself.
//!
//! Several rules in this app are one decision held in two languages: Rust
//! writes an attribute or a class name and a stylesheet is the only thing that
//! reads it, so a rename on either side leaves a control that visibly does
//! nothing and nothing in the compiler says a word. The tests that hold those
//! rules together have to read source for the half the compiler cannot see,
//! and the obvious way to do that is `include_str!` of the file the test is
//! written in.
//!
//! IT DOES NOT WORK, AND IT FAILS OPEN. `include_str!("desktop.rs")` from
//! inside `desktop.rs` includes that file's own `mod tests`, so the needle is
//! supplied by the assertion's own source line and the check is green whether
//! or not the feature it names still exists. Measured on this tree at
//! d716047: with `use_fullscreen`, its call site and the `data-fullscreen`
//! attribute all deleted — the whole feature, nothing left of it but an
//! orphaned doc comment — `cargo test --package goose-mobile` reported
//! `231 passed; 0 failed`, and the two assertions written to catch exactly
//! that deletion were two of the ones that passed.
//!
//! `src/views/code.rs` had the same hole from the other end. Its check counts
//! how many times a screen's name appears in the file and wants two — one for
//! the window's bar, one for the pane's own heading — and the test's own
//! `"Review".to_owned()` was one of the two, so deleting the heading left it
//! green with a count of two.
//!
//! So a scan of a file's own source goes through [`code_of`], which returns
//! the part of that file the tests did not write and asserts that what it
//! returns holds no test code at all. The post-condition is the mechanism: it
//! is what makes the answer come from the shell rather than from the question,
//! and it goes on holding when someone moves a test module, adds a second one,
//! or writes a doc comment that quotes the attribute it is documenting.
//!
//! REJECTED, and worth writing down because it is the stronger check on paper:
//! asserting against RENDERED markup instead of source. There are two ways to
//! get some in this tree and neither answers this question.
//! `docs/gallery-states.json` is real markup dumped out of the running app and
//! `src/views/chrome.rs` reads it — but it is a CAPTURE, and "the shell has
//! stopped rendering this" is precisely the change a capture cannot show: the
//! markup goes on saying what the app said on the day it was driven. The store
//! in the tree is proof of that on its own. Every desktop state in it carries
//! `data-fullscreen` on `.app`, where the JS heuristic used to write it; the
//! render has been writing it on `.shell` since ece4857, one commit after the
//! capture, and nothing has gone red about it because a stale answer is still
//! an answer.
//! Rendering in-process is the other, and it needs a `DesktopContext` —
//! `dioxus::desktop::window()` is `consume_context()`
//! (`dioxus-desktop-0.7.10/src/desktop_context.rs:34`), so `use_fullscreen`
//! panics without a real event loop — and an `AppCtx` with a live storage
//! provider under it. Faking both renders a component that is not the one that
//! ships, which is this same bug one level up.
//!
//! `#[cfg(test)]` at the declaration in `src/main.rs`, so nothing of this is
//! in any binary.

/// The attribute that marks an item as test code.
pub(crate) const TEST_ONLY: &str = "#[cfg(test)]";

/// The code in `source` that no test in `source` wrote: everything outside the
/// `#[cfg(test)]` items, minus the comment lines.
///
/// `file` names the file in the failure messages and is not read. `source` is
/// meant to arrive from an `include_str!` at the CALL SITE rather than from a
/// path composed out of `CARGO_MANIFEST_DIR`, which is the other way this repo
/// reads files in tests (`src/shell/mod.rs`, `src/views/chrome.rs`).
/// `include_str!` resolves at compile time, so a file that is renamed or moved
/// out from under one of these scans fails to BUILD; a path composed at run
/// time fails as "cannot read", one assertion deep, on a machine where the
/// rest of the suite has already gone green.
///
/// NOT A TRUNCATION, and that is #225. This used to cut the file at its FIRST
/// `#[cfg(test)]` and keep everything above, on the reading that the first one
/// is where the test module starts. It is, in 31 of the 36 files under `src/`
/// that have one — and in the other five the first `#[cfg(test)]` is a
/// test-only item near the top. `src/views/mod.rs:8` is
/// `#[cfg(test)] pub(crate) mod press;`, so the truncation kept **7 of 552
/// lines** and threw away `ScrollToBottom`, `Confirm` and the shared row
/// chrome; the `fn ` floor below then fired, and the whole file was unscannable
/// by anything built on this helper. Measured on the pass that produced #222:
/// deriving the desktop's inherited surface through the truncation lost
/// `.scroll-bottom` (which is #209), `.scroll-bottom-slot` and `.modal-body`.
///
/// So the cut REMOVES the test items and keeps the code between and after
/// them, through [`without_items_under`], which is the same line-based walk
/// `src/inherit.rs` already had to write for itself to get past this.
pub(crate) fn code_of(file: &str, source: &str) -> String {
    // Comments go first, and that is not tidiness. This file's callers assert
    // that the shell still renders `"data-fullscreen": if fullscreen()`; the
    // doc comment three lines above that attribute is about the attribute, and
    // one day someone writing prose will quote it. Dropping comment lines is
    // what keeps a scan of the code a scan of the code, and it is the habit
    // `src/shell/mod.rs`'s `no_cfg_reads_the_dx_marker_feature` already has,
    // for the same reason stated there: "comment lines are dropped below so
    // the prose above is free to say it plainly".
    //
    // BEFORE the cut rather than after it, because the cut is line-based: a
    // comment line inside a test module that happens to end in `;` would
    // otherwise be read as the end of the item and let the rest of the module
    // back in.
    let prose_free: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let code = without_items_under(&prose_free, TEST_ONLY);

    // THE CUT'S OWN ASSUMPTION, CHECKED. `without_items_under` matches a whole
    // LINE, so it only ever removes an item written at column 0 — and a
    // `#[cfg(test)]` on a method inside an `impl` block is indented, would be
    // left behind, and would hand this scan test source to answer with. No file
    // under `src/` has one today; this is what says so when one arrives.
    assert!(
        !code.contains(TEST_ONLY),
        "{file}: still carries `{TEST_ONLY}` after the cut, which means it is \
         INDENTED — on a method in an `impl`, or inside another item. The \
         line-based cut cannot see that, so the test code under it is about to \
         be read as shipping code."
    );

    // THE POST-CONDITION, and the whole reason to call this rather than
    // `include_str!` directly.
    //
    // The cut above is one heuristic about where a test item starts and ends.
    // This is the guarantee, and it holds however the file is arranged: a
    // `#[test]` fn written above the code, a second test module, a test module
    // reached by some other attribute, an item whose end the line walk missed.
    // Any of them leaves test source in the region and fails HERE, loudly,
    // instead of quietly going back to a suite that cannot fail.
    assert!(
        !code.contains("#[test]"),
        "{file}: the region this scan reads still contains test code, so an \
         assertion in it can supply its own needle and pass with the feature \
         deleted. That is the bug this function exists to make impossible — \
         see the module comment for the measurement."
    );
    // And a scan that matched nothing at all would pass forever. The floor is
    // `src/shell/mod.rs`'s habit: say out loud that the fixture was found.
    assert!(
        code.contains("fn "),
        "{file}: the code outside the test items holds no function at all — \
         every claim made about it below would be a claim about an empty string"
    );
    code
}

/// `code` with every top-level item annotated `marker` removed.
///
/// LINE-BASED, and `cargo fmt --all -- --check` is what makes that sound: a
/// top-level item starts at column 0 and ends either at a line ending in `;`
/// or at a `}` alone in column 0, and everything in between is indented. So
/// the cut needs no brace matching — which is the version that was tried and
/// is not safe, because `src/shell/desktop/mod.rs`'s own test module contains
/// `'{' => depth += 1` and `'"' => quoted = true`, and a scanner that counts
/// braces and quotes without lexing Rust reads both wrong.
///
/// Stacked attributes come with the item: `src/views/code.rs:5341` is
/// `#[cfg(test)]` followed by a four-line `#[expect(…)]` and then
/// `mod pressing {`, and none of those lines ends an item, so the walk runs on
/// to the module's closing brace.
///
/// Ending EARLY leaves test code behind and [`code_of`]'s post-condition
/// fires. Ending LATE would silently delete real code, which is why
/// `src/inherit.rs`'s `the_scan_agrees_with_the_sheet_about_what_is_the_phones_alone`
/// pins both sides of the phone cut by name.
///
/// Lives here rather than in `src/inherit.rs`, where it was written, because
/// [`code_of`] is the repo's declared way to read a source file for what no
/// compiler can check and this is the cut that makes it work. Two copies of
/// one heuristic is the failure this whole module is about, one level up.
pub(crate) fn without_items_under(code: &str, marker: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut skipping = false;
    for line in code.lines() {
        if skipping {
            let ends_item = line.trim_end().ends_with(';') || line == "}";
            let top_level = !line.starts_with(char::is_whitespace);
            skipping = !(top_level && ends_item);
            continue;
        }
        if line == marker {
            skipping = true;
            continue;
        }
        out.push(line);
    }
    out.join("\n")
}

pub(crate) mod stylesheet;

#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};
use syn::{
    spanned::Spanned as _,
    visit::{self, Visit},
    Attribute, Item, Meta,
};

/// Follow the declarations in a crate or module directory. A test module
/// can point anywhere with #[path], and its children need no test attributes.
pub(crate) fn production_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    modules(root, false)
}

fn modules(root: &Path, desktop: bool) -> io::Result<Vec<PathBuf>> {
    // A file named main.rs or lib.rs next to mod.rs is just a child.
    let roots: &[&str] = if root.join("mod.rs").is_file() {
        &["mod.rs"]
    } else {
        &["main.rs", "lib.rs"]
    };
    let mut pending = roots
        .iter()
        .map(|name| root.join(name))
        .filter(|path| path.is_file())
        .map(|path| (path, root.to_owned()))
        .collect::<Vec<_>>();
    if pending.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no Rust root in {}", root.display()),
        ));
    }
    let mut paths = BTreeSet::new();
    while let Some((path, dir)) = pending.pop() {
        if paths.contains(&path) {
            continue;
        }
        let file = parse(&path, &read_source(&path)?)?;
        if excluded(&file.attrs, desktop) {
            continue;
        }
        paths.insert(path.clone());
        let parent = path.parent().unwrap_or(root);
        children(
            &file.items,
            &dir,
            parent,
            desktop,
            false,
            &mut |path, dir, hidden| {
                if !hidden {
                    pending.push((path, dir));
                }
            },
        );
    }
    Ok(paths.into_iter().collect())
}

fn children(
    items: &[Item],
    dir: &Path,
    attr_dir: &Path,
    desktop: bool,
    hidden: bool,
    emit: &mut impl FnMut(PathBuf, PathBuf, bool),
) {
    for item in items {
        let Item::Mod(module) = item else { continue };
        let hidden = hidden || excluded(&module.attrs, desktop);
        let custom = module.attrs.iter().find_map(|attr| {
            let Meta::NameValue(pair) = &attr.meta else {
                return None;
            };
            let syn::Expr::Lit(value) = &pair.value else {
                return None;
            };
            let syn::Lit::Str(path) = &value.lit else {
                return None;
            };
            pair.path
                .is_ident("path")
                .then(|| attr_dir.join(path.value()))
        });
        let child = dir.join(module.ident.to_string());
        if let Some((_, items)) = &module.content {
            let sub = custom.unwrap_or(child);
            children(items, &sub, &sub, desktop, hidden, emit);
        } else {
            let resolved = if let Some(path) = custom {
                let base = path.parent().unwrap_or(attr_dir).to_owned();
                (path, base)
            } else {
                let flat = child.with_extension("rs");
                let source = if flat.is_file() {
                    flat
                } else {
                    child.join("mod.rs")
                };
                (source, child)
            };
            emit(resolved.0, resolved.1, hidden);
        }
    }
}

/// An on-disk file may be absent from the desktop inventory only when
/// a declaration explicitly excludes it or one of its ancestors. Build the
/// exemption set from disk, independently of the reachable-file walk.
pub(crate) fn desktop_exclusions(files: &[PathBuf]) -> io::Result<BTreeSet<PathBuf>> {
    let mut excluded_files = BTreeSet::new();
    let mut parents = BTreeMap::<PathBuf, Vec<PathBuf>>::new();
    for path in files {
        let source = read_source(path)?;
        let file = parse(path, &source)?;
        if excluded(&file.attrs, true) {
            excluded_files.insert(path.clone());
        }
        let parent = path.parent().unwrap_or(path);
        let dir = match path.file_stem().and_then(|name| name.to_str()) {
            Some("main" | "lib" | "mod") => parent.to_owned(),
            _ => path.with_extension(""),
        };
        children(
            &file.items,
            &dir,
            parent,
            true,
            false,
            &mut |child, _, hidden| {
                let incoming = parents.entry(child).or_default();
                if !hidden {
                    incoming.push(path.clone());
                }
            },
        );
    }
    // An alias behind cfg(test) cannot exempt the module's other paths.
    // Propagate exclusion only when all ungated parents are excluded too.
    loop {
        let before = excluded_files.len();
        for (child, incoming) in &parents {
            if incoming
                .iter()
                .all(|parent| excluded_files.contains(parent))
            {
                excluded_files.insert(child.clone());
            }
        }
        if excluded_files.len() == before {
            break;
        }
    }
    Ok(excluded_files)
}

// Treat unknown targets and features as possible. Only skip a branch if
// its cfg cannot hold in the production build(s) under consideration.
fn impossible(meta: &Meta, desktop: bool) -> bool {
    if meta.path().is_ident("test") {
        return true;
    }
    if let Meta::NameValue(pair) = meta {
        if let syn::Expr::Lit(value) = &pair.value {
            if let syn::Lit::Str(os) = &value.lit {
                return desktop
                    && pair.path.is_ident("target_os")
                    && matches!(os.value().as_str(), "ios" | "android");
            }
        }
    }
    let Meta::List(list) = meta else { return false };
    let Ok(args) =
        list.parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated)
    else {
        return false;
    };
    (list.path.is_ident("all") && args.iter().any(|arg| impossible(arg, desktop)))
        || (list.path.is_ident("any") && args.iter().all(|arg| impossible(arg, desktop)))
}

fn excluded(attrs: &[Attribute], desktop: bool) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test")
            || (attr.path().is_ident("cfg")
                && attr
                    .parse_args::<Meta>()
                    .is_ok_and(|meta| impossible(&meta, desktop)))
    })
}

fn parse(path: &Path, source: &str) -> io::Result<syn::File> {
    syn::parse_file(source).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {error}", path.display()),
        )
    })
}

struct Mask {
    unsupported: Option<usize>,
    bytes: Vec<u8>,
    desktop: bool,
}

impl Mask {
    fn blank(&mut self, span: proc_macro2::Span) {
        for byte in &mut self.bytes[span.byte_range()] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
}

impl<'ast> Visit<'ast> for Mask {
    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        let attrs = match stmt {
            syn::Stmt::Local(local) => &local.attrs,
            syn::Stmt::Macro(stmt) => &stmt.attrs,
            syn::Stmt::Expr(syn::Expr::Block(block), _) => &block.attrs,
            _ => return visit::visit_stmt(self, stmt),
        };
        if excluded(attrs, self.desktop) {
            self.blank(stmt.span());
        } else {
            visit::visit_stmt(self, stmt);
        }
    }

    // An excluded attribute left on any unsupported syntax must never
    // quietly let that syntax supply a class, heading, or sentence.
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if excluded(std::slice::from_ref(attr), self.desktop) {
            self.unsupported = Some(attr.span().start().line);
        }
    }

    fn visit_item(&mut self, item: &'ast Item) {
        let attrs = match item {
            Item::Const(i) => &i.attrs,
            Item::Enum(i) => &i.attrs,
            Item::ExternCrate(i) => &i.attrs,
            Item::Fn(i) => &i.attrs,
            Item::ForeignMod(i) => &i.attrs,
            Item::Impl(i) => &i.attrs,
            Item::Macro(i) => &i.attrs,
            Item::Mod(i) => &i.attrs,
            Item::Static(i) => &i.attrs,
            Item::Struct(i) => &i.attrs,
            Item::Trait(i) => &i.attrs,
            Item::TraitAlias(i) => &i.attrs,
            Item::Type(i) => &i.attrs,
            Item::Union(i) => &i.attrs,
            Item::Use(i) => &i.attrs,
            _ => return,
        };
        if excluded(attrs, self.desktop) {
            self.blank(item.span());
        } else {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if excluded(&item.attrs, self.desktop) {
            self.blank(item.span());
        } else {
            visit::visit_impl_item_fn(self, item);
        }
    }
}

/// Retain original byte and line offsets, including after multiline tests.
pub(crate) fn production_source(path: &Path) -> io::Result<String> {
    masked(path, false)
}

fn read_source(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|err| io::Error::new(err.kind(), format!("{}: {err}", path.display())))
}

fn masked(path: &Path, desktop: bool) -> io::Result<String> {
    mask_source(path, read_source(path)?, desktop)
}

pub(crate) fn mask_source(path: &Path, source: String, desktop: bool) -> io::Result<String> {
    let file = parse(path, &source)?;
    let mut mask = Mask {
        unsupported: None,
        bytes: source.into_bytes(),
        desktop,
    };
    if excluded(&file.attrs, desktop) {
        mask.blank(file.span());
    } else {
        mask.visit_file(&file);
    }
    if let Some(line) = mask.unsupported {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}:{line}: unmasked conditional syntax", path.display()),
        ));
    }
    String::from_utf8(mask.bytes).map_err(io::Error::other)
}

pub(crate) fn desktop_sources(root: &Path) -> io::Result<BTreeMap<String, String>> {
    modules(root, true)?
        .into_iter()
        .map(|path| {
            let name = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            Ok((name, masked(&path, true)?))
        })
        .collect()
}

/// All desktop scans in this binary inspect the same immutable source tree.
pub(crate) fn desktop() -> &'static BTreeMap<String, String> {
    static SOURCES: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
    SOURCES.get_or_init(|| {
        let sources = desktop_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        assert!(sources.is_ok(), "cannot read desktop sources: {sources:?}");
        sources.unwrap_or_default()
    })
}

/// Visit sibling tokens together so a comma in a nested call or quoted text
/// cannot terminate an attribute on its parent element.
fn groups(stream: proc_macro2::TokenStream, inspect: &mut impl FnMut(&[proc_macro2::TokenTree])) {
    let tokens = stream.into_iter().collect::<Vec<_>>();
    inspect(&tokens);
    for token in tokens {
        if let proc_macro2::TokenTree::Group(group) = token {
            groups(group.stream(), inspect);
        }
    }
}

fn punctuation(token: &proc_macro2::TokenTree, ch: char) -> bool {
    matches!(token, proc_macro2::TokenTree::Punct(p) if p.as_char() == ch)
}

fn literal(token: &proc_macro2::TokenTree) -> Option<String> {
    let proc_macro2::TokenTree::Literal(value) = token else {
        return None;
    };
    syn::parse_str::<syn::LitStr>(&value.to_string())
        .ok()
        .map(|s| s.value())
}

pub(crate) fn attributes(source: &str, key: &str) -> Vec<(usize, String)> {
    let stream = source.parse::<proc_macro2::TokenStream>();
    assert!(stream.is_ok(), "invalid Rust tokens");
    let mut out = Vec::new();
    groups(stream.unwrap_or_default(), &mut |tokens| {
        for (i, pair) in tokens.windows(2).enumerate() {
            if !punctuation(&pair[1], ':') || pair[0].to_string() != key {
                continue;
            }
            let value = tokens[i + 2..]
                .iter()
                .take_while(|t| !punctuation(t, ','))
                .cloned()
                .collect();
            groups(value, &mut |parts| {
                out.extend(
                    parts.iter().filter_map(|part| {
                        literal(part).map(|text| (part.span().start().line, text))
                    }),
                );
            });
        }
    });
    out
}

pub(crate) fn classes<'a>(
    sources: impl Iterator<Item = (&'a String, &'a String)>,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (file, source) in sources {
        for (line, value) in attributes(source, "class") {
            for name in value.split_whitespace().filter(|s| !s.contains(['{', '}'])) {
                out.entry(name.to_owned())
                    .or_insert_with(|| format!("src/{file}:{line}"));
            }
        }
    }
    out
}

pub(crate) struct Function {
    pub(crate) line: usize,
    pub(crate) tokens: String,
}

/// Keep each pane's heading and crumb tied to the function defining it.
/// Only real tokens survive here, even if a comment quotes an entire node.
pub(crate) fn functions(path: &Path, source: &str) -> io::Result<BTreeMap<String, Function>> {
    let file = parse(path, source)?;
    let mut out = BTreeMap::new();
    let mut items = file.items;
    while let Some(item) = items.pop() {
        if let Item::Mod(module) = item {
            if let Some((_, nested)) = module.content {
                items.extend(nested);
            }
        } else if let Item::Fn(function) = item {
            let body = &source[function.block.span().byte_range()];
            let tokens = body
                .parse::<proc_macro2::TokenStream>()
                .map_err(|e| io::Error::other(e.to_string()))?;
            out.insert(
                function.sig.ident.to_string(),
                Function {
                    line: function.sig.ident.span().start().line,
                    tokens: tokens.to_string(),
                },
            );
        }
    }
    Ok(out)
}

/// Whether the character before `at` can be part of an identifier, which is how
/// the `r` of `mirror` is told from the `r` of `r"…"`.
fn preceded_by_word_char(chars: &[char], at: usize) -> bool {
    at > 0
        && chars
            .get(at - 1)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
}

/// From `open` to the closing quote: the text, and the index just past it.
fn quoted_string(chars: &[char], open: usize) -> (String, usize) {
    let mut text = String::new();
    let mut i = open;
    while let Some(&c) = chars.get(i) {
        if c == '\\' {
            text.push(c);
            if let Some(&escaped) = chars.get(i + 1) {
                text.push(escaped);
            }
            i += 2;
            continue;
        }
        if c == chars[open - 1] {
            return (text, i + 1);
        }
        text.push(c);
        i += 1;
    }
    (text, chars.len())
}

/// The same for `r##"…"##`, which has no escapes at all: the close is a quote
/// followed by exactly `hashes` hashes.
fn raw_string(chars: &[char], open: usize, hashes: usize) -> (String, usize) {
    let mut text = String::new();
    let mut i = open;
    while let Some(&c) = chars.get(i) {
        if c == '"' && (0..hashes).all(|n| chars.get(i + 1 + n) == Some(&'#')) {
            return (text, i + 1 + hashes);
        }
        text.push(c);
        i += 1;
    }
    (text, chars.len())
}

/// Past the `'` at `at`, whichever of the two things it starts.
///
/// `'a` is a lifetime and one character long; `'x'`, `'\n'` and `'\''` are char
/// literals and have to be stepped over whole, because the quote inside `'"'`
/// would otherwise open a string that runs to the next one.
fn past_char_or_lifetime(chars: &[char], at: usize) -> usize {
    if chars.get(at + 1) == Some(&'\\') {
        let mut i = at + 2;
        while chars.get(i).is_some_and(|c| *c != '\'') {
            i += 1;
        }
        return i + 1;
    }
    if chars.get(at + 2) == Some(&'\'') {
        return at + 3;
    }
    at + 1
}

#[derive(Default)]
pub(crate) struct Lexed {
    pub(crate) comments: Vec<(usize, String)>,
    strings: Vec<(usize, String)>,
}

pub(crate) fn literals(source: &str) -> Vec<(usize, String)> {
    lex(source, Language::Rust).strings
}

fn block_end(chars: &[char], mut at: usize, nested: bool) -> usize {
    let mut depth = 1;
    while at < chars.len() {
        match (chars.get(at), chars.get(at + 1)) {
            (Some('/'), Some('*')) if nested => {
                depth += 1;
                at += 2;
            }
            (Some('*'), Some('/')) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                at += 2;
            }
            _ => at += 1,
        }
    }
    at
}

fn string(chars: &[char], i: usize) -> Option<(String, usize)> {
    if chars[i] == '"' {
        return Some(quoted_string(chars, i + 1));
    }
    if chars[i] != 'r' || preceded_by_word_char(chars, i) {
        return None;
    }
    let hashes = chars[i + 1..].iter().take_while(|c| **c == '#').count();
    let quote = i + 1 + hashes;
    (chars.get(quote) == Some(&'"')).then(|| raw_string(chars, quote + 1, hashes))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Language {
    Rust,
    JavaScript,
    Css,
}

/// Track quoted delimiters and comment text in the same pass. Literal
/// offsets are bytes, citation positions are one-based source lines.
pub(crate) fn lex(source: &str, language: Language) -> Lexed {
    let slashes = language != Language::Css;
    let rust = language == Language::Rust;
    let chars: Vec<_> = source.chars().collect();
    let mut result = Lexed::default();
    let (mut i, mut byte, mut line) = (0, 0, 1);
    while let Some(&c) = chars.get(i) {
        let start = i;
        let next = chars.get(i + 1);
        if c == '/' && (next == Some(&'*') || (slashes && next == Some(&'/'))) {
            let block = next == Some(&'*');
            let text = i + 2;
            let end = if block {
                block_end(&chars, text, rust)
            } else {
                text + chars[text..].iter().take_while(|c| **c != '\n').count()
            };
            for (n, part) in chars[text..end].split(|c| *c == '\n').enumerate() {
                if !part.is_empty() {
                    result.comments.push((line + n, part.iter().collect()));
                }
            }
            i = if block { end + 2 } else { end };
        } else if !rust && (c == '\'' || (c == '`' && language == Language::JavaScript)) {
            i = quoted_string(&chars, i + 1).1;
        } else if c == '\'' {
            i = past_char_or_lifetime(&chars, i);
        } else if let Some((value, end)) = string(&chars, i) {
            result.strings.push((byte, value));
            i = end;
        } else {
            i += 1;
        }
        for ch in &chars[start..i.min(chars.len())] {
            byte += ch.len_utf8();
            line += usize::from(*ch == '\n');
        }
    }
    result
}
