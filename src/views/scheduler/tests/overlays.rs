use super::*;

#[test]
fn no_sheet_means_no_backdrop() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
        },
        list_view,
    );
    assert!(
        !html.contains("modal-backdrop"),
        "an overlay is being rendered over a list nobody opened one on: \
         {html}"
    );
}

#[test]
fn deleting_a_schedule_says_the_recipe_outlives_it() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            let mut sheet = ctx.scheduler.sheet;
            sheet.set(Sheet::ConfirmDelete(JOB.to_owned()));
        },
        list_view,
    );
    assert!(
        html.contains("Delete this schedule?"),
        "the delete confirmation is not on screen, so a swipe deletes \
         with no confirm at all: {html}"
    );
    assert!(
        html.contains("so you can schedule it again from Recipes"),
        "the confirm no longer says what survives the delete: {html}"
    );
}

#[test]
fn killing_a_run_is_not_worded_as_a_deletion() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut job = a_job(JOB, DAILY_3AM);
            job.currently_running = true;
            hold(ctx, vec![job]);
            opened(ctx, JOB);
            let mut sheet = ctx.scheduler.sheet;
            sheet.set(Sheet::ConfirmKill(JOB.to_owned()));
        },
        detail_view,
    );
    assert!(
        html.contains("Kill this run?") && html.contains(">Kill</button>"),
        "the kill confirmation is missing or unlabelled: {html}"
    );
    assert!(
        html.contains("The schedule stays on"),
        "the kill confirm no longer says the schedule survives, which is \
         the whole difference from the sheet beside it: {html}"
    );
    assert!(
        !html.contains("Delete"),
        "stopping a run is being offered with the word for removing the \
         job: {html}"
    );
}

#[test]
fn the_cadence_sheet_opens_on_the_cadence_the_job_already_has() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
            let mut sheet = ctx.scheduler.sheet;
            sheet.set(Sheet::Cadence);
        },
        detail_view,
    );
    assert!(
        html.contains(r#"<p class="modal-session">Nightly dependency audit</p>"#),
        "the cadence sheet does not name the job it is about: {html}"
    );
    assert!(
        html.contains(&format!(
            r#"<span class="setting-name">Result</span><span class="setting-value">{DAILY_3AM_WORDS}</span>"#
        )),
        "the sheet opened on a schedule that is not this job's, so Save \
         without a change would move it: {html}"
    );
}

#[test]
fn the_cadence_sheet_closes_itself_when_the_job_it_edits_is_gone() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, Vec::new());
            opened(ctx, JOB);
            let mut sheet = ctx.scheduler.sheet;
            sheet.set(Sheet::Cadence);
        },
        list_view,
    );
    assert!(
        !html.contains("modal-backdrop"),
        "a cadence sheet is still up over a job that is no longer on the \
         server, and Save would write a cron to an id that is gone: \
         {html}"
    );
}

#[test]
fn the_cadence_sheet_refuses_a_cron_this_app_would_have_to_rewrite() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, UNREADABLE)]);
            opened(ctx, JOB);
            let mut sheet = ctx.scheduler.sheet;
            sheet.set(Sheet::Cadence);
        },
        detail_view,
    );
    assert!(
        !html.contains("modal-backdrop"),
        "the sheet opened on a cron it cannot express, so saving would \
         replace a schedule set elsewhere with this app's nearest guess: \
         {html}"
    );
}
