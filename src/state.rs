//! App-wide state: connection lifecycle, the event pump that folds ACP
//! session updates into the chat transcript, and persisted settings.
//!
//! Every task that must outlive the screen that started it (the event pump,
//! reconnects, RPC calls that navigate, toast timers) is spawned with
//! `spawn_forever` onto the root scope — a plain `spawn` belongs to the
//! current component and is cancelled when that screen unmounts.

pub(crate) mod ownership;
use crate::ask_journal::{self, JournalKey};
use dioxus_sdk_storage::StorageBacking as _;
use ownership::{is_current, AccountChoice, Accounts, Backend, GooseSessionId, Owner, RequestId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher as _, RandomState};
use std::rc::Rc;
use std::time::Duration;

use dioxus::dioxus_core::{spawn_forever, Task};
use dioxus::prelude::*;
use goose_acp_client::{
    AcpClient, AcpError, AcpEvent, ConfigOption, ConnectConfig, DisconnectCause, MessageChunk,
    PermissionRequest, PermissionToken, SessionInfo, SessionKind, SessionListResponse,
    SessionQuery, SessionUpdate, ToolCallContent, ToolCallUpdate,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Settings,
    Sessions,
    Chat,
}

/// Which destination's stack is on screen. Each tab keeps its own navigation
/// state (`AppCtx::screen` for Home, `AppCtx::code_screen` for Code), so
/// switching tabs never resets where you were.
///
/// The routing that reads this is `src/nav.rs`; a feature adds a variant here
/// and a row there, and nothing else in the shell changes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Home,
    Code,
    Recipes,
    Skills,
    Scheduler,
    Extensions,
    // Session history (PR 7) gets no variant: it is the Chats list growing
    // kinds, rename and search, not a destination of its own.
}

/// `serde(default)` is load-bearing TWICE, and the second use is what let this
/// reach the disk at all.
///
/// The first: settings persisted by an older build lack the code-agent fields,
/// and a parse failure would silently wipe the saved goose server config (the
/// storage layer falls back to `Default`).
///
/// # The two secrets are never written, by construction
///
/// This struct holds `secret_key` and `code_password` in the clear, and the
/// standing rule in this repo is that secrets move by reference. A plain file
/// with a credential in it is a change to the app's threat model rather than a
/// bug fix — so the two fields are `#[serde(skip_serializing)]` and the file
/// CANNOT hold one, however the form is filled in. That is not a promise about
/// how the writer behaves; it is a promise about what the serializer emits, and
/// `the_saved_settings_file_holds_no_credential` round-trips a filled-in
/// `Settings` through the real store to say so.
///
/// The second use of `serde(default)` is what makes that survivable in a
/// development build. A missing field is filled from `Settings::default()`,
/// which is where `dev_seed!` lives — so a build carrying
/// `GOOSE_DEV_SECRET_KEY` refills it on every launch even though the last save
/// wrote it nowhere. Without the container attribute the same code would
/// deserialize the two skipped fields as `String::new()` and the documented
/// local workflow would become "retype two secrets per launch"; a release build
/// expands every seed to `""` and the whole mechanism is a no-op there.
///
/// The other four fields ARE persisted, and a stored value REPLACES the default
/// rather than merging with it (`new_storage_entry` is
/// `get().unwrap_or_else(init)`). No merge was added for them, deliberately: a
/// merge that refilled an empty field from a fresh default would make a field
/// impossible to CLEAR — clear the working directory, restart, and the seed is
/// back — and the harm a merge was proposed for is the two secrets, which the
/// paragraph above already answers.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub server_url: String,
    /// NEVER PERSISTED. See the type's own note: the file may not hold a
    /// credential, and `serde(default)` refills this from `dev_seed!` on load
    /// so a development build does not pay for that with a retype per launch.
    #[serde(skip_serializing)]
    pub secret_key: String,
    pub fingerprint: String,
    pub working_dir: String,
    /// Code-agent gateway on the brain, e.g. `https://brain.tailnet.ts.net:4300`.
    pub code_server_url: String,
    /// `OPENCODE_SERVER_PASSWORD`. Never persisted, for `secret_key`'s reason.
    #[serde(skip_serializing)]
    pub code_password: String,
}

/// A compile-time seed for a development build.
///
/// Installing over the app wipes its container, so every rebuild otherwise
/// means retyping four fields before anything can be tested against a local
/// server. Setting these when you build fills them in instead:
///
/// ```sh
/// GOOSE_DEV_SERVER_URL=http://127.0.0.1:3285 \
/// GOOSE_DEV_SECRET_KEY=mock-secret \
/// GOOSE_DEV_CODE_URL=http://127.0.0.1:4399 \
/// GOOSE_DEV_CODE_PASSWORD=... \
///   dx build --platform ios
/// ```
///
/// Against a real brain rather than the mocks, add `GOOSE_DEV_FINGERPRINT`:
/// a `goose serve` holding its own TLS is self-signed, and without the pin the
/// client falls back to chain verification and refuses the certificate.
///
/// # A SEED IS ONLY THE DEFAULT, AND A SAVED FILE OUTRANKS IT
///
/// This macro is read by `Settings::default()`, and since #220 `settings` is
/// fs-backed: a saved `settings` file is loaded in PREFERENCE to that default,
/// so the seeds decide only on a machine that has never pressed Save. Until
/// #220 the two were the same thing — `use_persistent` was in-memory
/// `SessionStorage` off wasm and nothing survived a restart — which is why this
/// doc, and `scripts/serve-real.sh` with it, used to say the fields simply
/// arrive filled.
///
/// EXACTLY FOUR FIELDS ARE OUTRANKED, and the interesting half is which are
/// not. `server_url`, `fingerprint`, `working_dir` and `code_server_url` are
/// what the file holds, so a stored value replaces the seed. `secret_key` and
/// `code_password` are `#[serde(skip_serializing)]`, so they are MISSING from
/// every saved file and `serde(default)` refills them from here on each load —
/// the two seeds that cannot be beaten are the two that are never written.
///
/// The failure that correction is worth is silent and points the WRONG WAY
/// (#279): `scripts/serve-real.sh` printed `ai-brain...:3284` while the app
/// connected to `127.0.0.1:3285`, a mock left over from a capture run the day
/// before, and the reader trusts the launcher because the launcher is the thing
/// they just ran. It failed loudly only because that mock happened to be dead;
/// a live one would have looked entirely correct. That launcher now decodes the
/// saved file and names any field that disagrees, and takes `--fresh` to move
/// it aside — but the ordering is this macro's to document, not a script's.
///
/// `option_env!` is read by the COMPILER, not at run time. Cargo does track it
/// — rustc records env dependencies in its dep-info, so changing a seed does
/// rebuild this crate, and no `build.rs` is needed to make that happen
/// (measured, because the opposite is an easy thing to assume). What it cannot
/// do is reach a `dx serve` that was started without the variables set: the
/// value is baked from the environment of the process that BUILDS, so an
/// already-running server keeps handing out whatever it was launched with.
/// Every field arriving empty means the build ran without the seeds, not that
/// the app ignored them.
///
/// A release build expands to an empty string no matter what was set, so a
/// development endpoint cannot ride along into one.
macro_rules! dev_seed {
    ($name:literal) => {{
        #[cfg(debug_assertions)]
        {
            option_env!($name).unwrap_or("").to_owned()
        }
        #[cfg(not(debug_assertions))]
        {
            String::new()
        }
    }};
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server_url: dev_seed!("GOOSE_DEV_SERVER_URL"),
            secret_key: dev_seed!("GOOSE_DEV_SECRET_KEY"),
            // Seeded like the rest, and it has to be: a `goose serve` that
            // holds its own TLS presents a SELF-SIGNED certificate, so an empty
            // fingerprint is not "no pinning, carry on" — `parse_fingerprint`
            // returns `Ok(None)`, the client falls back to ordinary chain
            // verification, and the connection fails. Every other field could
            // be seeded and the run would still not reach a real brain.
            fingerprint: dev_seed!("GOOSE_DEV_FINGERPRINT"),
            working_dir: dev_seed!("GOOSE_DEV_WORKING_DIR"),
            code_server_url: dev_seed!("GOOSE_DEV_CODE_URL"),
            code_password: dev_seed!("GOOSE_DEV_CODE_PASSWORD"),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum ConnState {
    Disconnected,
    Connecting,
    Connected { agent: String },
    Failed(String),
}

impl ConnState {
    pub(crate) const fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }
}

