//! The composer's session-settings sheet — one chip, one sheet, one row
//! grammar, shared by both backends.
//!
//! The grammar is the whole design. A row is either
//!
//!   - a **control**: name, current value, chevron; tapping it pushes the
//!     list of values, or
//!   - a **fact**: name, value, and the reason it is a fact, with no chevron
//!     and no press state.
//!
//! There is a third shape, and it is deliberately rare: a row that opens
//! something of its own rather than a list of values ([`SettingRow::action`],
//! today the chat's title). It wears the control's clothes because it is one
//! — name, value, chevron, pressable — and the sheet does not know what it
//! opens, only that the caller asked to be told.
//!
//! Which one a setting gets is decided by whether choosing would change
//! anything — [`SettingRow::select`] downgrades itself to a fact when there
//! is one value or none. That is design rule 11 made mechanical: nothing
//! that cannot change ever renders as pressable, and nothing real ever
//! vanishes. It also covers the identical edge case both backends have —
//! goose ships `thinking_effort` as a lone `off` on a non-reasoning model,
//! and `OpenCode` returns no variants at all for the minimax/qwen/glm/kimi
//! families — so instead of the setting disappearing, the user is told why
//! it is not adjustable here. **Told by [`stuck_note`], which is the half
//! that was missing (#289):** the downgrade was mechanical and the sentence
//! was not, so "Thinking effort — Off" stood alone and read as a switch
//! somebody had thrown.
//!
//! The two tabs share the grammar, not the list. Each backend contributes
//! exactly what it can actually do, so a shorter list reads as "this backend
//! offers less", never as "the app forgot something". What they must not
//! differ in is presentation: both end up **Provider / Model / Thinking
//! effort / Context length**, in that order, with the notes written in one
//! voice — the two sheets used to be built by unrelated code and read like
//! two products.
//!
//! Mode is the exception, on both. It left the sheet for a chip of its own in
//! the composer row and [`ChoicePickerSheet`], because it is the setting you
//! change mid-conversation rather than the one you set and forget — and every
//! reference app puts it exactly there.

use dioxus::prelude::*;

use crate::icons::Icon;

/// One selectable value of a setting.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SettingChoice {
    pub value: String,
    pub label: String,
    /// One line under the label saying what picking this does. Both backends
    /// send one for their modes and for nothing else, which is why it is an
    /// option on the choice rather than a second kind of list.
    pub note: Option<String>,
    /// A leading icon from [`crate::icons`]. A mode is a way of working, and
    /// a column of glyphs is what lets you find the one you want without
    /// reading four descriptions.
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

    /// What this value does, in the backend's own words where it sends any.
    pub(crate) fn with_note(mut self, note: Option<String>) -> Self {
        self.note = note.filter(|n| !n.trim().is_empty());
        self
    }

    pub(crate) fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// Which icon a mode wears, from its id or its name.
///
/// Both backends name their modes themselves and neither sends an icon, so
/// this reads the name — goose ships `auto` / `approve` / `chat`, `OpenCode`
/// ships `build` / `plan` and whatever the repository adds. Matched on
/// substrings rather than on the exact word so a `plan-only` or a
/// `smart_approve` still lands somewhere sensible, and anything unrecognised
/// gets the bolt, which is the generic "a mode" mark rather than a claim
/// about what it does.
pub(crate) fn mode_icon(id: &str) -> &'static str {
    let id = id.to_ascii_lowercase();
    if id.contains("plan") {
        "list"
    } else if id.contains("chat") {
        "message"
    } else if id.contains("approve") || id.contains("ask") {
        "shield-check"
    } else if id.contains("build") || id.contains("edit") || id.contains("write") {
        "wrench"
    } else if id.contains("explore") || id.contains("search") || id.contains("research") {
        "search"
    } else {
        "bolt"
    }
}

