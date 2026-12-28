//! The recipe list and recipe detail.

use dioxus::prelude::*;
use goose_acp_client::RecipeListEntry;

use super::Heading;
use crate::cron;
use crate::icons::Icon;
use crate::recipes::{
    close, facts, list_state, open, refresh, row_meta, run_offer, set_schedule,
    start_chat_from_recipe, ListState, RunOffer, ScanState,
};
use crate::state::{relative_time, rfc3339_to_epoch, use_app_ctx, AppCtx};
use crate::views::chrome::{ListRow, RowAction, TopBar};
use crate::views::schedule_editor::{fact_row, CronSheet, CRON_SET_ELSEWHERE};
use crate::views::session_settings::SettingRow;
use crate::views::ConfirmDelete;

/// The recipe list: what the server has saved, newest file first.
///
/// No refresh control anywhere on it. The scroller names itself with
/// `data-refresh` and the list comes back by pull — a button in the bar is a
/// permanent piece of chrome for something a gesture already does.
#[component]
pub fn RecipesView() -> Element {
    let ctx = use_app_ctx();
    let remote = (ctx.recipes.list)();
    let connected = (ctx.conn)().is_connected();
    let state = list_state(&remote, connected);
    let mut confirm_delete = use_signal(|| None::<RecipeListEntry>);

    // Reactive rather than a one-shot mount hook: the list is worth fetching
    // the moment there is a connection to fetch it over, including one that
    // arrives after this screen is already up.
    use_effect(move || {
        if (ctx.conn)().is_connected() {
            refresh(&ctx);
        }
    });

    rsx! {
        TopBar { title: "Recipes", connection: (ctx.conn)() }
        main {
            class: "scroll",
            "data-refresh": "recipes",
            "data-refreshing": "{remote.loading()}",

            match &state {
                ListState::Unsupported => rsx! {
                    // Not an error: no tint, no Retry, because retrying is not
                    // a thing that could work.
                    p { class: "empty", "This goose server does not have recipes." }
                },
                ListState::Offline => rsx! {
                    // Deliberately not an empty state, which would say there
                    // are none — the app has no idea, and that is the point.
                    p { class: "error-box", "Not connected. Recipes live on your goose server." }
                },
                ListState::Failed(error) => rsx! {
                    p { class: "error-box", "{error}" }
                },
                ListState::Loading => rsx! {
                    p { class: "empty", "Loading recipes…" }
                },
                ListState::Empty => rsx! {
                    p { class: "empty",
                        "No recipes yet. Ask goose in a chat to save one, or add one in goose Desktop."
                    }
                },
                ListState::Rows => rsx! {
                    ul { class: "session-list",
                        for entry in remote.items.iter() {
                            {row(&ctx, entry, confirm_delete)}
                        }
                    }
                },
            }
        }

        if let Some(entry) = confirm_delete() {
            ConfirmDelete {
                title: "Delete this recipe?",
                body: "The recipe file goes from the goose server. This cannot be undone.",
                on_cancel: move |()| confirm_delete.set(None),
                on_confirm: move |()| {
                    confirm_delete.set(None);
                    crate::recipes::delete(&ctx, &entry.id);
                },
            }
        }
    }
}

