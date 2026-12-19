use super::*;
use crate::assert_round_trip;

/// One `providers/list` entry, VERBATIM from `goose 1.46.0` — every key
/// the server sent, in the order it sent them, with only the 168-long
/// `models` array cut to two. Complete rather than minimal, because
/// [`assert_round_trip`] is what catches a field this crate spells wrong
/// and it can only see the keys the fixture carries.
fn together() -> Value {
    json!({
      "category": "model",
      "configKeys": [
        {"default": null, "deviceCodeFlow": false, "name": "OPENAI_CUSTOM_HEADERS",
         "oauthFlow": false, "primary": false, "required": false, "secret": true},
        {"default": "600", "deviceCodeFlow": false, "name": "OPENAI_TIMEOUT",
         "oauthFlow": false, "primary": false, "required": false, "secret": false}
      ],
      "configured": true,
      "defaultModel": "Hcompany/Holo3-35B-A3B",
      "description": "Custom Together AI — ZDR, sensitive-safe provider",
      "models": [
        {"contextLimit": 262_144, "id": "Hcompany/Holo3-35B-A3B",
         "name": "Hcompany/Holo3-35B-A3B", "recommended": false},
        {"contextLimit": 1_048_576, "id": "MiniMaxAI/MiniMax-M1-40k",
         "name": "MiniMaxAI/MiniMax-M1-40k", "recommended": false}
      ],
      "providerId": "together",
      "providerName": "Together AI — ZDR, sensitive-safe",
      "providerType": "Custom",
      "refreshing": false,
      "setupSteps": [],
      "stale": false,
      "supportsRefresh": false
    })
}

#[test]
fn a_provider_entry_round_trips_every_key_the_server_sent() {
    let entry: ProviderEntry = assert_round_trip(&together());
    assert_eq!(entry.provider_id, "together");
    assert_eq!(entry.provider_name, "Together AI — ZDR, sensitive-safe");
    assert!(entry.configured);
    assert_eq!(
        entry.default_model.as_deref(),
        Some("Hcompany/Holo3-35B-A3B")
    );
    assert_eq!(entry.models.len(), 2);
    // The seven fields this crate does not model are still here.
    assert!(entry.extra.contains_key("configKeys"));
    assert!(entry.extra.contains_key("supportsRefresh"));
    assert!(entry.models[0].extra.contains_key("contextLimit"));
}

#[test]
fn the_whole_reply_round_trips_too() {
    let reply = json!({"entries": [together()]});
    let parsed: ProviderListResponse = assert_round_trip(&reply);
    assert_eq!(parsed.entries.len(), 1);
}

/// The two keys, spelled once. goose reads `GOOSE_MODEL` and
/// `GOOSE_PROVIDER` from its own config; a typo here is a `{"value":
/// null}` and a home screen back where it started.
#[test]
fn the_two_global_keys_keep_their_wire_spelling() {
    assert_eq!(GlobalKey::Provider.wire(), "GOOSE_PROVIDER");
    assert_eq!(GlobalKey::Model.wire(), "GOOSE_MODEL");
}

/// A catalogue name is often the id verbatim, and an absent or blank one
/// must not become a blank row in the picker.
#[test]
fn a_model_with_no_name_is_labelled_by_its_id() {
    let named: ProviderModel =
        serde_json::from_value(json!({"id": "glm-5", "name": "GLM 5"})).unwrap();
    assert_eq!(named.label(), "GLM 5");
    let bare: ProviderModel = serde_json::from_value(json!({"id": "glm-5"})).unwrap();
    assert_eq!(bare.label(), "glm-5");
    let blank: ProviderModel =
        serde_json::from_value(json!({"id": "glm-5", "name": "   "})).unwrap();
    assert_eq!(blank.label(), "glm-5");
}

/// THE CLAIM THIS WHOLE FILE RESTS ON, held against two captures of the
/// same server taken on the same connection.
///
/// Left: the `model` entry `session/load` returned for session
/// `20260907_17`, verbatim, `id`-keyed the way goose 1.46.0 keys it, its
/// 168 options cut to the first two. Right: what this module builds from
/// `GOOSE_MODEL` and `together`'s catalogue, cut the same way. If goose
/// ever starts building a session's model option out of something else,
/// this is the test that says so — and it says so without a server,
/// because both sides are recorded responses.
#[test]
fn the_reconstruction_equals_what_a_session_carries() {
    let from_session: ConfigOption = serde_json::from_value(json!({
        "category": "model",
        "currentValue": "deepseek-ai/DeepSeek-V4-Pro-0813",
        "id": "model",
        "name": "Model",
        "options": [
            {"name": "Hcompany/Holo3-35B-A3B", "value": "Hcompany/Holo3-35B-A3B"},
            {"name": "MiniMaxAI/MiniMax-M1-40k", "value": "MiniMaxAI/MiniMax-M1-40k"}
        ],
        "type": "select"
    }))
    .unwrap();

    let entry: ProviderEntry = serde_json::from_value(together()).unwrap();
    let built = model_option("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), &entry.models);

    assert_eq!(built, from_session);
    // And the three things the composer actually asks of it.
    assert_eq!(built.config_id, MODEL_ID);
    assert!(built.is_adjustable(), "two choices is a control");
    assert_eq!(
        built.current_label(),
        Some("deepseek-ai/DeepSeek-V4-Pro-0813"),
        "a current value the catalogue does not name still labels itself"
    );
}

/// A catalogue with one model in it is a fact, not a menu — the same rule
/// `thinking_effort` is read by, applied to the same struct.
#[test]
fn a_single_model_provider_is_a_fact_and_not_a_control() {
    let entry: ProviderModel =
        serde_json::from_value(json!({"id": "gpt-5.2-codex", "name": "gpt-5.2-codex"})).unwrap();
    let built = model_option("gpt-5.2-codex".to_owned(), std::slice::from_ref(&entry));
    assert!(!built.is_adjustable());
    assert_eq!(built.current_label(), Some("gpt-5.2-codex"));
}

/// `Feature::of_method` already classifies both of these — `error.rs` has
/// carried `("_goose/unstable/providers/list", Feature::Other)` since
/// before anything called it — so an old goose answers `-32601` and the
/// caller sees `Unsupported` rather than a raw code.
#[test]
fn both_methods_live_in_gooses_own_namespace() {
    for method in [PROVIDERS_LIST, CONFIG_READ] {
        assert!(method.starts_with(super::super::GOOSE_NAMESPACE));
    }
}
