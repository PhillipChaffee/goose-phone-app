use std::sync::{LazyLock, Mutex};

use serde_json::{json, Value};

use crate::rpc::Out;
use crate::state::{now_epoch, stamp, Fixtures, Kind, Shared, State};

use super::{required_str, scheduler_disabled, Handled};

const PREFIX: &str = "_goose/unstable/schedules/";

const LIST: &str = "_goose/unstable/schedules/list";
const UPDATE: &str = "_goose/unstable/schedules/update";
const DELETE: &str = "_goose/unstable/schedules/delete";
const PAUSE: &str = "_goose/unstable/schedules/pause";
const UNPAUSE: &str = "_goose/unstable/schedules/unpause";
const RUN_NOW: &str = "_goose/unstable/schedules/run-now";
const SESSIONS: &str = "_goose/unstable/schedules/sessions/list";
const KILL: &str = "_goose/unstable/schedules/running-job/kill";

const OWNED: [&str; 8] = [
    LIST, UPDATE, DELETE, PAUSE, UNPAUSE, RUN_NOW, SESSIONS, KILL,
];

const RUN_WINDOW: i64 = 20;

const SEEDED_RUN_WINDOW: i64 = 30 * 60;

static SCHEDULES: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::seeded()));

pub(crate) fn handle(method: &str, params: &Value, state: &Shared, _out: &Out) -> Handled {
    if !method.starts_with(PREFIX) {
        return None;
    }
    let (fixtures, no_scheduler, runs) = {
        let state = state.lock().unwrap();
        (state.fixtures, state.no_scheduler, scheduled_runs(&state))
    };
    answer(
        method,
        params,
        fixtures,
        no_scheduler,
        &runs,
        &mut SCHEDULES.lock().unwrap(),
    )
}

fn answer(
    method: &str,
    params: &Value,
    fixtures: Fixtures,
    no_scheduler: bool,
    runs: &[Run],
    store: &mut Store,
) -> Handled {
    if !OWNED.contains(&method) {
        return None;
    }
    if no_scheduler {
        return Some(Err(scheduler_disabled()));
    }
    let now = now_epoch();
    store.reap(now);

    let result = match method {
        LIST => store.list(fixtures, runs, now),
        UPDATE => match (
            required_str(params, "scheduleId"),
            required_str(params, "cron"),
        ) {
            (Ok(id), Ok(cron)) => store.update(id, cron, runs, now),
            (Err(bad), _) | (_, Err(bad)) => Err(bad),
        },
        DELETE => required_str(params, "scheduleId").and_then(|id| store.delete(id)),
        PAUSE => required_str(params, "scheduleId").and_then(|id| store.set_paused(id, true)),
        UNPAUSE => required_str(params, "scheduleId").and_then(|id| store.set_paused(id, false)),
        RUN_NOW => required_str(params, "scheduleId").and_then(|id| store.run_now(id, runs, now)),
        KILL => required_str(params, "jobId").and_then(|id| store.kill(id)),
        SESSIONS => match (
            required_str(params, "scheduleId"),
            required_u64(params, "limit"),
        ) {
            (Ok(id), Ok(limit)) => store.sessions(id, limit, runs),
            (Err(bad), _) | (_, Err(bad)) => Err(bad),
        },
        _ => return None,
    };
    Some(result)
}

fn required_u64(params: &Value, key: &str) -> Result<usize, (i64, String)> {
    params
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| {
            (
                -32602,
                format!("`{key}` is required and must be an integer"),
            )
        })
}

fn not_found(id: &str) -> (i64, String) {
    (-32002, format!("schedule not found: {id}"))
}

#[derive(Debug, Clone)]
struct Job {
    id: String,
    source: String,
    cron: String,
    last_run: Option<String>,
    paused: bool,
    session_title: Option<&'static str>,
    running_until: Option<i64>,
    started_at: Option<String>,
}

impl Job {
    fn dto(&self, runs: &[Run]) -> Value {
        let running = self.running_until.is_some();
        let mut dto = json!({
            "id": self.id,
            "source": self.source,
            "cron": self.cron,
            "currentlyRunning": running,
            "paused": self.paused,
        });
        if let Some(last_run) = &self.last_run {
            dto["lastRun"] = Value::String(last_run.clone());
        }
        if let Some(started) = &self.started_at {
            dto["jobStartTime"] = Value::String(started.clone());
        }
        if running {
            if let Some(session) = self.newest_run(runs) {
                dto["currentSessionId"] = Value::String(session.id.clone());
            }
        }
        dto
    }

    fn newest_run<'a>(&self, runs: &'a [Run]) -> Option<&'a Run> {
        let title = self.session_title?;
        runs.iter().find(|run| run.title == title)
    }
}

#[derive(Debug)]
struct Store {
    jobs: Vec<Job>,
    broken_list_served: bool,
}

impl Store {
    fn seeded() -> Self {
        Self {
            jobs: seed(now_epoch()),
            broken_list_served: false,
        }
    }

    fn reap(&mut self, now: i64) {
        for job in &mut self.jobs {
            if job.running_until.is_some_and(|until| now >= until) {
                job.running_until = None;
                job.started_at = None;
                job.last_run = Some(stamp(now).rfc3339);
            }
        }
    }

    fn find(&mut self, id: &str) -> Result<&mut Job, (i64, String)> {
        self.jobs
            .iter_mut()
            .find(|job| job.id == id)
            .ok_or_else(|| not_found(id))
    }

