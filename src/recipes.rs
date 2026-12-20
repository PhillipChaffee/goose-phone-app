//! Recipes: the saved prompts on the goose server, and what a phone does with
//! one.
//!
//! State and the calls that change it. The rendering is
//! `src/views/recipes.rs`, the split `code.rs`/`views/code.rs` established:
//! everything here is testable without a Dioxus runtime, and nothing here
//! writes markup.
//!
//! The screen this feature exists for is two taps — open a recipe, press Run —
//! and the two rules that shape it are both about not firing an agent by
//! accident:
//!
//!   - **A tap on a row opens the recipe, it does not run it.** Running one
//!     starts an agent on the user's own machine with the user's own tools;
//!     a thumb brushing a list while scrolling must not be able to do that.
//!   - **A recipe that would stop and ask for values offers no Run at all**
//!     (design rule 11). The parameter callback is an agent→client *request*
//!     that blocks `session/new` until it is answered, and this client answers
//!     `-32601` to every agent request except permissions — so opting in
//!     without implementing the form would hang every parameterised launch
//!     instead of failing it. The recipe still opens, and its detail says why
//!     there is no button.

use dioxus::prelude::*;
use goose_acp_client::RecipeListEntry;
use serde_json::{json, Value};

use crate::cron::{self, Repeat, Schedule};
use crate::shell::{this_device, Shell};
use crate::state::{load_remote, show_toast, start_chat_with_metadata, AppCtx, RemoteList, Tab};
use crate::views::session_settings::{SettingChoice, SettingRow};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    List,
    Detail,
}

/// What goose's own security scan made of the open recipe.
///
/// [`ScanState::Unknown`] is a verdict this build could not get — an older
/// server, a scheduler-less one, a call that failed — and it deliberately
/// reads the same as clean. The scan is goose warning you about a recipe that
/// arrived from elsewhere, not a gate goose itself enforces: it runs a flagged
/// recipe from any client. A phone that refused to run anything it could not
/// scan would simply be broken against every server that lacks the method.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ScanState {
    Pending,
    Clean,
    Warned,
    Unknown,
}

/// Everything the two recipe screens read.
#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub screen: Signal<Screen>,
    pub list: Signal<RemoteList<RecipeListEntry>>,
    /// The recipe the detail screen is showing. A clone of the row rather
    /// than an id into the list: the list is refetched on every return to it,
    /// and an id would leave the open screen holding a row that moved.
    pub open: Signal<Option<RecipeListEntry>>,
    pub scan: Signal<ScanState>,
    /// This server answered a schedule call with "not enabled".
    ///
    /// Remembered so the Schedule row can stop being a control the second
    /// time: rule 11 does not let the app keep offering something it has been
    /// told does nothing. It cannot be known before the first call — goose
    /// only says so when asked — so the first refusal is what teaches it.
    pub scheduling_unsupported: Signal<bool>,
}

/// Build the recipes state. A hook, so it can only be called where every
/// other `use_signal` in `AppCtx` is.
pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        screen: use_signal(|| Screen::List),
        list: use_signal(RemoteList::new),
        open: use_signal(|| None),
        scan: use_signal(|| ScanState::Unknown),
        scheduling_unsupported: use_signal(|| false),
    }
}

// ------------------------------------------------------------------ actions

/// Fetch the list, unless there is no connection to fetch it over.
///
/// The early return leaves whatever was last loaded on screen: a list you can
/// still read beats an empty one, and the bar's dot already says the phone is
/// offline.
pub(crate) async fn load(ctx: &AppCtx) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    load_remote(
        ctx,
        ctx.recipes.list,
        async move { client.recipes_list().await },
        std::convert::identity,
    )
    .await;
}

/// Load the list from a place that cannot await — a mount, a pull, a tap.
pub(crate) fn refresh(ctx: &AppCtx) {
    let ctx = *ctx;
    crate::state::spawn_goose(&ctx, async move { load(&ctx).await });
}

