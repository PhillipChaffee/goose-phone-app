use super::*;

// ------------------------------------------------------ the job's detail

/// The one dead end this app has already shipped once. The poll replaces
/// the list under this screen, so a job deleted from another client
/// disappears while its detail is up — and the back chevron has to
/// survive it.
#[test]
fn a_job_that_vanished_still_leaves_the_way_back() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            opened(ctx, JOB);
        },
        detail_view,
    );
    assert!(
        html.contains("That schedule is no longer on the server."),
        "the detail of a job that has gone says nothing about why it is \
         blank: {html}"
    );
    assert!(
        html.contains(r#"<h1 class="title ellipsis">Scheduled job</h1>"#),
        "the fallback header lost its name, so the window bar and the \
         pane disagree about what is open: {html}"
    );
    assert!(
        html.contains(r#"class="icon-btn back""#),
        "the back chevron is gone from a screen with nothing on it, \
         which is the dead end this arm exists to prevent: {html}"
    );
}

/// What the detail is made of: the recipe behind the job, when it last
/// ran, its cadence as a control, and the two buttons a scheduled job
/// earns. Each is a separate decision, and a screen missing any one of
/// them still renders.
#[test]
fn a_scheduled_jobs_detail_names_its_recipe_its_age_and_its_cadence() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        detail_view,
    );
    assert!(
        html.contains(r#"<span class="setting-value">nightly-dependency-audit</span>"#),
        "the Recipe row is not naming the recipe file this job runs: \
         {html}"
    );
    assert!(
        html.contains("/home/demo/.config/goose/scheduled-recipes/nightly-dependency-audit.yaml"),
        "the Recipe row dropped the path, which is the only way to find \
         the file on the server: {html}"
    );
    assert!(
        html.contains(&format!(
            r#"<span class="setting-name">Cadence</span><span class="setting-value">{DAILY_3AM_WORDS}</span>"#
        )),
        "the Cadence row is not saying what the cadence is: {html}"
    );
    assert!(
        html.contains("Run now") && html.contains("Pause"),
        "a scheduled job has lost one of the two buttons it earns: {html}"
    );
    assert!(
        !html.contains("Kill"),
        "Kill is offered on a job with nothing running, where it can only \
         fail: {html}"
    );
}

/// A pause is something somebody chose, so it gets a banner rather than
/// an error box (design rule 7) — and it has to say what a pause does and
/// does not do, because the cadence is still there.
#[test]
fn a_paused_job_explains_the_pause_and_offers_the_way_out() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut job = a_job(JOB, DAILY_3AM);
            job.paused = true;
            hold(ctx, vec![job]);
            opened(ctx, JOB);
        },
        detail_view,
    );
    assert!(
        html.contains(r#"<div class="banner">"#) && html.contains("will not fire until you"),
        "the paused banner is gone, so the only sign a job is paused is \
         the word beside a dot: {html}"
    );
    assert!(
        !html.contains("error-box"),
        "a pause somebody chose is being drawn as a failure: {html}"
    );
    assert!(
        html.contains("Resume") && !html.contains(">Pause</button>"),
        "the paused detail is offering Pause instead of Resume: {html}"
    );
}

/// While a run is in flight, watching it is the thing to do — and it needs
/// a whole `SessionInfo`, which only the history has. The Kill button and
/// the Started fact belong to the same moment.
#[test]
fn a_running_job_offers_the_transcript_the_kill_and_how_long_it_has_been() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut job = a_job(JOB, DAILY_3AM);
            job.currently_running = true;
            job.current_session_id = Some("sess-42".to_owned());
            hold(ctx, vec![job]);
            opened(ctx, JOB);
            let mut history = ctx.scheduler.history;
            history.set(settled(vec![a_run("sess-42", Some("/repo"))]));
        },
        detail_view,
    );
    assert!(
        html.contains(r#"<button class="btn primary">"#) && html.contains("Watch it run"),
        "a run in flight is not offering its transcript as the primary \
         action, which is the best thing on this screen: {html}"
    );
    assert!(
        html.contains("Kill"),
        "a run in flight cannot be stopped from its own screen: {html}"
    );
    assert!(
        html.contains(r#"<span class="setting-name">Started</span>"#),
        "the Started fact is missing, so nothing says how long the run \
         has been going: {html}"
    );
}

/// "Watch it run" opens a transcript, and `session/load` needs the
/// session's `cwd`. A job whose current session is not in the history —
/// or is there without a working directory — has no answer, and a button
/// that opens the wrong directory is worse than no button.
#[test]
fn watch_is_not_offered_without_a_session_it_could_actually_open() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut job = a_job(JOB, DAILY_3AM);
            job.currently_running = true;
            job.current_session_id = Some("sess-42".to_owned());
            hold(ctx, vec![job]);
            opened(ctx, JOB);
            let mut history = ctx.scheduler.history;
            history.set(settled(vec![a_run("sess-42", None)]));
        },
        detail_view,
    );
    assert!(
        !html.contains("Watch it run"),
        "the transcript is offered for a session with no working \
         directory, so the tap opens a chat against the wrong one: {html}"
    );
    assert!(
        html.contains(r#"<button class="btn primary">"#) && html.contains("Run now"),
        "with Watch gone, Run now should have taken the one primary this \
         screen gets: {html}"
    );
}

/// A cadence this app's grammar cannot hold is evidence, not state: it is
/// the only way to recognise the schedule on the machine that can edit it.
/// So it renders as a fact that says where to change it, and not as a
/// control that would rewrite it.
#[test]
fn a_cron_this_app_cannot_express_is_shown_as_itself_and_not_as_a_control() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, UNREADABLE)]);
            opened(ctx, JOB);
        },
        detail_view,
    );
    assert!(
        html.contains(&format!(
            r#"<span class="setting-name">Cadence</span><span class="setting-value">{UNREADABLE}</span>"#
        )),
        "the raw cron is not on screen, so there is no way to recognise \
         this schedule on the client that set it: {html}"
    );
    assert!(
        html.contains("in a form this app cannot edit"),
        "nothing says why the cadence is not editable here: {html}"
    );
    assert!(
        !html.contains("this phone"),
        "a 1440x860 window is being told a phone cannot edit its form, \
         when what cannot is this app's five-row cron builder on either \
         shell: {html}"
    );
    assert!(
        !html.contains(r#"<span class="setting-name">Cadence</span></span>"#),
        "the unreadable cadence is still a button, and tapping it can \
         only replace a schedule this app did not write: {html}"
    );
}
