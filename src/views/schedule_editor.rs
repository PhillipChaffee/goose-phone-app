//! Shared schedule controls for Recipes and Scheduler.

use dioxus::prelude::*;

use crate::cron::{self, Repeat, Schedule};
use crate::icons::Icon;
use crate::views::session_settings::{SettingChoice, SettingRow};

/// The Repeat row's value for a recipe that is not on a timer.
///
/// "Off" is a choice in the Repeat list rather than a switch of its own: a
/// separate toggle would be a second control for the same fact, and this way
/// the sheet has exactly one row that decides whether the others exist.
pub(crate) const SCHEDULE_OFF: &str = "off";

/// What a cron this app has no form for says about itself.
///
/// The sentence lives as ONE shared constant, rendered by the recipe's
/// Schedule row in `views/recipes.rs` and the job's Cadence row in
/// `views/scheduler.rs`. One sentence, because two copies of a sentence are
/// two sentences to correct, and the second one is the one that is missed.
///
/// The five-row schedule form cannot edit arbitrary cron expressions.
pub(crate) const CRON_SET_ELSEWHERE: &str =
    "Set on another client, in a form this app cannot edit — change it there.";

/// What a schedule promises about the machine you set it from.
///
/// The sentence is worded once, here, and rendered in two places — the
/// schedule sheet in `views/schedule_editor.rs` and the facts card in `scheduler.rs`
/// — because two copies of a sentence are two sentences to correct, and the
/// second one is the one that is missed.
///
pub(crate) fn runs_without_you() -> String {
    "goose runs this on the server, whether or not this phone is on.".to_owned()
}

/// The schedule sheet, as rows.
///
/// Which rows exist follows from the repeat: an hourly schedule has no hour
/// to pick, a weekly one has a day and a monthly one has a date. A row that
/// could not affect the result is not rendered disabled, it is not rendered
/// (design rule 11).
pub(crate) fn schedule_rows(schedule: Schedule, on: bool, allow_never: bool) -> Vec<SettingRow> {
    let mut repeats = Vec::new();
    if allow_never {
        repeats.push(SettingChoice::new(SCHEDULE_OFF, "Never"));
    }
    repeats.extend(
        Repeat::ALL
            .into_iter()
            .map(|repeat| SettingChoice::new(repeat.id(), repeat.label())),
    );
    let current = if on {
        schedule.repeat.id()
    } else {
        SCHEDULE_OFF
    };
    let mut rows = vec![SettingRow::select(
        "repeat",
        "Repeat",
        Some(current),
        repeats,
        None,
    )];
    if !on {
        return rows;
    }

    match schedule.repeat {
        Repeat::Weekly => rows.push(SettingRow::select(
            "weekday",
            "Day",
            Some(&schedule.weekday.to_string()),
            (0..7)
                .map(|day| SettingChoice::new(day.to_string(), cron::weekday_name(day)))
                .collect(),
            None,
        )),
        Repeat::Monthly => rows.push(SettingRow::select(
            "day",
            "Day of month",
            Some(&schedule.day.to_string()),
            (1..=31)
                .map(|day| SettingChoice::new(day.to_string(), cron::ordinal(day)))
                .collect(),
            // Stated only where it is true. cron skips a month that has no
            // such day rather than clamping to its last one, and a schedule
            // that quietly misses February is worth one line.
            (schedule.day > 28)
                .then(|| "Months without this day are skipped, February most of all.".to_owned()),
        )),
        Repeat::Hourly | Repeat::Daily | Repeat::Weekdays => {}
    }
    if schedule.repeat != Repeat::Hourly {
        rows.push(SettingRow::select(
            "hour",
            "Hour",
            Some(&schedule.hour.to_string()),
            (0..24)
                .map(|hour| SettingChoice::new(hour.to_string(), cron::hour_label(hour)))
                .collect(),
            None,
        ));
    }
    rows.push(SettingRow::select(
        "minute",
        "Minute",
        Some(&schedule.minute.to_string()),
        cron::MINUTES
            .into_iter()
            .map(|minute| SettingChoice::new(minute.to_string(), cron::minute_label(minute)))
            .collect(),
        None,
    ));
    rows
}

/// Fold one tap in the sheet into the draft schedule.
///
/// Every value it can be handed came out of [`schedule_rows`], so an
/// unreadable one is not a user error to report — it is impossible, and
/// ignoring it is how this stays a function with no failure mode. Values the
/// current repeat does not use are still written: picking Monday, switching
/// to Daily and switching back must land on Monday again.
pub(crate) fn choose(schedule: &mut Schedule, on: &mut bool, row: &str, value: &str) {
    match row {
        "repeat" => {
            *on = value != SCHEDULE_OFF;
            if let Some(repeat) = Repeat::from_id(value) {
                schedule.repeat = repeat;
            }
        }
        "weekday" => set(&mut schedule.weekday, value),
        "day" => set(&mut schedule.day, value),
        "hour" => set(&mut schedule.hour, value),
        "minute" => set(&mut schedule.minute, value),
        _ => {}
    }
}

fn set(field: &mut u8, value: &str) {
    if let Ok(parsed) = value.parse() {
        *field = parsed;
    }
}

