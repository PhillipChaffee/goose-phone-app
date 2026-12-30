use dioxus::prelude::*;
use goose_acp_client::RecipeListEntry;
use serde_json::{json, Value};

use crate::chats::sessions::start_chat_with_metadata;
use crate::cron;
use crate::state::{load_remote, show_toast, AppCtx, RemoteList, Tab};
use crate::views::session_settings::SettingRow;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    List,
    Detail,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ScanState {
    Pending,
    Clean,
    Warned,
    Unknown,
}

#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub screen: Signal<Screen>,
    pub list: Signal<RemoteList<RecipeListEntry>>,
    pub open: Signal<Option<RecipeListEntry>>,
    pub scan: Signal<ScanState>,
    pub scheduling_unsupported: Signal<bool>,
}

pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        screen: use_signal(|| Screen::List),
        list: use_signal(RemoteList::new),
        open: use_signal(|| None),
        scan: use_signal(|| ScanState::Unknown),
        scheduling_unsupported: use_signal(|| false),
    }
}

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

pub(crate) fn refresh(ctx: &AppCtx) {
    let ctx = *ctx;
    crate::state::spawn_goose(&ctx, async move { load(&ctx).await });
}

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

pub(crate) fn close(ctx: &AppCtx) {
    let (mut screen, mut open) = (ctx.recipes.screen, ctx.recipes.open);
    screen.set(Screen::List);
    open.set(None);
}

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

pub(crate) fn start_chat_from_recipe(ctx: &AppCtx, entry: &RecipeListEntry) {
    start_chat_with_metadata(
        ctx,
        entry.recipe.prompt.clone().unwrap_or_default(),
        run_meta(&entry.id),
    );
    let mut tab = ctx.tab;
    tab.set(Tab::Home);
}

fn run_meta(id: &str) -> Value {
    json!({ "recipeId": id })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListState {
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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct RowMeta {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunOffer {
    Run,
    Confirm,
    Blocked,
}

pub(crate) const fn run_offer(needs_input: bool, scan: ScanState) -> RunOffer {
    if needs_input {
        return RunOffer::Blocked;
    }
    match scan {
        ScanState::Warned => RunOffer::Confirm,
        _ => RunOffer::Run,
    }
}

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

fn listed(entry: &RecipeListEntry, key: &str) -> Option<usize> {
    let count = entry.recipe.extra.get(key).and_then(Value::as_array)?.len();
    (count > 0).then_some(count)
}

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
