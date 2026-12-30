use serde_json::{json, Value};

use crate::state::{now, Part, State, Tool};
use crate::{turn, wire};

pub(crate) enum Reply {
    Json(u16, Value),
    DelayedHistory(Value),
    Events(String),
}

pub(crate) fn manager(state: &mut State, method: &str, path: &str, body: &Value) -> Option<Reply> {
    let rest = path.strip_prefix("/api/")?;
    let (rest, _query) = rest.split_once('?').unwrap_or((rest, ""));
    let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();

    Some(match (method, parts.as_slice()) {
        ("GET", ["health"]) => Reply::Json(
            200,
            json!({
                "ok": true,
                "engine": "mock",
                "chats": state.chats.len(),
                "active": state.chats.iter().filter(|c| c.status == "running").count(),
                "max_active": 4,
            }),
        ),

        ("GET", ["repos"]) => Reply::Json(
            200,
            json!({ "repos": state.repos.iter().map(wire::repo).collect::<Vec<_>>() }),
        ),

        ("GET", ["repos", name, "branches"]) => {
            let name = percent_decode(name);
            match state.repos.iter().find(|r| r.name == name) {
                Some(r) => Reply::Json(200, wire::branches(r)),
                None => Reply::Json(404, json!({ "status": "unknown repo" })),
            }
        }

        ("GET", ["chats"]) => Reply::Json(200, chat_index(state)),

        ("GET", ["pulls"]) => Reply::Json(200, all_pulls(state)),

        ("POST", ["chats"]) => {
            let repo = body.get("repo").and_then(Value::as_str).unwrap_or("");
            let task = body.get("task").and_then(Value::as_str).unwrap_or("");
            let base = body.get("base").and_then(Value::as_str).unwrap_or("main");
            let model = body.get("model").and_then(Value::as_str);
            let chat = crate::state::new_chat(repo, task, base, model);
            let made = wire::chat(&chat);
            state.chats.push(chat);
            Reply::Json(201, made)
        }

        ("POST", [id, "wake"]) if parts.first() == Some(&"chats") => unreachable(id),
        ("POST", ["chats", id, "wake"]) => {
            if let Some(c) = state.chat_mut(id) {
                c.status = "running".to_owned();
                c.last_active = now();
            }
            Reply::Json(200, json!({ "status": "woken" }))
        }

        ("POST", ["chats", id, "stop"]) => {
            if let Some(c) = state.chat_mut(id) {
                c.status = "stopped".to_owned();
            }
            state.pending.remove(*id);
            Reply::Json(200, json!({ "status": "stopped" }))
        }

        ("DELETE", ["chats", id]) => {
            state.chats.retain(|c| c.id != *id);
            state.pending.remove(*id);
            Reply::Json(200, json!({ "status": "deleted", "volume": "purged" }))
        }

        ("GET", ["chats", id, "pulls"]) => {
            let pulls = state
                .chat(id)
                .map(|c| c.pulls.iter().map(wire::pull).collect::<Vec<_>>())
                .unwrap_or_default();
            Reply::Json(200, json!({ "pulls": pulls }))
        }

        ("POST", ["chats", chat_id, "pulls", number, "merge"]) => {
            let pull_number: u64 = number.parse().unwrap_or(0);
            let merged = state.chat_mut(chat_id).and_then(|chat| {
                let pull_request = chat
                    .pulls
                    .iter_mut()
                    .find(|pull_request| pull_request.number == pull_number)?;
                pull_request.state = "merged".to_owned();
                Some(wire::pull(pull_request))
            });
            match merged {
                Some(pull) => Reply::Json(
                    200,
                    json!({ "merged": true, "sha": "9f2c1ad3b7e40f1c2d5a8e6b09", "pull": pull }),
                ),
                None => Reply::Json(404, json!({ "status": "unknown pull" })),
            }
        }

        ("GET", ["permissions"]) => {
            let mut all = Vec::new();
            for c in &state.chats {
                for a in &c.asks {
                    all.push(wire::ask_with_chat(&c.id, &c.session.id, a));
                }
            }
            Reply::Json(
                200,
                json!({ "permissions": all, "unreachable": state.unreachable }),
            )
        }

        _ => return None,
    })
}

