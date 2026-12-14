use super::{desktop_app, model_refused, open_first_chat, Journey};
use crate::{serverkit::ReplyGate, support::chat_start::model_reply};
use serde_json::{json, Value};

const SET_CONFIG: &str = "session/set_config_option";
const INFO: &str = "_goose/unstable/session/info";

fn session_with_models() -> Value {
    json!({"sessionId":"s_new","configOptions":[{
        "id":"model","name":"Model","type":"select","currentValue":"default",
        "options":[{"value":"default","name":"default"},{"value":"picked","name":"picked"},
                   {"value":"newer","name":"newer"}]
    }]})
}

fn open_second(app: &mut Journey) {
    app.tap("second", "second");
    assert!(app.wait_for("second model"));
    app.type_text("Message goose…", "B");
}

fn start_first_prompt(app: &mut Journey, navigate_during_creation: bool) -> ReplyGate {
    let mut creation = app.hold("session/new");
    let mut selection = app.hold(SET_CONFIG);
    app.tap("", "Start a chat");
    app.received(&mut creation);
    if navigate_during_creation {
        open_second(app);
    }
    app.reply(creation, Ok(session_with_models()));
    assert_eq!(
        app.received(&mut selection),
        json!({"sessionId":"s_new","configId":"model","type":"id","value":"picked"})
    );
    assert!(app.calls("session/prompt").is_empty());
    selection
}

fn assert_first_prompt(app: &Journey) {
    assert_eq!(
        app.calls("session/prompt"),
        [json!({"sessionId":"s_new","prompt":[{"type":"text","text":"keep me"}]})]
    );
}

fn check_navigation(navigate_during_creation: bool) {
    for response in [Ok(model_reply("picked")), model_refused()] {
        let mut app = desktop_app();
        let selection = start_first_prompt(&mut app, navigate_during_creation);
        if !navigate_during_creation {
            open_second(&mut app);
        }
        if response.is_ok() {
            app.push_config("s_new", model_reply("picked"));
            assert!(app.visible("second model"));
            assert_eq!(app.draft(), "B");
        }
        let mut prompt = app.hold("session/prompt");
        app.reply(selection, response);
        assert_eq!(app.received(&mut prompt)["sessionId"], "s_new");
        app.release_and_wait(prompt);
        assert_first_prompt(&app);
        assert!(app.visible("second model"));
        assert_eq!(app.draft(), "B");
        app.push_config("s_new", model_reply("agent choice"));
        assert!(app.visible("agent choice"));
        assert_eq!(app.draft(), "B");
        assert_eq!(app.calls(SET_CONFIG).len(), 1);
    }
}

#[test]
fn opening_another_chat_during_model_selection_keeps_its_settings() {
    check_navigation(false);
}

#[test]
fn opening_another_chat_during_creation_keeps_its_settings() {
    check_navigation(true);
}

fn choose_newer(app: &mut Journey, session: &str) -> ReplyGate {
    let mut choice = app.hold(SET_CONFIG);
    app.tap("", "Session settings");
    app.tap("", "Model");
    app.tap("", "Newer");
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":session,"configId":"model","type":"id","value":"newer"})
    );
    app.tap("", r#"class="modal-backdrop""#);
    choice
}

#[test]
fn a_newer_model_choice_survives_the_first_reply_without_losing_the_prompt() {
    let mut app = desktop_app();
    let selection = start_first_prompt(&mut app, false);
    let newer = choose_newer(&mut app, "s_new");
    app.reply(newer, Ok(model_reply("newer")));
    assert!(app.visible("newer"));
    let mut prompt = app.hold("session/prompt");
    app.reply(selection, Ok(model_reply("picked")));
    app.received(&mut prompt);
    app.release_and_wait(prompt);
    assert!(app.visible("newer"));
    assert_first_prompt(&app);
    assert_eq!(app.calls(SET_CONFIG).len(), 2);
    drop(app);
}