/// One rendered transcript item. Serde derives exist for the Code tab's
/// on-device transcript cache (issue #2, A11) — goose chats are never cached.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ChatItem {
    User {
        text: String,
        /// Files sent with this message. A field rather than an item of its
        /// own, so an attachment cannot shift the indices `marks` and
        /// `CodeChatState::part_index` hold into `items` — and because one
        /// message with three photos is one turn, not four.
        ///
        /// `serde(default)` is load-bearing the same way it is on `Settings`:
        /// a transcript cached by an older build has no such field, and a
        /// parse failure would take the whole cache down with it.
        #[serde(default)]
        attachments: Vec<crate::attach::Attachment>,
    },
    Assistant {
        message_id: Option<String>,
        text: String,
    },
    Thought {
        message_id: Option<String>,
        text: String,
    },
    Tool {
        id: String,
        title: String,
        kind: String,
        status: String,
        output: String,
        /// The same result, still structured — ACP's `content` array as
        /// [`ToolCallContent`], which is where a file edit keeps its path and
        /// BOTH halves of its text.
        ///
        /// ALONGSIDE `output`, not instead of it. `output` is
        /// `content_text()`, byte for byte what it has always been, and the
        /// `<pre>` under every other kind of tool result still renders it; it
        /// is also not derivable from this field, because
        /// [`apply_tool_update`] falls back to `raw_output` when the content
        /// array is empty. Two views of one result, and the flat one is the
        /// one that must not move.
        ///
        /// A diff is dropped TWICE on the way to a transcript when this is
        /// missing: `content_text` flattens `{"type":"diff"}` to
        /// `"[diff: path]"` plus the new text — #191 fixed that half in the
        /// client — and then this item flattened it again. The deletions are
        /// the half a reader opens a diff for, and nothing downstream could
        /// recover them by parsing prose the server never promised.
        ///
        /// `serde(default)` for the reason it is on `User::attachments`: a
        /// transcript cached by an older build carries no such field, and a
        /// parse failure would take the whole cache down rather than one item.
        #[serde(default)]
        contents: Vec<ToolCallContent>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReplayStatus {
    Loading,
    Incomplete,
    Complete,
}

impl ChatState {
    pub(crate) const fn loading(&self) -> bool {
        matches!(self.replay, Some(ReplayStatus::Loading))
    }

    pub(crate) const fn can_send(&self) -> bool {
        !self.running && matches!(self.replay, None | Some(ReplayStatus::Complete))
    }
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct ChatState {
    pub session_id: Option<String>,
    pub cwd: String,
    pub title: String,
    pub items: Vec<ChatItem>,
    /// Where a long pause happened: `(index of the item after the pause,
    /// unix seconds)`. Kept beside `items` rather than as an item of its own
    /// because `CodeChatState::part_index` holds indices into that vector and
    /// inserting into it would silently misroute streamed part updates.
    pub marks: Vec<(usize, i64)>,
    /// When the last item was appended, for deciding the above.
    pub last_at: i64,
    pub running: bool,
    /// None means no replay attempted. A new draft can send immediately
    /// but its first reopen still asks Goose for history.
    pub replay: Option<ReplayStatus>,
    /// Local bubbles have no ACP message ID. Their indices remain stable
    /// until the entire transcript is replaced by a session/load.
    pub deliveries: Vec<(usize, Delivery)>,
    /// What the transcript knew about its attachments before a replay
    /// cleared it, waiting for the replay to bring them back so it can hand
    /// each one its name and its picture again. See
    /// `crate::attach::sent_attachments` for why goose needs this and the
    /// Code tab does not.
    pub attach_replay: Vec<crate::attach::Attachment>,
}

/// Context-window usage: (tokens used, context limit).
pub(crate) type Usage = (u64, u64);

/// Unsupported is a capability verdict. A failed request remains retryable
/// and leaves the last successful rows available to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListStatus {
    Initial,
    Loading,
    Ready,
    Refreshing,
    Unsupported,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteList<T> {
    pub items: Vec<T>,
    pub status: ListStatus,
    /// A failure that must stay on screen after a toast would fade.
    pub inline_error: Option<String>,
    latest: RequestId,
}

pub(crate) struct ListRequest {
    owner: Owner,
    id: RequestId,
}

impl<T> Default for RemoteList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> RemoteList<T> {
    pub(crate) fn new() -> Self {
        Self {
            items: Vec::new(),
            status: ListStatus::Initial,
            inline_error: None,
            latest: RequestId::default(),
        }
    }

    pub(crate) const fn loading(&self) -> bool {
        matches!(self.status, ListStatus::Loading | ListStatus::Refreshing)
    }

    pub(crate) const fn unsupported(&self) -> bool {
        matches!(self.status, ListStatus::Unsupported)
    }

    /// A quiet poll competes with user refreshes without arming a spinner.
    pub(crate) fn claim(&mut self, ctx: &AppCtx) -> ListRequest {
        self.latest = self.latest.next();
        ListRequest {
            owner: ctx.goose_owner.peek().clone(),
            id: self.latest,
        }
    }

    pub(crate) fn accepts(&self, ctx: &AppCtx, request: &ListRequest) -> bool {
        ownership::accepts_reply(
            &ctx.goose_owner.peek(),
            self.latest,
            &request.owner,
            request.id,
        )
    }

    pub(crate) fn begin(&mut self) {
        self.status = if self.items.is_empty()
            && !matches!(self.status, ListStatus::Ready | ListStatus::Refreshing)
        {
            ListStatus::Loading
        } else {
            ListStatus::Refreshing
        };
        self.inline_error = None;
    }

    pub(crate) fn settle(&mut self, items: Vec<T>) {
        self.items = items;
        self.status = ListStatus::Ready;
        self.inline_error = None;
    }

    /// Reconnecting can fail before any new list starts. Retire the old
    /// spinner immediately while keeping the last readable rows.
    const fn retire(&mut self) {
        self.latest = self.latest.next();
        self.status = match self.status {
            ListStatus::Loading => ListStatus::Initial,
            ListStatus::Refreshing => ListStatus::Ready,
            other => other,
        };
    }

    /// Closing and reopening the same job must retire its outstanding history.
    pub(crate) fn clear(&mut self) {
        self.latest = self.latest.next();
        self.items.clear();
        self.status = ListStatus::Initial;
        self.inline_error = None;
    }

    /// A failure over readable rows gets a toast. On an empty screen its
    /// explanation must stay visible until the next attempt.
    pub(crate) fn fail(&mut self, error: &AcpError) -> Option<String> {
        if error.is_unsupported() {
            self.items.clear();
            self.inline_error = None;
            self.status = ListStatus::Unsupported;
            return None;
        }
        self.status = ListStatus::Failed;
        let message = error.to_string();
        if self.items.is_empty() {
            self.inline_error = Some(message);
            return None;
        }
        Some(message)
    }
}

/// Feature actions survive navigation, but each resumption after an await
/// must still belong to the connection that accepted the action. In
/// particular, an old edit must never start a follow-up fetch on a new client.
pub(crate) fn spawn_goose(ctx: &AppCtx, task: impl std::future::Future<Output = ()> + 'static) {
    let ctx = *ctx;
    let owner = ctx.goose_owner.peek().clone();
    let mut task = Box::pin(task);
    spawn_forever(std::future::poll_fn(move |cx| {
        if ctx.owns_goose(&owner) {
            task.as_mut().poll(cx)
        } else {
            std::task::Poll::Ready(())
        }
    }));
}

/// Claim synchronously, before spawning. The callback publishes warnings
/// only after the same owner and request check that protects the rows.
pub(crate) fn load_remote<T: 'static, R>(
    ctx: &AppCtx,
    mut slot: Signal<RemoteList<T>>,
    fetch: impl std::future::Future<Output = Result<R, AcpError>>,
    rows: impl FnOnce(R) -> Vec<T>,
) -> impl std::future::Future<Output = ()> {
    let ctx = *ctx;
    let request = slot.write().claim(&ctx);
    slot.write().begin();
    async move {
        if !ctx.owns_goose(&request.owner) {
            return;
        }
        let result = fetch.await;
        if !slot.peek().accepts(&ctx, &request) {
            return;
        }
        match result {
            Ok(response) => {
                let items = rows(response);
                slot.write().settle(items);
            }
            Err(e) => {
                let toast = slot.write().fail(&e);
                if let Some(message) = toast {
                    show_toast(&ctx, message);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct AppCtx {
    pub screen: Signal<Screen>,
    pub settings: Signal<Settings>,
    pub goose_owner: Signal<Owner>,
    pub goose_attempt: Signal<RequestId>,
    pub goose_login: Signal<bool>,
    pub accounts: Signal<Accounts>,
    pub active_journal: Signal<Option<(ownership::StoredKey, Journal)>>,
    pub conn: Signal<ConnState>,
    pub client: Signal<Option<AcpClient>>,
    pub want_connected: Signal<bool>,
    pub sessions: Signal<Vec<SessionInfo>>,
    /// The request that would fetch the *next* page of the chats list, or
    /// `None` when the list is complete. It carries the filters as well as
    /// the cursor because the server refuses a cursor that arrives beside
    /// different filters — see [`SessionQuery`].
    pub sessions_next: Signal<Option<SessionQuery>>,
    pub sessions_loading: Signal<bool>,
    /// What is typed in the chats search box. Not component-local: the field
    /// debounces into it, and the "Load more" button a screen away has to ask
    /// what is being searched before it asks for another page.
    pub sessions_query: Signal<String>,
    /// Which `session/list` fetch owns the list. Two can be in flight at once
    /// — tap "Load more", then type in the search box — and they answer in
    /// whatever order the server chooses; a response that is no longer the
    /// newest writes nothing at all. The Code tab's `code_epoch` below parks a
    /// stale SSE pump the same way, and this is deliberately the same shape.
    pub sessions_epoch: Signal<u64>,
    pub chat: Signal<ChatState>,
    /// Sessions with a turn currently in flight (client-side view).
    pub running_sessions: Signal<HashSet<String>>,
    /// Each session has one active turn. Keep its recovery in the same
    /// account across a reconnect, including while another chat is open.
    pub goose_turns: Signal<HashMap<String, GooseTurn>>,
    pub replay_drain: Signal<Option<mpsc::UnboundedSender<tokio::sync::oneshot::Sender<()>>>>,
    /// Home has committed the first prompt, but it cannot be cancelled as
    /// a running turn until the model choice has settled.
    pub pending_first_prompts: Signal<HashSet<String>>,
    /// A session/new reply can reuse an ID. Keep its identity after the
    /// first prompt succeeds so pending deletes still match the same chat.
    pub session_creations: Signal<HashMap<String, RequestId>>,
    /// A local row makes a newly created draft reachable before Goose
    /// includes it in session/list.
    pub draft_sessions: Signal<HashMap<String, DraftSession>>,
    /// Only inactive composers live here. An existing chat can have
    /// unsent input without acquiring a local row.
    pub chat_drafts: Signal<HashMap<String, ChatDraft>>,
    /// A picker can outlive an observed deletion and reuse of the same
    /// session ID within one local account.
    pub goose_picker_generations: Signal<HashMap<String, u64>>,
    /// FIFO of unanswered `session/request_permission` requests. Every entry
    /// MUST eventually be answered (or the transport dropped) — the agent's
    /// turn blocks on it.
    pub goose_pending_permissions: Signal<Vec<PermissionRequest>>,
    /// The actor assigns a new token even if the server reuses an ID.
    pub permission_tokens: Signal<HashMap<Value, PermissionToken>>,
    /// A completion belongs to one specific write, even if a cancellation
    /// frees its request ID for reuse before the task wakes up.
    pub permission_writes: Signal<HashMap<Value, Rc<[JournalKey]>>>,
    /// Asks whose answer never reached goose, and what became of the round
    /// they belonged to.
    ///
    /// Written when an ask ARRIVES, not when it is lost. See
    /// [`crate::ask_journal`] for why that is the whole design, and
    /// `docs/permission-durability.md` section 0 for the measurement it is
    /// built against: the round is destroyed on the server, nothing here
    /// recovers it, and this exists so the loss is stated rather than silent.
    ///
    /// The one signal in this struct backed by a real file. Its own storage
    /// key, never merged into `settings`: the backing rewrites a key's whole
    /// file with no fsync and no atomic rename, so the blast radius of a torn
    /// write has to be the journal.
    pub permission_journal: Signal<Vec<crate::ask_journal::AskRecord>>,
    pub usage: Signal<Option<Usage>>,
    /// Session config the agent offers — provider, model, mode, thinking
    /// effort — with the model list already in it. Arrives with session/new
    /// and `session/load`, and is refreshed by `config_option_update`.
    pub config_options: Signal<Vec<ConfigOption>>,
    pub config_requests: Signal<ConfigRequests>,
    /// What is typed in the goose composer but not yet sent.
    ///
    /// Not component-local, for the same reason `code_draft` below is not:
    /// navigating away unmounts the view and a `use_signal` draft dies with
    /// the scope. Two of the screens arriving after this one fill it in from
    /// elsewhere — a recipe's prompt, a scheduled run's instructions — which
    /// only works if the draft outlives the screen that shows it.
    pub chat_draft: Signal<String>,
    pub home_draft: Signal<String>,
    /// A later open or create supersedes a pending request to navigate.
    pub chat_start_request: Signal<RequestId>,
    pub unsent_prompts: Signal<Vec<UnsentPrompt>>,
    pub toast: Signal<Option<String>>,
    pub toast_timer: Signal<ToastTimer>,
    /// Files picked in the goose composer and not yet sent.
    ///
    /// On the context rather than in the view because the picker is one
    /// document-level listener installed at the app root (`src/attach.rs`
    /// says why the gesture has to live there), and it has to be able to hand
    /// what it read to a composer it does not own.
    pub attachments: Signal<Vec<crate::attach::PendingAttachment>>,
    /// The picks the browser is still reading. Held so the tray can say so:
    /// resizing three photos takes seconds, and a composer that just sits
    /// there is indistinguishable from one that lost the pick.
    ///
    /// A list, and each entry naming its own pick and conversation, because
    /// two reads can overlap and either can outlive the chat it was started
    /// in — see `crate::attach::Pick`.
    pub attach_reading: Signal<Vec<crate::attach::Pick>>,

    // ---- Code tab (per-chat OpenCode containers on the brain; src/code.rs) ----
    pub tab: Signal<Tab>,
    /// The navigation drawer. It replaced a bottom tab bar, which cost 100px
    /// of every screen to show two destinations.
    pub drawer_open: Signal<bool>,

    /// WHETHER THE WINDOW'S RIGHT-HAND INSPECTOR IS SHOWING.
    ///
    /// FS-BACKED, and the first key here that was: `use_persistent` builds
    /// over `SessionStorage`, which on every non-wasm target this app builds
    /// for is an in-memory `HashMap` — the trap written up further down this
    /// file — so a flag stored through it is forgotten by the next launch and
    /// nothing says so. `crate::ask_journal::Backing` is `LocalStorage`, and
    /// `the_journals_storage_backing_really_reaches_the_disk` is the existing
    /// proof that it writes a file. `code_cache` and `settings` joined it in
    /// #220's two halves, so all four persisted keys are on one store now.
    ///
    /// ON `AppCtx` AND NOT LOCAL TO `AppShell`, which is where `nav_open` and
    /// `library_open` correctly live. Those two are deliberately not persisted
    /// and so owe no test; this one is, and `AppShell` cannot be mounted — it
    /// calls `dioxus::desktop::window()`. A persisted flag no test can reach
    /// is a flag that silently stops persisting.
    ///
    /// DEFAULT OPEN. The nav's opposite rule is not a precedent against it:
    /// that comment argues a remembered-shut NAV opens one day into a window
    /// with no navigation in it, and losing the inspector loses commentary,
    /// not the ability to get anywhere.
    #[cfg_attr(
        any(target_os = "ios", target_os = "android"),
        expect(
            dead_code,
            reason = "the inspector is the desktop shell's until the phone \
                      grows a third column, at which point this expectation \
                      fails and takes itself out"
        )
    )]
    pub inspector_open: Signal<bool>,
    pub code_screen: Signal<crate::code::CodeScreen>,
    pub code_client: Signal<Option<opencode_client::CodeClient>>,
    pub code_owner: Signal<ownership::Owner>,
    pub code_connect_request: Signal<ownership::RequestId>,
    pub code_requests: Signal<crate::code::CodeRequests>,
    pub code_conn: Signal<ConnState>,
    pub code_chats: Signal<Vec<opencode_client::ChatMeta>>,
    pub code_chats_loading: Signal<bool>,
    pub code_repos: Signal<Vec<opencode_client::RepoEntry>>,
    pub code_repos_status: Signal<crate::code::PickerStatus>,
    /// The chat servers' model catalogue — names, context windows and
    /// thinking-effort tiers. Fetched once, on the first open of a picker that
    /// needs it, and kept for the app's whole run. The new-session screen has
    /// no chat of its own, so it borrows a running one to ask
    /// (`crate::code::catalogue_donor`).
    pub code_models: Signal<Vec<opencode_client::ModelInfo>>,
    pub code_models_loading: Signal<bool>,
    /// The open chat's agents — what the composer's mode chip picks between,
    /// and what its label is resolved out of.
    ///
    /// Fetched quietly as part of opening a chat, because a chip that names
    /// the mode has to be told what the modes are; the tap on the chip is a
    /// loud retry for the case where that failed. Dropped when another chat is
    /// opened, because a repository can define agents of its own.
    pub code_agents: Signal<Vec<opencode_client::Agent>>,
    /// The id of the chat whose container answered `code_agents`, or empty.
    ///
    /// The list is a *repository's* as much as a server's, so "some list is
    /// already here" is not the same question as "the right list is here". The
    /// new-session screen is where the difference shows: it borrows a
    /// container to ask, and without this it would keep showing the agents of
    /// whichever chat was last opened however many times its repo pill moved.
    pub code_agents_from: Signal<String>,
    pub code_agents_loading: Signal<bool>,
    /// The branches of the repo the new-session screen is pointed at.
    /// Answered by the manager from GitHub with its own credential, so it
    /// wakes no container — the same plane `code_pulls` is fetched on.
    pub code_branches: Signal<crate::code::BranchList>,
    pub code_chat: Signal<crate::code::CodeChatState>,
    /// Pending permission asks from code chats, tagged by chat id. A separate
    /// queue from `goose_pending_permissions` by construction: goose and `OpenCode` ids can
    /// never collide or be cross-answered.
    ///
    /// The open chat's asks arrive on its event stream; every other chat's
    /// come from the manager's aggregate over running containers
    /// (`crate::code::refresh_code_permissions`).
    pub code_permissions: Signal<Vec<(String, opencode_client::CodePermission)>>,
    /// Requests answered locally or remotely, kept until the
    /// server stops reporting them as pending.
    ///
    /// The aggregate is a snapshot: one taken a moment before a reply landed
    /// still lists the ask, and merging it would put the panel back under the
    /// thumb that just dismissed it. A tombstone that clears itself when the
    /// server agrees is the smallest thing that cannot get stuck — and a
    /// reply that *fails* removes its own, so an ask still blocking the agent
    /// comes back rather than being hidden by a lie.
    pub code_answered: Signal<HashSet<crate::code::PermissionKey>>,
    /// On-device transcript cache — instant open while a chat's container
    /// wakes, read-only offline. Server history stays authoritative.
    pub code_cache: Signal<Option<Signal<crate::code::CodeCache>>>,
    /// Bumped whenever a different code chat is opened; stale SSE pumps
    /// observe the change and exit.
    ///
    /// Not the list poll's business, and it used to be: reading this on the
    /// ten-second tick meant the first tap on any row retired the loop that
    /// carries the pending-ask aggregate, and nothing ever started another.
    /// The poll has `code_poll` for that.
    pub code_epoch: Signal<u64>,
    /// Generation of the chat-list poll loop. A loop retires when a newer one
    /// takes its place, and for no other reason.
    pub code_poll: Signal<u64>,
    /// The chat whose SSE stream is pumping events into the app, if any.
    ///
    /// Which is not the same question as "which chat is open": `code_chat`
    /// keeps its chat id after you back out to the list, and a stream can die
    /// for good while it does. This says who is genuinely speaking for a
    /// chat, and so who the manager's aggregate must not overrule — and, the
    /// moment the stream ends, must take back over
    /// (`crate::code::merge_permission_report`).
    pub code_stream: Signal<Option<crate::code::StreamKey>>,
    /// The review screen's state for the open chat. Deliberately not a field
    /// on `CodeChatState`: the chat screen clones its whole state on every
    /// keystroke, and parsed whole-file patches are the largest thing this
    /// tab holds.
    pub code_diff: Signal<crate::code::DiffState>,
    /// The pull-request screen's state for the open chat: what this chat's
    /// branch has open on GitHub. Fetched on chat open — the route is the
    /// manager's own GitHub call and never reaches the container, so unlike
    /// the diff it costs nothing and does not wait for a wake.
    pub code_pulls: Signal<crate::code::PullsState>,
    /// Review screen: soft-wrap long code lines (the default) or scroll them
    /// horizontally. One switch for the whole screen rather than one per
    /// file, so flipping it does not leave a handful of independent scroll
    /// offsets to chase. Session-scoped on purpose — it is an escape hatch
    /// for a particular diff, not a setting.
    pub code_diff_wrap: Signal<bool>,
    /// What is typed in the code composer but not yet sent.
    ///
    /// Not component-local, because the review screen is a screen: opening it
    /// unmounts `CodeChatView` and a `use_signal` draft dies with the scope.
    /// The one workflow the review screen exists for — type a correction, go
    /// check what the agent actually changed, come back and send — was the
    /// one that silently lost what you had written.
    pub code_draft: Signal<String>,
    /// Files picked in the code composer and not yet sent. Separate from
    /// `attachments` for the same reason `code_draft` is separate from the
    /// goose draft: they are different conversations.
    pub code_attachments: Signal<Vec<crate::attach::PendingAttachment>>,
    /// Files picked on the new-session composer and not yet sent.
    ///
    /// Its own tray for the same reason it has its own conversation key
    /// (`crate::code::NEW_CONVERSATION`): the session it belongs to does not
    /// exist yet, and `code_attachments` belongs to whichever chat was last
    /// opened. Sharing one Vec put a photo picked in that chat into the tray
    /// of a new session pointed at a different repo — and, sent, into its
    /// first prompt. `conversation_key` only ever gated the *arrival* of a
    /// pick; what a tray already holds needed the same line drawn through it.
    pub new_attachments: Signal<Vec<crate::attach::PendingAttachment>>,
    /// The first message a session that does not exist yet is being started
    /// with, handed from one screen to the one that can act on it.
    ///
    /// ITS OWN SIGNAL, BESIDE `new_attachments`, AND NOT `code_draft`. The
    /// desktop's Code home screen has a composer, and pressing its arrow cannot
    /// create anything: a working tree needs a repo and a base branch first,
    /// which is what `views::code::CodeNewView` is for. So the sentence has to
    /// survive one screen change with no conversation to belong to — exactly
    /// the situation the tray above is in, and it is answered the same way.
    ///
    /// `code_draft` was the wrong carrier twice over. It is the code CHAT's
    /// composer, so `CodeNewView` never reads it (measured: `grep -n code_draft
    /// src/views/code.rs` returns one line, three inside `CodeChatView`) and
    /// the sentence was written to a signal with no reader and then blanked by
    /// `open_code_chat`. Made to work, it would have leaked the other way: a
    /// half-typed correction left in a chat would turn up in the field of a new
    /// session pointed at a different repo, which is the line `open_code_chat`
    /// and `new_attachments` both already draw.
    ///
    /// TAKEN, NOT READ. `CodeNewView` empties it as it seeds its field, so a
    /// second visit to that screen does not resurrect a sentence already sent.
    ///
    /// **NOTHING WRITES IT ANY MORE, AND THE PARAGRAPHS ABOVE ARE ITS
    /// HISTORY.** #281 gave the desktop's Code composer the model, the mode
    /// and the attach tray, so its arrow creates the session in place and no
    /// longer routes to `CodeNewView` — and that was the only writer.
    /// `CodeNewView` still takes it, on a phone where it is always empty, so
    /// the field is a hand-off with one side left.
    ///
    /// It is not deleted here, and the reason is arithmetic rather than doubt:
    /// this struct is built by literal in five places (`state.rs`,
    /// `serverkit.rs`, `scheduler.rs`, `recipes.rs`, and the harness in
    /// `views/code.rs`'s tests), and a lane whose files are the desktop home
    /// and its two sheets should not be reaching into five others to take one
    /// field out. The removal is `CodeNewView`'s `use_signal(String::new)`
    /// back, this field, its five initialisers, and the test that asserts the
    /// hand-off — a change with no behaviour in it, which is the right size
    /// for its own commit.
    pub new_task: Signal<String>,
    /// WHERE that session gets cut — the repo and the base branch the home
    /// composer's own pickers settled.
    ///
    /// Beside `new_task` because it is the same journey: the desktop's Code
    /// home is where the reader now says which repo and which base, and the
    /// screen that can act on it is one change away. Without a carrier the
    /// new-session screen would open on the first repo of the allowlist
    /// whatever had just been chosen — two places to pick a repo, and the one
    /// you used ignored, which is the defect #79 names.
    ///
    /// READ, NOT TAKEN, unlike `new_task`. See [`crate::code::RepoSelection`].
    pub new_where: Signal<crate::code::RepoSelection>,
    // ---- one field per feature, each a Copy struct from its own module ----
    //
    // A feature's state is a struct it defines and this holds, rather than a
    // handful of loose signals: five branches adding five fields to one
    // struct merge, five branches adding thirty do not.
    pub recipes: crate::recipes::Ctx,
    pub skills: crate::skills::Ctx,
    pub scheduler: crate::scheduler::Ctx,
    pub extensions: crate::extensions::Ctx,
    // Session history (PR 7) contributes no struct: its state is the chats
    // list, which was already here as `sessions*` above. A second home for
    // the same three signals would be the merge hazard this region exists to
    // avoid rather than an instance of the pattern.
}

pub(crate) fn use_app_ctx_provider() -> AppCtx {
    // EVERY PERSISTED KEY NOW REACHES THE DISK (#220, both halves).
    //
    // `use_persistent`, which all four of these went through until #220, builds
    // over `SessionStorage` — an in-memory `HashMap` hung off the Dioxus ROOT
    // CONTEXT on every non-wasm target (dioxus-sdk-storage
    // `persistence.rs:34`, `client_storage/mod.rs:32-41`, `memory.rs:13-28`).
    // `LocalStorage` is the fs-backed one, `crate::ask_journal::Backing` names
    // it, and `set_dir!()` in `main` points it at
    // `~/Library/Application Support/goose-mobile`. Measured rather than read:
    // on a machine where this app had run, that directory held `inspector_open`
    // and `lost_asks` and NOTHING ELSE. Not stale — never written. So #2's A11
    // ("a code chat previously opened renders from local cache instantly,
    // including offline") missed at every launch, which is the only case the
    // cache exists for at all, and every launch of the desktop shell opened on
    // an empty Settings form that `dev_seed!` was quietly hiding.
    //
    // `use_storage` rather than `use_synced_storage` for the two plain ones:
    // syncing broadcasts to other subscribers of the same key and there is one
    // reader of each of these in a process. `LocalStorage::set` notifies only
    // where a subscription exists (`fs.rs:64-73`), so a key nothing subscribes
    // to costs no channel — and cannot reach the "send with no receiver panics"
    // hazard that `testkit::anchor_subscriptions` exists for.
    //
    // TWO THINGS HAD TO BE TRUE BEFORE `settings` COULD MOVE, and the second is
    // why it did not move with `code_cache` in the first half:
    //
    //  1. THE FILE MUST NOT BE ABLE TO HOLD A CREDENTIAL. `secret_key` and
    //     `code_password` are in this struct in the clear, and writing them to
    //     a plain file is a change to the app's threat model rather than a bug
    //     fix — the standing rule here is that secrets move by reference. They
    //     are `#[serde(skip_serializing)]` (see `Settings`), so the four
    //     non-secret fields persist and the two secrets cannot be written
    //     however the form is filled in. The platform Keychain for those two,
    //     on three platforms, is a store this app has never opened and is not
    //     part of "the file was never written at all".
    //  2. ONE PROCESS-WIDE FILE, NINE HUNDRED MOUNTS. Every mounted test calls
    //     this function and `testkit::storage_dir` is a single directory for
    //     the whole test binary, so an fs-backed `settings` made one test's
    //     saved working directory the next test's starting state. Measured, the
    //     first time this was tried: four tests went red — including
    //     `a_new_chat_with_nowhere_to_run_says_what_is_missing`, whose entire
    //     subject is an EMPTY working directory — and which four depended on
    //     the order the suite happened to run in. That is a harness problem, so
    //     it is fixed in the harness. `code_cache` could move first because it
    //     is keyed by chat id and no test asserts on a chat another test
    //     cached.
    //
    // THE NAMESPACE IS BAKED INTO THE KEY, HERE, AND NOWHERE ELSE. `key` is the
    // identity function in a shipping build — the app writes a file called
    // `settings` exactly as it always would have — and under `cfg(test)` it
    // carries a per-mount namespace, so a test binary writes one set of files
    // per mount and no test can be handed another's state.
    //
    // Read ONCE, in a `use_hook`, so it is fixed for the life of this mount.
    // That is the reason it is here and not in the storage backing: a wrapper
    // backing would read the namespace at WRITE time, and
    // `save_to_storage_on_change` writes from a task Dioxus polls long after
    // this function has returned — so the namespace would have to be kept alive
    // by whatever is holding the dom, and every one of the ten test harnesses
    // in this repository would have to know that. This is the one place all ten
    // of them pass through.
    #[cfg(test)]
    let prefix: String = use_hook(crate::testkit::mount_prefix);
    #[cfg(not(test))]
    let prefix = String::new();
    let accounts = use_signal(|| Accounts::load(prefix.clone()));
    let key = move |name: &str| format!("{prefix}{name}");

    let settings = dioxus_sdk_storage::use_storage::<crate::ask_journal::Backing, Settings>(
        key("settings"),
        Settings::default,
    );
    use_hook(|| crate::code::initialize_cache(key("code_cache")));
    let code_cache = use_signal(|| None);
    let inspector_open = dioxus_sdk_storage::use_synced_storage::<crate::ask_journal::Backing, bool>(
        key("inspector_open"),
        || true,
    );
    let permission_journal =
        use_signal(|| crate::ask_journal::unassigned(&key("lost_asks"), now_secs()));
    let ctx = AppCtx {
        // Always start on Settings; connecting is an explicit user action.
        screen: use_signal(|| Screen::Settings),
        settings,
        goose_owner: use_signal(Owner::fresh),
        goose_attempt: use_signal(RequestId::default),
        goose_login: use_signal(|| false),
        accounts,
        active_journal: use_signal(|| None),
        conn: use_signal(|| ConnState::Disconnected),
        client: use_signal(|| None),
        want_connected: use_signal(|| false),
        sessions: use_signal(Vec::new),
        sessions_next: use_signal(|| None),
        sessions_loading: use_signal(|| false),
        sessions_query: use_signal(String::new),
        sessions_epoch: use_signal(|| 0),
        chat: use_signal(ChatState::default),
        running_sessions: use_signal(HashSet::new),
        goose_turns: use_signal(HashMap::new),
        replay_drain: use_signal(|| None),
        pending_first_prompts: use_signal(HashSet::new),
        session_creations: use_signal(Default::default),
        draft_sessions: use_signal(Default::default),
        chat_drafts: use_signal(Default::default),
        goose_picker_generations: use_signal(Default::default),
        goose_pending_permissions: use_signal(Vec::new),
        permission_tokens: use_signal(HashMap::new),
        permission_writes: use_signal(HashMap::new),
        permission_journal,
        inspector_open,
        usage: use_signal(|| None),
        config_options: use_signal(Vec::new),
        config_requests: use_signal(ConfigRequests::default),
        chat_draft: use_signal(String::new),
        home_draft: use_signal(String::new),
        chat_start_request: use_signal(Default::default),
        unsent_prompts: use_signal(Vec::new),
        toast: use_signal(|| None),
        toast_timer: use_signal(Default::default),
        attachments: use_signal(Vec::new),
        attach_reading: use_signal(Vec::new),
        tab: use_signal(|| Tab::Home),
        drawer_open: use_signal(|| false),
        code_screen: use_signal(|| crate::code::CodeScreen::List),
        code_client: use_signal(|| None),
        code_owner: use_signal(Default::default),
        code_connect_request: use_signal(Default::default),
        code_requests: use_signal(Default::default),
        code_conn: use_signal(|| ConnState::Disconnected),
        code_chats: use_signal(Vec::new),
        code_chats_loading: use_signal(|| false),
        code_repos: use_signal(Vec::new),
        code_repos_status: use_signal(crate::code::PickerStatus::default),
        code_models: use_signal(Vec::new),
        code_models_loading: use_signal(|| false),
        code_agents: use_signal(Vec::new),
        code_agents_from: use_signal(String::new),
        code_agents_loading: use_signal(|| false),
        code_branches: use_signal(crate::code::BranchList::default),
        code_chat: use_signal(crate::code::CodeChatState::default),
        code_permissions: use_signal(Vec::new),
        code_answered: use_signal(HashSet::new),
        code_cache,
        code_epoch: use_signal(|| 0),
        code_poll: use_signal(|| 0),
        code_stream: use_signal(|| None),
        code_diff: use_signal(crate::code::DiffState::default),
        code_pulls: use_signal(crate::code::PullsState::default),
        code_diff_wrap: use_signal(|| true),
        code_draft: use_signal(String::new),
        code_attachments: use_signal(Vec::new),
        new_attachments: use_signal(Vec::new),
        new_task: use_signal(String::new),
        new_where: use_signal(crate::code::RepoSelection::default),

        extensions: crate::extensions::use_ctx(),
        // One line per feature, each calling its own module's hook. There was
        // no placeholder here to replace — the struct above has them and this
        // literal does not — so a sibling branch adding its own field lands
        // in this same hunk and resolves by keeping both lines.
        skills: crate::skills::use_ctx(),
        recipes: crate::recipes::use_ctx(),
        scheduler: crate::scheduler::use_ctx(),
    };
    use_context_provider(|| ctx);
    ctx
}

pub(crate) fn use_app_ctx() -> AppCtx {
    use_context()
}

/// Each app owns one timer. A replacement updates the same status element,
/// so it retains keyboard focus even when its message changes.
#[derive(Clone, Copy, Default)]
pub(crate) enum ToastTimer {
    #[default]
    Idle,
    Focused,
    Running(Task),
}

pub(crate) fn show_toast(ctx: &AppCtx, message: impl Into<String>) {
    let mut toast = ctx.toast;
    toast.set(Some(message.into()));
    if !matches!(*ctx.toast_timer.peek(), ToastTimer::Focused) {
        set_toast_focus(ctx, false);
    }
}

pub(crate) fn set_toast_focus(ctx: &AppCtx, focused: bool) {
    let mut timer = ctx.toast_timer;
    let mut toast = ctx.toast;
    if let ToastTimer::Running(task) = *timer.peek() {
        task.cancel();
    }
    if toast.peek().is_none() {
        timer.set(ToastTimer::Idle);
    } else if focused {
        timer.set(ToastTimer::Focused);
    } else {
        timer.set(ToastTimer::Running(spawn_forever(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            timer.set(ToastTimer::Idle);
            toast.set(None);
        })));
    }
}

/// Both Settings actions must reject malformed input before starting a request.
/// Blank input preserves the client's default certificate verification.
pub(crate) fn connect_config(settings: &Settings) -> Result<ConnectConfig, String> {
    let fingerprint = goose_acp_client::parse_fingerprint(&settings.fingerprint)?;
    Ok(ConnectConfig {
        base_url: settings.server_url.clone(),
        secret: settings.secret_key.clone(),
        fingerprint,
    })
}

type Journal = Signal<Vec<crate::ask_journal::AskRecord>>;

impl AppCtx {
    pub(crate) fn journal(&self) -> Journal {
        self.active_journal
            .read()
            .as_ref()
            .map_or(self.permission_journal, |(_, journal)| *journal)
    }

    // The app can be killed before the next render. Write synchronously,
    // including for changes that remove or acknowledge an open request.
    fn update_journal(&self, edit: impl FnOnce(&mut Vec<crate::ask_journal::AskRecord>)) {
        let mut journal = self.journal();
        let before = journal.peek().clone();
        edit(&mut journal.write());
        if let Some((key, _)) = self.active_journal.peek().as_ref() {
            let key = key.name();
            // Disconnect can close an open request before the next bind
            // checks its file. Only a journal mutation needs this check.
            if *journal.peek() != before
                && ownership::read_or_empty::<Vec<crate::ask_journal::AskRecord>>(&key).is_ok()
            {
                crate::ask_journal::Backing::set(key, &*journal.peek());
            }
        }
    }

    pub(crate) fn owns_goose(&self, owner: &Owner) -> bool {
        is_current(&self.goose_owner.peek(), owner)
    }
}

impl Settings {
    pub(crate) fn same_goose_login(&self, other: &Self) -> bool {
        self.server_url == other.server_url
            && self.secret_key == other.secret_key
            && self.fingerprint == other.fingerprint
    }
}

/// Automatic retries stay in the existing login and advance the transport.
pub(crate) async fn establish(ctx: &AppCtx) -> bool {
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
    ctx.config_requests.clone().set(ConfigRequests::default());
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
    ctx.replay_drain.clone().set(None);
    ctx.interrupt_turns();
    ctx.running_sessions.clone().write().clear();
    ctx.pending_first_prompts.clone().write().clear();
    ctx.chat.clone().write().running = false;
    ctx.goose_pending_permissions.clone().write().clear();
    ctx.permission_tokens.clone().write().clear();
    ctx.permission_writes.clone().write().clear();
    *ctx.sessions_epoch.clone().write() += 1;
    ctx.sessions_loading.clone().set(false);
    next
}

fn end_goose_login(ctx: &AppCtx) {
    ctx.goose_login.clone().set(false);
    ctx.goose_owner.clone().set(Owner::fresh());
    ctx.sessions.clone().write().clear();
    ctx.sessions_next.clone().set(None);
    ctx.sessions_query.clone().write().clear();
    ctx.chat.clone().set(ChatState::default());
    ctx.chat_draft.clone().write().clear();
    ctx.home_draft.clone().write().clear();
    ctx.unsent_prompts.clone().write().clear();
    ctx.goose_turns.clone().write().clear();
    ctx.session_creations.clone().write().clear();
    ctx.draft_sessions.clone().write().clear();
    ctx.chat_drafts.clone().write().clear();
    ctx.goose_picker_generations.clone().write().clear();
    ctx.attachments.clone().write().clear();
    ctx.usage.clone().set(None);
    ctx.config_options.clone().write().clear();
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

async fn dial(ctx: &AppCtx, draft: Settings, manual: bool, choice: AccountChoice) -> bool {
    let mut conn = ctx.conn;
    let mut client_slot = ctx.client;
    let mut want = ctx.want_connected;
    let changed = *ctx.goose_login.peek()
        && (choice != AccountChoice::Reconnect || !draft.same_goose_login(&ctx.settings.peek()));
    let attempt = invalidate_connection(ctx);
    if changed {
        end_goose_login(ctx);
    } else {
        let next = ctx.goose_owner.peek().reconnected();
        ctx.goose_owner.clone().set(next);
    }
    let cfg = match connect_config(&draft) {
        Ok(cfg) => cfg,
        Err(e) => {
            conn.set(ConnState::Failed(e));
            return false;
        }
    };

    conn.set(ConnState::Connecting);

    // Around the connect rather than around the function, so the number is
    // TLS + the WebSocket upgrade + `initialize` and not the signal writes
    // either side of it. The failure arm is marked too: a refused or timed-out
    // connect is the wait a reader is most likely to complain about.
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
            // Before the state says Connected, because every one of the four
            // mount effects that refills these is keyed on exactly that
            // signal: they must see the emptied list, not the last server's.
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
            // Beside the pump rather than awaited before the return, because
            // this is three round trips and `establish` is what the Save &
            // Connect button is waiting on. Nothing on screen depends on it
            // having finished; the chip appears when the answer does.
            spawn_forever(async move { learn_default_model(&ctx).await });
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

/// Forget what the last connection said, so "fetched once" means once per
/// CONNECTION rather than once per process.
///
/// Recipes, Skills, Scheduler and Extensions are one screen on the desktop
/// before they are four in the Library: the Chat home's "Ways to start" grid is
/// recipes and skills appended under one heading (`starters_for`), and the
/// dashed row under it is the scheduler. Two of the four fetch through
/// `refresh` and revalidate on every arrival; the other two fetch through
/// `ensure_loaded`, whose guard is `items.is_empty() && !loading`. Nothing
/// emptied those items, so half of one grid was as old as the process (#317).
///
/// CONNECT TO ONE GOOSE, OPEN THE CHAT HOME, CHANGE `server_url` IN SETTINGS,
/// CONNECT TO ANOTHER: the recipes half of the grid re-fetched and the skills
/// half kept the first server's skills for the rest of the process. Emptying
/// the four here is the whole fix, and it fixes the phone's Skills and
/// Scheduler screens with it — on the desktop those two escape through
/// `refresh_named` on arrival, and on the phone the only escape was a pull.
///
/// A RECONNECT TO THE SAME SERVER PAYS FOR THIS, one GET per list per screen
/// that is up. That is the price `use_arrival_refresh` already names for the
/// same trade — "a duplicate GET over Tailscale is cheaper than a hand-kept
/// list of exceptions" — and the alternative is a policy that cannot tell a
/// reconnect from a different server, because at this point nothing can: an
/// `AcpClient` is built fresh here every time and carries no identity from the
/// last one.
///
/// THE WHOLE `RemoteList` GOES, not just `items`. `unsupported` and `inline_error` are
/// statements about a server too, and `RemoteList::settle` already says so in as
/// many words — *"a phone that reconnected to a different one must be able to
/// say so"*. Leaving `unsupported` behind would hide a feature the new server
/// has; leaving `inline_error` behind would keep the last server's failure on screen
/// under the new one's list.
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

/// Ask the server what a conversation started right now would run on, so the
/// chat home has a model to show before there is a conversation to read it off.
///
/// THE HOME COMPOSER HAD NO MODEL PICKER AT ALL against a real server, and the
/// cause was not one of `ctx.config_options`' guards swallowing an answer — it
/// was that nothing had asked. That signal is written by `session/new`, by the
/// two `session/load` arms and by [`set_config_option`], and on a cold launch
/// none of the four has run: connect lists sessions and stops. Measured on
/// `goose 1.46.0` over a tailnet, the whole chip row was a host and an
/// extension count (#280). The `session/load` reply on that same server
/// carries four options and 168 models, so no guard was involved.
///
/// WHAT THE HOME SHOWS WHEN IT GENUINELY HAS NOT BEEN TOLD.
/// `src/shell/desktop/home.rs`'s `compose_chips` accepts the empty case —
/// *"with no option at all … there is no chip, which is what shipped and stays
/// true"* — and that was defensible for the instant before anything is known
/// and indefensible as the steady state, which is what it had become: a
/// connected server, fifty conversations each with a model, and a composer
/// whose job is to start the fifty-first. This call makes it an instant again
/// (635 ms, measured, once per connection) rather than replacing the rule.
/// Design rule 11 forbids a control that does nothing, and the two states left
/// after the ask are exactly the two where one would: a goose with no model
/// configured at all, which answers `Ok(None)`, and a goose too old for either
/// method, which answers `Unsupported`. Both keep no chip — and that is now a
/// statement about the server rather than about what the app bothered to ask.
///
/// SILENT ON EVERY FAILURE, because nobody pressed anything. This runs off the
/// back of a connection the reader asked for, and a toast naming a model
/// catalogue would land on whatever screen they are actually reading. The cost
/// of an old server is two refused requests per connection: `goose_request`
/// caches a `-32601` per client, and `establish` builds a new client each time.
///
/// AND ONLY INTO AN EMPTY SET, checked again after the await. A reconnect runs
/// [`reload_chat`] at the same moment, and that answers with the OPEN
/// conversation's own options, which are the truth for the screen the reader is
/// on. Three round trips make this the slow half of that race, so it is the
/// half that stands down.
pub(crate) async fn learn_default_model(ctx: &AppCtx) {
    if !ctx.config_options.peek().is_empty() {
        return;
    }
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let owner = ctx.goose_owner.peek().clone();
    let Ok(Some(option)) = client.default_model_option().await else {
        return;
    };
    if ctx.owns_goose(&owner)
        && ctx.chat.peek().session_id.is_none()
        && ctx.config_options.peek().is_empty()
    {
        ctx.config_options.clone().set(vec![option]);
    }
}

pub(crate) fn disconnect(ctx: &AppCtx) {
    let mut want = ctx.want_connected;
    want.set(false);
    invalidate_connection(ctx);
    end_goose_login(ctx);
    ctx.conn.clone().set(ConnState::Disconnected);
}

// ACP sends history notifications before the load reply, but the actor
// delivers them on a different channel from the RPC result. Acknowledge
// only after folding the queue present when this pump receives the fence.
// Later traffic cannot extend the snapshot or starve the load.
struct ReplayDrain {
    requests: mpsc::UnboundedReceiver<tokio::sync::oneshot::Sender<()>>,
    pending: Option<(usize, tokio::sync::oneshot::Sender<()>)>,
}

impl ReplayDrain {
    fn new(ctx: &AppCtx) -> Self {
        let (tx, requests) = mpsc::unbounded_channel();
        ctx.replay_drain.clone().set(Some(tx));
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

async fn drain_replay(ctx: &AppCtx, owner: &Owner) {
    if !ctx.owns_goose(owner) {
        return;
    }
    let (tx, done) = tokio::sync::oneshot::channel();
    if ctx
        .replay_drain
        .peek()
        .as_ref()
        .is_some_and(|requests| requests.send(tx).is_ok())
    {
        let _ = done.await;
    }
}

/// Read events off the connection and fold them into UI state.
async fn pump_for(
    ctx: &AppCtx,
    mut events: mpsc::Receiver<(AcpEvent, Option<PermissionToken>)>,
    owner: &Owner,
    mut drain: ReplayDrain,
) {
    let mut chat = ctx.chat;
    let mut permission = ctx.goose_pending_permissions;
    let mut usage = ctx.usage;
    let mut conn = ctx.conn;
    let mut client_slot = ctx.client;
    let mut running_sessions = ctx.running_sessions;

    while let Some((event, token)) = drain.next(&mut events).await {
        if !ctx.owns_goose(owner) {
            break;
        }
        match event {
            AcpEvent::Update { session_id, update } => {
                apply_update(ctx, &session_id, update);
            }
            AcpEvent::GooseUpdate { session_id, update } => {
                let is_current = chat.peek().session_id.as_deref() == Some(session_id.as_str());
                if !is_current {
                    continue;
                }
                if update.get("sessionUpdate").and_then(Value::as_str) == Some("usage_update") {
                    let used = update.get("used").and_then(Value::as_u64);
                    let limit = update.get("contextLimit").and_then(Value::as_u64);
                    if let (Some(used), Some(limit)) = (used, limit) {
                        usage.set(Some((used, limit)));
                    }
                }
            }
            AcpEvent::Permission(request) => {
                // Written down BEFORE it is queued, and that ordering is the
                // whole design: the case this journal exists for is the app
                // being killed, and nothing in this process runs at that
                // moment. See `crate::ask_journal`.
                let record = ask_record(ctx, &request);
                ctx.update_journal(|entries| crate::ask_journal::note(entries, record, now_secs()));
                // Queue, never replace: every request must be answered or the
                // agent's turn hangs.
                if let Some(token) = token {
                    ctx.permission_tokens
                        .clone()
                        .write()
                        .insert(request.request_id.clone(), token);
                }
                permission.write().push(request);
            }
            AcpEvent::RequestCancelled { request_id } => {
                finish_permission(ctx, &request_id, &Ok(()));
            }
            AcpEvent::Disconnected { reason, cause } => {
                // A SOCKET THIS SIDE CLOSED IS NOT A CONNECTION THAT WAS LOST,
                // and this arm used to read `want_connected` without asking
                // which. `close()` has exactly two callers: [`disconnect`],
                // which drops the flag first, and [`establish`], which closes
                // the old client in the middle of opening its replacement — so
                // `Local` with the flag still set means a reconnect is already
                // in flight, or has already finished. `DisconnectCause` exists
                // for precisely this distinction and says so at its
                // declaration: "reconnecting from Settings closes the live
                // client while that flag is still true, so 'we wanted to be
                // connected and are not' covers both a dropped tailnet and a
                // deliberate press of Connect".
                //
                // Without the guard this event wiped `ctx.client`, painted
                // "Connection lost" over a connection that was already up, and
                // armed a dialler against it. Measured: two `establish`es in a
                // row left the app holding no client and reporting Failed with
                // a live socket open. With the ramp's sleep still in front of
                // that dialler the damage was one extra reconnect a couple of
                // seconds later, which is why it went unnoticed; with the sleep
                // moved behind the attempt (#319) the same probe made 149
                // requests before the test gave up, because each replacement
                // closed the one before it. Bounded rather than merely slowed:
                // every connection the storm opened was closed by an
                // `establish`, so every one of those closes is now `Local` and
                // says nothing.
                let superseded = cause == DisconnectCause::Local && *ctx.want_connected.peek();
                if !superseded {
                    client_slot.set(None);
                }
                chat.write().running = false;
                running_sessions.write().clear();
                ctx.pending_first_prompts.clone().write().clear();

                // MEASURED (docs/permission-durability.md section 0): the
                // round is DISCARDED on the server, within 75 seconds, even
                // when the socket was never closed. There is no declined
                // tool, no Failed status, no note in the transcript — the
                // user's prompt and the generated title survive and nothing
                // else does. The comment that used to stand here said the
                // server "resolves its own pending permission requests via
                // the transport-error path", which is the account that run
                // falsified.
                //
                // So clearing the queue is still right — those asks are
                // unanswerable and a modal over them would be a lie — but it
                // is local cleanup, not a mirror of anything the server does.
                // What the journal records, on the other hand, is the loss.
                //
                // The journal is marked rather than the queue read, because
                // by the time this runs the queue is usually already empty:
                // the transport drains its pending replies before it sends
                // this event, so `send_prompt`'s post-turn sweep is woken
                // first and clears the entries for the session it was
                // running. Reading the queue here would report nothing at all
                // in the single-session, turn-in-flight case, which is the
                // whole bug.
                permission.write().clear();
                ctx.permission_tokens.clone().write().clear();
                ctx.permission_writes.clone().write().clear();
                ctx.update_journal(|entries| {
                    match cause {
                        // The user pressed Disconnect, or pressed Connect over
                        // a live connection. They chose it; nothing to narrate.
                        DisconnectCause::Local => {
                            ask_journal::forget_open(entries, now_secs());
                        }
                        DisconnectCause::Transport => crate::ask_journal::lose_open(
                            entries,
                            crate::ask_journal::LostCause::Connection,
                            now_secs(),
                        ),
                    }
                });
                // The turns, the asks and the journal above are all statements
                // about the socket that died, and they are true whichever kind
                // of death it was. The badge and the dialler are statements
                // about the app's connection, and a superseded socket does not
                // get to make those: `establish` owns both from the moment it
                // closed this one, and will report its own success or failure.
                //
                // A reconnect from Settings that FAILS therefore no longer
                // arms a retry. It never should have: the retry came from this
                // event wiping a connection that had just been replaced, and a
                // first-ever connect that fails has never had one either. The
                // reader is left on Settings, with the failure on screen and
                // the button that produced it under their thumb.
                if !superseded {
                    if *ctx.want_connected.peek() {
                        conn.set(ConnState::Failed(format!("Connection lost: {reason}")));
                        let ctx = *ctx;
                        let lost = owner.clone();
                        spawn_forever(async move {
                            if ctx.owns_goose(&lost) {
                                reconnect_loop(&ctx).await;
                            }
                        });
                    } else {
                        conn.set(ConnState::Disconnected);
                    }
                }
                break;
            }
        }
    }
}

/// What the journal keeps about an ask, resolved at the moment it arrives.
///
/// Both strings are computed here rather than looked up later, because later
/// is after a reconnect that rebuilt the chat and re-fetched the list. The
/// title uses the same fallback chain as [`crate::views::chat::PermissionModal`]
/// so the card names the ask the way the modal named it, and the session name
/// is resolved the way the modal resolves a foreign session.
fn ask_record(ctx: &AppCtx, request: &PermissionRequest) -> crate::ask_journal::AskRecord {
    let title = request
        .tool_call
        .title
        .clone()
        .or_else(|| request.tool_call.tool_name().map(str::to_string))
        .unwrap_or_else(|| "Run a tool".to_string());
    let chat = ctx.chat.peek();
    let session_title = if chat.session_id.as_deref() == Some(request.session_id.as_str()) {
        chat.title.clone()
    } else {
        ctx.sessions
            .peek()
            .iter()
            .find(|s| s.session_id == request.session_id)
            .map_or_else(
                || request.session_id.clone(),
                goose_acp_client::SessionInfo::display_title,
            )
    };
    crate::ask_journal::AskRecord::open(
        request.session_id.clone(),
        session_title,
        request.tool_call.tool_call_id.clone(),
        title,
        now_secs(),
    )
}

impl AppCtx {
    fn journal_scope(&self) -> ownership::ServerScope {
        self.active_journal.read().as_ref().map_or_else(
            || self.goose_owner.read().scope.clone(),
            |(key, _)| key.scope.clone(),
        )
    }

    pub(crate) fn journal_key(&self, session_id: &str, tool_call_id: String) -> JournalKey {
        JournalKey {
            scope: self.journal_scope(),
            session: GooseSessionId(session_id.to_owned()),
            tool_call_id,
        }
    }
}

/// The same tool may be waiting in another account by the time the click lands.
pub(crate) fn dismiss_lost_ask(ctx: &AppCtx, key: &JournalKey) {
    if ctx.journal_scope() == key.scope {
        ctx.update_journal(|entries| ask_journal::acknowledge(entries, key, now_secs()));
    }
}

/// Retry until connected or the user disconnects: try at once, then a quick
/// ramp, then a steady 30-second cadence (which covers long VPN outages).
///
/// EVERY ATTEMPT IS PRECEDED BY ITS GUARDS RATHER THAN BY A SLEEP (#319), and
/// that is the whole shape of this loop. It used to sleep first and ask
/// afterwards, which put a two-second floor under every reconnect — paid in
/// full by a blip that would have re-dialled instantly, and paid while the
/// screen says "Connection lost". The two questions are still asked
/// immediately before each attempt, so what the old order was protecting is
/// protected: a user who presses Disconnect during the ramp is not dialled
/// back out, and a phone that came back some other way does not get a second
/// connection hung off it. Those are properties of where the guards sit
/// RELATIVE TO THE ATTEMPT; the sleep was never what enforced them.
///
/// WHAT THIS DOES NOT FIX, and the comment that used to stand here got wrong.
/// It said the cadence "covers … phone sleep — suspended timers resume on
/// wake", which reads as reassurance and is not: they resume with the
/// REMAINDER. `std::time::Instant` on Apple targets is `CLOCK_UPTIME_RAW` —
/// "a clock that increments monotonically … but that does not increment while
/// the system is asleep" (the pinned toolchain quotes the man page at
/// `library/std/src/sys/time/unix.rs:55-67`, rust 1.98.0; the platform table
/// at `library/std/src/time.rs:116` says the same) — and tokio's `Instant`
/// wraps `std::time::Instant`. So a `sleep(30)` in flight when the lid closes
/// still has almost thirty seconds to serve when it opens, and this reorder
/// does not shorten it. What the reorder fixes is every reconnect that STARTS
/// after the wake, which is the ordinary lid case: sleeping kills the socket,
/// the transport reports it, and the loop spawned off that report now dials
/// immediately instead of two seconds later.
///
/// AND THERE IS NO LIFECYCLE EVENT TO SHORT-CIRCUIT THE OTHER CASE WITH. tao
/// emits `Resumed`/`Suspended` only from its iOS and Android backends
/// (`platform_impl/ios/view.rs:615,619`, `platform_impl/android/mod.rs:130,140`
/// in tao 0.34.8); macOS, where closing a lid is the actual gesture, raises
/// neither, and dioxus-desktop's loop has no arm for either anyway. iOS is
/// reachable through `use_wry_event_handler` — `use_fullscreen` already uses
/// that hook — but `docs/permission-durability.md` argues against acting on
/// tao's iOS lifecycle events at all, because `will_resign_active` false-fires
/// on a Control Center pull. This reorder needs none of them and helps all
/// three platforms.
async fn reconnect_loop(ctx: &AppCtx) {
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
        if establish(ctx).await {
            // Replay the open chat so the transcript is rebuilt.
            let (session_id, cwd) = {
                let chat = ctx.chat.peek();
                (chat.session_id.clone(), chat.cwd.clone())
            };
            // Reloaded whatever screen is showing, and the guard that used to
            // be here — only when `Screen::Chat` — is gone deliberately. A
            // phone coming back is usually locked on the Chats list, and
            // `session/load` is the ONE channel through which goose could
            // ever re-raise an ask it still holds
            // (`resend_pending_tool_permissions`). Skipping it there closed
            // the only door that could ever let a parked round be recovered.
            // It buys nothing today, because today the round is already gone
            // (docs/permission-durability.md section 0), and it costs one
            // request; the day an upstream fix makes goose hold the ask, it
            // is the difference between recovering the turn and not.
            if let Some(session_id) = session_id {
                reload_chat(ctx, session_id, cwd).await;
            }
            return;
        }
        tokio::time::sleep(Duration::from_secs(ramp.next().unwrap_or(30))).await;
    }
}

async fn reload_chat(ctx: &AppCtx, session_id: String, cwd: String) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let mut chat = ctx.chat;
    {
        let mut c = chat.write();
        let carry = crate::attach::sent_attachments(&c.items);
        // A partial replay may not have reached every photo yet.
        c.attach_replay.splice(..0, carry);
        c.items.clear();
        c.deliveries.clear();
        c.marks.clear();
        c.last_at = 0;
        c.replay = Some(ReplayStatus::Loading);
    }
    #[cfg(debug_assertions)]
    let t = crate::timing::start();
    #[cfg(debug_assertions)]
    crate::timing::watch_replay("session/load.reload", &session_id, t);
    let owner = ctx.goose_owner.peek().clone();
    let config_revision = ConfigRequests::begin_load(ctx);
    let load = ctx.config_requests.peek().session;
    let result = client.session_load(&session_id, &cwd).await;
    #[cfg(debug_assertions)]
    let returned = crate::timing::start();
    drain_replay(ctx, &owner).await;
    if !ctx.owns_goose(&owner) {
        return;
    }
    #[cfg(debug_assertions)]
    crate::timing::replay_resolved("session/load.reload", t, returned);
    if chat.peek().session_id.as_deref() == Some(session_id.as_str())
        && ctx.config_requests.peek().session == load
    {
        ctx.finish_replay(&session_id, result.is_ok());
        match result {
            Ok(raw) => ConfigRequests::apply_load(ctx, config_revision, &raw),
            Err(e) => show_toast(ctx, format!("Failed to reload session: {e}")),
        }
    }
}

fn apply_update(ctx: &AppCtx, session_id: &str, update: SessionUpdate) {
    // Above the match, so the mark is "a frame for this session reached the
    // fold" rather than "a frame of a shape this arm happens to handle".
    // Silent unless a `session/load` for this same session is in flight.
    #[cfg(debug_assertions)]
    let report_fold = crate::timing::replay_frame(session_id);

    let mut chat = ctx.chat;
    let is_current = chat.peek().session_id.as_deref() == Some(session_id);

    match update {
        SessionUpdate::AgentMessageChunk(chunk) if is_current => {
            push_chunk(&mut chat, chunk, ChunkKind::Assistant);
        }
        SessionUpdate::AgentThoughtChunk(chunk) if is_current => {
            push_chunk(&mut chat, chunk, ChunkKind::Thought);
        }
        SessionUpdate::UserMessageChunk(chunk) if is_current => {
            if chat.peek().loading() && chunk.content.is_attachment() {
                let load = ctx.replay_id();
                let current = chat.peek();
                // push_user_attachment extends a trailing user bubble or
                // opens a new one. Match its bytes before it drops them.
                let index = current.items.len()
                    - usize::from(matches!(current.items.last(), Some(ChatItem::User { .. })));
                if let Some(prompt) = ctx
                    .goose_turns
                    .clone()
                    .write()
                    .get_mut(session_id)
                    .and_then(|turn| turn.recovery.as_mut())
                {
                    prompt.check_file(load, index, &chunk);
                }
                for prompt in ctx
                    .unsent_prompts
                    .clone()
                    .write()
                    .iter_mut()
                    .filter(|item| item.session_id.as_deref() == Some(session_id))
                {
                    prompt.check_file(load, index, &chunk);
                }
            }
            push_chunk(&mut chat, chunk, ChunkKind::User);
        }
        SessionUpdate::ToolCall(call) if is_current => {
            let mut c = chat.write();
            let ChatState {
                items,
                marks,
                last_at,
                ..
            } = &mut *c;
            mark_gap(items.len(), marks, last_at);
            items.push(ChatItem::Tool {
                id: call.tool_call_id.clone(),
                title: call
                    .title
                    .clone()
                    .or_else(|| call.tool_name().map(str::to_string))
                    .unwrap_or_else(|| "tool".to_string()),
                kind: call.kind.clone().unwrap_or_else(|| "other".to_string()),
                status: call.status.clone().unwrap_or_else(|| "pending".to_string()),
                output: call.content_text(),
                contents: call.contents(),
            });
        }
        SessionUpdate::ToolCallUpdate(update) if is_current => {
            apply_tool_update(&mut chat, &update);
        }
        SessionUpdate::ConfigOptionUpdate(raw) => {
            apply_config_update(ctx, session_id, goose_acp_client::config_options_from(&raw));
        }
        SessionUpdate::SessionInfoUpdate(info) => {
            if let Some(title) = info.title {
                if is_current {
                    chat.write().title.clone_from(&title);
                }
                let mut sessions = ctx.sessions;
                let mut list = sessions.write();
                if let Some(entry) = list.iter_mut().find(|s| s.session_id == session_id) {
                    entry.title = Some(title);
                }
            }
        }
        _ => {}
    }
    #[cfg(debug_assertions)]
    if let Some(report) = report_fold {
        report();
    }
}

#[derive(Clone, Copy)]
enum ChunkKind {
    User,
    Assistant,
    Thought,
}

fn push_chunk(chat: &mut Signal<ChatState>, chunk: MessageChunk, kind: ChunkKind) {
    // A user chunk that is not text is a file they attached, and it belongs
    // beside the message rather than inside it as "[image: image/jpeg]",
    // which is all `text_repr` could ever say about it. Agent chunks keep the
    // placeholder: an image the agent sends is not an attachment on a turn
    // the reader made.
    if matches!(kind, ChunkKind::User) && chunk.content.is_attachment() {
        push_user_attachment(chat, &chunk.content);
        return;
    }
    let text = chunk.content.text_repr();
    if text.is_empty() {
        return;
    }
    let message_id = chunk.message_id;
    let mut c = chat.write();

    // Append to the trailing bubble when it belongs to the same message.
    match (&kind, c.items.last_mut()) {
        (
            ChunkKind::Assistant,
            Some(ChatItem::Assistant {
                message_id: last_id,
                text: last,
            }),
        ) if *last_id == message_id || message_id.is_none() => {
            last.push_str(&text);
            return;
        }
        (
            ChunkKind::Thought,
            Some(ChatItem::Thought {
                message_id: last_id,
                text: last,
            }),
        ) if *last_id == message_id || message_id.is_none() => {
            last.push_str(&text);
            return;
        }
        (ChunkKind::User, Some(ChatItem::User { text: last, .. })) if message_id.is_none() => {
            last.push_str(&text);
            return;
        }
        _ => {}
    }

    let ChatState {
        items,
        marks,
        last_at,
        ..
    } = &mut *c;
    mark_gap(items.len(), marks, last_at);
    items.push(match kind {
        ChunkKind::User => ChatItem::User {
            text,
            attachments: Vec::new(),
        },
        ChunkKind::Assistant => ChatItem::Assistant { message_id, text },
        ChunkKind::Thought => ChatItem::Thought { message_id, text },
    });
}

/// Hang a replayed attachment off the user's turn.
///
/// goose sends the message's blocks as separate chunks, and the text one
/// arrives first, so the bubble is normally already there. When it is not —
/// a message that is nothing but a photo — the attachment opens one.
fn push_user_attachment(chat: &mut Signal<ChatState>, block: &goose_acp_client::ContentBlock) {
    let mut record = crate::attach::from_content_block(block);
    let mut c = chat.write();
    // A replayed image is bytes and a mime type and nothing else, so this is
    // where a photo this phone sent gets its name and its thumbnail back.
    crate::attach::adopt_sent(&mut c.attach_replay, &mut record);
    if let Some(ChatItem::User { attachments, .. }) = c.items.last_mut() {
        attachments.push(record);
        return;
    }
    let ChatState {
        items,
        marks,
        last_at,
        ..
    } = &mut *c;
    mark_gap(items.len(), marks, last_at);
    items.push(ChatItem::User {
        text: String::new(),
        attachments: vec![record],
    });
}

fn apply_tool_update(chat: &mut Signal<ChatState>, update: &ToolCallUpdate) {
    let mut c = chat.write();
    let Some(ChatItem::Tool {
        title,
        kind,
        status,
        output,
        contents,
        ..
    }) = c
        .items
        .iter_mut()
        .rev()
        .find(|item| matches!(item, ChatItem::Tool { id, .. } if *id == update.tool_call_id))
    else {
        return;
    };
    if let Some(t) = update.title.clone() {
        *title = t;
    }
    if let Some(k) = update.kind.clone() {
        *kind = k;
    }
    if let Some(s) = update.status.clone() {
        *status = s;
    }
    // The structure accumulates the way the string does — an update carries
    // the entries this beat added, not the whole result over again, so the
    // last write must not be the only one that survives.
    //
    // `contents()` and `content_text()` are two pure reads of the same JSON
    // and the second is written over the first, so they cannot disagree about
    // what arrived; the cost is decoding a two-entry array twice per beat.
    contents.extend(update.contents());
    let text = update.content_text();
    if !text.is_empty() {
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&text);
    } else if output.is_empty() {
        if let Some(raw) = update.raw_output.as_ref() {
            if let Some(s) = raw.as_str() {
                output.push_str(s);
            } else if raw.is_object() || raw.is_array() {
                *output = serde_json::to_string_pretty(raw).unwrap_or_default();
            }
        }
    }
}

/// One `session/list` request, and what its response may still do when it
/// lands.
///
/// The generation is the reason this is a struct rather than three arguments.
/// Two fetches can be in flight at once — "Load more" is tapped, and 250 ms of
/// typing later a search starts — and they come back in whatever order the
/// server answers them. The older one's page belongs to filters nobody is
/// looking at any more, and worse, so does the cursor riding on it: writing
/// that cursor back re-arms "Load more" with a page the next tap would ask for
/// beside *today's* query, which is the `-32602` "session list cursor does not
/// match filters" that [`SessionQuery`] exists to make unreachable. So a fetch
/// that is no longer the newest writes nowhere.
struct Fetch {
    /// Which fetch this is. Compared against `AppCtx::sessions_epoch` when the
    /// response arrives; a mismatch means a later one has claimed the list.
    generation: u64,
    /// The next page of the list on screen, rather than a new list.
    more: bool,
    /// The filters that went out, kept because the cursor in the response is
    /// only meaningful beside them.
    query: SessionQuery,
}

impl Fetch {
    /// Claim the list for a new request: one generation past `epoch`, which
    /// the caller writes back before it awaits anything.
    const fn claim(epoch: u64, more: bool, query: SessionQuery) -> Self {
        Self {
            generation: epoch + 1,
            more,
            query,
        }
    }

    /// Fold `page` into the list, or discard it when `latest` says a newer
    /// fetch has started since. Returns whether anything was written.
    ///
    /// A discarded response must not clear the loading flag either, which is
    /// what the return value is for: the fetch that superseded this one is
    /// still running and owns it.
    fn land(
        &self,
        latest: u64,
        page: SessionListResponse,
        list: &mut Vec<SessionInfo>,
        next: &mut Option<SessionQuery>,
    ) -> bool {
        if latest != self.generation {
            return false;
        }
        *next = self.query.next_page(&page);
        if self.more {
            list.extend(page.sessions);
        } else {
            *list = page.sessions;
        }
        true
    }
}

/// Fetch the first page of sessions (or the next page when `more` is true).
///
/// Every kind, not just the ones a person started. The standup recipe ran at
/// nine and you asked something at ten: that is one timeline, and splitting it
/// into a second screen would make a filter out of a fact. A scheduled run
/// says what it is in its own row (`kind_label`) and is otherwise a chat like
/// any other — it has a transcript, and it can be opened and read.
pub(crate) async fn refresh_sessions(ctx: &AppCtx, more: bool) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let mut sessions = ctx.sessions;
    let mut next = ctx.sessions_next;
    let mut loading = ctx.sessions_loading;
    let mut epoch = ctx.sessions_epoch;

    // `more` with no next page is not a re-fetch of page one: the list is
    // already whole, so there is nothing to ask for.
    let query = if more {
        let Some(query) = next.peek().clone() else {
            return;
        };
        query
    } else {
        SessionQuery::new(&SessionKind::ALL, Some(&ctx.sessions_query.peek()))
    };

    // Claim the list. Whatever was already in flight is a previous fetch from
    // this moment on, and finds that out where it lands.
    let fetch = Fetch::claim(*epoch.peek(), more, query);
    epoch.set(fetch.generation);

    loading.set(true);
    #[cfg(debug_assertions)]
    let t = crate::timing::start();
    let result = client.session_list(&fetch.query).await;
    #[cfg(debug_assertions)]
    crate::timing::done("session/list", t);
    let latest = *epoch.peek();
    match result {
        Ok(page) => {
            let mut list = sessions.write();
            let mut next_page = next.write();
            if !fetch.land(latest, page, &mut list, &mut next_page) {
                return;
            }
        }
        // Whatever went wrong, the list already on screen stays: offline with
        // yesterday's chats still readable beats an empty page.
        //
        // A `-32601` is in that "whatever" deliberately. `session/list` is
        // base ACP, not one of goose's `_goose/unstable/*` extensions, so a
        // server that does not answer it is a broken server rather than one
        // with a feature switched off — `Feature::of_method` says exactly that
        // by classifying every base method as `Other`, and only
        // `goose_request` ever mints an `AcpError::Unsupported`. A branch here
        // that told the reader "this goose server does not list sessions"
        // would be telling them the one thing that cannot have happened.
        Err(e) => {
            if latest != fetch.generation {
                return;
            }
            show_toast(ctx, format!("Failed to list sessions: {e}"));
        }
    }
    loading.set(false);
}

/// Run a new search over the chats list.
///
/// Note what goose actually searches: `message_keyword_clause` matches the
/// text of the messages, splitting the query on whitespace and OR-ing the
/// terms. It does not look at titles, so a chat named "Deploy" does not match
/// "deploy" unless somebody said the word inside it.
pub(crate) async fn search_sessions(ctx: &AppCtx, query: String) {
    let mut current = ctx.sessions_query;
    if !search_changed(&current.peek(), &query) {
        return;
    }
    current.set(query);

    // The stored next page belongs to the *previous* search, and it is not
    // made harmless by the fetch below replacing it a moment later: until that
    // response lands, "Load more" is still on screen and still armed, and the
    // page it would fetch is the next page of a search nobody is running any
    // more. goose ties a cursor to a hash of the filters it was minted under
    // and rejects a mismatched pair outright ("session list cursor does not
    // match filters"), which is why `SessionQuery` will not let the two be
    // separated — this is the same rule one level up. Dropping the page here
    // is what makes the button go away the instant the query changes.
    //
    // It closes the sequential case only. A "Load more" that is already in
    // flight would put its cursor back the moment it answers; that one is
    // [`Fetch`]'s generation, which the refresh below takes out.
    let mut next = ctx.sessions_next;
    next.set(None);

    refresh_sessions(ctx, false).await;
}

/// Whether a search box's new contents describe a different request.
///
/// Trimmed on both sides because `SessionQuery::new` trims too, and the server
/// before it: a half-typed word with a trailing space is the same search as
/// the word, and re-fetching for the space would throw away the list you are
/// reading and scroll it back to the top.
fn search_changed(current: &str, next: &str) -> bool {
    current.trim() != next.trim()
}

pub(crate) struct DraftSession {
    cwd: String,
    title: String,
    // Prepared sessions and pending first sends can need a destination
    // even while the composer is empty.
    keep_empty: bool,
}

#[derive(Default)]
pub(crate) struct ChatDraft {
    text: String,
    files: Vec<crate::attach::PendingAttachment>,
}

impl AppCtx {
    /// Only include local drafts outside message search. Real rows win even
    /// when a listing arrives before the pending prompt reply.
    pub(crate) fn listed_sessions(&self) -> Vec<SessionInfo> {
        let mut sessions = (self.sessions)();
        if self.sessions_query.read().trim().is_empty() {
            for (id, draft) in self.draft_sessions.read().iter() {
                let visible = draft.keep_empty
                    || self.chat_drafts.read().contains_key(id)
                    || (self.chat.read().session_id.as_ref() == Some(id)
                        && (!self.chat_draft.read().is_empty()
                            || !self.attachments.read().is_empty()));
                if !visible {
                    continue;
                }
                if !sessions.iter().any(|row| &row.session_id == id) {
                    sessions.push(SessionInfo {
                        session_id: id.clone(),
                        cwd: Some(draft.cwd.clone()),
                        title: Some(draft.title.clone()),
                        updated_at: None,
                        meta: None,
                    });
                }
            }
        }
        sessions
    }

    fn switch_chat_draft(&self, session_id: &str) {
        let mut drafts = self.chat_drafts;
        let mut drafts = drafts.write();
        let mut composer = self.chat_draft;
        let mut text = composer.write();
        let mut tray = self.attachments;
        let mut files = tray.write();
        // The preview still belongs to its recovery. Only independently
        // picked files should come back with the user's current text.
        let preview = UnsentPrompt::take_preview(&mut self.unsent_prompts.clone().write());
        files.drain(..preview);
        if let Some(previous) = self
            .chat
            .peek()
            .session_id
            .as_ref()
            .filter(|id| *id != session_id && (!text.is_empty() || !files.is_empty()))
        {
            drafts.insert(
                previous.clone(),
                ChatDraft {
                    text: std::mem::take(&mut *text),
                    files: std::mem::take(&mut *files),
                },
            );
        }
        let next = drafts.remove(session_id).unwrap_or_default();
        *text = next.text;
        *files = next.files;
    }

    fn session_creation(&self, session_id: &str) -> Option<RequestId> {
        self.session_creations.peek().get(session_id).copied()
    }

    // A successful delete or a new creation bearing the same ID retires
    // every pending recovery for the previous chat.
    fn forget_session(&self, session_id: &str) {
        self.session_creations.clone().write().remove(session_id);
        self.goose_turns.clone().write().remove(session_id);
        self.draft_sessions.clone().write().remove(session_id);
        self.chat_drafts.clone().write().remove(session_id);
        crate::attach::retire_goose_picks(self, session_id);
        self.unsent_prompts
            .clone()
            .write()
            .retain(|entry| entry.session_id.as_deref() != Some(session_id));
        self.sessions
            .clone()
            .write()
            .retain(|row| row.session_id != session_id);
        self.pending_first_prompts
            .clone()
            .write()
            .remove(session_id);
        self.running_sessions.clone().write().remove(session_id);
    }
}

pub(crate) fn delete_session(ctx: &AppCtx, session_id: String) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let owner = ctx.goose_owner.peek().clone();
    let request = ctx.session_creation(&session_id);
    let ctx = *ctx;
    spawn_forever(async move {
        if !ctx.owns_goose(&owner) || ctx.session_creation(&session_id) != request {
            return;
        }
        let result = client.session_delete(&session_id).await;
        if !ctx.owns_goose(&owner) || ctx.session_creation(&session_id) != request {
            return;
        }
        if let Err(error) = result {
            show_toast(&ctx, format!("Delete failed: {error}"));
            return;
        }
        ctx.forget_session(&session_id);
        if GooseSessionId(session_id).is_open(&ctx) {
            ctx.chat.clone().set(ChatState::default());
            ctx.chat_draft.clone().write().clear();
            ctx.attachments.clone().write().clear();
            if *ctx.screen.peek() == Screen::Chat {
                ctx.screen.clone().set(Screen::Sessions);
            }
        }
    });
}

/// Give a chat the title goose's guess should have been.
///
/// goose names a session from its first message, which is a name chosen before
/// the conversation happened — the row that reads "quick question" is the one
/// that turned into an afternoon. The list is updated in place rather than
/// re-fetched: the server has already agreed to the new title, and a refetch
/// would take the reader's scroll position with it.
pub(crate) async fn rename_session(ctx: &AppCtx, session_id: &str, title: &str) {
    let title = title.trim();
    if title.is_empty() {
        return;
    }
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let owner = ctx.goose_owner.peek().clone();
    let result = client.session_rename(session_id, title).await;
    if !ctx.owns_goose(&owner) {
        return;
    }
    if let Err(e) = result {
        show_toast(ctx, format!("Rename failed: {e}"));
        return;
    }

    if let Some(draft) = ctx.draft_sessions.clone().write().get_mut(session_id) {
        title.clone_into(&mut draft.title);
    }
    let mut sessions = ctx.sessions;
    for info in sessions
        .write()
        .iter_mut()
        .filter(|info| info.session_id == session_id)
    {
        info.title = Some(title.to_owned());
    }
    // The chat screen holds its own copy of the title for its bar, so a rename
    // from the list has to reach it as well — and one from the sheet inside it
    // has to reach the list.
    let mut chat = ctx.chat;
    if chat.peek().session_id.as_deref() == Some(session_id) {
        title.clone_into(&mut chat.write().title);
    }
}

/// Keep a completed replay on a warm reopen, including an empty history.
/// Each retry replaces the partial transcript because Goose replays chunks
/// as ordinary updates with no boundary between repeated loads.
pub(crate) fn open_session(ctx: &AppCtx, info: SessionInfo) {
    claim_chat_navigation(ctx);
    let mut screen = ctx.screen;
    let mut chat = ctx.chat;
    let mut usage = ctx.usage;
    let cwd = info.cwd.clone().unwrap_or_else(|| "/".to_string());
    let running = ctx.running_sessions.peek().contains(&info.session_id);

    let (same_session, worth_keeping) = {
        let current = ctx.chat.peek();
        let same = current.session_id.as_deref() == Some(info.session_id.as_str());
        let warm = match current.replay {
            Some(status) => status == ReplayStatus::Complete,
            None => !current.items.is_empty(),
        };
        (same, same && warm)
    };
    if worth_keeping {
        // Everything below this line is a write, and the reader asked for
        // none of them. The one thing a re-click still means is "show me the
        // chat", which matters on the phone, where the row that was clicked
        // is on the list screen.
        screen.set(Screen::Chat);
        return;
    }

    // Walking out of a chat and back into it replays it from scratch, and the
    // replay cannot say what a photo was called or what it looked like. Only
    // from the same session: two conversations' attachments have nothing to
    // say about each other. Since the guard above, the same-session case that
    // reaches this is the narrow one — a replay that failed, never started, or
    // is still running — but each of those still ends in a replay that has to
    // hand the photos back their names.
    let carry = if same_session {
        let current = ctx.chat.peek();
        let mut photos = crate::attach::sent_attachments(&current.items);
        photos.extend_from_slice(&current.attach_replay);
        photos
    } else {
        Vec::new()
    };
    // An empty chat may still need a history reload. Its tray and draft
    // belong to the conversation, independent of that replay.
    if !same_session {
        ctx.switch_chat_draft(&info.session_id);
    }
    let config_revision = ConfigRequests::begin_load(ctx);
    let load = ctx.config_requests.peek().session;
    chat.set(ChatState {
        marks: Vec::new(),
        last_at: 0,
        session_id: Some(info.session_id.clone()),
        cwd: cwd.clone(),
        title: info.display_title(),
        items: Vec::new(),
        running,
        replay: Some(ReplayStatus::Loading),
        deliveries: Vec::new(),
        attach_replay: carry,
    });
    usage.set(None);
    screen.set(Screen::Chat);

    let ctx = *ctx;
    let session = GooseSessionId(info.session_id);
    let owner = ctx.goose_owner.peek().clone();
    spawn_forever(async move {
        if !ctx.owns_goose(&owner) || ctx.config_requests.peek().session != load {
            return;
        }
        let Some(client) = ctx.client.peek().clone() else {
            let mut chat = ctx.chat;
            if session.is_open(&ctx) {
                chat.write().replay = Some(ReplayStatus::Incomplete);
            }
            show_toast(&ctx, "Not connected — reconnect in Settings");
            return;
        };
        // Arm before dispatch so a replay that reaches the event pump
        // before the load future returns can still be observed.
        #[cfg(debug_assertions)]
        let t = crate::timing::start();
        #[cfg(debug_assertions)]
        crate::timing::watch_replay("session/load", &session.0, t);
        let result = client.session_load(&session.0, &cwd).await;
        #[cfg(debug_assertions)]
        let returned = crate::timing::start();
        drain_replay(&ctx, &owner).await;
        if !ctx.owns_goose(&owner) {
            return;
        }
        #[cfg(debug_assertions)]
        crate::timing::replay_resolved("session/load", t, returned);
        if session.is_open(&ctx) && ctx.config_requests.peek().session == load {
            ctx.finish_replay(&session.0, result.is_ok());
            match result {
                Ok(raw) => ConfigRequests::apply_load(&ctx, config_revision, &raw),
                Err(e) => show_toast(&ctx, format!("Failed to load session: {e}")),
            }
        }
    });
}

/// A newer choice of chat supersedes navigation from an older create.
pub(crate) fn claim_chat_navigation(ctx: &AppCtx) -> RequestId {
    let request = ctx.chat_start_request.peek().next();
    ctx.chat_start_request.clone().set(request);
    request
}

enum ChatStart {
    Blank,
    Draft {
        text: String,
        meta: Value,
    },
    Send {
        text: String,
        model: Option<String>,
        composer: Signal<String>,
    },
}

/// A new chat starts empty even when another chat's composer holds a draft.
pub(crate) fn start_chat(ctx: &AppCtx) {
    create_session(ctx, ChatStart::Blank);
}

/// Pass Recipe metadata to Goose with creation. Prepared text remains editable.
pub(crate) fn start_chat_with_metadata(ctx: &AppCtx, text: String, meta: Value) {
    create_session(ctx, ChatStart::Draft { text, meta });
}

#[cfg_attr(
    any(target_os = "ios", target_os = "android"),
    expect(
        dead_code,
        reason = "only desktop Home sends a prompt with session creation"
    )
)]
pub(crate) fn start_chat_and_send_prompt(
    ctx: &AppCtx,
    mut composer: Signal<String>,
    model: Option<String>,
) {
    // Lift before the first await so a second press cannot duplicate the create.
    if composer.peek().trim().is_empty() {
        return;
    }
    let text = std::mem::take(&mut *composer.write());
    create_session(
        ctx,
        ChatStart::Send {
            text,
            model,
            composer,
        },
    );
}