/// One row of the sheet.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SettingRow {
    /// Identifies the row to the caller's change handler; for goose this is
    /// the ACP `configId`.
    pub id: String,
    pub name: String,
    /// The current value, already in UI copy.
    pub value: String,
    /// What the setting means, or why it cannot change. Shown under a fact.
    pub note: Option<String>,
    /// Empty means this row is a fact, not a control.
    pub choices: Vec<SettingChoice>,
    pub current: Option<String>,
    /// This row hands itself back to the caller instead of drilling into a
    /// value list. Kept separate from `choices` so that drilling in stays
    /// impossible for it: a sheet that pushed an empty choice list would be a
    /// dead end with a back button.
    pub action: bool,
}

impl SettingRow {
    /// A setting the user chooses between — unless there is nothing to
    /// choose, in which case it is a fact stating where it is stuck.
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

    /// A row that opens something of the caller's rather than a value list.
    ///
    /// It is here for the one thing about a session that is typed rather than
    /// chosen: its title. That belongs in this sheet and not only in the list,
    /// because the moment you notice goose named the chat wrong is while you
    /// are reading the chat.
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

    /// Something true about the session that no call can change.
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

    /// Pressable, and something happens. Both shapes that are: the one that
    /// pushes a value list, and the one that calls the caller back.
    const fn is_control(&self) -> bool {
        !self.choices.is_empty() || self.action
    }

    /// Pressable *and* it has values of its own to push.
    const fn drills(&self) -> bool {
        !self.choices.is_empty()
    }
}

/// UI copy for a choice whose backend gave it no label of its own.
///
/// goose sends `thinking_effort`'s values as their own names — `off`, `low`,
/// `xhigh` — and a backend enum set in a menu reads as debug output (design
/// rule 8). Only a name that is *identical* to its id is rewritten, so a
/// real label like `Claude Opus 5` is never mangled.
pub(crate) fn choice_label(name: &str, value: &str) -> String {
    if name.is_empty() {
        return humanize(value);
    }
    if name == value {
        return humanize(name);
    }
    name.to_owned()
}

/// The rows one goose config option offers, labelled the way this app labels.
///
/// ONE COPY, and it was three. `views::chat` wrote this expression twice — in
/// `goose_setting_rows` and in `mode_choices` — and the home composer's model
/// picker would have been a third; three places deciding what a value is CALLED
/// is three chances for the settings sheet, the mode chip and the home screen
/// to name the same model differently in one window. The mode's own icon stays
/// at its call site, because it is the one thing about a mode that is not true
/// of every option.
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

/// What the composer chip says about thinking effort, after the model name —
/// or `None` when there is nothing worth saying.
///
/// A default is not worth saying. The chip is for what is true and notable
/// about the next message, and every session has a default; spelling one out
/// as "Default" turns the one place effort is visible at a glance into a place
/// it is usually noise. Both backends have their own way of writing it down
/// and both are filtered here rather than at each call site: `OpenCode`
/// records the literal string `default` on a session whose turn asked for no
/// variant (see `SessionModel::effort`), while the app carries `None` for the
/// same state and goose sends no value at all until one is set.
///
/// The two long tiers are shortened, because the chip has nowhere to put
/// them. On the goose composer at 360pt the label is 120px and "Claude Sonnet
/// 5" wants 94 of it, so a six-letter tier standing beside it took the name
/// down to "Claude…" — the chip stopped answering the one question it exists
/// to answer, in order to answer the second one. `medium`, which goose
/// serves, and `minimal`, which `OpenCode` does, are the only tiers either
/// backend has that are long enough to do that, and neither short form is
/// ambiguous next to the `Max` already on the chip. The sheet the chip opens
/// spells every tier out in full, and `.chip-effort` caps anything a backend
/// sends that is not on either ladder.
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

