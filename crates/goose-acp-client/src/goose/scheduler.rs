//! Scheduler: `_goose/unstable/schedules/*` — the recipes goose runs on a
//! cron, and what a phone does about one that is misbehaving.
//!
//! # Casing
//!
//! Uniformly camelCase, requests included — which is not the same statement
//! as `rename_all`, and this module's ban on the blanket attribute still
//! holds. goose puts `#[serde(rename_all = "camelCase")]` on every type in
//! `goose-sdk-types/src/custom_requests/schedule.rs`, so each two-word field
//! here carries its own rename and the single-word ones carry none.
//!
//! Worth seeing beside its neighbour: `RecipeListEntry` is `snake_case` on the
//! same server, so `recipes/schedule` takes `cron_schedule` while
//! `schedules/update` takes `cron`. Two spellings of one idea, one method
//! apart, and neither server rejects the other's.
//!
//! # What is not here
//!
//! `schedules/create` needs a whole `RecipeDto` — that is authoring a recipe,
//! which this app does not do. Schedules are born on the Recipes detail via
//! `recipes/schedule`, which produces a real job in this same list.
//!
//! `schedules/running-job/inspect` returns nothing that is not already in
//! [`ScheduledJob`] or derivable from [`ScheduledJob::job_start_time`]. A
//! button whose result repeats the row it was pressed on is design rule 11's
//! exact target.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{LIST_TIMEOUT, MUTATE_TIMEOUT};
use crate::client::AcpClient;
use crate::error::AcpError;
use crate::types::SessionInfo;

const LIST: &str = "_goose/unstable/schedules/list";
const UPDATE: &str = "_goose/unstable/schedules/update";
const DELETE: &str = "_goose/unstable/schedules/delete";
const PAUSE: &str = "_goose/unstable/schedules/pause";
const UNPAUSE: &str = "_goose/unstable/schedules/unpause";
const RUN_NOW: &str = "_goose/unstable/schedules/run-now";
const SESSIONS: &str = "_goose/unstable/schedules/sessions/list";
const KILL: &str = "_goose/unstable/schedules/running-job/kill";

/// How long a `run-now` may stay pending.
///
/// `schedules/run-now` does not answer until the run is **over**:
/// `on_run_schedule_now` awaits `scheduler.run_now(&id)` and only then
/// resolves `Completed` or `Cancelled`, so the response time is a whole agent
/// turn. Six hours is therefore not a deadline anybody is expected to reach —
/// it exists so a socket that dies quietly cannot leak a pending request for
/// the life of the process.
///
/// It is safe to be wrong about, which is why it is a plain number rather
/// than `Duration::MAX` and a paragraph about how `tokio::time::timeout`
/// handles an overflowing deadline. Nothing waits on this call: the screen
/// polls `schedules/list`, which is authoritative, and
/// [`AcpError::Timeout`] here means "we stopped listening", not "the run
/// failed" — so the caller says nothing rather than something untrue.
const RUN_TIMEOUT: Duration = Duration::from_hours(6);

/// One job on the scheduler's list.
///
/// `currently_running` and `paused` carry no `default`: `acp-schema.json`
/// marks both required, and inventing `false` for a field the server stopped
/// sending would paint a running job as idle. The three `Option`s are the
/// three the schema declares nullable, and nothing here is
/// `skip_serializing_if`-ed — see this module's parent for why the round-trip
/// fixtures need the `null`s spelled out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledJob {
    /// The recipe's file stem — `nightly-dependency-audit`. Both the
    /// identifier every mutation takes as `scheduleId` and the only name a
    /// job has, which is why a screen humanises it rather than printing it.
    pub id: String,
    /// Absolute path of the recipe YAML on the server.
    pub source: String,
    /// The cadence the scheduler holds: usually the six-field form goose
    /// expands out of the five-field one
    /// [`AcpClient::recipes_schedule`] takes, seconds first. Any other
    /// shape arrives as written — nothing here parses it.
    pub cron: String,
    /// When the job last fired, RFC 3339 — `None` before it ever has,
    /// sent as an absent key or an explicit `null`.
    #[serde(rename = "lastRun")]
    pub last_run: Option<String>,
    /// A run is writing into a session at listing time — `currentlyRunning`
    /// on the wire, and required there, so an absent key fails the parse
    /// rather than reading as an idle job.
    #[serde(rename = "currentlyRunning")]
    pub currently_running: bool,
    /// The schedule is on hold — a statement about the next fire only,
    /// not the run in flight: goose pauses the schedule, not the process.
    pub paused: bool,
    /// The session the run in flight is writing into — what "Watch it run"
    /// opens.
    #[serde(rename = "currentSessionId")]
    pub current_session_id: Option<String>,
    /// RFC3339 start of the run in flight. This is the only source for
    /// "running 4m", which is why `running-job/inspect` is not worth a call.
    #[serde(rename = "jobStartTime")]
    pub job_start_time: Option<String>,
    /// Serde catch-all: keys goose sent with the job that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What a job is doing, in the order a reader needs to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleState {
    /// A run is going: [`ScheduledJob::currently_running`] said so, and it
    /// outranks a pause.
    Running,
    /// The next fire is held: [`ScheduledJob::paused`] said so, and a run
    /// already in flight is untouched.
    Paused,
    /// Neither flag is set: the cadence is live and will fire.
    Scheduled,
}

