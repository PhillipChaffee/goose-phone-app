use serde_json::json;

use super::dispatch;
use crate::state::Shared;

#[test]
fn required_string_names_the_missing_field() {
    let state = Shared::default();
    let (out, _rx) = tokio::sync::mpsc::unbounded_channel();
    let recipes = "_goose/unstable/recipes/delete";
    let schedules = "_goose/unstable/schedules/delete";
    for (method, field) in [(recipes, "id"), (schedules, "scheduleId")] {
        let missing = dispatch(method, &json!({}), &state, &out).unwrap_err();
        let wrong_type = dispatch(method, &json!({field: 6}), &state, &out).unwrap_err();
        assert_eq!(missing.0, -32602);
        assert_eq!(wrong_type.0, -32602);
        assert!(missing.1.contains(field) && wrong_type.1.contains(field));
    }

    // A valid but unknown ID reaches each store's lookup without deleting a seeded row.
    let recipe = dispatch(recipes, &json!({"id": "job-1"}), &state, &out).unwrap_err();
    let schedule = dispatch(schedules, &json!({"scheduleId": "job-1"}), &state, &out).unwrap_err();
    assert_eq!(recipe, (-32602, "recipe not found: job-1".to_owned()));
    assert_eq!(schedule, (-32002, "schedule not found: job-1".to_owned()));
}
