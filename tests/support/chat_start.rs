use super::{serverkit, Journey};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use super::{testkit, Mounted};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use dioxus::prelude::*;
use serde_json::{json, Value};

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn desktop() -> Element {
    let ctx = crate::state::use_app_ctx();
    let destination = crate::nav::current(&ctx);
    let detail = (destination.detail)(&ctx);
    rsx! {
        if destination.id == "chats" {
            crate::views::sessions::SessionsView {}
            if detail.is_none() {
                crate::shell::Home { plane: crate::nav::Plane::Chat }
            }
        }
        if let Some(detail) = detail {
            {detail.view}
        }
        if let Some(message) = (ctx.toast)() {
            div { class:"toast", "{message}" }
        }
    }
}

fn chat_start(method: &str, params: &Value) -> serverkit::Reply {
    match serverkit::short(method) {
        "config/read" if params["key"] == "GOOSE_MODEL" => {
            serverkit::ok(json!({"value":"default"}))
        }
        "config/read" => serverkit::ok(json!({"value":"demo"})),
        "providers/list" => serverkit::ok(json!({"entries":[
            {"providerId":"demo","providerName":"Demo","configured":true,"defaultModel":"default",
             "models":[{"id":"default","name":"default"},{"id":"picked","name":"picked"}]}
        ]})),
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

pub(crate) fn model_reply(model: &str) -> Value {
    json!({"configOptions":[{
        "id":"model","type":"select","name":"Model","currentValue":model,
        "options":[{"value":model,"name":model}]
    }]})
}

impl Journey {
    pub(crate) fn chat_start() -> Self {
        Self::mount(Some(chat_start))
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn desktop_home() -> Self {
        let prefix = testkit::mount_prefix();
        let screen = testkit::in_storage_scope(&prefix, || Mounted::mount(|_| {}, desktop));
        let server = serverkit::serve(screen.runtime(), chat_start);
        Self {
            screen,
            server,
            prefix,
            code: false,
            code_completed: tokio::sync::broadcast::channel(1).0,
        }
    }
}
