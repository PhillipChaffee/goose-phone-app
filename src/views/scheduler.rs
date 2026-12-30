use std::collections::HashSet;

use dioxus::prelude::*;
use goose_acp_client::{ScheduleState, ScheduledJob, SessionInfo};

use super::Heading;
use crate::icons::Icon;
use crate::recipes::{list_state, ListState};
use crate::scheduler::{
    self, cadence, close, detail_actions, facts, last_run_label, open, row_state, state_label,
    title_for, watch_target, Cadence, Sheet,
};
use crate::state::{
    now_secs, relative_time, rfc3339_to_epoch, use_app_ctx, AppCtx, RemoteList, Tab,
};
use crate::views::chrome::{ListRow, RowAction, RowFace, TopBar};
use crate::views::schedule_editor::{fact_row, CronSheet, CRON_SET_ELSEWHERE};
use crate::views::session_settings::SettingRow;
use crate::views::ConfirmDelete;

fn use_poll(ctx: &AppCtx) {
    let ctx = *ctx;
    use_future(move || async move {
        let mut generation = ctx.scheduler.poll;
        let mine = generation.peek().wrapping_add(1);
        generation.set(mine);

        loop {
            let interval = {
                let list = ctx.scheduler.list.peek();
                let started = ctx.scheduler.started_here.peek();
                scheduler::poll_interval(scheduler::any_running(&list.items, &started))
            };
            tokio::time::sleep(interval).await;
            let overlay = ctx.scheduler.sheet.peek().is_open()
                || *ctx.drawer_open.peek()
                || !ctx.chats.goose_pending_permissions.peek().is_empty();
            let tick = scheduler::poll_tick(
                mine,
                *ctx.scheduler.poll.peek(),
                *ctx.tab.peek(),
                ctx.client.peek().is_some(),
                ctx.scheduler.list.peek().loading(),
                overlay,
            );
            match tick {
                scheduler::Tick::Retire => return,
                scheduler::Tick::Idle => continue,
                scheduler::Tick::Fetch => {}
            }
            scheduler::poll_once(&ctx).await;
        }
    });
}

#[component]
pub fn SchedulerView() -> Element {
    let ctx = use_app_ctx();
    let remote = (ctx.scheduler.list)();
    let connected = (ctx.conn)().is_connected();
    let state = list_state(&remote, connected);
    use_poll(&ctx);

    use_effect(move || {
        if (ctx.conn)().is_connected() {
            scheduler::ensure_loaded(&ctx);
        }
    });

    let started = (ctx.scheduler.started_here)();
    let now = now_secs();

    rsx! {
        TopBar { title: "Scheduler", connection: (ctx.conn)() }
        main {
            class: "scroll",
            "data-refresh": "scheduler",
            "data-refreshing": "{remote.loading()}",

            match &state {
                ListState::Unsupported => rsx! {
                    p { class: "empty",
                        "Scheduling is off on this server. Restart goose with --enable-scheduler to use it."
                    }
                },
                ListState::Offline => rsx! {
                    p { class: "error-box", "Not connected. Schedules live on your goose server." }
                },
                ListState::Failed(error) => rsx! {
                    p { class: "error-box", "{error}" }
                },
                ListState::Loading => rsx! {
                    p { class: "empty", "Loading schedules…" }
                },
                ListState::Empty => rsx! {
                    div { class: "empty job-empty",
                        p {
                            "Nothing is on a timer. A schedule starts life as a recipe: open one and set how often it should run."
                        }
                        button {
                            class: "btn secondary",
                            onclick: move |_| {
                                let mut tab = ctx.tab;
                                tab.set(Tab::Recipes);
                            },
                            Icon { name: "book" }
                            "Open Recipes"
                        }
                    }
                },
                ListState::Rows => rsx! {
                    ul { class: "session-list",
                        for job in remote.items.iter() {
                            {row(&ctx, job, &started, now)}
                        }
                    }
                },
            }
        }

        {overlays(&ctx)}
    }
}

