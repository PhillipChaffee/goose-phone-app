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

mod target;

pub(crate) use target::{
    answer_code_permission, permission_target, send_code_prompt, stop_code_turn, CodeDecision,
};

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use opencode_client::{
    ChatMeta, Checks, CodeClient, CodeConfig, CodeEvent, CodePermission, FileDiff, MergeOutcome,
    MessageWithParts, Part, PermissionReport, PullRequest, PullState,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::diff::{DiffLine, Gap};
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
    /// (`crate::code::catalogue_donor`).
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
    /// The poll has `code.poll` for that.
    pub epoch: Signal<u64>,
    /// Generation of the chat-list poll loop. A loop retires when a newer one
    /// takes its place, and for no other reason.
    pub poll: Signal<u64>,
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
        screen: use_signal(|| CodeScreen::List),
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
        epoch: use_signal(|| 0),
        poll: use_signal(|| 0),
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
    List,
    New,
    Chat,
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

/// A successful empty answer is distinct from a manager missing the route.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PickerStatus {
    #[default]
    Idle,
    Loading,
    Loaded,
    Unsupported,
    Failed,
}

impl PickerStatus {
    const fn failure(error: &opencode_client::CodeError) -> Self {
        match error {
            opencode_client::CodeError::Status {
                status: 404 | 405, ..
            } => Self::Unsupported,
            _ => Self::Failed,
        }
    }
}

/// A repo's branches, for the new-session screen's base-branch pill.
///
/// It carries the repo it was fetched for. A read takes a round trip and the
/// repo pill is one tap away, so an answer that arrives after the reader has
/// moved on is for a different repo — and showing it would offer branches
/// that do not exist on the one now selected.
#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) struct BranchList {
    pub repo: String,
    /// The repo's own default, marked `Default` in the picker and what the
    /// pill seeds itself from. `None` when GitHub would not say, which the
    /// manager reports rather than failing the whole list over.
    pub default: Option<String>,
    pub names: Vec<String>,
    /// The manager stopped paging before the end (500 branches). Carried so
    /// the picker can say the list is short rather than let it look complete —
    /// with a filter over it, "Nothing matches" about a branch that exists is
    /// the wrong answer to give silently.
    pub truncated: bool,
    pub status: PickerStatus,
}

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

/// The review screen's state for the open chat.
///
/// A signal of its own rather than a field on `CodeChatState`, because the
/// chat screen re-renders on every keystroke in the composer and reads its
/// state by cloning it. A whole-file patch parsed into lines is by far the
/// largest thing this tab holds, and the transcript has no use for it.
#[derive(Clone, PartialEq, Default)]
pub(crate) struct DiffState {
    /// An empty success answers the Diff chip's question. No answer yet
    /// must leave the chip available, including after a failed first read.
    pub last_good: Option<Vec<DiffFile>>,
    pub status: DiffStatus,
    /// Per-file review state, keyed by path.
    pub view: HashMap<String, FileView>,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) enum DiffStatus {
    #[default]
    Initial,
    Loading,
    Ready,
    Refreshing,
    Failed(String),
}

/// One file, parsed once at fetch time rather than on every render — the
/// patch carries the whole file, so this is the expensive part.
#[derive(Clone, PartialEq)]
pub(crate) struct DiffFile {
    pub info: FileDiff,
    /// Fingerprint of `info.patch`; what "reviewed" is pinned to.
    pub fingerprint: u64,
    pub lines: Vec<DiffLine>,
    pub gaps: Vec<Gap>,
}

impl From<FileDiff> for DiffFile {
    fn from(info: FileDiff) -> Self {
        let lines = crate::diff::parse(&info.patch);
        Self {
            fingerprint: crate::diff::fingerprint(&info.patch),
            gaps: crate::diff::gaps(&lines),
            lines,
            info,
        }
    }
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct FileView {
    /// Card expanded. `None` means "follow `reviewed_fingerprint`" — marking a file read
    /// folds it away, which is what stops a long diff making you scroll past
    /// work you have finished with, while an explicit value keeps the two
    /// decoupled so a read file can be reopened without unmarking it.
    pub open: Option<bool>,
    /// The patch fingerprint that was marked reviewed, if any.
    pub reviewed_fingerprint: Option<u64>,
    /// Gap `start` -> lines revealed out of it.
    pub expanded: HashMap<usize, usize>,
    /// A deleted file's removed lines have been asked for.
    pub show_removed: bool,
}

impl DiffState {
    pub(crate) fn files(&self) -> &[DiffFile] {
        self.last_good.as_deref().unwrap_or_default()
    }

    fn interrupt_refresh(&mut self) {
        if matches!(self.status, DiffStatus::Loading | DiffStatus::Refreshing) {
            self.status = DiffStatus::Failed("Reading changes was interrupted.".to_owned());
        }
    }

    fn apply_files(&mut self, files: Vec<FileDiff>) {
        self.view = marks_to_view(&self.marks());
        self.last_good = Some(files.into_iter().map(DiffFile::from).collect());
        self.status = DiffStatus::Ready;
    }

    pub(crate) fn is_reviewed(&self, file: &DiffFile) -> bool {
        self.view
            .get(&file.info.file)
            .and_then(|v| v.reviewed_fingerprint)
            == Some(file.fingerprint)
    }

    pub(crate) fn is_open(&self, file: &DiffFile) -> bool {
        self.view
            .get(&file.info.file)
            .and_then(|v| v.open)
            .unwrap_or_else(|| !self.is_reviewed(file))
    }

    pub(crate) fn reviewed_file_count(&self) -> usize {
        self.files().iter().filter(|f| self.is_reviewed(f)).count()
    }

    /// (added, removed) across every file in the diff.
    pub(crate) fn totals(&self) -> (u32, u32) {
        self.files().iter().fold((0, 0), |(a, d), f| {
            (
                a.saturating_add(f.info.additions),
                d.saturating_add(f.info.deletions),
            )
        })
    }

