use dioxus::prelude::*;
use goose_acp_client::{ScheduledJob, SessionInfo};
use serde_json::{json, Map};

use super::{act, heading, ScheduledJobView, SchedulerView};
use crate::scheduler::{dump_key, Screen, Sheet};
use crate::state::{AppCtx, ConnState, RemoteList, Tab};
use crate::testkit::{render, render_seeded, render_settled};

mod actions;
mod detail;
mod history;
mod list;
mod overlays;

const JOB: &str = "nightly-dependency-audit";
const OTHER: &str = "weekly-changelog-digest";
const DAILY_3AM: &str = "0 0 3 * * *";
const DAILY_3AM_WORDS: &str = "Runs every day at 3:00 AM";
const UNREADABLE: &str = "*/15 * * * *";

fn a_job(id: &str, cron: &str) -> ScheduledJob {
    ScheduledJob {
        id: id.to_owned(),
        source: format!("/home/demo/.config/goose/scheduled-recipes/{id}.yaml"),
        cron: cron.to_owned(),
        last_run: None,
        currently_running: false,
        paused: false,
        current_session_id: None,
        job_start_time: None,
        extra: Map::new(),
    }
}

fn a_run(session_id: &str, cwd: Option<&str>) -> SessionInfo {
    SessionInfo {
        session_id: session_id.to_owned(),
        cwd: cwd.map(ToOwned::to_owned),
        title: Some("Dependency audit".to_owned()),
        updated_at: Some("2024-03-14T09:00:00Z".to_owned()),
        meta: Some(json!({
            "messageCount": 12,
            "lastMessageSnippet": "4 crates behind",
        })),
    }
}

fn settled<T>(items: Vec<T>) -> RemoteList<T> {
    let mut list = RemoteList::new();
    list.settle(items);
    list
}

fn go_online(ctx: &AppCtx) {
    let mut conn = ctx.conn;
    conn.set(ConnState::Connected {
        agent: "goose 1.9".to_owned(),
    });
    let mut tab = ctx.tab;
    tab.set(Tab::Scheduler);
}

fn hold(ctx: &AppCtx, jobs: Vec<ScheduledJob>) {
    let mut list = ctx.scheduler.list;
    list.set(settled(jobs));
}

fn opened(ctx: &AppCtx, id: &str) {
    let mut open = ctx.scheduler.open;
    open.set(Some(id.to_owned()));
    let mut screen = ctx.scheduler.screen;
    screen.set(Screen::Detail);
}

fn list_view() -> Element {
    rsx! {
        super::SchedulerView {}
    }
}

fn detail_view() -> Element {
    rsx! {
        super::ScheduledJobView {}
    }
}
