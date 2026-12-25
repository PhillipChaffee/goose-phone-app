//! Code tab: state + logic for code-agent chats — per-chat `OpenCode`
//! containers on the brain, fronted by the session manager
//! (personal-ai-setup `docs/code-agents.md`; this repo issue #2).
//!
//! Shape mirrors the Home tab (`src/state/mod.rs`): signals on `AppCtx`, long-lived
//! work on the root scope via `spawn_forever`, and the same `ChatItem`
//! transcript model so the chat renderer is shared. The differences that
//! matter:
//!   - transport is HTTP + SSE (via `opencode-client`), not ACP/WebSocket
//!   - opening a stopped chat renders the on-device cache instantly, then
//!     reconciles against the server once the container is awake (the
//!     server copy is authoritative)
//!   - permission asks arrive as events and are answered over HTTP with
//!     `once` / `always` / `reject`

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

/// Signal handles for Code.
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
    /// The chat servers' model catalogue — names, context windows and
    /// thinking-effort tiers. Fetched once, on the first open of a picker that
    /// needs it, and kept for the app's whole run. The new-session screen has
    /// no chat of its own, so it borrows a running one to ask
    /// (`catalogue::catalogue_donor`).
    pub models: Signal<Vec<opencode_client::ModelInfo>>,
    pub models_loading: Signal<bool>,
    /// The open chat's agents — what the composer's mode chip picks between,
    /// and what its label is resolved out of.
    ///
    /// Fetched quietly as part of opening a chat, because a chip that names
    /// the mode has to be told what the modes are; the tap on the chip is a
    /// loud retry for the case where that failed. Dropped when another chat is
    /// opened, because a repository can define agents of its own.
    pub agents: Signal<Vec<opencode_client::Agent>>,
    /// The id of the chat whose container answered `code.agents`, or empty.
    ///
    /// The list is a *repository's* as much as a server's, so "some list is
    /// already here" is not the same question as "the right list is here". The
    /// new-session screen is where the difference shows: it borrows a
    /// container to ask, and without this it would keep showing the agents of
    /// whichever chat was last opened however many times its repo pill moved.
    pub agents_from: Signal<String>,
    pub agents_loading: Signal<bool>,
    /// The branches of the repo the new-session screen is pointed at.
    /// Answered by the manager from GitHub with its own credential, so it
    /// wakes no container — the same plane `code.pulls` is fetched on.
    pub branches: Signal<BranchList>,
    pub chat: Signal<CodeChatState>,
    /// Pending permission asks from code chats, tagged by chat id. A separate
    /// queue from `chats.goose_pending_permissions` by construction: goose and `OpenCode` ids can
    /// never collide or be cross-answered.
    ///
    /// The open chat's asks arrive on its event stream; every other chat's
    /// come from the manager's aggregate over running containers
    /// (`crate::code::refresh_code_permissions`).
    pub permissions: Signal<Vec<(String, CodePermission)>>,
    /// Requests answered locally or remotely, kept until the
    /// server stops reporting them as pending.
    ///
    /// The aggregate is a snapshot: one taken a moment before a reply landed
    /// still lists the ask, and merging it would put the panel back under the
    /// thumb that just dismissed it. A tombstone that clears itself when the
    /// server agrees is the smallest thing that cannot get stuck — and a
    /// reply that *fails* removes its own, so an ask still blocking the agent
    /// comes back rather than being hidden by a lie.
    pub answered: Signal<HashSet<PermissionKey>>,
    /// On-device transcript cache — instant open while a chat's container
    /// wakes, read-only offline. Server history stays authoritative.
    pub cache: Signal<Option<Signal<CodeCache>>>,
    /// Bumped whenever a different code chat is opened; stale SSE pumps
    /// observe the change and exit.
    ///
    /// Not the list poll's business, and it used to be: reading this on the
    /// ten-second tick meant the first tap on any row retired the loop that
    /// carries the pending-ask aggregate, and nothing ever started another.
    /// The poll has `code.code_poll_generation` for that.
    pub code_chat_generation: Signal<u64>,
    /// Generation of the chat-list poll loop. A loop retires when a newer one
    /// takes its place, and for no other reason.
    pub code_poll_generation: Signal<u64>,
    /// The chat whose SSE stream is pumping events into the app, if any.
    ///
    /// Which is not the same question as "which chat is open": `code.chat`
    /// keeps its chat id after you back out to the list, and a stream can die
    /// for good while it does. This says who is genuinely speaking for a
    /// chat, and so who the manager's aggregate must not overrule — and, the
    /// moment the stream ends, must take back over
    /// (`crate::code::merge_permission_report`).
    pub stream: Signal<Option<StreamKey>>,
    /// The review screen's state for the open chat. Deliberately not a field
    /// on `CodeChatState`: the chat screen clones its whole state on every
    /// keystroke, and parsed whole-file patches are the largest thing this
    /// tab holds.
    pub diff: Signal<DiffState>,
    /// The pull-request screen's state for the open chat: what this chat's
    /// branch has open on GitHub. Fetched on chat open — the route is the
    /// manager's own GitHub call and never reaches the container, so unlike
    /// the diff it costs nothing and does not wait for a wake.
    pub pulls: Signal<PullsState>,
    /// Review screen: soft-wrap long code lines (the default) or scroll them
    /// horizontally. One switch for the whole screen rather than one per
    /// file, so flipping it does not leave a handful of independent scroll
    /// offsets to chase. Session-scoped on purpose — it is an escape hatch
    /// for a particular diff, not a setting.
    pub diff_wrap: Signal<bool>,
    /// What is typed in the code composer but not yet sent.
    ///
    /// Not component-local, because the review screen is a screen: opening it
    /// unmounts `CodeChatView` and a `use_signal` draft dies with the scope.
    /// The one workflow the review screen exists for — type a correction, go
    /// check what the agent actually changed, come back and send — was the
    /// one that silently lost what you had written.
    pub draft: Signal<String>,
    /// Files picked in the code composer and not yet sent. Separate from
    /// `chats.attachments` for the same reason `code.draft` is separate from the
    /// goose draft: they are different conversations.
    pub attachments: Signal<Vec<crate::attach::PendingAttachment>>,
    /// Files picked on the new-session composer and not yet sent.
    ///
    /// Its own tray for the same reason it has its own conversation key
    /// (`crate::code::NEW_CONVERSATION`): the session it belongs to does not
    /// exist yet, and `code.attachments` belongs to whichever chat was last
    /// opened. Sharing one Vec put a photo picked in that chat into the tray
    /// of a new session pointed at a different repo — and, sent, into its
    /// first prompt. `conversation_key` only ever gated the *arrival* of a
    /// pick; what a tray already holds needed the same line drawn through it.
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
    /// Reviewing the session's changes. Its own screen rather than a panel in
    /// the transcript: the thing being reviewed is a whole working tree, and
    /// a review has its own navigation, its own chrome and its own state.
    Diff,
    /// The pull requests this chat's branch has produced.
    Pulls,
}

