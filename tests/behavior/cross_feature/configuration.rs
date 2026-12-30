use super::{feature_app, Journey, SET_CONFIG};
use serde_json::json;

fn config_options(model: &str, mode: &str) -> serde_json::Value {
    json!({"configOptions":[
        {"id":"provider","name":"Provider","type":"select","currentValue":"anthropic",
         "options":[{"value":"anthropic","name":"Anthropic"},{"value":"local/v2","name":"Local"}]},
        {"id":"thinking_effort","name":"Thinking effort","type":"select","currentValue":"low",
         "options":[{"value":"low","name":"Low"},{"value":"high","name":"High"}]},
        {"id":"model","name":"Model","type":"select","currentValue":model,
         "options":[{"value":"sonnet","name":"sonnet"},{"value":"opus","name":"opus"}]},
        {"id":"mode","name":"Mode","type":"select","currentValue":mode,
         "options":[{"value":"auto","name":"Auto"},{"value":"approve","name":"Approve"},
                    {"value":"chat","name":"Chat"}]}
    ]})
}

fn load_config(app: &mut Journey, session: &str, model: &str) {
    let mut load = app.hold("session/load");
    app.tap("", session);
    assert_eq!(app.received(&mut load)["sessionId"], session);
    app.reply(load, Ok(config_options(model, "auto")));
    assert!(app.wait_for(model));
    assert!(app.visible("Auto"));
}

fn choose_mode(
    app: &mut Journey,
    session: &str,
    label: &str,
    value: &str,
) -> crate::serverkit::ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Mode");
    app.tap("", label);
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":session,"configId":"mode","type":"id","value":value})
    );
    choice
}

#[test]
fn late_config_preserves_newer_selection() {
    let mut app = feature_app();
    load_config(&mut app, "A", "opus");
    let first = choose_mode(&mut app, "A", "Approve", "approve");
    app.reply(first, Ok(config_options("opus", "approve")));
    assert!(app.wait_for("Approve"));

    let late = choose_mode(&mut app, "A", "Chat", "chat");
    app.open_chats();
    load_config(&mut app, "B", "sonnet");
    app.push_config("A", config_options("opus", "chat"));
    app.reply(late, Ok(config_options("opus", "chat")));
    assert!(app.visible("sonnet"));
    assert!(app.visible("Auto"));

    let older = choose_mode(&mut app, "B", "Approve", "approve");
    let newer = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(newer, Ok(config_options("sonnet", "chat")));
    assert!(app.wait_for("Chat"));
    app.push_config("B", config_options("sonnet", "approve"));
    app.reply(older, Ok(config_options("sonnet", "approve")));
    assert!(app.visible("Chat"));

    app.push_config("A", config_options("opus", "approve"));
    assert!(app.wait_for("Approve"));
    assert!(app.visible("opus"));
    assert_eq!(app.calls(SET_CONFIG).len(), 4);
}

fn choose_model(app: &mut Journey) -> crate::serverkit::ReplyGate {
    choose_session_model(app, "B")
}

fn choose_session_model(app: &mut Journey, session: &str) -> crate::serverkit::ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Model");
    app.tap("", "Opus");
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":session,"configId":"model","type":"id","value":"opus"})
    );
    app.tap("", "class=\"modal-backdrop\"");
    choice
}

#[test]
fn independent_option_replies_do_not_rollback_a_newer_choice() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("sonnet", "chat")));
    assert!(app.wait_for("Chat"));
    app.reply(model, Ok(config_options("opus", "auto")));
    assert!(app.visible("opus"));
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_timeout_reads_effective_model_once_without_replay() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    app.type_text("Message goose…", "unsent text");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    assert!(app.visible("sonnet"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"anthropic","modelId":"opus","messageCount":0}}})),
    );
    assert!(app.wait_for("opus"));
    app.reply(model, Ok(config_options("sonnet", "chat")));
    assert!(app.visible("opus"));
    assert!(app.visible("Auto"));
    assert_eq!(app.draft(), "unsent text");
    assert_eq!(app.calls("session/load").len(), 1);
    assert_eq!(app.calls("_goose/unstable/session/info").len(), 1);
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[test]
fn config_timeout_leaves_missing_mode_unconfirmed_until_a_fresh_choice() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let old = choose_mode(&mut app, "B", "Approve", "approve");
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"anthropic","modelId":"sonnet","messageCount":0}}})),
    );
    assert!(app.visible("Auto"));
    assert!(app.visible("Mode change unconfirmed"));
    let fresh = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(fresh, Ok(config_options("sonnet", "chat")));
    app.reply(old, Ok(config_options("sonnet", "approve")));
    assert!(app.visible("Chat"));
    assert!(!app.visible("Mode change unconfirmed"));
    assert_eq!(app.calls(SET_CONFIG).len(), 2);
}

