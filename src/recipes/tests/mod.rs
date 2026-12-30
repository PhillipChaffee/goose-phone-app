use super::*;

mod decisions;
mod offline;
mod wire;

fn entry(recipe: &Value, schedule_cron: &Value) -> RecipeListEntry {
    entry_id("9f2c41ab6d3e0517", recipe, schedule_cron)
}

fn entry_id(id: &str, recipe: &Value, schedule_cron: &Value) -> RecipeListEntry {
    serde_json::from_value(json!({
        "id": id,
        "recipe": recipe,
        "file_path": "/home/me/.config/goose/recipes/x.yaml",
        "last_modified": "2026-08-23T18:42:11.508233+00:00",
        "schedule_cron": schedule_cron,
        "slash_command": null,
    }))
    .unwrap()
}

fn plain() -> Value {
    json!({"title": "Morning standup", "description": "What happened yesterday."})
}

fn with_parameters(requirements: &[&str]) -> Value {
    let parameters: Vec<Value> = requirements
        .iter()
        .enumerate()
        .map(|(i, requirement)| {
            json!({
                "key": format!("p{i}"),
                "input_type": "string",
                "requirement": requirement,
                "description": "",
            })
        })
        .collect();
    json!({
        "title": "Draft release notes",
        "description": "Notes since the last tag.",
        "parameters": parameters,
    })
}