    /// path -> the fingerprint marked reviewed, for persistence.
    fn marks(&self) -> HashMap<String, u64> {
        self.view
            .iter()
            .filter_map(|(path, v)| v.reviewed_fingerprint.map(|hash| (path.clone(), hash)))
            .collect()
    }
}

/// Rebuild per-file review state from marks alone.
///
/// Everything in `FileView` except `reviewed_fingerprint` is positional — an expanded gap is
/// an index into the patch that was parsed — so a fresh payload has to start
/// from the marks and nothing else. `reviewed_fingerprint` survives because it carries the
/// fingerprint it was taken against and can check itself.
fn marks_to_view(marks: &HashMap<String, u64>) -> HashMap<String, FileView> {
    marks
        .iter()
        .map(|(path, hash)| {
            (
                path.clone(),
                FileView {
                    reviewed_fingerprint: Some(*hash),
                    ..FileView::default()
                },
            )
        })
        .collect()
}

/// The pull-request screen's state for the open chat, plus the plane-wide
/// index every row in the list reads (issue #84).
///
/// A signal of its own, for the same reason `DiffState` is one: the chat
/// screen re-renders on every keystroke and reads its state by cloning it,
/// and this list belongs to a different plane entirely — the manager's
/// GitHub calls, not the chat's container.
///
/// Two halves with two lifetimes, and they must not be cleared together:
/// `pulls`/`loading`/`loaded`/`error`/`merging` belong to whichever chat is
/// open and are dropped when a different one is, while `by_chat` and `swept`
/// belong to the plane and survive every open. `open_code_chat` says so where
/// it does the reset.
#[derive(Clone, PartialEq, Eq, Default)]
pub(crate) struct PullsState {
    /// Only the pull requests off this chat's branch; see `CodeClient::pulls`.
    pub pulls: Vec<PullRequest>,
    pub loading: bool,
    /// An answer has landed for this chat. What tells "none" apart from "not
    /// asked yet" — without it the chip would print a count it cannot back,
    /// and `0` is a claim like any other.
    pub loaded: bool,
    pub error: Option<String>,
    /// The number whose merge is in flight.
    pub merging: Option<u64>,
    /// chat id -> that chat's pull requests, for every chat the manager has
    /// answered for. A chat that is absent has not been answered for — the
    /// sweep has not run, or the manager named it `unreachable` or
    /// `no_remote`; a chat mapped to an empty list has been asked about and
    /// has none. The two must stay distinguishable for the same reason
    /// `loaded` exists, which is why [`refresh_plane_pulls`] MERGES the
    /// manager's map into this one rather than replacing it.
    pub by_chat: HashMap<String, Vec<PullRequest>>,
    /// Unix seconds at which the last sweep started — see
    /// [`SWEEP_FLOOR_SECS`], which is no longer a rate limit and says what it
    /// is instead.
    pub swept: u64,
}

impl PullsState {
    /// The pull request a row should speak for, or `None` when the sweep has
    /// not reached this chat or the chat's branch has none.
    ///
    /// The newest, which is the manager's first: `chat_pulls` asks GitHub with
    /// `sort=created&direction=desc`. A branch with two pull requests is a
    /// branch someone reopened, and the row is about what is happening now.
    ///
    /// **This is where a row's BUILD comes from, and it is no longer where its
    /// size comes from.** `state`, `draft`, `checks` and `mergeable` are facts
    /// about a pull request and have nowhere else to live. A tree's size now
    /// arrives on the tree itself, as `ChatMeta::stat` — one container-free
    /// compare per tree on the manager's sweep — so a branch with no pull
    /// request has a size and this is not the thing to ask for it.
    ///
    /// Two limits are left, and both belong to [`refresh_plane_pulls`]:
    ///
    /// 1. **A tree the manager could not answer for has no pull request
    ///    here.** Not "none": nothing. The sweep may not have run yet, or the
    ///    manager named the chat `unreachable` (GitHub would not say) or
    ///    `no_remote` (there is nothing to ask). All three arrive as an absent
    ///    key, and an absent key is not an empty list.
    /// 2. **A pull request can be up to one manager sweep plus
    ///    [`SWEEP_FLOOR_SECS`] old.** The manager answers this out of a cache
    ///    its own thread rebuilds on ITS interval, so most of that staleness is
    ///    now upstream and no floor here can take it back.
    ///
    /// Both are properties to design around rather than around: the row draws
    /// nothing for what it was not sent.
    pub(crate) fn plane_pull(&self, chat_id: &str) -> Option<&PullRequest> {
        self.by_chat.get(chat_id)?.first()
    }
}

/// On-device transcript cache (issue #2, A11): instant open while the
/// container wakes, read-only offline. LRU-capped; server is authoritative.
#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct CodeCache {
    pub chats: HashMap<String, CachedChat>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct CachedChat {
    pub title: String,
    pub session_id: Option<String>,
    pub items: Vec<ChatItem>,
    /// path -> the patch fingerprint that was marked reviewed. Persisted
    /// because a review is a task you leave and come back to, and the app
    /// being backgrounded while a container wakes is the normal case here.
    pub diff_seen: HashMap<String, u64>,
    /// Unix seconds of the last cache write — the LRU eviction key.
    pub updated: u64,
}

const CACHE_MAX_CHATS: usize = 15;
const CACHE_MAX_ITEMS: usize = 300;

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
    turns: target::Turns,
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
        .epoch
        .clone()
        .with_mut(|id| *id = id.wrapping_add(1));
    ctx.code
        .poll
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
    ctx.code.screen.clone().set(CodeScreen::List);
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

pub(crate) async fn code_connect(ctx: &AppCtx) -> bool {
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

async fn refresh_repos(ctx: &AppCtx) {
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let owner = ctx.code.owner.peek().clone();
    let result = client.repos().await;
    if !is_current(&ctx.code.owner.peek(), &owner) {
        return;
    }
    let status = match result {
        Ok(list) => {
            if !list
                .iter()
                .any(|entry| entry.name == ctx.code.branches.peek().repo)
            {
                ctx.code.branches.clone().set(BranchList::default());
            }
            ctx.code.repos.clone().set(list);
            PickerStatus::Loaded
        }
        Err(error) => PickerStatus::failure(&error),
    };
    ctx.code.repos_status.clone().set(status);
}

pub(crate) fn retry_code_repos(ctx: &AppCtx) {
    if *ctx.code.repos_status.peek() == PickerStatus::Failed && ctx.code.client.peek().is_some() {
        ctx.code.repos_status.clone().set(PickerStatus::Loading);
        let ctx = *ctx;
        spawn_code(&ctx, async move { refresh_repos(&ctx).await });
    }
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
    let mut generation = ctx.code.poll;
    let mine = generation.peek().wrapping_add(1);
    generation.set(mine);
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            match poll_tick(
                mine,
                *ctx.code.poll.peek(),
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
/// absent from the signature. It used to read `code.epoch`, which counts chat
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

// ------------------------------------------------------- session settings

/// Zen's free models train on their input (personal-ai-setup
/// `docs/privacy.md`, hard rule 1). The manager refuses them when a chat is
/// *created* against a repo that is not `public_throwaway` — but a per-turn
/// model rides through its transparent `/chat/<id>/…` proxy with no such
/// check, so the picker must not offer them either. Same rule the manager
/// applies, "free" substring net included.
pub(crate) fn is_free_model(reference: &str) -> bool {
    let bare = reference
        .rsplit('/')
        .next()
        .unwrap_or(reference)
        .to_ascii_lowercase();
    matches!(bare.as_str(), "big-pickle" | "muse-spark-contributor") || bare.contains("free")
}

/// Whether `repo` is flagged a public throwaway — the one case where a model
/// that trains on its input is allowed to see the code.
///
/// Asked about a repo name rather than about the open chat, because the
/// new-session screen has no chat: it applies this rule to whichever repo is
/// selected on it, which is the same rule the settings sheet applies to the
/// one a chat is on.
pub(crate) fn repo_allows_free_models(ctx: &AppCtx, repo: &str) -> bool {
    ctx.code
        .repos
        .peek()
        .iter()
        .any(|r| r.name == repo && r.public_throwaway)
}

/// The same question about the chat that is open.
pub(crate) fn open_chat_allows_free_models(ctx: &AppCtx) -> bool {
    let repo = ctx.code.chat.peek().repo.clone();
    repo_allows_free_models(ctx, &repo)
}

/// The chat whose container is asked for a catalogue the app has no chat of
/// its own to ask for.
///
/// A *running* one first, whichever it is: `/config/providers` and `/agent`
/// reach `OpenCode` through the manager's transparent proxy and any request to
/// a stopped chat wakes it, so borrowing one that is already awake costs
/// nothing the idle spin-down cares about. Only when none is running does this
/// fall back to the chat you last opened, and then to the first the manager
/// listed — and that one does wake, which is the price of the catalogue living
/// where it lives.
fn catalogue_donor(ctx: &AppCtx) -> Option<String> {
    let chats = ctx.code.chats.peek();
    if let Some(running) = chats.iter().find(|c| c.is_container_running()) {
        return Some(running.id.clone());
    }
    ctx.code
        .chat
        .peek()
        .chat_id
        .clone()
        .or_else(|| chats.first().map(|c| c.id.clone()))
}

/// Fetch the chat server's model catalogue, once, on first need.
///
/// Deliberately not part of opening a chat: it is every model of every
/// provider and nothing outside the pickers reads it, so it is paid for when
/// one of them is opened and not before. The answer is app-wide and kept for
/// the session, so the cost is paid once per app run.
pub(crate) fn ensure_code_models(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_models(ctx, chat_id);
}

/// The same catalogue, from whichever chat can answer — the new-session
/// screen's path, where there is no chat of its own yet.
pub(crate) fn ensure_code_catalogue(ctx: &AppCtx) {
    let Some(chat_id) = catalogue_donor(ctx) else {
        return;
    };
    fetch_models(ctx, chat_id);
}

fn fetch_models(ctx: &AppCtx, chat_id: String) {
    if !ctx.code.models.peek().is_empty() || *ctx.code.models_loading.peek() {
        return;
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let mut loading = ctx.code.models_loading;
    loading.set(true);
    let ctx = *ctx;
    spawn_read(&ctx, Read::Models, async move {
        match client.models(&chat_id).await {
            Ok(models) => ctx.code.models.clone().set(models),
            Err(e) => show_toast(&ctx, format!("Model list unavailable: {e}")),
        }
        ctx.code.models_loading.clone().set(false);
    });
}

/// Fetch the open chat's agents — the composer's modes — loudly, on the tap
/// that opens the picker.
///
/// After [`refresh_code_agents`] has run on chat open this is a free no-op;
/// after a *failed* open it retries and says why, which is what the loud half
/// is for.
pub(crate) fn ensure_code_agents(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_agents(ctx, chat_id, true);
}

/// The same list, quietly, as part of opening a chat.
///
/// This used to be paid for on the chip tap alone, to save a request per open.
/// What that bought was a chip naming itself — `Mode` — instead of the mode
/// the next turn actually runs in, which is the whole reason the chip exists.
/// The request is not the cost it was: `attach_chat` reaches this point with
/// the container already awake and five requests already spent on it, so
/// `GET /agent` adds one round trip and no wake. That is the identical trade
/// `fetch_diff` makes for review counts.
///
/// Quiet is load-bearing: an `OpenCode` build predating the route answers 404,
/// and a loud fetch here would toast on every single chat open.
pub(crate) fn refresh_code_agents(ctx: &AppCtx) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    fetch_agents(ctx, chat_id, false);
}

/// The agents of a borrowed chat — the new-session screen's path.
///
/// The donor is chosen for `repo` rather than taken from
/// [`catalogue_donor`], because agents are not the catalogue: models come from
/// the server's own config and are the same in every container, while agents
/// can be defined by the repository (`.opencode/agent/`). A chat on this repo
/// is therefore the only donor whose answer is certainly right for it, and one
/// that is already awake is preferred over one that has to be woken.
pub(crate) fn ensure_code_agent_list(ctx: &AppCtx, repo: &str) {
    let Some(chat_id) = agent_donor(ctx, repo) else {
        return;
    };
    fetch_agents(ctx, chat_id, true);
}

/// Whichever chat is asked what agents `repo` has: one of its own first,
/// running before stopped, and only then anybody's.
fn agent_donor(ctx: &AppCtx, repo: &str) -> Option<String> {
    let own = {
        let chats = ctx.code.chats.peek();
        chats
            .iter()
            .find(|c| c.repo == repo && c.is_container_running())
            .or_else(|| chats.iter().find(|c| c.repo == repo))
            .map(|c| c.id.clone())
    };
    own.or_else(|| catalogue_donor(ctx))
}

/// The repo whose container answered the agent list the app is holding, when
/// that is not `repo`.
///
/// The new-session screen states this in the picker rather than passing a
/// borrowed list off as the selected repo's. `None` covers both "it is this
/// repo's" and "the donor is no longer in the list", which want the same
/// silence.
pub(crate) fn borrowed_agents_from(ctx: &AppCtx, repo: &str) -> Option<String> {
    let from = ctx.code.agents_from.peek().clone();
    if from.is_empty() {
        return None;
    }
    ctx.code
        .chats
        .peek()
        .iter()
        .find(|c| c.id == from)
        .map(|c| c.repo.clone())
        .filter(|donor| donor != repo && !donor.is_empty())
}

/// Unlike the model catalogue this list is dropped when the chat that answered
/// it is no longer the one being asked about — on opening a chat, and on the
/// new-session screen when its repo has a container of its own to ask —
/// because agents can be defined by the repository (`.opencode/agent/`), so
/// one chat's are not necessarily another's.
///
/// `code.agents_from` is what makes that checkable. Without it the guard below
/// reads "some list is already here", which on the new-session screen made the
/// mode pill a no-op that showed the last chat you opened whatever repo you
/// had since chosen.
fn fetch_agents(ctx: &AppCtx, chat_id: String, loud: bool) {
    let held_from = ctx.code.agents_from.peek().clone();
    if held_from == chat_id
        && (!ctx.code.agents.peek().is_empty() || *ctx.code.agents_loading.peek())
    {
        return;
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    ctx.code.agents_from.clone().set(chat_id.clone());
    ctx.code.agents.clone().set(Vec::new());
    let mut loading = ctx.code.agents_loading;
    loading.set(true);
    let ctx = *ctx;
    spawn_read(&ctx, Read::Agents, async move {
        let answer = client.agents(&chat_id).await;
        // The reader may have opened a chat, or pointed the new-session screen
        // at another repo, while the container answered — either makes this
        // the wrong list to write. Same guard `ensure_code_branches` uses.
        if *ctx.code.agents_from.peek() != chat_id {
            return;
        }
        match answer {
            Ok(agents) => ctx.code.agents.clone().set(agents),
            Err(e) => {
                if loud {
                    show_toast(&ctx, format!("Mode list unavailable: {e}"));
                }
            }
        }
        ctx.code.agents_loading.clone().set(false);
    });
}

/// Fetch `repo`'s branches, unless they are already in hand.
///
/// Fired by choosing a repo rather than by tapping the branch pill: the pill
/// has to be able to say `main` before it is touched, because the field's
/// placeholder names the branch in a sentence. It costs nothing a container
/// pays for — the manager answers this from GitHub with its own credential,
/// exactly as it answers `pulls`.
pub(crate) fn ensure_code_branches(ctx: &AppCtx, repo: &str) {
    if repo.is_empty() {
        return;
    }
    {
        let held = ctx.code.branches.peek();
        if held.repo == repo && held.status != PickerStatus::Idle {
            return;
        }
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    ctx.code.branches.clone().set(BranchList {
        repo: repo.to_owned(),
        status: PickerStatus::Loading,
        ..BranchList::default()
    });
    let (ctx, repo) = (*ctx, repo.to_owned());
    spawn_read(&ctx, Read::Branches, async move {
        let answer = client.branches(&repo).await;
        let mut slot = ctx.code.branches;
        if slot.peek().repo != repo {
            return;
        }
        slot.set(match answer {
            Ok(list) => BranchList {
                default: list.default_name().map(str::to_owned),
                names: list.names(),
                truncated: list.truncated,
                repo,
                status: PickerStatus::Loaded,
            },
            Err(error) => BranchList {
                repo,
                status: PickerStatus::failure(&error),
                ..BranchList::default()
            },
        });
    });
}

pub(crate) fn retry_code_branches(ctx: &AppCtx, repo: &str) {
    let mut branches = ctx.code.branches;
    if branches.peek().repo == repo && branches.peek().status == PickerStatus::Failed {
        branches.write().status = PickerStatus::Idle;
        ensure_code_branches(ctx, repo);
    }
}

/// Run the open chat's next turn as `agent` (an [`Agent::name`]).
///
/// Mirrors [`set_code_model`]: re-picking the name that is already there is
/// still a pick, because it means the reader looked and kept it — and the
/// server must not overrule it on the next reconnect.
///
/// [`Agent::name`]: opencode_client::Agent::name
pub(crate) fn set_code_agent(ctx: &AppCtx, agent: &str) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    c.agent_selected_by_user = true;
    c.agent = Some(agent.to_owned());
}

/// Point the open chat's next turn at `reference` (`provider/model`).
pub(crate) fn set_code_model(ctx: &AppCtx, reference: &str) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    if c.model.as_deref() == Some(reference) {
        // Still a choice, even when it names what was already there: it means
        // the reader looked and kept it, so the server must not overrule it.
        c.model_or_effort_selected_by_user = true;
        return;
    }
    c.model_or_effort_selected_by_user = true;
    c.model = Some(reference.to_owned());
    // Effort tiers belong to a model, not to a session: one model's `xhigh`
    // is a 400 on the next. Carrying the old tier across a switch would send
    // a value the new model never offered.
    c.effort = None;
}

/// Set the open chat's thinking-effort tier; `None` is the model's default.
pub(crate) fn set_code_effort(ctx: &AppCtx, effort: Option<&str>) {
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    c.model_or_effort_selected_by_user = true;
    c.effort = effort.map(str::to_owned);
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

/// Open a chat: cached transcript instantly (read-only, "waking…" when the
/// container is down), then wake + reconcile from the server, then live SSE.
pub(crate) fn open_code_chat(ctx: &AppCtx, meta: ChatMeta) {
    let key = select_chat(ctx, meta);
    let ctx = *ctx;
    spawn_code(&ctx, async move { attach_chat(&ctx, key).await });
}

fn select_chat(ctx: &AppCtx, meta: ChatMeta) -> StreamKey {
    let mut chat = ctx.code.chat;
    let mut screen = ctx.code.screen;
    let mut epoch = ctx.code.epoch;
    let new_epoch = *epoch.peek() + 1;
    epoch.set(new_epoch);

    // A draft belongs to the chat it was typed in. It survives the review
    // screen (that is the point of hoisting it out of the view) but must not
    // follow you into a different conversation — and neither must a photo
    // picked for it.
    if ctx.code.chat.peek().chat_id.as_deref() != Some(meta.id.as_str()) {
        ctx.code.draft.clone().set(String::new());
        ctx.code.attachments.clone().set(Vec::new());
    }

    // Agents can come from the repository (`.opencode/agent/`), so the list
    // is per chat in a way the model catalogue is not. Dropping it here — and
    // with it the note of which container answered — is what makes the next
    // `ensure_code_agents` ask this chat's server.
    ctx.code.agents.clone().set(Vec::new());
    ctx.code.agents_from.clone().set(String::new());

    let cached = ctx
        .code
        .cache
        .peek()
        .as_ref()
        .and_then(|cache| cache.peek().chats.get(&meta.id).cloned());
    let waking = !meta.is_container_running();
    // The review starts empty (the diff is fetched on demand) but not
    // forgetful: the marks come back off the cache.
    ctx.code.diff.clone().set(DiffState {
        view: cached
            .as_ref()
            .map(|c| marks_to_view(&c.diff_seen))
            .unwrap_or_default(),
        ..DiffState::default()
    });
    chat.set(CodeChatState {
        marks: Vec::new(),
        last_at: 0,
        chat_id: Some(meta.id.clone()),
        title: if meta.title.is_empty() {
            meta.id.clone()
        } else {
            meta.title
        },
        repo: meta.repo,
        branch: meta.branch,
        session_list_empty: false,
        session_attempt: RequestId::default(),
        session_id: cached
            .as_ref()
            .and_then(|c| c.session_id.clone())
            .filter(|id| !id.trim().is_empty()),
        items: cached.map(|c| c.items).unwrap_or_default(),
        part_index: HashMap::new(),
        roles: HashMap::new(),
        turn_in_progress: false,
        turn_id: RequestId::default(),
        history_loaded: false,
        needs_follow: false,
        optimistic_index: None,
        delivery_uncertain: false,
        loading: true,
        waking,
        model: meta.model,
        effort: None,
        agent: None,
        agent_selected_by_user: false,
        model_or_effort_selected_by_user: false,
    });
    screen.set(CodeScreen::Chat);
    // Asked for now rather than from `attach_chat`, which is where the diff's
    // counts are fetched. The diff needs the container awake and a session to
    // exist; this route is the manager talking to GitHub with its own
    // credential and touches neither, so waiting for the wake would be paying
    // a cost the request does not have. The chip carries its number while the
    // container is still booting.
    // The screen's half is this chat's and goes; the plane's half is every
    // row's and stays. Clearing `by_chat` here would blank the build state on
    // the whole list on every open and then not refill it for five minutes,
    // which is the sweep floor working against the thing it protects.
    let (by_chat, swept) = {
        let p = ctx.code.pulls.peek();
        (p.by_chat.clone(), p.swept)
    };
    ctx.code.pulls.clone().set(PullsState {
        by_chat,
        swept,
        ..PullsState::default()
    });
    refresh_pulls(ctx);
    StreamKey::begin(ctx, target::CodeChatId(meta.id))
}

// A reconnect reports the last submitted turn. The model sheet and the
// mode sheet can each have an independent, more recent local selection.
fn apply_session_choices(chat: &mut CodeChatState, session: &opencode_client::SessionMeta) {
    if !chat.model_or_effort_selected_by_user {
        if let Some(model) = session.model.as_ref() {
            if let Some(reference) = model.reference() {
                chat.model = Some(reference);
                chat.effort = model.effort().map(str::to_owned);
            }
        }
    }
    if !chat.agent_selected_by_user {
        if let Some(agent) = session.agent() {
            chat.agent = Some(agent.to_owned());
        }
    }
}

/// Wake (implicit in any request), fetch authoritative history, catch up on
/// pending permissions, and attach the SSE stream. Also the reconnect path.
async fn attach_chat(ctx: &AppCtx, key: StreamKey) {
    if !key.current(ctx) {
        return;
    }
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let mut chat = ctx.code.chat;

    // Resolve the chat's session: prefer the cached one when the server
    // still knows it, else the first existing, else none yet (created on
    // the first prompt).
    let attempt = chat.peek().session_attempt;
    let sessions = client.sessions(&key.chat.0).await;
    if !key.current(ctx) {
        return;
    }
    // An opening prompt can resolve a session while this lookup is pending.
    // A stale snapshot must still allow permission catch-up and streaming.
    if chat.peek().session_attempt == attempt {
        let list = match sessions {
            Ok(list) => list,
            Err(e) => {
                chat.write().session_list_empty = false;
                chat.write().needs_follow = true;
                chat.write().loading = false;
                chat.write().waking = false;
                show_toast(ctx, format!("Chat unreachable: {e}"));
                return;
            }
        };
        let session_id = {
            let cached = chat.peek().session_id.clone();
            cached
                .filter(|id| list.iter().any(|s| &s.id == id))
                .or_else(|| list.first().map(|s| s.id.clone()))
        };
        if let Some(session) = list.iter().find(|s| Some(&s.id) == session_id.as_ref()) {
            apply_session_choices(&mut chat.write(), session);
        }
        chat.write().session_list_empty = list.is_empty();
        chat.write().session_id.clone_from(&session_id);
        chat.write().waking = false;

        // Authoritative history replaces whatever the cache showed (A5/A11:
        // reconcile with no duplicates — full replace by construction).
        if let Some(sid) = &session_id {
            if !load_history(ctx, &client, &key, sid).await {
                return;
            }
        }
    } else {
        chat.write().waking = false;
    }
    chat.write().needs_follow = false;
    target::recover(ctx);
    chat.write().loading = false;
    follow_chat(ctx, &client, key);
}

fn follow_chat(ctx: &AppCtx, client: &CodeClient, key: StreamKey) {
    if !key.current(ctx) {
        return;
    }
    // The Diff chip states what is there before you tap it, which means the
    // diff has to be fetched by opening the chat rather than by opening the
    // review screen. Free in practice: the container is already awake by this
    // point, which is what the request would otherwise have paid for.
    //
    // The other two ride the same argument, and all three are fire-and-forget
    // spawns, so none of them delays the transcript, the SSE attach, or each
    // other. A chip that names the mode and the model has to be told what they
    // are, and here is where asking is cheapest.
    fetch_diff(ctx, false);
    refresh_code_agents(ctx);
    resolve_default_model(ctx);

    // Start buffering events before a short opening turn can finish while
    // the permission read is pending.
    let events = client.events(&key.chat.0);
    let client = client.clone();
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        catch_up_permissions(&ctx, &client, &key).await;
        if key.current(&ctx) {
            stream_events(&ctx, events, &key).await;
        }
    });
}

/// Replace the transcript with the server's history. Returns false when a
/// different chat was opened while the fetch was in flight, meaning the
/// caller must stop touching this chat's state.
async fn load_history(
    ctx: &AppCtx,
    client: &CodeClient,
    key: &StreamKey,
    session_id: &str,
) -> bool {
    let messages = client.messages(&key.chat.0, session_id).await;
    if !key.current(ctx) || ctx.code.chat.peek().session_id.as_deref() != Some(session_id) {
        return false;
    }
    match messages {
        Ok(msgs) => {
            apply_history(ctx, &msgs);
            target::check_delivery(ctx, &msgs);
        }
        Err(e) => show_toast(ctx, format!("History load failed: {e}")),
    }
    true
}

fn apply_history(ctx: &AppCtx, msgs: &[MessageWithParts]) {
    // Taken before the fold, applied after it: the server replays an
    // attachment at the size it was sent, which is too big to keep in
    // a transcript this tab clones on every keystroke. Without this
    // the photos on screen turn into chips a second after the chat
    // opens (`crate::attach`).
    let thumbs = crate::attach::thumbnail_index(&ctx.code.chat.peek().items);
    let (mut items, part_index, roles, running) = fold_history(msgs);
    crate::attach::restore_thumbnails(&thumbs, &mut items);
    {
        let mut chat = ctx.code.chat;
        let mut c = chat.write();
        c.history_loaded = true;
        c.optimistic_index = None;
        c.items = items;
        c.part_index = part_index;
        c.roles = roles;
        c.turn_in_progress = running;
    }
    write_cache(ctx);
}

/// Permission catch-up: asks raised while we were away still block their
/// tool calls server-side.
async fn catch_up_permissions(ctx: &AppCtx, client: &CodeClient, key: &StreamKey) {
    let chat_id = key.chat.0.as_str();
    if let Ok(pending) = client.permissions(chat_id).await {
        if !key.current(ctx) {
            return;
        }
        for ask in pending {
            queue_permission(ctx, chat_id, ask);
        }
    }
}

fn queue_permission(ctx: &AppCtx, chat_id: &str, ask: CodePermission) {
    if ask.id.trim().is_empty() || ask.session_id.trim().is_empty() {
        return;
    }
    let key = PermissionKey::new(chat_id, &ask);
    let mut queue = ctx.code.permissions;
    if !ctx.code.answered.peek().contains(&key)
        && !queue.peek().iter().any(|(chat, p)| key.matches(chat, p))
    {
        queue.write().push((key.chat, ask));
    }
}

/// The event names only the chat-local ID. Record the complete targets
/// we know so an older snapshot or a late rejection cannot restore them.
fn permission_replied(ctx: &AppCtx, chat_id: &str, id: &str) {
    let mut answered = ctx.code.answered;
    let mut settled = answered.write();
    ctx.code
        .requests
        .clone()
        .write()
        .pending_answers
        .retain(|key, _| {
            if key.chat == chat_id && key.id == id {
                settled.insert(key.clone());
                return false;
            }
            true
        });
    ctx.code.permissions.clone().write().retain(|(chat, ask)| {
        if chat == chat_id && ask.id == id {
            settled.insert(PermissionKey::new(chat, ask));
            return false;
        }
        true
    });
}

/// Fold the live SSE stream into the open chat until it ends, the user opens
/// another chat, or the container goes away (which schedules a re-attach).
///
/// Says on the way in that this chat has a stream speaking for it, and takes
/// that back however the pump ends. It is what stops the manager's aggregate
/// second-guessing the stream, and — the half that was missing — what hands
/// the chat back to the aggregate when the stream is gone. A stream can end
/// for good: a `Disconnected` raised while the Code tab is not showing
/// schedules no re-attach, and `attach_chat` gives up outright when the
/// session fetch fails. Both left a chat with nobody speaking for it and the
/// aggregate still barred from doing so.
async fn stream_events(
    ctx: &AppCtx,
    events: tokio::sync::mpsc::Receiver<CodeEvent>,
    key: &StreamKey,
) {
    let mut live = ctx.code.stream;
    live.set(Some(key.clone()));
    pump_events(ctx, events, key).await;
    // Not an unconditional clear: a re-attach that has already claimed the
    // marker owns it now, and this one is the ghost.
    let still_ours = live.peek().as_ref() == Some(key);
    if still_ours {
        live.set(None);
    }
}

/// The stream pump itself: every event folded until one of the three exits.
async fn pump_events(
    ctx: &AppCtx,
    mut events: tokio::sync::mpsc::Receiver<CodeEvent>,
    key: &StreamKey,
) {
    let chat_id = key.chat.0.as_str();
    while let Some(event) = events.recv().await {
        if !key.current(ctx) {
            return; // another chat was opened; detach silently
        }
        match event {
            CodeEvent::PartUpdated { part, delta } => {
                let is_current = ctx
                    .code
                    .chat
                    .peek()
                    .session_id
                    .as_deref()
                    .is_some_and(|sid| sid == part.session_id);
                if is_current {
                    fold_part(&mut ctx.code.chat.clone(), &part, delta.as_deref());
                }
            }
            CodeEvent::MessageUpdated { info } => {
                if !info.id.is_empty() {
                    ctx.code
                        .chat
                        .clone()
                        .write()
                        .roles
                        .insert(info.id, info.role);
                }
            }
            CodeEvent::PermissionAsked(p) => queue_permission(ctx, chat_id, p),
            CodeEvent::PermissionReplied { id } => permission_replied(ctx, chat_id, &id),
            CodeEvent::SessionIdle { session_id: sid } => {
                let mut c = ctx.code.chat;
                if c.peek().session_id.as_deref() == Some(sid.as_str()) {
                    c.write().turn_in_progress = false;
                    write_cache(ctx);
                    // A finished turn is the one moment the diff is known to
                    // have moved, and until now the only fetch was on chat
                    // open — so the chip's `+N −M` was whatever the tree
                    // looked like before anything was said to it, for the
                    // whole life of the screen. Free, because the container
                    // has just answered a turn and is as awake as it gets.
                    fetch_diff(ctx, false);
                }
            }
            CodeEvent::Disconnected { .. } => {
                // Container spin-down, network blip, or gateway restart.
                // Re-attach (which also transparently wakes) after a pause,
                // unless the user has moved on.
                ctx.code.chat.clone().write().turn_in_progress = false;
                write_cache(ctx);
                let ctx = *ctx;
                let key = key.clone();
                spawn_code(&ctx, async move {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    if key.current(&ctx) && *ctx.tab.peek() == Tab::Code {
                        let next = StreamKey::begin(&ctx, key.chat);
                        attach_chat(&ctx, next).await;
                    }
                });
                return;
            }
            CodeEvent::Connected | CodeEvent::SessionStatus(_) | CodeEvent::Unknown { .. } => {}
        }
    }
}

/// Fold full message history into transcript items. Returns
/// (items, part-index, roles, any-assistant-turn-still-streaming).
fn fold_history(
    msgs: &[MessageWithParts],
) -> (
    Vec<ChatItem>,
    HashMap<String, usize>,
    HashMap<String, String>,
    bool,
) {
    let mut items = Vec::new();
    let mut part_index = HashMap::new();
    let mut roles = HashMap::new();
    let (mut replay_marks, mut replay_at) = (Vec::new(), 0);
    let mut gap = GapSink {
        marks: &mut replay_marks,
        last_at: &mut replay_at,
    };
    for msg in msgs {
        roles.insert(msg.info.id.clone(), msg.info.role.clone());
        for part in &msg.parts {
            fold_part_into(&mut items, &mut part_index, &roles, part, None, &mut gap);
        }
    }
    // Heuristic: OpenCode marks completion via session.idle events, not the
    // message list — assume not running; the SSE stream corrects us.
    (items, part_index, roles, false)
}

fn fold_part(chat: &mut Signal<CodeChatState>, part: &Part, delta: Option<&str>) {
    let mut c = chat.write();
    let CodeChatState {
        items,
        part_index,
        roles,
        turn_in_progress,
        marks,
        last_at,
        ..
    } = &mut *c;
    // A streamed part means the turn is alive.
    if part.kind == "text" || part.kind == "reasoning" || part.kind == "tool" {
        *turn_in_progress = true;
    }
    let mut gap = GapSink { marks, last_at };
    fold_part_into(items, part_index, roles, part, delta, &mut gap);
}

/// Where time-gap marks accumulate as items are appended.
///
/// History replay passes a throwaway: it rebuilds the whole transcript in one
/// instant, so every gap it could compute would be zero anyway.
pub(crate) struct GapSink<'a> {
    pub marks: &'a mut Vec<(usize, i64)>,
    pub last_at: &'a mut i64,
}

/// The single folding rule for both history and live updates:
///   - known part id + delta  -> append the delta
///   - known part id, no delta -> replace with the full snapshot
///   - new part id            -> new transcript item
fn fold_part_into(
    items: &mut Vec<ChatItem>,
    part_index: &mut HashMap<String, usize>,
    roles: &HashMap<String, String>,
    part: &Part,
    delta: Option<&str>,
    gap: &mut GapSink<'_>,
) {
    // Parts the server wrote on the reader's behalf are the model's context,
    // not the conversation. Attaching a text file is the case that made this
    // matter: `OpenCode` expands one `text/plain` part into a fake "Called
    // the Read tool…" line and the whole decoded file, both persisted on the
    // user's message, so a 40 kB note came back as two more bubbles under the
    // one that sent it — and went into the on-device cache that way too.
    if part.synthetic {
        return;
    }
    match part.kind.as_str() {
        "text" | "reasoning" => fold_text_part(items, part_index, roles, part, delta, gap),
        "tool" => {
            let state = part.state.clone().unwrap_or(Value::Null);
            let status = state
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("pending")
                .to_string();
            let title = state
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| part.tool.clone())
                .unwrap_or_else(|| "tool".to_string());
            let output = state
                .get("output")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let id = part.call_id.clone().unwrap_or_else(|| part.id.clone());
            if let Some(&idx) = part_index.get(&part.id) {
                if let Some(ChatItem::Tool {
                    title: t,
                    status: s,
                    output: o,
                    ..
                }) = items.get_mut(idx)
                {
                    *t = title;
                    *s = status;
                    if !output.is_empty() {
                        *o = output;
                    }
                }
                return;
            }
            part_index.insert(part.id.clone(), items.len());
            crate::state::mark_gap(items.len(), gap.marks, gap.last_at);
            items.push(ChatItem::Tool {
                id,
                title,
                kind: "execute".to_string(),
                status,
                output,
                // Empty on this plane, and structurally so. `contents` is
                // ACP's `content` array, which only goose sends; `OpenCode`
                // reports a tool's result as the one string read just above.
                // An edit made here is visible on the Diff screen, off
                // `session/:id/diff`, not inside the tool part.
                contents: Vec::new(),
            });
        }
        "file" => fold_file_part(items, part_index, roles, part, gap),
        // step-start / step-finish / snapshot etc. — nothing to render.
        _ => {}
    }
}

/// Prose — a reply, a thought, or the reader's own message — into the item it
/// belongs to.
fn fold_text_part(
    items: &mut Vec<ChatItem>,
    part_index: &mut HashMap<String, usize>,
    roles: &HashMap<String, String>,
    part: &Part,
    delta: Option<&str>,
    gap: &mut GapSink<'_>,
) {
    let role = roles
        .get(&part.message_id)
        .map_or("assistant", String::as_str);
    let full = part.text.clone().unwrap_or_default();
    if let Some(&idx) = part_index.get(&part.id) {
        if let Some(
            ChatItem::Assistant { text, .. }
            | ChatItem::Thought { text, .. }
            | ChatItem::User { text, .. },
        ) = items.get_mut(idx)
        {
            match delta {
                Some(d) => text.push_str(d),
                None => *text = full,
            }
        }
        return;
    }
    if full.is_empty() && delta.is_none() {
        return;
    }
    let text = if full.is_empty() {
        delta.unwrap_or_default().to_string()
    } else {
        full
    };
    // The prompt goes into the transcript the moment it is sent, so the
    // bubble does not wait on a round trip. The server then streams the same
    // message back as a part of its own, and with nothing matching the two up
    // every code session opened with the task written out twice. Adopt the
    // optimistic bubble instead: it is always the last item, and its text is
    // exactly what was sent.
    if role == "user" {
        if let Some(idx) = items.len().checked_sub(1) {
            let bound = part_index.values().any(|&i| i == idx);
            match items.get_mut(idx) {
                Some(ChatItem::User { text: t, .. }) if *t == text && !bound => {
                    part_index.insert(part.id.clone(), idx);
                    return;
                }
                // A bubble that exists only because this message's
                // attachments were folded before its text: fill it in rather
                // than opening a second bubble underneath it.
                Some(ChatItem::User {
                    text: t,
                    attachments,
                }) if t.is_empty() && !attachments.is_empty() => {
                    *t = text;
                    part_index.insert(part.id.clone(), idx);
                    return;
                }
                _ => {}
            }
        }
    }
    let item = match (part.kind.as_str(), role) {
        ("reasoning", _) => ChatItem::Thought {
            message_id: Some(part.id.clone()),
            text,
        },
        (_, "user") => ChatItem::User {
            text,
            attachments: Vec::new(),
        },
        _ => ChatItem::Assistant {
            message_id: Some(part.id.clone()),
            text,
        },
    };
    part_index.insert(part.id.clone(), items.len());
    crate::state::mark_gap(items.len(), gap.marks, gap.last_at);
    items.push(item);
}

/// An attachment, onto the message it was sent with.
fn fold_file_part(
    items: &mut Vec<ChatItem>,
    part_index: &mut HashMap<String, usize>,
    roles: &HashMap<String, String>,
    part: &Part,
    gap: &mut GapSink<'_>,
) {
    // Only what the reader attached. The agent's own messages carry file
    // parts too — a screenshot a tool took, a resource it read — and those
    // belong to the tool card that produced them, not to a bubble the reader
    // never wrote.
    if roles
        .get(&part.message_id)
        .map_or("assistant", String::as_str)
        != "user"
    {
        return;
    }
    if part_index.contains_key(&part.id) {
        return;
    }
    let record = crate::attach::from_part(part);
    // The bubble is either the optimistic one this message was sent from, or
    // the one its own text part just made. Anything else and this is a
    // message that is nothing but attachments.
    let idx = match items.len().checked_sub(1) {
        Some(idx) if matches!(items.get(idx), Some(ChatItem::User { .. })) => idx,
        _ => {
            crate::state::mark_gap(items.len(), gap.marks, gap.last_at);
            items.push(ChatItem::User {
                text: String::new(),
                attachments: Vec::new(),
            });
            items.len() - 1
        }
    };
    if let Some(ChatItem::User { attachments, .. }) = items.get_mut(idx) {
        // The optimistic bubble already shows what was just sent, and the
        // server echoes the same parts back under ids of its own. Name and
        // weight, not mime: a text attachment goes out declared `text/plain`
        // whatever the picker called it (`crate::attach::code_parts` says
        // why), so a `.md` echoed back never matched the `text/markdown` the
        // record kept and every one of them was drawn twice.
        let known = attachments
            .iter()
            .any(|a| a.name == record.name && a.size == record.size);
        if !known {
            attachments.push(record);
        }
    }
    part_index.insert(part.id.clone(), idx);
}

// --------------------------------------------------------------- actions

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
    if !matches!(*ctx.code.screen.peek(), CodeScreen::Chat | CodeScreen::Diff) {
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

/// Open the review screen and fetch the session's cumulative diff into it.
///
/// Navigates first and fetches after: the request wakes a stopped container
/// and can take the better part of a minute, and a chip that does nothing
/// visible for that long reads as broken.
pub(crate) fn open_code_diff(ctx: &AppCtx) {
    let request_started = fetch_diff(ctx, true);
    if request_started {
        ctx.code.screen.clone().set(CodeScreen::Diff);
    }
}

/// Ask the chat's own container which model it is configured to run, when
/// nothing else in the app knows.
///
/// A chat's record carries a model only when one was named at creation, and
/// its session record only after a turn has been sent — so a chat created
/// without a model and not yet prompted has none anywhere the app can see,
/// while its container has had one all along: the one `render_chat_config`
/// wrote into the chat volume. `GET /chat/<id>/config` is that file, resolved.
///
/// Silent on every failure path. Not knowing which model runs is exactly where
/// the app already was, so there is no news in saying so.
pub(crate) fn resolve_default_model(ctx: &AppCtx) {
    // Both facts off one guard, and the guard dropped before anything else
    // touches the signal — the same shape `send_code_prompt` had to be taught.
    let (chat_id, known) = {
        let c = ctx.code.chat.peek();
        (c.chat_id.clone(), c.model.is_some())
    };
    if known {
        return;
    }
    let Some(chat_id) = chat_id else {
        return;
    };
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let ctx = *ctx;
    spawn_read(&ctx, Read::DefaultModel, async move {
        let Ok(Some(model)) = client.default_model(&chat_id).await else {
            return;
        };
        // The reader may have opened another chat, or picked a model, while
        // the container answered. Either makes this answer the wrong one to
        // write — same guard `fetch_diff` uses, for the same reason.
        let mut chat = ctx.code.chat;
        let mut c = chat.write();
        if c.chat_id.as_deref() == Some(chat_id.as_str())
            && c.model.is_none()
            && !c.model_or_effort_selected_by_user
        {
            c.model = Some(model);
        }
    });
}

/// A pull on the review screen needs feedback even if it cannot start.
pub(crate) fn refresh_code_diff(ctx: &AppCtx) {
    fetch_diff(ctx, true);
}

/// Reserve the request before spawning. Two refreshes in the same render
/// must commit in user order even if their tasks first run in reverse.
fn fetch_diff(ctx: &AppCtx, show_start_errors: bool) -> bool {
    let request = {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        state.diff_request = state.diff_request.next();
        state.diff_request
    };
    let Some(target) = target::CodeTarget::current(ctx) else {
        // Until the list arrives, a missing ID says nothing about the tree.
        let message = if ctx.code.chat.peek().session_list_empty {
            ctx.code.diff.clone().write().apply_files(Vec::new());
            "No changes yet — the chat has no session"
        } else {
            let message = "Cannot read changes until the session is available.";
            ctx.code.diff.clone().write().status = DiffStatus::Failed(message.to_owned());
            message
        };
        if show_start_errors {
            show_toast(ctx, message);
        }
        return false;
    };
    let Some(client) = ctx.code.client.peek().clone() else {
        let message = "Code server not connected — check Settings";
        ctx.code.diff.clone().write().status = DiffStatus::Failed(message.to_owned());
        if show_start_errors {
            show_toast(ctx, message);
        }
        return false;
    };
    {
        let mut diff = ctx.code.diff;
        let mut d = diff.write();
        d.status = if d.last_good.is_some() {
            DiffStatus::Refreshing
        } else {
            DiffStatus::Loading
        };
    }
    let ctx = *ctx;
    let epoch = *ctx.code.epoch.peek();
    spawn_code(&ctx, async move {
        let result = target.diff(&client).await;
        if ctx.code.requests.peek().diff_request != request || *ctx.code.epoch.peek() != epoch {
            return;
        }
        let mut diff = ctx.code.diff;
        if !target.matches_chat(&ctx) {
            // The session can change while its replacement history is loading.
            diff.write().interrupt_refresh();
            return;
        }
        let mut d = diff.write();
        match result {
            Ok(files) => d.apply_files(files),
            Err(error) => d.status = DiffStatus::Failed(error.message()),
        }
    });
    true
}

/// Fold or unfold one file's card. Independent of whether it is marked
/// reviewed, and independent of every other file.
pub(crate) fn toggle_diff_file(ctx: &AppCtx, path: &str) {
    let mut diff = ctx.code.diff;
    let open = {
        let d = diff.peek();
        d.files()
            .iter()
            .find(|f| f.info.file == path)
            .map(|f| d.is_open(f))
    };
    let Some(open) = open else { return };
    diff.write().view.entry(path.to_owned()).or_default().open = Some(!open);
}

/// Mark a file reviewed, or clear the mark. Marking also folds the card,
/// which is the point: a finished file stops occupying the scroll.
pub(crate) fn toggle_diff_reviewed(ctx: &AppCtx, path: &str, fingerprint: u64) {
    let mut diff = ctx.code.diff;
    {
        let mut d = diff.write();
        let entry = d.view.entry(path.to_owned()).or_default();
        if entry.reviewed_fingerprint == Some(fingerprint) {
            entry.reviewed_fingerprint = None;
            entry.open = Some(true);
        } else {
            entry.reviewed_fingerprint = Some(fingerprint);
            entry.open = Some(false);
        }
    }
    write_cache(ctx);
}

pub(crate) fn mark_all_diff_reviewed(ctx: &AppCtx) {
    let mut diff = ctx.code.diff;
    {
        let mut d = diff.write();
        let marks: Vec<(String, u64)> = d
            .files()
            .iter()
            .map(|f| (f.info.file.clone(), f.fingerprint))
            .collect();
        for (path, fingerprint) in marks {
            let entry = d.view.entry(path).or_default();
            entry.reviewed_fingerprint = Some(fingerprint);
            entry.open = Some(false);
        }
    }
    write_cache(ctx);
}

/// Give back part of a collapsed band of unchanged lines.
pub(crate) fn expand_diff_gap(ctx: &AppCtx, path: &str, key: usize, hidden: usize) {
    let mut diff = ctx.code.diff;
    let mut d = diff.write();
    let entry = d.view.entry(path.to_owned()).or_default();
    let revealed = entry.expanded.entry(key).or_insert(0);
    *revealed = crate::diff::expand_to(*revealed, hidden);
}

/// Show the body of a deleted file, which is otherwise a count rather than
/// several hundred red rows nobody reads line by line.
pub(crate) fn reveal_removed_lines(ctx: &AppCtx, path: &str) {
    let mut diff = ctx.code.diff;
    diff.write()
        .view
        .entry(path.to_owned())
        .or_default()
        .show_removed = true;
}

// ---------------------------------------------------------- pull requests

/// Open the pull-request screen and refresh it.
pub(crate) fn open_code_pulls(ctx: &AppCtx) {
    ctx.code.screen.clone().set(CodeScreen::Pulls);
    refresh_pulls(ctx);
}

/// Ask the manager what this chat's branch has open on GitHub.
///
/// Costs the chat nothing: `/api/chats/<id>/pulls` is answered by the manager
/// from its own GitHub credential and never proxied to the container, so this
/// neither wakes a sleeping chat nor keeps a waking one busy. That is what
/// makes it safe to call on every chat open.
pub(crate) fn refresh_pulls(ctx: &AppCtx) {
    // A merge reconciles its own row. A concurrent list could overwrite
    // the manager's answer with the state from before the write.
    if ctx.code.pulls.peek().merging.is_some() {
        return;
    }
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    let mut pulls = ctx.code.pulls;
    let Some(client) = ctx.code.client.peek().clone() else {
        // Written into the screen's state rather than toasted: nothing is
        // visible yet on a chat open, and by the time the reader gets here the
        // toast would be long gone.
        pulls.write().error = Some("Code server not connected — check Settings".to_owned());
        return;
    };
    {
        let mut p = pulls.write();
        p.loading = true;
        p.error = None;
    }
    let ctx = *ctx;
    spawn_read(&ctx, Read::Pulls, async move {
        let result = client.pulls(&chat_id).await;
        // Another chat may have been opened while GitHub was answering; its
        // branch has its own pull requests and these are not them.
        if ctx.code.chat.peek().chat_id.as_deref() != Some(chat_id.as_str()) {
            return;
        }
        let mut pulls = ctx.code.pulls;
        let mut p = pulls.write();
        p.loading = false;
        match result {
            Ok(list) => {
                // The plane's copy too, so the row this chat came from is
                // never staler than the screen opened from it — and so a
                // merge answered here shows on the list without waiting out
                // the sweep floor.
                p.by_chat.insert(chat_id, list.clone());
                p.pulls = list;
                p.loaded = true;
                p.error = None;
            }
            Err(e) => p.error = Some(e.message()),
        }
    });
}

/// How long a plane-wide sweep's answer stands before another is allowed.
///
/// **It used to be GitHub's rate limit and it is not one any more.** The sweep
/// was 96 GitHub calls at 24 chats, so 300s was sized against a 5,000/hour PAT
/// budget; it is now one request to `/api/pulls`, which the manager answers
/// from its own cache for the cost of a dict read and **no GitHub call at any
/// rate**. Sizing this against a budget it can no longer spend would be sizing
/// it against a cost that does not exist.
///
/// What it is sized against instead is staleness, and there the arithmetic
/// changed sign. The manager rebuilds that cache on ITS own interval
/// (`GITHUB_INTERVAL`, 300s), so the age of a number on screen is that
/// interval **plus** this floor, and the two are unaligned — a 300s floor here
/// would make the worst case ten minutes for a build the old code put on the
/// rows in five. So this drops to a minute: worst case 360s, of which the app
/// contributes 60 — a sixth — and the aggregate still rides one poll tick in
/// six rather than all of them.
///
/// Not zero, which is the other thing it still buys. The tick is ten seconds
/// and the answer provably cannot change that fast, so riding the poll would be
/// 360 requests an hour where 60 buy the same screen: 300 of them returning
/// bytes the app already has, over a phone radio, to a service reached across a
/// tailnet.
const SWEEP_FLOOR_SECS: u64 = 60;

/// Whether a sweep is allowed to start, given when the last one did.
///
/// A function of its own for [`poll_tick`]'s reason: this is the whole of the
/// floor, and it is worth being able to say in a test that a sweep two seconds
/// after a sweep does not happen while one two minutes after one does.
/// `swept == 0` is "never swept", which is always due — the first list to
/// arrive should carry its build states, not wait out a floor for them.
///
/// `saturating_sub` is not decoration: `now_secs` reads the wall clock, and a
/// clock that steps backwards (a phone crossing a time-zone-less NTP
/// correction, a laptop waking) would otherwise wrap the subtraction and make
/// every sweep due forever.
const fn sweep_due(swept: u64, now: u64) -> bool {
    swept == 0 || now.saturating_sub(swept) >= SWEEP_FLOOR_SECS
}

/// The whole of the sweep's decision, out where a test can reach it. What is
/// left inside [`refresh_plane_pulls`] is the request, which needs a socket.
///
/// A COUNT rather than the list, because the sweep no longer picks rows out of
/// it: one request answers for every chat there is, which is what took the cap
/// out. The count still decides, for one case — see below.
const fn sweep_wanted(chats: usize, swept: u64, now: u64) -> bool {
    // An empty fleet would claim `swept` for nothing and put the first real
    // list a floor behind the connection that produced it.
    chats > 0 && sweep_due(swept, now)
}

/// Fill in every row's build state: **one** `GET /api/pulls`, floored to one
/// sweep per [`SWEEP_FLOOR_SECS`].
///
/// **Why this is a manager route and the diff is not.** These are GitHub calls
/// the manager makes with its own credential (`github_pass`, personal-ai-setup
/// `scripts/vps/code-agent-manager.py`), never proxied to a container, so a
/// sweep wakes nothing and keeps nothing awake. The per-session diff is the
/// opposite — `/chat/<id>/…` goes through the transparent proxy — which is why
/// a board's sizes cannot be filled from it and arrive on `ChatMeta::stat`
/// instead.
///
/// **What one route replaced.** The sweep used to be `/api/chats/<id>/pulls`
/// once per chat, and the manager spends `1 + 3P` GitHub calls answering each
/// one: a list call, then per pull request a detail call (the list form carries
/// no `mergeable`) and two in `summarise_checks`. At 24 chats with one pull
/// each that was 96 calls a sweep, 1,152 an hour, 23% of a fine-grained PAT's
/// 5,000 — which is what forced both a five-minute floor and a 24-chat cap, and
/// **the cap meant a fleet's 25th row and everything below it had never carried
/// a build at all.** The manager now makes those calls on its own thread and
/// serves the answer from a cache, so this is one request that spends none of
/// that budget, the cap is gone with the reason for it, and the floor is left
/// doing a different and much smaller job.
///
/// **A chat missing from the map keeps what it had.** That is the merge below,
/// and it is the same rule the fan-out kept by only writing on success: the
/// manager omits a chat it could not answer for rather than sending it an empty
/// list, an empty list means "nothing is open", and the two must not collapse.
pub(crate) fn refresh_plane_pulls(ctx: &AppCtx) {
    let mut pulls = ctx.code.pulls;
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let now = now_secs();
    {
        let mut p = pulls.write();
        if !sweep_wanted(ctx.code.chats.peek().len(), p.swept, now) {
            return;
        }
        // `swept` is claimed here rather than when the sweep finishes, so the
        // poll tick that lands while a slow sweep is still in flight does not
        // start a second one behind it.
        p.swept = now;
    }
    let ctx = *ctx;
    spawn_read(&ctx, Read::AllPulls, async move {
        let Ok(by_chat) = client.all_pulls().await else {
            // A failed sweep writes nothing, so every row keeps the build it
            // had. A board that blanked itself on one flaky request would be
            // saying that every branch on it has no pull request.
            return;
        };
        if ctx.code.client.peek().is_none() {
            return;
        }
        // A deleted chat's answer would otherwise sit in the map for the life
        // of the process, and its id can be reused. Applied to the merged map
        // so that a chat the manager has and this app has not listed yet does
        // not accumulate either.
        let live: HashSet<String> = ctx.code.chats.peek().iter().map(|c| c.id.clone()).collect();
        let mut slot = ctx.code.pulls;
        let mut p = slot.write();
        p.by_chat.extend(by_chat);
        p.by_chat.retain(|id, _| live.contains(id));
    });
}

/// Pending checks leave the final decision to branch protection.
pub(crate) const fn can_offer_merge(pull: &PullRequest) -> bool {
    pull.is_mergeable()
}

fn consistent_merge(number: u64, outcome: &MergeOutcome) -> bool {
    outcome.merged
        && outcome
            .pull
            .as_ref()
            .is_none_or(|pull| pull.number == number && pull.state == PullState::Merged)
}

fn confirmed_merge(number: u64, outcome: &MergeOutcome) -> bool {
    consistent_merge(number, outcome) && !outcome.sha.trim().is_empty()
}

/// Merge one of this chat's pull requests. Confirmed before it gets here.
pub(crate) fn merge_pull(ctx: &AppCtx, number: u64) {
    let Some(chat_id) = ctx.code.chat.peek().chat_id.clone() else {
        return;
    };
    let Some(client) = ctx.code.client.peek().clone() else {
        show_toast(ctx, "Code server not connected — check Settings");
        return;
    };
    {
        let mut pulls = ctx.code.pulls;
        let mut state = pulls.write();
        if state.merging.is_some()
            || state.loading
            || !state
                .pulls
                .iter()
                .any(|row| row.number == number && can_offer_merge(row))
        {
            return;
        }
        state.merging = Some(number);
        state.error = None;
    }
    let epoch = *ctx.code.epoch.peek();
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let result = client.merge_pull(&chat_id, number).await;
        if *ctx.code.epoch.peek() != epoch {
            return;
        }
        let mut confirmed = result
            .as_ref()
            .is_ok_and(|outcome| confirmed_merge(number, outcome));
        let mut fresh = result
            .as_ref()
            .ok()
            .and_then(|outcome| outcome.pull.clone());
        if !confirmed {
            // A slow read must not hide a refusal or imply a second write.
            ctx.code.pulls.clone().write().error = Some(match &result {
                Err(error @ opencode_client::CodeError::Status { .. }) => error.message(),
                _ => format!("Merge #{number} unconfirmed"),
            });
            // The manager lists the branch as a whole. Only this pull is
            // evidence for this operation. Never retry the POST.
            fresh = client.pulls(&chat_id).await.ok().and_then(|rows| {
                let mut matches = rows.into_iter().filter(|row| row.number == number);
                let row = matches.next()?;
                matches.next().is_none().then_some(row)
            });
            if *ctx.code.epoch.peek() != epoch {
                return;
            }
            confirmed = result
                .as_ref()
                .is_ok_and(|outcome| consistent_merge(number, outcome))
                && fresh
                    .as_ref()
                    .is_some_and(|pull| pull.state == PullState::Merged);
        }
        let mut pulls = ctx.code.pulls;
        let mut state = pulls.write();
        state.merging = None;
        // A plane sweep may have supplied newer information about other
        // pulls while the write was outstanding.
        let update = |rows: &mut [PullRequest]| {
            if let Some(row) = rows.iter_mut().find(|row| row.number == number) {
                if let Some(updated) = &fresh {
                    row.clone_from(updated);
                } else if confirmed {
                    row.state = PullState::Merged;
                }
            }
        };
        update(&mut state.pulls);
        if let Some(rows) = state.by_chat.get_mut(&chat_id) {
            update(rows);
        }
        if confirmed {
            state.error = None;
            drop(state);
            show_toast(&ctx, format!("Merged #{number}"));
        }
    });
}