/// The conversation key the new-session composer's attachments belong to.
///
/// `conversation_key` normally answers with the open chat's id, and on this
/// screen there is no open chat — the last one you visited is still in
/// `code.chat`, and its id would make a photo picked here land in it. It also
/// selects the tray those picks sit in (`crate::attach::tray_of`), which is
/// the half that keeps the two composers' held files apart rather than only
/// their arriving ones.
///
/// It cannot collide with a real chat: the manager names one
/// `{repo}-{6 hex}`, so every id it issues carries a suffix.
pub(crate) const NEW_CONVERSATION: &str = "new";

/// Everything the code chat screen renders.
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
    /// The chat's primary `OpenCode` session (created lazily on first prompt).
    pub session_id: Option<String>,
    /// Only an authoritative empty list permits one creation attempt.
    /// A lost or invalid reply can still mean the server created a session.
    pub session_list_empty: bool,
    pub session_attempt: RequestId,
    pub items: Vec<ChatItem>,
    /// See `ChatState::marks` — same purpose, and the same reason it is not
    /// an item: `part_index` below indexes into `items`.
    pub marks: Vec<(usize, i64)>,
    pub last_at: i64,
    /// part id -> index into `items`, for folding streamed part updates.
    pub part_index: HashMap<String, usize>,
    /// message id -> role, learned from history + `message.updated` events.
    pub roles: HashMap<String, String>,
    pub turn_in_progress: bool,
    pub turn_id: RequestId,
    pub history_loaded: bool,
    pub needs_follow: bool,
    pub optimistic_index: Option<usize>,
    pub delivery_uncertain: bool,
    pub loading: bool,
    /// Container is booting; the transcript shown is the on-device cache.
    pub waking: bool,
    /// What the next turn will run on, as `provider/model`. Seeded from the
    /// chat's own record, replaced by the server's session record once the
    /// container is awake, and by the settings sheet when the user picks.
    pub model: Option<String>,
    /// Thinking-effort tier for the next turn (`OpenCode` calls it a
    /// variant). `None` means the model's own default.
    pub effort: Option<String>,
    /// An absent mode falls back to the server's agent list.
    pub agent: Option<String>,
    /// On reconnect a local choice takes precedence over the last turn's mode.
    pub agent_selected_by_user: bool,
    /// The reader picked `model`/`effort` in the settings sheet, as opposed
    /// to them being seeded from the chat record.
    ///
    /// This cannot be recovered from `Option`: a chat created with a named
    /// model arrives with `model` already `Some`, so "has a value" and "the
    /// reader chose it" are different questions. Answering the second with
    /// the first makes the server's session record permanently unadoptable —
    /// the sheet then shows the create-time model forever, and the next turn
    /// writes it back over whatever the reader actually chose.
    pub model_or_effort_selected_by_user: bool,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ------------------------------------------------------------- connection

