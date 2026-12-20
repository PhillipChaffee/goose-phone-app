//! The scheduler: `_goose/unstable/schedules/*`, backed by four canned jobs
//! that never touch a `schedule.json`.
//!
//! # Exact spellings only
//!
//! Seven of the eight methods read `scheduleId`; `running-job/kill` reads
//! `jobId`, for the same value. That asymmetry is goose's, and a mock generous
//! enough to answer to either would sign off a client that then fails against
//! the real server — which is the entire bug this crate exists to prevent.
//! Unknown keys are *ignored* rather than rejected, because that is what serde
//! does on the real server: a request whose only id is spelled the other way
//! looks, to goose, like a request with no id at all.
//!
//! # What is not answered
//!
//! `schedules/create` and `schedules/running-job/inspect` return `None` and
//! fall through to [`super::dispatch`]'s `-32601`. The app sends neither —
//! `create` needs a whole recipe body, and `inspect` returns nothing that is
//! not already on the list row — and answering a method nothing sends would be
//! inventing a contract.
//!
//! # Absent, not null
//!
//! goose puts `skip_serializing_if = "Option::is_none"` on `lastRun`,
//! `currentSessionId` and `jobStartTime`, so a job that has never run arrives
//! with those keys *missing*. This omits them for the same reason the skills
//! mock omits `supportingFiles`: it is the common shape, and it is the one
//! shape the client's round-trip fixtures structurally cannot cover.
//!
//! # Time, because the mock cannot block
//!
//! `schedules/run-now` does not answer on the real server until the run has
//! finished. [`super::dispatch`] runs inside the connection's read loop — only
//! `session/prompt` gets a `tokio::spawn` — so a handler that slept would
//! block the whole socket, and every other request behind it.
//!
//! So run-now answers immediately and stamps a *wall clock*: the job reports
//! `currentlyRunning: true` until it passes. That is not a lie about the
//! server so much as a real transient of it — the scheduler's own bookkeeping
//! clears `currently_running` after the run resolves, so a run that finished
//! quickly does list as running for a moment. Stretching that moment to
//! [`RUN_WINDOW`] is what makes the busy dot, the "running 4m" copy and the
//! app's five-second polling cadence reachable on a Mac.
//!
//! # State
//!
//! The store is a process-wide [`LazyLock`], like the recipes one and for the
//! same reason: schedules are a file on the server's disk, so a pause set over
//! one socket is visible over the next. Keeping it here also keeps the whole
//! feature to one file.

use std::sync::{LazyLock, Mutex};

use serde_json::{json, Value};

use crate::rpc::Out;
use crate::state::{now_epoch, stamp, Fixtures, Kind, Shared, State};

use super::{scheduler_disabled, Handled};

/// Cheap gate so the locks below are only taken for a method that could be
/// ours: `handle` sits on the path of every request `core` did not answer.
const PREFIX: &str = "_goose/unstable/schedules/";

const LIST: &str = "_goose/unstable/schedules/list";
const UPDATE: &str = "_goose/unstable/schedules/update";
const DELETE: &str = "_goose/unstable/schedules/delete";
const PAUSE: &str = "_goose/unstable/schedules/pause";
const UNPAUSE: &str = "_goose/unstable/schedules/unpause";
const RUN_NOW: &str = "_goose/unstable/schedules/run-now";
const SESSIONS: &str = "_goose/unstable/schedules/sessions/list";
const KILL: &str = "_goose/unstable/schedules/running-job/kill";

/// The eight methods this mock owns. Anything else under [`PREFIX`] falls
/// through to the `-32601`, which is what the app reads as "not offered".
const OWNED: [&str; 8] = [
    LIST, UPDATE, DELETE, PAUSE, UNPAUSE, RUN_NOW, SESSIONS, KILL,
];

/// How long a job keeps reporting itself as running after `run-now`.
///
/// Long enough to see the dot go amber, watch a poll or two land, and press
/// Kill; short enough that a fixture run does not sit busy forever. The app's
/// busy cadence is five seconds, so this is four ticks.
const RUN_WINDOW: i64 = 20;

/// The seeded job that arrives already running, so the busy state exists
/// without anybody having to press anything.
const SEEDED_RUN_WINDOW: i64 = 30 * 60;

static SCHEDULES: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::seeded()));

pub(crate) fn handle(method: &str, params: &Value, state: &Shared, _out: &Out) -> Handled {
    if !method.starts_with(PREFIX) {
        return None;
    }
    let (fixtures, no_scheduler, runs) = {
        let state = state.lock().unwrap();
        // Every scheduled session the mock holds, newest first — the pool a
        // job's history is drawn from. Read here, under the one lock, so
        // `answer` below is over plain data and a unit test can drive it.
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

/// The dispatch, over plain data so the tests can drive it without a socket or
/// the process-wide store.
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
    // `require_scheduler` fires before the request's id is resolved and before
    // its cron is parsed, so a scheduler-less server refuses every method in
    // the namespace whatever the params say.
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
        // `jobId`, and only `jobId` — see the module doc.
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

// ------------------------------------------------------------------ requests

/// A string field goose marks `required` in `acp-schema.json`.
fn required_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (i64, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, format!("`{key}` is required and must be a string")))
}

/// `limit` on `schedules/sessions/list`, which goose marks required — not an
/// optional page size with a default. A client that omits it gets a `-32602`
/// here for the same reason it would there.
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

// -------------------------------------------------------------------- errors