#[test]
fn first_model_timeout_confirms_the_saved_model_and_returns_one_unsent_message() {
    let mut app = desktop_app();
    let selection = start_first_prompt(&mut app, false);
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    app.round_trip();
    assert_eq!(app.draft(), "keep me");
    assert!(app.visible("Model change unconfirmed"));
    assert_eq!(app.received(&mut read), json!({"sessionId":"s_new"}));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"s_new","cwd":"/demo",
        "_meta":{"modelId":"picked","messageCount":0}}})),
    );
    assert!(app.visible("picked"));
    assert!(!app.visible("Model change unconfirmed"));
    app.reply(selection, Ok(model_reply("default")));
    assert!(app.visible("picked"));
    assert_eq!(app.draft(), "keep me");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert!(app.calls("session/prompt").is_empty());
    let mut prompt = app.hold("session/prompt");
    app.tap("", "Send");
    app.received(&mut prompt);
    app.release_and_wait(prompt);
    assert_first_prompt(&app);
    assert_eq!(app.draft(), "");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert_eq!(app.calls(INFO).len(), 1);
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
    assert_eq!(app.calls("session/new").len(), 1);
    assert!(app.calls("session/load").is_empty());
    drop(app);
}

#[test]
fn a_background_timeout_leaves_one_recoverable_message_only_in_its_own_chat() {
    let mut app = desktop_app();
    let selection = start_first_prompt(&mut app, true);
    app.advance_config_deadline();
    app.round_trip();
    app.push_config("s_new", model_reply("picked"));
    app.reply(selection, Ok(model_reply("picked")));
    assert!(app.visible("second model"));
    assert_eq!(app.draft(), "B");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert!(app.calls(INFO).is_empty());
    assert_eq!(app.calls("session/load").len(), 1);
    open_first_chat(&mut app);
    app.tap("", "Restore unsent message");
    assert_eq!(app.draft(), "keep me");
    assert_eq!(app.visible_count("", "Restore unsent message"), 0);
    assert_eq!(app.calls("session/load").len(), 2);
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[test]
fn a_new_chat_retires_unconfirmed_settings_from_the_previous_chat() {
    let mut app = desktop_app();
    let mut load = app.hold("session/load");
    app.tap("second", "second");
    app.received(&mut load);
    let mut options = session_with_models();
    options["sessionId"] = json!("second");
    app.reply(load, Ok(options));
    let selection = choose_newer(&mut app, "second");
    let mut read = app.hold("session/info");
    app.advance_config_deadline();
    assert_eq!(app.received(&mut read)["sessionId"], "second");
    assert!(app.visible("Model change unconfirmed"));
    let mut creation = app.hold("session/new");
    app.tap("", r#"title="New chat""#);
    app.received(&mut creation);
    app.reply(creation, Ok(session_with_models()));
    assert!(!app.visible("Model change unconfirmed"));
    app.reply(
        read,
        Ok(json!({"session":{"sessionId":"second","cwd":"/demo",
        "_meta":{"modelId":"newer"}}})),
    );
    app.reply(selection, Ok(model_reply("newer")));
    assert!(app.visible("default"));
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}

#[test]
fn a_retired_first_reply_only_filters_its_matching_notification() {
    let mut app = desktop_app();
    let selection = start_first_prompt(&mut app, false);
    app.tap("", "More");
    app.tap("", "Delete chat");
    let mut delete = app.hold("session/delete");
    app.tap("Delete this chat?", "Delete");
    assert_eq!(app.received(&mut delete)["sessionId"], "s_new");
    app.release_and_wait(delete);
    open_second(&mut app);
    app.reply(selection, Ok(model_reply("picked")));
    assert!(app.visible("second model"));

    // A completed write can only explain a matching snapshot. A later
    // catalogue update with the same selected ID must still reach the chip.
    let mut independent = model_reply("picked");
    independent["configOptions"][0]["options"][0]["name"] = json!("agent choice");
    app.push_config("s_new", independent);
    assert!(app.visible("agent choice"));
    app.push_config("s_new", model_reply("picked"));
    assert!(app.visible("agent choice"));
    assert_eq!(app.draft(), "B");
    assert!(app.calls("session/prompt").is_empty());
    drop(app);
}
