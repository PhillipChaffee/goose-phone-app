use super::{connect, Journey};
use crate::support::scheduled_recipes::{jobs, recipes};
use serde_json::json;

#[test]
fn recipe_and_schedule_actions_are_scoped() {
    let mut app = connect(Journey::scheduled_recipes());
    launch_warned_recipe(&mut app);
    schedule_recipe(&mut app);
    edit_job(&mut app);
    run_and_stop(&mut app);
    refresh_history(&mut app);
    delete_recipe(&mut app);
    assert!(app.calls("session/prompt").is_empty());
    assert_eq!(
        app.calls("_goose/unstable/schedules/run-now"),
        [json!({"scheduleId":"patch-review"})]
    );
    assert!(app.calls("_goose/unstable/schedules/delete").is_empty());
    drop(app);
}

#[test]
fn inspected_skill_opens_a_draft_without_running_a_job() {
    let mut app = connect(Journey::features());
    app.visit_root("Skills");
    assert!(app.wait_for("B skill"));
    assert!(app.visible("Describe"));
    app.tap("", "B skill");
    assert!(app.visible("Global"));
    assert!(app.visible("/demo/s"));
    app.tap("", "Use this skill");
    assert!(app.wait_for("Session"));
    assert_eq!(app.draft(), "Use the B skill skill: ");
    app.round_trip();
    assert_eq!(
        app.calls("session/new"),
        [json!({"cwd":"/demo","mcpServers":[],"_meta":{"client":"goose-mobile"}})]
    );
    assert!(app.calls("session/prompt").is_empty());
    assert!(app.calls("_goose/unstable/schedules/run-now").is_empty());
    drop(app);
}

fn launch_warned_recipe(app: &mut Journey) {
    app.visit_root("Recipes");
    assert!(app.wait_for("Daily notes"));
    assert_eq!(app.titles(), ["Daily notes", "Review changes"]);
    app.tap("", "Review changes");
    assert!(app.wait_for("This recipe contains hidden characters. Read it before running it."));
    assert!(app.visible("Opens with"));
    assert_eq!(
        app.calls("_goose/unstable/recipes/scan"),
        [json!({"recipe":{
            "title":"Review changes","description":"Check a patch","instructions":"Read the diff",
            "prompt":"Review {{ branch }}","parameters":null,"settings":null,"retry":{"max_retries":2}
        }})]
    );
    app.tap("", "Run");
    app.tap("Run this recipe anyway?", "Cancel");
    app.round_trip();
    assert!(app.calls("session/new").is_empty());
    app.tap("", "Run");
    app.tap("Run this recipe anyway?", "Run anyway");
    assert!(app.wait_for("Session"));
    assert_eq!(app.draft(), "Review {{ branch }}");
    app.type_text("Message goose…", "Review release");
    assert_eq!(app.draft(), "Review release");
    app.round_trip();
    assert_eq!(
        app.calls("session/new"),
        [json!({
            "cwd":"/demo","mcpServers":[],"_meta":{"client":"goose-mobile","recipeId":"r2"}
        })]
    );
    assert!(app.calls("session/prompt").is_empty());
    assert!(app.calls("_goose/unstable/schedules/run-now").is_empty());
}

fn repeat(app: &mut Journey, editor: &str, choice: &str) {
    app.tap("", editor);
    app.tap("", "Repeat");
    if editor == "Cadence" {
        assert_eq!(app.visible_count("", "Never"), 0);
    }
    app.tap("", choice);
    app.tap("", "Save");
}

fn schedule_recipe(app: &mut Journey) {
    app.visit_root("Recipes");
    assert!(app.wait_for("Review changes"));
    app.tap("", "Review changes");
    assert!(app.wait_for("Not scheduled"));
    repeat(app, "Schedule", "Every day");
    assert!(app.wait_for("Runs every day at 9:00 AM"));
    assert!(!app.visible("Not scheduled"));
    assert_eq!(
        app.calls("_goose/unstable/recipes/schedule"),
        [json!({"id":"r2","cron_schedule":"0 0 9 * * *"})]
    );
}

fn edit_job(app: &mut Journey) {
    let mut first = app.hold("schedules/list");
    app.visit_root("Scheduler");
    app.received(&mut first);
    app.reply(first, Ok(jobs("0 0 9 * * *", false)));
    assert_eq!(app.titles(), ["Daily notes", "Patch review"]);
    app.tap("", "Patch review");
    assert!(app.wait_for("Earlier run"));
    assert!(app.visible("/demo/patch-review.yaml"));
    assert!(app.visible("Runs every day at 9:00 AM"));

    let mut edited = app.hold("schedules/list");
    repeat(app, "Cadence", "Every hour");
    app.received(&mut edited);
    assert_eq!(
        app.calls("_goose/unstable/schedules/update"),
        [json!({"scheduleId":"patch-review","cron":"0 0 * * * *"})]
    );
    app.release_and_wait(edited);
    assert!(app.visible("Runs every hour, on the hour"));
    assert!(!app.visible("Runs every day at 9:00 AM"));

    let mut paused = app.hold("schedules/list");
    app.tap("", "Pause");
    app.received(&mut paused);
    app.reply(paused, Ok(jobs("0 0 * * * *", true)));
    assert!(app.visible("Resume"));
    app.tap("", "Resume");
    assert!(app.wait_for("Pause"));
    for method in [
        "_goose/unstable/schedules/pause",
        "_goose/unstable/schedules/unpause",
    ] {
        assert_eq!(
            app.calls(method),
            [json!({"scheduleId":"patch-review"})],
            "{method}"
        );
    }
}

