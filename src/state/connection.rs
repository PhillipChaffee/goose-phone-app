use std::time::Duration;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use goose_acp_client::{AcpClient, AcpEvent, ConnectConfig, DisconnectCause, PermissionToken};
use serde_json::Value;
use tokio::sync::mpsc;

use super::ownership::{AccountChoice, Backend, Owner, RequestId};
use super::{now_secs, AppCtx, ChatState, ConfigRequests, ConnState, RemoteList, Settings};
use crate::ask_journal;
use crate::chats::permissions::{clear_after_disconnect, finish_permission, receive_permission};
use crate::chats::sessions::reload_chat;
use crate::chats::transcript::apply_update;

pub(crate) fn connect_config(settings: &Settings) -> Result<ConnectConfig, String> {
    let fingerprint = goose_acp_client::parse_fingerprint(&settings.fingerprint)?;
    Ok(ConnectConfig {
        base_url: settings.server_url.clone(),
        secret: settings.secret_key.clone(),
        fingerprint,
    })
}

pub(crate) async fn connect_goose(ctx: &AppCtx) -> bool {
    let saved = ctx.settings.peek().clone();
    dial(ctx, saved, false, AccountChoice::Reconnect).await
}

pub(crate) async fn establish_with_settings(
    ctx: &AppCtx,
    draft: Settings,
    choice: AccountChoice,
) -> bool {
    dial(ctx, draft, true, choice).await
}

fn invalidate_connection(ctx: &AppCtx) -> RequestId {
    ctx.chats
        .config_requests
        .clone()
        .set(ConfigRequests::default());
    let next = ctx.goose_attempt.peek().next();
    ctx.goose_attempt.clone().set(next);
    ctx.recipes.list.clone().write().retire();
    ctx.skills.list.clone().write().retire();
    ctx.scheduler.list.clone().write().retire();
    ctx.scheduler.history.clone().write().retire();
    ctx.extensions.list.clone().write().retire();
    ctx.recipes.scheduling_unsupported.clone().set(false);
    ctx.scheduler.started_here.clone().write().clear();
    ctx.extensions.toggle.clone().set(None);
    ctx.extensions.busy.clone().set(false);
    let previous = ctx.client.peek().clone();
    if let Some(client) = previous {
        client.close();
        ctx.client.clone().set(None);
        ctx.update_journal(|entries| ask_journal::forget_open(entries, now_secs()));
    }
    ctx.chats.replay_drain.clone().set(None);
    ctx.interrupt_turns();
    ctx.chats.running_sessions.clone().write().clear();
    ctx.chats.chat.clone().write().running = false;
    ctx.chats.goose_pending_permissions.clone().write().clear();
    ctx.chats.permission_tokens.clone().write().clear();
    ctx.chats.permission_writes.clone().write().clear();
    *ctx.chats.session_list_generation.clone().write() += 1;
    ctx.chats.sessions_loading.clone().set(false);
    next
}

fn end_goose_login(ctx: &AppCtx) {
    ctx.goose_login.clone().set(false);
    ctx.goose_owner.clone().set(Owner::fresh());
    ctx.chats.sessions.clone().write().clear();
    ctx.chats.sessions_next.clone().set(None);
    ctx.chats.sessions_query.clone().write().clear();
    ctx.chats.chat.clone().set(ChatState::default());
    ctx.chats.chat_draft.clone().write().clear();
    ctx.chats.unsent_prompts.clone().write().clear();
    ctx.chats.goose_turns.clone().write().clear();
    ctx.chats.session_creations.clone().write().clear();
    ctx.chats.draft_sessions.clone().write().clear();
    ctx.chats.chat_drafts.clone().write().clear();
    ctx.chats.goose_picker_generations.clone().write().clear();
    ctx.chats.attachments.clone().write().clear();
    ctx.chats.usage.clone().set(None);
    ctx.chats.config_options.clone().write().clear();
    ctx.active_journal.clone().set(None);
    ctx.permission_journal.clone().write().clear();
    crate::attach::clear_picks(ctx, crate::attach::AttachTarget::Goose);
    crate::recipes::close(ctx);
    crate::skills::close(ctx);
    crate::scheduler::close(ctx);
    *ctx.scheduler.poll.clone().write() += 1;
    ctx.extensions.open.clone().set(None);
    ctx.extensions.setup.clone().set(None);
    ctx.extensions
        .sheet
        .clone()
        .set(crate::extensions::Sheet::Closed);
    ctx.extensions
        .screen
        .clone()
        .set(crate::extensions::Screen::List);
    forget_server_lists(ctx);
}

