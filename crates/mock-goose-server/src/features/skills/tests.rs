use std::sync::{Arc, Mutex};

use tokio::sync::mpsc;

use super::*;
use crate::rpc::response_frame;
use crate::state::State;

const PILOT: &str = "/Users/me/work/pilot";
const LONG: &str = "incident-postmortem-timeline-reconstruction-and-follow-up-assignment";

fn entries(source_type: &str, project_dir: Option<&str>, include: bool) -> Vec<Value> {
    list(source_type, project_dir, include, Answer::Populated).unwrap()["sources"]
        .as_array()
        .unwrap()
        .clone()
}

fn names(source_type: &str, project_dir: Option<&str>, include: bool) -> Vec<String> {
    entries(source_type, project_dir, include)
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_string())
        .collect()
}

fn lists(source_type: &str, project_dir: Option<&str>, include: bool, name: &str) -> bool {
    names(source_type, project_dir, include)
        .iter()
        .any(|n| n == name)
}

fn all_entries() -> Vec<Value> {
    let mut all = entries("skill", Some(PILOT), true);
    all.extend(entries("builtinSkill", Some(PILOT), true));
    all
}

fn named(name: &str) -> Value {
    all_entries()
        .into_iter()
        .find(|entry| entry["name"] == json!(name))
        .unwrap_or_else(|| panic!("no fixture called {name}"))
}

fn shared(fixtures: Fixtures) -> Shared {
    Arc::new(Mutex::new(State {
        fixtures,
        ..State::default()
    }))
}

fn call(state: &Shared, params: &Value) -> Result<Value, (i64, String)> {
    let (out, _rx) = mpsc::unbounded_channel();
    handle(LIST, params, state, &out).unwrap_or_else(|| panic!("{LIST} went unanswered"))
}

