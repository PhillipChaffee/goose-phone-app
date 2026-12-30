use super::*;
use crate::assert_round_trip;
use crate::error::Feature;

const FIXTURE: &str = include_str!("../../../tests/fixtures/skills.json");

fn response() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn entries() -> Vec<SourceEntry> {
    assert_round_trip::<ListSourcesResponse>(&response()).sources
}

fn named(name_fragment: &str) -> SourceEntry {
    entries()
        .into_iter()
        .find(|entry| entry.name.contains(name_fragment))
        .unwrap_or_else(|| panic!("fixture has no entry matching {name_fragment}"))
}

#[test]
fn every_entry_round_trips_with_nothing_left_over() {
    let raw = response();
    for source in raw["sources"].as_array().unwrap() {
        let entry: SourceEntry = assert_round_trip(source);
        assert!(
            entry.extra.is_empty(),
            "unmodelled keys on {}: {:?}",
            entry.name,
            entry.extra.keys().collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_field_this_crate_does_not_model_survives_the_round_trip() {
    let mut raw = response();
    raw["sources"][0]["mtime"] = json!("2026-08-24T09:00:00Z");
    raw["sources"][0]["tags"] = json!(["review", "ci"]);
    raw["nextCursor"] = json!("page-2");

    let parsed: ListSourcesResponse = assert_round_trip(&raw);
    assert_eq!(parsed.extra["nextCursor"], json!("page-2"));
    let first = &parsed.sources[0];
    assert_eq!(first.extra["mtime"], json!("2026-08-24T09:00:00Z"));
    assert_eq!(first.extra["tags"], json!(["review", "ci"]));
    assert_eq!(
        first.extra.len(),
        2,
        "a modelled field leaked into extra: {:?}",
        first.extra.keys().collect::<Vec<_>>()
    );
}

#[test]
fn source_type_spellings_match_serde() {
    for kind in [
        SourceType::Skill,
        SourceType::BuiltinSkill,
        SourceType::Recipe,
        SourceType::Subrecipe,
        SourceType::Agent,
        SourceType::Project,
    ] {
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(kind.wire()));
    }
    assert_eq!(SourceType::BuiltinSkill.wire(), "builtinSkill");
}

#[test]
fn supporting_files_survives_the_wire() {
    let deploy = named("deploy");
    assert_eq!(
        deploy.supporting_files.as_deref(),
        Some(
            [
                "/Users/me/work/pilot/.agents/skills/deploy/runbook.md".to_string(),
                "/Users/me/work/pilot/.agents/skills/deploy/rollback.sh".to_string(),
            ]
            .as_slice()
        )
    );
    assert!(deploy.extra.is_empty(), "supportingFiles landed in extra");
}

#[test]
fn the_optional_keys_may_be_absent_entirely() {
    let bare = json!({
        "type": "skill",
        "name": "bare",
        "description": "No files, no properties, no writable flag.",
        "content": "Do the thing.",
        "path": "/Users/me/.agents/skills/bare",
        "global": true,
    });
    let entry: SourceEntry = serde_json::from_value(bare).unwrap();
    assert_eq!(entry.writable, None);
    assert_eq!(entry.supporting_files, None);
    assert_eq!(entry.properties, None);
    assert_eq!(entry.supporting_file_count(), 0);
    assert!(!entry.is_editable());
    assert!(entry.extra.is_empty());
}

#[test]
fn typed_fields_are_read_not_merely_accepted() {
    let builtin = named("goose-doc-guide");
    assert_eq!(builtin.source_type, SourceType::BuiltinSkill);
    assert_eq!(builtin.path, "builtin://skills/goose-doc-guide");
    assert_eq!(builtin.writable, Some(false));
    assert!(builtin.global);

    let review = named("code-review");
    assert_eq!(review.source_type, SourceType::Skill);
    assert_eq!(review.writable, Some(true));
    assert!(review.description.starts_with("Review a diff"));
    assert!(review.content.contains("---"), "frontmatter is kept intact");

    let deploy = named("deploy");
    assert!(!deploy.global);
    assert_eq!(
        deploy.properties.as_ref().unwrap()["workingDir"],
        json!("/Users/me/work/pilot")
    );
}

#[test]
fn the_fixture_carries_an_overlong_entry() {
    let long = entries()
        .into_iter()
        .max_by_key(|entry| entry.name.len())
        .unwrap();
    assert!(
        long.name.len() > 60,
        "longest fixture name is only {} chars",
        long.name.len()
    );
    assert!(
        long.description.len() > 240,
        "longest fixture description is only {} chars",
        long.description.len()
    );
}

#[test]
fn scope_label_is_english() {
    assert_eq!(named("goose-doc-guide").scope_label(), "Built in");
    assert_eq!(named("code-review").scope_label(), "Global");
    assert_eq!(named("deploy").scope_label(), "This project");
}

#[test]
fn builtins_are_never_editable_however_they_are_flagged() {
    let mut builtin = named("goose-doc-guide");
    assert!(!builtin.is_editable());
    builtin.writable = Some(true);
    assert!(!builtin.is_editable());
}

#[test]
fn is_editable_follows_the_writable_flag_for_filesystem_skills() {
    let mut review = named("code-review");
    assert!(review.is_editable());
    review.writable = Some(false);
    assert!(!review.is_editable());
    review.writable = None;
    assert!(!review.is_editable());
}

#[test]
fn supporting_file_count_counts() {
    assert_eq!(named("deploy").supporting_file_count(), 2);
    assert_eq!(named("code-review").supporting_file_count(), 0);
    let mut absent = named("code-review");
    absent.supporting_files = None;
    assert_eq!(absent.supporting_file_count(), 0);
}

#[test]
fn request_uses_goose_casing() {
    assert_eq!(
        list_params(SourceType::BuiltinSkill, Some("/Users/me/work/pilot"), true),
        json!({
            "type": "builtinSkill",
            "projectDir": "/Users/me/work/pilot",
            "includeProjectSources": true,
        })
    );
    assert_eq!(
        list_params(SourceType::Skill, None, false),
        json!({
            "type": "skill",
            "projectDir": Value::Null,
            "includeProjectSources": false,
        })
    );
}

fn stub(name: &str, path: &str) -> SourceEntry {
    SourceEntry {
        source_type: SourceType::Skill,
        name: name.to_string(),
        description: String::new(),
        content: String::new(),
        path: path.to_string(),
        global: true,
        writable: Some(true),
        supporting_files: None,
        properties: None,
        extra: Map::new(),
    }
}

fn missing() -> AcpError {
    AcpError::Unsupported {
        feature: Feature::Skills,
        method: SOURCES_LIST.to_string(),
        reason: None,
    }
}

#[test]
fn merge_sorts_case_insensitively_then_by_path() {
    let (entries, partial) = merge_skills(
        Ok(vec![
            stub("zebra", "/z"),
            stub("Apple", "/a2"),
            stub("Apple", "/a1"),
        ]),
        Ok(vec![stub("beta", "/b")]),
    )
    .unwrap();
    let order: Vec<_> = entries
        .iter()
        .map(|e| (e.name.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            ("Apple", "/a1"),
            ("Apple", "/a2"),
            ("beta", "/b"),
            ("zebra", "/z")
        ]
    );
    assert!(partial.is_none());
}

#[test]
fn one_half_failing_keeps_the_other() {
    let (entries, partial) = merge_skills(Ok(vec![stub("mine", "/m")]), Err(missing())).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(partial.is_some());

    let (entries, partial) = merge_skills(Err(missing()), Ok(vec![stub("shipped", "/s")])).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(partial.is_some());
}

#[test]
fn both_halves_failing_is_an_error_not_an_empty_list() {
    let err = merge_skills(Err(missing()), Err(missing())).unwrap_err();
    assert!(
        matches!(err, AcpError::Unsupported { .. }),
        "both-failed should surface the failure, got {err:?}"
    );
}
