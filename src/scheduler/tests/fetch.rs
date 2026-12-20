use super::*;

// ------------------------------------------------------------ the fetch

/// The first visit fetches, and only the first. `ensure_loaded` runs from
/// the list's connection-reactive effect, so one that asked again on a
/// list it already had would put a request on the wire every time you
/// walked back into the tab.
#[test]
fn the_first_visit_fetches_the_list_and_a_second_one_does_not() {
    let (mut h, server) = Harness::connected(happy);
    h.with(ensure_loaded);
    h.settle();
    assert_eq!(h.jobs(), ["nightly"], "the first visit fetched nothing");
    h.with(ensure_loaded);
    h.settle();
    assert_eq!(
        server.count("schedules/list"),
        1,
        "arriving at a list already in hand asked for it again"
    );
    // The pull gesture is the loud one, and it always asks.
    h.with(refresh);
    h.settle();
    assert_eq!(
        server.count("schedules/list"),
        2,
        "the pull gesture asked for nothing"
    );
}

/// One gesture for both scrollers: the dot on a row and the buttons on
/// that row's detail are the same fact, so a pull has to ask for both
/// halves of what is on screen.
#[test]
fn the_pull_gesture_asks_for_the_list_and_for_the_open_jobs_runs() {
    let (mut h, server) = Harness::connected(happy);
    h.with(pull_refresh);
    h.settle();
    assert_eq!(
        server.methods(),
        ["schedules/list"],
        "a pull on the list fetched a history nothing is showing"
    );

    h.with(|ctx| open(ctx, "nightly"));
    h.with(pull_refresh);
    h.settle();
    assert_eq!(
        server.count("schedules/sessions/list"),
        1,
        "the runs were not re-read"
    );
    assert_eq!(
        server.params("schedules/sessions/list", 0),
        json!({ "scheduleId": "nightly", "limit": RUN_HISTORY }),
    );
    assert_eq!(h.runs(), ["run-1"]);
}

/// The poll is quiet and the pull is loud, and that is the whole reason
/// `poll_once` does not go through `load_remote`. A tick that armed the
/// spinner would put the screen into "Loading…" every five seconds
/// forever; a tick that reported a transient failure would stack a
/// sentence on the screen every five seconds while a tailnet blinked —
/// over a list that is still perfectly readable.
#[test]
fn a_poll_tick_keeps_a_readable_list_and_says_nothing_about_a_hiccup() {
    fn flaky(method: &str, params: &Value) -> Reply {
        if short(method) == "list" {
            return rpc_error(-32000, "the scheduler is having a moment");
        }
        happy(method, params)
    }
    let (mut h, _server) = Harness::connected(flaky);
    h.with(|ctx| {
        let mut list = ctx.scheduler.list;
        list.write()
            .settle(vec![job("nightly", "0 0 2 * * *", false, false)]);
    });

    h.poll();
    assert_eq!(
        h.jobs(),
        ["nightly"],
        "a failed tick threw away the list the reader was looking at"
    );
    assert_eq!(
        h.toast(),
        None,
        "the tick reported a hiccup the connection badge is already reporting"
    );
    h.with(|ctx| {
        let list = ctx.scheduler.list.peek();
        assert!(!list.loading(), "the tick armed the pull spinner");
        assert_eq!(
            list.inline_error, None,
            "the tick left a failure on the screen"
        );
    });

    // The pull gesture, over the same failure, does report it — that
    // difference is the point.
    h.with(refresh);
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("the scheduler is having a moment"),
        "a pull that failed said nothing, so the gesture looks broken"
    );
}

/// `-32601` is goose's own signal that the server was started without
/// `--enable-scheduler`. Latched rather than shrugged off: it is a fact
/// about the server, and it is what makes the screen explain itself
/// instead of showing an empty list with a Retry that cannot work.
#[test]
fn a_server_with_the_scheduler_switched_off_is_remembered_by_the_poll() {
    fn switched_off(_method: &str, _params: &Value) -> Reply {
        rpc_error(-32601, "Scheduled recipe execution is not enabled")
    }
    let (mut h, _server) = Harness::connected(switched_off);
    h.with(|ctx| {
        let mut list = ctx.scheduler.list;
        list.write()
            .settle(vec![job("nightly", "0 0 2 * * *", false, false)]);
    });
    h.poll();
    h.with(|ctx| {
        let list = ctx.scheduler.list.peek();
        assert!(
            list.unsupported(),
            "the screen goes on showing a list of jobs a server without \
             --enable-scheduler cannot run"
        );
        assert!(list.items.is_empty());
    });
    assert_eq!(
        h.toast(),
        None,
        "a switched-off feature was toasted as a failure"
    );
}