fn call_names(state: &Shared, params: &Value) -> Vec<String> {
    call(state, params).unwrap()["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_project_dir_is_what_adds_the_project_skill() {
    assert!(!lists("skill", None, false, "deploy"));
    assert!(!lists("skill", Some("   "), false, "deploy"));
    assert!(lists("skill", Some(PILOT), false, "deploy"));
    assert_eq!(
        named("deploy")["path"],
        json!("/Users/me/work/pilot/.agents/skills/deploy")
    );
}

#[test]
fn include_project_sources_is_what_adds_the_other_projects_skills() {
    assert!(!lists("skill", Some(PILOT), false, "release-notes"));
    assert!(lists("skill", Some(PILOT), true, "release-notes"));
    assert!(!lists("skill", Some(OTHER_PROJECT), true, "release-notes"));
    assert_eq!(
        names("builtinSkill", Some(PILOT), true),
        names("builtinSkill", Some(PILOT), false)
    );
}

#[test]
fn a_skill_from_another_project_says_which_project() {
    let props = &named("release-notes")["properties"];
    assert_eq!(props["projectDir"], json!(OTHER_PROJECT));
    assert_eq!(props["projectName"], json!("Legacy billing"));
    assert_eq!(named("release-notes")["global"], json!(false));
}

#[test]
fn the_fixtures_arrive_unsorted_so_the_client_has_to_sort_them() {
    for (kind, dir) in [("skill", Some(PILOT)), ("builtinSkill", None)] {
        let served = names(kind, dir, true);
        let mut sorted = served.clone();
        sorted.sort();
        assert_ne!(served, sorted, "{kind} fixtures are in name order");
    }
    let mut merged = names("skill", Some(PILOT), true);
    merged.extend(names("builtinSkill", Some(PILOT), true));
    let mut sorted = merged.clone();
    sorted.sort();
    assert_ne!(
        merged, sorted,
        "the two halves concatenate into sorted order"
    );
}

#[test]
fn broken_fails_the_filesystem_half_and_leaves_the_builtins() {
    let state = shared(Fixtures::Broken);
    assert_eq!(
        call_names(&state, &json!({"type": "builtinSkill"})),
        ["subagents", "goose-doc-guide"]
    );
    let err = call(&state, &json!({"type": "skill", "projectDir": PILOT})).unwrap_err();
    assert_eq!(err.0, -32603);
}

#[test]
fn broken_fails_the_first_listing_and_then_answers_normally() {
    let state = shared(Fixtures::Broken);
    let params = json!({"type": "skill", "projectDir": PILOT});
    assert!(call(&state, &params).is_err());
    assert!(call_names(&state, &params).contains(&"deploy".to_string()));
    assert!(call_names(&state, &params).contains(&"code-review".to_string()));
}

#[test]
fn empty_empties_both_halves_rather_than_failing_them() {
    let state = shared(Fixtures::Empty);
    for kind in ["skill", "builtinSkill"] {
        let params = json!({"type": kind, "projectDir": PILOT, "includeProjectSources": true});
        assert!(call_names(&state, &params).is_empty(), "{kind} answered");
    }
}

#[test]
fn only_the_camel_case_spellings_are_read() {
    let camel = json!({"type": "skill", "projectDir": PILOT, "includeProjectSources": true});
    assert_eq!(read_request(&camel), ("skill", Some(PILOT), true));

    let snake = json!({
        "type": "skill",
        "project_dir": PILOT,
        "include_project_sources": true,
    });
    assert_eq!(read_request(&snake), ("skill", None, false));

    let state = shared(Fixtures::Full);
    let served = call_names(&state, &snake);
    assert!(!served.contains(&"deploy".to_string()));
    assert!(!served.contains(&"release-notes".to_string()));

    assert_eq!(
        named("deploy")["supportingFiles"].as_array().unwrap().len(),
        2
    );
    for entry in all_entries() {
        assert!(
            entry.get("supporting_files").is_none(),
            "{} sends the snake_case spelling",
            entry["name"]
        );
        let kind = entry["type"].as_str().unwrap();
        assert!(
            matches!(kind, "skill" | "builtinSkill"),
            "{} claims type {kind}",
            entry["name"]
        );
    }
}

#[test]
fn a_type_the_schema_does_not_name_is_refused_not_emptied() {
    for wrong in ["builtin_skill", "skills", "Skill", "builtinskill"] {
        let err = list(wrong, None, false, Answer::Populated).unwrap_err();
        assert_eq!(err.0, -32602, "{wrong} should be invalid params");
        assert!(
            err.1.contains(wrong),
            "the reason should name it: {}",
            err.1
        );
    }
    let refused = list("skills", None, false, Answer::Populated);
    let frame = response_frame(&json!(4), refused);
    assert_eq!(frame["error"]["code"], json!(-32602));
    assert_eq!(frame["error"]["message"], json!("Invalid params"));
    assert_eq!(frame["error"]["data"], json!("unknown source type: skills"));
}

#[test]
fn one_filesystem_skill_is_read_only() {
    let bundled = named("pdf-form-filling");
    assert_eq!(bundled["type"], json!("skill"));
    assert_eq!(bundled["writable"], json!(false));
    assert_eq!(bundled["supportingFiles"].as_array().unwrap().len(), 1);
}

#[test]
fn there_is_more_than_one_builtin() {
    let builtins = names("builtinSkill", None, false);
    assert!(
        builtins.len() > 1,
        "built-ins should be plural: {builtins:?}"
    );
}

#[test]
fn the_fixtures_carry_an_overlong_entry() {
    let long = named(LONG);
    assert!(long["name"].as_str().unwrap().len() > 60);
    assert!(long["description"].as_str().unwrap().len() > 240);
}

#[test]
fn the_empty_optional_keys_are_absent_rather_than_spelled_out() {
    for entry in all_entries() {
        let name = &entry["name"];
        assert!(entry.get("writable").is_some(), "{name} omits writable");
        if let Some(files) = entry.get("supportingFiles") {
            assert!(!files.as_array().unwrap().is_empty(), "{name}: empty list");
        }
        if let Some(props) = entry.get("properties") {
            assert!(!props.as_object().unwrap().is_empty(), "{name}: empty map");
        }
    }
}

#[test]
fn every_body_opens_with_closed_frontmatter() {
    for entry in all_entries() {
        let content = entry["content"].as_str().unwrap();
        let rest = content
            .strip_prefix("---\n")
            .unwrap_or_else(|| panic!("{} does not open a frontmatter fence", entry["name"]));
        assert!(
            rest.contains("\n---\n"),
            "{} never closes its fence",
            entry["name"]
        );
    }
}

#[test]
fn the_frontmatter_says_what_the_entry_says() {
    for entry in all_entries() {
        let content = entry["content"].as_str().unwrap();
        let front = content
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .unwrap_or_else(|| panic!("{} has no frontmatter", entry["name"]))
            .0
            .replace('\n', " ");
        for key in ["name", "description"] {
            let value = entry[key].as_str().unwrap();
            assert!(
                front.contains(&format!("{key}: {value}")),
                "{}'s frontmatter disagrees about {key}",
                entry["name"]
            );
        }
    }
}
