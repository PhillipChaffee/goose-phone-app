use super::*;
use crate::assert_round_trip;

/// A `recipes/list` reply in the shape `list_recipe_file_manifests` builds
/// it: newest file first, four recipes, one of them carrying the
/// `sub_recipes`/`retry`/`extensions` this crate does not model.
const FIXTURE: &str = include_str!("../../../tests/fixtures/recipes.json");

fn reply() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn entries() -> Vec<RecipeListEntry> {
    assert_round_trip::<RecipeListResponse>(&reply()).recipes
}

fn entry(index: usize) -> RecipeListEntry {
    entries().swap_remove(index)
}

/// Every entry, individually, so a failure names the recipe it came from
/// rather than the whole reply.
#[test]
fn every_entry_round_trips() {
    let raw = reply();
    let raw = raw["recipes"].as_array().unwrap();
    assert_eq!(raw.len(), 4);
    for one in raw {
        let _: RecipeListEntry = assert_round_trip(one);
    }
}

#[test]
fn models_every_field_of_a_list_entry() {
    let entry = entry(0);
    assert_eq!(entry.id, "9f2c41ab6d3e0517");
    assert_eq!(
        entry.file_path,
        "/home/me/.config/goose/recipes/quarterly-dependency-and-security-audit.yaml"
    );
    assert_eq!(entry.last_modified, "2026-08-23T18:42:11.508233+00:00");
    assert_eq!(entry.schedule_cron, None);
    assert_eq!(entry.slash_command, None);
    assert!(entry.recipe.title.starts_with("Quarterly dependency"));
    assert!(entry.recipe.instructions.is_some());
    assert_eq!(entry.recipe.prompt, None);
    assert_eq!(entry.recipe.version.as_deref(), Some("1.0.0"));
    // The point of the whole exercise: nothing on this recipe fell into
    // the catch-all, so every key goose sent is one this crate spells the
    // way goose spells it.
    assert!(entry.extra.is_empty(), "entry extra: {:?}", entry.extra);
    assert!(
        entry.recipe.extra.is_empty(),
        "recipe extra: {:?}",
        entry.recipe.extra
    );
}

/// The UI audit stress-substitutes the longest string it can find, so the
/// fixture has to hold one worth substituting.
#[test]
fn one_recipe_has_text_long_enough_to_stress_a_row() {
    let entry = entry(0);
    assert!(
        entry.recipe.title.chars().count() > 60,
        "title is too short to stress a 402px row: {}",
        entry.recipe.title
    );
    assert!(entry.recipe.description.chars().count() > 200);
}

#[test]
fn reads_a_scheduled_recipe_with_a_slash_command() {
    let entry = entry(1);
    assert_eq!(entry.schedule_cron.as_deref(), Some("30 8 * * 1-5"));
    assert_eq!(entry.slash_command.as_deref(), Some("standup"));
    assert!(entry.is_scheduled());
    let settings = entry.recipe.settings.clone().unwrap();
    assert_eq!(settings.goose_provider.as_deref(), Some("anthropic"));
    assert_eq!(settings.goose_model.as_deref(), Some("claude-sonnet-4-5"));
    assert_eq!(settings.temperature, Some(0.2));
    assert_eq!(settings.max_turns, Some(12));
    assert!(entry.recipe.extra.is_empty());
    assert!(
        settings.extra.is_empty(),
        "settings extra: {:?}",
        settings.extra
    );
}

#[test]
fn an_unscheduled_recipe_is_not_scheduled() {
    assert!(!entry(0).is_scheduled());
    assert!(!entry(2).is_scheduled());
}

/// An empty cron reaching the phone is a job with nothing behind it, and
/// it must not light the scheduled dot.
#[test]
fn a_blank_cron_is_not_a_schedule() {
    let mut entry = entry(0);
    entry.schedule_cron = Some("   ".to_owned());
    assert!(!entry.is_scheduled());
}