/// One recipe as a row: the title, how long ago the file changed, what is
/// true about it, and what it is for.
fn row(
    ctx: &AppCtx,
    entry: &RecipeListEntry,
    mut confirm_delete: Signal<Option<RecipeListEntry>>,
) -> Element {
    let ctx = *ctx;
    let meta = row_meta(entry);
    let age = rfc3339_to_epoch(&entry.last_modified).map(relative_time);
    let (open_entry, delete_entry) = (entry.clone(), entry.clone());

    rsx! {
        ListRow {
            key: "{entry.id}",
            icon: "book",
            title: "{entry.recipe.title}",
            trailing: age,
            actions: vec![RowAction::delete(EventHandler::new(move |()| {
                confirm_delete.set(Some(delete_entry.clone()));
            }))],
            on_open: move |()| open(&ctx, open_entry.clone()),

            if meta.schedule.is_some() || meta.inputs.is_some() {
                div { class: "session-meta recipe-meta",
                    if let Some(schedule) = meta.schedule {
                        // The dot is the state; an unscheduled recipe has no
                        // state and therefore no dot (design rule 8).
                        span {
                            span { class: "dot on" }
                            " {schedule}"
                        }
                    }
                    if let Some(inputs) = meta.inputs {
                        span { "{inputs}" }
                    }
                }
            }
            div { class: "session-quote", "{entry.recipe.description}" }
        }
    }
}

fn heading(ctx: &AppCtx) -> Heading {
    (ctx.recipes.open)().map_or_else(
        || Heading::plain("Recipe"),
        |entry| {
            Heading::detailed(
                entry.recipe.title.clone(),
                entry.slash_command.as_ref().map(|name| format!("/{name}")),
            )
        },
    )
}

/// One recipe, in full: what it says, what it pins, when it runs, and the one
/// button that starts it.
#[component]
pub fn RecipeDetailView() -> Element {
    let ctx = use_app_ctx();
    // Both hooks before the early return below: a hook that runs on one
    // render and not the next is how a Dioxus component starts reading
    // another one's state.
    let mut sheet_open = use_signal(|| false);
    let mut confirm_run = use_signal(|| false);

    let bar = heading(&ctx);

    let Some(entry) = (ctx.recipes.open)() else {
        // Unreachable: the open recipe and the Detail screen are set and
        // cleared together. A dead end would not be, so this keeps a way
        // back rather than rendering nothing.
        return rsx! {
            TopBar { title: bar.title, on_back: move |()| close(&ctx), connection: (ctx.conn)() }
            main { class: "scroll", p { class: "empty", "That recipe is no longer open." } }
        };
    };
    let scan = (ctx.recipes.scan)();
    let offer = run_offer(entry.needs_input(), scan);

    rsx! {
        TopBar {
            title: bar.title,
            subtitle: bar.subtitle,
            on_back: move |()| close(&ctx),
            connection: (ctx.conn)(),
        }
        // `has-fab` is room for the button below, so it is spent only when
        // there is a button: a Blocked recipe renders no FAB, and the padding
        // would be 100px of nothing under a card that is often short.
        main { class: if offer == RunOffer::Blocked { "scroll" } else { "scroll has-fab" },
            if scan == ScanState::Warned {
                // Persistent, not a toast: it is the reason the button below
                // asks twice, and it has to still be there when you reach it.
                p { class: "error-box",
                    "This recipe contains hidden characters. Read it before running it."
                }
            }

            {prose(&entry)}

            {card(&ctx, &entry, sheet_open)}
        }

        match offer {
            RunOffer::Run => rsx! {
                button {
                    class: "fab",
                    onclick: {
                        let entry = entry.clone();
                        move |_| start_chat_from_recipe(&ctx, &entry)
                    },
                    Icon { name: "play" }
                    "Run"
                }
            },
            RunOffer::Confirm => rsx! {
                button {
                    class: "fab",
                    onclick: move |_| confirm_run.set(true),
                    Icon { name: "play" }
                    "Run"
                }
            },
            // No button, and the facts card says why. A disabled one would be
            // a control that does nothing (design rule 11).
            RunOffer::Blocked => rsx! {},
        }

        if confirm_run() {
            ConfirmDelete {
                title: "Run this recipe anyway?",
                body: "goose found characters in this recipe that do not show on screen. \
                       A recipe runs with your tools, on your machine.",
                confirm_label: "Run anyway",
                on_cancel: move |()| confirm_run.set(false),
                on_confirm: {
                    let entry = entry.clone();
                    move |()| {
                        confirm_run.set(false);
                        start_chat_from_recipe(&ctx, &entry);
                    }
                },
            }
        }

        if sheet_open() {
            CronSheet {
                title: entry.recipe.title.clone(),
                current: entry.schedule_cron.as_deref().and_then(cron::parse),
                allow_never: true,
                on_close: move |()| sheet_open.set(false),
                on_save: {
                    // Moved, not cloned: the sheet is the last thing this
                    // screen builds, so nothing needs the entry afterwards.
                    let id = entry.id;
                    move |cron: Option<String>| {
                        sheet_open.set(false);
                        set_schedule(&ctx, &id, cron);
                    }
                },
            }
        }
    }
}

