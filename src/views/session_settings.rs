use dioxus::prelude::*;

use crate::icons::Icon;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SettingChoice {
    pub value: String,
    pub label: String,
    pub note: Option<String>,
    pub icon: Option<String>,
}

impl SettingChoice {
    pub(crate) fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            note: None,
            icon: None,
        }
    }

    pub(crate) fn with_note(mut self, note: Option<String>) -> Self {
        self.note = note.filter(|n| !n.trim().is_empty());
        self
    }

    pub(crate) fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

pub(crate) fn mode_icon(id: &str) -> &'static str {
    const RULES: &[(&[&str], &str)] = &[
        (&["plan"], "list"),
        (&["chat"], "message"),
        (&["approve", "ask"], "shield-check"),
        (&["build", "edit", "write"], "wrench"),
        (&["explore", "search", "research"], "search"),
    ];
    let id = id.to_ascii_lowercase();
    RULES
        .iter()
        .find(|(terms, _)| terms.iter().any(|term| id.contains(term)))
        .map_or("bolt", |(_, icon)| *icon)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SettingRow {
    pub id: String,
    pub name: String,
    pub value: String,
    pub note: Option<String>,
    pub choices: Vec<SettingChoice>,
    pub current: Option<String>,
    pub action: bool,
}

impl SettingRow {
    pub(crate) fn select(
        id: impl Into<String>,
        name: impl Into<String>,
        current: Option<&str>,
        choices: Vec<SettingChoice>,
        note: Option<String>,
    ) -> Self {
        let value = current
            .and_then(|c| choices.iter().find(|ch| ch.value == c))
            .map_or_else(
                || {
                    let raw = current.unwrap_or_default();
                    if raw.is_empty() {
                        "—".to_owned()
                    } else {
                        humanize(raw)
                    }
                },
                |ch| ch.label.clone(),
            );
        let adjustable = choices.len() > 1;
        Self {
            id: id.into(),
            name: name.into(),
            value,
            note: if adjustable {
                note
            } else {
                Some(stuck_note(note))
            },
            choices: if adjustable { choices } else { Vec::new() },
            current: current.map(str::to_owned),
            action: false,
        }
    }

    pub(crate) fn action(
        id: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            value: value.into(),
            note: None,
            choices: Vec::new(),
            current: None,
            action: true,
        }
    }

    pub(crate) fn fact(
        id: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
        note: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            value: value.into(),
            note: Some(note.into()),
            choices: Vec::new(),
            current: None,
            action: false,
        }
    }

    const fn is_control(&self) -> bool {
        !self.choices.is_empty() || self.action
    }

    const fn drills(&self) -> bool {
        !self.choices.is_empty()
    }
}

pub(crate) fn choice_label(name: &str, value: &str) -> String {
    if name.is_empty() {
        return humanize(value);
    }
    if name == value {
        return humanize(name);
    }
    name.to_owned()
}

pub(crate) fn option_choices(option: &goose_acp_client::ConfigOption) -> Vec<SettingChoice> {
    option
        .options
        .iter()
        .map(|c| {
            SettingChoice::new(&c.value, choice_label(&c.name, &c.value))
                .with_note(c.description.clone())
        })
        .collect()
}

pub(crate) fn chip_effort(current: Option<&str>) -> Option<String> {
    let raw = current
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "default")?;
    Some(match raw.to_ascii_lowercase().as_str() {
        "minimal" => "Min".to_owned(),
        "medium" => "Med".to_owned(),
        _ => choice_label(raw, raw),
    })
}

fn stuck_note(existing: Option<String>) -> String {
    const STUCK: &str = "Nothing else is on offer, so this is where the setting stands rather \
         than a choice that was made.";
    match existing.filter(|note| !note.trim().is_empty()) {
        Some(note) => format!("{} {STUCK}", note.trim_end()),
        None => STUCK.to_owned(),
    }
}

fn humanize(raw: &str) -> String {
    let mut words = raw.replace('_', " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

#[component]
pub(crate) fn SessionSettingsSheet(
    backend: String,
    rows: Vec<SettingRow>,
    onchoose: EventHandler<(String, String)>,
    #[props(default)] onaction: Option<EventHandler<String>>,
    onclose: EventHandler<()>,
) -> Element {
    let mut open_row = use_signal(|| None::<String>);
    let mut query = use_signal(String::new);
    let drilled = open_row()
        .and_then(|id| rows.iter().find(|r| r.id == id).cloned())
        .filter(SettingRow::drills);

    let body = match drilled {
        Some(row) => {
            let id = row.id.clone();
            let list = searchable_choices(
                &row.choices,
                row.current.as_deref(),
                query,
                None,
                move |value| {
                    query.set(String::new());
                    onchoose.call((id.clone(), value));
                    open_row.set(None);
                },
            );
            rsx! {
                div { class: "sheet-head",
                    button {
                        class: "icon-btn back",
                        title: "Back",
                        onclick: move |_| {
                            query.set(String::new());
                            open_row.set(None);
                        },
                        Icon { name: "chevron-left" }
                    }
                    h2 { "{row.name}" }
                }
                {list}
            }
        }
        None => rsx! {
            h2 { "Session settings" }
            p { class: "modal-session", "{backend} · applies from your next message" }
            if rows.is_empty() {
                p { class: "empty", "This session has no settings to show yet." }
            }
            div { class: "setting-list",
                for row in rows.iter() {
                    {render_row(row, open_row, onaction)}
                }
            }
        },
    };

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| onclose.call(()),
            div {
                class: "modal sheet",
                "data-session-settings": "true",
                onclick: move |e: Event<MouseData>| e.stop_propagation(),
                {body}
            }
        }
    }
}

