use super::*;
use crate::assert_round_trip;

/// A complete `schedules/list` response, in the shape goose sends one.
const FIXTURE: &str = include_str!("../../../tests/fixtures/scheduler.json");

const RUNNING: &str = "nightly-dependency-audit";
const PAUSED: &str = "weekly-changelog-digest";
const UNREADABLE_CRON: &str = "staging-smoke-tests-during-office-hours";

fn response() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn jobs() -> Vec<ScheduledJob> {
    assert_round_trip::<ListSchedulesResponse>(&response()).jobs
}

fn job(id: &str) -> ScheduledJob {
    jobs()
        .into_iter()
        .find(|job| job.id == id)
        .unwrap_or_else(|| panic!("fixture has no job {id}"))
}

// ---- wire shape ----

#[test]
fn every_job_round_trips_with_nothing_left_over() {
    let raw = response();
    for entry in raw["jobs"].as_array().unwrap() {
        let job: ScheduledJob = assert_round_trip(entry);
        assert!(
            job.extra.is_empty(),
            "unmodelled keys on {}: {:?}",
            job.id,
            job.extra.keys().collect::<Vec<_>>()
        );
    }
}

/// `extra` is the whole point of the flatten, and a fixture whose every
/// key is modelled cannot prove it: a job that round-trips proves only
/// that nothing was *renamed*. A field goose grows tomorrow has to come
/// back out the way it went in, or `extra.is_empty()` elsewhere stops
/// meaning "we model everything".
#[test]
fn a_field_this_crate_does_not_model_survives_the_round_trip() {
    let mut raw = response();
    raw["jobs"][0]["retryPolicy"] = json!({"maxRetries": 2});
    raw["jobs"][0]["nextRun"] = json!("2026-08-26T02:30:00+00:00");
    // Top-level too: `ListSchedulesResponse` carries its own flatten.
    raw["nextCursor"] = json!("page-2");

    let parsed: ListSchedulesResponse = assert_round_trip(&raw);
    assert_eq!(parsed.extra["nextCursor"], json!("page-2"));
    let first = &parsed.jobs[0];
    assert_eq!(first.extra["retryPolicy"], json!({"maxRetries": 2}));
    assert_eq!(first.extra["nextRun"], json!("2026-08-26T02:30:00+00:00"));
    assert_eq!(
        first.extra.len(),
        2,
        "a modelled field leaked into extra: {:?}",
        first.extra.keys().collect::<Vec<_>>()
    );
}

/// The shape a real goose sends for a job that has never run.
///
/// `lastRun`, `currentSessionId` and `jobStartTime` all carry
/// `skip_serializing_if = "Option::is_none"` on the server, so they arrive
/// *absent* rather than as `null`. The fixture spells them out because
/// `assert_round_trip` compares both directions and this crate re-emits
/// `None` as `null` — so absence is the one wire shape a round-trip test
/// structurally cannot cover, and it is the common one.
#[test]
fn the_optional_keys_may_be_absent_entirely() {
    let bare = json!({
        "id": "fresh-job",
        "source": "/home/demo/.config/goose/scheduled-recipes/fresh-job.yaml",
        "cron": "0 0 9 * * *",
        "currentlyRunning": false,
        "paused": false,
    });
    let job: ScheduledJob = serde_json::from_value(bare).unwrap();
    assert_eq!(job.last_run, None);
    assert_eq!(job.current_session_id, None);
    assert_eq!(job.job_start_time, None);
    assert_eq!(job.state(), ScheduleState::Scheduled);
    assert!(job.extra.is_empty());
}

#[test]
fn typed_fields_are_read_not_merely_accepted() {
    let running = job(RUNNING);
    assert!(running.currently_running && !running.paused);
    assert_eq!(
        running.job_start_time.as_deref(),
        Some("2026-08-25T09:34:12.881204+00:00")
    );
    assert_eq!(running.current_session_id.as_deref(), Some("20260825_9"));
    assert_eq!(running.cron, "0 30 2 * * *");
    assert!(running.source.ends_with("nightly-dependency-audit.yaml"));

    let paused = job(PAUSED);
    assert!(paused.paused && !paused.currently_running);
    assert_eq!(paused.current_session_id, None);
    assert!(paused.last_run.is_some());
}

/// The audit's stress pass substitutes the longest text it finds; the
/// fixture has to give it something to bite on, so guard the length
/// against a well-meaning tidy.
#[test]
fn the_fixture_carries_an_overlong_id_and_an_unreadable_cron() {
    let longest = jobs()
        .into_iter()
        .max_by_key(|job| job.id.len())
        .unwrap()
        .id;
    assert!(
        longest.len() > 60,
        "longest fixture id is only {} chars",
        longest.len()
    );
    // A cron `src/cron.rs` cannot hold, so the app's "Runs on a schedule"
    // fallback and its read-only cadence row are both reachable from the
    // mock without editing a fixture.
    assert_eq!(job(UNREADABLE_CRON).cron, "*/15 9-17 * * 1-5");
}