fn row(ctx: &AppCtx, job: &ScheduledJob, started: &HashSet<String>, now: i64) -> Element {
    let ctx = *ctx;
    let state = row_state(job, started);
    let label = state_label(job, state, now);
    let dot = format!("dot {}", state.dot());
    let (id, tray_id) = (job.id.clone(), job.id.clone());
    let paused = job.paused;
    let mut sheet = ctx.scheduler.sheet;

    rsx! {
        ListRow {
            key: "{job.id}",
            icon: "clock",
            title: title_for(&job.id),
            trailing: last_run_label(job),
            actions: vec![
                RowAction::new(
                    if paused {
                        RowFace::plain("Resume", "play")
                    } else {
                        RowFace::plain("Pause", "pause")
                    },
                    EventHandler::new({
                        let id = tray_id.clone();
                        move |()| scheduler::set_paused(&ctx, &id, !paused)
                    }),
                ),
                RowAction::delete(EventHandler::new(move |()| {
                    sheet.set(Sheet::ConfirmDelete(tray_id.clone()));
                })),
            ],
            on_open: move |()| open(&ctx, &id),

            div { class: "session-meta job-meta",
                span {
                    span { class: "{dot}" }
                    " {label}"
                }
            }
        }
    }
}

fn heading(ctx: &AppCtx) -> Heading {
    let list = (ctx.scheduler.list)();
    let open_id = (ctx.scheduler.open)();
    let Some(job) = open_id
        .as_ref()
        .and_then(|id| list.items.iter().find(|job| &job.id == id))
    else {
        return Heading::plain("Scheduled job");
    };
    let state = row_state(job, &(ctx.scheduler.started_here)());
    Heading::detailed(
        title_for(&job.id),
        Some(state_label(job, state, now_secs())),
    )
}

#[component]
pub fn ScheduledJobView() -> Element {
    let ctx = use_app_ctx();
    use_poll(&ctx);

    use_effect(move || {
        if (ctx.conn)().is_connected() {
            if let Some(id) = ctx.scheduler.open.peek().clone() {
                scheduler::load_history(&ctx, &id);
            }
        }
    });

    let connected = (ctx.conn)().is_connected();
    let list = (ctx.scheduler.list)();
    let open_id = (ctx.scheduler.open)();
    let job = open_id
        .as_ref()
        .and_then(|id| list.items.iter().find(|job| &job.id == id).cloned());

    let bar = heading(&ctx);

    let Some(job) = job else {
        return rsx! {
            TopBar { title: bar.title, on_back: move |()| close(&ctx), connection: (ctx.conn)() }
            main { class: "scroll",
                p { class: "empty", "That schedule is no longer on the server." }
            }
        };
    };

    let started = (ctx.scheduler.started_here)();
    let now = now_secs();
    let state = row_state(&job, &started);
    let history = (ctx.scheduler.history)();
    let watching = watch_target(&history.items, job.current_session_id.as_deref());
    let id = job.id.clone();

    rsx! {
        TopBar {
            title: bar.title,
            subtitle: bar.subtitle,
            on_back: move |()| close(&ctx),
            connection: (ctx.conn)(),
        }
        main {
            class: "scroll",
            "data-refresh": "scheduler",
            "data-refreshing": "{list.loading() || history.loading()}",

            if matches!(state, ScheduleState::Paused) {
                div { class: "banner",
                    "Paused. It keeps its cadence and will not fire until you resume it."
                }
            }

            section { class: "card",
                div { class: "setting-list",
                    for row in facts(&job, now).iter() {
                        {fact_row(row)}
                    }
                    {cadence_row(&ctx, &job)}
                }
            }

            div { class: "btn-row",
                for action in detail_actions(state, watching.is_some()) {
                    button {
                        key: "{action.id}",
                        class: "{action.class}",
                        onclick: {
                            let (id, target) = (id.clone(), watching.clone());
                            move |_| act(&ctx, action.id, &id, target.clone())
                        },
                        Icon { name: action.icon }
                        "{action.label}"
                    }
                }
            }

            label { class: "field-label job-runs", "Recent runs" }
            {runs(&ctx, &history, connected)}
        }

        {overlays(&ctx)}
    }
}

fn act(ctx: &AppCtx, action: &str, id: &str, watching: Option<SessionInfo>) {
    let mut sheet = ctx.scheduler.sheet;
    match action {
        "watch" => {
            if let Some(info) = watching {
                scheduler::watch(ctx, info);
            }
        }
        "run" => scheduler::run_now(ctx, id),
        "pause" => scheduler::set_paused(ctx, id, true),
        "resume" => scheduler::set_paused(ctx, id, false),
        "kill" => sheet.set(Sheet::ConfirmKill(id.to_owned())),
        _ => {}
    }
}

