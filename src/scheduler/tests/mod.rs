use crate::serverkit::{ok, rpc_error, Harness, Reply};
use serde_json::{json, Map, Value};

use super::*;

fn job(id: &str, cron: &str, running: bool, paused: bool) -> ScheduledJob {
    ScheduledJob {
        id: id.to_owned(),
        source: format!("/home/demo/.config/goose/scheduled-recipes/{id}.yaml"),
        cron: cron.to_owned(),
        last_run: None,
        currently_running: running,
        paused,
        current_session_id: None,
        job_start_time: None,
        extra: Map::new(),
    }
}

fn session(id: &str, cwd: Option<&str>) -> SessionInfo {
    SessionInfo {
        session_id: id.to_owned(),
        cwd: cwd.map(str::to_owned),
        title: None,
        updated_at: None,
        meta: None,
    }
}

/// Not a reply at all: the server hangs up instead of answering.
///
/// The only way to reach [`AcpError::Closed`], which `run_now` treats
/// differently from every other failure.
fn hang_up() -> Reply {
    (Duration::ZERO, Err(Value::Null))
}

/// The method name with goose's namespace taken off, which is what the
/// assertions below read.
fn short(method: &str) -> &str {
    method.trim_start_matches("_goose/unstable/schedules/")
}

/// A goose that answers everything happily, with one scheduled job.
fn happy(method: &str, _params: &Value) -> Reply {
    match short(method) {
        "list" => ok(json!({ "jobs": [wire_job("nightly", false)] })),
        "sessions/list" => ok(json!({ "sessions": [wire_session("run-1")] })),
        "update" => ok(json!({ "job": wire_job("nightly", false) })),
        "running-job/kill" => ok(json!({ "message": "Successfully killed running job" })),
        "run-now" => ok(json!({ "status": "completed", "sessionId": "run-9" })),
        _ => ok(json!({})),
    }
}

fn wire_job(id: &str, running: bool) -> Value {
    json!({
        "id": id,
        "source": format!("/home/demo/.config/goose/scheduled-recipes/{id}.yaml"),
        "cron": "0 0 2 * * *",
        "lastRun": null,
        "currentlyRunning": running,
        "paused": false,
        "currentSessionId": null,
        "jobStartTime": null,
    })
}

fn wire_session(id: &str) -> Value {
    json!({ "sessionId": id, "cwd": "/home/demo", "title": null })
}

impl Harness {
    /// One poll tick's fetch, run to completion. `poll_once` is an `async
    /// fn` on the context, so it has to go on the same executor the
    /// screen's `use_future` would put it on.
    fn poll(&mut self) {
        self.with(|ctx| {
            let ctx = *ctx;
            spawn_forever(async move {
                poll_once(&ctx).await;
            });
        });
        self.settle();
    }

    fn runs(&self) -> Vec<String> {
        self.with(|ctx| {
            ctx.scheduler
                .history
                .peek()
                .items
                .iter()
                .map(|info| info.session_id.clone())
                .collect()
        })
    }

    fn jobs(&self) -> Vec<String> {
        self.with(|ctx| {
            ctx.scheduler
                .list
                .peek()
                .items
                .iter()
                .map(|job| job.id.clone())
                .collect()
        })
    }
}

mod fetch;
mod mutations;
mod navigation;
mod presentation;
mod runs;