#[test]
fn models_every_field_of_a_parameter() {
    let entry = entry(2);
    let parameters = entry.recipe.parameters.unwrap();
    assert_eq!(parameters.len(), 3);

    assert_eq!(parameters[0].key, "version");
    assert_eq!(parameters[0].input_type, RecipeInputType::String);
    assert_eq!(parameters[0].requirement, RecipeRequirement::Required);
    assert!(parameters[0].description.starts_with("The version"));
    assert_eq!(parameters[0].default, None);
    assert_eq!(parameters[0].options, None);

    assert_eq!(parameters[1].input_type, RecipeInputType::Select);
    assert_eq!(parameters[1].requirement, RecipeRequirement::Optional);
    assert_eq!(parameters[1].default.as_deref(), Some("stable"));
    assert_eq!(
        parameters[1].options.as_deref(),
        Some(["stable".to_owned(), "beta".to_owned(), "nightly".to_owned()].as_slice())
    );

    assert_eq!(parameters[2].input_type, RecipeInputType::Boolean);
    assert_eq!(parameters[2].requirement, RecipeRequirement::UserPrompt);

    for parameter in &parameters {
        assert!(parameter.extra.is_empty(), "{:?}", parameter.extra);
    }
}

#[test]
fn a_required_parameter_makes_a_recipe_ask() {
    let entry = entry(2);
    assert_eq!(entry.input_count(), 3);
    assert!(entry.needs_input());
}

/// The distinction the two methods exist to draw: this recipe takes an
/// input and still runs on one tap, because the input has a default and is
/// only `optional`.
#[test]
fn optional_parameters_are_inputs_but_do_not_block() {
    let entry = entry(3);
    assert_eq!(entry.input_count(), 1);
    assert!(!entry.needs_input());
}

#[test]
fn a_recipe_with_no_parameters_asks_for_nothing() {
    let entry = entry(0);
    assert_eq!(entry.input_count(), 0);
    assert!(!entry.needs_input());
}

/// The round-trip guarantee, tested on the case it exists for: the phone
/// renders none of this and a save that went through this struct must
/// still hand every byte of it back.
#[test]
fn unmodelled_recipe_fields_survive_in_extra() {
    let raw = reply();
    let raw = &raw["recipes"][3]["recipe"];
    let entry = entry(3);
    let recipe = &entry.recipe;

    for key in [
        "extensions",
        "sub_recipes",
        "retry",
        "activities",
        "author",
        "response",
    ] {
        assert!(recipe.extra.contains_key(key), "`{key}` was dropped");
    }
    assert_eq!(
        recipe.extra["sub_recipes"][0]["path"],
        json!("/home/me/.config/goose/recipes/lint.yaml")
    );
    assert_eq!(recipe.extra["retry"]["max_retries"], json!(2));

    assert_eq!(
        &serde_json::to_value(recipe).unwrap(),
        raw,
        "the recipe body did not come back the way it went in"
    );
}

/// A recipe body as `scan` and `encode` send it back, with a settings key
/// this build has never heard of in it.
fn recipe_with_settings(settings: &Value) -> Value {
    json!({
        "version": "1.0.0",
        "title": "Morning standup",
        "description": "What happened yesterday.",
        "instructions": null,
        "prompt": null,
        "parameters": null,
        "settings": settings,
    })
}

/// The same guarantee [`Recipe`] gets, one level down. `recipes/scan` and
/// `recipes/encode` put this object back on the wire, so a settings field
/// goose adds tomorrow must not be dropped from the payload that goes to
/// its own scanner or baked out of a deeplink.
#[test]
fn an_unknown_settings_key_survives_in_extra() {
    let raw = recipe_with_settings(&json!({
        "goose_provider": "anthropic",
        "goose_model": "claude-sonnet-4-5",
        "temperature": 0.2,
        "max_turns": 12,
        "context_limit": 200_000,
    }));
    let recipe: Recipe = assert_round_trip(&raw);

    let settings = recipe.settings.clone().unwrap();
    assert_eq!(settings.goose_model.as_deref(), Some("claude-sonnet-4-5"));
    assert_eq!(settings.extra["context_limit"], json!(200_000));

    // Through the builder, because the frame is where losing it would
    // cost something.
    assert_eq!(recipe_params(&recipe).unwrap()["recipe"], raw);
}

/// goose types `version` as a `String` with a serde `default`, and a
/// `default` fires on a missing key and never on an explicit `null` — so a
/// body this crate built for a recipe that arrived without one has to omit
/// the key rather than send `"version": null`, which goose answers with
/// `-32602`.
#[test]
fn an_absent_version_is_omitted_rather_than_nulled() {
    let raw = json!({
        "title": "Morning standup",
        "description": "What happened yesterday.",
        "instructions": null,
        "prompt": null,
        "parameters": null,
        "settings": null,
    });
    let recipe: Recipe = assert_round_trip(&raw);
    assert_eq!(recipe.version, None);

    let params = recipe_params(&recipe).unwrap();
    assert!(
        params["recipe"].get("version").is_none(),
        "a null version would be rejected: {params}"
    );
}