fn begin_connection_attempt(ctx: &AppCtx, draft: &Settings, choice: AccountChoice) -> RequestId {
    let changed = *ctx.goose_login.peek()
        && (choice != AccountChoice::Reconnect || !draft.same_goose_login(&ctx.settings.peek()));
    let attempt = invalidate_connection(ctx);
    if changed {
        end_goose_login(ctx);
    } else {
        let next = ctx.goose_owner.peek().reconnected();
        ctx.goose_owner.clone().set(next);
    }
    attempt
}

async fn dial(ctx: &AppCtx, draft: Settings, manual: bool, choice: AccountChoice) -> bool {
    let mut conn = ctx.conn;
    let mut client_slot = ctx.client;
    let mut want = ctx.want_connected;
    let attempt = begin_connection_attempt(ctx, &draft, choice);
    let cfg = match connect_config(&draft) {
        Ok(cfg) => cfg,
        Err(e) => {
            conn.set(ConnState::Failed(e));
            return false;
        }
    };

    conn.set(ConnState::Connecting);

    #[cfg(debug_assertions)]
    let t = crate::timing::start();
    let result = AcpClient::connect_tracked(&cfg).await;
    if *ctx.goose_attempt.peek() != attempt {
        if let Ok((stale, _, _)) = result {
            stale.close();
        }
        return false;
    }
    match result {
        Ok((client, events, info)) => {
            #[cfg(debug_assertions)]
            crate::timing::done("establish", t);
            if let Err(error) = ctx.bind_account(Backend::Goose, &draft, choice) {
                client.close();
                conn.set(ConnState::Failed(error));
                return false;
            }
            if manual {
                let mut settings = ctx.settings;
                let mut saved = settings.write();
                saved.server_url = draft.server_url;
                saved.secret_key = draft.secret_key;
                saved.fingerprint = draft.fingerprint;
                saved.working_dir = draft.working_dir;
            }
            ctx.goose_login.clone().set(true);
            client_slot.set(Some(client));
            want.set(true);
            forget_server_lists(ctx);
            let agent = if info.agent_version.is_empty() {
                info.agent_name
            } else {
                format!("{} {}", info.agent_name, info.agent_version)
            };
            conn.set(ConnState::Connected { agent });
            let ctx = *ctx;
            let owner = ctx.goose_owner.peek().clone();
            let drain = ReplayDrain::new(&ctx);
            spawn_forever(async move { pump_for(&ctx, events, &owner, drain).await });
            true
        }
        Err(e) => {
            #[cfg(debug_assertions)]
            crate::timing::done("establish.failed", t);
            conn.set(ConnState::Failed(e.to_string()));
            false
        }
    }
}

fn forget_server_lists(ctx: &AppCtx) {
    let (mut recipes, mut skills) = (ctx.recipes.list, ctx.skills.list);
    let (mut scheduler, mut extensions) = (ctx.scheduler.list, ctx.extensions.list);
    *recipes.write() = RemoteList::new();
    *skills.write() = RemoteList::new();
    *scheduler.write() = RemoteList::new();
    *extensions.write() = RemoteList::new();
    ctx.extensions.warnings.clone().write().clear();
    ctx.scheduler.history.clone().write().clear();
}

pub(crate) fn disconnect(ctx: &AppCtx) {
    let mut want = ctx.want_connected;
    want.set(false);
    invalidate_connection(ctx);
    end_goose_login(ctx);
    ctx.conn.clone().set(ConnState::Disconnected);
}

pub(super) struct ReplayDrain {
    requests: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<()>>,
    pending: Option<(usize, tokio::sync::oneshot::Sender<()>)>,
}

impl ReplayDrain {
    pub(super) fn new(ctx: &AppCtx) -> Self {
        let (tx, requests) = mpsc::unbounded_channel();
        ctx.chats.replay_drain.clone().set(Some(tx));
        Self {
            requests,
            pending: None,
        }
    }