/// Dot class and word for where a pull request stands, the way
/// `status_label` does it for a chat's container.
pub(crate) const fn pull_state_label(pull: &PullRequest) -> (&'static str, &'static str) {
    match pull.state {
        PullState::Merged => ("dot on", "merged"),
        PullState::Closed => ("dot off", "closed"),
        // Draft is a flag on an open pull request, and it is the more useful
        // of the two facts: "open" is what every pull request is until it is
        // not, "draft" is why nothing can be done with this one yet.
        PullState::Open if pull.draft => ("dot off", "draft"),
        PullState::Open => ("dot on", "open"),
        PullState::Unknown => ("dot err", "state unknown"),
    }
}

/// Dot class and words for the head commit's checks.
pub(crate) const fn checks_label(checks: Checks) -> (&'static str, &'static str) {
    match checks {
        Checks::Passing => ("dot on", "checks passing"),
        Checks::Failing => ("dot err", "checks failing"),
        Checks::Pending => ("dot busy", "checks running"),
        Checks::None => ("dot off", "no checks"),
        // Not a parse failure: the manager's PAT carries Contents and Pull
        // requests, and reading check runs needs a scope of its own.
        Checks::Unknown => ("dot off", "checks unknown"),
    }
}

/// Dot class and word for a mergeability the row is not otherwise saying.
///
/// The state and checks chips beside this one name three of the four reasons
/// merging is not offered: closed, merged, draft, failing. The fourth is
/// `mergeable` itself, and it is invisible — an open pull request with passing
/// checks that GitHub says conflicts renders exactly like one it says can
/// merge, minus the button. So this chip is that fact and only that fact.
///
/// `None` where the answer is already on the row: where merging *is* offered,
/// where the pull request is not open, and where one of the other two chips is
/// already carrying the reason. Draft outranks the rest for the reason it
/// always did — marking it ready is the first move whatever else is wrong —
/// and only one reason is ever shown.
pub(crate) const fn mergeability_label(pull: &PullRequest) -> Option<(&'static str, &'static str)> {
    if !matches!(pull.state, PullState::Open)
        || pull.draft
        || matches!(pull.checks, Checks::Failing)
    {
        return None;
    }
    match pull.mergeable {
        Some(true) => None,
        Some(false) => Some(("dot err", "conflicts")),
        // Not a refusal: GitHub computes mergeability asynchronously and has
        // not answered yet. Pulling the list again is what re-asks.
        None => Some(("dot busy", "mergeability pending")),
    }
}

