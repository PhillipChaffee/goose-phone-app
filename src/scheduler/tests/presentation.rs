use super::*;

/// Two screens under one dump key means the second overwrites the first in
/// the gallery, and whatever it was showing sits outside everything
/// `docs/audit.js` checks.
#[test]
fn each_screen_dumps_under_a_key_of_its_own() {
    assert_ne!(dump_key(Screen::List), dump_key(Screen::Detail));
    // The list's key is the destination id, which is what the shell falls
    // back to when a destination names no screen.
    assert_eq!(dump_key(Screen::List), "scheduler");
}

// ---- the poll ----

/// A loop retires for a newer loop, and for the screen going away. Nothing
/// else ends it — a disconnection is temporary, and a screen that stopped
/// polling because the tailnet blinked would stay wrong until somebody
/// pulled it.
#[test]
fn a_poll_loop_retires_for_a_newer_loop_and_for_leaving_the_tab() {
    let tick = |current, tab, connected, loading, overlay| {
        poll_tick(7, current, tab, connected, loading, overlay)
    };
    assert_eq!(tick(7, Tab::Scheduler, true, false, false), Tick::Fetch);
    assert_eq!(tick(8, Tab::Scheduler, true, false, false), Tick::Retire);
    assert_eq!(tick(7, Tab::Home, true, false, false), Tick::Retire);
    assert_eq!(tick(7, Tab::Recipes, true, false, false), Tick::Retire);
    // Temporary, so the loop stays alive and asks again.
    assert_eq!(tick(7, Tab::Scheduler, false, false, false), Tick::Idle);
}

/// The list timeout is 30 s and the busy cadence is 5 s, so a slow tailnet
/// would otherwise stack six requests behind each other.
#[test]
fn a_tick_never_stacks_on_a_fetch_that_is_still_out() {
    assert_eq!(
        poll_tick(1, 1, Tab::Scheduler, true, true, false),
        Tick::Idle
    );
}

/// A re-list under an open sheet reorders the rows behind it, which on the
/// native renderer is a visible reflow under something you are in the
/// middle of deciding.
#[test]
fn an_open_overlay_suspends_the_poll() {
    assert_eq!(
        poll_tick(1, 1, Tab::Scheduler, true, false, true),
        Tick::Idle
    );
    assert!(!Sheet::Closed.is_open());
    for sheet in [
        Sheet::Cadence,
        Sheet::ConfirmKill("x".to_owned()),
        Sheet::ConfirmDelete("x".to_owned()),
    ] {
        assert!(sheet.is_open());
    }
}

/// The advisory flag's first job: tighten the cadence the moment Run now is
/// pressed, rather than up to thirty seconds later — which is exactly the
/// window in which somebody is watching to see whether their tap did
/// anything.
#[test]
fn a_run_this_device_started_tightens_the_cadence_before_the_server_agrees() {
    let jobs = [job("nightly", "0 0 2 * * *", false, false)];
    let mut mine = HashSet::new();
    assert!(!any_running(&jobs, &mine));
    assert_eq!(poll_interval(false), POLL_IDLE);

    mine.insert("nightly".to_owned());
    assert!(any_running(&jobs, &mine));
    assert_eq!(poll_interval(true), POLL_BUSY);
}

/// Promotion only. The flag may say "running" sooner than the server does
/// and never later, so a request that died on a dead socket cannot pin a
/// dot on forever.
#[test]
fn the_local_flag_only_ever_promotes() {
    let paused = job("nightly", "0 0 2 * * *", false, true);
    let mut mine = HashSet::new();
    assert_eq!(row_state(&paused, &mine), ScheduleState::Paused);
    mine.insert("nightly".to_owned());
    assert_eq!(row_state(&paused, &mine), ScheduleState::Running);

    // And a job the server calls running stays running whatever this
    // device thinks.
    let running = job("other", "0 0 2 * * *", true, false);
    assert_eq!(row_state(&running, &HashSet::new()), ScheduleState::Running);
}

/// The history is the best thing on the screen, so the poll that notices a
/// run end is the right moment to fetch it — and only for the job whose
/// detail is actually open.
#[test]
fn a_run_ending_under_the_open_job_is_what_refetches_its_history() {
    let before = [job("nightly", "0 0 2 * * *", true, false)];
    let after = [job("nightly", "0 0 2 * * *", false, false)];
    assert!(history_is_stale(&before, &after, Some("nightly")));
    // Still running: nothing new to fetch.
    assert!(!history_is_stale(&before, &before, Some("nightly")));
    // A background job finishing is not a reason to fetch anything.
    assert!(!history_is_stale(&before, &after, Some("other")));
    assert!(!history_is_stale(&before, &after, None));
}

// ---- copy ----

