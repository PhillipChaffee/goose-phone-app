//! Compare production files containing inline tests with the migration ledger.
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
use syn::{
    ext::IdentExt,
    punctuated::Punctuated,
    visit::{self, Visit},
    Attribute, Meta, Token,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Evaluate only the test flag. Platform and feature branches must stay visible
// even when the checker runs on a different host.
fn possible(meta: &Meta, test: bool, want: bool) -> bool {
    if meta.path().is_ident("test") {
        return test == want;
    }
    if let Meta::List(list) = meta {
        if let Ok(args) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) {
            if list.path.is_ident("not") && args.len() == 1 {
                return possible(&args[0], test, !want);
            }
            if list.path.is_ident("all") || list.path.is_ident("any") {
                return if list.path.is_ident("all") == want {
                    args.iter().all(|arg| possible(arg, test, want))
                } else {
                    args.iter().any(|arg| possible(arg, test, want))
                };
            }
        }
    }
    true
}

fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && attr
                .parse_args::<Meta>()
                .is_ok_and(|cfg| !possible(&cfg, false, true))
    })
}

fn test_attribute(meta: &Meta) -> bool {
    if meta
        .path()
        .segments
        .last()
        .is_some_and(|segment| segment.ident == "test")
    {
        return true;
    }
    if let Meta::List(list) = meta {
        if list.path.is_ident("cfg_attr") {
            if let Ok(args) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            {
                return args.first().is_some_and(|cfg| possible(cfg, true, true))
                    && args.iter().skip(1).any(test_attribute);
            }
        }
    }
    false
}

fn has_doctest(docs: &str) -> bool {
    use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
    Parser::new(docs).any(|event| match event {
        Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) => true,
        Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
            let mut tags = info.split([',', ' ', '\t']).filter(|tag| !tag.is_empty());
            tags.all(|tag| {
                matches!(
                    tag,
                    "rust"
                        | "no_run"
                        | "ignore"
                        | "should_panic"
                        | "compile_fail"
                        | "test_harness"
                        | "standalone_crate"
                        | "edition2015"
                        | "edition2018"
                        | "edition2021"
                        | "edition2024"
                ) || tag.starts_with("ignore-")
                    || (tag.len() == 5
                        && tag.starts_with('E')
                        && tag[1..].bytes().all(|b| b.is_ascii_digit()))
            })
        }
        _ => false,
    })
}

// Ordinary children of foo.rs live under foo/, while #[path] is relative
// to the containing file. Inline modules shift both lookup directories.
struct Module {
    file: PathBuf,
    children: PathBuf,
}

struct Scan {
    children: PathBuf,
    explicit: PathBuf,
    pending: Vec<Module>,
    mixed: bool,
    docs: String,
    error: Option<String>,
}

impl<'ast> Visit<'ast> for Scan {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.finish_docs();
        visit::visit_item(self, item);
    }

    fn visit_ident(&mut self, _: &'ast syn::Ident) {
        // Also separate associated items, variants and named fields.
        self.finish_docs();
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        // Literal doc comments live here. include_str! documentation is
        // already maintained in a dedicated file.
        if attr.path().is_ident("doc") {
            if let Meta::NameValue(value) = &attr.meta {
                if let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(lit),
                    ..
                }) = &value.value
                {
                    let line = lit.value();
                    self.docs.push_str(line.strip_prefix(' ').unwrap_or(&line));
                    self.docs.push('\n');
                }
            }
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.mixed |= item.attrs.iter().any(|attr| test_attribute(&attr.meta));
        visit::visit_item_fn(self, item);
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if test_only(&item.attrs) {
            self.mixed |= item.content.is_some();
            return;
        }
        let mut default_path = true;
        for attr in &item.attrs {
            if item.content.is_none() {
                self.visit_attribute(attr);
            }
            default_path &= self.use_default_path(item, &attr.meta);
        }
        if default_path {
            self.module(item, None)
        }
    }
}

impl Scan {
    fn finish_docs(&mut self) {
        if !self.docs.is_empty() {
            self.mixed |= has_doctest(&self.docs);
            self.docs.clear();
        }
    }

    // Visit all possible overrides, even if another attribute rules out
    // the default path. Nested cfg_attr predicates combine by conjunction.
    fn use_default_path(&mut self, item: &syn::ItemMod, meta: &Meta) -> bool {
        if meta.path().is_ident("path") {
            self.explicit_path(item, meta);
            return false;
        }
        if let Meta::List(list) = meta {
            if list.path.is_ident("cfg_attr") {
                let Ok(args) =
                    list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                else {
                    self.error = Some(format!("invalid cfg_attr for {}", item.ident));
                    return false;
                };
                if let Some(cfg) = args.first() {
                    if possible(cfg, false, true) {
                        let mut default_path = true;
                        for nested in args.iter().skip(1) {
                            default_path &= self.use_default_path(item, nested);
                        }
                        return default_path || possible(cfg, false, false);
                    }
                }
            }
        }
        true
    }

