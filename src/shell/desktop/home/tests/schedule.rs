use super::*;

/// A RUNNING JOB OUTRANKS THE SERVER'S ORDER, because it is the only fact
/// on that row about this moment. And the row never claims a next-run
/// time: `ScheduledJob` has no such field and this app has no timezone to
/// turn a cron expression into one.
#[test]
fn the_schedule_row_prefers_the_job_that_is_running() {
    let sched = crate::testkit::with_ctx(
        |ctx| {
            let mut list = ctx.scheduler.list;
            list.write().items = vec![job("first", false), job("second", true)];
        },
        |ctx| sched_line(ctx, 2_000_000_000),
    );
    let sched = sched.expect("two live jobs, so there is a row");
    assert!(
        sched.name.to_lowercase().contains("second"),
        "the row named a queued job while another was running: {}",
        sched.name
    );
    assert_eq!(sched.more, 1, "the other live job should be counted");
    assert!(
        !sched.what.contains("next"),
        "the row claimed a next-run time, which goose does not compute and \
         this app has no timezone to derive: {}",
        sched.what
    );
}

/// Nothing scheduled means no row, by `no_starters_means_no_section`'s
/// rule.
#[test]
fn nothing_scheduled_means_no_row() {
    let sched = crate::testkit::with_ctx(|_| {}, |ctx| sched_line(ctx, 2_000_000_000));
    assert!(sched.is_none());
}