/// What a LIST ROW says about the newest pull request off its branch.
///
/// The number is the useful half — it is the thing you type into a browser,
/// and it is the only identifier a working tree has outside this app — so it
/// leads. The state follows as a word, from [`pull_state_label`], which is the
/// same vocabulary the pull-request screen uses; two screens with two words
/// for `draft` would be two facts to a reader.
///
/// [`PullState::Unknown`] drops the word rather than printing "state unknown"
/// on a row: the number is still true, and a row is not where a reader can do
/// anything about a state string this client has not heard of. The pull
/// request screen still says it, with a red dot, where the reader is looking
/// at that one pull request.
pub(crate) fn row_pull_word(pull: &PullRequest) -> String {
    if matches!(pull.state, PullState::Unknown) {
        return format!("#{}", pull.number);
    }
    let (_, word) = pull_state_label(pull);
    format!("#{} {word}", pull.number)
}

/// Dot and word for the build behind a row, or `None` when there is no build
/// this row can usefully report (issue #84).
///
/// `None` in three cases, and each is a decision rather than a gap:
///
/// - [`Checks::None`] — nothing runs checks on this repo. Every row on that
///   repo would carry the same words forever.
/// - [`Checks::Unknown`] — the manager's PAT cannot read check runs
///   (`summarise_checks` says so in its own doc). Fifteen rows reading "checks
///   unknown" is a credential problem announced fifteen times, and the pull
///   request screen already draws that distinction with a chip of its own,
///   one tap away, where a reader is looking at the one branch they care
///   about.
/// - the pull request is not open. A closed branch's red build is not
///   something anybody is going to fix, and `merged` / `closed` from
///   [`row_pull_word`] is already the whole story of that row.
///
/// Rejected: showing the chip unconditionally, on the argument that the wire
/// said it so the app should say it. It is the argument the app usually
/// takes, and it loses here because this row exists to answer "which of these
/// wants me" — a chip that is present on every row answers nothing, and the
/// fact is one tap away rather than absent.
pub(crate) const fn row_checks_label(pull: &PullRequest) -> Option<(&'static str, &'static str)> {
    if !matches!(pull.state, PullState::Open) {
        return None;
    }
    match pull.checks {
        Checks::Passing | Checks::Failing | Checks::Pending => Some(checks_label(pull.checks)),
        Checks::None | Checks::Unknown => None,
    }
}