pub(crate) struct UnsentPrompt {
    review: Option<Receipt>,
    // Only one recovery can preview files in the live Goose tray. Its
    // files form a prefix because picks append. Removing a chip shortens
    // ownership of this prefix, even if the same bytes are picked later.
    preview_files: usize,
    pub files: Vec<crate::attach::PendingAttachment>,
    pub session_id: Option<String>,
    pub text: String,
}

fn recover_prompt(
    ctx: &AppCtx,
    owner: &Owner,
    session_id: Option<String>,
    mut composer: Signal<String>,
    text: String,
) {
    // A reconnect can still return a draft, but replacing an account ends
    // access even if its successor has a session with the same ID.
    if ctx.goose_owner.peek().scope != owner.scope {
        return;
    }
    if session_id
        .as_ref()
        .is_none_or(|id| ctx.chat.peek().session_id.as_ref() == Some(id))
    {
        if let Ok(mut slot) = composer.try_write() {
            if slot.is_empty() {
                *slot = text;
                return;
            }
        }
    }
    ctx.unsent_prompts.clone().write().push(UnsentPrompt {
        review: None,
        preview_files: 0,
        session_id,
        text,
        files: Vec::new(),
    });
}

impl ChatStart {
    // Prepare an offline draft only when there is no conversation to displace.
    fn recover_offline(self, ctx: &AppCtx, owner: &Owner) {
        if let Self::Draft { text, .. } = self {
            if ctx.chat.peek().session_id.is_none() {
                ctx.chat_draft.clone().set(text);
            }
        } else {
            self.recover(ctx, owner);
        }
    }