const SEARCH_AT: usize = 8;

fn matching(choices: &[SettingChoice], needle: &str) -> Vec<SettingChoice> {
    if needle.is_empty() {
        return choices.to_vec();
    }
    let needle = needle.to_ascii_lowercase();
    let hit = |s: &str| s.to_ascii_lowercase().contains(&needle);
    choices
        .iter()
        .filter(|c| hit(&c.label) || hit(&c.value) || c.note.as_deref().is_some_and(hit))
        .cloned()
        .collect()
}

#[component]
pub(crate) fn ChoicePickerSheet(
    title: String,
    backend: String,
    subtitle: Option<String>,
    note: Option<String>,
    choices: Vec<SettingChoice>,
    current: Option<String>,
    empty: String,
    onretry: Option<EventHandler<()>>,
    onchoose: EventHandler<String>,
    onclose: EventHandler<()>,
) -> Element {
    let query = use_signal(String::new);
    let subtitle =
        subtitle.unwrap_or_else(|| format!("{backend} · applies from your next message"));
    let list = searchable_choices(
        &choices,
        current.as_deref(),
        query,
        Some(empty),
        move |value| {
            onchoose.call(value);
        },
    );
    rsx! {
        div { class: "modal-backdrop", onclick: move |_| onclose.call(()),
            div {
                class: "modal sheet picker",
                onclick: move |e: Event<MouseData>| e.stop_propagation(),
                h2 { "{title}" }
                p { class: "modal-session", "{subtitle}" }
                if let Some(note) = note {
                    p { class: "hint", "{note}" }
                }
                if choices.is_empty() {
                    if let Some(retry) = onretry {
                        button { class: "btn", onclick: move |_| retry.call(()), "Retry" }
                    }
                }
                {list}
            }
        }
    }
}

fn searchable_choices<F: FnMut(String) + Clone + 'static>(
    choices: &[SettingChoice],
    current: Option<&str>,
    mut query: Signal<String>,
    empty: Option<String>,
    onpick: F,
) -> Element {
    let needle = query();
    let shown = matching(choices, &needle);
    let searchable = choices.len() > SEARCH_AT;
    let list = choice_list(&shown, current, onpick);
    rsx! {
        if shown.is_empty() {
            p { class: "empty",
                if let Some(empty) = empty.filter(|_| choices.is_empty()) {
                    "{empty}"
                } else {
                    "Nothing matches “{needle}”."
                }
            }
        }
        {list}
        if searchable {
            div { class: "sheet-search",
                Icon { name: "search" }
                input {
                    class: "field",
                    r#type: "text",
                    placeholder: "Search",
                    autocapitalize: "off",
                    autocomplete: "off",
                    spellcheck: "false",
                    value: "{needle}",
                    oninput: move |e| query.set(e.value()),
                }
            }
        }
    }
}

fn choice_list<F: FnMut(String) + Clone + 'static>(
    choices: &[SettingChoice],
    current: Option<&str>,
    onpick: F,
) -> Element {
    let rows = choices.iter().map(|choice| {
        let selected = current == Some(choice.value.as_str());
        let (label, note, icon) = (
            choice.label.clone(),
            choice.note.clone(),
            choice.icon.clone(),
        );
        let value = choice.value.clone();
        let mut onpick = onpick.clone();
        rsx! {
            button {
                key: "{value}",
                class: if selected { "choice selected" } else { "choice" },
                onclick: move |_| onpick(value.clone()),
                if let Some(icon) = icon {
                    span { class: "choice-lead", Icon { name: "{icon}" } }
                }
                span { class: "choice-main",
                    span { class: "choice-name", "{label}" }
                    if let Some(note) = note {
                        span { class: "choice-note", "{note}" }
                    }
                }
                if selected {
                    Icon { name: "check" }
                }
            }
        }
    });
    rsx! {
        div { class: "choice-list", {rows} }
    }
}

fn render_row(
    row: &SettingRow,
    mut open_row: Signal<Option<String>>,
    onaction: Option<EventHandler<String>>,
) -> Element {
    let key = row.id.clone();
    let name = row.name.clone();
    let value = row.value.clone();
    let note = row.note.clone();
    let handler = onaction.filter(|_| row.action);
    if row.is_control() && (row.drills() || handler.is_some()) {
        let id = row.id.clone();
        return rsx! {
            button {
                key: "{key}",
                class: "setting-row",
                onclick: move |_| match handler {
                    Some(onaction) => onaction.call(id.clone()),
                    None => open_row.set(Some(id.clone())),
                },
                span { class: "setting-main",
                    span { class: "setting-name", "{name}" }
                    span { class: "setting-value", "{value}" }
                    if let Some(note) = note {
                        span { class: "setting-note", "{note}" }
                    }
                }
                Icon { name: "chevron-right" }
            }
        };
    }
    rsx! {
        div { key: "{key}", class: "setting-row fact",
            span { class: "setting-main",
                span { class: "setting-name", "{name}" }
                span { class: "setting-value", "{value}" }
                if let Some(note) = note {
                    span { class: "setting-note", "{note}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
