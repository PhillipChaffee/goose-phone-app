use super::*;

/// The one wire key this file writes. `_meta.recipeId` is the whole
/// mechanism — it is what makes the new session the recipe's — and goose
/// drops an unknown `_meta` key silently, so nothing downstream of a
/// mis-spelling would fail: the chat would simply open without the recipe.
#[test]
fn the_run_meta_carries_the_key_goose_reads() {
    assert_eq!(
        run_meta("9f2c41ab6d3e0517"),
        json!({"recipeId": "9f2c41ab6d3e0517"})
    );
}

/// The row says what is true and nothing else: no schedule line for a
/// recipe that is not on a timer, no input line for one that takes none.
#[test]
fn a_row_with_nothing_to_say_says_nothing() {
    let meta = row_meta(&entry(&plain(), &Value::Null));
    assert_eq!(meta, RowMeta::default());
}

/// Rule 8: the cron string is mapped to copy before it reaches the row.
#[test]
fn a_scheduled_row_reads_as_a_sentence_not_as_a_cron() {
    let meta = row_meta(&entry(&plain(), &json!("30 8 * * 1-5")));
    assert_eq!(
        meta.schedule.as_deref(),
        Some("Runs every weekday at 8:30 AM")
    );
}

/// goose builds `schedule_cron` by joining scheduler jobs to recipe
/// paths, so a blank one is reachable — and it would otherwise light a
/// "scheduled" dot on a row with no schedule behind it.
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

/// The rule the whole Run flow turns on: a recipe goose would stop and
/// ask about gets no button, because this client cannot answer the ask.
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

/// Optional parameters are not an ask: goose renders them from their
/// defaults and runs.
#[test]
fn optional_values_still_leave_a_recipe_runnable() {
    let entry = entry(&with_parameters(&["optional"]), &Value::Null);
    assert!(!entry.needs_input());
    assert_eq!(
        run_offer(entry.needs_input(), ScanState::Clean),
        RunOffer::Run
    );
}

/// A scan that could not be got is not a scan that failed: it reads as
/// clean, or the button disappears on every server without the method.
#[test]
fn only_a_positive_verdict_puts_run_behind_a_confirm() {
    assert_eq!(run_offer(false, ScanState::Warned), RunOffer::Confirm);
    assert_eq!(run_offer(false, ScanState::Pending), RunOffer::Run);
    assert_eq!(run_offer(false, ScanState::Unknown), RunOffer::Run);
    assert_eq!(run_offer(false, ScanState::Clean), RunOffer::Run);
    // Blocked wins over everything: there is no button to put behind a
    // confirm in the first place.
    assert_eq!(run_offer(true, ScanState::Warned), RunOffer::Blocked);
}

/// The two sentences the Recipes sheet and the Scheduler both say, and the
/// two different answers #161 turned out to want.
///
/// The cadence note DROPS the device: what cannot express a cron is this
/// client's five-row form, which is the same five rows on both shells, so
/// naming the hardware was naming the wrong obstacle as well as the wrong
/// machine. The schedule promise KEEPS it and chooses per shell: the whole
/// point of a server-side timer is that your own machine need not be awake,
/// and that sentence has to name the machine the reader has.
///
/// Both arms asserted, because only one of them is ever rendered here — a
/// host `cargo test` is `Shell::Desktop`, so a render-only check would
/// leave the phone's wording, which is the one that ships, verified by
/// nothing at all.
#[test]
fn the_two_shared_schedule_sentences_name_the_right_thing() {
    assert_eq!(
        runs_without_you(Shell::Mobile),
        "goose runs this on the server, whether or not this phone is on."
    );
    assert_eq!(
        runs_without_you(Shell::Desktop),
        "goose runs this on the server, whether or not this computer is on."
    );
    assert!(
        CRON_SET_ELSEWHERE.contains("this app"),
        "the cadence note names something other than the client that has \
         no form for the cron: {CRON_SET_ELSEWHERE}"
    );
    assert!(
        !CRON_SET_ELSEWHERE.contains("phone"),
        "the cadence note is back to telling a 1440x860 window it is a \
         phone: {CRON_SET_ELSEWHERE}"
    );
}

/// The missing button has to be explained where the reader is looking, and
/// the explanation has to name somewhere the recipe can actually be run.
///
/// "goose Desktop" and not "your desktop", which is #161: the sentence is
/// about a PRODUCT, and the reader of the other shell is already at a
/// desktop. Asserted with the capital, because that is the whole
/// difference.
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

/// The unmodelled halves of a recipe still get stated, because "this
/// turns on two more tool servers" is something you want before pressing
/// Run — and they are exactly the fields the client crate keeps in
/// `extra`.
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

