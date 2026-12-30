use dioxus::prelude::*;

use crate::cron::{self, Repeat, Schedule};
use crate::icons::Icon;
use crate::views::session_settings::{SettingChoice, SettingRow};

pub(crate) const SCHEDULE_OFF: &str = "off";

pub(crate) const CRON_SET_ELSEWHERE: &str =
    "Set on another client, in a form this app cannot edit — change it there.";

pub(crate) fn runs_without_you() -> String {
    "goose runs this on the server, whether or not this phone is on.".to_owned()
}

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

#[component]
pub(crate) fn CronSheet(
    title: String,
    current: Option<Schedule>,
    #[props(default = true)] allow_never: bool,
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
