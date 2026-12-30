use super::*;
use crate::cron::Schedule;

fn weekly_sheet() -> Element {
    rsx! {
        CronSheet {
            title: "Nightly green build".to_owned(),
            current: Some(Schedule {
                repeat: Repeat::Weekly,
                weekday: 5,
                day: 1,
                hour: 18,
                minute: 30,
            }),
            on_save: move |_| {},
            on_close: move |()| {},
        }
    }
}

fn unscheduled_sheet() -> Element {
    rsx! {
        CronSheet {
            title: "Morning standup".to_owned(),
            current: None,
            on_save: move |_| {},
            on_close: move |()| {},
        }
    }
}

#[test]
fn the_sheet_reads_as_words_and_says_what_they_add_up_to() {
    let html = render(weekly_sheet);
    for words in ["Every week", "Friday", "6 PM", ":30"] {
        assert!(
            html.contains(words),
            "the sheet is missing {words:?}, so one of its rows is showing \
             a cron field instead of a choice: {html}"
        );
    }
    assert!(
        html.contains("Runs every Friday at 6:30 PM"),
        "the Result row does not say what the choices mean, so the only \
         way to find out is to save and look: {html}"
    );
    assert!(
        html.contains("Nightly green build"),
        "the sheet does not name the recipe it is about to reschedule: {html}"
    );
}

