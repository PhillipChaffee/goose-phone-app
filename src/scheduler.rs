use std::collections::HashSet;
use std::time::Duration;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use goose_acp_client::{
    AcpError, RunNowResponse, RunStatus, ScheduleState, ScheduledJob, SessionInfo,
};

use crate::cron::{self, Schedule};
use crate::extensions::humanize;
use crate::state::{
    load_remote, relative_time, rfc3339_to_epoch, show_toast, AppCtx, RemoteList,
    Screen as HomeScreen, Tab,
};
use crate::views::session_settings::SettingRow;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    List,
    Detail,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Sheet {
    Closed,
    Cadence,
    ConfirmKill(String),
    ConfirmDelete(String),
}

impl Sheet {
    pub(crate) const fn is_open(&self) -> bool {
        !matches!(self, Self::Closed)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub screen: Signal<Screen>,
    pub list: Signal<RemoteList<ScheduledJob>>,
    pub open: Signal<Option<String>>,
    pub history: Signal<RemoteList<SessionInfo>>,
    pub history_of: Signal<Option<String>>,
    pub started_here: Signal<HashSet<String>>,
    pub sheet: Signal<Sheet>,
    pub poll: Signal<u64>,
}

pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        screen: use_signal(|| Screen::List),
        list: use_signal(RemoteList::new),
        open: use_signal(|| None),
        history: use_signal(RemoteList::new),
        history_of: use_signal(|| None),
        started_here: use_signal(HashSet::new),
        sheet: use_signal(|| Sheet::Closed),
        poll: use_signal(|| 0),
    }
}

pub(crate) const fn dump_key(screen: Screen) -> &'static str {
    match screen {
        Screen::List => "scheduler",
        Screen::Detail => "scheduler-detail",
    }
}

pub(crate) const RUN_HISTORY: u32 = 20;

pub(crate) const POLL_BUSY: Duration = Duration::from_secs(5);
pub(crate) const POLL_IDLE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tick {
    Retire,
    Idle,
    Fetch,
}

pub(crate) const fn poll_tick(
    mine: u64,
    current: u64,
    tab: Tab,
    connected: bool,
    loading: bool,
    overlay: bool,
) -> Tick {
    if current != mine || !matches!(tab, Tab::Scheduler) {
        Tick::Retire
    } else if !connected || loading || overlay {
        Tick::Idle
    } else {
        Tick::Fetch
    }
}

pub(crate) const fn poll_interval(any_running: bool) -> Duration {
    if any_running {
        POLL_BUSY
    } else {
        POLL_IDLE
    }
}

pub(crate) fn any_running(jobs: &[ScheduledJob], started_here: &HashSet<String>) -> bool {
    jobs.iter()
        .any(|job| job.currently_running || started_here.contains(&job.id))
}

pub(crate) fn row_state(job: &ScheduledJob, started_here: &HashSet<String>) -> ScheduleState {
    if started_here.contains(&job.id) {
        ScheduleState::Running
    } else {
        job.state()
    }
}

pub(crate) fn state_label(job: &ScheduledJob, state: ScheduleState, now: i64) -> String {
    match state {
        ScheduleState::Running => running_for(job.job_start_time.as_deref(), now),
        ScheduleState::Paused => state.word().to_owned(),
        ScheduleState::Scheduled => cron::summary(&job.cron),
    }
}

pub(crate) fn running_for(started: Option<&str>, now: i64) -> String {
    let Some(epoch) = started.and_then(rfc3339_to_epoch) else {
        return "running".to_owned();
    };
    match now.saturating_sub(epoch) {
        ..60 => "running".to_owned(),
        age @ 60..3_600 => format!("running {}m", age / 60),
        age @ 3_600..86_400 => format!("running {}h", age / 3_600),
        age => format!("running {}d", age / 86_400),
    }
}

pub(crate) fn last_run_label(job: &ScheduledJob) -> String {
    job.last_run
        .as_deref()
        .and_then(rfc3339_to_epoch)
        .map_or_else(|| "never".to_owned(), relative_time)
}

pub(crate) fn title_for(id: &str) -> String {
    humanize(id)
}

