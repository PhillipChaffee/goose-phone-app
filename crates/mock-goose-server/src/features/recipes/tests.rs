use super::*;

const STANDUP: &str = "1c9d4f2a6b083e57";
const REVIEW: &str = "8e35b0a7d914c26f";
const RESEARCH: &str = "4a70f6c318d2be95";

fn store() -> Store {
    Store::seeded()
}

fn call(store: &mut Store, method: &str, params: &Value) -> Result<Value, (i64, String)> {
    answer(method, params, Fixtures::Full, false, store).unwrap()
}

fn listed(store: &mut Store) -> Vec<Value> {
    call(store, LIST, &json!({}))
        .unwrap()
        .get("recipes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap()
}

fn ids(store: &mut Store) -> Vec<String> {
    listed(store)
        .iter()
        .filter_map(|entry| entry_id(entry).map(str::to_string))
        .collect()
}

fn cron_of(store: &mut Store, id: &str) -> Value {
    listed(store)
        .into_iter()
        .find(|entry| entry_id(entry) == Some(id))
        .unwrap()["schedule_cron"]
        .clone()
}

#[test]
fn the_list_is_newest_file_first() {
    assert_eq!(ids(&mut store()), [RESEARCH, STANDUP, REVIEW]);
}

#[test]
fn a_list_entry_carries_exactly_the_six_fields_goose_sends() {
    for entry in listed(&mut store()) {
        let mut keys: Vec<&str> = entry
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "file_path",
                "id",
                "last_modified",
                "recipe",
                "schedule_cron",
                "slash_command"
            ]
        );
    }
}

#[test]
fn a_parameter_carries_the_snake_case_keys() {
    let review = listed(&mut store())
        .into_iter()
        .find(|entry| entry_id(entry) == Some(REVIEW))
        .unwrap();
    let parameters = review["recipe"]["parameters"].as_array().unwrap().clone();
    assert_eq!(parameters.len(), 2);
    assert_eq!(parameters[0]["input_type"], json!("string"));
    assert_eq!(parameters[0]["requirement"], json!("required"));
    assert_eq!(parameters[1]["input_type"], json!("select"));
    assert_eq!(parameters[1]["options"][2], json!("line-by-line"));
}

#[test]
fn a_scheduled_recipe_stays_scheduled() {
    let mut store = store();
    assert_eq!(cron_of(&mut store, REVIEW), Value::Null);

    let params = json!({"id": REVIEW, "cron_schedule": "0 7 * * 1-5"});
    assert_eq!(call(&mut store, SCHEDULE, &params).unwrap(), json!({}));

    assert_eq!(cron_of(&mut store, REVIEW), json!("0 7 * * 1-5"));
    assert_eq!(cron_of(&mut store, STANDUP), json!("30 8 * * 1-5"));
}

#[test]
fn a_null_cron_clears_the_schedule() {
    let mut store = store();
    let params = json!({"id": STANDUP, "cron_schedule": null});
    assert_eq!(call(&mut store, SCHEDULE, &params).unwrap(), json!({}));
    assert_eq!(cron_of(&mut store, STANDUP), Value::Null);
}

#[test]
fn delete_removes_it_from_the_list() {
    let mut store = store();
    assert_eq!(
        call(&mut store, DELETE, &json!({"id": REVIEW})).unwrap(),
        json!({})
    );
    assert_eq!(ids(&mut store), [RESEARCH, STANDUP]);
}

#[test]
fn deleting_an_unknown_id_is_invalid_params_with_a_reason() {
    let mut store = store();
    let (code, reason) = call(&mut store, DELETE, &json!({"id": "nope"})).unwrap_err();
    assert_eq!(code, -32602);
    assert!(reason.contains("nope"), "unhelpful reason: {reason}");
    assert_eq!(
        ids(&mut store).len(),
        3,
        "a failed delete removed something"
    );
}

#[test]
fn only_the_exact_wire_spellings_are_read() {
    let mut store = store();

    let (code, _) = call(&mut store, DELETE, &json!({"recipeId": REVIEW})).unwrap_err();
    assert_eq!(code, -32602);
    assert_eq!(ids(&mut store).len(), 3);

    let params = json!({"id": STANDUP, "cronSchedule": "0 7 * * 1-5"});
    assert_eq!(call(&mut store, SCHEDULE, &params).unwrap(), json!({}));
    assert_eq!(cron_of(&mut store, STANDUP), Value::Null);
}

