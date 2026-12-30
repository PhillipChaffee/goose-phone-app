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

#[test]
fn a_job_that_never_ran_omits_the_key_rather_than_nulling_it() {
    let never = job_of(&mut store(), LONG_ID);
    assert!(never.get("lastRun").is_none(), "{never}");
    assert!(never.get("jobStartTime").is_none(), "{never}");
    assert!(never.get("currentSessionId").is_none(), "{never}");
    assert_eq!(never["currentlyRunning"], json!(false));
}

#[test]
fn one_job_arrives_already_running_with_a_session_to_watch() {
    let running = job_of(&mut store(), RUNNING);
    assert_eq!(running["currentlyRunning"], json!(true));
    assert_eq!(running["currentSessionId"], json!("20260825_4"));
    assert!(running["jobStartTime"].is_string());

    let paused = job_of(&mut store(), PAUSED);
    assert_eq!(paused["paused"], json!(true));
    assert_eq!(paused["currentlyRunning"], json!(false));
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

#[test]
fn run_now_starts_the_job_and_names_a_session() {
    let mut store = store();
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