fn run_and_stop(app: &mut Journey) {
    let method = "_goose/unstable/schedules/run-now";
    let kill = "_goose/unstable/schedules/running-job/kill";
    app.round_trip();
    assert!(app.calls(method).is_empty());
    let mut run = app.hold("schedules/run-now");
    app.tap("", "Run now");
    assert_eq!(app.received(&mut run), json!({"scheduleId":"patch-review"}));
    assert!(app.visible("running"));
    app.tap("", "Kill");
    app.tap("Kill this run?", "Cancel");
    app.round_trip();
    assert!(app.calls(kill).is_empty());
    app.tap("", "Kill");
    let mut stopped = app.hold("schedules/sessions/list");
    app.tap("Kill this run?", "Kill");
    app.received(&mut stopped);
    app.release_and_wait(stopped);
    assert!(app.visible("Stopped. The schedule is still on."));
    assert_eq!(app.visible_count("", "Kill"), 0);
    let mut settled = app.hold("schedules/sessions/list");
    app.reply(run, Ok(json!({"status":"cancelled"})));
    app.received(&mut settled);
    app.release_and_wait(settled);
    assert_eq!(app.calls(kill), [json!({"jobId":"patch-review"})]);
}

fn refresh_history(app: &mut Journey) {
    let mut jobs_refresh = app.hold("schedules/list");
    let mut history = app.hold("schedules/sessions/list");
    app.refresh_feature("scheduler");
    app.received(&mut jobs_refresh);
    let request = json!({"scheduleId":"patch-review","limit":20});
    assert_eq!(app.received(&mut history), request);
    app.reply(jobs_refresh, Ok(jobs("0 30 * * * *", false)));
    app.reply(
        history,
        Ok(json!({"sessions":[
            {"sessionId":"run-42","title":"Latest run","cwd":"/demo/review"},
            {"sessionId":"run-41","title":"Earlier run","cwd":"/demo/review"}
        ]})),
    );
    assert!(!app.refreshing());
    assert!(app.visible("Patch review"));
    assert!(app.visible("Runs every hour at :30"));
    assert_eq!(app.visible_count("", "Pause"), 1);
    assert_eq!(app.visible_count("", "Kill"), 0);
    assert_eq!(app.titles(), ["Latest run", "Earlier run"]);
    assert_eq!(
        app.calls("_goose/unstable/schedules/sessions/list"),
        vec![request; 4]
    );
    app.tap("", "Latest run");
    assert!(app.wait_for("Latest run"));
    app.round_trip();
    assert_eq!(app.visible_count("", "Send"), 1);
    assert_eq!(
        app.calls("session/load"),
        [json!({"sessionId":"run-42","cwd":"/demo/review","mcpServers":[]})]
    );
}

fn delete_recipe(app: &mut Journey) {
    let method = "_goose/unstable/recipes/delete";
    let mut scheduled = app.hold("recipes/list");
    app.visit_root("Recipes");
    app.received(&mut scheduled);
    app.reply(scheduled, Ok(recipes(Some("0 30 * * * *"))));
    app.tap("", "Review changes");
    assert!(app.visible("Runs every hour at :30"));
    repeat(app, "Schedule", "Never");
    assert!(app.wait_for("Schedule removed"));
    assert!(app.visible("Not scheduled"));
    assert_eq!(
        app.calls("_goose/unstable/recipes/schedule"),
        [
            json!({"id":"r2","cron_schedule":"0 0 9 * * *"}),
            json!({"id":"r2","cron_schedule":null}),
        ]
    );
    let mut listing = app.hold("recipes/list");
    app.visit_root("Recipes");
    app.received(&mut listing);
    app.release_and_wait(listing);
    assert_eq!(app.titles(), ["Daily notes", "Review changes"]);
    let mut refused = app.hold("recipes/delete");
    app.tap("Review changes", "Delete");
    app.tap("Delete this recipe?", "Delete");
    app.received(&mut refused);
    app.reply(
        refused,
        Err(json!({"code":-32000,"message":"read-only recipe store"})),
    );
    assert!(app.visible("Delete failed: read-only recipe store"));
    assert_eq!(app.titles(), ["Daily notes", "Review changes"]);
    assert_eq!(app.calls(method), [json!({"id":"r2"})]);
    let mut accepted = app.hold("recipes/delete");
    app.tap("Review changes", "Delete");
    app.tap("Delete this recipe?", "Delete");
    app.received(&mut accepted);
    assert_eq!(app.titles(), ["Daily notes", "Review changes"]);
    app.release_and_wait(accepted);
    assert_eq!(app.titles(), ["Daily notes"]);
    assert_eq!(app.calls(method), [json!({"id":"r2"}), json!({"id":"r2"})]);
}