/// A fact in the settings sheet's row grammar.
///
/// Spelled here rather than borrowed from `session_settings`, whose renderer
/// is private to the sheet it drives and whose control rows push a drill-in
/// signal rather than opening an overlay. Same classes, same two shapes, so
/// the card reads as the sheet does.
///
/// `pub(crate)` because the Scheduler's detail draws the same card: a job's
/// recipe, its last run and a cadence it cannot edit are facts in exactly this
/// grammar, and a second copy of eight lines of markup is a second thing to
/// keep in step with the stylesheet.
pub(crate) fn fact_row(row: &SettingRow) -> Element {
    rsx! {
        div { key: "{row.id}", class: "setting-row fact",
            span { class: "setting-main",
                span { class: "setting-name", "{row.name}" }
                span { class: "setting-value", "{row.value}" }
                if let Some(note) = row.note.as_ref() {
                    span { class: "setting-note", "{note}" }
                }
            }
        }
    }
}

/// A schedule, as choices.
///
/// The settings sheet's two-level grammar — a list of rows, each drilling
/// into a list of values — so this needs no overlay type of its own and
/// `domdump` files it under the same `-sheet` and `-choices` keys everything
/// else uses.
///
/// **There is no validation state anywhere in it**, because every combination
/// it can produce is a legal cron: the rows are the alphabet, `crate::cron`
/// spells the string, and nothing here can be typed. That is also why the
/// sheet keeps a draft and saves once — five taps to say "weekly, Monday,
/// 9:30" is one schedule, not five round trips.
///
/// Shared with the Scheduler's detail screen, which edits an existing job's
/// cadence through the same rows and the same `crate::cron` grammar. The only
/// difference is which method Save calls — and which questions get asked, for
/// which see [`schedule_rows`].
#[component]
pub(crate) fn CronSheet(
    title: String,
    /// The schedule as it stands, or `None` when the recipe has none.
    current: Option<Schedule>,
    /// Whether "Never" is one of the answers.
    ///
    /// It is here on a recipe, whose schedule can be removed with a null cron,
    /// and not on a scheduled job, where `schedules/update` takes a required
    /// cron and there is no null to send. A job with no cadence is not a job
    /// with a blank one; it is a deleted one, which is a different question
    /// with a confirm of its own. Offering the choice anyway would be a
    /// control with no method behind it — design rule 11.
    ///
    /// A prop rather than two sheets, because the difference is one entry in
    /// one list and everything else about the two is identical.
    #[props(default = true)]
    allow_never: bool,
    on_save: EventHandler<Option<String>>,
    on_close: EventHandler<()>,
) -> Element {
    let mut schedule = use_signal(|| current.unwrap_or_default());
    let mut on = use_signal(|| current.is_some());
    let mut open_row = use_signal(|| None::<String>);

    let rows = schedule_rows(schedule(), on(), allow_never);
    let drilled = open_row().and_then(|id| rows.iter().find(|row| row.id == id).cloned());

    let body = match drilled {
        Some(row) => rsx! {
            div { class: "sheet-head",
                button {
                    class: "icon-btn back",
                    title: "Back",
                    onclick: move |_| open_row.set(None),
                    Icon { name: "chevron-left" }
                }
                h2 { "{row.name}" }
            }
            div { class: "choice-list",
                for choice in row.choices.iter() {
                    button {
                        key: "{choice.value}",
                        class: if row.current.as_deref() == Some(choice.value.as_str()) {
                            "choice selected"
                        } else {
                            "choice"
                        },
                        onclick: {
                            let (id, value) = (row.id.clone(), choice.value.clone());
                            move |_| {
                                choose(
                                    &mut schedule.write(),
                                    &mut on.write(),
                                    &id,
                                    &value,
                                );
                                open_row.set(None);
                            }
                        },
                        span { class: "choice-name", "{choice.label}" }
                        if row.current.as_deref() == Some(choice.value.as_str()) {
                            Icon { name: "check" }
                        }
                    }
                }
            }
        },
        None => rsx! {
            h2 { "Schedule" }
            p { class: "modal-session", "{title}" }
            div { class: "setting-list",
                for row in rows.iter() {
                    {control_row(row, open_row)}
                }
                // The live sentence: what these choices mean, updated as they
                // are made, so nobody has to imagine the cron they add up to.
                {fact_row(&SettingRow::fact(
                    "summary",
                    "Result",
                    if on() { cron::describe(schedule()) } else { "Not scheduled".to_owned() },
                    runs_without_you(),
                ))}
            }
            div { class: "modal-actions",
                button {
                    class: "btn secondary",
                    onclick: move |_| on_close.call(()),
                    "Cancel"
                }
                button {
                    class: "btn primary",
                    onclick: move |_| {
                        on_save.call(on().then(|| cron::build(schedule())));
                    },
                    "Save"
                }
            }
        },
    };

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| on_close.call(()),
            div {
                class: "modal sheet",
                onclick: move |e: Event<MouseData>| e.stop_propagation(),
                {body}
            }
        }
    }
}

/// A control in the sheet's row grammar: name, current value, chevron.
fn control_row(row: &SettingRow, mut open_row: Signal<Option<String>>) -> Element {
    let id = row.id.clone();
    rsx! {
        button {
            key: "{row.id}",
            class: "setting-row",
            onclick: move |_| open_row.set(Some(id.clone())),
            span { class: "setting-main",
                span { class: "setting-name", "{row.name}" }
                span { class: "setting-value", "{row.value}" }
                if let Some(note) = row.note.as_ref() {
                    span { class: "setting-note", "{note}" }
                }
            }
            Icon { name: "chevron-right" }
        }
    }
}

#[cfg(test)]
mod tests;