/// Independent reads can finish in any order. A second read of the same
/// resource supersedes the previous one, including its loading indicator.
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
    /// A gateway failure or an unreadable success may leave a live workspace.
    /// Only a fresh manager listing can let the user check before retrying.
    AwaitingList,
    /// The phone composer covers the session list, so show it in the form.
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

/// The connection owns root tasks even while their screen is unmounted.
/// Dropping its senders wakes a sleeping poll or idle event stream. Biased
/// selection also discards replies already ready on the replacement tick.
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
        // Retiring the connection cancels the POST or its check. The next
        // report must be free to show an ask still waiting on that manager.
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
        // Retiring the connection cancels its tasks before their reply handlers run.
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

/// A failed replacement leaves the saved settings intact. The automatic
/// connection path must not silently dial those old settings.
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
    // The choice has already taken effect even if a refresh later stalls.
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
        // Kicked, not awaited: the sweep is up to twenty-four round trips to
        // GitHub and nothing on the screen should hold a spinner for them. It is
        // called from here rather than from the poll so that the pull gesture and
        // ⌘R drive it too — `viewport::refresh_named`'s "code" arm is this
        // function — and its own floor decides whether it does anything.
        refresh_plane_pulls(ctx);
    })
    .await;
}

/// Fold the manager's aggregate of pending asks into the queue, so a chat you
/// have not opened can say that it is blocked waiting on you.
///
/// One request to the manager, never one per chat: `/chat/<id>/…` goes
/// through the transparent proxy and wakes a stopped container, so walking
/// the list would keep every container alive and defeat the idle spin-down.
/// The manager asks only the containers that are already running, which is
/// not a compromise — a container that is down has no live turn to park.
pub(crate) async fn refresh_code_permissions(ctx: &AppCtx) {
    latest(ctx, Read::Permissions, async {
        let Some(client) = ctx.code.client.peek().clone() else {
            return;
        };
        // Silent on failure, deliberately: this runs on a timer, and a manager
        // too old to have the route would otherwise raise a toast every ten
        // seconds about a feature the reader cannot act on. The queue keeps
        // whatever it had — which is also why a body the client cannot parse is
        // an error rather than an empty report: read as one, it would mean
        // "nothing is waiting on you anywhere" and clear every card on the list.
        let Ok(report) = client.pending_permissions().await else {
            return;
        };
        // The chat with a live event stream, which is not the same as the chat
        // that was opened last — see `stream_events`.
        let streaming = ctx.code.stream.peek();
        let mut queue = ctx.code.permissions;
        let mut answered = ctx.code.answered;
        merge_permission_report(
            &mut queue.write(),
            &mut answered.write(),
            &report,
            streaming.as_ref().map(|key| key.chat.0.as_str()),
        );
        // A reachable snapshot can also confirm expiry while a reply is in flight.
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

/// Reconcile a snapshot of what is pending server-side with what is queued.
///
/// The snapshot is authoritative for every chat it can speak for, which is
/// every chat except two. The chat with a **live event stream** is left to
/// it: that stream is both faster and ordered, and a snapshot taken before an
/// ask arrived would otherwise blink it out of the modal for a poll interval.
/// *Live* is the load-bearing word. This used to read "the chat that is
/// open", taken from `code.chat`, which is never cleared — so the last chat
/// you visited was excluded for the rest of the session, including after its
/// stream had died and left nothing else to speak for it. The chat most
/// likely to be blocked was the one chat the aggregate was forbidden to
/// report. A chat the manager lists as **unreachable** is one whose container
/// did not answer, which is not the same as a container with nothing pending
/// — dropping its ask on that would be inventing an answer.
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
    // A tombstone outlives its usefulness the moment the server stops
    // reporting the ask it was hiding; keeping it would be a slow leak, and
    // an id reused by a rebuilt container would be silently swallowed.
    answered.retain(|key| !speaks_for(&key.chat) || listed(key));

    for ask in &report.permissions {
        let (chat, perm) = (&ask.chat_id, &ask.permission);
        // An ask with no chat cannot be answered — replying needs the chat in
        // the path — and one with no id cannot be told apart from the next.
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

/// Keep the chat list fresh while the Code tab is visible. One loop at a
/// time; a tab switch away lets it park (cheap no-op ticks).
///
/// The pending-ask aggregate rides the same tick rather than getting a timer
/// of its own: it is the other half of "what is this list doing right now",
/// and two loops on the same cadence would only mean two ways for the list to
/// be internally inconsistent.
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

/// What a poll tick does when it wakes up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tick {
    /// A newer loop has taken this one's place.
    Retire,
    /// Nothing to ask for from here — sleep again.
    Idle,
    /// Refresh the rows and the asks.
    Fetch,
}

/// A poll loop retires for a newer poll loop, and for nothing else.
///
/// Spelled out as a function so the one input it must not have is visibly
/// absent from the signature. It used to read `code.code_chat_generation`, which counts chat
/// *opens* — so the first tap on any row retired the loop, and neither caller
/// of `start_code_poll` can fire twice (both are gated on a connection that
/// is made once). From that tap on, the aggregate was fetched only by a pull
/// or a restart, and a chat that blocked on a permission afterwards was back
/// to looking exactly like a chat with nothing to do.
const fn poll_tick(mine: u64, current: u64, tab: Tab, connected: bool) -> Tick {
    if current != mine {
        Tick::Retire
    } else if !matches!(tab, Tab::Code) || !connected {
        Tick::Idle
    } else {
        Tick::Fetch
    }
}

// ------------------------------------------------------------ open / fold

/// Reopening the same chat and reconnecting its container both supersede
/// outstanding reads, even if the manager and chat ID are unchanged.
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
        // The aggregate covers this chat until the new pump takes over.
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

/// What an ask is called: its title, or the tool kind when it has none.
pub(crate) fn ask_label(perm: &CodePermission) -> String {
    if perm.title.is_empty() {
        perm.kind.clone()
    } else {
        perm.title.clone()
    }
}

/// Whether the chat you are reading has an ask outstanding.
///
/// That one belongs to the modal, which is how a permission has always been
/// answered from inside a conversation. Every other chat's belongs to its
/// card in the list — a modal thrown over the screen about a chat you are not
/// in is the aggregate shouting rather than reporting.
///
/// "Reading", not "opened last": `code.chat` keeps its chat id when you back
/// out to the list, and the aggregate now speaks for a chat whose stream has
/// ended, so asking `code.chat` alone would throw the modal over the very
/// list whose card is already showing that ask with the same two answers on
/// it.
pub(crate) fn open_chat_has_ask(ctx: &AppCtx) -> bool {
    // peek throughout, read on the queue: this decides whether the root
    // renders the modal, and subscribing to `code.chat` would re-run the
    // whole app on every streamed token. The screen and the tab are safe to
    // peek because the root already reads both to pick what to render.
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

/// Human label for a chat's lifecycle status in the list.
///
/// An outstanding ask outranks every container status, because it is both the
/// more specific fact and the more recent one. `running_turn` is only ever
/// true for the chat the app has open — nothing in the manager's index says
/// whether a container is mid-turn — so a chat parked on a permission fell to
/// `("running", false)` and reported itself **idle**, in the line directly
/// above its own "Approve or deny …" panel. A card cannot hold both those
/// statements at once, and the aggregate is the one that knows.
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