fn cadence_row(ctx: &AppCtx, job: &ScheduledJob) -> Element {
    let ctx = *ctx;
    let mut sheet = ctx.scheduler.sheet;

    match cadence(job) {
        Cadence::Fixed(cron) => fact_row(&SettingRow::fact(
            "cadence",
            "Cadence",
            cron,
            CRON_SET_ELSEWHERE,
        )),
        Cadence::Editable(schedule) => rsx! {
            button {
                class: "setting-row",
                onclick: move |_| sheet.set(Sheet::Cadence),
                span { class: "setting-main",
                    span { class: "setting-name", "Cadence" }
                    span { class: "setting-value", "{crate::cron::describe(schedule)}" }
                }
                Icon { name: "chevron-right" }
            }
        },
    }
}

fn runs(ctx: &AppCtx, history: &RemoteList<SessionInfo>, connected: bool) -> Element {
    let ctx = *ctx;
    match list_state(history, connected) {
        ListState::Unsupported => {
            return rsx! {
                p { class: "hint",
                    "This goose does not report a job's runs. Its sessions are on the Chats screen."
                }
            };
        }
        ListState::Offline => {
            return rsx! {
                p { class: "error-box", "Not connected. This job's runs live on your goose server." }
            }
        }
        ListState::Failed(error) => return rsx! { p { class: "error-box", "{error}" } },
        ListState::Loading => return rsx! { p { class: "hint", "Loading this job's runs…" } },
        ListState::Empty => {
            return rsx! {
                p { class: "hint", "No runs yet. When it fires, the session it writes shows up here." }
            }
        }
        ListState::Rows => {}
    }

    rsx! {
        ul { class: "session-list",
            for info in history.items.iter() {
                ListRow {
                    key: "{info.session_id}",
                    icon: "clock",
                    title: info.display_title(),
                    trailing: info.updated_at.as_deref().and_then(rfc3339_to_epoch).map(relative_time),
                    actions: vec![],
                    on_open: {
                        let info = info.clone();
                        move |()| scheduler::watch(&ctx, info.clone())
                    },

                    if let Some(count) = info.message_count() {
                        div { class: "session-meta",
                            span { "{count} msgs" }
                        }
                    }
                    if let Some(snippet) = info.last_message_snippet() {
                        div { class: "session-quote", "{snippet}" }
                    }
                }
            }
        }
    }
}

fn overlays(ctx: &AppCtx) -> Element {
    let ctx = *ctx;
    let mut sheet = ctx.scheduler.sheet;
    let open = (ctx.scheduler.sheet)();
    let list = (ctx.scheduler.list)();

    match open {
        Sheet::Closed => rsx! {},
        Sheet::Cadence => {
            let job = (ctx.scheduler.open)()
                .and_then(|id| list.items.iter().find(|job| job.id == id).cloned());
            let Some(job) = job else {
                return rsx! {};
            };
            let Cadence::Editable(schedule) = cadence(&job) else {
                return rsx! {};
            };
            let id = job.id.clone();
            rsx! {
                CronSheet {
                    title: title_for(&job.id),
                    current: Some(schedule),
                    allow_never: false,
                    on_close: move |()| sheet.set(Sheet::Closed),
                    on_save: move |cron: Option<String>| {
                        sheet.set(Sheet::Closed);
                        if let Some(cron) = cron {
                            scheduler::set_cadence(&ctx, &id, &cron);
                        }
                    },
                }
            }
        }
        Sheet::ConfirmKill(id) => rsx! {
            ConfirmDelete {
                title: "Kill this run?",
                body: "goose stops the process. The schedule stays on, and it \
                       runs again at its next time.",
                confirm_label: "Kill",
                on_cancel: move |()| sheet.set(Sheet::Closed),
                on_confirm: move |()| {
                    sheet.set(Sheet::Closed);
                    scheduler::kill(&ctx, &id);
                },
            }
        },
        Sheet::ConfirmDelete(id) => rsx! {
            ConfirmDelete {
                title: "Delete this schedule?",
                body: "goose stops running it. The recipe it runs stays where \
                       it is, so you can schedule it again from Recipes.",
                on_cancel: move |()| sheet.set(Sheet::Closed),
                on_confirm: move |()| {
                    sheet.set(Sheet::Closed);
                    scheduler::delete(&ctx, &id);
                },
            }
        },
    }
}

#[cfg(test)]
mod tests;
