use super::*;

const RUNNING: &str = "nightly-dependency-audit";
const PAUSED: &str = "weekly-changelog-digest";
const ODD_CRON: &str = "staging-smoke-tests-during-office-hours";

const NOW: i64 = 1_800_000_000;

fn store() -> Store {
    Store {
        jobs: seed(NOW),
        broken_list_served: false,
    }
}

fn runs() -> Vec<Run> {
    vec![
        Run {
            title: "Nightly dependency audit".to_string(),
            id: "20260825_4".to_string(),
            info: json!({"sessionId": "20260825_4", "updatedAt": "2026-08-25T09:00:00Z"}),
        },
        Run {
            title: "Weekly changelog digest".to_string(),
            id: "20260819_1".to_string(),
            info: json!({"sessionId": "20260819_1", "updatedAt": "2026-08-19T09:00:00Z"}),
        },
    ]
}

/// Every handler test goes through `answer`, so the method strings are
/// exercised rather than the functions behind them.
fn call(store: &mut Store, method: &str, params: &Value) -> Result<Value, (i64, String)> {
    answer(method, params, Fixtures::Full, false, &runs(), store).unwrap()
}

fn listed(store: &mut Store) -> Vec<Value> {
    call(store, LIST, &json!({}))
        .unwrap()
        .get("jobs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap()
}

fn job_of(store: &mut Store, id: &str) -> Value {
    listed(store)
        .into_iter()
        .find(|job| job["id"] == json!(id))
        .unwrap()
}

/// The keys of a list entry, spelled out against `ScheduledJobDto`. A
/// fixture that drifted to `last_run` would still deserialize on the
/// client — into a `None` and an `extra` entry nobody looks at — so the
/// spelling has to be asserted somewhere, and this is the somewhere.
#[test]
fn a_job_carries_exactly_the_keys_goose_sends() {
    for job in listed(&mut store()) {
        let mut keys: Vec<&str> = job
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        for key in &keys {
            assert!(
                [
                    "id",
                    "source",
                    "cron",
                    "lastRun",
                    "currentlyRunning",
                    "paused",
                    "currentSessionId",
                    "jobStartTime",
                ]
                .contains(key),
                "unknown key `{key}` on {}",
                job["id"]
            );
        }
        for required in ["id", "source", "cron", "currentlyRunning", "paused"] {
            assert!(keys.contains(&required), "{required} missing from {job}");
        }
    }
}

/// goose `skip_serializing_if`s the three nullable fields, so a job that
/// has never run sends no `lastRun` key at all. The client's round-trip
/// fixtures cannot cover that shape; this is where it is covered.
#[test]
fn a_job_that_never_ran_omits_the_key_rather_than_nulling_it() {
    let never = job_of(&mut store(), LONG_ID);
    assert!(never.get("lastRun").is_none(), "{never}");
    assert!(never.get("jobStartTime").is_none(), "{never}");
    assert!(never.get("currentSessionId").is_none(), "{never}");
    assert_eq!(never["currentlyRunning"], json!(false));
}

/// The state the whole screen is built around, present from startup so
/// nobody has to press anything to see it.
#[test]
fn one_job_arrives_already_running_with_a_session_to_watch() {
    let running = job_of(&mut store(), RUNNING);
    assert_eq!(running["currentlyRunning"], json!(true));
    assert_eq!(running["currentSessionId"], json!("20260825_4"));
    assert!(running["jobStartTime"].is_string());

    let paused = job_of(&mut store(), PAUSED);
    assert_eq!(paused["paused"], json!(true));
    assert_eq!(paused["currentlyRunning"], json!(false));
    // Not running, so no session to watch even though it has a history.
    assert!(paused.get("currentSessionId").is_none());
}

#[test]
fn pausing_and_resuming_change_what_the_next_list_says() {
    let mut store = store();
    assert_eq!(
        call(&mut store, PAUSE, &json!({"scheduleId": ODD_CRON})).unwrap(),
        json!({})
    );
    assert_eq!(job_of(&mut store, ODD_CRON)["paused"], json!(true));

    call(&mut store, UNPAUSE, &json!({"scheduleId": ODD_CRON})).unwrap();
    assert_eq!(job_of(&mut store, ODD_CRON)["paused"], json!(false));
}

/// The reply is the stored job, not an echo — goose re-lists to build it,
/// so a client can prove the cadence changed without a second call.
#[test]
fn update_answers_with_the_job_as_it_now_stands() {
    let mut store = store();
    let params = json!({"scheduleId": PAUSED, "cron": "0 0 7 * * 2"});
    let reply = call(&mut store, UPDATE, &params).unwrap();
    assert_eq!(reply["job"]["cron"], json!("0 0 7 * * 2"));
    assert_eq!(reply["job"]["id"], json!(PAUSED));
    assert_eq!(job_of(&mut store, PAUSED)["cron"], json!("0 0 7 * * 2"));
}

#[test]
fn update_without_a_cron_is_invalid_params() {
    let mut store = store();
    let (code, reason) = call(&mut store, UPDATE, &json!({"scheduleId": PAUSED})).unwrap_err();
    assert_eq!(code, -32602);
    assert!(reason.contains("cron"), "{reason}");
}

#[test]
fn delete_removes_it_from_the_list() {
    let mut store = store();
    assert_eq!(
        call(&mut store, DELETE, &json!({"scheduleId": ODD_CRON})).unwrap(),
        json!({})
    );
    assert!(!listed(&mut store)
        .iter()
        .any(|job| job["id"] == json!(ODD_CRON)));
}

/// run-now marks the job running and hands back the session its history
/// will show — the two halves of "started, and here is where to look".
#[test]
fn run_now_starts_the_job_and_names_a_session() {
    let mut store = store();
    // Not running to begin with, and no history of its own.
    assert_eq!(
        job_of(&mut store, ODD_CRON)["currentlyRunning"],
        json!(false)
    );

    let reply = call(&mut store, RUN_NOW, &json!({"scheduleId": PAUSED})).unwrap();
    assert_eq!(reply["status"], json!("completed"));
    assert_eq!(reply["sessionId"], json!("20260819_1"));
    let job = job_of(&mut store, PAUSED);
    assert_eq!(job["currentlyRunning"], json!(true));
    assert_eq!(job["currentSessionId"], json!("20260819_1"));
}

/// The scheduler's bookkeeping clears the run when the window passes,
/// which is what makes the app's busy cadence drop back to idle on its own
/// rather than needing a Kill.
#[test]
fn a_run_clears_itself_once_its_window_has_passed() {
    let mut store = store();
    store.run_now(PAUSED, &runs(), NOW).unwrap();
    assert!(store.find(PAUSED).unwrap().running_until.is_some());

    store.reap(NOW + RUN_WINDOW);
    let job = store.find(PAUSED).unwrap().clone();
    assert!(job.running_until.is_none());
    assert!(job.started_at.is_none());
    assert!(
        job.last_run.is_some(),
        "a finished run has to stamp lastRun"
    );
}

/// goose spells this one `jobId` while every other method in the namespace
/// says `scheduleId`. A mock that also answered to `scheduleId` would let
/// a client that sends the wrong key pass here and fail against the real
/// server — which is the entire bug this design exists to prevent.
#[test]
fn kill_answers_to_job_id_and_to_nothing_else() {
    let mut store = store();
    let (code, _) = call(&mut store, KILL, &json!({"scheduleId": RUNNING})).unwrap_err();
    assert_eq!(code, -32602);
    assert_eq!(job_of(&mut store, RUNNING)["currentlyRunning"], json!(true));

    let reply = call(&mut store, KILL, &json!({"jobId": RUNNING})).unwrap();
    assert!(reply["message"].as_str().unwrap().contains(RUNNING));
    assert_eq!(
        job_of(&mut store, RUNNING)["currentlyRunning"],
        json!(false)
    );
}

/// The job exists, it simply is not running — goose's own mapping makes
/// that `invalid_params` rather than a not-found, and the difference is what
/// tells the app whether the row it swiped is gone.
#[test]
fn killing_something_that_is_not_running_is_invalid_params() {
    let mut store = store();
    let (code, _) = call(&mut store, KILL, &json!({"jobId": PAUSED})).unwrap_err();
    assert_eq!(code, -32602);
}

#[test]
fn the_history_is_the_jobs_own_sessions_and_nobody_elses() {
    let mut store = store();
    let params = json!({"scheduleId": RUNNING, "limit": 20});
    let sessions = call(&mut store, SESSIONS, &params).unwrap();
    assert_eq!(sessions["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(sessions["sessions"][0]["sessionId"], json!("20260825_4"));

    // A job with no history gets an empty list, not somebody else's.
    let params = json!({"scheduleId": LONG_ID, "limit": 20});
    let sessions = call(&mut store, SESSIONS, &params).unwrap();
    assert_eq!(sessions["sessions"], json!([]));
}

#[test]
fn the_history_honours_its_limit_and_demands_one() {
    let mut store = store();
    let params = json!({"scheduleId": RUNNING, "limit": 0});
    assert_eq!(
        call(&mut store, SESSIONS, &params).unwrap()["sessions"],
        json!([])
    );

    let (code, reason) = call(&mut store, SESSIONS, &json!({"scheduleId": RUNNING})).unwrap_err();
    assert_eq!(code, -32602);
    assert!(reason.contains("limit"), "{reason}");
}

/// -32002 is ACP's resource-not-found, which is how the app tells "this
/// feature is off" (-32601) from "that particular job is gone".
#[test]
fn an_unknown_id_is_resource_not_found_on_every_method_that_takes_one() {
    let mut store = store();
    for (method, params) in [
        (UPDATE, json!({"scheduleId": "nope", "cron": "0 0 9 * * *"})),
        (DELETE, json!({"scheduleId": "nope"})),
        (PAUSE, json!({"scheduleId": "nope"})),
        (UNPAUSE, json!({"scheduleId": "nope"})),
        (RUN_NOW, json!({"scheduleId": "nope"})),
        (SESSIONS, json!({"scheduleId": "nope", "limit": 20})),
        (KILL, json!({"jobId": "nope"})),
    ] {
        let (code, _) = call(&mut store, method, &params).unwrap_err();
        assert_eq!(code, -32002, "{method} answered the wrong code");
    }
}

/// `MOCK_NO_SCHEDULER=1`: the whole namespace refuses, with goose's own
/// sentence, before any id or cron is looked at. `-32601` and not an error
/// code of its own, because that pair is what the client turns into
/// `Unsupported` and the screen turns into a sentence with no Retry.
#[test]
fn a_scheduler_less_server_refuses_every_method_in_the_namespace() {
    let mut store = store();
    for method in OWNED {
        let (code, reason) = answer(
            method,
            &json!({}),
            Fixtures::Full,
            true,
            &runs(),
            &mut store,
        )
        .unwrap()
        .unwrap_err();
        assert_eq!(code, -32601, "{method}");
        assert_eq!(reason, "Scheduled recipe execution is not enabled");
    }
}

#[test]
fn empty_fixtures_serve_no_jobs() {
    let mut store = store();
    let result = answer(
        LIST,
        &json!({}),
        Fixtures::Empty,
        false,
        &runs(),
        &mut store,
    )
    .unwrap();
    assert_eq!(result.unwrap(), json!({"jobs": []}));
}

/// The error-then-retry path needs both halves reachable from one process,
/// so the failure is spent on the first call and the second one works.
/// It is also the only place the client's per-method `-32601` cache can be
/// shown *not* to swallow an ordinary failure.
#[test]
fn broken_fixtures_fail_once_and_then_behave() {
    let mut store = store();
    let (code, reason) = answer(
        LIST,
        &json!({}),
        Fixtures::Broken,
        false,
        &runs(),
        &mut store,
    )
    .unwrap()
    .unwrap_err();
    assert_eq!(code, -32603);
    assert!(reason.contains("schedule"), "unhelpful reason: {reason}");

    let recovered = answer(
        LIST,
        &json!({}),
        Fixtures::Broken,
        false,
        &runs(),
        &mut store,
    )
    .unwrap()
    .unwrap();
    assert_eq!(recovered["jobs"].as_array().unwrap().len(), 4);
}

/// A `schedules/*` method this mock does not implement has to fall through
/// to `dispatch`'s `-32601`, which is how the client learns to hide a
/// control rather than show a failure. Both of these are methods goose
/// really has and this app really never sends.
#[test]
fn the_two_methods_nothing_sends_are_left_to_the_method_not_found() {
    let mut store = store();
    for method in [
        "_goose/unstable/schedules/create",
        "_goose/unstable/schedules/running-job/inspect",
    ] {
        assert!(
            answer(
                method,
                &json!({}),
                Fixtures::Full,
                false,
                &runs(),
                &mut store
            )
            .is_none(),
            "{method} was answered"
        );
        // And still unanswered with the scheduler switched off, so the two
        // modes cannot disagree about which methods exist.
        assert!(
            answer(
                method,
                &json!({}),
                Fixtures::Full,
                true,
                &runs(),
                &mut store
            )
            .is_none(),
            "{method} was answered with the scheduler off"
        );
    }
}

/// The history is drawn from the live session store, so it resolves to ids
/// `session/load` will replay rather than to fixtures of its own.
#[test]
fn the_run_pool_is_the_scheduled_sessions_newest_first() {
    let state: Shared = std::sync::Arc::new(Mutex::new(State::default()));
    crate::state::seed(&state);
    let runs = scheduled_runs(&state.lock().unwrap());
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].title, "Nightly dependency audit");
    assert_eq!(runs[1].title, "Weekly changelog digest");
    assert!(runs[0].info["_meta"]["lastMessageSnippet"].is_string());
    assert_eq!(runs[0].info["_meta"]["sessionType"], json!("scheduled"));
}
