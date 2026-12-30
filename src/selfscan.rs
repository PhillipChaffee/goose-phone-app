pub(crate) const TEST_ONLY: &str = "#[cfg(test)]";

pub(crate) fn code_of(file: &str, source: &str) -> String {
    let prose_free: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let code = without_items_under(&prose_free, TEST_ONLY);

    assert!(
        !code.contains(TEST_ONLY),
        "{file}: still carries `{TEST_ONLY}` after the cut, which means it is \
         INDENTED — on a method in an `impl`, or inside another item. The \
         line-based cut cannot see that, so the test code under it is about to \
         be read as shipping code."
    );

    assert!(
        !code.contains("#[test]"),
        "{file}: the region this scan reads still contains test code, so an \
         assertion in it can supply its own needle and pass with the feature \
         deleted. That is the bug this function exists to make impossible — \
         see the module comment for the measurement."
    );
    assert!(
        code.contains("fn "),
        "{file}: the code outside the test items holds no function at all — \
         every claim made about it below would be a claim about an empty string"
    );
    code
}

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

pub(crate) fn production_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    modules(root, false)
}

fn modules(root: &Path, host_only: bool) -> io::Result<Vec<PathBuf>> {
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
        if excluded(&file.attrs, host_only) {
            continue;
        }
        paths.insert(path.clone());
        let parent = path.parent().unwrap_or(root);
        children(
            &file.items,
            &dir,
            parent,
            host_only,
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
    host_only: bool,
    hidden: bool,
    emit: &mut impl FnMut(PathBuf, PathBuf, bool),
) {
    for item in items {
        let Item::Mod(module) = item else { continue };
        let hidden = hidden || excluded(&module.attrs, host_only);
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
            children(items, &sub, &sub, host_only, hidden, emit);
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

pub(crate) fn production_exclusions(files: &[PathBuf]) -> io::Result<BTreeSet<PathBuf>> {
    let mut excluded_files = BTreeSet::new();
    let mut parents = BTreeMap::<PathBuf, Vec<PathBuf>>::new();
    for path in files {
        let source = read_source(path)?;
        let file = parse(path, &source)?;
        if excluded(&file.attrs, false) {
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
            false,
            false,
            &mut |child, _, hidden| {
                let incoming = parents.entry(child).or_default();
                if !hidden {
                    incoming.push(path.clone());
                }
            },
        );
    }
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

fn impossible(meta: &Meta, host_only: bool) -> bool {
    if meta.path().is_ident("test") {
        return true;
    }
    if let Meta::NameValue(pair) = meta {
        if let syn::Expr::Lit(value) = &pair.value {
            if let syn::Lit::Str(os) = &value.lit {
                return host_only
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
    (list.path.is_ident("all") && args.iter().any(|arg| impossible(arg, host_only)))
        || (list.path.is_ident("any") && args.iter().all(|arg| impossible(arg, host_only)))
}

fn excluded(attrs: &[Attribute], host_only: bool) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test")
            || (attr.path().is_ident("cfg")
                && attr
                    .parse_args::<Meta>()
                    .is_ok_and(|meta| impossible(&meta, host_only)))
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
    host_only: bool,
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
        if excluded(attrs, self.host_only) {
            self.blank(stmt.span());
        } else {
            visit::visit_stmt(self, stmt);
        }
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if excluded(std::slice::from_ref(attr), self.host_only) {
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
        if excluded(attrs, self.host_only) {
            self.blank(item.span());
        } else {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if excluded(&item.attrs, self.host_only) {
            self.blank(item.span());
        } else {
            visit::visit_impl_item_fn(self, item);
        }
    }
}

pub(crate) fn production_source(path: &Path) -> io::Result<String> {
    masked(path, false)
}

fn read_source(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|err| io::Error::new(err.kind(), format!("{}: {err}", path.display())))
}

fn masked(path: &Path, host_only: bool) -> io::Result<String> {
    mask_source(path, read_source(path)?, host_only)
}

pub(crate) fn mask_source(path: &Path, source: String, host_only: bool) -> io::Result<String> {
    let file = parse(path, &source)?;
    let mut mask = Mask {
        unsupported: None,
        bytes: source.into_bytes(),
        host_only,
    };
    if excluded(&file.attrs, host_only) {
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

pub(crate) fn writer_sources(root: &Path) -> io::Result<BTreeMap<String, String>> {
    modules(root, false)?
        .into_iter()
        .map(|path| {
            let name = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            Ok((name, masked(&path, false)?))
        })
        .collect()
}

pub(crate) fn writer_sources_cached() -> &'static BTreeMap<String, String> {
    static SOURCES: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
    SOURCES.get_or_init(|| {
        let sources = writer_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        assert!(
            sources.is_ok(),
            "cannot read production sources: {sources:?}"
        );
        sources.unwrap_or_default()
    })
}

pub(crate) fn groups(
    stream: proc_macro2::TokenStream,
    inspect: &mut impl FnMut(&[proc_macro2::TokenTree]),
) {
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

pub(crate) fn literal(token: &proc_macro2::TokenTree) -> Option<String> {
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

fn preceded_by_word_char(chars: &[char], at: usize) -> bool {
    at > 0
        && chars
            .get(at - 1)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
}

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
