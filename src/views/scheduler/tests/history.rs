use super::*;

// ------------------------------------------------------- the run history
//
// `runs` is the six-way answer again, and this is where an empty-looking
// screen lies loudest: "No runs yet" is a statement about the JOB, and
// it is true only when the server was asked and said none.

/// A goose old enough to schedule but not to list a job's sessions is a
/// real server, not a failure — the method cache is per-method. It gets a
/// hint pointing at the screen that does have the sessions.
#[test]
fn a_goose_without_the_sessions_method_is_pointed_at_chats() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
            let mut history = ctx.scheduler.history;
            history.write().status = crate::state::ListStatus::Unsupported;
        },
        detail_view,
    );
    assert!(
        html.contains("Its sessions are on the Chats screen."),
        "a goose that cannot list a job's runs is not saying where the \
         runs are instead: {html}"
    );
    assert!(
        !html.contains("No runs yet"),
        "a method this server does not have is being reported as a job \
         that has never run: {html}"
    );
}

/// A socket that died before the ask is an absence of an answer, not an
/// answer of absence.
#[test]
fn an_offline_phone_does_not_claim_the_job_has_never_run() {
    let html = render_seeded(
        |ctx| {
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        detail_view,
    );
    assert!(
        // Matched without the apostrophe, which `dioxus-ssr` writes as
        // `&#39;`: the sentence is what is being asserted, not the entity.
        html.contains("runs live on your goose server."),
        "the offline history is not saying why it is empty: {html}"
    );
    assert!(
        !html.contains("No runs yet"),
        "an unreachable server is being reported as a job that has never \
         run — the exact false statement this arm exists to stop: {html}"
    );
}

/// A call that failed gets said. Dressed as an absence it becomes a wrong
/// statement about the job rather than a missing one.
#[test]
fn a_failed_history_fetch_is_reported_rather_than_shown_as_no_runs() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
            let mut history = ctx.scheduler.history;
            history.write().inline_error = Some("sessions/list refused the cursor".to_owned());
        },
        detail_view,
    );
    assert!(
        html.contains("sessions/list refused the cursor"),
        "the history's failure is not on screen: {html}"
    );
    assert!(
        !html.contains("No runs yet"),
        "a failed fetch is being reported as a job that has never run: \
         {html}"
    );
}

/// `open` arms the history slot before the screen paints, precisely so
/// this frame says "asking" rather than "none". Losing the loading arm
/// puts "No runs yet" on screen for the length of every fetch.
#[test]
fn loading_run_history_shows_progress_and_hides_no_runs_message() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
            let mut history = ctx.scheduler.history;
            history.write().status = crate::state::ListStatus::Loading;
        },
        detail_view,
    );
    assert!(
        // The apostrophe is `&#39;` in the rendered markup; the sentence
        // is what matters here, not the entity.
        html.contains("Loading this job"),
        "a history fetch in flight is drawing something else: {html}"
    );
    assert!(
        !html.contains("No runs yet"),
        "the screen claims the job has never run while it is still \
         finding out: {html}"
    );
}

/// The one arm entitled to say it: asked, and answered with none.
#[test]
fn a_job_the_server_says_has_never_run_is_the_only_one_told_so() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        detail_view,
    );
    assert!(
        html.contains("No runs yet. When it fires, the session it writes shows up here."),
        "the one honest empty state is missing: {html}"
    );
}

/// A run is a chat, so it is the Chats row unchanged — down to the
/// message count and the snippet. The one difference is that it carries
/// no actions: deleting a session belongs where sessions are deleted.
#[test]
fn a_run_renders_as_the_chat_row_it_is_and_offers_no_delete() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
            opened(ctx, JOB);
            let mut history = ctx.scheduler.history;
            history.set(settled(vec![a_run("sess-42", Some("/repo"))]));
        },
        detail_view,
    );
    assert!(
        html.contains(r#"<div class="session-title">Dependency audit</div>"#),
        "a run is not showing the session's own title: {html}"
    );
    assert!(
        html.contains(r#"<span class="session-age">Mar 14</span>"#),
        "a run is not showing when it happened: {html}"
    );
    assert!(
        html.contains("12 msgs") && html.contains("4 crates behind"),
        "the run row lost the count and the snippet that make it worth \
         scanning: {html}"
    );
    assert!(
        !html.contains("session-actions"),
        "a run row grew a swipe tray, which would delete a chat from the \
         one screen that is not the chats list: {html}"
    );
}