    fn recover(self, ctx: &AppCtx, owner: &Owner) {
        if let Self::Send { text, composer, .. } = self {
            recover_prompt(ctx, owner, None, composer, text);
        }
    }
}

fn create_session(ctx: &AppCtx, intent: ChatStart) {
    let owner = ctx.goose_owner.peek().clone();
    let working_dir = ctx.settings.peek().working_dir.trim().to_string();
    let client = ctx.client.peek().clone();
    if !working_dir.starts_with('/') {
        show_toast(
            ctx,
            "Set an absolute working directory (a path on the server) in Settings first",
        );
        intent.recover_offline(ctx, &owner);
        return;
    }
    let request = claim_chat_navigation(ctx);
    let ctx = *ctx;
    spawn_forever(async move {
        if !ctx.owns_goose(&owner) {
            intent.recover(&ctx, &owner);
            return;
        }
        let Some(client) = client else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            intent.recover_offline(&ctx, &owner);
            return;
        };
        let meta = match &intent {
            ChatStart::Draft { meta, .. } if !meta.is_null() => Some(meta),
            _ => None,
        };
        let result = client.session_new_with(&working_dir, meta).await;
        if !ctx.owns_goose(&owner) {
            intent.recover(&ctx, &owner);
            return;
        }
        let resp = match result {
            Ok(resp) if !resp.session_id.trim().is_empty() => resp,
            invalid => {
                let reason = invalid
                    .err()
                    .map_or_else(|| "missing session ID".to_owned(), |e| e.to_string());
                show_toast(&ctx, format!("Failed to create session: {reason}"));
                intent.recover(&ctx, &owner);
                return;
            }
        };
        let session = GooseSessionId(resp.session_id);
        ctx.forget_session(&session.0);
        ctx.session_creations
            .clone()
            .write()
            .insert(session.0.clone(), request);
        let open = *ctx.chat_start_request.peek() == request;
        let prepared = match &intent {
            ChatStart::Draft { text, .. } if !text.is_empty() => Some(text.clone()),
            _ => None,
        };
        ctx.draft_sessions.clone().write().insert(
            session.0.clone(),
            DraftSession {
                cwd: working_dir.clone(),
                title: format!("Draft · {}", session.0),
                keep_empty: prepared.is_some() || matches!(intent, ChatStart::Send { .. }),
            },
        );
        if let Some(text) = prepared {
            ctx.chat_drafts.clone().write().insert(
                session.0.clone(),
                ChatDraft {
                    text,
                    files: Vec::new(),
                },
            );
        }
        // Superseded navigation stays put. If Goose reused the current
        // ID, replace its old transcript, composer and tray on this route.
        if open || session.is_open(&ctx) {
            ctx.config_requests.clone().write().retire();
            ctx.config_options.clone().set(resp.config_options);
            ctx.switch_chat_draft(&session.0);
            ctx.chat.clone().set(ChatState {
                session_id: Some(session.0.clone()),
                cwd: working_dir,
                title: "New chat".to_owned(),
                ..ChatState::default()
            });
            ctx.usage.clone().set(None);
            if open {
                ctx.screen.clone().set(Screen::Chat);
            }
        }
        if let ChatStart::Send { text, model, .. } = intent {
            let target = PromptTarget {
                owner,
                client,
                session,
            };
            target.send_first(&ctx, text, model, request).await;
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    Pending,
    Confirmed,
    Refused,
    Unknown,
}

/// A fresh allocation per prompt distinguishes consecutive turns even
/// when both the session and connection stay the same.
pub(crate) struct StopTarget {
    owner: Owner,
    session: GooseSessionId,
}

impl StopTarget {
    pub(crate) fn stop(self: &Rc<Self>, ctx: &AppCtx) {
        if ctx.owns_goose(&self.owner)
            && self.session.is_open(ctx)
            && ctx
                .goose_turns
                .peek()
                .get(&self.session.0)
                .is_some_and(|turn| Rc::ptr_eq(&turn.stop_target, self))
        {
            stop_turn(ctx);
        }
    }
}

pub(crate) struct GooseTurn {
    pub stop_target: Rc<StopTarget>,
    pub delivery: Delivery,
    pub stop_requested: bool,
    recovery: Option<UnsentPrompt>,
}

// Config request numbers restart when the socket changes.
type ReplayId = (RequestId, RequestId);

#[derive(Default)]
struct Receipt {
    previous_users: usize,
    load: ReplayId,
    replayed_files: HashMap<usize, usize>,
}

impl UnsentPrompt {
    pub(crate) const fn uncertain(&self) -> bool {
        self.review.is_some()
    }

    fn take_preview(entries: &mut [Self]) -> usize {
        entries
            .iter_mut()
            .find(|item| item.preview_files > 0)
            .map_or(0, |item| std::mem::take(&mut item.preview_files))
    }

    // Compare the attachment before folding drops the original bytes.
    // Anything ambiguous stays available for explicit review.
    fn check_file(&mut self, load: ReplayId, index: usize, chunk: &MessageChunk) {
        let Some(receipt) = &mut self.review else {
            return;
        };
        if receipt.load != load {
            receipt.load = load;
            receipt.replayed_files.clear();
        }
        let matched = receipt
            .replayed_files
            .get(&index)
            .copied()
            .unwrap_or_default();
        if let Some(file) = self.files.get(matched) {
            if crate::attach::goose_blocks("", std::slice::from_ref(file)).first()
                == Some(&chunk.content)
            {
                receipt.replayed_files.insert(index, matched + 1);
            }
        }
    }

    // ACP v1 has no prompt receipt ID. A matching new entry is evidence
    // of submission but cannot establish the outcome of a tool. One row
    // cannot reconcile two identical submissions, even on repeated loads.
    fn in_history(
        &mut self,
        chat: &ChatState,
        load: ReplayId,
        claimed: &mut HashSet<usize>,
    ) -> bool {
        let Some(receipt) = &mut self.review else {
            return false;
        };
        let users = chat
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, ChatItem::User { .. }));
        for (ordinal, (index, item)) in users.enumerate().skip(receipt.previous_users) {
            let matches = matches!(item, ChatItem::User { text, attachments }
                if text == self.text.trim() && attachments.len() == self.files.len());
            if !matches
                || (!self.files.is_empty()
                    && (receipt.load != load
                        || receipt.replayed_files.get(&index) != Some(&self.files.len())))
            {
                continue;
            }
            if claimed.insert(index) {
                return true;
            }
            receipt.previous_users = ordinal + 1;
        }
        false
    }
}

