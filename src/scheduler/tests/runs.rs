use super::*;

// ---------------------------------------------------------- the run-now

/// The dot and the toast happen *before* the await, because the request
/// does not answer until the run is over — a whole agent turn. And a
/// second tap while the first is out must start nothing: `run-now` is not
/// idempotent on the server, so it would be a second run.
#[test]
fn run_now_lights_the_dot_at_once_and_a_second_tap_starts_nothing() {
    let (mut h, server) = Harness::connected(happy);
    let mut run = server.hold("schedules/run-now");
    h.with(|ctx| {
        let mut tab = ctx.tab;
        tab.set(Tab::Scheduler);
        run_now(ctx, "nightly");
    });
    h.with(|ctx| {
        assert!(
            ctx.scheduler.started_here.peek().contains("nightly"),
            "the dot waits on a request that is minutes away, so the tap \
             looks like it did nothing"
        );
    });
    assert_eq!(
        h.toast().as_deref(),
        Some("Started — it'll show up in this job's history")
    );

    h.pump_until(run.received());
    h.with(|ctx| run_now(ctx, "nightly"));
    run.release();
    h.settle();
    assert_eq!(
        server.count("schedules/run-now"),
        1,
        "a second tap started a second run"
    );
    h.with(|ctx| {
        assert!(
            ctx.scheduler.started_here.peek().is_empty(),
            "the advisory flag outlived the request whose life it is"
        );
    });
}

/// A cancellation is the one `run-now` outcome worth a sentence: it is the
/// only one where the thing that was asked for did not happen. A clean
/// finish says nothing, because the toast would land minutes later, quite
/// possibly on another screen, to repeat what the new history row says.
#[test]
fn only_a_cancelled_run_is_reported_when_it_ends() {
    fn cancels(method: &str, params: &Value) -> Reply {
        if short(method) == "run-now" {
            return ok(json!({ "status": "cancelled", "sessionId": null }));
        }
        happy(method, params)
    }
    let (mut h, _server) = Harness::connected(cancels);
    h.with(|ctx| run_now(ctx, "nightly"));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some("That run was cancelled"));

    // A completed one leaves the "Started" toast as the last word.
    let (mut clean, _server) = Harness::connected(happy);
    clean.with(|ctx| run_now(ctx, "nightly"));
    clean.settle();
    assert_eq!(
        clean.toast().as_deref(),
        Some("Started — it'll show up in this job's history"),
        "a run that finished cleanly toasted minutes after the tap, quite \
         possibly on another screen"
    );
}

/// A dead socket says nothing, and that silence is deliberate: this client
/// stopped listening and the job did not stop running, so "Run failed"
/// would be a false statement about a run that is going fine. The
/// connection badge already reports the part that did fail.
#[test]
fn a_socket_that_dies_under_a_run_is_not_reported_as_a_failed_run() {
    fn hangs_up(method: &str, params: &Value) -> Reply {
        if short(method) == "run-now" {
            return hang_up();
        }
        happy(method, params)
    }
    let (mut h, _server) = Harness::connected(hangs_up);
    h.with(|ctx| run_now(ctx, "nightly"));
    h.settle();
    assert_eq!(
        h.toast().as_deref(),
        Some("Started — it'll show up in this job's history"),
        "a socket this client lost was reported as a run that failed"
    );
    h.with(|ctx| {
        assert!(
            ctx.scheduler.started_here.peek().is_empty(),
            "a request that died on a dead socket pinned the dot on forever"
        );
    });
}

/// The failure that *is* the run's: goose refused it. That one gets a
/// sentence, because nothing else on the screen will ever show a run that
/// never started.
#[test]
fn a_run_goose_refused_is_reported() {
    fn refuses_run(method: &str, params: &Value) -> Reply {
        if short(method) == "run-now" {
            return rpc_error(-32002, "no such schedule");
        }
        happy(method, params)
    }
    let (mut h, _server) = Harness::connected(refuses_run);
    h.with(|ctx| run_now(ctx, "nightly"));
    h.settle();
    assert_eq!(h.toast().as_deref(), Some("Run failed: no such schedule"));
}