impl ScheduledJob {
    /// Running outranks paused outranks scheduled.
    ///
    /// The two flags are independent on the server — goose pauses the
    /// *schedule*, not the process, so a job can be flagged paused while a
    /// run it started is still going. What is happening now is what a reader
    /// needs first; a pause is a statement about the next fire.
    #[must_use]
    pub const fn state(&self) -> ScheduleState {
        if self.currently_running {
            ScheduleState::Running
        } else if self.paused {
            ScheduleState::Paused
        } else {
            ScheduleState::Scheduled
        }
    }
}

impl ScheduleState {
    /// The `.dot` modifier this state wears, so no screen maps a state to a
    /// colour of its own.
    ///
    /// Mapping lives here for the reason [`SessionInfo::kind_label`] does:
    /// the crate that knows what the protocol means is the one that should
    /// decide what it looks like, and it is the only place a test can hold
    /// the mapping without mounting anything.
    #[must_use]
    pub const fn dot(self) -> &'static str {
        match self {
            Self::Running => "busy",
            Self::Paused => "off",
            Self::Scheduled => "on",
        }
    }

    /// The bare word for this state. Callers with more to say — how long a
    /// run has been going, what cadence a scheduled job is on — say it around
    /// this rather than instead of it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Scheduled => "scheduled",
        }
    }
}

/// How a `run-now` ended.
///
/// goose declares a closed two-variant enum under a blanket
/// `rename_all = "camelCase"` whose variants happen to be one word each —
/// the [`crate::SourceType`] accident again, so each variant names its own
/// wire string here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunStatus {
    /// The run ran itself out — spelled `completed` on the wire, and
    /// carrying the session it wrote into in
    /// [`RunNowResponse::session_id`].
    #[serde(rename = "completed")]
    Completed,
    /// The run was stopped before it ever got a session, spelled
    /// `cancelled` on the wire — [`RunNowResponse::session_id`] stays
    /// `None`.
    #[serde(rename = "cancelled")]
    Cancelled,
}

/// The `schedules/run-now` result, once the run has finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunNowResponse {
    /// Which of the two endings happened. The reply arrives only once the
    /// run is over — `session_id` below is its second statement.
    pub status: RunStatus,
    /// The session the run wrote into. Absent on a cancellation, which never
    /// got one.
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
    /// Serde catch-all: keys goose sent with the reply that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The `schedules/list` reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSchedulesResponse {
    /// Every job the scheduler holds — running, paused and idle alike;
    /// nothing here filters.
    pub jobs: Vec<ScheduledJob>,
    /// Serde catch-all: keys goose sent with the reply that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The `schedules/update` reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateScheduleResponse {
    /// The job as goose re-read it after the write. goose builds this by
    /// re-listing internally, so it is the stored value and not an echo of
    /// the request.
    pub job: ScheduledJob,
    /// Serde catch-all: keys goose sent with the reply that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The `schedules/running-job/kill` reply: a sentence and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KillRunningJobResponse {
    /// goose's own sentence — "Successfully killed running job 'x'". Parsed
    /// to prove the shape and then dropped: design rule 8 keeps a backend
    /// string off the screen, and the caller has better words.
    pub message: String,
    /// Serde catch-all: keys goose sent with the reply that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The `schedules/sessions/list` result.
