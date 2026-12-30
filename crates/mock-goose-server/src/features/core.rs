use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{json, Value};

use crate::rpc::{session_update, Out};
use crate::state::{
    now_epoch, stamp, Fixtures, Kind, SessionConfig, SessionData, SessionListFailure, Shared,
};

use super::Handled;

pub(crate) fn handle(method: &str, params: &Value, state: &Shared, out: &Out) -> Handled {
    let result = match method {
        "initialize" => Ok(initialize()),
        "session/new" => session_new(params, state),
        "session/load" => session_load(params, state, out),
        "session/set_config_option" => set_config_option(params, state, out),
        "session/list" => list_sessions(params, state),
        "_goose/unstable/session/rename" => rename_session(params, state),
        "session/delete" => {
            let sid = params
                .get("sessionId")
                .and_then(Value::as_str)
                .unwrap_or("");
            state.lock().unwrap().sessions.remove(sid);
            Ok(json!({}))
        }
        "session/close" => Ok(json!({})),
        "_goose/unstable/config/read" => Ok(config_read(params, state)),
        "_goose/unstable/providers/list" => Ok(providers_list(state)),
        _ => return None,
    };
    Some(result)
}

fn initialize() -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "goose-mock", "version": "1.47.0"},
        "agentCapabilities": {
            "loadSession": true,
            "sessionCapabilities": {"list": {}, "delete": {}, "close": {}},
            "promptCapabilities": {"image": true, "embeddedContext": true}
        },
        "authMethods": []
    })
}

fn session_new(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let cwd = params
        .get("cwd")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !cwd.starts_with('/') {
        return Err((-32602, format!("cwd must be an absolute path, got `{cwd}`")));
    }
    let sid = {
        let at = stamp(now_epoch());
        let mut s = state.lock().unwrap();
        let sid = s.mint_session_id(&at.day);
        s.sessions.insert(
            sid.clone(),
            SessionData {
                cwd: cwd.to_string(),
                created_at: at.rfc3339.clone(),
                updated_at: at.rfc3339.clone(),
                sort_at: at.rfc3339,
                ..Default::default()
            },
        );
        sid
    };
    let config = state.lock().unwrap().config.clone();
    Ok(json!({"sessionId": sid, "modes": null, "configOptions": config_options(&config)}))
}

fn session_load(params: &Value, state: &Shared, out: &Out) -> Result<Value, (i64, String)> {
    let sid = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let data = state.lock().unwrap().sessions.get(sid).cloned();
    match data {
        Some(data) => {
            for update in &data.conversation {
                session_update(out, sid, update);
            }
            let config = state.lock().unwrap().config.clone();
            Ok(json!({"modes": null, "configOptions": config_options(&config)}))
        }
        None => Err((-32002, format!("session not found: {sid}"))),
    }
}

fn set_config_option(params: &Value, state: &Shared, out: &Out) -> Result<Value, (i64, String)> {
    let sid = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let config_id = params.get("configId").and_then(Value::as_str).unwrap_or("");
    let value = params.get("value").and_then(Value::as_str).unwrap_or("");
    let config = {
        let mut s = state.lock().unwrap();
        match config_id {
            "provider" => s.config.provider = value.to_string(),
            "mode" => s.config.mode = value.to_string(),
            "model" => {
                s.config.model = value.to_string();
                if !is_reasoning_model(value) {
                    s.config.thinking_effort = "off".to_string();
                }
            }
            "thinking_effort" => s.config.thinking_effort = value.to_string(),
            other => return Err((-32602, format!("Unsupported config option: {other}"))),
        }
        s.config.clone()
    };
    let opts = config_options(&config);
    session_update(
        out,
        sid,
        &json!({"sessionUpdate": "config_option_update", "configOptions": opts}),
    );
    Ok(json!({"configOptions": opts}))
}

fn rename_session(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let sid = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "sessionId must be a string".to_string()))?;
    let title = params
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "title must be a string".to_string()))?;

    let updated_at = stamp(now_epoch()).rfc3339;
    let renamed = {
        let mut s = state.lock().unwrap();
        s.sessions.get_mut(sid).map(|data| {
            data.title = title.to_string();
            data.user_set_name = true;
            data.updated_at = updated_at;
        })
    };
    match renamed {
        Some(()) => Ok(json!({})),
        None => Err((
            -32603,
            format!("failed to rename session: no session {sid}"),
        )),
    }
}

struct Listed {
    id: String,
    cwd: String,
    title: String,
    message_count: u64,
    snippet: String,
    kind: Kind,
    user_set_name: bool,
    created_at: String,
    updated_at: String,
    sort_at: String,
}

fn is_reasoning_model(model: &str) -> bool {
    model != "qwen3-coder-480b"
}

