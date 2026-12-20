use super::*;

/// Exactly one loop, whatever is mounted.
///
/// On the phone one screen is up at a time, so both claim and the epoch
/// hands the loop over. On the desktop both are mounted at once and the
/// hand-over would be a silent stop: the detail's claim retires the list's
/// loop, and closing the detail then unmounts the only one left — after
/// which nothing polls the Scheduler until you leave the destination and
/// come back, because `use_future` does not re-run for a component that
/// never unmounted.
#[test]
fn the_desktop_detail_does_not_take_the_poll_off_the_list() {
    assert!(claims_the_poll(PollSite::List, Shell::Desktop));
    assert!(
        !claims_the_poll(PollSite::Detail, Shell::Desktop),
        "the detail is mounted BESIDE the list on the desktop, so a second \
         claim retires the list's loop and closing the detail leaves none"
    );
}

/// The phone's arm is unchanged, and this is the assertion that says so:
/// `cargo test` runs the desktop arm on a host, so a `cfg` in
/// `claims_the_poll` would leave this claim checked by nothing at all.
#[test]
fn the_phone_still_polls_from_whichever_screen_is_up() {
    assert!(claims_the_poll(PollSite::List, Shell::Mobile));
    assert!(claims_the_poll(PollSite::Detail, Shell::Mobile));
}

/// The dump keys this destination files its states under. Stated here as
/// well as in `crate::scheduler` because this is the file that has to be
/// re-captured when one of them changes, and `scripts/capture-gallery.py`
/// carries a label for each.
#[test]
fn the_two_screens_are_the_two_keys_the_gallery_expects() {
    assert_eq!(dump_key(Screen::List), "scheduler");
    assert_eq!(dump_key(Screen::Detail), "scheduler-detail");
}

// ------------------------------------------------- the list's six arms
//
// Three of them draw a screen with nothing on it, and they are three
// different facts: "this goose cannot schedule", "this phone cannot see
// it" and "there is nothing on a timer". Collapsing any pair into the
// other is a sentence that is simply untrue, which is the failure this
// whole `match` exists to prevent.

/// A goose started without `--enable-scheduler` is not a broken one. The
/// sentence has to name the flag, because the fix is on the machine
/// running goose and no amount of tapping on the phone reaches it — and
/// it must not be dressed as an error, or it invites a retry that could
/// never work.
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

/// Offline is deliberately not the empty state. The app has no idea
/// whether anything is on a timer, and "Nothing is on a timer" would be
/// the app stating something it cannot know.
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

/// A failed `schedules/list` gets said out loud. The alternative — an
/// empty list — is the same screen a working server with no jobs draws,
/// and there would be nothing on it to explain the difference.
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

/// The gap between asking and being answered is its own sentence.
/// Without it the first frame of every visit claims the server has
/// nothing scheduled.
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

/// Nothing here can create a schedule — `schedules/create` wants a whole
/// recipe body this app does not author — so the empty state has to point
/// at the screen that can. A bare "no schedules" would be a dead end.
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

/// The row is the whole list. Each of these four is a separate decision
/// taken in `crate::scheduler` and rendered here, and a row that lost any
/// of them still looks like a row.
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

/// Pause and Resume are the same button wearing the job's own state. Get
/// this backwards and a tap on a paused job pauses it again — the request
/// succeeds, and nothing on screen changes.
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

/// The advisory flag is the whole reason a tap on Run now feels like
/// anything: the server does not report the run for up to thirty seconds,
/// and this device already knows. Promotion only — a job the server calls
/// paused shows as running while a run this phone started is in flight.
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

/// Which row the detail column came from. Only on the desktop, and only
/// while something is actually open: the id outlives the screen that set
/// it, so without the second half a row comes back from a detail still
/// highlighted beside a pane that says nothing is open.
#[test]
fn exactly_the_open_row_is_marked_and_only_while_one_is_open() {
    let marked = render_seeded(
        |ctx| {
            go_online(ctx);
            hold(ctx, vec![a_job(JOB, DAILY_3AM), a_job(OTHER, DAILY_3AM)]);
            opened(ctx, JOB);
        },
        list_view,
    );
    let count = marked.matches(r#"class="session-item on""#).count();
    assert_eq!(
        count, 1,
        "the desktop list marks {count} of its two rows as the one the \
         detail column is showing, and there is exactly one detail \
         column: {marked}"
    );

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
        "a row is painted as the one being shown while the detail column \
         is closed, so the two columns say opposite things: {at_root}"
    );
}
