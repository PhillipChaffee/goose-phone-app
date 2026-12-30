use super::*;
use crate::cron::{Repeat, Schedule};
use crate::views::schedule_editor::{
    choose, runs_without_you, schedule_rows, CRON_SET_ELSEWHERE, SCHEDULE_OFF,
};

#[test]
fn the_run_meta_carries_the_key_goose_reads() {
    assert_eq!(
        run_meta("9f2c41ab6d3e0517"),
        json!({"recipeId": "9f2c41ab6d3e0517"})
    );
}

#[test]
fn a_row_with_nothing_to_say_says_nothing() {
    let meta = row_meta(&entry(&plain(), &Value::Null));
    assert_eq!(meta, RowMeta::default());
}

#[test]
fn a_scheduled_row_reads_as_a_sentence_not_as_a_cron() {
    let meta = row_meta(&entry(&plain(), &json!("30 8 * * 1-5")));
    assert_eq!(
        meta.schedule.as_deref(),
        Some("Runs every weekday at 8:30 AM")
    );
}

#[test]
fn a_blank_cron_is_not_a_schedule() {
    assert_eq!(row_meta(&entry(&plain(), &json!("   "))).schedule, None);
}

#[test]
fn the_input_count_is_every_parameter_not_just_the_blocking_ones() {
    let meta = row_meta(&entry(&with_parameters(&["optional"]), &Value::Null));
    assert_eq!(meta.inputs.as_deref(), Some("1 input"));
    let meta = row_meta(&entry(
        &with_parameters(&["required", "optional", "user_prompt"]),
        &Value::Null,
    ));
    assert_eq!(meta.inputs.as_deref(), Some("3 inputs"));
}

#[test]
fn a_recipe_that_would_ask_for_values_offers_no_run() {
    for requirement in ["required", "user_prompt"] {
        let entry = entry(&with_parameters(&[requirement]), &Value::Null);
        assert!(entry.needs_input(), "{requirement} should block a run");
        assert_eq!(
            run_offer(entry.needs_input(), ScanState::Clean),
            RunOffer::Blocked
        );
    }
}

#[test]
fn optional_values_still_leave_a_recipe_runnable() {
    let entry = entry(&with_parameters(&["optional"]), &Value::Null);
    assert!(!entry.needs_input());
    assert_eq!(
        run_offer(entry.needs_input(), ScanState::Clean),
        RunOffer::Run
    );
}

#[test]
fn only_a_positive_verdict_puts_run_behind_a_confirm() {
    assert_eq!(run_offer(false, ScanState::Warned), RunOffer::Confirm);
    assert_eq!(run_offer(false, ScanState::Pending), RunOffer::Run);
    assert_eq!(run_offer(false, ScanState::Unknown), RunOffer::Run);
    assert_eq!(run_offer(false, ScanState::Clean), RunOffer::Run);
    assert_eq!(run_offer(true, ScanState::Warned), RunOffer::Blocked);
}

#[test]
fn the_two_shared_schedule_sentences_name_the_right_thing() {
    assert_eq!(
        runs_without_you(),
        "goose runs this on the server, whether or not this phone is on."
    );
    assert!(
        CRON_SET_ELSEWHERE.contains("this app"),
        "the cadence note names something other than the client that has \
         no form for the cron: {CRON_SET_ELSEWHERE}"
    );
    assert!(
        !CRON_SET_ELSEWHERE.contains("phone"),
        "the cadence note should identify the app limitation: {CRON_SET_ELSEWHERE}"
    );
}

#[test]
fn the_inputs_fact_says_why_there_is_no_button() {
    assert_eq!(inputs_fact(0, false), None);
    let (value, note) = inputs_fact(3, true).unwrap();
    assert_eq!(value, "3 inputs · asked for at launch");
    assert!(note.contains("goose Desktop"), "{note}");
    assert!(
        !note.contains("phone"),
        "a 1440x860 window is being told its inputs are a phone's problem: \
         {note}"
    );
    let (value, note) = inputs_fact(1, false).unwrap();
    assert_eq!(value, "1 input");
    assert!(note.contains("defaults"), "{note}");
}