/// What a downgraded [`SettingRow::select`] says once it is a fact, after
/// whatever the backend had already said about the setting.
///
/// **#289, and the row it is about is "Thinking effort — Off".** goose ships
/// `thinking_effort` as a lone `off` whenever the session's model cannot
/// reason, `select` correctly renders that flat, and flat is where the copy
/// ran out: with no chevron and no reason beside it, `Off` reads as a switch
/// somebody threw rather than as a tier this model never had.
/// `views/chat.rs`'s composer chip has answered that question since it was
/// written — it hides the effort when `ConfigOption::is_adjustable` is false,
/// so "Claude Sonnet 5 Off" cannot mislead — and the sheet, which is the
/// screen you open precisely to ask *why*, said nothing.
///
/// Here rather than at the call sites because the downgrade is here: design
/// rule 11's "a fact says why it is not adjustable" belongs to the moment a
/// control becomes a fact, and every backend that ever grows a one-value
/// option is covered by writing it once. It is also the sentence no caller
/// can supply, since the caller does not know how many choices survived.
///
/// APPENDED, NEVER SUBSTITUTED. What the backend sends is what the setting
/// DOES — goose's `thinking_effort` description is "Controls reasoning effort
/// for models that support extended thinking" — and what is missing is why
/// this session is stuck on one value. Those are two sentences, and dropping
/// the first to make room for the second would be answering a question by
/// deleting its context.
///
/// "Nothing else", not "only one value": the downgrade catches an EMPTY choice
/// list as well as a single one — a chat server that offered no model
/// catalogue at all reaches this — so a sentence that counted would be false
/// on half its call sites.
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