/// Everything the new-session composer collected.
///
/// A struct rather than five positional arguments because four of them are
/// `Option<String>`-shaped, and a call site with three `None`s in a row is a
/// bug waiting to be written.
pub(crate) struct NewCodeChatSpec {
    pub repo: String,
    pub task: String,
    /// `provider/model`. `None` means the manager's own default, which is the
    /// one case the model pill allows it.
    pub model: Option<String>,
    /// The agent the first turn runs as — what the composer calls the mode.
    pub agent: Option<String>,
    /// What the session's branch is cut from. `None` is the repo's default.
    pub base_branch: Option<String>,
}

/// Create a new code chat and open it, sending the task as its first prompt.
///
/// `files` is passed in rather than read off a tray: the new-session screen has
/// a tray of its own ([`Ctx::new_attachments`]), and these
/// have to be lifted out of it before the create, because by the time the
/// prompt goes out the screen has been replaced by the chat it made. The tray
/// is emptied here rather than by the composer, so a create that fails leaves
/// the photos where the reader can still see them.
pub(crate) fn new_code_chat(
    ctx: &AppCtx,
    attempt: RequestId,
    spec: NewCodeChatSpec,
    files: Vec<crate::attach::PendingAttachment>,
) {
    let Some(client) = ctx.code.client.peek().clone() else {
        show_toast(ctx, "Code server not connected — check Settings");
        return;
    };
    if let Err(error) = opencode_client::ModelRef::parse(spec.model.as_deref()) {
        show_toast(ctx, error.to_string());
        return;
    }
    // A queued tap can arrive even after a manager refresh enables retry.
    {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        if state.creation_attempt != attempt || !state.creation.can_start() {
            return;
        }
        state.creation_attempt = attempt.next();
        state.creation = Creation::Pending;
    }
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        show_toast(&ctx, format!("Preparing workspace for {}…", spec.repo));
        let created = client
            .create_chat(
                &spec.repo,
                &spec.task,
                spec.model.as_deref(),
                spec.base_branch.as_deref(),
            )
            .await;
        match created {
            Ok(meta) if !meta.id.trim().is_empty() => {
                refresh_code_chats(&ctx).await;
                ctx.code.requests.clone().write().creation = Creation::Ready;
                let key = select_chat(&ctx, meta);
                // They are this chat's now, and the screen that held them is
                // gone. Left behind they would be in the tray of the *next*
                // new session, whatever repo that one is pointed at.
                ctx.code.new_attachments.clone().set(Vec::new());
                // Reconnect must preserve choices made on the creation form.
                {
                    let mut chat = ctx.code.chat;
                    let mut c = chat.write();
                    if spec.agent.is_some() {
                        c.agent.clone_from(&spec.agent);
                        c.agent_selected_by_user = true;
                    }
                    c.model.clone_from(&spec.model);
                    if spec.model.is_some() {
                        c.model_or_effort_selected_by_user = true;
                    }
                }
                // A first turn always carries text, because the task is also
                // the session's title — `can_start` is what makes that true,
                // and an attachment alone cannot start a session for the same
                // reason. So there is no files-only case to guard for here,
                // unlike in the chat composer where a photo is a message.
                if spec.task.trim().is_empty() {
                    attach_chat(&ctx, key).await;
                } else {
                    ctx.code.chat.clone().write().session_id = None;
                    ctx.code.chat.clone().write().needs_follow = true;
                    send_code_prompt(&ctx, spec.task, &files);
                }
            }
            Err(
                e @ opencode_client::CodeError::Status {
                    status: 400 | 401 | 403 | 404 | 409 | 422 | 429,
                    ..
                },
            ) => {
                ctx.code.requests.clone().write().creation = Creation::Ready;
                show_toast(&ctx, format!("Create failed: {}", e.message()));
            }
            Ok(_) | Err(_) => {
                // Titles are not unique. Never choose a prompt target from
                // a guessed match or issue a second create automatically.
                ctx.code.requests.clone().write().creation = Creation::AwaitingList;
                refresh_code_chats(&ctx).await;
            }
        }
    });
}

