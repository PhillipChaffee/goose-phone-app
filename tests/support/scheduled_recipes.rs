use super::{serverkit, Journey};
use serde_json::{json, Value};

pub(crate) fn recipes(cron: Option<&str>) -> Value {
    json!({"recipes":[
        {"id":"r1","recipe":{"title":"Daily notes","description":"Summary"},
         "file_path":"/demo/daily-notes.yaml","last_modified":"2026-08-23T18:42:11Z",
         "schedule_cron":"0 0 2 * * *"},
        {"id":"r2","recipe":{"title":"Review changes","description":"Check a patch",
         "instructions":"Read the diff","prompt":"Review {{ branch }}","retry":{"max_retries":2}},
         "file_path":"/demo/patch-review.yaml","last_modified":"2026-08-22T18:42:11Z",
         "schedule_cron":cron}
    ]})
}

fn review_job(cron: &str, paused: bool) -> Value {
    json!({"id":"patch-review","source":"/demo/patch-review.yaml","cron":cron,
           "currentlyRunning":false,"paused":paused})
}

pub(crate) fn jobs(cron: &str, paused: bool) -> Value {
    json!({"jobs":[
        {"id":"daily-notes","source":"/demo/daily-notes.yaml","cron":"0 0 2 * * *",
         "currentlyRunning":false,"paused":false},
        review_job(cron, paused)
    ]})
}

// The ordinary list response represents the edited job. The test gates
// the initial cadence, pause and final pull to supply distinct snapshots.
fn scheduled_recipes(method: &str, params: &Value) -> serverkit::Reply {
    let result = match serverkit::short(method) {
        "recipes/list" => recipes(None),
        "recipes/scan" => json!({"has_security_warnings":true}),
        "schedules/list" => jobs("0 0 * * * *", false),
        "schedules/update" => json!({"job":review_job("0 0 * * * *",false)}),
        "schedules/running-job/kill" => json!({"message":"Stopped patch-review"}),
        "schedules/sessions/list" => json!({"sessions":[
            {"sessionId":"run-41","title":"Earlier run","cwd":"/demo/review"}
        ]}),
        _ => return super::replies::features(method, params),
    };
    serverkit::ok(result)
}

impl Journey {
    pub(crate) fn scheduled_recipes() -> Self {
        Self::mount(Some(scheduled_recipes))
    }
}