pub(crate) fn recipe_name(source: &str) -> &str {
    source
        .rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(source)
        .trim_end_matches(".yaml")
        .trim_end_matches(".yml")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cadence {
    Editable(Schedule),
    Fixed(String),
}

pub(crate) fn cadence(job: &ScheduledJob) -> Cadence {
    cron::parse(&job.cron).map_or_else(|| Cadence::Fixed(job.cron.clone()), Cadence::Editable)
}

pub(crate) fn facts(job: &ScheduledJob, now: i64) -> Vec<SettingRow> {
    let mut rows = vec![SettingRow::fact(
        "recipe",
        "Recipe",
        recipe_name(&job.source),
        job.source.clone(),
    )];
    rows.push(SettingRow::fact(
        "last_run",
        "Last run",
        last_run_label(job),
        crate::views::schedule_editor::runs_without_you(),
    ));
    if job.currently_running {
        rows.push(SettingRow::fact(
            "started",
            "Started",
            running_for(job.job_start_time.as_deref(), now),
            "A run already in flight. Pausing the schedule does not stop it.",
        ));
    }
    rows
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DetailAction {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub class: &'static str,
}

pub(crate) fn detail_actions(state: ScheduleState, can_watch: bool) -> Vec<DetailAction> {
    let running = matches!(state, ScheduleState::Running);
    let mut actions = Vec::new();
    if running && can_watch {
        actions.push(DetailAction {
            id: "watch",
            label: "Watch it run",
            icon: "message",
            class: "btn primary",
        });
    }
    actions.push(DetailAction {
        id: "run",
        label: "Run now",
        icon: "play",
        class: if actions.is_empty() {
            "btn primary"
        } else {
            "btn secondary"
        },
    });
    actions.push(if matches!(state, ScheduleState::Paused) {
        DetailAction {
            id: "resume",
            label: "Resume",
            icon: "play",
            class: "btn secondary",
        }
    } else {
        DetailAction {
            id: "pause",
            label: "Pause",
            icon: "pause",
            class: "btn secondary",
        }
    });
    if running {
        actions.push(DetailAction {
            id: "kill",
            label: "Kill",
            icon: "stop",
            class: "btn danger-outline",
        });
    }
    actions
}

pub(crate) fn watch_target(
    history: &[SessionInfo],
    session_id: Option<&str>,
) -> Option<SessionInfo> {
    let wanted = session_id?;
    history
        .iter()
        .find(|info| info.session_id == wanted && info.cwd.is_some())
        .cloned()
}

pub(crate) fn history_is_stale(
    before: &[ScheduledJob],
    after: &[ScheduledJob],
    open: Option<&str>,
) -> bool {
    let Some(open) = open else {
        return false;
    };
    let running = |jobs: &[ScheduledJob]| {
        jobs.iter()
            .find(|job| job.id == open)
            .is_some_and(|job| job.currently_running)
    };
    running(before) && !running(after)
}

pub(crate) fn ensure_loaded(ctx: &AppCtx) {
    let idle = {
        let remote = ctx.scheduler.list.peek();
        remote.items.is_empty() && !remote.loading()
    };
    if idle {
        refresh(ctx);
    }
}

pub(crate) fn refresh(ctx: &AppCtx) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    spawn_forever(load_remote(
        ctx,
        ctx.scheduler.list,
        async move { client.schedules_list().await },
        std::convert::identity,
    ));
}

pub(crate) fn pull_refresh(ctx: &AppCtx) {
    refresh(ctx);
    if let Some(id) = ctx.scheduler.open.peek().clone() {
        load_history(ctx, &id);
    }
}

pub(crate) async fn poll_once(ctx: &AppCtx) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let mut list = ctx.scheduler.list;
    if list.peek().loading() {
        return;
    }
    let request = list.write().claim(ctx);
    let result = client.schedules_list().await;
    if !list.peek().accepts(ctx, &request) {
        return;
    }
    match result {
        Ok(jobs) => {
            let open = ctx.scheduler.open.peek().clone();
            let stale = history_is_stale(&list.peek().items, &jobs, open.as_deref());
            list.write().settle(jobs);
            if let Some(id) = open.filter(|_| stale) {
                load_history(ctx, &id);
            }
        }
        Err(e) if e.is_unsupported() => {
            list.write().fail(&e);
        }
        Err(_) => {}
    }
}

pub(crate) fn open(ctx: &AppCtx, id: &str) {
    let (mut open, mut screen) = (ctx.scheduler.open, ctx.scheduler.screen);
    open.set(Some(id.to_owned()));
    screen.set(Screen::Detail);
    let mut history = ctx.scheduler.history;
    history.write().clear();
    history.write().begin();
}