/// Open a recipe's detail screen and ask goose what it makes of it.
///
/// One RPC per open. The verdict is per *recipe body*, so it cannot be
/// cached against anything the list knows — a recipe edited on the desktop
/// keeps its id.
pub(crate) fn open(ctx: &AppCtx, entry: RecipeListEntry) {
    let (mut screen, mut open, mut scan) = (ctx.recipes.screen, ctx.recipes.open, ctx.recipes.scan);
    let recipe = entry.recipe.clone();
    let id = entry.id.clone();
    open.set(Some(entry));
    scan.set(ScanState::Pending);
    screen.set(Screen::Detail);

    let ctx = *ctx;
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            scan.set(ScanState::Unknown);
            return;
        };
        let verdict = client.recipes_scan(&recipe).await;
        // The reader may have gone back and opened another recipe while this
        // was in flight; a late verdict must not land on a different one.
        if ctx.recipes.open.peek().as_ref().map(|e| e.id.as_str()) != Some(id.as_str()) {
            return;
        }
        scan.set(match verdict {
            Ok(true) => ScanState::Warned,
            Ok(false) => ScanState::Clean,
            Err(_) => ScanState::Unknown,
        });
    });
}

/// Back to the list.
pub(crate) fn close(ctx: &AppCtx) {
    let (mut screen, mut open) = (ctx.recipes.screen, ctx.recipes.open);
    screen.set(Screen::List);
    open.set(None);
}

/// Delete a recipe, and drop its row on success.
///
/// The row goes locally rather than by refetching: goose has already unlinked
/// the file, and a list call to learn what the app just did is a second round
/// trip to confirm the first.
pub(crate) fn delete(ctx: &AppCtx, id: &str) {
    let (ctx, id) = (*ctx, id.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        match client.recipes_delete(&id).await {
            Ok(()) => {
                let mut list = ctx.recipes.list;
                list.write().items.retain(|entry| entry.id != id);
            }
            Err(e) => show_toast(&ctx, format!("Delete failed: {e}")),
        }
    });
}

/// Put the open recipe on a cron, or take it off one.
///
/// `cron` is already built by `crate::cron`, so there is nothing here to
/// validate — that is the point of the sheet producing choices instead of
/// text.
pub(crate) fn set_schedule(ctx: &AppCtx, id: &str, cron: Option<String>) {
    let (ctx, id) = (*ctx, id.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        match client.recipes_schedule(&id, cron.as_deref()).await {
            Ok(()) => {
                apply_schedule(&ctx, &id, cron.as_deref());
                show_toast(
                    &ctx,
                    cron.as_deref()
                        .map_or_else(|| "Schedule removed".to_owned(), cron::summary),
                );
            }
            Err(e) => {
                if e.is_unsupported() {
                    let mut off = ctx.recipes.scheduling_unsupported;
                    off.set(true);
                }
                show_toast(&ctx, format!("Schedule not saved: {e}"));
            }
        }
    });
}

/// Write an accepted schedule into both copies of the row.
///
/// The open recipe and its row in the list are separate clones, and the
/// server pushes nothing when a schedule changes, so a screen that updated
/// only one of them would show the new schedule until the reader went back.
fn apply_schedule(ctx: &AppCtx, id: &str, cron: Option<&str>) {
    let (mut list, mut open) = (ctx.recipes.list, ctx.recipes.open);
    for entry in &mut list.write().items {
        if entry.id == id {
            entry.schedule_cron = cron.map(str::to_owned);
        }
    }
    let mut guard = open.write();
    if let Some(entry) = guard.as_mut() {
        if entry.id == id {
            entry.schedule_cron = cron.map(str::to_owned);
        }
    }
}

/// Start a chat that is this recipe's, and put its prompt in the composer.
///
/// `_meta.recipeId` is the whole mechanism: goose loads the recipe, extends
/// the session's system prompt with its instructions and applies its response
/// schema. What it does *not* do is send the first message — the recipe's
/// `prompt` is the client's to send, which is why it lands in the draft.
///
/// **Pre-filled, never auto-sent.** The prompt arrives exactly as the recipe
/// stores it, template markers and all, and the reader gets to read it before
/// an agent acts on it. Auto-sending would make the second tap of a two-tap
/// flow the point of no return.
pub(crate) fn start_chat_from_recipe(ctx: &AppCtx, entry: &RecipeListEntry) {
    start_chat_with_metadata(
        ctx,
        entry.recipe.prompt.clone().unwrap_or_default(),
        run_meta(&entry.id),
    );
    let mut tab = ctx.tab;
    tab.set(Tab::Home);
}