#[test]
fn config_timeout_read_cannot_rollback_a_fresh_snapshot() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("opus", "chat")));
    assert!(app.wait_for("opus"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"anthropic","modelId":"sonnet","messageCount":0}}})),
    );
    app.reply(model, Ok(config_options("sonnet", "auto")));
    assert!(app.visible("opus"));
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_timeout_recovers_a_providers_selected_model_before_the_next_turn() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let mut provider = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Provider");
    app.tap("", "Local");
    assert_eq!(
        app.received(&mut provider),
        json!({"sessionId":"B","configId":"provider","value":"local/v2","type":"id"})
    );
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
        "_meta":{"providerId":"local/v2","modelId":"local-model","messageCount":0}}})),
    );
    assert!(app.visible("Local"));
    assert!(app.visible("local-model"));
    let mut effort = app.hold(SET_CONFIG);
    app.tap("", "Thinking effort");
    app.tap("", "High");
    assert_eq!(
        app.received(&mut effort),
        json!({"sessionId":"B","configId":"thinking_effort","value":"high","type":"id"})
    );
    app.reply(
        effort,
        Err(json!({"code":-32602,"message":"Invalid params","data":"unsupported effort"})),
    );
    assert!(app.wait_for("Could not switch: unsupported effort"));
    assert!(app.visible("Low"));
    app.tap("", "class=\"modal-backdrop\"");
    app.reply(provider, Ok(config_options("sonnet", "auto")));
    app.type_text("Message goose…", "check");
    let mut turn = app.hold("session/prompt");
    app.tap("", "Send");
    assert_eq!(
        app.received(&mut turn),
        json!({"sessionId":"B",
        "prompt":[{"type":"text","text":"check"}]})
    );
    app.release_and_wait(turn);
    assert_eq!(app.calls(SET_CONFIG).len(), 2);
}

#[test]
fn config_timeout_late_notification_and_reply_cannot_replace_a_newer_selection() {
    for navigate in [false, true] {
        let mut app = feature_app();
        load_config(&mut app, "A", "opus");
        let old = choose_mode(&mut app, "A", "Approve", "approve");
        let mut read = app.hold("session/info");
        app.advance_config_deadline();
        assert_eq!(app.received(&mut read), json!({"sessionId":"A"}));
        app.reply(
            read,
            Ok(json!({"session":{"sessionId":"A","cwd":"/demo/A",
            "_meta":{"providerId":"anthropic","modelId":"opus","messageCount":0}}})),
        );
        if navigate {
            app.open_chats();
            load_config(&mut app, "B", "sonnet");
        }
        let (session, model) = if navigate {
            ("B", "sonnet")
        } else {
            ("A", "opus")
        };
        let fresh = choose_mode(&mut app, session, "Chat", "chat");
        app.push_config(session, config_options(model, "chat"));
        app.reply(fresh, Ok(config_options(model, "chat")));
        assert!(app.visible("Chat"));
        app.push_config("A", config_options("opus", "approve"));
        app.reply(old, Ok(config_options("opus", "approve")));
        assert!(
            app.visible("Chat"),
            "late notification, navigate={navigate}"
        );
        assert!(app.visible(model));
        app.push_config("A", config_options("opus", "auto"));
        assert!(app.wait_for("Auto"));
        assert_eq!(app.calls(SET_CONFIG).len(), 2);
    }
}

fn refuse_mode(app: &mut Journey, gate: crate::serverkit::ReplyGate) {
    app.reply(
        gate,
        Err(json!({"code":-32602,"message":"Invalid params","data":"unsupported mode"})),
    );
    assert!(app.visible("Could not switch: unsupported mode"));
}

fn choose_provider(app: &mut Journey) -> crate::serverkit::ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Provider");
    app.tap("", "Local");
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":"B","configId":"provider","type":"id","value":"local/v2"})
    );
    app.tap("", "class=\"modal-backdrop\"");
    choice
}

fn local_options() -> serde_json::Value {
    let mut options = config_options("local-model", "auto");
    options["configOptions"][0]["currentValue"] = json!("local/v2");
    options["configOptions"][1]["currentValue"] = json!("high");
    options
}

