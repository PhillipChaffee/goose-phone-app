use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use goose_acp_client::SourceEntry;

use crate::state::{load_remote, show_toast, AppCtx, RemoteList, Screen as HomeScreen, Tab};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    List,
    Detail,
}

#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub screen: Signal<Screen>,
    pub list: Signal<RemoteList<SourceEntry>>,
    pub open: Signal<Option<SourceEntry>>,
}

pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        screen: use_signal(|| Screen::List),
        list: use_signal(RemoteList::new),
        open: use_signal(|| None),
    }
}

pub(crate) const fn dump_key(screen: Screen) -> &'static str {
    match screen {
        Screen::List => "skills",
        Screen::Detail => "skill",
    }
}

pub(crate) fn project_dir(working_dir: &str) -> Option<&str> {
    let trimmed = working_dir.trim();
    trimmed.starts_with('/').then_some(trimmed)
}

pub(crate) fn ensure_loaded(ctx: &AppCtx) {
    let list = ctx.skills.list;
    let idle = {
        let remote = list.peek();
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
    let ctx = *ctx;
    let working_dir = ctx.settings.peek().working_dir.clone();
    spawn_forever(load_remote(
        &ctx,
        ctx.skills.list,
        async move { client.skills_list(project_dir(&working_dir), false).await },
        move |(entries, partial)| {
            if let Some(error) = partial {
                show_toast(&ctx, format!("Some skills are missing: {error}"));
            }
            entries
        },
    ));
}

pub(crate) fn open(ctx: &AppCtx, entry: SourceEntry) {
    let (mut open, mut screen) = (ctx.skills.open, ctx.skills.screen);
    open.set(Some(entry));
    screen.set(Screen::Detail);
}

pub(crate) fn close(ctx: &AppCtx) {
    let (mut open, mut screen) = (ctx.skills.open, ctx.skills.screen);
    screen.set(Screen::List);
    open.set(None);
}

pub(crate) fn prepare_skill_draft(ctx: &AppCtx, name: &str) {
    let (mut draft, mut tab, mut screen) = (ctx.chats.chat_draft, ctx.tab, ctx.screen);
    let text = draft_for(name);
    tab.set(Tab::Home);
    if ctx.chats.chat.peek().session_id.is_some() {
        crate::chats::sessions::claim_chat_navigation(ctx);
        draft.set(text);
        screen.set(HomeScreen::Chat);
        return;
    }
    screen.set(HomeScreen::Sessions);
    crate::chats::sessions::start_chat_with_metadata(ctx, text, serde_json::Value::Null);
}

fn draft_for(name: &str) -> String {
    format!("Use the {name} skill: ")
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test scaffolding: a fixture that will not parse, or a call the \
              assertion is about that was never made, is the failing check"
)]
mod tests;
