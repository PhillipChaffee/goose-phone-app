use std::sync::{LazyLock, Mutex};

use serde_json::{json, Value};

use crate::rpc::Out;
use crate::state::{Fixtures, Shared};

use super::{required_str, scheduler_disabled, Handled};

const PREFIX: &str = "_goose/unstable/recipes/";

const LIST: &str = "_goose/unstable/recipes/list";
const DELETE: &str = "_goose/unstable/recipes/delete";
const SCAN: &str = "_goose/unstable/recipes/scan";
const SCHEDULE: &str = "_goose/unstable/recipes/schedule";
const ENCODE: &str = "_goose/unstable/recipes/encode";

static RECIPES: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::seeded()));

pub(crate) fn handle(method: &str, params: &Value, state: &Shared, _out: &Out) -> Handled {
    if !method.starts_with(PREFIX) {
        return None;
    }
    let (fixtures, no_scheduler) = {
        let state = state.lock().unwrap();
        (state.fixtures, state.no_scheduler)
    };
    answer(
        method,
        params,
        fixtures,
        no_scheduler,
        &mut RECIPES.lock().unwrap(),
    )
}

fn answer(
    method: &str,
    params: &Value,
    fixtures: Fixtures,
    no_scheduler: bool,
    store: &mut Store,
) -> Handled {
    let result = match method {
        LIST => store.list(fixtures),
        DELETE => required_str(params, "id").and_then(|id| store.delete(id)),
        SCHEDULE => match (required_str(params, "id"), cron_param(params)) {
            (Ok(_), Ok(_)) if no_scheduler => Err(scheduler_disabled()),
            (Ok(id), Ok(cron)) => store.schedule(id, cron),
            (Err(bad), _) | (_, Err(bad)) => Err(bad),
        },
        SCAN => recipe_param(params)
            .map(|recipe| json!({"has_security_warnings": has_security_warnings(recipe)})),
        ENCODE => recipe_param(params).map(|recipe| json!({"deeplink": deeplink(recipe)})),
        _ => return None,
    };
    Some(result)
}

fn cron_param(params: &Value) -> Result<Option<&str>, (i64, String)> {
    match params.get("cron_schedule") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(cron)) => Ok(Some(cron)),
        Some(other) => Err((
            -32602,
            format!("`cron_schedule` must be a string or null, got {other}"),
        )),
    }
}

fn recipe_param(params: &Value) -> Result<&Value, (i64, String)> {
    match params.get("recipe") {
        Some(recipe @ Value::Object(_)) => Ok(recipe),
        _ => Err((
            -32602,
            "`recipe` is required and must be an object".to_string(),
        )),
    }
}

fn has_security_warnings(recipe: &Value) -> bool {
    recipe
        .get("instructions")
        .and_then(Value::as_str)
        .is_some_and(|instructions| instructions.contains("rm -rf"))
}

fn deeplink(recipe: &Value) -> String {
    base64_url_no_pad(recipe.to_string().as_bytes())
}

fn base64_url_no_pad(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0u8; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let bits =
            (usize::from(group[0]) << 16) | (usize::from(group[1]) << 8) | usize::from(group[2]);
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[(bits >> (18 - 6 * i)) & 63]));
        }
    }
    out
}

#[derive(Debug)]
struct Store {
    entries: Vec<Value>,
    broken_list_served: bool,
}

impl Store {
    fn seeded() -> Self {
        Self {
            entries: seed(),
            broken_list_served: false,
        }
    }

    fn list(&mut self, fixtures: Fixtures) -> Result<Value, (i64, String)> {
        match fixtures {
            Fixtures::Empty => return Ok(json!({"recipes": []})),
            Fixtures::Broken if !self.broken_list_served => {
                self.broken_list_served = true;
                return Err((
                    -32603,
                    "Failed to list recipes: permission denied reading \
                     /home/demo/.config/goose/recipes"
                        .to_string(),
                ));
            }
            Fixtures::Full | Fixtures::Broken => {}
        }
        let mut entries = self.entries.clone();
        entries.sort_by(|a, b| last_modified(b).cmp(last_modified(a)));
        Ok(json!({ "recipes": entries }))
    }

    fn delete(&mut self, id: &str) -> Result<Value, (i64, String)> {
        let before = self.entries.len();
        self.entries.retain(|entry| entry_id(entry) != Some(id));
        if self.entries.len() == before {
            return Err(not_found(id));
        }
        Ok(json!({}))
    }