/// The `_meta` that turns a plain `session/new` into this recipe's session.
///
/// A free function over plain data, like the client crate's `*_params`
/// builders and for the same reason: goose reads `recipeId` out of `_meta` in
/// `resolve_recipe_from_meta` and ignores every key it does not know, so
/// `recipe_id` here would open a perfectly ordinary chat with no recipe behind
/// it — no error, on either side. A unit test is the only place that spelling
/// can be caught without a server.
fn run_meta(id: &str) -> Value {
    json!({ "recipeId": id })
}

// -------------------------------------------------------------- the screens
//
// Everything below is a decision about what a screen shows, taken over plain
// data so it can be tested without mounting anything.

/// What the list has to say for itself.
///
/// One value rather than a pile of `if`s in the view, because the states are
/// exclusive and the interesting ones are the empty-looking ones: "no recipes
/// here", "this server has no recipes at all" and "this phone cannot see the
/// server" are three different sentences that all draw an empty screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListState {
    /// `-32601`: not a failure, so no Retry and no red.
    Unsupported,
    Offline,
    Failed(String),
    Loading,
    Empty,
    Rows,
}

pub(crate) fn list_state<T>(remote: &RemoteList<T>, connected: bool) -> ListState {
    if remote.unsupported() {
        return ListState::Unsupported;
    }
    // Rows first: a list loaded before the connection dropped is still worth
    // reading, and the bar's dot already says the phone is offline.
    if !remote.items.is_empty() {
        return ListState::Rows;
    }
    if !connected {
        return ListState::Offline;
    }
    if let Some(error) = &remote.inline_error {
        return ListState::Failed(error.clone());
    }
    if remote.loading() {
        return ListState::Loading;
    }
    ListState::Empty
}

/// The second line of a list row: what is true about this recipe, in words.
///
/// Both halves are optional and neither is invented. An unscheduled recipe
/// has no state, so it gets no dot — design rule 8 puts a dot on a *state*,
/// and "not on a timer" is the absence of one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct RowMeta {
    /// Present only when the recipe is on a cron. This is what the row's dot
    /// hangs off.
    pub schedule: Option<String>,
    pub inputs: Option<String>,
}

pub(crate) fn row_meta(entry: &RecipeListEntry) -> RowMeta {
    RowMeta {
        schedule: entry
            .is_scheduled()
            .then(|| crate::cron::summary(entry.schedule_cron.as_deref().unwrap_or_default())),
        inputs: (entry.input_count() > 0).then(|| counted(entry.input_count(), "input")),
    }
}

/// Whether the detail screen offers to run this, and how hard it makes you
/// press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunOffer {
    Run,
    /// Behind a confirm: goose's scan found something hidden in the recipe.
    Confirm,
    /// No button at all. The recipe would stop and ask for values, which this
    /// client cannot answer.
    Blocked,
}

pub(crate) const fn run_offer(needs_input: bool, scan: ScanState) -> RunOffer {
    if needs_input {
        return RunOffer::Blocked;
    }
    match scan {
        ScanState::Warned => RunOffer::Confirm,
        // Pending included: the verdict is advice, and a button that is not
        // there yet reads as a button that will not come.
        _ => RunOffer::Run,
    }
}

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
/// "this app" and not a shell branch, because the sentence is not about
/// hardware. What cannot express a `0 3 */2 * *` is this client's five-row
/// form (`crate::cron`), which is the same five rows in a 1440pt window as on a
/// phone.
pub(crate) const CRON_SET_ELSEWHERE: &str =
    "Set on another client, in a form this app cannot edit — change it there.";

/// What a schedule promises about the machine you set it from.
///
/// The sentence is worded once, here, and rendered in two places — the
/// schedule sheet in `views/recipes.rs` and the facts card in `scheduler.rs`
/// — because two copies of a sentence are two sentences to correct, and the
/// second one is the one that is missed.
///
/// It takes the shell rather than dropping the noun, because the sentence IS
/// about hardware: the whole point of a server-side timer is that your own
/// machine does not have to be awake for it.
///
/// Takes the shell rather than reading `Shell::CURRENT`, for
/// [`crate::shell::this_device`]'s reason: `cargo test` runs on a host, where
/// `CURRENT` is always `Shell::Desktop`, so an ambient read would leave the
/// phone's arm asserted by nothing.
pub(crate) fn runs_without_you(shell: Shell) -> String {
    format!(
        "goose runs this on the server, whether or not {} is on.",
        this_device(shell)
    )
}