#[test]
fn a_scheduler_less_server_refuses_to_schedule() {
    let mut store = store();
    let params = json!({"id": REVIEW, "cron_schedule": "0 7 * * 1-5"});
    let (code, reason) = answer(SCHEDULE, &params, Fixtures::Full, true, &mut store)
        .unwrap()
        .unwrap_err();
    assert_eq!(code, -32601);
    assert_eq!(reason, "Scheduled recipe execution is not enabled");
    assert_eq!(
        cron_of(&mut store, REVIEW),
        Value::Null,
        "a refused schedule was written anyway"
    );

    let params = json!({"id": STANDUP, "cron_schedule": null});
    let (code, _) = answer(SCHEDULE, &params, Fixtures::Full, true, &mut store)
        .unwrap()
        .unwrap_err();
    assert_eq!(code, -32601);
    assert_eq!(cron_of(&mut store, STANDUP), json!("30 8 * * 1-5"));
}

#[test]
fn no_scheduler_leaves_the_rest_of_the_feature_alone() {
    let mut store = store();
    for (method, params) in [
        (LIST, json!({})),
        (SCAN, json!({"recipe": {"title": "ok"}})),
        (ENCODE, json!({"recipe": {"title": "ok"}})),
        (DELETE, json!({"id": REVIEW})),
    ] {
        assert!(
            answer(method, &params, Fixtures::Full, true, &mut store)
                .unwrap()
                .is_ok(),
            "{method} failed with the scheduler off"
        );
    }
}

#[test]
fn a_cron_that_is_neither_a_string_nor_null_is_rejected() {
    let mut store = store();
    let params = json!({"id": STANDUP, "cron_schedule": 30});
    let (code, reason) = call(&mut store, SCHEDULE, &params).unwrap_err();
    assert_eq!(code, -32602);
    assert!(reason.contains("cron_schedule"), "{reason}");
}

#[test]
fn scan_flags_the_recipe_that_shells_out_and_nothing_else() {
    let mut store = store();
    let entries = listed(&mut store);
    for entry in entries {
        let flagged = entry_id(&entry) == Some(RESEARCH);
        let params = json!({"recipe": entry["recipe"]});
        assert_eq!(
            call(&mut store, SCAN, &params).unwrap(),
            json!({"has_security_warnings": flagged}),
            "{:?}",
            entry_id(&entry)
        );
    }
}

#[test]
fn scan_of_a_missing_recipe_body_is_invalid_params() {
    let mut store = store();
    let (code, _) = call(&mut store, SCAN, &json!({})).unwrap_err();
    assert_eq!(code, -32602);
}

#[test]
fn encode_returns_url_safe_base64_of_the_recipe() {
    let mut store = store();
    let params = json!({"recipe": {"title": "ok"}});
    assert_eq!(
        call(&mut store, ENCODE, &params).unwrap(),
        json!({"deeplink": "eyJ0aXRsZSI6Im9rIn0"})
    );
}

#[test]
fn base64_covers_both_partial_chunks_and_the_url_safe_characters() {
    assert_eq!(base64_url_no_pad(b""), "");
    assert_eq!(base64_url_no_pad(b"f"), "Zg");
    assert_eq!(base64_url_no_pad(b"fo"), "Zm8");
    assert_eq!(base64_url_no_pad(b"foo"), "Zm9v");
    assert_eq!(base64_url_no_pad(b"foob"), "Zm9vYg");
    assert_eq!(base64_url_no_pad(&[0xff, 0xef, 0xbf]), "_--_");
}

#[test]
fn empty_fixtures_serve_no_recipes() {
    let mut store = store();
    let result = answer(LIST, &json!({}), Fixtures::Empty, false, &mut store).unwrap();
    assert_eq!(result.unwrap(), json!({"recipes": []}));
}

#[test]
fn broken_fixtures_fail_once_and_then_behave() {
    let mut store = store();

    let (code, reason) = answer(LIST, &json!({}), Fixtures::Broken, false, &mut store)
        .unwrap()
        .unwrap_err();
    assert_eq!(code, -32603);
    assert!(reason.contains("recipes"), "unhelpful reason: {reason}");

    let recovered = answer(LIST, &json!({}), Fixtures::Broken, false, &mut store)
        .unwrap()
        .unwrap();
    assert_eq!(recovered["recipes"].as_array().unwrap().len(), 3);
}

#[test]
fn an_unimplemented_recipe_method_is_left_to_the_method_not_found() {
    let mut store = store();
    for method in [
        "_goose/unstable/recipes/save",
        "_goose/unstable/recipes/parse",
        "_goose/unstable/recipes/decode",
        "_goose/unstable/recipes/slash-command",
    ] {
        assert!(
            answer(method, &json!({}), Fixtures::Full, false, &mut store).is_none(),
            "{method} was answered"
        );
    }
}