/// What goose answers for a schedule id nothing matches: ACP's
/// resource-not-found, from `schedule_not_found_or_internal`.
///
/// The real server puts `{"uri": id}` in `data` and this frame builder carries
/// only strings, so the *code* is the part the two can agree on — which is why
/// the wire test asserts on -32002 and never on the sentence.
fn not_found(id: &str) -> (i64, String) {
    (-32002, format!("schedule not found: {id}"))
}

// ---------------------------------------------------------------- the store

/// One scheduled job. A struct rather than the recipes mock's raw [`Value`]
/// because every field of `ScheduledJobDto` is modelled by the client, so
/// there is no unmodelled half to preserve — and because half of them are
/// mutated by the seven methods that are not `list`.
#[derive(Debug, Clone)]
struct Job {
    id: String,
    source: String,
    cron: String,
    last_run: Option<String>,
    paused: bool,
    /// Which seeded session is this job's history, by title. `None` for a job
    /// that has never produced one.
    session_title: Option<&'static str>,
    /// Epoch second at which the scheduler's bookkeeping clears the run, or
    /// `None` when nothing is running.
    running_until: Option<i64>,
    started_at: Option<String>,
}

impl Job {
    /// The wire shape, with the three nullable keys omitted rather than sent
    /// as `null` — see the module doc.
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
    /// Whether the `broken` fixture set has already spent its one failure.
    /// The point of that switch is the app's error-then-retry path, and a
    /// server that failed forever would only ever prove the first half of it.
    broken_list_served: bool,
}

impl Store {
    fn seeded() -> Self {
        Self {
            jobs: seed(now_epoch()),
            broken_list_served: false,
        }
    }

    /// Clear the runs whose window has passed, exactly as the scheduler's own
    /// bookkeeping would, and stamp their `lastRun` on the way out.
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

    /// goose re-lists internally and hands back the stored job, so a client
    /// can prove the cadence actually changed without a second call.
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
        // `completed` immediately, with the job still listing as running: the
        // module doc says why the mock cannot do it the other way round.
        let mut reply = json!({ "status": "completed" });
        if let Some(session) = session {
            reply["sessionId"] = Value::String(session);
        }
        Ok(reply)
    }

    fn kill(&mut self, id: &str) -> Result<Value, (i64, String)> {
        let job = self.find(id)?;
        if job.running_until.is_none() {
            // goose's `schedule_state_error` maps this to invalid_params, not
            // to a not-found: the job exists, it simply is not running.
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

// ------------------------------------------------------------- run history

/// One session the scheduler produced, ready to hand back.
#[derive(Debug, Clone)]
struct Run {
    title: String,
    id: String,
    /// The `SessionInfo` shape, built once so `sessions/list` is a filter.
    info: Value,
}

/// Every `Kind::Scheduled` session the mock holds, newest first.
///
/// Resolved against the live store at request time rather than baked into the
/// fixtures, so a history row opens onto a transcript `session/load` will
/// actually replay — and so nothing in `state.rs` has to move, which several
/// `core.rs` pagination tests count on.
fn scheduled_runs(state: &State) -> Vec<Run> {
    let mut runs: Vec<Run> = state
        .sessions
        .iter()
        .filter(|(_, data)| data.kind == Kind::Scheduled)
        .map(|(id, data)| Run {
            title: data.title.clone(),
            id: id.clone(),
            // `build_session_info` on the real server always attaches the full
            // `session_meta`, snippet included — unlike `session/list`, which
            // gates the snippet behind `includeLastMessageSnippet`. So this
            // listing carries more than a chats page does, and the app renders
            // both with the same row.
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
    // A HashMap has no order, and "newest first" is what the history claims.
    // The timestamps are RFC 3339 with a fixed offset, so lexicographic order
    // is chronological order.
    runs.sort_by(|a, b| {
        b.info["updatedAt"]
            .as_str()
            .cmp(&a.info["updatedAt"].as_str())
    });
    runs
}

// -------------------------------------------------------------------- fixtures

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

const SCHEDULED_DIR: &str = "/home/demo/.config/goose/scheduled-recipes";

/// The long one: a job id is a recipe file stem, and the row humanises it, so
/// this is the width the list row and the detail's top bar have to survive.
/// `docs/audit.js` stress-substitutes the longest text it finds, and short
/// fixtures give it nothing to bite on.
const LONG_ID: &str =
    "quarterly-dependency-licence-and-security-audit-across-every-workspace-crate";

/// Four jobs, chosen so every state the two screens draw is reachable without
/// editing this file:
///
/// - `nightly-dependency-audit` arrives **already running**, with a start time
///   four minutes ago — the busy dot, the "running 4m" copy, the Kill button
///   and "Watch it run" all have a subject the moment the mock starts. Its
///   history is a real seeded session, so the button opens a transcript that
///   replays.
/// - `weekly-changelog-digest` is **paused**: the off dot, and the banner on
///   its detail. It has a history too.
/// - [`LONG_ID`] has **never run** — `lastRun` absent rather than null — and is
///   the stress fixture.
/// - `staging-smoke-tests-during-office-hours` carries a cron this app's
///   grammar cannot hold, so the row reads "Runs on a schedule" and the
///   cadence row degrades to a fact instead of opening a sheet that would
///   rewrite it.
///
/// Dated against the moment the process started rather than a date written
/// into the file: a hardcoded timestamp reads "20 Aug" three weeks later, and
/// the relative-age copy is then never exercised by the thing it exists for.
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
            // Five-field, and a step and a range at that: legal cron that
            // `src/cron.rs` refuses rather than approximating.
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