    async fn next<T>(&mut self, events: &mut mpsc::Receiver<T>) -> Option<T> {
        loop {
            if let Some((remaining, done)) = self.pending.take() {
                if remaining > 0 {
                    self.pending = Some((remaining - 1, done));
                    return events.recv().await;
                }
                let _ = done.send(());
            }
            tokio::select! {
                biased;
                request = self.requests.recv() => {
                    self.pending = Some((events.len(),request?));
                }
                event = events.recv() => return event,
            }
        }
    }
}

pub(crate) async fn drain_replay(ctx: &AppCtx, owner: &Owner) {
    if !ctx.owns_goose(owner) {
        return;
    }
    let (tx, done) = tokio::sync::oneshot::channel();
    if ctx
        .chats
        .replay_drain
        .peek()
        .as_ref()
        .is_some_and(|requests| requests.send(tx).is_ok())
    {
        let _ = done.await;
    }
}

pub(super) async fn pump_for(
    ctx: &AppCtx,
    mut events: mpsc::Receiver<(AcpEvent, Option<PermissionToken>)>,
    owner: &Owner,
    mut drain: ReplayDrain,
) {
    while let Some((event, token)) = drain.next(&mut events).await {
        if !ctx.owns_goose(owner) {
            break;
        }
        match event {
            AcpEvent::Update { session_id, update } => {
                apply_update(ctx, &session_id, update);
            }
            AcpEvent::GooseUpdate { session_id, update } => {
                update_usage(ctx, &session_id, &update);
            }
            AcpEvent::Permission(request) => receive_permission(ctx, request, token),
            AcpEvent::RequestCancelled { request_id } => {
                finish_permission(ctx, &request_id, &Ok(()));
            }
            AcpEvent::Disconnected { reason, cause } => {
                handle_disconnect(ctx, owner, cause, &reason);
                break;
            }
        }
    }
}

fn update_usage(ctx: &AppCtx, session_id: &str, update: &Value) {
    if ctx.chats.chat.peek().session_id.as_deref() != Some(session_id)
        || update.get("sessionUpdate").and_then(Value::as_str) != Some("usage_update")
    {
        return;
    }
    let used = update.get("used").and_then(Value::as_u64);
    let limit = update.get("contextLimit").and_then(Value::as_u64);
    if let (Some(used), Some(limit)) = (used, limit) {
        let mut usage = ctx.chats.usage;
        usage.set(Some((used, limit)));
    }
}

fn handle_disconnect(ctx: &AppCtx, owner: &Owner, cause: DisconnectCause, reason: &str) {
    let superseded = cause == DisconnectCause::Local && *ctx.want_connected.peek();
    if !superseded {
        ctx.client.clone().set(None);
    }
    ctx.chats.chat.clone().write().running = false;
    ctx.chats.running_sessions.clone().write().clear();

    clear_after_disconnect(ctx, cause);
    if !superseded {
        if *ctx.want_connected.peek() {
            ctx.conn
                .clone()
                .set(ConnState::Failed(format!("Connection lost: {reason}")));
            let ctx = *ctx;
            let lost = owner.clone();
            spawn_forever(async move {
                if ctx.owns_goose(&lost) {
                    reconnect_loop(&ctx).await;
                }
            });
        } else {
            ctx.conn.clone().set(ConnState::Disconnected);
        }
    }
}

pub(super) async fn reconnect_loop(ctx: &AppCtx) {
    let mut ramp = [2u64, 4, 8, 15].into_iter();
    let mut expected = *ctx.goose_attempt.peek();
    loop {
        if !*ctx.want_connected.peek() || *ctx.goose_attempt.peek() != expected {
            return;
        }
        if ctx.conn.peek().is_connected() {
            return;
        }
        expected = expected.next();
        if connect_goose(ctx).await {
            let (session_id, cwd) = {
                let chat = ctx.chats.chat.peek();
                (chat.session_id.clone(), chat.cwd.clone())
            };
            if let Some(session_id) = session_id {
                reload_chat(ctx, session_id, cwd).await;
            }
            return;
        }
        tokio::time::sleep(Duration::from_secs(ramp.next().unwrap_or(30))).await;
    }
}
