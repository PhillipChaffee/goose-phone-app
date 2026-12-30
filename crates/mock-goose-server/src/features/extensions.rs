use std::collections::BTreeSet;

use serde_json::{json, Value};

use crate::rpc::Out;
use crate::state::{Fixtures, Shared};

use super::Handled;

pub(crate) fn handle(method: &str, params: &Value, state: &Shared, _out: &Out) -> Handled {
    let result = match method {
        "_goose/unstable/extensions/available" => Ok(available()),
        "_goose/unstable/config/extensions/list" => list(state),
        "_goose/unstable/config/extensions/add" => add(params, state),
        "_goose/unstable/config/extensions/set-enabled" => set_enabled(params, state),
        "_goose/unstable/config/upsert" => upsert(params, state),
        "_goose/unstable/session/extensions/add" => session_add(params, state),
        _ => return None,
    };
    Some(result)
}

#[derive(Default)]
pub(crate) struct Store {
    configured: Vec<Value>,
    warnings: Vec<String>,
    secrets: BTreeSet<String>,
    fail_next_list: bool,
}

impl Store {
    pub(crate) fn new(fixtures: Fixtures) -> Self {
        Self {
            configured: seed(fixtures),
            warnings: match fixtures {
                Fixtures::Empty => Vec::new(),
                Fixtures::Full | Fixtures::Broken => vec![
                    "skipping extension `legacy-sse`: SSE is unsupported, migrate to \
                     streamable_http"
                        .to_string(),
                ],
            },
            secrets: BTreeSet::new(),
            fail_next_list: matches!(fixtures, Fixtures::Broken),
        }
    }
}

fn seed(fixtures: Fixtures) -> Vec<Value> {
    match fixtures {
        Fixtures::Empty => Vec::new(),
        Fixtures::Broken => vec![json!({
            "extension": {
                "type": "mcp",
                "server": {"name": "mail-imap", "command": "uvx",
                           "args": ["mcp-email-server@1.4.2", "stdio"], "env": []},
                "envKeys": ["MCP_EMAIL_SERVER_PASSWORD"],
                "description": "IMAP/SMTP mail via a provider app password",
                "timeout": 300,
                "bundled": false
            },
            "enabled": true,
            "configKey": "mail-imap"
        })],
        Fixtures::Full => vec![
            json!({
                "extension": {
                    "type": "builtin",
                    "name": "developer",
                    "description": "Shell and file editing",
                    "display_name": "Developer",
                    "timeout": 300,
                    "bundled": true,
                    "available_tools": ["shell", "text_editor"]
                },
                "enabled": true,
                "configKey": "developer"
            }),
            json!({
                "extension": {
                    "type": "mcp",
                    "server": {"type": "http", "name": "todoist",
                               "url": "https://ai.todoist.net/mcp",
                               "headers": [{"name": "Authorization",
                                            "value": "Bearer ${TODOIST_API_KEY}"}]},
                    "envKeys": ["TODOIST_API_KEY"],
                    "description": "Todoist tasks via Doist's first-party remote MCP",
                    "timeout": 300,
                    "bundled": false,
                    "available_tools": ["find-tasks", "add-tasks"]
                },
                "enabled": false,
                "configKey": "todoist"
            }),
        ],
    }
}

fn available() -> Value {
    json!({"extensions": [
        {"type": "builtin", "name": "developer", "display_name": "Developer",
         "description": "Shell, file editing and text tools", "bundled": true},
        {"type": "builtin", "name": "computercontroller", "display_name": "Computer Controller",
         "description": "Web scraping, automation and file caching", "bundled": true},
        {"type": "platform", "name": "memory", "display_name": "Memory",
         "description": "Remembers facts across sessions", "bundled": true},
    ]})
}

fn list(state: &Shared) -> Result<Value, (i64, String)> {
    let (extensions, warnings) = {
        let mut s = state.lock().unwrap();
        if s.extensions.fail_next_list {
            s.extensions.fail_next_list = false;
            return Err((
                -32603,
                "failed to load extensions: ~/.config/goose/config.yaml is not valid YAML \
                 at line 12, column 3"
                    .to_string(),
            ));
        }
        (
            s.extensions.configured.clone(),
            s.extensions.warnings.clone(),
        )
    };
    Ok(json!({"extensions": extensions, "warnings": warnings}))
}

fn add(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let mut extension = params.get("extension").cloned().unwrap_or(Value::Null);
    let enabled = params
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let Some(obj) = extension.as_object_mut() else {
        return Err((-32602, "extension must be an object".to_string()));
    };
    if std::env::var("MOCK_DROP_ALLOWLIST").is_ok_and(|v| v == "1") {
        obj.remove("available_tools");
    }
    let tools = obj
        .get("available_tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if tools.is_empty() {
        obj.remove("available_tools");
    } else {
        obj.insert("available_tools".to_string(), Value::Array(tools));
    }

    let name = extension_name(&extension);
    if name.is_empty() {
        return Err((-32602, "extension has no name".to_string()));
    }
    let row = json!({
        "extension": extension,
        "enabled": enabled,
        "configKey": name_to_key(&name),
    });

    let mut s = state.lock().unwrap();
    s.extensions
        .configured
        .retain(|e| extension_name(&e["extension"]) != name);
    s.extensions.configured.push(row);
    drop(s);
    Ok(json!({}))
}

fn set_enabled(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let key = params
        .get("configKey")
        .and_then(Value::as_str)
        .unwrap_or("");
    let enabled = params
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let found = {
        let mut s = state.lock().unwrap();
        s.extensions
            .configured
            .iter_mut()
            .find(|e| e["configKey"].as_str() == Some(key))
            .map(|entry| entry["enabled"] = Value::Bool(enabled))
            .is_some()
    };
    if found {
        Ok(json!({}))
    } else {
        Err((-32602, format!("Extension '{key}' not found")))
    }
}

fn upsert(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let key = params.get("key").and_then(Value::as_str).unwrap_or("");
    if key.is_empty() {
        return Err((-32602, "key is required".to_string()));
    }
    if params.get("value").and_then(Value::as_str).is_some() {
        state
            .lock()
            .unwrap()
            .extensions
            .secrets
            .insert(key.to_string());
    }
    Ok(json!({}))
}

fn session_add(params: &Value, state: &Shared) -> Result<Value, (i64, String)> {
    let extension = params.get("extension").cloned().unwrap_or(Value::Null);

    let sid = params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !state.lock().unwrap().sessions.contains_key(sid) {
        return Err((-32002, format!("session not found: {sid}")));
    }

    let has_inline_env = extension
        .pointer("/server/env")
        .and_then(Value::as_array)
        .is_some_and(|env| !env.is_empty());
    if has_inline_env {
        return Err((
            -32602,
            "extension env values must be passed via envKeys referencing stored \
             secrets, not inline env"
                .to_string(),
        ));
    }

    let declared: Vec<String> = extension
        .get("envKeys")
        .and_then(Value::as_array)
        .map(|keys| {
            keys.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let missing: Vec<String> = {
        let s = state.lock().unwrap();
        declared
            .into_iter()
            .filter(|k| !s.extensions.secrets.contains(k))
            .collect()
    };
    if missing.is_empty() {
        Ok(json!({}))
    } else {
        Err((
            -32603,
            format!(
                "failed to start extension `{}`: missing env {}",
                extension_name(&extension),
                missing.join(", ")
            ),
        ))
    }
}

fn extension_name(extension: &Value) -> String {
    extension
        .pointer("/server/name")
        .or_else(|| extension.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn name_to_key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .to_lowercase()
}

#[cfg(test)]
mod tests;