#[test]
fn config_push_does_not_retire_an_open_chats_pending_choice() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let choice = choose_mode(&mut app, "B", "Chat", "chat");
    app.push_config("A", config_options("opus", "auto"));
    assert!(app.visible("opus"));
    app.push_config("B", config_options("opus", "chat"));
    app.reply(choice, Ok(config_options("opus", "chat")));
    assert!(app.visible("Chat"));
    let refused = choose_mode(&mut app, "B", "Approve", "approve");
    app.push_config("A", config_options("sonnet", "chat"));
    refuse_mode(&mut app, refused);
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_push_does_not_silence_a_timeout_or_cancel_its_read() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let choice = choose_model(&mut app);
    app.push_config("A", config_options("sonnet", "approve"));
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.push_config("A", config_options("sonnet", "chat"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","_meta":{"modelId":"opus"}}})),
    );
    assert!(app.visible("opus"));
    assert!(app.visible("Chat"));
    app.reply(choice, Ok(config_options("opus", "auto")));
    assert!(app.visible("Chat"));
    drop(app);
}

#[test]
fn config_refusal_preserves_the_last_successful_choice() {
    for refused_first in [false, true] {
        let mut app = feature_app();
        load_config(&mut app, "B", "sonnet");
        let accepted = choose_mode(&mut app, "B", "Approve", "approve");
        let refused = choose_mode(&mut app, "B", "Chat", "chat");
        let confirm = |app: &mut Journey| {
            app.push_config("B", config_options("sonnet", "approve"));
            app.reply(accepted, Ok(config_options("sonnet", "approve")));
        };
        if refused_first {
            refuse_mode(&mut app, refused);
            confirm(&mut app);
        } else {
            confirm(&mut app);
            refuse_mode(&mut app, refused);
        }
        assert!(app.visible("Approve"));
        drop(app);
    }
}

#[test]
fn config_provider_refreshes_the_model_and_effort_despite_a_refused_mode() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let provider = choose_provider(&mut app);
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    refuse_mode(&mut app, mode);
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("local-model"));
    assert!(app.visible("High"));
    assert!(app.visible("Auto"));
    drop(app);
}

#[test]
fn config_provider_timeout_recovers_model_even_after_a_refused_mode() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let provider = choose_provider(&mut app);
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    refuse_mode(&mut app, mode);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B",
        "_meta":{"providerId":"local/v2","modelId":"local-model"}}})),
    );
    assert!(app.visible("local-model"));
    assert!(app.visible("Thinking effort change unconfirmed"));
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("Auto"));
    drop(app);
}

#[test]
fn config_model_reply_cannot_overwrite_a_newer_providers_selection() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let provider = choose_provider(&mut app);
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("local-model"));
    app.reply(model, Ok(config_options("opus", "auto")));
    assert!(app.visible("local-model"));
    assert!(app.visible("High"));
    drop(app);
}

#[test]
fn config_delayed_notification_after_rpc_cannot_replace_a_different_chat() {
    let mut app = feature_app();
    load_config(&mut app, "A", "opus");
    let choice = choose_mode(&mut app, "A", "Chat", "chat");
    app.open_chats();
    load_config(&mut app, "B", "sonnet");
    app.reply(choice, Ok(config_options("opus", "chat")));
    app.push_config("A", config_options("opus", "chat"));
    assert!(app.visible("sonnet"));
    assert!(app.visible("Auto"));
    app.push_config("A", config_options("opus", "approve"));
    assert!(app.visible("Approve"));
    drop(app);
}

#[test]
fn config_loading_a_chat_does_not_offer_the_previous_chats_choices() {
    for response in [
        Ok(json!({})),
        Err(json!({"code":-32000,"message":"load failed"})),
    ] {
        let mut app = feature_app();
        load_config(&mut app, "A", "opus");
        app.open_chats();
        let mut load = app.hold("session/load");
        app.tap("", "B");
        assert_eq!(app.received(&mut load)["sessionId"], "B");
        assert!(!app.visible("opus"));
        assert_eq!(app.visible_count("", "Mode"), 0);
        app.reply(load, response);
        assert!(!app.visible("opus"));
        assert_eq!(app.visible_count("", "Mode"), 0);
        assert_eq!(app.calls(SET_CONFIG).len(), 0);
    }
}

#[test]
fn config_held_load_cannot_replace_a_confirmed_selection() {
    let mut app = feature_app();
    let mut load = app.hold("session/load");
    app.tap("", "B");
    assert_eq!(app.received(&mut load)["sessionId"], "B");
    app.push_config("B", config_options("sonnet", "auto"));
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("sonnet", "chat")));
    assert!(app.visible("Chat"));
    app.reply(load, Ok(config_options("opus", "auto")));
    assert!(app.visible("Chat"));
    assert!(app.visible("sonnet"));
    drop(app);
}