/// `relative_time` answers "now" under a minute, and "running now" reads as
/// a status that has not started rather than as a duration.
#[test]
fn a_run_in_flight_says_running_rather_than_running_now() {
    let start = "2026-08-25T09:00:00Z";
    let epoch = rfc3339_to_epoch(start).unwrap_or_default();
    // Under a minute, where `relative_time` would answer "now" — and
    // "running now" reads as a status that has not started.
    assert_eq!(running_for(Some(start), epoch + 59), "running");
    // Absent is the honest common case, not an error: goose omits
    // `jobStartTime` on a job it has only just marked running.
    assert_eq!(running_for(None, epoch), "running");
    assert_eq!(running_for(Some("not a timestamp"), epoch), "running");
}

#[test]
fn a_run_in_flight_is_measured_in_the_unit_it_has_reached() {
    let start = "2026-01-02T03:00:00Z";
    let epoch = rfc3339_to_epoch(start).unwrap_or_default();
    assert_eq!(running_for(Some(start), epoch + 30), "running");
    assert_eq!(running_for(Some(start), epoch + 4 * 60), "running 4m");
    assert_eq!(running_for(Some(start), epoch + 3 * 3_600), "running 3h");
    assert_eq!(running_for(Some(start), epoch + 2 * 86_400), "running 2d");
    // A clock that disagrees with the server's is not a negative duration.
    assert_eq!(running_for(Some(start), epoch - 500), "running");
}

#[test]
fn a_job_that_never_ran_says_never() {
    let mut job = job("nightly", "0 0 2 * * *", false, false);
    assert_eq!(last_run_label(&job), "never");
    job.last_run = Some("nonsense".to_owned());
    assert_eq!(last_run_label(&job), "never");
}

/// Design rule 8, mechanically: whatever the server stored, what the row
/// gets is a sentence.
#[test]
fn a_row_reads_as_words_and_never_as_a_cron() {
    let now = 1_800_000_000;
    let scheduled = job("nightly", "0 30 9 * * 1-5", false, false);
    assert_eq!(
        state_label(&scheduled, ScheduleState::Scheduled, now),
        "Runs every weekday at 9:30 AM"
    );

    // A cron this grammar cannot hold still gets words on the row; the
    // detail is where the expression itself is shown as evidence.
    let odd = job("smoke", "*/15 9-17 * * 1-5", false, false);
    let label = state_label(&odd, ScheduleState::Scheduled, now);
    assert_eq!(label, "Runs on a schedule");
    assert!(!label.contains('*'), "the cron leaked into the copy");

    assert_eq!(
        state_label(&scheduled, ScheduleState::Paused, now),
        "paused"
    );
}

/// A running row says how long the run has been going — not the bare word
/// "running", and above all not the cadence. The cadence is what the job
/// will do *next*, which is not what somebody watching a run in flight is
/// looking at the row to find out.
#[test]
fn a_running_row_says_how_long_the_run_has_been_going() {
    let mut running = job("nightly", "0 30 9 * * 1-5", true, false);
    running.job_start_time = Some("2026-01-02T03:00:00Z".to_owned());
    let epoch = rfc3339_to_epoch("2026-01-02T03:00:00Z").unwrap_or_default();
    assert_eq!(
        state_label(&running, ScheduleState::Running, epoch + 2 * 3_600),
        "running 2h"
    );
}

#[test]
fn a_job_title_is_a_name_and_not_a_file_stem() {
    assert_eq!(
        title_for("nightly-dependency-audit"),
        "Nightly dependency audit"
    );
    assert_eq!(
        title_for("weekly_changelog_digest"),
        "Weekly changelog digest"
    );
}

#[test]
fn the_recipe_name_drops_the_path_and_the_extension() {
    assert_eq!(
        recipe_name("/home/demo/.config/goose/scheduled-recipes/nightly.yaml"),
        "nightly"
    );
    assert_eq!(recipe_name("/a/b/nightly.yml"), "nightly");
    assert_eq!(recipe_name("nightly.yaml"), "nightly");
    assert_eq!(recipe_name(""), "");
}

// ---- the sheet ----

/// `schedules/update` takes a required cron, so "Never" would be a choice
/// with no method behind it. Taking a job off its timer is Delete.
#[test]
fn the_cadence_sheet_offers_no_never() {
    let rows = cadence_rows(Schedule::default(), true);
    assert!(
        !rows
            .iter()
            .flat_map(|row| &row.choices)
            .any(|choice| choice.value == crate::recipes::SCHEDULE_OFF),
        "the cadence sheet still offers Never"
    );
    // And the rest of the sheet is untouched — this drops one choice, it
    // does not fork the grammar.
    let repeat = rows.first();
    assert_eq!(repeat.map(|row| row.name.as_str()), Some("Repeat"));
    assert_eq!(
        repeat.map(|row| row.choices.len()),
        Some(crate::cron::Repeat::ALL.len())
    );
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Repeat", "Hour", "Minute"]);
}

/// A cron nobody here can express is shown as itself and left alone —
/// opening a sheet on it could only rewrite it into something else.
#[test]
fn a_cron_this_grammar_cannot_hold_is_a_fact_rather_than_a_control() {
    let odd = job("smoke", "*/15 9-17 * * 1-5", false, false);
    assert_eq!(
        cadence(&odd),
        Cadence::Fixed("*/15 9-17 * * 1-5".to_owned())
    );

    let plain = job("nightly", "0 30 9 * * 1-5", false, false);
    assert!(matches!(cadence(&plain), Cadence::Editable(_)));
}

