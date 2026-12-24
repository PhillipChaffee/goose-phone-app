use super::{serverkit, Journey};
use serde_json::{json, Value};

fn chat_start(method: &str, params: &Value) -> serverkit::Reply {
    match serverkit::short(method) {
        "session/list" => serverkit::ok(json!({"sessions":[
            {"sessionId":"original","title":"original","cwd":"/demo"},
            {"sessionId":"second","title":"second","cwd":"/demo"}
        ]})),
        "session/load" => serverkit::ok(model_reply("second model")),
        "session/new" => serverkit::ok(json!({"sessionId":"s_new"})),
        "session/prompt" => serverkit::ok(json!({"stopReason":"end_turn"})),
        _ => super::replies::features(method, params),
    }
}

fn model_reply(model: &str) -> Value {
    json!({"configOptions":[{
        "id":"model","type":"select","name":"Model","currentValue":model,
        "options":[{"value":model,"name":model}]
    }]})
}

impl Journey {
    pub(crate) fn chat_start() -> Self {
        Self::mount(Some(chat_start))
    }
}
