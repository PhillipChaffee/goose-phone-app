//! Base ACP: the methods every agent must implement, and the session config
//! options goose builds on top of them.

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
                // Effort is a property of the model: switching to one
                // that cannot reason drops the session back to `off`,
                // exactly as goose's response builder does.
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
    // The real agent pushes this after every change so a second
    // client watching the same session stays in step.
    session_update(
        out,
        sid,
        &json!({"sessionUpdate": "config_option_update", "configOptions": opts}),
    );
    Ok(json!({"configOptions": opts}))
}

/// Give a session the title a person typed.
///
/// goose renames through its session store, so the two things that happen are
/// the ones a store does: the name changes and `updated_at` moves to now. The
/// list *order* does not follow, because it sorts on the last message rather
/// than on `updated_at` — a renamed session stays exactly where it was, and
/// the app has to be able to see that here.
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
        // The real rename is a bare UPDATE with no existence check in front
        // of it, so an id nobody has surfaces as the store's own failure.
        None => Err((
            -32603,
            format!("failed to rename session: no session {sid}"),
        )),
    }
}

/// The fields `session/list` reports, copied out under the lock so the JSON
/// is built without holding it.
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

/// Whether the model takes an extended-thinking effort at all.
///
/// The distinction is the point: goose offers the five effort tiers only for
/// a reasoning model and collapses to a lone `off` otherwise, which is what
/// makes the app's fact-row path reachable without a real provider.
fn is_reasoning_model(model: &str) -> bool {
    model != "qwen3-coder-480b"
}

/// The `configOptions` array a real agent returns, in the shape ACP schema
/// 1.5 defines: a flattened kind tagged by `type`, an optional `description`,
/// and select options keyed on `value`.
///
/// All four options goose builds, in its order — `session/set_config_option`
/// routes exactly these ids, so a fifth here would be a control the real
/// agent rejects.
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

/// The models this agent offers, once.
///
/// Read by BOTH the session's `model` option and `providers/list`, because on
/// a real goose they are one list: `session/new` builds its `model` choices
/// out of the catalogue of the provider named by `GOOSE_PROVIDER`. Measured
/// against `goose 1.46.0`, the 168 choices on a loaded session's `model`
/// option were that provider's 168 catalogue entries, in the same order with
/// the same names — so a fake that answered the two questions differently
/// would let a client ship that only worked against itself.
fn model_choices() -> Value {
    json!([
        {"value": "claude-opus-5", "name": "Claude Opus 5"},
        {"value": "claude-sonnet-5", "name": "Claude Sonnet 5"},
        {"value": "gpt-5.2", "name": "GPT-5.2"},
        {"value": "qwen3-coder-480b", "name": "Qwen3 Coder 480B"},
    ])
}

/// One global config value, by key.
///
/// The two keys that matter are `GOOSE_MODEL` and `GOOSE_PROVIDER`: they are
/// how a client learns what a session it has not created yet would run on,
/// which is the only thing the chat home composer can ask before there is a
/// conversation (#280). Everything else answers `{"value": null}` rather than
/// an error, which is what the real server does for a key it has no value for
/// — including one that does not exist.
///
/// It never answers a secret, and it cannot: the mock has no secret store, and
/// the client's own `GlobalKey` has two variants and no way to name a third.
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

/// Every provider the agent knows about, with its catalogue.
///
/// Three entries, and the third is unconfigured on purpose: fourteen of the
/// seventy-six on the server this shape was taken from answered `configured:
/// true`, so a fake in which every provider is configured would never exercise
/// the half of a client that has to tell them apart.
///
/// The unmodelled keys are here for the same reason they are on the wire —
/// `configKeys` carries the NAMES of a provider's settings and a `secret` flag
/// beside each, never a value, and the client's round-trip check can only see
/// a field the fixture carries.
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
    // The catalogue is the session option's, so whichever way a client asks it
    // gets one answer — see `model_choices`. `value`/`name` there is the
    // select-option spelling; a provider's catalogue keys on `id`/`name`.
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

/// The kinds asked for in `_meta.types`. Absent, null or empty means all of
/// them; anything outside the three is `invalid_params`, which is goose's
/// behaviour and not a nicety — a filter it silently ignored would list
/// sessions the caller asked it not to.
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

/// `_meta.query`, trimmed and lower-cased; a blank one is no search at all.
fn requested_keyword(meta: Option<&Value>) -> Option<String> {
    let keyword = meta?.get("query")?.as_str()?.trim();
    (!keyword.is_empty()).then(|| keyword.to_lowercase())
}

/// Whether a session's *messages* contain any of the search words.
///
/// goose splits the query on whitespace and ORs the words, and looks only at
/// the text parts of user-visible messages — the title is not searched at
/// all. Worth copying exactly: a mock that matched titles would make a
/// title-shaped search box look right and then find nothing against goose.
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

/// Whether the caller asked for a last-message snippet on every row.
///
/// goose leaves it off unless `_meta.goose.includeLastMessageSnippet` says
/// otherwise — it is an extra join — and a mock that handed the snippet out
/// unasked would let a client that forgot to ask look correct right up until
/// the rows go quiet against a real server.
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

/// The mock's stand-in for goose's `session_list_filter_hash`.
///
/// goose SHA-256s the effective filter set, embeds the digest in every cursor
/// it hands out, and refuses a cursor whose digest does not match the filters
/// it arrives beside. Which digest is not the part a client can get wrong —
/// carrying a cursor across a filter change is — so this uses the standard
/// library's hasher and spends the fidelity where it counts: same coupling,
/// same error, same message. A cursor never outlives the process that minted
/// it, which is exactly as long as `DefaultHasher` promises to agree with
/// itself.
fn filter_hash(kinds: &[Kind], keyword: Option<&str>) -> String {
    let mut names: Vec<&str> = kinds.iter().copied().map(Kind::as_wire).collect();
    names.sort_unstable();
    let mut hasher = DefaultHasher::new();
    (names, keyword).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// goose pages 50 at a time. Three is enough to put two more pages behind the
/// seeded sessions, which is the only reason the mock pages at all.
const SESSION_PAGE_SIZE: usize = 3;

/// The `session/list` payload: sessions that have messages, filtered by kind
/// and keyword, most recently spoken in first, one page at a time.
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
    // goose's `ORDER BY sort_timestamp DESC, s.id DESC`, where the sort
    // timestamp is the last message rather than `updated_at`. The id breaks
    // the tie, and it has to: two sessions written in the same second would
    // otherwise be ordered differently on either side of a page boundary, and
    // the cursor would skip one.
    listed.sort_by(|a, b| (&b.sort_at, &b.id).cmp(&(&a.sort_at, &a.id)));

    // The cursor names the last session of the previous page, so the next one
    // starts after it.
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