#[test]
fn config_recovered_provider_model_survives_an_older_timed_out_models_notification() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","_meta":{"modelId":"sonnet"}}})),
    );
    let provider = choose_provider(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read), json!({"sessionId":"B"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B",
        "_meta":{"providerId":"local/v2","modelId":"local-model"}}})),
    );
    assert!(app.visible("local-model"));
    app.push_config("B", config_options("opus", "auto"));
    app.reply(model, Ok(config_options("opus", "auto")));
    assert!(app.visible("local-model"));
    app.push_config("B", local_options());
    app.reply(provider, Ok(local_options()));
    assert!(app.visible("High"));
    assert!(!app.visible("Thinking effort change unconfirmed"));
    drop(app);
}

#[test]
fn config_unrelated_model_update_that_keeps_the_mode_is_not_a_mode_echo() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let mode = choose_mode(&mut app, "B", "Chat", "chat");
    app.reply(mode, Ok(config_options("sonnet", "chat")));
    assert!(app.visible("Chat"));
    app.push_config("B", config_options("opus", "chat"));
    assert!(app.visible("opus"));
    drop(app);
}

#[test]
fn config_effort_choices_update_does_not_consume_a_delayed_mode_notification() {
    let mut app = feature_app();
    load_config(&mut app, "A", "opus");
    let mode = choose_mode(&mut app, "A", "Chat", "chat");
    app.reply(mode, Ok(config_options("opus", "chat")));
    assert!(app.visible("Chat"));
    app.open_chats();
    load_config(&mut app, "B", "sonnet");

    // Goose can independently refresh effort support without changing
    // any of the selected values in the earlier RPC's snapshot.
    let mut updated = config_options("opus", "chat");
    updated["configOptions"][1]["options"] = json!([
        {"value":"low","name":"Low"}, {"value":"medium","name":"Medium"}
    ]);
    app.push_config("A", updated);
    app.tap("", "Session settings");
    app.tap("", "Thinking effort");
    assert!(app.visible("Medium"));
    assert!(!app.visible("High"));
    app.push_config("A", config_options("opus", "chat"));
    assert!(app.visible("Medium"));
    assert!(!app.visible("High"));
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
}

#[test]
fn a_new_chat_retires_the_previous_model_timeout_before_its_first_send() {
    let mut app = feature_app();
    load_config(&mut app, "B", "sonnet");
    let model = choose_model(&mut app);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read)["sessionId"], "B");
    assert!(app.visible("Model change unconfirmed"));
    let mut create = app.hold("session/new");
    app.tap("", "New chat");
    app.received(&mut create);
    let mut options = config_options("sonnet", "auto");
    options["sessionId"] = json!("fresh");
    app.reply(create, Ok(options));
    assert!(!app.visible("Model change unconfirmed"));
    app.type_text("Message goose…", "first");
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"B","cwd":"/demo/B",
            "_meta":{"modelId":"opus"}}})),
    );
    app.reply(model, Ok(config_options("opus", "chat")));
    assert!(app.visible("sonnet"));
    assert!(app.visible("Auto"));
    assert_eq!(app.draft(), "first");
    assert!(app.calls("session/prompt").is_empty());
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    assert_eq!(
        app.received(&mut prompt),
        json!({"sessionId":"fresh","prompt":[{"type":"text","text":"first"}]})
    );
    app.reply(prompt, Ok(json!({"stopReason":"end_turn"})));
    assert_eq!(app.calls("session/prompt").len(), 1);
}

#[test]
fn a_new_chats_model_choice_keeps_the_first_prompt_editable_until_send() {
    for accepted in [true, false] {
        let mut app = feature_app();
        let mut create = app.hold("session/new");
        app.tap("", "New chat");
        app.received(&mut create);
        let mut options = config_options("sonnet", "auto");
        options["sessionId"] = json!("fresh");
        app.reply(create, Ok(options));
        app.type_text("Message goose…", "first");
        let selection = choose_session_model(&mut app, "fresh");
        if accepted {
            app.reply(selection, Ok(config_options("opus", "auto")));
            assert!(app.wait_for("opus"));
        } else {
            app.reply(
                selection,
                Err(json!({"code":-32602,"message":"Invalid params","data":"unknown model"})),
            );
            assert!(app.wait_for("Could not switch: unknown model"));
            assert!(app.visible("sonnet"));
        }
        assert_eq!(app.draft(), "first");
        assert!(app.calls("session/prompt").is_empty());
        let mut prompt = app.hold("session/prompt");
        app.tap("", "Send");
        assert_eq!(
            app.received(&mut prompt),
            json!({"sessionId":"fresh","prompt":[{"type":"text","text":"first"}]})
        );
        app.reply(prompt, Ok(json!({"stopReason":"end_turn"})));
        assert_eq!(app.calls(SET_CONFIG).len(), 1);
        assert_eq!(app.calls("session/prompt").len(), 1);
    }
}