impl AppCtx {
    pub(crate) fn clear_goose_tray(&self) {
        UnsentPrompt::take_preview(&mut self.unsent_prompts.clone().write());
        self.attachments.clone().write().clear();
    }

    pub(crate) fn removed_goose_file(&self, index: usize) {
        if let Some(item) = self
            .unsent_prompts
            .clone()
            .write()
            .iter_mut()
            .find(|item| index < item.preview_files)
        {
            item.preview_files -= 1;
        }
    }

    pub(crate) fn restore_unsent_message(
        &self,
        mut composer: Signal<String>,
        session_id: Option<&str>,
    ) {
        let mut entries = self.unsent_prompts;
        let mut entries = entries.write();
        let Some(index) = entries
            .iter()
            .position(|item| item.session_id.as_deref() == session_id)
        else {
            return;
        };
        if session_id.is_some() {
            if self.chat.peek().session_id.as_deref() != session_id {
                return;
            }
            // A preview belongs to its own recovery, even if we are
            // restoring a different one. Park only independent picks.
            let preview = UnsentPrompt::take_preview(&mut entries);
            let mut tray = self.attachments;
            let mut tray = tray.write();
            tray.drain(..preview);
            std::mem::swap(&mut *tray, &mut entries[index].files);
        }
        let mut item = entries.remove(index);
        std::mem::swap(&mut *composer.write(), &mut item.text);
        if !item.text.is_empty() || !item.files.is_empty() {
            item.review = None;
            entries.push(item);
        }
    }