/// The sheet itself: the row list, and the value list a control pushes.
#[component]
pub(crate) fn SessionSettingsSheet(
    /// Named in the subtitle, so a list that is shorter on one tab reads as
    /// that backend offering less rather than the app losing something.
    backend: String,
    rows: Vec<SettingRow>,
    onchoose: EventHandler<(String, String)>,
    /// Told which [`SettingRow::action`] row was pressed. Optional because a
    /// sheet made only of settings has nothing to hand back, and the tab that
    /// has none should not have to pass an empty handler.
    #[props(default)]
    onaction: Option<EventHandler<String>>,
    onclose: EventHandler<()>,
) -> Element {
    let mut open_row = use_signal(|| None::<String>);
    // ONE QUERY FOR THE SHEET, NOT ONE PER ROW, and it is declared out here
    // because hooks are positional: the drill-down is a match arm, and a
    // `use_signal` inside it would run on some renders and not others.
    //
    // Cleared on the way OUT rather than on the way in, because the way out
    // is where it can be enforced: there are exactly two exits and both are
    // in this component, while the way in is `render_row`'s press handler,
    // which knows nothing about a query. The signal starts empty, so a row
    // opened after another row's search is opened against nothing.
    let mut query = use_signal(String::new);
    let drilled = open_row()
        .and_then(|id| rows.iter().find(|r| r.id == id).cloned())
        .filter(SettingRow::drills);

    let body = match drilled {
        Some(row) => {
            let id = row.id.clone();
            // `None`, because this emptiness cannot be reached from here:
            // `drilled` is filtered by `SettingRow::drills`, which is
            // `!choices.is_empty()`. Writing a sentence for it would be copy
            // no reader can ever see.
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

/// A list long enough that finding is faster than scrolling gets a filter.
/// Below this the field would be a control that does nothing (rule 11) and a
/// row of chrome above a five-item list.
const SEARCH_AT: usize = 8;

/// The choices whose label, value or note contains `needle`, case-folded.
///
/// A free fn so it can be tested without a renderer. The note is searched as
/// well as the name, which is what makes a repo findable by its owner.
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

/// A sheet that is one picker and nothing else — what the composer's mode
/// chip opens, and what each of the new-session screen's four pills opens.
///
/// Mode is the one setting with a chip of its own, because it is the one you
/// change mid-conversation: the rest of the sheet is what the session runs
/// on, and this is how it behaves while it runs. It is still the same list of
/// choices a settings row drills into — literally so, through
/// [`choice_list`] — so learning one teaches the other.
#[component]
pub(crate) fn ChoicePickerSheet(
    title: String,
    /// Named in the subtitle, exactly as the settings sheet names it.
    backend: String,
    /// Replaces the "{backend} · applies from your next message" line where
    /// that copy is not true. The new-session screen has no next message; it
    /// has a first one, and saying otherwise about a session that does not
    /// exist yet is the kind of borrowed sentence rule 8 is about.
    subtitle: Option<String>,
    /// One line about the LIST rather than about a choice in it — today, the
    /// free models a private repo is not being offered. Same sentence the
    /// settings sheet's Model row carries, from the same helper.
    note: Option<String>,
    choices: Vec<SettingChoice>,
    current: Option<String>,
    /// Stands in for the list when there is nothing in it yet.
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
                // `picker` as well as `sheet`, for the same reason the
                // overflow menu carries `menu`: the capture harness keys a
                // state off the DOM, and a choice list inside a sheet is
                // exactly what the settings sheet looks like once you have
                // drilled into a row. Without this they file as one state and
                // whichever was captured last wins.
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

/// The filtered list, whichever emptiness it landed in, and the field that
/// produced it.
///
/// SHARED BY BOTH SHEETS, AND THAT IS THE FIX RATHER THAN A TIDY-UP. The same
/// values are reachable two ways — the composer's Model chip opens
/// [`ChoicePickerSheet`], and Session settings → Model drills into a row —
/// and until #195 only the first of the two could be searched. Against a
/// provider with a real catalogue that is not a missing convenience: the
/// owner reported that the model could not be changed at all, because the
/// list ran past the bottom of an 1150pt window and there was no field to
/// type into. One helper is what stops the two answering "is this list long
/// enough to need finding" differently again.
///
/// `empty` is what to say when the SERVER offered nothing, and `None` means
/// this call site cannot reach that state — the settings sheet only ever
/// drills into a row `SettingRow::drills` accepted, which is exactly a row
/// with choices. Copy for a screen no reader can open is copy nobody can
/// check.
fn searchable_choices<F: FnMut(String) + Clone + 'static>(
    choices: &[SettingChoice],
    current: Option<&str>,
    mut query: Signal<String>,
    empty: Option<String>,
    onpick: F,
) -> Element {
    let needle = query();
    let shown = matching(choices, &needle);
    // The field is decided by the WHOLE list, not by what survived the
    // filter: a search that narrows forty models to one must not then take
    // away the field that narrowed them.
    let searchable = choices.len() > SEARCH_AT;
    let list = choice_list(&shown, current, onpick);
    rsx! {
        if shown.is_empty() {
            // Two different emptinesses, and conflating them is how a search
            // that matched nothing came out reading like a server that
            // offered nothing.
            p { class: "empty",
                if let Some(empty) = empty.filter(|_| choices.is_empty()) {
                    "{empty}"
                } else {
                    "Nothing matches “{needle}”."
                }
            }
        }
        {list}
        // At the bottom, where a thumb is and where it stays put as the list
        // moves under it — which is where the reference puts it, and what
        // costs the sheet its single scrollbox (see
        // .modal.sheet:has(.sheet-search) in shared.css).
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

/// The list of values a setting can take: name, what it does, and a check on
/// the one in force. Shared by the settings sheet's drill-down and the mode
/// picker so the two cannot drift apart.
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
                    // Wrapped rather than a bare Icon: the check beside it is
                    // painted with the success colour by a direct-child rule,
                    // and a leading mark is not a statement about state.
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

/// One row, in whichever of the three shapes it earned.
fn render_row(
    row: &SettingRow,
    mut open_row: Signal<Option<String>>,
    onaction: Option<EventHandler<String>>,
) -> Element {
    let key = row.id.clone();
    let name = row.name.clone();
    let value = row.value.clone();
    let note = row.note.clone();
    // The note renders in BOTH shapes. It used to hang off the fact branch
    // only, which silently dropped every note attached to something you can
    // actually change — including the one warning that free models are being
    // withheld from a private repo, which exists precisely for a row that is
    // still pickable.
    let handler = onaction.filter(|_| row.action);
    // A control needs somewhere for the press to go: a value list to push, or
    // a caller waiting to be told which row it was. An action row on a sheet
    // that passed no handler is a chevron that does nothing, so it renders as
    // the fact it has effectively become.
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
