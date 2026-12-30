use super::{feature_app, SET_CONFIG};
use serde_json::{json, Value};

const FIRST: &str = "Local reasoning model for project reviews — standard";
const SECOND: &str = "Local reasoning model for project reviews — extended";
const SHEET: &str = r#"data-session-settings="true""#;

fn models(current: &str) -> Value {
    json!({"configOptions":[{
        "id":"model", "name":"Model", "type":"select", "currentValue":current,
        "options":[{"value":"local/a","name":FIRST},{"value":"local/b","name":SECOND}]
    }]})
}

#[test]
fn session_settings_distinguishes_long_model_names_and_sends_the_selected_id() {
    let mut app = feature_app();
    let mut load = app.hold("session/load");
    app.tap("", "A");
    assert_eq!(app.received(&mut load)["sessionId"], "A");
    app.reply(load, Ok(models("local/a")));
    assert!(app.wait_for(FIRST));

    app.tap("", "Session settings");
    assert_eq!(app.visible_count("Session settings", FIRST), 1);
    assert_eq!(app.visible_count("Session settings", SHEET), 1);
    app.tap("Session settings", "Model");
    assert_eq!(app.visible_count("Model", SHEET), 1);
    assert_eq!(app.visible_count("Model", FIRST), 1);
    let mut choice = app.hold(SET_CONFIG);
    app.tap("Model", SECOND);
    assert_eq!(
        app.received(&mut choice),
        json!({"sessionId":"A","configId":"model","type":"id","value":"local/b"})
    );
    app.reply(choice, Ok(models("local/b")));
    assert!(app.wait_for(SECOND));
    assert_eq!(app.visible_count("Session settings", SECOND), 1);
    assert_eq!(app.calls(SET_CONFIG).len(), 1);
    drop(app);
}