    fn list(
        &mut self,
        fixtures: Fixtures,
        runs: &[Run],
        _now: i64,
    ) -> Result<Value, (i64, String)> {
        match fixtures {
            Fixtures::Empty => return Ok(json!({"jobs": []})),
            Fixtures::Broken if !self.broken_list_served => {
                self.broken_list_served = true;
                return Err((
                    -32603,
                    "Failed to list schedules: could not read \
                     /home/demo/.local/share/goose/schedule.json"
                        .to_string(),
                ));
            }
            Fixtures::Full | Fixtures::Broken => {}
        }
        let jobs: Vec<Value> = self.jobs.iter().map(|job| job.dto(runs)).collect();
        Ok(json!({ "jobs": jobs }))
    }

    fn update(
        &mut self,
        id: &str,
        cron: &str,
        runs: &[Run],
        _now: i64,
    ) -> Result<Value, (i64, String)> {
        let job = self.find(id)?;
        job.cron = cron.to_string();
        Ok(json!({ "job": job.dto(runs) }))
    }

    fn delete(&mut self, id: &str) -> Result<Value, (i64, String)> {
        let before = self.jobs.len();
        self.jobs.retain(|job| job.id != id);
        if self.jobs.len() == before {
            return Err(not_found(id));
        }
        Ok(json!({}))
    }

    fn set_paused(&mut self, id: &str, paused: bool) -> Result<Value, (i64, String)> {
        self.find(id)?.paused = paused;
        Ok(json!({}))
    }

    fn run_now(&mut self, id: &str, runs: &[Run], now: i64) -> Result<Value, (i64, String)> {
        let job = self.find(id)?;
        job.running_until = Some(now + RUN_WINDOW);
        job.started_at = Some(stamp(now).rfc3339);
        let session = job.newest_run(runs).map(|run| run.id.clone());
        let mut reply = json!({ "status": "completed" });
        if let Some(session) = session {
            reply["sessionId"] = Value::String(session);
        }
        Ok(reply)
    }

    fn kill(&mut self, id: &str) -> Result<Value, (i64, String)> {
        let job = self.find(id)?;
        if job.running_until.is_none() {
            return Err((-32602, format!("job '{id}' is not running")));
        }
        job.running_until = None;
        job.started_at = None;
        Ok(json!({"message": format!("Successfully killed running job '{id}'")}))
    }

    fn sessions(&mut self, id: &str, limit: usize, runs: &[Run]) -> Result<Value, (i64, String)> {
        let job = self.find(id)?;
        let title = job.session_title;
        let sessions: Vec<Value> = runs
            .iter()
            .filter(|run| Some(run.title.as_str()) == title)
            .take(limit)
            .map(|run| run.info.clone())
            .collect();
        Ok(json!({ "sessions": sessions }))
    }
}

#[derive(Debug, Clone)]
struct Run {
    title: String,
    id: String,
    info: Value,
}

fn scheduled_runs(state: &State) -> Vec<Run> {
    let mut runs: Vec<Run> = state
        .sessions
        .iter()
        .filter(|(_, data)| data.kind == Kind::Scheduled)
        .map(|(id, data)| Run {
            title: data.title.clone(),
            id: id.clone(),
            info: json!({
                "sessionId": id,
                "cwd": data.cwd,
                "additionalDirectories": [],
                "title": data.title,
                "updatedAt": data.updated_at,
                "_meta": {
                    "messageCount": data.message_count,
                    "createdAt": data.created_at,
                    "lastMessageAt": data.sort_at,
                    "userSetName": data.user_set_name,
                    "sessionType": data.kind.as_wire(),
                    "hasRecipe": true,
                    "lastMessageSnippet": data.snippet,
                },
            }),
        })
        .collect();
    runs.sort_by(|a, b| {
        b.info["updatedAt"]
            .as_str()
            .cmp(&a.info["updatedAt"].as_str())
    });
    runs
}

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

const SCHEDULED_DIR: &str = "/home/demo/.config/goose/scheduled-recipes";

const LONG_ID: &str =
    "quarterly-dependency-licence-and-security-audit-across-every-workspace-crate";

fn seed(now: i64) -> Vec<Job> {
    vec![
        Job {
            id: "nightly-dependency-audit".to_string(),
            source: format!("{SCHEDULED_DIR}/nightly-dependency-audit.yaml"),
            cron: "0 30 2 * * *".to_string(),
            last_run: Some(stamp(now - 4 * MINUTE).rfc3339),
            paused: false,
            session_title: Some("Nightly dependency audit"),
            running_until: Some(now + SEEDED_RUN_WINDOW),
            started_at: Some(stamp(now - 4 * MINUTE).rfc3339),
        },
        Job {
            id: "weekly-changelog-digest".to_string(),
            source: format!("{SCHEDULED_DIR}/weekly-changelog-digest.yaml"),
            cron: "0 0 9 * * 1".to_string(),
            last_run: Some(stamp(now - 6 * DAY).rfc3339),
            paused: true,
            session_title: Some("Weekly changelog digest"),
            running_until: None,
            started_at: None,
        },
        Job {
            id: LONG_ID.to_string(),
            source: format!("{SCHEDULED_DIR}/{LONG_ID}.yaml"),
            cron: "0 0 6 1 * *".to_string(),
            last_run: None,
            paused: false,
            session_title: None,
            running_until: None,
            started_at: None,
        },
        Job {
            id: "staging-smoke-tests-during-office-hours".to_string(),
            source: format!("{SCHEDULED_DIR}/staging-smoke-tests-during-office-hours.yaml"),
            cron: "*/15 9-17 * * 1-5".to_string(),
            last_run: Some(stamp(now - 40 * MINUTE).rfc3339),
            paused: false,
            session_title: None,
            running_until: None,
            started_at: None,
        },
    ]
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    reason = "test fixtures: a failing unwrap is the failing check"
)]
mod tests;