/// The schedule sheet, as rows.
///
/// Which rows exist follows from the repeat: an hourly schedule has no hour
/// to pick, a weekly one has a day and a monthly one has a date. A row that
/// could not affect the result is not rendered disabled, it is not rendered
/// (design rule 11).
pub(crate) fn schedule_rows(schedule: Schedule, on: bool) -> Vec<SettingRow> {
    let mut repeats = vec![SettingChoice::new(SCHEDULE_OFF, "Never")];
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

/// The facts card: what is true about this recipe that no control here can
/// change.
///
/// A row per thing worth stating and nothing per thing that is absent — a
/// recipe that pins no model has no Model row, rather than a Model row
/// reading "—". Every one of these is read-only on a phone, so every one of
/// them is a fact rather than a disabled control (rule 11).
pub(crate) fn facts(entry: &RecipeListEntry) -> Vec<SettingRow> {
    let mut rows = Vec::new();
    let settings = entry.recipe.settings.as_ref();

    if let Some(model) = settings.and_then(|s| s.goose_model.as_deref()) {
        rows.push(SettingRow::fact(
            "model",
            "Model",
            model,
            settings
                .and_then(|s| s.goose_provider.as_deref())
                .map_or_else(
                    || "The recipe pins this for its own runs.".to_owned(),
                    |provider| format!("{provider} · pinned by the recipe, not by the session."),
                ),
        ));
    }
    if let Some(turns) = settings.and_then(|s| s.max_turns) {
        rows.push(SettingRow::fact(
            "max_turns",
            "Max turns",
            turns.to_string(),
            "The run stops itself after this many agent turns.",
        ));
    }
    // `extensions` and `sub_recipes` are the fields the client crate leaves in
    // `extra` on purpose: nothing on a 402px screen draws a stdio command
    // line, but "this turns on two more tool servers" is exactly the kind of
    // thing you want to know before pressing Run.
    if let Some(count) = listed(entry, "extensions") {
        rows.push(SettingRow::fact(
            "extensions",
            "Extensions",
            counted(count, "extension"),
            "Tool servers the recipe switches on for its run.",
        ));
    }
    if let Some(count) = listed(entry, "sub_recipes") {
        rows.push(SettingRow::fact(
            "sub_recipes",
            "Sub-recipes",
            counted(count, "sub-recipe"),
            "Recipes this one runs as part of itself.",
        ));
    }
    if let Some((value, note)) = inputs_fact(entry.input_count(), entry.needs_input()) {
        rows.push(SettingRow::fact("inputs", "Inputs", value, note));
    }
    rows
}

/// The Inputs row: how many values the recipe takes, and what that means
/// here.
///
/// The two cases are the whole reason `input_count` and `needs_input` are
/// separate questions. Values with defaults are a fact about the recipe;
/// values it would stop and ask for are the reason the Run button is missing,
/// and a missing button with no explanation is design rule 11 failed rather
/// than followed.
///
/// The sentence says "this app" and names goose Desktop. What has no
/// parameter form is this client — the same client in a 1440pt window.
/// "your desktop" was worse than wrong: it means the goose
/// Desktop APPLICATION, and a reader in a macOS window is at a desktop already
/// and has just been told to go to it. Naming the product is right on both
/// shells and needs no branch.
pub(crate) fn inputs_fact(count: usize, needs_input: bool) -> Option<(String, String)> {
    if count == 0 {
        return None;
    }
    let value = counted(count, "input");
    Some(if needs_input {
        (
            format!("{value} · asked for at launch"),
            "Answering these is not supported in this app yet, so this recipe \
             has to be started from goose Desktop."
                .to_owned(),
        )
    } else {
        (
            value,
            "All optional — goose fills them from the recipe's own defaults.".to_owned(),
        )
    })
}

/// How long a list under one of `Recipe`'s unmodelled keys is, or `None` when
/// it is absent or empty.
fn listed(entry: &RecipeListEntry, key: &str) -> Option<usize> {
    let count = entry.recipe.extra.get(key).and_then(Value::as_array)?.len();
    (count > 0).then_some(count)
}

/// "1 input", "3 inputs". Every plural in this feature is a count of
/// something with a regular plural, so one helper covers all of them.
fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test fixtures: a failing unwrap is the failing check"
)]
mod tests;