#[test]
fn extensions_and_sub_recipes_are_read_out_of_extra() {
    let entry = entry(
        &json!({
            "title": "Nightly green build",
            "description": "Runs the gate.",
            "settings": {"goose_provider": "anthropic", "goose_model": "claude-sonnet-4-5",
                         "max_turns": 12},
            "extensions": [{"type": "stdio", "name": "github"}],
            "sub_recipes": [{"name": "lint", "path": "/x.yaml"}],
        }),
        &Value::Null,
    );
    let rows = facts(&entry);
    let named: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.name.as_str(), row.value.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            ("Model", "claude-sonnet-4-5"),
            ("Max turns", "12"),
            ("Extensions", "1 extension"),
            ("Sub-recipes", "1 sub-recipe"),
        ]
    );
}

#[test]
fn a_recipe_that_pins_nothing_has_no_facts() {
    assert!(facts(&entry(&plain(), &Value::Null)).is_empty());
}

#[test]
fn the_model_row_names_the_provider_only_when_the_recipe_did() {
    let with_provider = entry(
        &json!({
            "title": "T", "description": "D",
            "settings": {"goose_provider": "anthropic", "goose_model": "claude-sonnet-4-5"},
        }),
        &Value::Null,
    );
    let rows = facts(&with_provider);
    assert_eq!(
        rows[0].note.as_deref(),
        Some("anthropic · pinned by the recipe, not by the session.")
    );

    let bare_model = entry(
        &json!({
            "title": "T", "description": "D",
            "settings": {"goose_model": "claude-sonnet-4-5"},
        }),
        &Value::Null,
    );
    let rows = facts(&bare_model);
    assert_eq!(rows.len(), 1, "a model with no provider is still one row");
    assert_eq!(rows[0].value, "claude-sonnet-4-5");
    assert_eq!(
        rows[0].note.as_deref(),
        Some("The recipe pins this for its own runs."),
        "a recipe that named no provider had one printed for it"
    );
}

#[test]
fn the_facts_card_carries_the_reason_the_run_button_is_missing() {
    let blocked = entry(&with_parameters(&["required", "optional"]), &Value::Null);
    assert_eq!(
        run_offer(blocked.needs_input(), ScanState::Clean),
        RunOffer::Blocked,
        "the fixture has to be a recipe with no Run button, or this test \
         is about nothing"
    );
    let rows = facts(&blocked);
    let inputs = rows
        .iter()
        .find(|row| row.name == "Inputs")
        .expect("a recipe whose Run button is missing must say why on the card");
    assert_eq!(inputs.value, "2 inputs · asked for at launch");
    assert!(
        inputs
            .note
            .as_deref()
            .is_some_and(|n| n.contains("goose Desktop")),
        "the note has to point somewhere the recipe can actually be run"
    );

    let runnable = entry(&with_parameters(&["optional"]), &Value::Null);
    let rows = facts(&runnable);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].value, "1 input");
}

#[test]
fn an_empty_screen_still_says_which_kind_of_empty_it_is() {
    let mut remote = RemoteList::<u8>::new();
    assert_eq!(list_state(&remote, false), ListState::Offline);
    assert_eq!(list_state(&remote, true), ListState::Empty);
    remote.begin();
    assert_eq!(list_state(&remote, true), ListState::Loading);
    remote.settle(Vec::new());
    assert_eq!(list_state(&remote, true), ListState::Empty);
    remote.status = crate::state::ListStatus::Unsupported;
    assert_eq!(list_state(&remote, true), ListState::Unsupported);
    assert_eq!(list_state(&remote, false), ListState::Unsupported);
}

#[test]
fn a_failure_over_an_empty_list_is_kept_where_the_toast_would_have_faded() {
    let mut remote = RemoteList::<u8>::new();
    let toast = remote.fail(&goose_acp_client::AcpError::Transport(
        "no route".to_owned(),
    ));
    assert_eq!(
        toast, None,
        "a failure with an empty screen behind it must be kept, not \
         toasted away"
    );
    assert_eq!(
        list_state(&remote, true),
        ListState::Failed("transport error: no route".to_owned())
    );
    assert_eq!(
        list_state(&remote, false),
        ListState::Offline,
        "a disconnected phone reports the disconnection, not the request \
         that failed while it still had a connection"
    );
    remote.settle(vec![1_u8]);
    assert_eq!(
        list_state(&remote, true),
        ListState::Rows,
        "a successful refetch left the old failure on screen"
    );
}

#[test]
fn rows_outrank_every_way_of_being_empty() {
    let mut remote = RemoteList::new();
    remote.settle(vec![1_u8, 2]);
    remote.begin();
    assert_eq!(list_state(&remote, false), ListState::Rows);
}

fn row_names(schedule: Schedule, on: bool) -> Vec<String> {
    schedule_rows(schedule, on, true)
        .into_iter()
        .map(|row| row.name)
        .collect()
}