    // A new socket can retire the old owner before its prompt task wakes.
    // Recover on the owner transition, never from a stale completion.
    fn interrupt_turns(&self) {
        let mut chat = self.chat;
        let mut chat = chat.write();
        if chat.loading() || chat.running {
            chat.replay = Some(ReplayStatus::Incomplete);
        }
        for turn in self.goose_turns.clone().write().values_mut() {
            if turn.delivery == Delivery::Pending {
                turn.delivery = Delivery::Unknown;
            }
        }
    }

    fn finish_turn(&self, session_id: &str, delivery: Delivery) -> String {
        if self.chat.peek().session_id.as_deref() == Some(session_id) {
            let mut chat = self.chat;
            let mut chat = chat.write();
            chat.running = false;
            if let Some((_, state @ Delivery::Pending)) = chat.deliveries.last_mut() {
                *state = delivery;
            }
            if delivery == Delivery::Unknown {
                chat.replay = Some(ReplayStatus::Incomplete);
            }
        }
        let mut turns = self.goose_turns;
        let mut turns = turns.write();
        let Some(turn) = turns.get_mut(session_id) else {
            return String::new();
        };
        turn.delivery = delivery;
        match delivery {
            Delivery::Refused => {
                let Some(mut prompt) = turn.recovery.take() else {
                    return String::new();
                };
                prompt.review = None;
                let note = crate::attach::preview_goose_files(self, session_id, &prompt.files);
                if note.is_some() {
                    prompt.preview_files = prompt.files.len();
                }
                self.unsent_prompts.clone().write().push(prompt);
                note.unwrap_or_default()
            }
            Delivery::Confirmed => {
                turns.remove(session_id);
                String::new()
            }
            Delivery::Pending | Delivery::Unknown => String::new(),
        }
    }