fn config_options(config: &SessionConfig) -> Value {
    let efforts: Value = if is_reasoning_model(&config.model) {
        json!([
            {"value": "off", "name": "off"},
            {"value": "low", "name": "low"},
            {"value": "medium", "name": "medium"},
            {"value": "high", "name": "high"},
            {"value": "max", "name": "max"},
        ])
    } else {
        json!([{"value": "off", "name": "off"}])
    };
    json!([
        {
            "configId": "provider",
            "name": "Provider",
            "type": "select",
            "currentValue": config.provider,
            "options": [
                {"value": "anthropic", "name": "Anthropic"},
                {"value": "openai", "name": "OpenAI"},
            ]
        },
        {
            "configId": "mode",
            "name": "Mode",
            "category": "mode",
            "type": "select",
            "currentValue": config.mode,
            "options": [
                {"value": "auto", "name": "Auto", "description": "Run tools without asking."},
                {"value": "approve", "name": "Manual approval",
                 "description": "Ask before every tool call."},
                {"value": "chat", "name": "Chat only", "description": "No tools at all."},
            ]
        },
        {
            "configId": "model",
            "name": "Model",
            "category": "model",
            "type": "select",
            "currentValue": config.model,
            "options": model_choices()
        },
        {
            "configId": "thinking_effort",
            "name": "Thinking effort",
            "category": "thought_level",
            "type": "select",
            "description":
                "Controls reasoning effort for models that support extended thinking.",
            "currentValue": config.thinking_effort,
            "options": efforts
        }
    ])
}

fn model_choices() -> Value {
    json!([
        {"value": "claude-opus-5", "name": "Claude Opus 5"},
        {"value": "claude-sonnet-5", "name": "Claude Sonnet 5"},
        {"value": "gpt-5.2", "name": "GPT-5.2"},
        {"value": "qwen3-coder-480b", "name": "Qwen3 Coder 480B"},
    ])
}

fn config_read(params: &Value, state: &Shared) -> Value {
    let key = params
        .get("key")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let config = state.lock().unwrap().config.clone();
    let value = match key {
        "GOOSE_MODEL" => Some(config.model),
        "GOOSE_PROVIDER" => Some(config.provider),
        _ => None,
    };
    json!({"value": value})
}

fn providers_list(state: &Shared) -> Value {
    let config = state.lock().unwrap().config.clone();
    let entry = |id: &str, name: &str, configured: bool, models: Value| {
        json!({
            "providerId": id,
            "providerName": name,
            "providerType": "Declarative",
            "category": "model",
            "description": format!("{name} models."),
            "configured": configured,
            "defaultModel": config.model,
            "models": models,
            "configKeys": [
                {"name": format!("{}_API_KEY", id.to_uppercase()), "default": null,
                 "required": true, "secret": true, "primary": true,
                 "oauthFlow": false, "deviceCodeFlow": false}
            ],
            "setupSteps": [],
            "stale": false,
            "refreshing": false,
            "supportsRefresh": false,
        })
    };
    let catalogue: Value = model_choices()
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .map(|choice| json!({"id": choice["value"], "name": choice["name"]}))
        .collect();
    json!({"entries": [
        entry("anthropic", "Anthropic", true, catalogue),
        entry("openai", "OpenAI", true, json!([{"id": "gpt-5.2", "name": "GPT-5.2"}])),
        entry("alibaba", "Alibaba (Qwen)", false, json!([])),
    ]})
}

fn requested_kinds(meta: Option<&Value>) -> Result<Vec<Kind>, (i64, String)> {
    let Some(value) = meta.and_then(|meta| meta.get("types")) else {
        return Ok(Kind::ALL.to_vec());
    };
    if value.is_null() {
        return Ok(Kind::ALL.to_vec());
    }
    let Some(items) = value.as_array() else {
        return Err((
            -32602,
            "types must be an array of session type strings".to_string(),
        ));
    };
    if items.is_empty() {
        return Ok(Kind::ALL.to_vec());
    }
    items
        .iter()
        .map(|item| {
            item.as_str().and_then(Kind::from_wire).ok_or_else(|| {
                (
                    -32602,
                    "types may only include user, scheduled, or acp".into(),
                )
            })
        })
        .collect()
}

fn requested_keyword(meta: Option<&Value>) -> Option<String> {
    let keyword = meta?.get("query")?.as_str()?.trim();
    (!keyword.is_empty()).then(|| keyword.to_lowercase())
}

fn matches_keyword(conversation: &[Value], keyword: &str) -> bool {
    let terms: Vec<&str> = keyword.split_whitespace().collect();
    conversation
        .iter()
        .filter_map(|update| update.pointer("/content/text").and_then(Value::as_str))
        .any(|text| {
            let text = text.to_lowercase();
            terms.iter().any(|term| text.contains(term))
        })
}

