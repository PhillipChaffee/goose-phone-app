pub(crate) mod cache;
pub(crate) mod catalogue;
pub(crate) mod chat_lifecycle;
mod events;
pub(crate) mod review;
mod target;

use cache::CodeCache;
#[cfg(test)]
pub(crate) use cache::{drain_cache_writes, CacheWriteResult};
use catalogue::{refresh_repos, BranchList, PickerStatus};
use review::{refresh_plane_pulls, DiffState, PullsState};

pub(crate) use chat_lifecycle::{send_code_prompt, stop_code_turn};
pub(crate) use target::{answer_code_permission, permission_target, CodeDecision};

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use opencode_client::{ChatMeta, CodeClient, CodeConfig, CodePermission, PermissionReport};
use serde_json::Value;

use crate::state::ownership::{is_current, AccountChoice, Backend, Owner, RequestId};
use crate::state::{show_toast, AppCtx, ChatItem, ConnState, Settings, Tab};

#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub screen: Signal<CodeScreen>,
    pub client: Signal<Option<CodeClient>>,
    pub owner: Signal<Owner>,
    pub connect_request: Signal<RequestId>,
    pub requests: Signal<CodeRequests>,
    pub conn: Signal<ConnState>,
    pub chats: Signal<Vec<ChatMeta>>,
    pub chats_loading: Signal<bool>,
    pub repos: Signal<Vec<opencode_client::RepoEntry>>,
    pub repos_status: Signal<PickerStatus>,
    pub models: Signal<Vec<opencode_client::ModelInfo>>,
    pub models_loading: Signal<bool>,
    pub agents: Signal<Vec<opencode_client::Agent>>,
    pub agents_from: Signal<String>,
    pub agents_loading: Signal<bool>,
    pub branches: Signal<BranchList>,
    pub chat: Signal<CodeChatState>,
    pub permissions: Signal<Vec<(String, CodePermission)>>,
    pub answered: Signal<HashSet<PermissionKey>>,
    pub cache: Signal<Option<Signal<CodeCache>>>,
    pub code_chat_generation: Signal<u64>,
    pub code_poll_generation: Signal<u64>,
    pub stream: Signal<Option<StreamKey>>,
    pub diff: Signal<DiffState>,
    pub pulls: Signal<PullsState>,
    pub diff_wrap: Signal<bool>,
    pub draft: Signal<String>,
    pub attachments: Signal<Vec<crate::attach::PendingAttachment>>,
    pub new_attachments: Signal<Vec<crate::attach::PendingAttachment>>,
}

pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        screen: use_signal(|| CodeScreen::ChatList),
        client: use_signal(|| None),
        owner: use_signal(Default::default),
        connect_request: use_signal(Default::default),
        requests: use_signal(Default::default),
        conn: use_signal(|| ConnState::Disconnected),
        chats: use_signal(Vec::new),
        chats_loading: use_signal(|| false),
        repos: use_signal(Vec::new),
        repos_status: use_signal(PickerStatus::default),
        models: use_signal(Vec::new),
        models_loading: use_signal(|| false),
        agents: use_signal(Vec::new),
        agents_from: use_signal(String::new),
        agents_loading: use_signal(|| false),
        branches: use_signal(BranchList::default),
        chat: use_signal(CodeChatState::default),
        permissions: use_signal(Vec::new),
        answered: use_signal(HashSet::new),
        cache: use_signal(|| None),
        code_chat_generation: use_signal(|| 0),
        code_poll_generation: use_signal(|| 0),
        stream: use_signal(|| None),
        diff: use_signal(DiffState::default),
        pulls: use_signal(PullsState::default),
        diff_wrap: use_signal(|| true),
        draft: use_signal(String::new),
        attachments: use_signal(Vec::new),
        new_attachments: use_signal(Vec::new),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodeScreen {
    ChatList,
    New,
    ChatDetail,
    Diff,
    Pulls,
}

