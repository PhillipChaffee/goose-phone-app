//! Exercise the public command against isolated Cargo targets.
use std::{fs, path::Path, process::Command};

fn write(root: &Path, name: &str, body: &str) {
    let file = root.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, body).unwrap();
}
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Cargo.toml",
        "[package]\nname='fixture'\nversion='0.1.0'\nedition='2021'\n[workspace]",
    );
    dir
}
fn check(root: &Path, allow: &str, code: i32) -> Vec<String> {
    write(root, "allow", allow);
    let result = Command::new(env!("CARGO_BIN_EXE_test-layout"))
        .arg("--root")
        .arg(root)
        .arg("--allow-file")
        .arg(root.join("allow"))
        .output()
        .unwrap();
    assert_eq!(
        result.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn distinguishes_inline_tests_from_source_strings() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        r##"
        mod plain; mod async_case; mod inline; mod production;
        #[cfg(test)] mod tests;
        const SOURCE:&str=r#"#[test] fn quoted() {}"#;
        // #[test] fn comment() {}
    "##,
    );
    write(root, "src/plain.rs", "#[test] fn plain() {}");
    write(
        root,
        "src/async_case.rs",
        "#[tokio::test(flavor=\"current_thread\")] async fn case() {}",
    );
    write(
        root,
        "src/inline.rs",
        "#[cfg(test)] mod pressing { fn helper(){} }",
    );
    write(root, "src/tests.rs", "#[test] fn external(){} mod sibling;");
    write(root, "src/tests/sibling.rs", "#[test] fn nested(){}");
    write(root, "src/production.rs", "pub fn production() {}");
    let violations = check(root, "", 1);
    assert_eq!(
        violations,
        ["src/async_case.rs", "src/inline.rs", "src/plain.rs"]
    );
    let allow = violations.join("\n");
    assert!(check(root, &allow, 0).is_empty());
    write(root, "src/production.rs", "#[test] fn new_case() {}");
    assert_eq!(check(root, &allow, 1), ["src/production.rs"]);
    write(root, "src/plain.rs", "");
    assert_eq!(
        check(root, &allow, 1),
        ["src/plain.rs", "src/production.rs"]
    );
}

#[test]
fn follows_production_paths_across_configurations_and_examples() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        r#"
        #[cfg(all(test,unix))] #[path="fixtures.rs"] mod support;
        #[cfg(any(test,unix))] mod shared;
        #[cfg(not(test))] mod release;
        mod wrapper { #[path="other.rs"] mod nested; }
        mod helpers;
    "#,
    );
    for file in [
        "src/fixtures.rs",
        "src/shared.rs",
        "src/release.rs",
        "src/wrapper/other.rs",
        "tests/integration.rs",
        "src/orphan.rs",
    ] {
        write(root, file, "#[custom::test] fn case(){}");
    }
    write(
        root,
        "src/helpers.rs",
        "#![cfg(test)] #[test] fn helper(){}",
    );
    write(
        root,
        "examples/demo.rs",
        "#[cfg_attr(test, test)] fn demo(){} fn main(){}",
    );
    assert_eq!(
        check(root, "", 1),
        [
            "examples/demo.rs",
            "src/release.rs",
            "src/shared.rs",
            "src/wrapper/other.rs"
        ]
    );
}

#[test]
fn fails_on_incomplete_graph() {
    let dir = fixture();
    write(dir.path(), "src/lib.rs", "mod missing;");
    check(dir.path(), "", 2);
    write(dir.path(), "src/missing.rs", "fn broken(");
    check(dir.path(), "", 2);
}

#[test]
fn checks_each_possible_production_path() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        r#"
        #[cfg_attr(unix, path="unix.rs")] mod platform;
        #[cfg_attr(not(test), path="shipped.rs")]
        #[cfg_attr(test, path="fixture.rs")] mod selected;
    "#,
    );
    for file in [
        "src/unix.rs",
        "src/platform.rs",
        "src/shipped.rs",
        "src/fixture.rs",
    ] {
        write(root, file, "#[test] fn case(){}");
    }
    assert_eq!(
        check(root, "", 1),
        ["src/platform.rs", "src/shipped.rs", "src/unix.rs"]
    );
}

#[test]
fn follows_nested_conditional_paths() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        r#"#[cfg_attr(unix, cfg_attr(target_os="linux", path="linux.rs"))] mod platform;"#,
    );
    write(root, "src/platform.rs", "");
    write(root, "src/linux.rs", "#[test] fn linux_case() {}");
    assert_eq!(check(root, "", 1), ["src/linux.rs"]);
}

#[test]
fn retains_inline_doctests_after_ordinary_tests_leave() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        r#"//! ```no_run
//! demo();
//! ```
mod plain; mod rust; mod decoys;
#[cfg(test)] mod tests;
"#,
    );
    write(root, "src/tests.rs", "#[test] fn moved(){}");
    write(
        root,
        "src/plain.rs",
        "/// ```\n/// assert!(true);\n/// ```\npub fn demo(){}",
    );
    write(
        root,
        "src/rust.rs",
        r#"#[doc = "~~~rust,should_panic\npanic!();\n~~~"] pub fn demo(){}"#,
    );
    write(
        root,
        "src/decoys.rs",
        r#"//! ```text
//! #[test] fn quoted() {}
//! ```
//! ```sh
//! cargo test
//! ```
/// ```bash
/// echo demo
/// ```
pub fn demo(){}
#[doc = include_str!("example.md")] pub fn external(){}
"#,
    );
    write(root, "src/example.md", "```rust\nassert!(true);\n```");
    assert_eq!(
        check(root, "", 1),
        ["src/lib.rs", "src/plain.rs", "src/rust.rs"]
    );
}

#[test]
fn keeps_markdown_scoped_to_its_item() {
    let dir = fixture();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        r#"/// ```text
/// a literal example
pub fn first() {}
/// ```rust
/// assert!(true);
/// ```
pub fn second() {}
"#,
    );
    assert_eq!(check(root, "", 1), ["src/lib.rs"]);
}
