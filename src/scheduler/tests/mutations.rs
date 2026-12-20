use super::*;

// -------------------------------------------------------- the mutations

/// What is shown is what the server holds: the cadence is re-listed
/// rather than patched onto the row, and the toast is the sheet's answer
/// in words rather than the cron it just sent.
#[test]
fn saving_a_cadence_says_what_it_is_now_and_re_reads_the_list() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| set_cadence(ctx, "nightly", "0 30 9 * * 1-5"));
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("Runs every weekday at 9:30 AM"),
        "the sheet closed without saying what it saved"
    );
    assert_eq!(
        server.params("schedules/update", 0),
        json!({ "scheduleId": "nightly", "cron": "0 30 9 * * 1-5" }),
    );
    assert_eq!(
        server.methods(),
        ["schedules/update", "schedules/list"],
        "the cadence was saved and the screen went on showing the old one"
    );
}

/// A write that failed must not be followed by a re-list dressed up as a
/// success, and the sentence has to name what did not happen.
#[test]
fn failed_cadence_update_shows_error_toast_and_skips_refresh() {
    fn refuses_update(method: &str, params: &Value) -> Reply {
        if short(method) == "update" {
            return rpc_error(-32002, "no such schedule");
        }
        happy(method, params)
    }
    let (mut h, server) = Harness::connected(refuses_update);
    h.with(|ctx| set_cadence(ctx, "nightly", "0 30 9 * * 1-5"));
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("Cadence not saved: no such schedule")
    );
    assert_eq!(server.methods(), ["schedules/update"]);
}

/// One control, two methods — and two sentences, because "Pause failed"
/// under a button that says Resume names the wrong thing.
#[test]
fn a_pause_and_a_resume_fail_in_their_own_words() {
    fn refuses_both(method: &str, params: &Value) -> Reply {
        match short(method) {
            "pause" | "unpause" => rpc_error(-32002, "no such schedule"),
            _ => happy(method, params),
        }
    }
    let (mut h, server) = Harness::connected(refuses_both);
    h.with(|ctx| set_paused(ctx, "nightly", true));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some("Pause failed: no such schedule"));

    h.with(|ctx| set_paused(ctx, "nightly", false));
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("Resume failed: no such schedule")
    );
    assert_eq!(
        server.methods(),
        ["schedules/pause", "schedules/unpause"],
        "the toggle sent one method for both directions"
    );
}

/// A pause that worked says nothing and re-reads instead: the row's own
/// dot is the answer, and a toast repeating it is a sentence the reader
/// has to dismiss to see what they just did.
#[test]
fn pausing_re_reads_the_list_rather_than_flipping_the_row_in_place() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| set_paused(ctx, "nightly", true));
    h.settle();
    assert_eq!(server.methods(), ["schedules/pause", "schedules/list"]);
    assert_eq!(h.jobs(), ["nightly"]);
    assert_eq!(
        h.toast(),
        None,
        "a successful pause toasted over its own row"
    );
}

/// The detail of a job that no longer exists has nothing to show, so a
/// delete that succeeded from it takes the screen back with it — and only
/// when it is *that* job: deleting one row must not close the detail of
/// another.
#[test]
fn deleting_the_open_job_takes_the_screen_back_to_the_list() {
    let (mut h, _server) = Harness::connected(happy);
    h.with(|ctx| {
        open(ctx, "nightly");
        delete(ctx, "weekly");
    });
    h.settle();
    h.with(|ctx| {
        assert_eq!(
            ctx.scheduler.open.peek().as_deref(),
            Some("nightly"),
            "deleting one job closed another job's detail"
        );
    });

    h.with(|ctx| delete(ctx, "nightly"));
    h.settle();
    h.with(|ctx| {
        assert!(
            matches!(*ctx.scheduler.screen.peek(), Screen::List),
            "the detail of a deleted job is still on screen, showing a job \
             that is gone"
        );
        assert_eq!(ctx.scheduler.open.peek().as_deref(), None);
    });
}