#[test]
fn a_recipe_on_no_timer_is_asked_one_question_and_no_more() {
    let html = render(unscheduled_sheet);
    assert_eq!(
        html.matches(r#"<button class="setting-row">"#).count(),
        1,
        "the sheet asked more than the one question an unscheduled recipe \
         has an answer for: {html}"
    );
    assert!(
        html.contains("Never"),
        "the Repeat row does not read as Off, so nothing says the recipe \
         is on no timer: {html}"
    );
    assert!(
        html.contains("Not scheduled"),
        "the Result row invented a schedule for a recipe that has none: {html}"
    );
}

#[test]
fn the_sheet_can_be_left_by_both_of_its_exits() {
    let html = render(weekly_sheet);
    assert!(
        html.contains("modal-backdrop"),
        "the sheet has no backdrop to dismiss it with: {html}"
    );
    assert!(
        html.contains(r#"<button class="btn secondary">Cancel</button>"#),
        "the sheet has no Cancel: {html}"
    );
    assert!(
        html.contains(r#"<button class="btn primary">Save</button>"#),
        "Save is not the primary action of the sheet: {html}"
    );
}

#[test]
fn a_day_most_months_do_not_have_is_flagged_on_the_row_that_picks_it() {
    let html = render(late_monthly_sheet);
    assert!(
        html.contains("31st"),
        "the day-of-month row is not reading as a date: {html}"
    );
    assert!(
        html.contains("Months without this day are skipped, February most of all."),
        "a schedule that will miss seven months a year says nothing about \
         it: {html}"
    );
}

fn late_monthly_sheet() -> Element {
    rsx! {
        CronSheet {
            title: "Invoice sweep".to_owned(),
            current: Some(Schedule {
                repeat: Repeat::Monthly,
                weekday: 1,
                day: 31,
                hour: 9,
                minute: 0,
            }),
            on_save: move |_| {},
            on_close: move |()| {},
        }
    }
}

thread_local! {
    static SAVED: std::cell::RefCell<Vec<Option<String>>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
}

fn recording_weekly_sheet() -> Element {
    rsx! {
        CronSheet {
            title: "Nightly green build".to_owned(),
            current: Some(Schedule {
                repeat: Repeat::Weekly,
                weekday: 5,
                day: 1,
                hour: 18,
                minute: 30,
            }),
            on_save: move |cron: Option<String>| SAVED.with_borrow_mut(|log| log.push(cron)),
            on_close: move |()| CLOSED.with(|closed| closed.set(closed.get() + 1)),
        }
    }
}

fn job_sheet() -> Element {
    rsx! {
        CronSheet {
            title: "Nightly green build".to_owned(),
            current: Some(Schedule {
                repeat: Repeat::Daily,
                weekday: 1,
                day: 1,
                hour: 7,
                minute: 0,
            }),
            allow_never: false,
            on_save: move |_| {},
            on_close: move |()| {},
        }
    }
}

#[test]
fn drilling_into_a_row_shows_its_values_with_the_one_in_force_ticked() {
    let mut screen = Mounted::mount(|_| {}, unscheduled_sheet);
    screen.press("Never");
    let html = screen.html();

    assert!(
        html.contains("<h2>Repeat</h2>"),
        "the drilled list is not headed with the row it came from: {html}"
    );
    assert!(
        html.contains(icon("chevron-left")),
        "the drilled list has no way back to the sheet, so it is a dead \
         end with the recipe's schedule behind it: {html}"
    );
    for cadence in [
        "Never",
        "Every hour",
        "Every day",
        "Every weekday",
        "Every week",
        "Every month",
    ] {
        assert!(
            html.contains(cadence),
            "the Repeat list is missing {cadence:?}: {html}"
        );
    }
    assert!(
        html.contains(r#"<button class="choice selected"><span class="choice-name">Never</span>"#),
        "nothing in the list is marked as the current cadence: {html}"
    );
    assert_eq!(
        html.matches(icon("check")).count(),
        1,
        "a value list ticks exactly one value, and this one ticked a \
         different number of them: {html}"
    );
}

#[test]
fn choosing_a_repeat_changes_which_questions_the_sheet_asks() {
    let mut screen = Mounted::mount(|_| {}, unscheduled_sheet);
    screen.press("Never");
    screen.press("Every month");
    let html = screen.html();

    assert!(
        html.contains("Day of month") && html.contains("Hour") && html.contains("Minute"),
        "turning a schedule on did not bring out the questions it opens: {html}"
    );
    assert!(
        html.contains("Runs on the 1st of every month at 9:00 AM"),
        "the Result row did not follow the choice, so the sentence on \
         screen describes a schedule that is no longer selected: {html}"
    );
    assert!(
        !html.contains("Not scheduled"),
        "the sheet still says the recipe is on no timer after a cadence \
         was chosen: {html}"
    );
}

#[test]
fn the_sheet_saves_once_with_the_cron_the_choices_add_up_to() {
    SAVED.with_borrow_mut(Vec::clear);
    let mut screen = Mounted::mount(|_| {}, recording_weekly_sheet);

    screen.press("Friday");
    screen.press("Monday");
    assert!(
        SAVED.with_borrow(Vec::is_empty),
        "the sheet wrote to the server on a tap, so setting a schedule is \
         a round trip per choice and half-made ones reach goose"
    );
    assert!(
        screen.html().contains("Runs every Monday at 6:30 PM"),
        "the chosen day did not reach the draft: {}",
        screen.html()
    );

    screen.press_last();
    assert_eq!(
        SAVED.with_borrow(Clone::clone),
        vec![Some("0 30 18 * * 1".to_owned())],
        "Save handed back something other than the one cron the sheet was \
         showing — six fields, seconds pinned to zero, Monday as 1"
    );
}

#[test]
fn a_tap_outside_the_sheet_leaves_it_without_saving() {
    SAVED.with_borrow_mut(Vec::clear);
    CLOSED.with(|closed| closed.set(0));
    let mut screen = Mounted::mount(|_| {}, recording_weekly_sheet);

    screen.press_first();
    assert_eq!(
        CLOSED.with(Cell::get),
        1,
        "the backdrop is inert, so the sheet can only be left by one of \
         its own buttons"
    );
    assert!(
        SAVED.with_borrow(Vec::is_empty),
        "dismissing the sheet wrote a schedule to the server"
    );
}

#[test]
fn backing_out_of_a_value_list_changes_nothing() {
    let mut screen = Mounted::mount(|_| {}, unscheduled_sheet);
    screen.press("Never");
    screen.press_first();
    let html = screen.html();

    assert!(
        html.contains(r#"<button class="setting-row">"#),
        "the back chevron did not return to the sheet's questions: {html}"
    );
    assert!(
        html.contains("Not scheduled"),
        "coming back from the value list left the recipe on a schedule it \
         was never given: {html}"
    );
}

#[test]
fn a_jobs_cadence_sheet_does_not_offer_a_cadence_it_cannot_send() {
    let mut screen = Mounted::mount(|_| {}, job_sheet);
    screen.press("Every day");
    let html = screen.html();

    assert!(
        !html.contains("Never"),
        "the cadence list offered to remove a schedule the update call \
         has no way to remove: {html}"
    );
    assert!(
        html.contains("Every hour") && html.contains("Every month"),
        "the cadence list lost more than its Never: {html}"
    );
}