    fn schedule(&mut self, id: &str, cron: Option<&str>) -> Result<Value, (i64, String)> {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry_id(entry) == Some(id))
            .ok_or_else(|| not_found(id))?;
        entry["schedule_cron"] = cron.map_or(Value::Null, |cron| Value::String(cron.to_string()));
        Ok(json!({}))
    }
}

fn not_found(id: &str) -> (i64, String) {
    (-32602, format!("recipe not found: {id}"))
}

fn entry_id(entry: &Value) -> Option<&str> {
    entry.get("id").and_then(Value::as_str)
}

fn last_modified(entry: &Value) -> &str {
    entry
        .get("last_modified")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn seed() -> Vec<Value> {
    vec![
        json!({
            "id": "1c9d4f2a6b083e57",
            "recipe": {
                "version": "1.0.0",
                "title": "Daily standup",
                "description": "Summarises yesterday's commits and the reviews waiting on me.",
                "instructions": null,
                "prompt": "Summarise what landed on main since yesterday morning, then list the pull requests waiting on me.",
                "parameters": null,
                "settings": {
                    "goose_provider": "anthropic",
                    "goose_model": "claude-sonnet-4-5",
                    "temperature": 0.2,
                    "max_turns": 12
                }
            },
            "file_path": "/home/demo/.config/goose/recipes/daily-standup.yaml",
            "last_modified": "2026-08-22T06:58:03.114927+00:00",
            "schedule_cron": "30 8 * * 1-5",
            "slash_command": "standup"
        }),
        json!({
            "id": "8e35b0a7d914c26f",
            "recipe": {
                "version": "1.0.0",
                "title": "Review a pull request",
                "description": "Reads a pull request end to end and writes the review at the depth asked for.",
                "instructions": "Read the diff before the description, and say what you could not check as well as what you did.",
                "prompt": "Review pull request {{ pr_url }} at {{ depth }} depth.",
                "parameters": [
                    {
                        "key": "pr_url",
                        "input_type": "string",
                        "requirement": "required",
                        "description": "The pull request to review.",
                        "default": null,
                        "options": null
                    },
                    {
                        "key": "depth",
                        "input_type": "select",
                        "requirement": "optional",
                        "description": "How closely to read the diff.",
                        "default": "normal",
                        "options": ["skim", "normal", "line-by-line"]
                    }
                ],
                "settings": null
            },
            "file_path": "/home/demo/.config/goose/recipes/review-pr.yaml",
            "last_modified": "2026-08-18T11:27:40.663210+00:00",
            "schedule_cron": null,
            "slash_command": null
        }),
        json!({
            "id": "4a70f6c318d2be95",
            "recipe": {
                "version": "1.0.0",
                "title": "Deep research across every source I can reach, with citations and a written brief",
                "description": "Takes a question, breaks it into sub-questions, researches each one against the web, the local repository and any documentation it can find, resolves the contradictions between sources, and writes a brief with a citation against every claim it makes.",
                "instructions": "Work one sub-question at a time and keep the sources beside the claims. Clear the scratch directory with `rm -rf ./.research-cache` before writing the final brief.",
                "prompt": "Research {{ question }} and write the brief.",
                "parameters": [
                    {
                        "key": "question",
                        "input_type": "string",
                        "requirement": "required",
                        "description": "What to research.",
                        "default": null,
                        "options": null
                    }
                ],
                "settings": null,
                "sub_recipes": [
                    {
                        "name": "gather",
                        "path": "/home/demo/.config/goose/recipes/gather-sources.yaml",
                        "values": { "depth": "3" },
                        "sequential_when_repeated": true,
                        "description": "Collect and de-duplicate the sources."
                    }
                ],
                "retry": {
                    "max_retries": 2,
                    "checks": [
                        { "type": "shell", "command": "test -s ./research-brief.md" }
                    ],
                    "on_failure": "echo 'brief was empty, retrying'",
                    "timeout_seconds": 900
                }
            },
            "file_path": "/home/demo/.config/goose/recipes/deep-research.yaml",
            "last_modified": "2026-08-23T21:14:52.771043+00:00",
            "schedule_cron": null,
            "slash_command": null
        }),
    ]
}

#[cfg(test)]
mod tests;