/// goose's namespace is `unstable`: a value added on the server must cost
/// one unreadable word on one row, not the whole screen.
#[test]
fn an_unknown_enum_value_is_carried_verbatim() {
    let raw = json!({
        "key": "region",
        "input_type": "geo_point",
        "requirement": "on_tuesdays",
        "description": "Where to run it.",
        "default": null,
        "options": null
    });
    let parameter: RecipeParameter = assert_round_trip(&raw);
    assert_eq!(
        parameter.input_type,
        RecipeInputType::Other("geo_point".to_owned())
    );
    assert_eq!(
        parameter.requirement,
        RecipeRequirement::Other("on_tuesdays".to_owned())
    );
    assert!(!parameter.requirement.blocks_a_run());
    assert_eq!(parameter.input_type.as_wire(), "geo_point");
}

/// The wire strings, spelled out against `acp-schema.json`'s two enums.
#[test]
fn enums_use_the_wire_spellings() {
    assert_eq!(RecipeInputType::String.as_wire(), "string");
    assert_eq!(RecipeInputType::Number.as_wire(), "number");
    assert_eq!(RecipeInputType::Boolean.as_wire(), "boolean");
    assert_eq!(RecipeInputType::Date.as_wire(), "date");
    assert_eq!(RecipeInputType::File.as_wire(), "file");
    assert_eq!(RecipeInputType::Select.as_wire(), "select");
    assert_eq!(RecipeRequirement::Required.as_wire(), "required");
    assert_eq!(RecipeRequirement::Optional.as_wire(), "optional");
    assert_eq!(RecipeRequirement::UserPrompt.as_wire(), "user_prompt");
}

#[test]
fn the_scan_and_encode_replies_are_fully_modelled() {
    let scan: ScanResponse = assert_round_trip(&json!({"has_security_warnings": true}));
    assert!(scan.has_security_warnings);
    assert!(scan.extra.is_empty());

    let encode: EncodeResponse =
        assert_round_trip(&json!({"deeplink": "goose://recipe?config=eyJ0aXRsZSI6Im9rIn0"}));
    assert_eq!(encode.deeplink, "goose://recipe?config=eyJ0aXRsZSI6Im9rIn0");
    assert!(encode.extra.is_empty());
}

/// The exact frames these wrappers put on the wire. goose ignores a key it
/// does not recognise, so `cronSchedule` here would succeed and schedule
/// nothing; pinning the params is the only place that can be caught
/// without a server.
#[test]
fn request_frames_use_the_wire_spellings() {
    assert_eq!(list_params(), json!({}));
    assert_eq!(
        delete_params("9f2c41ab6d3e0517"),
        json!({"id": "9f2c41ab6d3e0517"})
    );
    assert_eq!(
        schedule_params("9f2c41ab6d3e0517", Some("30 8 * * 1-5")),
        json!({"id": "9f2c41ab6d3e0517", "cron_schedule": "30 8 * * 1-5"})
    );
    assert_eq!(
        schedule_params("9f2c41ab6d3e0517", None),
        json!({"id": "9f2c41ab6d3e0517", "cron_schedule": null}),
        "unscheduling sends the null, it does not drop the key"
    );

    let recipe = entry(1).recipe;
    let params = recipe_params(&recipe).unwrap();
    assert_eq!(params["recipe"]["title"], json!("Morning standup"));
    assert_eq!(
        params.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["recipe"]
    );
}

/// The methods these wrap, spelled out once. `Feature::of_method` reads
/// these strings to decide which screen a `-32601` darkens, and
/// `recipes/schedule` is deliberately the scheduler's rather than the
/// recipe list's.
#[test]
fn method_names_match_the_meta_file() {
    assert_eq!(LIST, "_goose/unstable/recipes/list");
    assert_eq!(DELETE, "_goose/unstable/recipes/delete");
    assert_eq!(SCAN, "_goose/unstable/recipes/scan");
    assert_eq!(SCHEDULE, "_goose/unstable/recipes/schedule");
    assert_eq!(ENCODE, "_goose/unstable/recipes/encode");
    assert_eq!(crate::Feature::of_method(LIST), crate::Feature::Recipes);
    assert_eq!(
        crate::Feature::of_method(SCHEDULE),
        crate::Feature::Scheduler
    );
}