// ---- the detail's buttons ----

#[test]
fn kill_is_only_offered_for_something_that_is_running() {
    for state in [ScheduleState::Paused, ScheduleState::Scheduled] {
        let ids: Vec<&str> = detail_actions(state, true)
            .iter()
            .map(|action| action.id)
            .collect();
        assert!(!ids.contains(&"kill"), "{ids:?}");
        assert!(!ids.contains(&"watch"), "{ids:?}");
    }
    let ids: Vec<&str> = detail_actions(ScheduleState::Running, true)
        .iter()
        .map(|action| action.id)
        .collect();
    assert_eq!(ids, ["watch", "run", "pause", "kill"]);
}

/// Without a session in hand there is nothing to open, and a button that
/// loads a transcript against the wrong directory is worse than no button.
#[test]
fn watching_is_only_offered_when_there_is_something_to_watch() {
    let ids: Vec<&str> = detail_actions(ScheduleState::Running, false)
        .iter()
        .map(|action| action.id)
        .collect();
    assert_eq!(ids, ["run", "pause", "kill"]);
}

#[test]
fn exactly_one_button_is_the_primary_one() {
    for (state, can_watch) in [
        (ScheduleState::Running, true),
        (ScheduleState::Running, false),
        (ScheduleState::Paused, true),
        (ScheduleState::Scheduled, false),
    ] {
        let actions = detail_actions(state, can_watch);
        let primaries = actions
            .iter()
            .filter(|action| action.class.contains("primary"))
            .count();
        assert_eq!(primaries, 1, "{state:?} / {can_watch}: {actions:?}");
    }
    // While something is running the star is the transcript, not another
    // start.
    assert_eq!(detail_actions(ScheduleState::Running, true)[0].id, "watch");
}

#[test]
fn a_paused_job_offers_resume_and_a_running_one_offers_pause() {
    let paused = detail_actions(ScheduleState::Paused, false);
    assert_eq!(paused[1].id, "resume");
    assert_eq!(paused[1].label, "Resume");
    let scheduled = detail_actions(ScheduleState::Scheduled, false);
    assert_eq!(scheduled[1].id, "pause");
}

#[test]
fn the_run_in_flight_is_found_in_the_history_or_not_offered_at_all() {
    let history = [
        session("20260825_9", Some("/home/demo")),
        session("20260824_1", Some("/home/demo")),
    ];
    let found = watch_target(&history, Some("20260825_9"));
    assert_eq!(
        found.map(|info| info.session_id).as_deref(),
        Some("20260825_9")
    );

    // Not in the history yet — a run started seconds ago.
    assert!(watch_target(&history, Some("20260826_1")).is_none());
    // Nothing running.
    assert!(watch_target(&history, None).is_none());
    // Present but with no cwd, so `session/load` has nowhere to load from.
    let cwdless = [session("20260825_9", None)];
    assert!(watch_target(&cwdless, Some("20260825_9")).is_none());
}

// ---- facts ----

#[test]
fn the_facts_state_a_started_time_only_while_something_is_started() {
    let now = 1_800_000_000;
    let idle = facts(&job("nightly", "0 0 2 * * *", false, false), now);
    let idle_rows: Vec<&str> = idle.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(idle_rows, ["Recipe", "Last run"]);

    let mut running = job("nightly", "0 0 2 * * *", true, false);
    running.job_start_time = Some("2026-01-02T03:00:00Z".to_owned());
    let epoch = rfc3339_to_epoch("2026-01-02T03:00:00Z").unwrap_or_default();
    let rows = facts(&running, epoch + 300);
    let running_rows: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.name.as_str(), r.value.as_str()))
        .collect();
    assert_eq!(
        running_rows,
        [
            ("Recipe", "nightly"),
            ("Last run", "never"),
            ("Started", "running 5m"),
        ]
    );
}

/// The Last run note is the one sentence on this card about a machine, and
/// this card is shared: it said "the phone" in a 1440x860 window, which is
/// #161. It reaches the reader through `crate::recipes` now, because the
/// recipe's own schedule sheet says the same thing and used to say it in a
/// second copy that would have had to be corrected separately.
///
/// Asserted through the function rather than against a frozen string, so
/// the arm this host cannot render is still the arm that is checked — the
/// two words themselves are pinned in `crate::shell`.
#[test]
fn the_last_run_note_names_the_machine_the_reader_is_at() {
    let rows = facts(&job("nightly", "0 0 2 * * *", false, false), 1_800_000_000);
    let note = rows
        .iter()
        .find(|row| row.name == "Last run")
        .and_then(|row| row.note.clone())
        .unwrap_or_default();
    assert_eq!(note, crate::recipes::runs_without_you(Shell::CURRENT));
    assert!(
        !note.contains("this phone"),
        "the card is telling a desktop reader their phone has to be on \
         for a server-side timer: {note}"
    );
}