    fn replay_id(&self) -> ReplayId {
        (
            *self.goose_attempt.peek(),
            self.config_requests.peek().session,
        )
    }

    fn finish_replay(&self, session_id: &str, complete: bool) {
        self.chat.clone().write().replay = Some(if complete {
            ReplayStatus::Complete
        } else {
            ReplayStatus::Incomplete
        });
        if !complete {
            return;
        }
        let mut entries = self.unsent_prompts;
        let mut entries = entries.write();
        if let Some(turn) = self.goose_turns.clone().write().get_mut(session_id) {
            if turn.delivery == Delivery::Unknown {
                if let Some(prompt) = turn.recovery.take() {
                    entries.push(prompt);
                }
            }
        }
        // A receipt can appear on a later reconnect. Keep evidence with
        // each review entry until the user reviews it or Goose returns it.
        let chat = self.chat.peek();
        let load = self.replay_id();
        let mut claimed = HashSet::new();
        entries.retain_mut(|item| {
            item.session_id.as_deref() != Some(session_id)
                || !item.in_history(&chat, load, &mut claimed)
        });
    }
}

struct PromptTarget {
    owner: Owner,
    client: AcpClient,
    session: GooseSessionId,
}

impl PromptTarget {
    async fn send_first(
        self,
        ctx: &AppCtx,
        text: String,
        model: Option<String>,
        request: RequestId,
    ) {
        if let Some(model) = model.filter(|m| !m.trim().is_empty()) {
            let mut pending = ctx.pending_first_prompts;
            pending.write().insert(self.session.0.clone());
            let choice = ConfigRequest::start(ctx, &self.session.0, "model", &model);
            let result = self
                .client
                .set_config_option(&self.session.0, "model", &model)
                .await;
            if ctx.session_creation(&self.session.0) != Some(request) {
                // The chat is gone, but this connection can still deliver a
                // matching notification after the RPC.
                if ctx.owns_goose(&self.owner) {
                    ctx.config_requests
                        .clone()
                        .write()
                        .finish(choice.id, &result);
                }
                return;
            }
            if !ctx.owns_goose(&self.owner) {
                recover_prompt(ctx, &self.owner, Some(self.session.0), ctx.chat_draft, text);
                return;
            }
            // Retirement clears the previous socket's reservations. An old
            // reply cannot release an equal session ID on the next socket.
            pending.write().remove(&self.session.0);
            // A newer selection or navigation can retire the picker result
            // without cancelling the explicit first send to this session.
            choice.apply(ctx, &result);
            if let Err(error) = result {
                show_toast(ctx, format!("Could not start on {model}: {error}"));
                // Explicit refusal leaves the original model in place. A
                // timeout or transport failure leaves the outcome unknown.
                if !matches!(error, AcpError::Rpc { .. } | AcpError::Unsupported { .. }) {
                    recover_prompt(ctx, &self.owner, Some(self.session.0), ctx.chat_draft, text);
                    return;
                }
            }
        }
        let prompt = text.trim().to_owned();
        self.send(ctx, prompt, &[], Some(text));
    }
}

/// Send the user's message, with whatever they attached to it, and run the
/// agent turn. Returns false (leaving the caller's draft and attachments
/// untouched) if the message could not be handed to the transport at all.
///
/// On refusal, restore files to the originating chat. An unknown outcome
/// requires a successful history check before offering recovery.
///
/// `files` is passed in rather than read off the context so that a message
/// the *app* composes carries nothing: the caller decides.
pub(crate) fn send_prompt(
    ctx: &AppCtx,
    text: String,
    files: &[crate::attach::PendingAttachment],
) -> bool {
    let Some(session_id) = ctx.chat.peek().session_id.clone() else {
        return false;
    };
    if !ctx.chat.peek().can_send()
        || ctx.pending_first_prompts.peek().contains(&session_id)
        || ctx.running_sessions.peek().contains(&session_id)
    {
        return false;
    }
    let Some(client) = ctx.client.peek().clone() else {
        show_toast(ctx, "Not connected — reconnect in Settings");
        return false;
    };
    let target = PromptTarget {
        session: GooseSessionId(session_id),
        client,
        owner: ctx.goose_owner.peek().clone(),
    };
    target.send(ctx, text, files, None)
}

impl PromptTarget {
    fn begin_turn(&self, ctx: &AppCtx, text: String, files: &[crate::attach::PendingAttachment]) {
        if let Some(draft) = ctx.draft_sessions.clone().write().get_mut(&self.session.0) {
            draft.keep_empty = true;
        }
        let previous_users = if self.session.is_open(ctx) {
            let chat = ctx.chat.peek();
            let users = chat
                .items
                .iter()
                .filter(|item| matches!(item, ChatItem::User { .. }))
                .count();
            let refused = chat
                .deliveries
                .iter()
                .filter(|(_, delivery)| *delivery == Delivery::Refused)
                .count();
            users.saturating_sub(refused)
        } else {
            0
        };
        // Sending a preview directly consumes its matching backup once.
        let mut recoveries = ctx.unsent_prompts;
        let preview = recoveries.peek().iter().position(|item| {
            item.preview_files > 0
                && item.preview_files == files.len()
                && item.session_id.as_ref() == Some(&self.session.0)
                && item.text.trim() == text.trim()
                && item.files == files
        });
        if let Some(index) = preview {
            recoveries.write().remove(index);
        }
        ctx.goose_turns.clone().write().insert(
            self.session.0.clone(),
            GooseTurn {
                stop_target: Rc::new(StopTarget {
                    owner: self.owner.clone(),
                    session: self.session.clone(),
                }),
                delivery: Delivery::Pending,
                stop_requested: false,
                recovery: Some(UnsentPrompt {
                    session_id: Some(self.session.0.clone()),
                    review: Some(Receipt {
                        previous_users,
                        ..Receipt::default()
                    }),
                    preview_files: 0,
                    text,
                    files: files.to_vec(),
                }),
            },
        );
    }

    fn send(
        self,
        ctx: &AppCtx,
        text: String,
        files: &[crate::attach::PendingAttachment],
        first: Option<String>,
    ) -> bool {
        let blocks = crate::attach::goose_blocks(&text, files);
        if blocks.is_empty() {
            return false;
        }
        self.begin_turn(ctx, first.unwrap_or_else(|| text.clone()), files);
        if self.session.is_open(ctx) {
            let mut chat = ctx.chat;
            let mut c = chat.write();
            let ChatState {
                items,
                marks,
                last_at,
                ..
            } = &mut *c;
            mark_gap(items.len(), marks, last_at);
            items.push(ChatItem::User {
                text,
                attachments: crate::attach::records(files),
            });
            let index = c.items.len() - 1;
            c.deliveries.push((index, Delivery::Pending));
            c.running = true;
        }
        let Self {
            client,
            owner,
            session: GooseSessionId(session_id),
        } = self;
        let mut running_sessions = ctx.running_sessions;
        running_sessions.write().insert(session_id.clone());

        let request = ctx.session_creation(&session_id);
        let ctx = *ctx;
        spawn_forever(async move {
            let current = || ctx.owns_goose(&owner) && ctx.session_creation(&session_id) == request;
            if !current() {
                return;
            }
            let result = client.prompt(&session_id, &blocks).await;
            if !current() {
                return;
            }
            let delivery = match &result {
                Ok(reason) if reason == "refusal" => Delivery::Refused,
                Ok(_) => Delivery::Confirmed,
                Err(AcpError::Rpc { .. } | AcpError::Unsupported { .. }) => Delivery::Refused,
                Err(_) => Delivery::Unknown,
            };
            let note = ctx.finish_turn(&session_id, delivery);
            if delivery == Delivery::Confirmed && request.is_some() {
                ctx.draft_sessions.clone().write().remove(&session_id);
            }
            ctx.running_sessions.clone().write().remove(&session_id);
            // The turn is over; deal with any permission prompt it left behind.
            // Which of the two ways depends on whether there is still a socket:
            // `AcpError::Closed` is exactly what the transport's own drain sends
            // when it is shutting down, and answering into that is theatre.
            // Everything else — an RPC error, a timeout, an unsupported method —
            // leaves a live connection, and those keep today's behaviour.
            match &result {
                Err(AcpError::Closed) => abandon_pending_permissions(&ctx, &session_id),
                _ => answer_pending_permissions(&ctx, &session_id),
            }

            if ctx.chat.peek().session_id.as_deref() != Some(&session_id) {
                return;
            }
            match result {
                Ok(stop) => match stop.as_str() {
                    "end_turn" | "cancelled" => {}
                    "max_tokens" => show_toast(&ctx, "Stopped: max tokens reached"),
                    "refusal" => show_toast(&ctx, "The agent declined to continue"),
                    other => show_toast(&ctx, format!("Turn ended: {other}")),
                },
                Err(e) if delivery == Delivery::Refused || matches!(e, AcpError::Closed) => {
                    show_toast(&ctx, format!("Prompt failed: {e}{note}"));
                }
                Err(_) => {}
            }
        });
        true
    }
}

/// Stop the current chat's running turn. Any open permission prompt for the
/// session is answered "cancelled" FIRST (the frames travel in order, so the
/// parked run unparks and then observes the cancel), matching goose Desktop.
pub(crate) fn stop_turn(ctx: &AppCtx) {
    let Some(session_id) = ctx.chat.peek().session_id.clone() else {
        return;
    };
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    if let Some(turn) = ctx.goose_turns.clone().write().get_mut(&session_id) {
        if turn.delivery != Delivery::Pending || turn.stop_requested {
            return;
        }
        turn.stop_requested = true;
    }
    answer_pending_permissions(ctx, &session_id);
    client.cancel(&session_id);
}

/// Use the same write tracking as a manual decision. All cancellations
/// must enter the socket FIFO before Stop queues its session/cancel.
fn answer_pending_permissions(ctx: &AppCtx, session_id: &str) {
    let targets: Vec<_> = ctx
        .goose_pending_permissions
        .peek()
        .iter()
        .filter(|req| req.session_id == session_id)
        .map(|req| LivePermission::capture(ctx, &req.request_id))
        .collect();
    for target in targets {
        answer_permission(ctx, &target, None);
    }
}

/// Drop `session_id`'s queued asks without answering them, because there is
/// nothing to answer *into*.
///
/// The distinction from [`answer_pending_permissions`] is not cosmetic.
/// `respond_permission` on a dead transport pushes a command into a channel
/// whose receiver is gone; it looks like an answer and is not one. Worse, the
/// old code path cleared the queue on this route with no record of what had
/// been in it, which is the silence this branch exists to end.
///
/// The journal is deliberately NOT marked here. This runs on whichever of two
/// tasks the runtime wakes first and it cannot tell a dropped tailnet from a
/// user pressing Disconnect; the pump's `Disconnected` arm can, because the
/// transport tells it, so that arm is the single place the decision is made.
fn abandon_pending_permissions(ctx: &AppCtx, session_id: &str) {
    let mut permission = ctx.goose_pending_permissions;
    permission
        .write()
        .retain(|req| req.session_id != session_id);
}

/// The server can reuse a withdrawn ID even on the same connection.
pub(crate) struct LivePermission {
    owner: Owner,
    token: Option<PermissionToken>,
    request_id: Value,
}

impl LivePermission {
    pub(crate) fn capture(ctx: &AppCtx, request_id: &Value) -> Self {
        Self {
            owner: ctx.goose_owner.read().clone(),
            token: ctx.permission_tokens.read().get(request_id).cloned(),
            request_id: request_id.clone(),
        }
    }
}

fn permission_keys(ctx: &AppCtx, request_id: &Value) -> Rc<[JournalKey]> {
    ctx.goose_pending_permissions
        .peek()
        .iter()
        .filter(|request| request.request_id == *request_id)
        .map(|request| ctx.journal_key(&request.session_id, request.tool_call.tool_call_id.clone()))
        .collect()
}

/// A server withdrawal is definitive. A local write confirms only that
/// the response left this client, never that the tool ran.
fn finish_permission(ctx: &AppCtx, request_id: &Value, result: &Result<(), AcpError>) {
    ctx.permission_tokens.clone().write().remove(request_id);
    let keys = ctx
        .permission_writes
        .clone()
        .write()
        .remove(request_id)
        .unwrap_or_else(|| permission_keys(ctx, request_id));
    ctx.goose_pending_permissions
        .clone()
        .write()
        .retain(|request| request.request_id != *request_id);
    if keys.is_empty() {
        return;
    }
    ctx.update_journal(|entries| {
        for key in keys.iter() {
            if ctx.journal_scope() != key.scope {
                continue;
            }
            if matches!(result, Ok(()) | Err(AcpError::Config(_))) {
                ask_journal::resolve(entries, key);
            } else {
                ask_journal::interrupt(entries, key, now_secs());
            }
        }
    });
    match result {
        Ok(()) | Err(AcpError::Config(_)) => {}
        Err(AcpError::Closed) => show_toast(
            ctx,
            "Could not queue the permission reply. The connection is closed.",
        ),
        Err(_) => show_toast(ctx, "Permission write interrupted. The outcome is unknown."),
    }
}

pub(crate) fn answer_permission(ctx: &AppCtx, target: &LivePermission, option_id: Option<String>) {
    if !ctx.owns_goose(&target.owner) {
        return;
    }
    let id = &target.request_id;
    if ctx.permission_tokens.peek().get(id) != target.token.as_ref()
        || ctx.permission_writes.peek().contains_key(id)
        || !ctx.goose_pending_permissions.peek().iter().any(|req| {
            req.request_id == *id
                && option_id.as_ref().is_none_or(|choice| {
                    req.options.iter().any(|option| option.option_id == *choice)
                })
        })
    {
        return;
    }
    let keys = permission_keys(ctx, id);
    ctx.update_journal(|entries| {
        for key in keys.iter() {
            ask_journal::writing(entries, key);
        }
    });
    ctx.permission_writes
        .clone()
        .write()
        .insert(id.clone(), keys.clone());
    let delivery = ctx
        .client
        .peek()
        .as_ref()
        .ok_or(AcpError::Closed)
        .and_then(|client| {
            client.enqueue_permission_for(id.clone(), target.token.as_ref(), option_id)
        });
    let delivery = match delivery {
        Ok(delivery) => delivery,
        Err(error) => return finish_permission(ctx, id, &Err(error)),
    };
    let owner = target.owner.clone();
    let id = id.clone();
    let ctx = *ctx;
    spawn_forever(async move {
        let result = delivery.await;
        if ctx.owns_goose(&owner)
            && ctx
                .permission_writes
                .peek()
                .get(&id)
                .is_some_and(|current| Rc::ptr_eq(current, &keys))
        {
            finish_permission(&ctx, &id, &result);
        }
    });
}

/// A pause long enough that the reader wants to know when things resumed.
/// Ten minutes: shorter and an ordinary think-time would litter the
/// transcript with rules.
const GAP_SECS: i64 = 600;