#[test]
fn a_schedule_session_listing_parses_into_the_type_chats_renders() {
    let raw = json!({
        "sessions": [{
            "sessionId": "20260825_9",
            "cwd": "/home/demo",
            "additionalDirectories": [],
            "title": "Nightly dependency audit",
            "updatedAt": "2026-08-25T09:34:12.881204+00:00",
            "_meta": {
                "messageCount": 2,
                "createdAt": "2026-08-25T09:34:12.881204+00:00",
                "userSetName": false,
                "sessionType": "scheduled",
                "hasRecipe": true,
                "lastMessageSnippet": "No new advisories since yesterday."
            }
        }]
    });
    // Not `assert_round_trip`: see the note on `ListScheduleSessionsResponse`
    // — `SessionInfo` is base ACP and deserialize-only, so `extra` plus
    // typed values is the whole check available here.
    let parsed: ListScheduleSessionsResponse = serde_json::from_value(raw).unwrap();
    assert!(parsed.extra.is_empty(), "{:?}", parsed.extra);
    let first = &parsed.sessions[0];
    assert_eq!(first.session_id, "20260825_9");
    assert_eq!(first.display_title(), "Nightly dependency audit");
    assert_eq!(first.kind_label(), Some("Scheduled"));
    assert_eq!(first.message_count(), Some(2));
    assert_eq!(first.cwd.as_deref(), Some("/home/demo"));
}

#[test]
fn run_status_spellings_match_the_schema() {
    assert_eq!(
        serde_json::to_value(RunStatus::Completed).unwrap(),
        "completed"
    );
    assert_eq!(
        serde_json::to_value(RunStatus::Cancelled).unwrap(),
        "cancelled"
    );
    let reply: RunNowResponse = assert_round_trip(&json!({
        "status": "completed",
        "sessionId": "20260825_9",
    }));
    assert_eq!(reply.status, RunStatus::Completed);
    assert_eq!(reply.session_id.as_deref(), Some("20260825_9"));
    assert!(reply.extra.is_empty());
}

/// A cancelled run never got a session, and goose omits the key rather
/// than sending `null`.
#[test]
fn a_cancelled_run_carries_no_session() {
    let reply: RunNowResponse = serde_json::from_value(json!({"status": "cancelled"})).unwrap();
    assert_eq!(reply.status, RunStatus::Cancelled);
    assert_eq!(reply.session_id, None);
}

#[test]
fn an_updated_job_comes_back_with_the_new_cadence() {
    let mut raw = response();
    let mut updated = raw["jobs"][1].take();
    updated["cron"] = json!("0 0 7 * * 1");
    let parsed: UpdateScheduleResponse = assert_round_trip(&json!({ "job": updated }));
    assert_eq!(parsed.job.cron, "0 0 7 * * 1");
    assert!(parsed.extra.is_empty());
}

#[test]
fn a_kill_reply_is_a_sentence_and_nothing_else() {
    let parsed: KillRunningJobResponse = assert_round_trip(&json!({
        "message": "Successfully killed running job 'nightly-dependency-audit'",
    }));
    assert!(parsed.message.contains("nightly-dependency-audit"));
    assert!(parsed.extra.is_empty());
}

// ---- domain ----

/// goose pauses the schedule, not the process, so both flags can be true
/// at once. What is happening now wins.
#[test]
fn state_puts_a_live_run_ahead_of_a_pause() {
    let mut job = job(RUNNING);
    assert_eq!(job.state(), ScheduleState::Running);
    job.paused = true;
    assert_eq!(job.state(), ScheduleState::Running);
    job.currently_running = false;
    assert_eq!(job.state(), ScheduleState::Paused);
    job.paused = false;
    assert_eq!(job.state(), ScheduleState::Scheduled);
}

/// Three states, three dots, three words — a state that shared a dot with
/// another would be a row that cannot be read at a glance, which is the
/// only thing the dot is for.
#[test]
fn every_state_has_a_dot_and_a_word_of_its_own() {
    let states = [
        ScheduleState::Running,
        ScheduleState::Paused,
        ScheduleState::Scheduled,
    ];
    let mut dots: Vec<&str> = states.into_iter().map(ScheduleState::dot).collect();
    dots.sort_unstable();
    dots.dedup();
    assert_eq!(dots.len(), 3);
    let mut words: Vec<&str> = states.into_iter().map(ScheduleState::word).collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 3);
    // The busy dot pulses, and a run in flight is the one thing on this
    // screen that is moving.
    assert_eq!(ScheduleState::Running.dot(), "busy");
}

// ---- requests ----

/// Every wire key this feature sends, in one place. `tests/contract.rs`
/// checks the same literals against goose's own declaration of each
/// method; this checks that the builders produce them.
#[test]
fn requests_use_goose_casing() {
    assert_eq!(list_params(), json!({}));
    assert_eq!(id_params("nightly"), json!({"scheduleId": "nightly"}));
    assert_eq!(
        update_params("nightly", "0 0 7 * * 1"),
        json!({"scheduleId": "nightly", "cron": "0 0 7 * * 1"})
    );
    assert_eq!(
        sessions_params("nightly", 20),
        json!({"scheduleId": "nightly", "limit": 20})
    );
}

/// The asymmetry a reader will not believe: seven methods say
/// `scheduleId` and this one says `jobId`, for the same value.
#[test]
fn kill_is_the_one_method_that_says_job_id() {
    assert_eq!(kill_params("nightly"), json!({"jobId": "nightly"}));
    assert!(kill_params("nightly").get("scheduleId").is_none());
}

#[test]
fn pause_and_unpause_are_two_methods() {
    assert_eq!(pause_method(true), "_goose/unstable/schedules/pause");
    assert_eq!(pause_method(false), "_goose/unstable/schedules/unpause");
}

/// A run-now that hangs must not be reported as a failed run, so the
/// ceiling is far past any agent turn and the caller treats reaching it
/// as "we stopped listening".
#[test]
fn the_run_now_ceiling_is_not_a_deadline_anybody_reaches() {
    assert!(RUN_TIMEOUT >= Duration::from_hours(1));
    assert!(RUN_TIMEOUT > LIST_TIMEOUT && RUN_TIMEOUT > MUTATE_TIMEOUT);
}