#[test]
fn failed_schedule_delete_shows_error_toast_and_keeps_detail_open() {
    fn refuses_delete(method: &str, params: &Value) -> Reply {
        if short(method) == "delete" {
            return rpc_error(-32002, "no such schedule");
        }
        happy(method, params)
    }
    let (mut h, _server) = Harness::connected(refuses_delete);
    h.with(|ctx| {
        open(ctx, "nightly");
        delete(ctx, "nightly");
    });
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("Delete failed: no such schedule")
    );
    h.with(|ctx| {
        assert_eq!(
            ctx.scheduler.open.peek().as_deref(),
            Some("nightly"),
            "the detail of a job that is still there was closed anyway"
        );
    });
}

/// The advisory flag outlives the request that set it only until that
/// request resolves — but a kill resolves a *different* request, so it has
/// to clear the flag itself. Otherwise the row keeps a busy dot on a job
/// that is not running, and the poll cannot take it off: the flag only
/// ever promotes.
#[test]
fn killing_a_run_this_device_started_takes_its_dot_back_off() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| {
        let (mut tab, mut started) = (ctx.tab, ctx.scheduler.started_here);
        tab.set(Tab::Scheduler);
        started.write().insert("nightly".to_owned());
        kill(ctx, "nightly");
    });
    h.settle();
    h.with(|ctx| {
        assert!(
            !ctx.scheduler.started_here.peek().contains("nightly"),
            "a killed run keeps a busy dot forever: the poll only ever \
             promotes, so nothing can take this flag off"
        );
    });
    assert_eq!(
        h.toast().as_deref(),
        Some("Stopped. The schedule is still on.")
    );
    assert_eq!(
        server.params("schedules/running-job/kill", 0),
        json!({ "jobId": "nightly" }),
    );
    assert_eq!(
        server.methods(),
        ["schedules/running-job/kill", "schedules/list"]
    );
}

#[test]
fn a_kill_that_failed_says_the_run_is_still_going() {
    fn refuses_kill(method: &str, params: &Value) -> Reply {
        if short(method) == "running-job/kill" {
            return rpc_error(-32602, "no job is running");
        }
        happy(method, params)
    }
    let (mut h, server) = Harness::connected(refuses_kill);
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Scheduler);
        kill(ctx, "nightly");
    });
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("Could not stop it: no job is running")
    );
    assert_eq!(
        server.methods(),
        ["schedules/running-job/kill"],
        "a kill that failed re-listed as though it had worked"
    );
}

/// The re-fetch a mutation earns, in full: the list, *and* the open job's
/// runs. Killing a run is the moment the history gains a row, and the
/// history is the best thing on this screen — leaving it to the poll means
/// the screen the tap came from is the one screen that does not update.
#[test]
fn killing_the_open_jobs_run_re_reads_that_jobs_runs_too() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Scheduler);
        open(ctx, "nightly");
        kill(ctx, "nightly");
    });
    h.settle();
    assert_eq!(
        server.methods(),
        [
            "schedules/running-job/kill",
            "schedules/list",
            "schedules/sessions/list"
        ]
    );
    assert_eq!(
        h.runs(),
        ["run-1"],
        "the run that was just stopped is missing from the history it wrote"
    );
}

/// A mutation can resolve long after the screen is gone — `run-now`
/// answers when the run ends, minutes later — and a phone in a pocket
/// must not put a request on the wire because something finished in the
/// background.
#[test]
fn a_mutation_that_lands_after_you_left_the_tab_fetches_nothing() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Home);
        open(ctx, "nightly");
        kill(ctx, "nightly");
    });
    h.settle();
    assert_eq!(
        server.methods(),
        ["schedules/running-job/kill"],
        "a background mutation woke the socket for a screen nobody is looking at"
    );
}

/// The other guard on the same re-fetch: `load_history` claims
/// `history_of` as its first act, so firing it for a job whose detail has
/// already been closed re-arms the identity check against an id that is
/// not on screen — which is the one thing that check exists to get right.
#[test]
fn a_mutation_on_a_job_nobody_has_open_re_reads_no_history() {
    let (mut h, server) = Harness::connected(happy);
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Scheduler);
        kill(ctx, "nightly");
    });
    h.settle();
    assert_eq!(server.count("schedules/sessions/list"), 0);
    h.with(|ctx| {
        assert_eq!(
            ctx.scheduler.history_of.peek().as_deref(),
            None,
            "the closed detail's identity check was re-armed against a job \
             that is not on screen"
        );
    });
}