pub(crate) fn chat_server(
    state: &mut State,
    method: &str,
    path: &str,
    body: &Value,
) -> Option<Reply> {
    let rest = path.strip_prefix("/chat/")?;
    let (rest, _query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    let chat_id = parts.remove(0).to_owned();

    if state.chat(&chat_id).is_none() {
        return Some(Reply::Json(404, json!({ "status": "unknown chat" })));
    }

    Some(match (method, parts.as_slice()) {
        ("GET", ["config"]) => Reply::Json(
            200,
            json!({
                "$schema": "https://opencode.ai/config.json",
                "model": state.chat(&chat_id).and_then(|c| c.model.clone()),
            }),
        ),

        ("GET", ["config", "providers"]) => Reply::Json(200, wire::providers()),
        ("GET", ["provider"]) => {
            let mut v = wire::providers();
            let all = v["providers"].take();
            Reply::Json(
                200,
                json!({ "all": all, "default": {}, "connected": ["opencode"] }),
            )
        }

        ("GET", ["agent"]) => Reply::Json(200, wire::agents()),

        ("GET", ["session"]) => {
            let c = state.chat(&chat_id)?;
            Reply::Json(200, json!([wire::session(c, &c.session)]))
        }

        ("POST", ["session"]) => {
            let c = state.chat(&chat_id)?;
            Reply::Json(200, wire::session(c, &c.session))
        }

        ("GET", ["session", session_id, "message"]) => {
            let session = &mut state.chat_mut(&chat_id)?.session;
            let refresh = session.id == *session_id && crate::workload::refresh_history(session);
            let msgs = session
                .messages
                .iter()
                .map(|m| wire::message(&session.id, m))
                .collect::<Vec<_>>();
            if refresh {
                Reply::DelayedHistory(Value::Array(msgs))
            } else {
                Reply::Json(200, Value::Array(msgs))
            }
        }

        ("POST", ["session", _sid, "prompt_async"]) => {
            turn::start(state, &chat_id, body);
            Reply::Json(200, json!({}))
        }

        ("POST", ["session", _sid, "abort"]) => {
            state.pending.remove(&chat_id);
            Reply::Json(200, json!({}))
        }

        ("GET", ["session", _sid, "diff"]) => {
            let c = state.chat(&chat_id)?;
            Reply::Json(
                200,
                json!(c.diff.iter().map(wire::file_diff).collect::<Vec<_>>()),
            )
        }

        ("GET", ["permission"]) => {
            let c = state.chat(&chat_id)?;
            Reply::Json(
                200,
                json!(c
                    .asks
                    .iter()
                    .map(|a| wire::ask(&c.session.id, a))
                    .collect::<Vec<_>>()),
            )
        }

        ("POST", ["session", _sid, "permissions", ask_id]) => {
            turn::answer(state, chat_id, ask_id, body);
            Reply::Json(200, json!({}))
        }

        ("GET", ["event"]) => Reply::Events(chat_id),

        _ => return None,
    })
}

fn chat_index(state: &State) -> Value {
    let mut chats = state.chats.clone();
    chats.sort_by(|a, b| b.last_active.total_cmp(&a.last_active));
    json!({
        "chats": chats.iter().map(wire::chat).collect::<Vec<_>>(),
        "github": sweep_block(),
    })
}

fn all_pulls(state: &State) -> Value {
    let by_chat: serde_json::Map<String, Value> = state
        .chats
        .iter()
        .map(|c| {
            (
                c.id.clone(),
                json!(c.pulls.iter().map(wire::pull).collect::<Vec<_>>()),
            )
        })
        .collect();
    let mut v = sweep_block();
    v["pulls"] = Value::Object(by_chat);
    v
}

fn sweep_block() -> Value {
    json!({ "as_of": now(), "unreachable": [], "no_remote": [] })
}

fn unreachable(id: &str) -> Reply {
    Reply::Json(
        500,
        json!({ "status": format!("mock routing error on {id}") }),
    )
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

pub(crate) fn tool_part(id: &str, name: &str, title: &str, status: &str, output: &str) -> Part {
    Part {
        id: id.to_owned(),
        kind: "tool".to_owned(),
        text: String::new(),
        tool: Some(Tool {
            name: name.to_owned(),
            status: status.to_owned(),
            title: title.to_owned(),
            output: output.to_owned(),
        }),
    }
}