/// A recipe with nothing pinned draws no card at all, rather than a card
/// of em-dashes.
#[test]
fn a_recipe_that_pins_nothing_has_no_facts() {
    assert!(facts(&entry(&plain(), &Value::Null)).is_empty());
}

/// The Model row's note is the only place the provider is ever shown, so
/// a recipe that names one has to say so and a recipe that names none
/// must not invent one.
///
/// Getting this backwards is silent: both branches produce a sentence,
/// and the wrong one either drops the provider on a recipe that pinned
/// `openai/gpt-5` — leaving a bare model name that could belong to any
/// account — or prints `"None · pinned by the recipe"` where there is
/// nothing to name.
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

/// The facts card is where the missing Run button is explained, so the
/// Inputs row has to be *in* it.
///
/// `inputs_fact` composing the right sentence is worth nothing if `facts`
/// never asks for it: the reader would open a parameterised recipe, find
/// no Run button and no card, and have nothing on screen telling them to
/// go to the desktop. That is design rule 11 failed rather than followed,
/// and it fails with no error anywhere.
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

    // A recipe whose inputs all have defaults still gets the row — it is
    // a fact about the recipe — but not the sentence about goose Desktop.
    let runnable = entry(&with_parameters(&["optional"]), &Value::Null);
    let rows = facts(&runnable);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].value, "1 input");
}

/// The three empty-looking states are three different sentences, and
/// telling them apart is the only thing this function does.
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
    // Unsupported outranks offline: it is a fact about the server that
    // stays true whether or not the phone can reach it right now.
    assert_eq!(list_state(&remote, false), ListState::Unsupported);
}

/// A failure with nothing behind it is the one that has to stay on
/// screen, and it has to stay *below* the two facts that outrank it.
///
/// Without the `inline_error` arm the reader who hit a broken server gets the
/// same blank "No recipes yet" as the reader whose server has none — the
/// toast that carried the reason has already faded, so there would be
/// nothing left anywhere saying the list failed to load. And a phone that
/// went offline after that failure must go back to saying so: the stale
/// error names a request, and "this phone cannot reach the server" is the
/// thing to fix first.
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

/// A list you can still read is worth more than the reason the last
/// refresh failed, which `RemoteList` has already toasted.
#[test]
fn rows_outrank_every_way_of_being_empty() {
    let mut remote = RemoteList::new();
    remote.settle(vec![1_u8, 2]);
    remote.begin();
    assert_eq!(list_state(&remote, false), ListState::Rows);
}

fn row_names(schedule: Schedule, on: bool) -> Vec<String> {
    schedule_rows(schedule, on)
        .into_iter()
        .map(|row| row.name)
        .collect()
}

/// The sheet holds exactly the questions its repeat has answers for. A
/// weekday schedule has no day to pick and an hourly one has no hour, and
/// neither gets a row that could not change the result.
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

/// Every row is a control with more than one value, so none of them
/// degrades to a fact — and every value on screen is already UI copy, not
/// the number that will go on the wire.
#[test]
fn every_row_is_pickable_and_reads_as_words() {
    let schedule = Schedule {
        repeat: Repeat::Weekly,
        weekday: 5,
        hour: 18,
        minute: 30,
        ..Schedule::default()
    };
    let values: Vec<(String, String)> = schedule_rows(schedule, true)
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

/// A schedule is edited, not re-entered: a value the current repeat does
/// not use has to survive a trip through one that does, or picking
/// "Monthly" by mistake costs you the day you already chose.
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

/// Off is a value of the Repeat row rather than a control of its own, and
/// it is the only thing in the sheet that produces no cron at all.
#[test]
fn off_is_a_repeat_choice_and_nothing_else_changes_it() {
    let mut schedule = Schedule::default();
    let mut on = true;
    choose(&mut schedule, &mut on, "repeat", SCHEDULE_OFF);
    assert!(!on);
    // The rest of the schedule is untouched, so turning it back on shows
    // what was there rather than a default.
    choose(&mut schedule, &mut on, "minute", "20");
    assert!(!on, "a value row must not switch the schedule back on");
    choose(&mut schedule, &mut on, "repeat", "daily");
    assert!(on);
    assert_eq!(crate::cron::build(schedule), "0 20 9 * * *");
}

/// The sheet's promise is that no tap in it can produce a cron the reader
/// did not pick, and the two ways that could happen are a row name this
/// file has no arm for and a value that is not a number.
///
/// Both are the same class of bug and neither would report itself: a
/// mistyped row id in `schedule_rows`, or an id whose values stop being
/// integers, would leave the sheet visibly moving and the cron silently
/// stuck on whatever it already said. The recipe would then run at a time
/// nobody chose, which is a phone starting an agent unasked — the thing
/// this whole file is careful about.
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

    // Off is still reachable, and an unknown repeat id still means "not
    // off" — the row said something, it just was not a repeat this build
    // knows.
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