#[test]
fn the_sheet_asks_only_what_the_repeat_leaves_open() {
    let base = Schedule::default();
    assert_eq!(row_names(base, false), ["Repeat"]);
    assert_eq!(
        row_names(
            Schedule {
                repeat: Repeat::Hourly,
                ..base
            },
            true
        ),
        ["Repeat", "Minute"]
    );
    assert_eq!(
        row_names(
            Schedule {
                repeat: Repeat::Weekdays,
                ..base
            },
            true
        ),
        ["Repeat", "Hour", "Minute"]
    );
    assert_eq!(
        row_names(
            Schedule {
                repeat: Repeat::Weekly,
                ..base
            },
            true
        ),
        ["Repeat", "Day", "Hour", "Minute"]
    );
    assert_eq!(
        row_names(
            Schedule {
                repeat: Repeat::Monthly,
                ..base
            },
            true
        ),
        ["Repeat", "Day of month", "Hour", "Minute"]
    );
}

#[test]
fn every_row_is_pickable_and_reads_as_words() {
    let schedule = Schedule {
        repeat: Repeat::Weekly,
        weekday: 5,
        hour: 18,
        minute: 30,
        ..Schedule::default()
    };
    let values: Vec<(String, String)> = schedule_rows(schedule, true, true)
        .into_iter()
        .map(|row| {
            assert!(row.choices.len() > 1, "{} degraded to a fact", row.name);
            (row.name, row.value)
        })
        .collect();
    assert_eq!(
        values,
        [
            ("Repeat".to_owned(), "Every week".to_owned()),
            ("Day".to_owned(), "Friday".to_owned()),
            ("Hour".to_owned(), "6 PM".to_owned()),
            ("Minute".to_owned(), ":30".to_owned()),
        ]
    );
}

#[test]
fn switching_repeat_keeps_the_choices_the_other_repeats_made() {
    let mut schedule = Schedule::default();
    let mut on = true;
    choose(&mut schedule, &mut on, "repeat", "weekly");
    choose(&mut schedule, &mut on, "weekday", "4");
    choose(&mut schedule, &mut on, "hour", "17");
    choose(&mut schedule, &mut on, "minute", "45");
    assert_eq!(crate::cron::build(schedule), "0 45 17 * * 4");

    choose(&mut schedule, &mut on, "repeat", "daily");
    assert_eq!(crate::cron::build(schedule), "0 45 17 * * *");
    choose(&mut schedule, &mut on, "repeat", "weekly");
    assert_eq!(crate::cron::build(schedule), "0 45 17 * * 4");
}

#[test]
fn off_is_a_repeat_choice_and_nothing_else_changes_it() {
    let mut schedule = Schedule::default();
    let mut on = true;
    choose(&mut schedule, &mut on, "repeat", SCHEDULE_OFF);
    assert!(!on);
    choose(&mut schedule, &mut on, "minute", "20");
    assert!(!on, "a value row must not switch the schedule back on");
    choose(&mut schedule, &mut on, "repeat", "daily");
    assert!(on);
    assert_eq!(crate::cron::build(schedule), "0 20 9 * * *");
}

#[test]
fn a_tap_this_file_cannot_read_leaves_the_schedule_exactly_as_it_was() {
    let before = Schedule {
        repeat: Repeat::Weekly,
        weekday: 3,
        hour: 7,
        minute: 15,
        ..Schedule::default()
    };
    let mut schedule = before;
    let mut on = true;

    choose(&mut schedule, &mut on, "second", "30");
    choose(&mut schedule, &mut on, "", "");
    choose(&mut schedule, &mut on, "hour", "half past noon");
    choose(&mut schedule, &mut on, "weekday", "-1");
    choose(&mut schedule, &mut on, "minute", "999");

    assert!(on, "an unreadable tap turned the schedule off");
    assert_eq!(
        crate::cron::build(schedule),
        crate::cron::build(before),
        "an unreadable tap moved the schedule to a time nobody picked"
    );

    choose(&mut schedule, &mut on, "repeat", SCHEDULE_OFF);
    assert!(!on);
    choose(&mut schedule, &mut on, "repeat", "fortnightly");
    assert!(
        on,
        "a repeat id this build does not know still means the schedule is on"
    );
    assert_eq!(
        crate::cron::build(schedule),
        crate::cron::build(before),
        "an unknown repeat id rewrote the schedule"
    );
}