#[derive(Default)]
enum WorkspaceDisposition {
    #[default]
    Keep,
    Purge,
}

impl WorkspaceDisposition {
    const fn should_purge(self) -> bool {
        matches!(self, Self::Purge)
    }
}

/// Both confirmation dialogs warn that unpushed work goes with the chat.
pub(crate) fn delete_code_chat_and_workspace(ctx: &AppCtx, chat_id: String) {
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let purge = WorkspaceDisposition::Purge.should_purge();
        match client.delete_chat(&chat_id, purge).await {
            Ok(()) => {
                update_cache(&ctx, |cache| {
                    cache.chats.remove(&chat_id);
                });
                refresh_code_chats(&ctx).await;
            }
            Err(e) => show_toast(&ctx, format!("Delete failed: {e}")),
        }
    });
}

// ----------------------------------------------------------------- cache

/// Keep the initial empty cache readable by earlier app versions. The SDK
/// cannot distinguish an absent file from a decode failure, so only a
/// confirmed missing path at its configured directory permits creation.
pub(crate) fn initialize_cache(key: String) {
    use dioxus_sdk_storage::StorageBacking as _;
    if crate::state::ownership::storage_file_missing(&key) {
        CacheBacking::set(key, &CodeCache::default());
    }
}

/// The store the `code.cache` signal is written through: the same files
/// [`crate::ask_journal::Backing`] writes, on a thread that is not the one
/// drawing the screen.
///
/// # What was on the render thread, and how it got there
///
/// [`write_cache`] only mutates the signal, and the expensive half happens one
/// turn later somewhere else. `dioxus-sdk-storage` hangs a reactive task off
/// every stored signal (`dioxus-sdk-storage-0.7.0/src/lib.rs:276-299`) which
/// deep-compares the old value against the new, deep-clones it and calls
/// `save()`; `save()` reaches `serde_to_string` (`lib.rs:551-571`), which runs
/// ciborium over the WHOLE `CodeCache`, compresses it with zlib at
/// `CompressionLevel::BestSize` — level 9, the maximum-effort setting — and
/// then hex-encodes the result two characters per byte, doubling it back out.
/// `create_dir_all` + `File::create` + `write_all` finish the job
/// (`client_storage/fs.rs:32-41`).
///
/// So the work is not inside the click handler, but it is on the thread the
/// click handler blocks. That task is polled by `poll_vdom`
/// (`dioxus-desktop-0.7.10/src/webview.rs:537-590`), on the tao event loop, in
/// the same pass as `dom.render_immediate` — and every listened-to DOM event
/// gets there through `handleVirtualdomEventSync`
/// (`dioxus-interpreter-js-0.7.10/src/ts/native.ts:407`), whose body is
/// `xhr.open("POST", endpoint, false)`: a synchronous XHR that holds the
/// webview until the poll returns. Two of the six callers of [`write_cache`]
/// are the reader's own hand — [`toggle_diff_reviewed`] and [`mark_all_diff_reviewed`],
/// which is one click per file in a review.
///
/// # Why move it when it costs nothing today
///
/// Because [`CACHE_MAX_CHATS`] and [`CACHE_MAX_ITEMS`] say how much it is
/// allowed to cost tomorrow, and nothing else does. MEASURED here, this repo's
/// own prose as the corpus, the whole path from `into_writer` to `write_all`,
/// as the time the CALLING thread does not get back — before this backing, and
/// after it:
///
/// | cache | file on disk | dev | release |
/// |---|---|---|---|
/// | 1 chat, 4 short items — about the size a real one is | 878 B | 0.20 -> 0.003 ms | 0.08 -> 0.002 ms |
/// | 5 chats x 100 items | 270 KB | 85.8 -> 0.045 ms | 17.9 -> 0.031 ms |
/// | 15 x 300, 760-char items — exactly what the two constants permit | 2.4 MB | 779 -> 0.34 ms | 163 -> 0.21 ms |
///
/// What is left on the calling thread is the clone and a `HashMap::insert`
/// under a mutex, and it does not grow the way the write does: the whole work
/// still takes 779 ms, it is just no longer taken out of the frame. Making it
/// SMALLER is a different change and a deliberately separate one — the zlib
/// level is hardcoded in the dependency (`lib.rs:557`) and a key per chat is a
/// change to what is cached rather than to where it is written.
///
/// # Reopening while a write is pending
///
/// The first successful connection for a local account seeds its signal
/// from disk. Later connections revalidate the file and keep the signal,
/// which can already include another review mark. The writer stages each
/// snapshot separately and publishes it by rename unless a reconnect found
/// that destination unreadable. One pending slot per key lets a newer write
/// supersede a queued one.
///
/// The coalescing is not a bonus, it is the thing that makes deferral safe at
/// the sizes above. A plain queue would have fifteen clicks in a review put
/// fifteen full serialisations behind each other — off the render thread, but
/// nearly twelve seconds of them in a `dev` build, with the file lagging the
/// screen the whole way. Superseding gives the same last value for one write.
///
/// What it costs is a crash window: the app dying between a click and the
/// writer finishing loses the last cache write, where before it could only lose
/// a click the vdom had not been polled for yet. That window is one thread
/// wakeup plus the 0.20 ms the write takes, this is a cache the server is
/// authoritative for, and the `diff_seen` marks are the only thing in it a
/// reader would notice missing.
///
/// # Which writes can wait
///
/// `settings` is small. `lost_asks`
/// is the one that must NOT move: `crate::ask_journal`'s whole argument is that
/// the note is written at the moment the ask ARRIVES, because the case it
/// exists for is a process that never runs Rust again — and a journal entry
/// handed to a background thread is an entry that iOS jetsam can eat. The code
/// cache is the opposite kind of data and the only one whose size is
/// unbounded-by-design.
///
/// [`crate::ask_journal::Backing`] handles serialization in the same directory
/// as the journal. The target key carries its namespace into the writer.
#[derive(Clone, Debug)]
pub(crate) struct CacheBacking;