/// The recipe in its own words: description, instructions, and the message
/// that will be waiting in the composer.
///
/// Prose on the page rather than in a panel, in the serif — this is the same
/// voice an agent reply is set in, because it is the same kind of text
/// (design rules 1 and 6).
fn prose(entry: &RecipeListEntry) -> Element {
    let description = crate::markdown::to_html(&entry.recipe.description);
    let instructions = entry
        .recipe
        .instructions
        .as_deref()
        .map(crate::markdown::to_html);
    let prompt = entry.recipe.prompt.as_deref().map(crate::markdown::to_html);

    rsx! {
        div { class: "md recipe-prose", dangerous_inner_html: "{description}" }
        if let Some(instructions) = instructions {
            div { class: "md recipe-prose", dangerous_inner_html: "{instructions}" }
        }
        if let Some(prompt) = prompt {
            label { class: "field-label", "Opens with" }
            div { class: "md recipe-prose", dangerous_inner_html: "{prompt}" }
        }
    }
}

/// The facts card, with the schedule row at the bottom of it.
///
/// One card and one list, because the settings sheet's grammar already holds
/// both shapes: the facts are facts, the schedule is the one thing on this
/// screen that can be changed, and the chevron is the only difference between
/// them (design rule 11).
fn card(ctx: &AppCtx, entry: &RecipeListEntry, sheet_open: Signal<bool>) -> Element {
    let facts = facts(entry);
    let schedule = schedule_row(ctx, entry, sheet_open);

    rsx! {
        section { class: "card",
            div { class: "setting-list",
                for row in facts.iter() {
                    {fact_row(row)}
                }
                {schedule}
            }
        }
    }
}

/// The Schedule row, in whichever of the three shapes this server and this
/// cron string have earned.
fn schedule_row(ctx: &AppCtx, entry: &RecipeListEntry, mut sheet_open: Signal<bool>) -> Element {
    let cron = entry
        .is_scheduled()
        .then(|| entry.schedule_cron.clone().unwrap_or_default());
    let value = cron
        .as_deref()
        .map_or_else(|| "Not scheduled".to_owned(), cron::summary);

    if (ctx.recipes.scheduling_unsupported)() {
        return fact_row(&SettingRow::fact(
            "schedule",
            "Schedule",
            value,
            "This goose server was started without --enable-scheduler, so it \
             cannot run anything on a timer.",
        ));
    }

    // A cron nobody here can express is shown as itself and left alone. The
    // raw string is evidence rather than state — it is the only way to
    // recognise the schedule on the machine that can edit it — and the row
    // stops being pressable, because pressing it could only rewrite it into
    // something else (design rule 11).
    if let Some(cron) = cron.as_deref() {
        if cron::parse(cron).is_none() {
            return fact_row(&SettingRow::fact(
                "schedule",
                "Schedule",
                cron,
                CRON_SET_ELSEWHERE,
            ));
        }
    }

    rsx! {
        button {
            class: "setting-row",
            onclick: move |_| sheet_open.set(true),
            span { class: "setting-main",
                span { class: "setting-name", "Schedule" }
                span { class: "setting-value", "{value}" }
            }
            Icon { name: "chevron-right" }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test fixtures: a failing unwrap is the failing check"
)]
mod tests;