pub(crate) fn close(ctx: &AppCtx) {
    let (mut open, mut screen, mut sheet) = (
        ctx.scheduler.open,
        ctx.scheduler.screen,
        ctx.scheduler.sheet,
    );
    screen.set(Screen::List);
    open.set(None);
    sheet.set(Sheet::Closed);
    ctx.scheduler.history.clone().write().clear();
    ctx.scheduler.history_of.clone().set(None);
}

pub(crate) fn load_history(ctx: &AppCtx, id: &str) {
    ctx.scheduler.history_of.clone().set(Some(id.to_owned()));
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let id = id.to_owned();
    spawn_forever(load_remote(
        ctx,
        ctx.scheduler.history,
        async move { client.schedules_sessions(&id, RUN_HISTORY).await },
        std::convert::identity,
    ));
}

async fn refresh_after_edit(ctx: &AppCtx) {
    if ctx.scheduler.list.peek().loading() {
        refresh(ctx);
    } else {
        poll_once(ctx).await;
    }
}

pub(crate) fn set_cadence(ctx: &AppCtx, id: &str, cron: &str) {
    let (ctx, id, cron) = (*ctx, id.to_owned(), cron.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        match client.schedules_update(&id, &cron).await {
            Ok(_) => {
                show_toast(&ctx, cron::summary(&cron));
                refresh_after_edit(&ctx).await;
            }
            Err(e) => show_toast(&ctx, format!("Cadence not saved: {e}")),
        }
    });
}

pub(crate) fn set_paused(ctx: &AppCtx, id: &str, paused: bool) {
    let (ctx, id) = (*ctx, id.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        match client.schedules_set_paused(&id, paused).await {
            Ok(()) => refresh_after_edit(&ctx).await,
            Err(e) => show_toast(
                &ctx,
                format!("{} failed: {e}", if paused { "Pause" } else { "Resume" }),
            ),
        }
    });
}

pub(crate) fn delete(ctx: &AppCtx, id: &str) {
    let (ctx, id) = (*ctx, id.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        match client.schedules_delete(&id).await {
            Ok(()) => {
                if ctx.scheduler.open.peek().as_deref() == Some(id.as_str()) {
                    close(&ctx);
                }
                refresh_after_edit(&ctx).await;
            }
            Err(e) => show_toast(&ctx, format!("Delete failed: {e}")),
        }
    });
}

async fn refetch(ctx: &AppCtx, id: &str) {
    if *ctx.tab.peek() != Tab::Scheduler {
        return;
    }
    refresh_after_edit(ctx).await;
    if ctx.scheduler.open.peek().as_deref() == Some(id) {
        load_history(ctx, id);
    }
}

pub(crate) fn kill(ctx: &AppCtx, id: &str) {
    let (ctx, id) = (*ctx, id.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let Some(client) = ctx.client.peek().clone() else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        match client.schedules_kill(&id).await {
            Ok(()) => {
                ctx.scheduler.started_here.clone().write().remove(&id);
                show_toast(&ctx, "Stopped. The schedule is still on.");
                refetch(&ctx, &id).await;
            }
            Err(e) => show_toast(&ctx, format!("Could not stop it: {e}")),
        }
    });
}

pub(crate) fn run_now(ctx: &AppCtx, id: &str) {
    let Some(client) = ctx.client.peek().clone() else {
        show_toast(ctx, "Not connected — reconnect in Settings");
        return;
    };
    let mut started = ctx.scheduler.started_here;
    if started.peek().contains(id) {
        return;
    }
    started.write().insert(id.to_owned());
    show_toast(ctx, "Started — it'll show up in this job's history");

    let (ctx, id) = (*ctx, id.to_owned());
    crate::state::spawn_goose(&ctx, async move {
        let outcome = client.schedules_run_now(&id).await;
        ctx.scheduler.started_here.clone().write().remove(&id);
        match outcome {
            Ok(RunNowResponse {
                status: RunStatus::Cancelled,
                ..
            }) => show_toast(&ctx, "That run was cancelled"),
            Ok(RunNowResponse {
                status: RunStatus::Completed,
                ..
            })
            | Err(AcpError::Closed | AcpError::Timeout) => {}
            Err(e) => show_toast(&ctx, format!("Run failed: {e}")),
        }
        refetch(&ctx, &id).await;
    });
}

pub(crate) fn watch(ctx: &AppCtx, info: SessionInfo) {
    let (mut tab, mut screen) = (ctx.tab, ctx.screen);
    tab.set(Tab::Home);
    screen.set(HomeScreen::Chat);
    crate::chats::sessions::open_session(ctx, info);
}

#[cfg(test)]
mod tests;