/// A run that just finished has written a session the history does not
/// have, and the history is the best thing on this screen — so the tick
/// that noticed the dot go out is the right moment to fetch it, rather
/// than making somebody pull.
#[test]
fn a_poll_that_sees_the_open_jobs_run_end_re_reads_its_history() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| {
        open(ctx, "nightly");
        let mut list = ctx.scheduler.list;
        list.write()
            .settle(vec![job("nightly", "0 0 2 * * *", true, false)]);
    });
    h.poll();
    assert_eq!(
        h.runs(),
        ["run-1"],
        "the run that just ended is missing from the history until the \
         reader pulls"
    );
    assert_eq!(server.count("schedules/sessions/list"), 1);
}

/// The other half of the same rule: a tick that changed nothing about the
/// open job must not fetch its history. At the busy cadence that is a
/// second request every five seconds, for a list that did not move.
#[test]
fn a_poll_that_changes_nothing_fetches_no_history() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| {
        open(ctx, "nightly");
        let mut list = ctx.scheduler.list;
        list.write()
            .settle(vec![job("nightly", "0 0 2 * * *", false, false)]);
    });
    h.poll();
    assert_eq!(
        server.count("schedules/sessions/list"),
        0,
        "every tick refetches the history, at up to one request per five seconds"
    );
}

/// Two opens in quick succession put two requests in flight for one slot,
/// and they answer in whatever order the server chooses. The slot belongs
/// to the newest open, so the older answer is dropped — settling it would
/// put job A's runs under job B's title.
#[test]
fn a_history_answer_for_a_job_that_is_no_longer_open_is_dropped() {
    fn history(method: &str, params: &Value) -> Reply {
        if short(method) == "sessions/list" {
            let id = params["scheduleId"].as_str().unwrap_or_default();
            return ok(json!({ "sessions": [wire_session(&format!("run-of-{id}"))] }));
        }
        happy(method, params)
    }
    let (mut h, server) = Harness::connected(history);
    let mut nightly = server.hold("schedules/sessions/list");
    h.with(|ctx| load_history(ctx, "nightly"));
    assert_eq!(h.pump_until(nightly.received())["scheduleId"], "nightly");
    h.act(|ctx| load_history(ctx, "weekly"));
    assert_eq!(h.runs(), ["run-of-weekly"]);
    h.release_and_wait(nightly);
    h.with(|ctx| {
        assert_eq!(ctx.scheduler.history_of.peek().as_deref(), Some("weekly"));
    });
    assert_eq!(
        h.runs(),
        ["run-of-weekly"],
        "the slower answer, for a job that is no longer open, overwrote the \
         open one's runs"
    );
}

/// A failure with nothing behind it stays on screen; a failure over a
/// history you can still read is a toast that fades. Both come out of the
/// same call, and getting them the wrong way round means either an empty
/// screen that says nothing or a sentence you cannot dismiss.
#[test]
fn a_history_that_will_not_load_is_stated_where_there_is_room_for_it() {
    fn no_sessions(method: &str, params: &Value) -> Reply {
        if short(method) == "sessions/list" {
            return rpc_error(-32000, "history is unavailable");
        }
        happy(method, params)
    }
    let (mut h, _server) = Harness::connected(no_sessions);

    h.with(|ctx| load_history(ctx, "nightly"));
    h.settle();
    h.with(|ctx| {
        assert_eq!(
            ctx.scheduler.history.peek().inline_error.as_deref(),
            Some("history is unavailable"),
            "the detail says \"No runs yet\" about runs it failed to read"
        );
    });
    assert_eq!(
        h.toast(),
        None,
        "a failure with an empty screen behind it was toasted away"
    );

    // With runs already on screen the failure is a toast instead: the
    // list stays readable.
    h.with(|ctx| {
        let mut history = ctx.scheduler.history;
        history
            .write()
            .settle(vec![session("run-1", Some("/home"))]);
        load_history(ctx, "nightly");
    });
    h.settle();
    assert_eq!(h.toast().as_deref(), Some("history is unavailable"));
    assert_eq!(h.runs(), ["run-1"], "a failed refetch emptied the history");
}
