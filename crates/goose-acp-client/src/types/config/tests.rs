use super::*;
use serde_json::json;

/// The four options goose builds in `acp::response_builder`, verbatim.
#[test]
fn parses_every_config_option_goose_sends() {
    let raw = json!([
        {"configId": "provider", "name": "Provider", "type": "select",
         "currentValue": "anthropic",
         "options": [{"value": "anthropic", "name": "Anthropic"},
                     {"value": "openai", "name": "OpenAI"}]},
        {"configId": "mode", "name": "Mode", "category": "mode", "type": "select",
         "currentValue": "auto",
         "options": [{"value": "auto", "name": "Auto"},
                     {"value": "approve", "name": "Manual approval"}]},
        {"configId": "model", "name": "Model", "category": "model", "type": "select",
         "currentValue": "claude-opus-5",
         "options": [{"value": "claude-opus-5", "name": "Claude Opus 5"}]},
        {"configId": "thinking_effort", "name": "Thinking effort",
         "category": "thought_level", "type": "select",
         "description": "Controls reasoning effort for models that support extended thinking.",
         "currentValue": "off",
         "options": [{"value": "off", "name": "off"}]}
    ]);
    let opts: Vec<ConfigOption> = serde_json::from_value(raw).unwrap();
    let ids: Vec<&str> = opts.iter().map(|o| o.config_id.as_str()).collect();
    assert_eq!(ids, ["provider", "mode", "model", "thinking_effort"]);

    assert!(opts[0].is_adjustable());
    assert!(opts[1].is_adjustable());
    // One value is a fact, not a control — see `is_adjustable`.
    assert!(!opts[2].is_adjustable());
    assert!(!opts[3].is_adjustable());
    assert_eq!(opts[2].current_label(), Some("Claude Opus 5"));
    assert!(opts[3]
        .description
        .as_deref()
        .is_some_and(|d| d.starts_with("Controls reasoning effort")));
}

/// `configOptions` is absent whenever the session has no provider/model
/// yet, so the sheet has to survive an empty set rather than assume one.
/// goose 1.46.0 keys these on `id`, not `configId`. Measured against a
/// real `goose serve`, not imagined: the payload below is the shape that
/// server actually answered `session/new` with, trimmed to one entry.
///
/// Before the alias this did not degrade — `config_id` is the struct's
/// only required field, so the whole response failed to deserialize and
/// the app could not open a session at all.
#[test]
fn a_newer_goose_keys_config_options_on_id() {
    let raw = json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select",
         "currentValue": "auto",
         "options": [{"value": "auto", "name": "auto",
                      "description": "Automatically approve tool calls"},
                     {"value": "approve", "name": "approve",
                      "description": "Ask before every tool call"}]}
    ]});
    let opts = config_options_from(&raw);
    assert_eq!(opts.len(), 1, "the `id` spelling must parse");
    assert_eq!(opts[0].config_id, "mode");
    assert_eq!(opts[0].current_value.as_deref(), Some("auto"));
    assert_eq!(opts[0].options.len(), 2);
}

/// And the older spelling has to keep working, because which server a
/// phone reaches is not this crate's choice.
#[test]
fn the_older_config_id_spelling_still_parses() {
    let raw = json!({"configOptions": [
        {"configId": "mode", "name": "Mode", "type": "select", "currentValue": "auto"}
    ]});
    let opts = config_options_from(&raw);
    assert_eq!(opts.len(), 1);
    assert_eq!(opts[0].config_id, "mode");
}

#[test]
fn missing_config_options_is_an_empty_set() {
    assert!(config_options_from(&json!({"sessionId": "x"})).is_empty());
}