pub(crate) const NEW_CONVERSATION: &str = "new";

#[derive(Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "loading, turn progress, delivery and explicit settings are independent"
)]
pub(crate) struct CodeChatState {
    pub chat_id: Option<String>,
    pub title: String,
    pub repo: String,
    pub branch: String,
    pub session_id: Option<String>,
    pub session_list_empty: bool,
    pub session_attempt: RequestId,
    pub items: Vec<ChatItem>,
    pub marks: Vec<(usize, i64)>,
    pub last_at: i64,
    pub part_index: HashMap<String, usize>,
    pub roles: HashMap<String, String>,
    pub turn_in_progress: bool,
    pub turn_id: RequestId,
    pub history_loaded: bool,
    pub needs_follow: bool,
    pub optimistic_index: Option<usize>,
    pub delivery_uncertain: bool,
    pub loading: bool,
    pub waking: bool,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub agent: Option<String>,
    pub agent_selected_by_user: bool,
    pub model_or_effort_selected_by_user: bool,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Read {
    Chats,
    Permissions,
    Models,
    Agents,
    Branches,
    DefaultModel,
    Pulls,
    AllPulls,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Creation {
    #[default]
    Ready,
    Pending,
    AwaitingList,
    Listed,
}

impl Creation {
    pub(crate) const fn can_start(self) -> bool {
        matches!(self, Self::Ready | Self::Listed)
    }
}

pub(crate) fn creation(ctx: &AppCtx) -> (Creation, RequestId) {
    let requests = ctx.code.requests.read();
    (requests.creation, requests.creation_attempt)
}

#[derive(Default)]
pub(crate) struct CodeRequests {
    turns: chat_lifecycle::Turns,
    stream_request: RequestId,
    permission_attempt: RequestId,
    pending_answers: HashMap<PermissionKey, RequestId>,
    creation: Creation,
    creation_attempt: RequestId,
    diff_request: RequestId,
    retired: tokio::sync::watch::Sender<()>,
    reads: HashMap<Read, tokio::sync::watch::Sender<RequestId>>,
    blocked: bool,
}

pub(crate) fn spawn_code(ctx: &AppCtx, task: impl std::future::Future<Output = ()> + 'static) {
    let mut retired = ctx.code.requests.peek().retired.subscribe();
    spawn_forever(async move {
        tokio::select! {
            biased;
            _ = retired.changed() => {}
            () = task => {}
        }
    });
}

async fn latest(ctx: &AppCtx, read: Read, task: impl std::future::Future<Output = ()>) {
    let mut superseded = {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        let sender = state.reads.entry(read).or_default();
        sender.send_modify(|id| *id = id.next());
        sender.subscribe()
    };
    tokio::select! {
        biased;
        _ = superseded.changed() => {}
        () = task => {}
    }
}

fn spawn_read(ctx: &AppCtx, read: Read, task: impl std::future::Future<Output = ()> + 'static) {
    let ctx = *ctx;
    spawn_code(&ctx, async move { latest(&ctx, read, task).await });
}

fn retire_manager(ctx: &AppCtx, changed: bool) {
    let owner = if changed {
        Owner::fresh()
    } else {
        ctx.code.owner.peek().reconnected()
    };
    ctx.code.owner.clone().set(owner);
    ctx.code.client.clone().set(None);
    ctx.code
        .code_chat_generation
        .clone()
        .with_mut(|id| *id = id.wrapping_add(1));
    ctx.code
        .code_poll_generation
        .clone()
        .with_mut(|id| *id = id.wrapping_add(1));
    if !changed {
        let requests = ctx.code.requests.peek();
        ctx.code
            .answered
            .clone()
            .write()
            .retain(|key| !requests.pending_answers.contains_key(key));
    }
    ctx.code.requests.clone().set(CodeRequests::default());
    ctx.code.stream.clone().set(None);
    ctx.code.chats_loading.clone().set(false);
    ctx.code.models_loading.clone().set(false);
    ctx.code.agents_loading.clone().set(false);
    ctx.code.repos_status.clone().set(PickerStatus::Idle);
    if !changed {
        ctx.code.diff.clone().write().interrupt_refresh();
        if ctx.code.branches.peek().status == PickerStatus::Loading {
            ctx.code.branches.clone().set(BranchList::default());
        }
        return;
    }
    ctx.code.cache.clone().set(None);
    crate::attach::clear_picks(ctx, crate::attach::AttachTarget::Code);
    ctx.code.screen.clone().set(CodeScreen::ChatList);
    ctx.code.chats.clone().set(Vec::new());
    ctx.code.repos.clone().set(Vec::new());
    ctx.code.models.clone().set(Vec::new());
    ctx.code.agents.clone().set(Vec::new());
    ctx.code.agents_from.clone().set(String::new());
    ctx.code.branches.clone().set(BranchList::default());
    ctx.code.chat.clone().set(CodeChatState::default());
    ctx.code.permissions.clone().set(Vec::new());
    ctx.code.answered.clone().set(HashSet::new());
    ctx.code.diff.clone().set(DiffState::default());
    ctx.code.pulls.clone().set(PullsState::default());
    ctx.code.draft.clone().set(String::new());
    ctx.code.attachments.clone().set(Vec::new());
    ctx.code.new_attachments.clone().set(Vec::new());
}

pub(crate) fn needs_code_settings(ctx: &AppCtx) -> bool {
    ctx.code.requests.peek().blocked
}

pub(crate) async fn connect_code(ctx: &AppCtx) -> bool {
    if needs_code_settings(ctx) || matches!(*ctx.code.conn.peek(), ConnState::Connecting) {
        return false;
    }
    let settings = ctx.settings.peek().clone();
    connect_manager(ctx, &settings, false, AccountChoice::Reconnect, || {}).await
}

pub(crate) async fn replace_code(
    ctx: &AppCtx,
    draft: &Settings,
    choice: AccountChoice,
    on_bound: impl FnOnce(),
) -> bool {
    let changed = choice != AccountChoice::Reconnect || {
        let saved = ctx.settings.peek();
        saved.code_server_url != draft.code_server_url || saved.code_password != draft.code_password
    };
    if draft.code_server_url.is_empty() && draft.code_password.is_empty() {
        let next = ctx.code.connect_request.peek().next();
        ctx.code.connect_request.clone().set(next);
        retire_manager(ctx, true);
        ctx.code.conn.clone().set(ConnState::Disconnected);
        let mut settings = ctx.settings;
        let mut saved = settings.write();
        saved.code_server_url.clear();
        saved.code_password.clear();
        return true;
    }
    if !changed && ctx.code.client.peek().is_some() {
        return true;
    }
    let connected = connect_manager(ctx, draft, changed, choice, on_bound).await;
    if connected {
        start_code_poll(ctx);
    }
    connected
}

async fn connect_manager(
    ctx: &AppCtx,
    draft: &Settings,
    changed: bool,
    choice: AccountChoice,
    on_bound: impl FnOnce(),
) -> bool {
    let attempt = ctx.code.connect_request.peek().next();
    ctx.code.connect_request.clone().set(attempt);
    let replacing = changed
        && (!ctx.settings.peek().code_server_url.is_empty()
            || ctx.code.client.peek().is_some()
            || ctx.code.cache.peek().is_some()
            || matches!(*ctx.code.conn.peek(), ConnState::Connecting));
    retire_manager(ctx, replacing);
    let owner = ctx.code.owner.peek().clone();
    let mut conn = ctx.code.conn;
    conn.set(ConnState::Connecting);
    let result = async {
        let client = CodeClient::new(&CodeConfig {
            base_url: draft.code_server_url.clone(),
            password: draft.code_password.clone(),
        })?;
        let health = client.health().await?;
        Ok::<_, opencode_client::CodeError>((client, health))
    }
    .await;
    if *ctx.code.connect_request.peek() != attempt {
        return false;
    }
    let (client, health) = match result {
        Ok(pair) => pair,
        Err(error) => {
            ctx.code.requests.clone().write().blocked = changed;
            conn.set(ConnState::Failed(error.to_string()));
            return false;
        }
    };
    if let Err(reason) = ctx.bind_account(Backend::Code, draft, choice) {
        ctx.code.requests.clone().write().blocked = true;
        conn.set(ConnState::Failed(reason));
        return false;
    }
    if changed {
        let mut settings = ctx.settings;
        let mut saved = settings.write();
        saved.code_server_url.clone_from(&draft.code_server_url);
        saved.code_password.clone_from(&draft.code_password);
    }
    ctx.code.client.clone().set(Some(client));
    let active = health.get("active").and_then(Value::as_u64).unwrap_or(0);
    conn.set(ConnState::Connected {
        agent: format!("code agents ({active} active)"),
    });
    ctx.code.repos_status.clone().set(PickerStatus::Loading);
    on_bound();
    refresh_code_chats(ctx).await;
    if !is_current(&ctx.code.owner.peek(), &owner) {
        return false;
    }
    refresh_repos(ctx).await;
    if !is_current(&ctx.code.owner.peek(), &owner) {
        return false;
    }
    refresh_code_permissions(ctx).await;
    is_current(&ctx.code.owner.peek(), &owner)
}

pub(crate) async fn refresh_code_chats(ctx: &AppCtx) {
    latest(ctx, Read::Chats, async {
        let Some(client) = ctx.code.client.peek().clone() else {
            return;
        };
        let mut chats = ctx.code.chats;
        let mut loading = ctx.code.chats_loading;
        loading.set(true);
        match client.chats().await {
            Ok(list) => {
                chats.set(list);
                if ctx.code.requests.peek().creation == Creation::AwaitingList {
                    ctx.code.requests.clone().write().creation = Creation::Listed;
                    show_toast(ctx, "Creation uncertain. Check the session list before starting another session.");
                }
            }
            Err(_) if ctx.code.requests.peek().creation == Creation::AwaitingList => {
                show_toast(ctx, "Creation uncertain. Refresh the session list before trying again.");
            }
            Err(e) => show_toast(ctx, format!("Failed to list code chats: {e}")),
        }
        loading.set(false);
        refresh_plane_pulls(ctx);
    })
    .await;
}

pub(crate) async fn refresh_code_permissions(ctx: &AppCtx) {
    latest(ctx, Read::Permissions, async {
        let Some(client) = ctx.code.client.peek().clone() else {
            return;
        };
        let Ok(report) = client.pending_permissions().await else {
            return;
        };
        let streaming = ctx.code.stream.peek();
        let mut queue = ctx.code.permissions;
        let mut answered = ctx.code.answered;
        merge_permission_report(
            &mut queue.write(),
            &mut answered.write(),
            &report,
            streaming.as_ref().map(|key| key.chat.0.as_str()),
        );
        ctx.code
            .requests
            .clone()
            .write()
            .pending_answers
            .retain(|key, _| answered.peek().contains(key));
    })
    .await;
}

#[derive(Clone, Eq, Hash, PartialEq)]
pub(crate) struct PermissionKey {
    chat: String,
    session_id: String,
    id: String,
}

impl PermissionKey {
    fn new(chat: &str, ask: &CodePermission) -> Self {
        Self {
            chat: chat.to_owned(),
            session_id: ask.session_id.clone(),
            id: ask.id.clone(),
        }
    }

    fn matches(&self, chat: &str, ask: &CodePermission) -> bool {
        self.chat == chat && self.session_id == ask.session_id && self.id == ask.id
    }
}

fn merge_permission_report(
    queue: &mut Vec<(String, CodePermission)>,
    answered: &mut HashSet<PermissionKey>,
    report: &PermissionReport,
    streaming: Option<&str>,
) {
    let speaks_for =
        |chat: &str| streaming != Some(chat) && !report.unreachable.iter().any(|c| c == chat);
    let listed = |key: &PermissionKey| {
        report
            .permissions
            .iter()
            .any(|a| key.matches(&a.chat_id, &a.permission))
    };

    queue.retain(|(chat, p)| !speaks_for(chat) || listed(&PermissionKey::new(chat, p)));
    answered.retain(|key| !speaks_for(&key.chat) || listed(key));

    for ask in &report.permissions {
        let (chat, perm) = (&ask.chat_id, &ask.permission);
        if chat.is_empty() || perm.id.is_empty() || streaming == Some(chat.as_str()) {
            continue;
        }
        let key = PermissionKey::new(chat, perm);
        if answered.contains(&key) {
            continue;
        }
        if queue.iter().any(|(c, p)| key.matches(c, p)) {
            continue;
        }
        queue.push((chat.clone(), perm.clone()));
    }
}

pub(crate) fn start_code_poll(ctx: &AppCtx) {
    let mut generation = ctx.code.code_poll_generation;
    let mine = generation.peek().wrapping_add(1);
    generation.set(mine);
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            match poll_tick(
                mine,
                *ctx.code.code_poll_generation.peek(),
                *ctx.tab.peek(),
                ctx.code.client.peek().is_some(),
            ) {
                Tick::Retire => return,
                Tick::Idle => continue,
                Tick::Fetch => {}
            }
            refresh_code_chats(&ctx).await;
            refresh_code_permissions(&ctx).await;
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tick {
    Retire,
    Idle,
    Fetch,
}

const fn poll_tick(mine: u64, current: u64, tab: Tab, connected: bool) -> Tick {
    if current != mine {
        Tick::Retire
    } else if !matches!(tab, Tab::Code) || !connected {
        Tick::Idle
    } else {
        Tick::Fetch
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct StreamKey {
    owner: Owner,
    chat: target::CodeChatId,
    request: RequestId,
}

impl StreamKey {
    fn begin(ctx: &AppCtx, chat: target::CodeChatId) -> Self {
        let request = ctx.code.requests.peek().stream_request.next();
        ctx.code.requests.clone().write().stream_request = request;
        ctx.code.stream.clone().set(None);
        Self {
            owner: ctx.code.owner.peek().clone(),
            chat,
            request,
        }
    }

    fn current(&self, ctx: &AppCtx) -> bool {
        is_current(&ctx.code.owner.peek(), &self.owner)
            && ctx.code.requests.peek().stream_request == self.request
            && ctx.code.chat.peek().chat_id.as_ref() == Some(&self.chat.0)
    }
}

pub(crate) fn ask_label(perm: &CodePermission) -> String {
    if perm.title.is_empty() {
        perm.kind.clone()
    } else {
        perm.title.clone()
    }
}

pub(crate) fn open_chat_has_ask(ctx: &AppCtx) -> bool {
    if *ctx.tab.peek() != Tab::Code {
        return false;
    }
    if !matches!(
        *ctx.code.screen.peek(),
        CodeScreen::ChatDetail | CodeScreen::Diff
    ) {
        return false;
    }
    let Some(open) = ctx.code.chat.peek().chat_id.clone() else {
        return false;
    };
    ctx.code
        .permissions
        .read()
        .iter()
        .any(|(cid, _)| *cid == open)
}

pub(crate) fn status_label(
    meta: &ChatMeta,
    running_turn: bool,
    waiting: bool,
) -> (&'static str, String) {
    if waiting {
        return ("dot wait", "waiting on you".to_string());
    }
    match (meta.status.as_str(), running_turn) {
        ("running", true) => ("dot busy", "working".to_string()),
        ("running", false) => ("dot on", "idle".to_string()),
        ("stopped" | "absent", _) => ("dot off", "asleep".to_string()),
        (other, _) => ("dot err", other.to_string()),
    }
}

#[cfg(test)]
mod tests;
