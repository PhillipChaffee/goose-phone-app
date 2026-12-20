use super::*;

// --------------------------------------------------------- the overlays

/// With nothing open the view must render no overlay at all. A backdrop
/// left in the tree covers the list with an invisible sheet.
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

/// Delete is for good, and the confirm has to say what survives it — the
/// recipe stays, so this is undoable by scheduling it again rather than by
/// an undo that does not exist.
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

/// Killing a run is not deleting a schedule, and the button is the last
/// chance to say so. The same modal wearing "Delete" would read as the
/// job being removed — which is the neighbouring sheet, on the same
/// screen.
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

/// The cadence sheet opens on the cadence the job already has. Dropping
/// `current` would open it on the default schedule, so tapping Save
/// without touching anything would silently move the job.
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

/// The poll replaces the list under the open detail, so a job deleted from
/// another client can vanish with its cadence sheet up. The sheet has
/// nothing to edit then, and guessing would rewrite a cron nobody chose.
///
/// Rendered through the LIST, not the detail: the detail's own
/// job-is-gone arm returns before it reaches `overlays`, so a detail here
/// would draw no sheet for a reason that has nothing to do with this one.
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

/// A cron this app's grammar cannot hold is shown and left alone. Opening
/// the sheet on one could only rewrite it into something else, so the
/// sheet declines rather than offering choices that would replace it.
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