fn wants_snippet(meta: Option<&Value>) -> Result<bool, (i64, String)> {
    let Some(goose) = meta.and_then(|meta| meta.get("goose")) else {
        return Ok(false);
    };
    if goose.is_null() {
        return Ok(false);
    }
    if !goose.is_object() {
        return Err((-32602, "goose must be an object".to_string()));
    }
    match goose.get("includeLastMessageSnippet") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(wanted)) => Ok(*wanted),
        Some(_) => Err((
            -32602,
            "goose.includeLastMessageSnippet must be a boolean".to_string(),
        )),
    }
}

fn filter_hash(kinds: &[Kind], keyword: Option<&str>) -> String {
    let mut names: Vec<&str> = kinds.iter().copied().map(Kind::as_wire).collect();
    names.sort_unstable();
    let mut hasher = DefaultHasher::new();
    (names, keyword).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

const SESSION_PAGE_SIZE: usize = 3;

fn list_sessions(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let meta = params.get("_meta");
    let kinds = requested_kinds(meta)?;
    let keyword = requested_keyword(meta);
    let snippets = wants_snippet(meta)?;
    let hash = filter_hash(&kinds, keyword.as_deref());

    let after = match params.get("cursor").and_then(Value::as_str) {
        None => None,
        Some(cursor) => {
            let (id, minted_under) = cursor
                .rsplit_once('.')
                .ok_or_else(|| (-32602, "malformed session list cursor".to_string()))?;
            if minted_under != hash {
                return Err((
                    -32602,
                    "session list cursor does not match filters".to_string(),
                ));
            }
            Some(id.to_string())
        }
    };

    let mut listed: Vec<Listed> = {
        let mut s = state.lock().unwrap();
        if matches!(s.session_list_failure, SessionListFailure::AwaitPagination) && after.is_some()
        {
            s.session_list_failure = SessionListFailure::NextRefresh;
        }
        let fail = match s.session_list_failure {
            SessionListFailure::FixtureDefault => matches!(s.fixtures, Fixtures::Broken),
            SessionListFailure::NextRefresh => after.is_none(),
            SessionListFailure::AwaitPagination | SessionListFailure::Spent => false,
        };
        if fail {
            s.session_list_failure = SessionListFailure::Spent;
            return Err((
                -32603,
                "failed to read the session store: database is locked".to_string(),
            ));
        }
        s.sessions
            .iter()
            .filter(|(_, d)| d.message_count > 0 && kinds.contains(&d.kind))
            .filter(|(_, d)| {
                keyword
                    .as_ref()
                    .is_none_or(|keyword| matches_keyword(&d.conversation, keyword))
            })
            .map(|(id, d)| Listed {
                id: id.clone(),
                cwd: d.cwd.clone(),
                title: d.title.clone(),
                message_count: d.message_count,
                snippet: d.snippet.clone(),
                kind: d.kind,
                user_set_name: d.user_set_name,
                created_at: d.created_at.clone(),
                updated_at: d.updated_at.clone(),
                sort_at: d.sort_at.clone(),
            })
            .collect()
    };
    listed.sort_by(|a, b| (&b.sort_at, &b.id).cmp(&(&a.sort_at, &a.id)));

    if let Some(after) = after {
        let start = listed
            .iter()
            .position(|d| d.id == after)
            .map_or(listed.len(), |index| index + 1);
        listed.drain(..start);
    }
    let more = listed.len() > SESSION_PAGE_SIZE;
    listed.truncate(SESSION_PAGE_SIZE);
    let next_cursor = match listed.last() {
        Some(last) if more => Value::String(format!("{}.{hash}", last.id)),
        _ => Value::Null,
    };

    let sessions: Vec<Value> = listed
        .into_iter()
        .map(|d| {
            let mut meta = json!({
                "messageCount": d.message_count,
                "createdAt": d.created_at,
                "lastMessageAt": d.sort_at,
                "userSetName": d.user_set_name,
                "sessionType": d.kind.as_wire(),
                "hasRecipe": false,
            });
            if snippets {
                meta["lastMessageSnippet"] = Value::String(d.snippet);
            }
            json!({
                "sessionId": d.id,
                "cwd": d.cwd,
                "additionalDirectories": [],
                "title": if d.title.is_empty() { Value::Null } else { Value::String(d.title) },
                "updatedAt": d.updated_at,
                "_meta": meta,
            })
        })
        .collect();
    Ok(json!({"sessions": sessions, "nextCursor": next_cursor}))
}

#[cfg(test)]
mod tests;