impl dioxus_sdk_storage::StorageBacking for CacheBacking {
    type Key = String;

    /// Reads are synchronous so the first paint can show cached history.
    fn get<T: serde::de::DeserializeOwned + Clone + 'static>(key: &String) -> Option<T> {
        <crate::ask_journal::Backing as dioxus_sdk_storage::StorageBacking>::get(key)
    }

    fn set<T: Serialize + Send + Sync + Clone + 'static>(key: String, value: &T) {
        // The clone is the only cost left on this thread, and it is one the
        // caller was already paying twice over: `save_to_storage_on_change`
        // clones the value to keep as `old` (`lib.rs:291`) and `LocalStorage`
        // clones it again before writing (`client_storage/fs.rs:61`).
        let value = value.clone();
        let target = key.clone();
        enqueue_cache_write(
            key,
            Box::new(move || crate::state::ownership::replace_file(&target, &value)),
        );
    }
}

/// One deferred write, with the value it is going to write already inside it.
type PendingWrite = Box<dyn FnOnce() -> Result<(), ()> + Send + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CacheWriteResult {
    Stored,
    Failed,
}

// Test barriers and counters share the queue with real writes.
#[cfg(test)]
fn queue_cache_write(key: String, write: Box<dyn FnOnce() + Send>) {
    enqueue_cache_write(
        key,
        Box::new(move || {
            write();
            Ok(())
        }),
    );
}

