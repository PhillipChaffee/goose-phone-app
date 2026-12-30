use super::*;

#[test]
fn the_two_screens_are_the_two_keys_the_gallery_expects() {
    assert_eq!(dump_key(Screen::List), "scheduler");
    assert_eq!(dump_key(Screen::Detail), "scheduler-detail");
}

#[test]
fn a_server_with_scheduling_off_is_told_which_flag_turns_it_on() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut list = ctx.scheduler.list;
            list.write().status = crate::state::ListStatus::Unsupported;
        },
        list_view,
    );
    assert!(
        html.contains("--enable-scheduler"),
        "the unsupported arm no longer names the flag, so a reader is \
         told scheduling does not work and not what to do about it: {html}"
    );
    assert!(
        !html.contains("error-box"),
        "a goose built without the scheduler is being painted as a \
         failure, which offers a retry that cannot succeed: {html}"
    );
}

#[test]
fn a_disconnected_phone_says_it_cannot_see_rather_than_that_there_is_nothing() {
    let html = render(list_view);
    assert!(
        html.contains("Not connected. Schedules live on your goose server."),
        "a cold launch is not showing the offline sentence: {html}"
    );
    assert!(
        !html.contains("Nothing is on a timer"),
        "an unreachable server is being reported as a server with no \
         schedules, which is a claim this app cannot make: {html}"
    );
}

#[test]
fn a_failed_fetch_shows_the_servers_own_words() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut list = ctx.scheduler.list;
            list.write().inline_error = Some("schedules/list timed out".to_owned());
        },
        list_view,
    );
    assert!(
        html.contains("schedules/list timed out"),
        "the failure the server reported is not on screen, so the list \
         reads as empty when it is actually broken: {html}"
    );
    assert!(
        html.contains("error-box"),
        "the failure is being shown as ordinary copy rather than as a \
         failure: {html}"
    );
}

#[test]
fn loading_schedules_shows_progress_and_marks_scroller_refreshing() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut list = ctx.scheduler.list;
            list.write().status = crate::state::ListStatus::Loading;
        },
        list_view,
    );
    assert!(
        html.contains("Loading schedules…"),
        "a fetch in flight is drawing something other than the loading \
         sentence: {html}"
    );
    assert!(
        html.contains(r#"data-refreshing="true""#),
        "the scroller is not advertising that it is refreshing, so the \
         pull gesture's spinner never arms: {html}"
    );
}

#[test]
fn an_empty_scheduler_sends_the_reader_to_recipes() {
    let html = render_seeded(go_online, list_view);
    assert!(
        html.contains("Nothing is on a timer."),
        "the empty state is not the empty state: {html}"
    );
    assert!(
        html.contains("Open Recipes"),
        "the empty Scheduler no longer offers the way to make a \
         schedule, which leaves the screen a dead end: {html}"
    );
}

#[test]
fn a_row_carries_the_jobs_name_its_age_its_state_and_its_actions() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM)]);
        },
        list_view,
    );
    assert!(
        html.contains("Nightly dependency audit"),
        "the row is printing the raw job id instead of a name, so the \
         list reads as a directory listing: {html}"
    );
    assert!(
        html.contains(r#"<span class="session-age">never</span>"#),
        "a job that has never run is not saying so: {html}"
    );
    assert!(
        html.contains(&format!(
            r#"<span class="dot on"></span> {DAILY_3AM_WORDS}"#
        )),
        "the row's dot and its cadence have come apart: {html}"
    );
    assert!(
        html.contains("Pause") && html.contains("Delete"),
        "the row's tray has lost an action: {html}"
    );
}

#[test]
fn a_paused_job_offers_resume_and_not_pause() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut job = a_job(JOB, DAILY_3AM);
            job.paused = true;
            hold(ctx, vec![job]);
        },
        list_view,
    );
    assert!(
        html.contains("Resume"),
        "a paused job is not offering the way to un-pause it: {html}"
    );
    assert!(
        !html.contains("Pause"),
        "a paused job is offering Pause, which sends the request it is \
         already the result of: {html}"
    );
    assert!(
        html.contains(r#"<span class="dot off"></span> paused"#),
        "a paused job is not wearing the paused dot: {html}"
    );
}

#[test]
fn a_run_this_device_started_shows_busy_before_the_server_agrees() {
    let html = render_seeded(
        |ctx| {
            go_online(ctx);
            let mut job = a_job(JOB, DAILY_3AM);
            job.paused = true;
            hold(ctx, vec![job]);
            let mut started = ctx.scheduler.started_here;
            started.set(std::iter::once(JOB.to_owned()).collect());
        },
        list_view,
    );
    assert!(
        html.contains(r#"<span class="dot busy"></span> running"#),
        "a run this device just started is not showing as running, so \
         pressing Run now looks like it did nothing for up to thirty \
         seconds: {html}"
    );
    assert!(
        html.contains("Resume"),
        "the tray has followed the advisory flag instead of the server's \
         own paused flag, which is the one Resume acts on: {html}"
    );
}

#[test]
fn returning_to_the_scheduler_list_leaves_no_selected_row() {
    let at_root = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM), a_job(OTHER, DAILY_3AM)]);
            let mut open = ctx.scheduler.open;
            open.set(Some(JOB.to_owned()));
        },
        list_view,
    );
    assert!(
        !at_root.contains(r#"class="session-item on""#),
        "a job stayed highlighted after returning to the list: {at_root}"
    );
}