    fn explicit_path(&mut self, item: &syn::ItemMod, meta: &Meta) {
        if let Meta::NameValue(value) = meta {
            if let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(lit),
                ..
            }) = &value.value
            {
                self.module(item, Some(self.explicit.join(lit.value())));
                return;
            }
        }
        self.error = Some(format!("invalid path for {}", item.ident));
    }

    fn module(&mut self, item: &syn::ItemMod, path: Option<PathBuf>) {
        let name = item.ident.unraw().to_string();
        let children = self.children.join(&name);
        if item.content.is_some() {
            let dir = path.unwrap_or(children);
            let outer = std::mem::replace(&mut self.children, dir.clone());
            let explicit = std::mem::replace(&mut self.explicit, dir);
            visit::visit_item_mod(self, item);
            self.children = outer;
            self.explicit = explicit;
        } else if let Some(file) = path {
            self.pending.push(Module {
                children: file.parent().unwrap().to_owned(),
                file,
            });
        } else {
            let flat = children.with_extension("rs");
            let nested = children.join("mod.rs");
            let file = match (flat.is_file(), nested.is_file()) {
                (true, false) => flat,
                (false, true) => nested,
                _ => {
                    self.error = Some(format!("missing or ambiguous module {name}"));
                    return;
                }
            };
            self.pending.push(Module { file, children });
        }
    }
}

fn targets(root: &Path) -> Result<Vec<Module>> {
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let mut modules = Vec::new();
    for package in metadata["packages"].as_array().ok_or("missing packages")? {
        for target in package["targets"].as_array().ok_or("missing targets")? {
            if matches!(target["kind"][0].as_str(), Some("test" | "bench")) {
                continue;
            }
            let file = PathBuf::from(target["src_path"].as_str().ok_or("missing target path")?);
            modules.push(Module {
                children: file.parent().unwrap().to_owned(),
                file,
            });
        }
    }
    if modules.is_empty() {
        return Err("no production targets".into());
    }
    Ok(modules)
}

fn inventory(root: &Path) -> Result<BTreeSet<String>> {
    let mut pending = targets(root)?;
    let mut seen = BTreeSet::new();
    let mut mixed = BTreeSet::new();
    while let Some(module) = pending.pop() {
        let file = module
            .file
            .canonicalize()
            .map_err(|err| format!("{}: {err}", module.file.display()))?;
        let relative = file.strip_prefix(root)?.to_str().ok_or("non-UTF8 path")?;
        if !seen.insert((
            file.clone(),
            module
                .children
                .canonicalize()
                .unwrap_or_else(|_| module.children.clone()),
        )) {
            continue;
        }
        let syntax = syn::parse_file(&fs::read_to_string(&file)?)
            .map_err(|err| format!("{relative}: {err}"))?;
        if test_only(&syntax.attrs) {
            continue;
        }
        let mut scan = Scan {
            children: module.children,
            explicit: module.file.parent().unwrap().to_owned(),
            pending: vec![],
            mixed: false,
            docs: String::new(),
            error: None,
        };
        scan.visit_file(&syntax);
        if let Some(error) = scan.error {
            return Err(format!("{relative}: {error}").into());
        }
        scan.finish_docs();
        if scan.mixed {
            mixed.insert(relative.replace(std::path::MAIN_SEPARATOR, "/"));
        }
        pending.extend(scan.pending);
    }
    Ok(mixed)
}

fn run() -> Result<ExitCode> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 || args[0] != "--root" || args[2] != "--allow-file" {
        return Err(
            "usage: test-layout --root . --allow-file docs/refactor/mixed-files.txt".into(),
        );
    }
    let mixed = inventory(&fs::canonicalize(&args[1])?)?;
    let ledger = fs::read_to_string(&args[3])?;
    let allowed = ledger.lines().map(String::from).collect::<BTreeSet<_>>();
    if !ledger.lines().eq(allowed.iter().map(String::as_str)) {
        return Err("allow-file must be sorted and unique".into());
    }
    for file in mixed.symmetric_difference(&allowed) {
        let reason = if mixed.contains(file) {
            "new inline tests"
        } else {
            "stale allowance"
        };
        eprintln!("{reason}: {file}");
        println!("{file}");
    }
    Ok(if mixed == allowed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|err| {
        eprintln!("test-layout: {err}");
        ExitCode::from(2)
    })
}