fn perform_cache_write(key: &str, write: PendingWrite) {
    let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(write)) {
        Ok(Ok(())) => CacheWriteResult::Stored,
        Ok(Err(())) | Err(_) => CacheWriteResult::Failed,
    };
    if outcome == CacheWriteResult::Failed {
        warn!("Code cache write failed");
    }
    #[cfg(test)]
    {
        WRITE_OUTCOMES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.to_owned(), outcome);
    }
    #[cfg(not(test))]
    let _ = key;
}

#[cfg(test)]
static WRITE_OUTCOMES: std::sync::LazyLock<std::sync::Mutex<HashMap<String, CacheWriteResult>>> =
    std::sync::LazyLock::new(std::sync::Mutex::default);

/// The writer thread's mailbox: at most one outstanding write per key, and
/// whether one is being performed right now.
///
/// `in_flight` is not bookkeeping for its own sake — it is the difference
/// between "the queue is empty" and "the disk is up to date", and
/// `drain_cache_writes` needs the second one.
#[derive(Default)]
struct WriteQueue {
    pending: HashMap<String, PendingWrite>,
    in_flight: bool,
}

/// The mailbox, and the condition variable that wakes whoever is waiting on
/// it — the writer for work, a drainer for quiet.
fn write_queue() -> &'static (std::sync::Mutex<WriteQueue>, std::sync::Condvar) {
    static QUEUE: std::sync::OnceLock<(std::sync::Mutex<WriteQueue>, std::sync::Condvar)> =
        std::sync::OnceLock::new();
    QUEUE.get_or_init(|| {
        (
            std::sync::Mutex::new(WriteQueue::default()),
            std::sync::Condvar::new(),
        )
    })
}

/// Hand a write to the writer thread, starting it if this is the first.
///
/// The fallback is deliberate rather than defensive: if the thread cannot be
/// spawned at all then the choice is between the old cost and no cache, and the
/// old cost was measured at 0.20 ms on a real one.
#[expect(
    clippy::significant_drop_tightening,
    reason = "the guard is the condition variable's: `notify_all` has to be called while \
              it is still held, or a writer between its predicate and its `wait` misses \
              the wakeup and sleeps on a queue that is not empty"
)]
fn enqueue_cache_write(key: String, write: PendingWrite) {
    static WRITER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let running = *WRITER.get_or_init(|| {
        std::thread::Builder::new()
            .name("code-cache-writer".to_owned())
            .spawn(writer_loop)
            .is_ok()
    });
    if !running {
        perform_cache_write(&key, write);
        return;
    }
    let (mailbox, wake) = write_queue();
    let mut queue = mailbox
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    queue.pending.insert(key, write);
    wake.notify_all();
}

/// Take writes one at a time, newest-per-key, forever.
///
/// Serialization and replacement run outside the lock. A failed write
/// leaves the worker available for later snapshots.
#[expect(
    clippy::significant_drop_tightening,
    reason = "the guard is what `Condvar::wait` consumes and hands back, so the loop \
              cannot drop it early; the one place it IS dropped early is the block \
              around the take, which is what keeps the write itself off the lock"
)]
fn writer_loop() {
    let (mailbox, wake) = write_queue();
    loop {
        let (key, write) = {
            let mut queue = mailbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            loop {
                if let Some(key) = queue.pending.keys().next().cloned() {
                    if let Some(write) = queue.pending.remove(&key) {
                        queue.in_flight = true;
                        break (key, write);
                    }
                }
                queue.in_flight = false;
                wake.notify_all();
                queue = wake
                    .wait(queue)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        perform_cache_write(&key, write);
        let mut queue = mailbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        queue.in_flight = false;
        wake.notify_all();
    }
}

/// Block until every queued write has been performed.
///
/// Tests that inspect the file must wait for the writer. A reconnect
/// checks the file and keeps the live signal without draining the queue.
#[cfg(test)]
pub(crate) fn drain_cache_writes() -> HashMap<String, CacheWriteResult> {
    let (mailbox, wake) = write_queue();
    let mut queue = mailbox
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    while !queue.pending.is_empty() || queue.in_flight {
        queue = wake
            .wait(queue)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
    drop(queue);
    WRITE_OUTCOMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Write-through of the open chat's transcript into the persisted cache,
/// truncated and LRU-capped.
pub(crate) fn write_cache(ctx: &AppCtx) {
    let chat = ctx.code.chat.peek();
    let Some(chat_id) = chat.chat_id.clone() else {
        return;
    };
    let mut items = chat.items.clone();
    if let Some(index) = chat.optimistic_index {
        items.remove(index);
    }
    if items.len() > CACHE_MAX_ITEMS {
        items.drain(..items.len() - CACHE_MAX_ITEMS);
    }
    let entry = CachedChat {
        title: chat.title.clone(),
        session_id: chat.session_id.clone(),
        items,
        diff_seen: ctx.code.diff.peek().marks(),
        updated: now_secs(),
    };
    drop(chat);
    update_cache(ctx, |c| {
        c.chats.insert(chat_id, entry);
        while c.chats.len() > CACHE_MAX_CHATS {
            if let Some(oldest) = c
                .chats
                .iter()
                .min_by_key(|(_, v)| v.updated)
                .map(|(k, _)| k.clone())
            {
                c.chats.remove(&oldest);
            } else {
                break;
            }
        }
    });
}

fn update_cache(ctx: &AppCtx, update: impl FnOnce(&mut CodeCache)) {
    if let Some(mut cache) = *ctx.code.cache.peek() {
        update(&mut cache.write());
    }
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