/// Unix seconds now.
pub(crate) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed())
}

/// Record a time mark before the item about to be appended at `items_len`,
/// if enough time has passed since the last one.
///
/// Only live appends are stamped. History arrives from the server in one
/// burst with no per-message times, so a replayed transcript carries no
/// marks — which is honest: we do not know when those turns happened.
pub(crate) fn mark_gap(items_len: usize, marks: &mut Vec<(usize, i64)>, last_at: &mut i64) {
    let now = now_secs();
    if *last_at != 0 && now - *last_at >= GAP_SECS {
        marks.push((items_len, now));
    }
    *last_at = now;
}

/// Days since the Unix epoch for a civil date, by Howard Hinnant's
/// `days_from_civil`. Written out rather than pulling in a date crate: this
/// and `relative_time` below are the only date arithmetic the app does.
const fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Convert an RFC 3339 timestamp to its containing Unix second.
/// A bare date means UTC midnight. The four-character signed year used in
/// old fixtures is also supported.
pub(crate) fn rfc3339_to_epoch(ts: &str) -> Option<i64> {
    let (date, time) = ts.split_at_checked(10)?;
    let (year, month_day) = date.split_at_checked(4)?;
    let (month, day) = month_day.strip_prefix('-')?.split_at_checked(2)?;
    let year = if let Some(digits) = year.strip_prefix('-') {
        -timestamp_digits(digits)?
    } else {
        timestamp_digits(year)?
    };
    let month = timestamp_digits(month)?;
    let day = timestamp_digits(day.strip_prefix('-')?)?;
    let last_day = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=last_day).contains(&day) {
        return None;
    }

    let midnight = days_from_civil(year, month, day) * 86_400;
    if time.is_empty() {
        return Some(midnight);
    }
    Some(midnight + timestamp_time_to_utc(time)?)
}

fn timestamp_digits(field: &str) -> Option<i64> {
    if !field.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    field.parse().ok()
}

fn timestamp_hours_minutes(text: &str) -> Option<(i64, &str)> {
    let (hours, tail) = text.split_at_checked(2)?;
    let (minutes, tail) = tail.strip_prefix(':')?.split_at_checked(2)?;
    let hours = timestamp_digits(hours)?;
    let minutes = timestamp_digits(minutes)?;
    (hours < 24 && minutes < 60).then_some((hours * 3_600 + minutes * 60, tail))
}

fn timestamp_time_to_utc(time: &str) -> Option<i64> {
    let (time_secs, tail) = timestamp_hours_minutes(time.strip_prefix(['T', 't'])?)?;
    let (seconds, zone) = tail.strip_prefix(':')?.split_at_checked(2)?;
    let seconds = timestamp_digits(seconds)?;
    // A leap second has no distinct Unix second.
    if seconds >= 60 {
        return None;
    }

    let zone = if let Some(fraction) = zone.strip_prefix('.') {
        let zone = fraction.trim_start_matches(|ch: char| ch.is_ascii_digit());
        if zone.len() == fraction.len() {
            return None;
        }
        zone
    } else {
        zone
    };
    let offset_secs = match zone {
        "Z" | "z" => 0,
        _ => {
            let (sign, offset) = zone.split_at_checked(1)?;
            let (offset_secs, tail) = timestamp_hours_minutes(offset)?;
            match (sign, tail) {
                ("+", "") => offset_secs,
                ("-", "") => -offset_secs,
                _ => return None,
            }
        }
    };
    Some(time_secs + seconds - offset_secs)
}

#[cfg(test)]
mod date_tests;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Age of a floating-point Unix timestamp, as the `OpenCode` API reports it.
/// The fractional part is sub-second and the value is far inside i64, so the
/// saturating cast cannot lose anything that matters here.
#[expect(
    clippy::cast_possible_truncation,
    reason = "sub-second precision is irrelevant to a row badge, and the               value is many orders of magnitude inside i64"
)]
pub(crate) fn relative_time_secs(epoch: f64) -> String {
    relative_time(epoch as i64)
}

/// Age of `epoch` as a list-row badge: "now", "5m", "2h", "3d", then a date.
/// Recent things get a duration because that is what you are tracking; old
/// things get a date because "47d" is not a fact anybody holds in their head.
pub(crate) fn relative_time(epoch: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed());
    let age = now - epoch;
    match age {
        ..60 => "now".to_owned(),
        60..3_600 => format!("{}m", age / 60),
        3_600..86_400 => format!("{}h", age / 3_600),
        86_400..604_800 => format!("{}d", age / 86_400),
        _ => {
            // Walk back from the epoch day to a civil date for the label: the
            // exact inverse of `days_from_civil` above, Hinnant's
            // `civil_from_days`. The `yoe` line is the load-bearing one and it
            // has to be his: the obvious `days / 365` estimate overshoots by a
            // year on the last few days before a March, and this used to say
            // "Mar 0" for the 29th of February.
            let mut days = epoch.div_euclid(86_400) + 719_468;
            let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
            days -= era * 146_097;
            let yoe = (days - days / 1_460 + days / 36_524 - days / 146_096) / 365;
            let doy = days - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            MONTHS
                .get(usize::try_from(m - 1).unwrap_or(0))
                .map_or_else(|| "earlier".to_owned(), |name| format!("{name} {d}"))
        }
    }
}

#[cfg(test)]
mod config_tests;

enum ConfigConfirmation {
    // A late full notification for this same write can still fill in the
    // dependent fields that session/info does not expose.
    Metadata(RequestId),
    Options(RequestId),
}

struct CompletedConfig {
    request: ConfigRequest,
    // Goose can update effort support without changing the selected
    // values. Match the full snapshot without retaining every catalogue.
    snapshot_hash: Option<u64>,
}

#[derive(Default)]
pub(crate) struct ConfigRequests {
    sequence: RequestId,
    session: RequestId,
    revision: RequestId,
    latest: HashMap<String, RequestId>,
    confirmed: HashMap<String, ConfigConfirmation>,
    unconfirmed: HashMap<String, RequestId>,
    pending: Vec<ConfigRequest>,
    recent: VecDeque<CompletedConfig>,
    snapshot_hasher: RandomState,
}

impl ConfigRequests {
    // Notifications on this connection may still belong to the previous chat.
    fn retire(&mut self) {
        self.session = self.session.next();
        self.revision = self.revision.next();
        self.latest.clear();
        self.confirmed.clear();
        self.unconfirmed.clear();
    }

    fn begin_load(ctx: &AppCtx) -> RequestId {
        ctx.config_options.clone().write().clear();
        let mut requests = ctx.config_requests;
        let mut requests = requests.write();
        requests.retire();
        requests.revision
    }

    fn apply_load(ctx: &AppCtx, revision: RequestId, raw: &Value) {
        if ctx.config_requests.peek().revision == revision {
            ctx.config_options
                .clone()
                .set(goose_acp_client::config_options_from(raw));
        }
    }

    pub(crate) fn unconfirmed(&self, option: &ConfigOption) -> bool {
        self.unconfirmed.contains_key(&option.config_id)
    }

    // The socket actor sends RPC results and updates over separate channels.
    // Even an already completed RPC may have a notification queued for the
    // UI. Bound this history for agents that send no paired notification.
    fn finish(&mut self, id: RequestId, result: &Result<Vec<ConfigOption>, AcpError>) {
        const RECENT_LIMIT: usize = 64;
        let Some(index) = self.pending.iter().position(|r| r.id == id) else {
            return;
        };
        let request = self.pending.remove(index);
        let snapshot_hash = match result {
            Ok(options) => Some(self.snapshot_hasher.hash_one(options)),
            Err(AcpError::Timeout) => None,
            Err(_) => return,
        };
        if self.recent.len() == RECENT_LIMIT {
            self.recent.pop_front();
        }
        self.recent.push_back(CompletedConfig {
            request,
            snapshot_hash,
        });
    }

    fn take_echo(&mut self, session_id: &str, options: &[ConfigOption]) -> Option<ConfigRequest> {
        // No ACP request ID is attached to a notification. A matching raw
        // choice is the strongest evidence available before the RPC returns.
        let matches = |request: &ConfigRequest| {
            request.target.0 == session_id
                && options.iter().any(|option| {
                    option.config_id == request.option
                        && option.current_value.as_ref() == Some(&request.value)
                })
        };
        if let Some(index) = self.pending.iter().rposition(matches) {
            let request = self.pending.remove(index);
            // The notification channel is FIFO. Older successful responses
            // for this choice no longer need a marker after a later update.
            // Timed-out writes may still be in progress on the server.
            self.recent.retain(|old| {
                old.snapshot_hash.is_none()
                    || old.request.id > request.id
                    || old.request.target.0 != session_id
                    || old.request.option != request.option
            });
            return Some(request);
        }
        let snapshot_hash = self.snapshot_hasher.hash_one(options);
        let index = self.recent.iter().rposition(|old| {
            old.request.target.0 == session_id
                && match old.snapshot_hash {
                    None => matches(&old.request),
                    Some(hash) => hash == snapshot_hash,
                }
        })?;
        self.recent.remove(index).map(|old| old.request)
    }
}

fn accepts_config_reply(
    active: &GooseSessionId,
    target: &GooseSessionId,
    latest: RequestId,
    reply: RequestId,
) -> bool {
    active.0 == target.0 && latest == reply
}

#[derive(Clone)]
struct ConfigRequest {
    owner: Owner,
    target: GooseSessionId,
    option: String,
    value: String,
    id: RequestId,
    session: Option<RequestId>,
    revision: RequestId,
}

impl ConfigRequest {
    fn start(ctx: &AppCtx, session_id: &str, option: &str, value: &str) -> Self {
        let mut requests = ctx.config_requests;
        let mut requests = requests.write();
        requests.sequence = requests.sequence.next();
        let target = GooseSessionId(session_id.to_owned());
        let request = Self {
            owner: ctx.goose_owner.peek().clone(),
            session: target.is_open(ctx).then_some(requests.session),
            target,
            option: option.to_owned(),
            value: value.to_owned(),
            id: requests.sequence,
            revision: requests.revision,
        };
        if request.session.is_some() {
            requests.latest.insert(request.option.clone(), request.id);
        }
        requests.pending.push(request.clone());
        request
    }

    fn current(&self, ctx: &AppCtx) -> bool {
        if !ctx.owns_goose(&self.owner) {
            return false;
        }
        let Some(active) = ctx.chat.peek().session_id.clone() else {
            return false;
        };
        let requests = ctx.config_requests.peek();
        self.session == Some(requests.session)
            && requests.latest.get(&self.option).is_some_and(|latest| {
                accepts_config_reply(&GooseSessionId(active), &self.target, *latest, self.id)
            })
    }

    fn affects(&self, field: &str) -> bool {
        self.option == field
            || matches!(
                (self.option.as_str(), field),
                ("provider", "model" | "thinking_effort") | ("model", "thinking_effort")
            )
    }

    fn superseded(&self, requests: &ConfigRequests, field: &str) -> bool {
        if requests
            .unconfirmed
            .get(field)
            .is_some_and(|id| *id > self.id)
        {
            return true;
        }
        match requests.confirmed.get(field) {
            Some(ConfigConfirmation::Options(id)) => *id >= self.id,
            Some(ConfigConfirmation::Metadata(id)) => *id > self.id,
            None => false,
        }
    }

    // A later tap can fail. Order successful choices separately from pending
    // intent, and preserve provider -> model -> effort dependencies when
    // merging snapshots that overlap another confirmation.
    fn confirm(&self, ctx: &AppCtx, options: &[ConfigOption]) -> bool {
        let mut requests = ctx.config_requests;
        let mut requests = requests.write();
        if !self.target.is_open(ctx)
            || self.session != Some(requests.session)
            || self.superseded(&requests, &self.option)
            || options.is_empty()
        {
            return false;
        }
        let mut merged = ctx.config_options.peek().clone();
        let full = requests.revision == self.revision;
        if full {
            merged.retain(|option| {
                self.affects(&option.config_id)
                    || options.iter().any(|o| o.config_id == option.config_id)
            });
        }
        for option in options {
            let field = &option.config_id;
            if (!full && !self.affects(field)) || self.superseded(&requests, field) {
                continue;
            }
            if let Some(old) = merged.iter_mut().find(|old| old.config_id == *field) {
                old.clone_from(option);
            } else {
                merged.push(option.clone());
            }
            if requests
                .unconfirmed
                .get(field)
                .is_some_and(|id| *id <= self.id)
            {
                requests.unconfirmed.remove(field);
            }
        }
        for option in &merged {
            let field = &option.config_id;
            if self.affects(field) && !self.superseded(&requests, field) {
                requests
                    .confirmed
                    .insert(field.clone(), ConfigConfirmation::Options(self.id));
                if !options
                    .iter()
                    .any(|o| o.config_id == *field && o.current_value.is_some())
                {
                    requests.unconfirmed.insert(field.clone(), self.id);
                }
            }
        }
        requests.revision = requests.revision.next();
        ctx.config_options.clone().set(merged);
        true
    }

    fn apply(self, ctx: &AppCtx, result: &Result<Vec<ConfigOption>, AcpError>) -> bool {
        if !ctx.owns_goose(&self.owner) {
            return false;
        }
        ctx.config_requests.clone().write().finish(self.id, result);
        if let Ok(options) = result {
            return self.confirm(ctx, options);
        }
        if !self.current(ctx) || self.superseded(&ctx.config_requests.peek(), &self.option) {
            return false;
        }
        if matches!(result, Err(AcpError::Timeout)) {
            let mut requests = ctx.config_requests;
            let mut requests = requests.write();
            for option in ctx.config_options.peek().iter() {
                if self.affects(&option.config_id) && !self.superseded(&requests, &option.config_id)
                {
                    requests
                        .unconfirmed
                        .insert(option.config_id.clone(), self.id);
                }
            }
            drop(requests);
            let ctx = *ctx;
            spawn_forever(async move { self.reconcile(&ctx).await });
        }
        true
    }

    // session/load replays history and can resume a pending turn. Goose
    // session/info exposes saved provider/model IDs, but mode and effort
    // must wait for an authoritative option set.
    async fn reconcile(&self, ctx: &AppCtx) {
        if !self.current(ctx) {
            return;
        }
        let Some(client) = ctx.client.peek().clone() else {
            return;
        };
        let Ok(info) = client.session_info(&self.target.0).await else {
            return;
        };
        if !self.current(ctx) {
            return;
        }
        let Some(meta) = info.meta else { return };
        let mut requests = ctx.config_requests;
        let mut requests = requests.write();
        for option in ctx.config_options.clone().write().iter_mut() {
            let field = &option.config_id;
            if requests.unconfirmed.get(field) != Some(&self.id) {
                continue;
            }
            let key = match field.as_str() {
                "model" => "modelId",
                "provider" => "providerId",
                _ => continue,
            };
            if let Some(value) = meta[key].as_str().filter(|v| !v.is_empty()) {
                option.current_value = Some(value.to_owned());
                requests
                    .confirmed
                    .insert(field.clone(), ConfigConfirmation::Metadata(self.id));
                requests.unconfirmed.remove(field);
                requests.revision = requests.revision.next();
            }
        }
    }
}

fn apply_config_update(ctx: &AppCtx, session_id: &str, options: Vec<ConfigOption>) {
    if options.is_empty() {
        return;
    }
    let mut requests = ctx.config_requests;
    let echo = requests.write().take_echo(session_id, &options);
    if let Some(request) = echo {
        request.confirm(ctx, &options);
    } else {
        let mut requests = requests.write();
        requests.revision = requests.revision.next();
        if ctx.chat.peek().session_id.as_deref() == Some(session_id) {
            requests.unconfirmed.retain(|id, _| {
                !options
                    .iter()
                    .any(|option| option.config_id == *id && option.current_value.is_some())
            });
        }
        ctx.config_options.clone().set(options);
    }
}

/// A refused change must leave the chip showing what the agent confirmed.
pub(crate) fn set_config_option(ctx: &AppCtx, config_id: &str, value: &str) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let Some(session_id) = ctx.chat.peek().session_id.clone() else {
        return;
    };
    let ctx = *ctx;
    let request = ConfigRequest::start(&ctx, &session_id, config_id, value);
    spawn_forever(async move {
        if !ctx.owns_goose(&request.owner) {
            return;
        }
        let result = client
            .set_config_option(&session_id, &request.option, &request.value)
            .await;
        if !request.apply(&ctx, &result) {
            return;
        }
        match result {
            Ok(_) => {}
            Err(AcpError::Timeout) => {
                show_toast(&ctx, "Change timed out. Checking session settings…");
            }
            Err(e) => show_toast(&ctx, format!("Could not switch: {e}")),
        }
    });
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap, expect or wrong-variant panic is the \
              failing check"
)]
#[expect(
    clippy::significant_drop_tightening,
    reason = "a mounted `App` holds the lock that keeps two of them from sharing the ask \
              journal's process-global storage; dropping it early is exactly what must \
              not happen, and the test's last line is where its turn ends"
)]
mod tests;