///
/// The one response in this module that is **not** put through
/// [`crate::assert_round_trip`], and the reason is a type from another
/// namespace: its elements are base-ACP [`SessionInfo`], which derives
/// `Deserialize` only — nothing in this crate has ever needed to *send* a
/// session listing — so the round-trip helper cannot be pointed at it.
/// Adding `Serialize` would mean editing `types/`, whose rules are
/// deliberately not this module's.
///
/// `extra` still does its other job, and this type's test still asserts it is
/// empty: a sibling key of `sessions` that nothing here claims would show up
/// there.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ListScheduleSessionsResponse {
    /// The job's past runs, newest first, in the same [`SessionInfo`]
    /// shape `session/list` answers with — one record type, whichever
    /// list it arrived on.
    pub sessions: Vec<SessionInfo>,
    /// Serde catch-all: keys goose sent with the reply that this struct
    /// does not model land here instead of being dropped.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ---------------------------------------------------------------- requests
//
// Free functions over plain data, so every wire spelling is checkable without
// a socket. `tests/contract.rs` checks the same literals against goose's own
// declaration of each method; the unit tests below check that these builders
// produce those literals. Builder == literal here, literal ⊆ goose's keys
// there.

fn list_params() -> Value {
    json!({})
}

fn id_params(schedule_id: &str) -> Value {
    json!({ "scheduleId": schedule_id })
}

fn update_params(schedule_id: &str, cron: &str) -> Value {
    json!({ "scheduleId": schedule_id, "cron": cron })
}

fn sessions_params(schedule_id: &str, limit: u32) -> Value {
    json!({ "scheduleId": schedule_id, "limit": limit })
}

/// `kill` names its argument `jobId`, and it is the *schedule's* id all the
/// same: `on_kill_running_job` hands it straight to `kill_running_job`, and
/// its sibling `on_inspect_running_job` resolves the identical argument with
/// `.find(|job| job.id == req.job_id)`.
///
/// One method in this namespace spelling it differently from the other seven
/// is exactly the kind of thing that passes both sides' unit tests and fails
/// in the app, which is why it has a function and a test of its own.
fn kill_params(job_id: &str) -> Value {
    json!({ "jobId": job_id })
}

/// Which of the two methods a pause toggle sends.
///
/// A function rather than an `if` at the call site so the pair is stated once
/// and pinned by a test: two method strings differing by two letters is
/// precisely the typo the contract test exists for.
const fn pause_method(paused: bool) -> &'static str {
    if paused {
        PAUSE
    } else {
        UNPAUSE
    }
}

/// A response body this crate cannot parse is the server breaking the
/// contract, not a feature being off — `Transport` says that without
/// inventing an error variant for a case the round-trip tests exist to keep
/// from happening.
fn unreadable(method: &str, error: &serde_json::Error) -> AcpError {
    AcpError::Transport(format!("{method} returned {error}"))
}

impl AcpClient {
    /// Every job the scheduler holds.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] on a server started without
    /// `--enable-scheduler` — goose answers `-32601` with "Scheduled recipe
    /// execution is not enabled" in `data` — or one predating the namespace;
    /// otherwise as [`AcpClient::request_with_timeout`].
    pub async fn schedules_list(&self) -> Result<Vec<ScheduledJob>, AcpError> {
        let raw = self
            .goose_request(LIST, list_params(), LIST_TIMEOUT)
            .await?;
        let parsed: ListSchedulesResponse =
            serde_json::from_value(raw).map_err(|e| unreadable(LIST, &e))?;
        Ok(parsed.jobs)
    }

