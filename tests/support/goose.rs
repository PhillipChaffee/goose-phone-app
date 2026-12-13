use crate::serverkit::{ok, Reply};
use serde_json::{json, Value};

pub(super) fn sessions(method: &str, params: &Value) -> Reply {
    let row = |id: &str| json!({"sessionId":id,"title":id,"cwd":format!("/demo/{id}")});
    match method {
        "session/new" => ok(json!({"sessionId":"created"})),
        "session/list" if params["cursor"] == "older" => {
            ok(json!({"sessions":[row("C"),row("D")]}))
        }
        "session/list" => match params["_meta"]["query"].as_str() {
            Some("deploy") => ok(json!({"sessions":[row("Stale")]})),
            Some("rollback") => ok(json!({"sessions":[row("Recent"),row("Earlier")]})),
            Some(_) => ok(json!({"sessions":[]})),
            None => ok(json!({"sessions":[row("A"),row("B")],"nextCursor":"older"})),
        },
        _ => ok(json!({})),
    }
}

pub(super) fn read_only(method: &str, params: &Value) -> Reply {
    if method == "session/delete" {
        crate::serverkit::rpc_error(-32000, "read-only session store")
    } else {
        sessions(method, params)
    }
}