    /// Move a job to a different cadence. Returns the job as goose re-read it.
    ///
    /// Takes only `{scheduleId, cron}`, which is why editing a cadence works
    /// for **every** job — including ones the desktop created from a recipe
    /// this phone could not author.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] when the scheduler is off; [`AcpError::Rpc`]
    /// `-32002` for an id that is gone and `-32602` for a cron goose will not
    /// parse (which the sheet cannot produce); otherwise as
    /// [`AcpClient::request_with_timeout`].
    pub async fn schedules_update(
        &self,
        schedule_id: &str,
        cron: &str,
    ) -> Result<ScheduledJob, AcpError> {
        let raw = self
            .goose_request(UPDATE, update_params(schedule_id, cron), MUTATE_TIMEOUT)
            .await?;
        let parsed: UpdateScheduleResponse =
            serde_json::from_value(raw).map_err(|e| unreadable(UPDATE, &e))?;
        Ok(parsed.job)
    }

    /// Pause or resume, whichever the flag asks for.
    ///
    /// One wrapper for two methods because it is one control: a screen that
    /// picked between `pause` and `unpause` at the call site would be holding
    /// the pair in two places.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] when the scheduler is off; [`AcpError::Rpc`]
    /// `-32002` for an unknown id; otherwise as
    /// [`AcpClient::request_with_timeout`].
    pub async fn schedules_set_paused(
        &self,
        schedule_id: &str,
        paused: bool,
    ) -> Result<(), AcpError> {
        self.goose_request(pause_method(paused), id_params(schedule_id), MUTATE_TIMEOUT)
            .await?;
        Ok(())
    }

    /// Run a job now, out of band.
    ///
    /// **This does not return until the run is over.** Call it from a task
    /// nothing is waiting on: it resolves after a whole agent turn, and a
    /// socket that dies in the meantime leaves the job running on the server,
    /// where the next [`AcpClient::schedules_list`] finds it.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] when the scheduler is off;
    /// [`AcpError::Closed`] or [`AcpError::Timeout`] if this client stops
    /// listening (the run is unaffected either way); [`AcpError::Rpc`]
    /// `-32002` for an unknown id.
    pub async fn schedules_run_now(&self, schedule_id: &str) -> Result<RunNowResponse, AcpError> {
        let raw = self
            .goose_request(RUN_NOW, id_params(schedule_id), RUN_TIMEOUT)
            .await?;
        serde_json::from_value(raw).map_err(|e| unreadable(RUN_NOW, &e))
    }

    /// Stop the run in flight. `schedule_id` is the schedule's own id — see
    /// `kill_params` for why the wire key says `jobId`.
    ///
    /// goose's success message is parsed and discarded: the shape is worth
    /// checking, the sentence is not worth showing.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] when the scheduler is off; [`AcpError::Rpc`]
    /// `-32002` for an unknown id and `-32602` when nothing is running.
    pub async fn schedules_kill(&self, schedule_id: &str) -> Result<(), AcpError> {
        let raw = self
            .goose_request(KILL, kill_params(schedule_id), MUTATE_TIMEOUT)
            .await?;
        let _parsed: KillRunningJobResponse =
            serde_json::from_value(raw).map_err(|e| unreadable(KILL, &e))?;
        Ok(())
    }

    /// The job's run history, newest first.
    ///
    /// The entries are base-ACP [`SessionInfo`] — goose builds them with the
    /// same `build_session_info` that answers `session/list` — so the run
    /// history is the type the Chats list already renders and `session/load`
    /// already replays. `limit` is a parameter and never an `Option` because
    /// goose marks it required: a call that omitted it would be `-32602`.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] when the scheduler is off; otherwise as
    /// [`AcpClient::request_with_timeout`].
    pub async fn schedules_sessions(
        &self,
        schedule_id: &str,
        limit: u32,
    ) -> Result<Vec<SessionInfo>, AcpError> {
        let raw = self
            .goose_request(SESSIONS, sessions_params(schedule_id, limit), LIST_TIMEOUT)
            .await?;
        let parsed: ListScheduleSessionsResponse =
            serde_json::from_value(raw).map_err(|e| unreadable(SESSIONS, &e))?;
        Ok(parsed.sessions)
    }

    /// Remove a job outright. The recipe file it points at stays.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] when the scheduler is off; [`AcpError::Rpc`]
    /// `-32002` for an id that is already gone.
    pub async fn schedules_delete(&self, schedule_id: &str) -> Result<(), AcpError> {
        self.goose_request(DELETE, id_params(schedule_id), MUTATE_TIMEOUT)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap or a wrong-variant panic is the check"
)]
mod tests;
