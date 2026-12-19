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
    /// `(chat id, permission id)` answered on this device, kept until the
    /// server stops reporting them as pending.
    ///
    /// The aggregate is a snapshot: one taken a moment before a reply landed
    /// still lists the ask, and merging it would put the panel back under the
    /// thumb that just dismissed it. A tombstone that clears itself when the
    /// server agrees is the smallest thing that cannot get stuck — and a
    /// reply that *fails* removes its own, so an ask still blocking the agent
    /// comes back rather than being hidden by a lie.
    pub code_answered: Signal<HashSet<(String, String)>>,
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
    crate::timing::watch_replay("session/load.reload.first-frame", &session_id, t);
    let owner = ctx.goose_owner.peek().clone();
    let config_revision = ConfigRequests::begin_load(ctx);
    let load = ctx.config_requests.peek().session;
    let result = client.session_load(&session_id, &cwd).await;
    drain_replay(ctx, &owner).await;
    if !ctx.owns_goose(&owner) {
        return;
    }
    #[cfg(debug_assertions)]
    crate::timing::done("session/load.reload.resolve", t);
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
    crate::timing::replay_frame(session_id);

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
        // Three marks, not two: the watch is armed BEFORE the request goes
        // out, because the replayed frames the second mark is waiting for may
        // arrive before this call returns — which is the claim
        // `docs/where-state-lives.md` records as unverified, and the whole
        // reason this instrument exists.
        #[cfg(debug_assertions)]
        let t = crate::timing::start();
        #[cfg(debug_assertions)]
        crate::timing::watch_replay("session/load.first-frame", &session.0, t);
        let result = client.session_load(&session.0, &cwd).await;
        drain_replay(&ctx, &owner).await;
        if !ctx.owns_goose(&owner) {
            return;
        }
        #[cfg(debug_assertions)]
        crate::timing::done("session/load.resolve", t);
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
mod tests {
    mod accounts;
    mod refusal;

    use super::*;

    use std::sync::{Arc, Mutex, PoisonError};

    use futures_util::{FutureExt as _, SinkExt as _, StreamExt as _};
    use goose_acp_client::Feature;
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message;

    fn missing() -> AcpError {
        AcpError::Unsupported {
            feature: Feature::Scheduler,
            method: "_goose/unstable/schedules/list".to_owned(),
            reason: None,
        }
    }

    /// The load that finds nothing there leaves a screen that says so, not
    /// one that says it failed — and offers no Retry, because there is
    /// nothing on the other end to retry against.
    #[test]
    fn an_unsupported_feature_is_stated_rather_than_reported() {
        let mut remote = RemoteList::<u8>::new();
        remote.begin();
        assert_eq!(remote.fail(&missing()), None, "nothing to toast");
        assert!(remote.unsupported());
        assert!(remote.inline_error.is_none());
        assert!(!remote.loading());
    }

    /// A first load that fails leaves an empty screen behind it, so the
    /// failure has to stay on it: a toast fades and takes the only
    /// explanation with it.
    #[test]
    fn a_failure_with_an_empty_list_sticks() {
        let mut remote = RemoteList::<u8>::new();
        remote.begin();
        assert_eq!(remote.fail(&AcpError::Timeout), None, "kept on screen");
        assert_eq!(remote.inline_error.as_deref(), Some("timed out"));
        assert!(!remote.unsupported());
    }

    /// A refresh that fails over a list you can still read is a toast: the
    /// list is the screen, and a banner would push it around to say something
    /// about a call that changed nothing.
    #[test]
    fn a_failure_over_a_loaded_list_is_a_toast() {
        let mut remote = RemoteList::new();
        remote.settle(vec![1, 2, 3]);
        remote.begin();
        assert_eq!(
            remote.fail(&AcpError::Timeout).as_deref(),
            Some("timed out")
        );
        assert!(remote.inline_error.is_none());
        assert_eq!(remote.items, vec![1, 2, 3], "the list is still readable");
    }

    /// Reconnecting to a server that does have the feature has to be able to
    /// take the word back — otherwise the screen stays hidden until the app
    /// is restarted.
    #[test]
    fn a_later_success_clears_both_the_verdict_and_the_failure() {
        let mut remote = RemoteList::new();
        remote.fail(&missing());
        remote.begin();
        remote.settle(vec![7]);
        assert!(!remote.unsupported());
        assert!(remote.inline_error.is_none());
        assert_eq!(remote.items, vec![7]);
    }

    /// The previous failure goes when the retry starts, not when it lands:
    /// a spinner under a stale error message reads as still-broken.
    #[test]
    fn starting_a_load_clears_the_last_failure() {
        let mut remote = RemoteList::<u8>::new();
        remote.fail(&AcpError::Timeout);
        remote.begin();
        assert!(remote.loading());
        assert!(remote.inline_error.is_none());
    }

    /// The predicate that decides whether the stored next page is thrown
    /// away. Getting it wrong in one direction re-fetches on every space bar;
    /// in the other, it pages a search that is no longer on screen.
    #[test]
    fn only_a_different_search_discards_the_page_after_this_one() {
        assert!(search_changed("", "deploy"));
        assert!(search_changed("deploy", ""));
        assert!(search_changed("deploy", "deployment"));

        // What the server would do with these is identical, so the list must
        // not flicker between them: `SessionQuery::new` trims and drops a
        // blank, and this has to agree with it.
        assert!(!search_changed("deploy", "  deploy "));
        assert!(!search_changed("", "   "));
        assert!(!search_changed("deploy", "deploy"));
    }

    /// A `session/list` reply, parsed the way a real one is so these tests
    /// cannot invent a field name the server does not send.
    fn page(ids: &[&str], next_cursor: Option<&str>) -> SessionListResponse {
        let sessions: Vec<Value> = ids.iter().map(|id| json!({"sessionId": id})).collect();
        serde_json::from_value(json!({"sessions": sessions, "nextCursor": next_cursor})).unwrap()
    }

    fn ids(list: &[SessionInfo]) -> Vec<&str> {
        list.iter().map(|info| info.session_id.as_str()).collect()
    }

    /// The concurrent half of the trap `search_sessions` opens with by
    /// dropping the stored next page: "Load more" is tapped, the search box is
    /// typed into before that page answers, and the page arrives *after* the
    /// search has claimed the list.
    ///
    /// Allowed to land, it would file the previous search's rows under the new
    /// search's — and, worse, hand its cursor back to a re-enabled button. The
    /// next tap would then send that cursor beside today's filters, which is
    /// the "session list cursor does not match filters" `invalid_params` the
    /// whole [`SessionQuery`] design exists to make unreachable.
    #[test]
    fn a_page_from_a_superseded_fetch_is_written_nowhere() {
        // The list as it stands: page one of the unfiltered chats, with more
        // behind it — which is why there is a "Load more" to tap at all.
        let mut list = page(&["chat_1", "chat_2"], None).sessions;
        let mut next = None;
        let mut epoch = 0;

        // Tapped first.
        let more = Fetch::claim(epoch, true, SessionQuery::new(&SessionKind::ALL, None));
        epoch = more.generation;

        // A quarter of a second of typing later, the search claims the list.
        let search = Fetch::claim(
            epoch,
            false,
            SessionQuery::new(&SessionKind::ALL, Some("deploy")),
        );
        epoch = search.generation;

        // And the page from before the search is what answers first.
        let landed = more.land(
            epoch,
            page(&["chat_3"], Some("cursor-of-the-unfiltered-list")),
            &mut list,
            &mut next,
        );
        assert!(!landed, "a superseded fetch wrote to the list");
        assert_eq!(ids(&list), ["chat_1", "chat_2"], "rows of another search");
        assert_eq!(next, None, "the pre-search cursor is armed again");

        // The search's own page still lands, and it is the one that decides
        // whether there is a page after it.
        assert!(search.land(
            epoch,
            page(&["deploy_1"], Some("cursor-of-deploy")),
            &mut list,
            &mut next
        ));
        assert_eq!(ids(&list), ["deploy_1"]);
        assert_eq!(next.as_ref().unwrap().query(), Some("deploy"));
    }

    /// The other ordering of the same two fetches, because a token that
    /// discarded both would pass the test above and leave the screen blank:
    /// the search answers first, then the stale page.
    #[test]
    fn the_newest_fetch_still_lands_whichever_order_they_answer_in() {
        let mut list = page(&["chat_1"], None).sessions;
        let mut next = None;
        let mut epoch = 0;

        let more = Fetch::claim(epoch, true, SessionQuery::new(&SessionKind::ALL, None));
        epoch = more.generation;
        let search = Fetch::claim(
            epoch,
            false,
            SessionQuery::new(&SessionKind::ALL, Some("deploy")),
        );
        epoch = search.generation;

        assert!(search.land(epoch, page(&["deploy_1"], None), &mut list, &mut next));
        assert!(!more.land(
            epoch,
            page(&["chat_2"], Some("cursor-of-the-unfiltered-list")),
            &mut list,
            &mut next
        ));
        assert_eq!(ids(&list), ["deploy_1"], "the old page arrived late");
        assert_eq!(next, None, "and re-armed the button on its way past");
    }

    /// Nothing racing: "Load more" adds to the list it was tapped on rather
    /// than replacing it, and carries the chain forward.
    #[test]
    fn an_uncontested_load_more_appends() {
        let mut list = page(&["chat_1"], None).sessions;
        let mut next = None;
        let more = Fetch::claim(0, true, SessionQuery::new(&SessionKind::ALL, None));
        assert!(more.land(
            more.generation,
            page(&["chat_2"], Some("cursor-2")),
            &mut list,
            &mut next
        ));
        assert_eq!(ids(&list), ["chat_1", "chat_2"]);
        assert!(
            next.is_some(),
            "there is another page and the button says so"
        );
    }

    // ------------------------------------------------------------- harness
    //
    // `src/testkit.rs` mounts a VIEW and hands back markup, which is the right
    // shape for `src/views/` and the wrong one for this file: almost nothing
    // here draws anything. These are functions that move signals around, and
    // the thing worth asserting is the signal.
    //
    // So the same idea is taken one step further down. A component whose only
    // job is to run the real `use_app_ctx_provider` publishes the context it
    // built; the test then calls the code under test inside that dom's
    // runtime, exactly as the app does, and reads the signals back directly.

    thread_local! {
        /// Where `Probe` leaves the context it built, for `App::mount` to
        /// collect. A thread-local and not a static: `cargo test` runs these
        /// in parallel and two mounts on two threads must not see each other's.
        static MOUNTED: std::cell::Cell<Option<AppCtx>> = const { std::cell::Cell::new(None) };
    }

    #[expect(
        non_snake_case,
        reason = "a Dioxus component is named like a component, not like a fn"
    )]
    fn Probe() -> Element {
        let ctx = use_app_ctx_provider();
        MOUNTED.with(|slot| slot.set(Some(ctx)));
        rsx! { div {} }
    }

    /// A tokio runtime for the timers this module arms, and for the sockets
    /// the second half of this file talks over.
    ///
    /// `show_toast` spawns a task that sleeps for four seconds, and
    /// `tokio::time::sleep` panics on construction when no runtime is in
    /// scope. *Entering* one is what keeps polling a spawned task from
    /// exploding, which is the difference between testing the half of a
    /// function after its `spawn_forever` and not; *driving* one — with
    /// [`App::settle`] or [`App::drive`], both of which `block_on` — is what
    /// makes a timer fire and a WebSocket frame move.
    ///
    /// One runtime for the whole binary, and current-thread because
    /// `rt-multi-thread` is not among the dev-dependency's features. Only the
    /// test holding [`ONE_AT_A_TIME`] ever touches it, so nothing here calls
    /// `block_on` from two threads at once.
    fn tokio_rt() -> &'static tokio::runtime::Runtime {
        static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
        RT.get_or_init(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a current-thread tokio runtime for the toast timers and the sockets")
        })
    }

    /// Hold one receiver on the ask journal's storage channel open for as long
    /// as the test binary lives.
    ///
    /// `dioxus-sdk-storage` keeps ONE process-global sender per storage key
    /// (`client_storage/fs.rs`'s `SUBSCRIPTIONS`) and `.unwrap()`s the result
    /// of sending on it, while every *receiver* belongs to the `VirtualDom`
    /// that subscribed. So the moment the last mounted dom has been dropped
    /// the sender has no receivers left, and the next mount panics inside
    /// `use_app_ctx_provider` — before its own subscription exists to save it.
    ///
    /// Dioxus swallows a panic thrown during render, so the symptom is not a
    /// stack trace: it is a provider that publishes nothing, in whichever test
    /// happened to mount first after a gap. Measured before this existed: 4 of
    /// 25 full-suite runs failed, in six different tests, none of them twice.
    ///
    /// #220's namespaces make this belt and braces rather than load-bearing: a
    /// mount now subscribes and writes under a name nothing outside it uses, so
    /// the sender it creates cannot be found by any later write. Kept because
    /// the hazard is in a dependency, this is one line, and the bare key it
    /// holds is still the one `crate::testkit`'s two direct writers use.
    fn keep_the_journals_channel_open() {
        use dioxus_sdk_storage::{LocalStorage, StorageSubscriber as _};
        static ANCHOR: std::sync::OnceLock<
            tokio::sync::watch::Receiver<dioxus_sdk_storage::StorageChannelPayload>,
        > = std::sync::OnceLock::new();
        let _ = ANCHOR.get_or_init(|| {
            LocalStorage::subscribe::<Vec<crate::ask_journal::AskRecord>>(&"lost_asks".to_owned())
        });
    }

    /// One mounted app at a time.
    ///
    /// The ask journal's storage is process-global by construction — one file,
    /// one sender, one subscription map — so two mounts alive at once can
    /// broadcast into each other's signals. Serialising is what makes a
    /// failure here mean something about the code rather than about the order
    /// `cargo test` happened to schedule its threads in.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct App {
        /// Held for the test's whole life; see [`ONE_AT_A_TIME`]. A poisoned
        /// lock is taken anyway: one test panicking must not turn every later
        /// one into a second, unrelated failure.
        _turn: std::sync::MutexGuard<'static, ()>,
        /// Kept alive for the whole test: every signal in `ctx` is owned by a
        /// scope of this dom, and dropping it invalidates all of them.
        dom: VirtualDom,
        ctx: AppCtx,
        /// THE NAMESPACE THIS MOUNT'S PERSISTED KEYS GO UNDER, pinned so that
        /// the journal seeded below and the mount that reads it back name one
        /// file.
        ///
        /// Every other harness in the repository can leave this alone —
        /// `use_app_ctx_provider` claims a fresh namespace per mount by itself.
        /// This one cannot, because it writes a key BEFORE the mount exists and
        /// has to know what the mount will call it.
        ///
        /// Held for the whole test, and declared last so it drops last:
        /// `mount_over` retries, and every attempt has to land in the same
        /// namespace as the seed.
        _scope: crate::testkit::StorageScope,
    }

    impl App {
        fn mount() -> Self {
            Self::mount_over(&Vec::new())
        }

        /// Launch over a journal already on disk — which is the only way to
        /// reach the startup reconcile, and the only way to write a test about
        /// a process that is no longer running.
        fn mount_over(journal: &Vec<crate::ask_journal::AskRecord>) -> Self {
            use dioxus_sdk_storage::StorageBacking as _;

            let turn = ONE_AT_A_TIME
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // The provider reaches filesystem-backed storage for the ask
            // journal and panics without a directory; `testkit` owns the one
            // the whole test binary uses. The namespace INSIDE that directory
            // is this mount's own, and it is pinned before the seed below so
            // that the seed and the mount name one key (#220).
            let scope = crate::testkit::StorageScope::fresh();
            //
            // Laid down and then CHECKED, because the directory is not this
            // module's to keep: `ask_journal`'s own disk test deletes it when
            // it is done, and that test is not serialised against this lock.
            // It can land between the write and the provider reading it back,
            // and the symptom is a seeded journal that arrives empty.
            for _ in 0..20 {
                let _ = std::fs::create_dir_all(crate::testkit::storage_dir());
                keep_the_journals_channel_open();
                // The journal is the one signal backed by a real file, and the
                // file outlives the test that wrote it, so every test here says
                // what it is launching over rather than inheriting it.
                crate::ask_journal::Backing::set(crate::testkit::storage_key("lost_asks"), journal);

                let mut dom = VirtualDom::new(Probe);
                dom.rebuild_in_place();
                let ctx = MOUNTED.with(std::cell::Cell::take).expect(
                    "the probe component never published a context — Dioxus swallows a \
                     panic thrown during render, so the provider itself failed",
                );
                if dom.in_runtime(|| ctx.permission_journal.peek().len()) == journal.len() {
                    return Self {
                        _turn: turn,
                        dom,
                        ctx,
                        _scope: scope,
                    };
                }
                drop(dom);
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("the seeded ask journal never survived long enough to be read back")
        }

        /// Call into this module the way the app calls it: inside the Dioxus
        /// runtime that owns the signals, and inside a tokio runtime so a
        /// timer can be armed.
        fn run<T>(&self, f: impl FnOnce(&AppCtx) -> T) -> T {
            let _tokio = tokio_rt().enter();
            self.dom.in_runtime(|| f(&self.ctx))
        }

        /// Poll whatever `spawn_forever` queued. The app's own event loop does
        /// this; a test that skips it never reaches the body of a task.
        fn drain(&mut self) {
            let _tokio = tokio_rt().enter();
            self.dom.process_events();
        }

        /// Run one of this module's async functions to completion, inside both
        /// runtimes: the Dioxus one owns every signal it touches, the tokio one
        /// carries the socket underneath it.
        fn drive<F: std::future::Future>(&self, f: impl FnOnce(AppCtx) -> F) -> F::Output {
            let ctx = self.ctx;
            self.dom.in_runtime(|| tokio_rt().block_on(f(ctx)))
        }

        /// Poll the dom — and the sockets under it — until `done`, or until the
        /// budget runs out.
        ///
        /// Dioxus polls a spawned task from its own executor, so nothing a tap
        /// started happens without this; the timeout is what lets the tokio
        /// runtime carrying the WebSocket actor make progress while the virtual
        /// DOM has nothing to do.
        fn settle_until(&mut self, budget: Duration, done: impl Fn(&AppCtx) -> bool) {
            let ctx = self.ctx;
            let dom = &mut self.dom;
            tokio_rt().block_on(async {
                let deadline = tokio::time::Instant::now() + budget;
                loop {
                    let _ =
                        tokio::time::timeout(Duration::from_millis(5), dom.wait_for_work()).await;
                    dom.render_immediate_to_vec();
                    if dom.in_runtime(|| done(&ctx)) || tokio::time::Instant::now() >= deadline {
                        return;
                    }
                }
            });
        }

        /// Let whatever is in flight finish, when there is no one flag that
        /// says it has. Two hundred milliseconds of *consecutive* idle — an
        /// iteration with work in it resets the count — against loopback round
        /// trips measured in microseconds.
        fn settle(&mut self) {
            let dom = &mut self.dom;
            tokio_rt().block_on(async {
                let mut idle = 0;
                while idle < 20 {
                    if tokio::time::timeout(Duration::from_millis(10), dom.wait_for_work())
                        .await
                        .is_err()
                    {
                        idle += 1;
                    } else {
                        idle = 0;
                    }
                    dom.render_immediate_to_vec();
                }
            });
        }

        /// Point the app at `server` and press Connect, the way the Settings
        /// screen does.
        fn dial(&self, server: &Server) -> bool {
            let base = server.base_url.clone();
            self.run(|ctx| {
                ctx.settings.clone().set(Settings {
                    server_url: base,
                    ..Settings::default()
                });
            });
            self.drive(|ctx| async move { establish(&ctx).await })
        }

        /// A live client with no `establish` behind it, for the tests that are
        /// about what a request does rather than about how the connection was
        /// opened.
        ///
        /// The event stream comes back to the caller and has to be kept: the
        /// transport gives up the socket when the last receiver goes away, so a
        /// test that dropped it would have a connection that died between the
        /// handshake and the first request.
        fn attach(&self, server: &Server) -> mpsc::Receiver<AcpEvent> {
            let cfg = ConnectConfig {
                base_url: server.base_url.clone(),
                secret: String::new(),
                fingerprint: None,
            };
            let (client, events, _info) = tokio_rt()
                .block_on(AcpClient::connect(&cfg))
                .expect("the mock server accepted the handshake");
            self.run(|ctx| ctx.client.clone().set(Some(client)));
            events
        }

        /// Put a chat on screen, the way `open_session` would have.
        fn open_chat(&self, session_id: &str, title: &str) {
            self.run(|ctx| {
                ctx.chat.clone().set(ChatState {
                    session_id: Some(session_id.to_owned()),
                    title: title.to_owned(),
                    ..ChatState::default()
                });
            });
        }

        fn items(&self) -> Vec<String> {
            self.run(|ctx| transcript(&ctx.chat.peek().items))
        }

        fn toast(&self) -> Option<String> {
            self.run(|ctx| ctx.toast.peek().clone())
        }

        fn journal(&self) -> Vec<crate::ask_journal::AskRecord> {
            self.run(|ctx| ctx.permission_journal.peek().clone())
        }
    }

    /// A compact rendering of the transcript, so a failing assertion names
    /// what was actually folded rather than printing a length.
    fn transcript(items: &[ChatItem]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                ChatItem::User { text, attachments } => {
                    let names: Vec<&str> = attachments.iter().map(|a| a.name.as_str()).collect();
                    format!("user:{text}:[{}]", names.join(","))
                }
                ChatItem::Assistant { message_id, text } => {
                    format!("assistant:{}:{text}", message_id.as_deref().unwrap_or("-"))
                }
                ChatItem::Thought { message_id, text } => {
                    format!("thought:{}:{text}", message_id.as_deref().unwrap_or("-"))
                }
                ChatItem::Tool {
                    id,
                    title,
                    kind,
                    status,
                    output,
                    ..
                } => format!("tool:{id}:{title}:{kind}:{status}:{output}"),
            })
            .collect()
    }

    /// Run the event pump over a fixed list of events and let it finish.
    ///
    /// The sender is dropped before the pump starts, so `recv` answers from
    /// the buffer and then reports the stream closed: the whole loop completes
    /// on the first poll, with no executor to drive it.
    fn pump_events(app: &App, events: Vec<AcpEvent>) {
        app.run(|ctx| {
            let (tx, rx) = mpsc::channel(64);
            for event in events {
                tx.try_send((event, None))
                    .expect("the test channel holds 64");
            }
            drop(tx);
            let owner = ctx.goose_owner.peek().clone();
            pump_for(ctx, rx, &owner, ReplayDrain::new(ctx))
                .now_or_never()
                .expect("the pump parked on an event it should have taken from the buffer");
        });
    }

    fn session(id: &str, title: Option<&str>) -> SessionInfo {
        serde_json::from_value(json!({"sessionId": id, "title": title})).unwrap()
    }

    /// A `session/update` notification, parsed the way a real one is so a test
    /// cannot invent a tag or a field name the server never sends.
    fn notify(session_id: &str, raw: Value) -> AcpEvent {
        AcpEvent::Update {
            session_id: session_id.to_owned(),
            update: SessionUpdate::from_value(raw),
        }
    }

    fn ask(request_id: i64, session_id: &str, tool_call: Value) -> AcpEvent {
        AcpEvent::Permission(PermissionRequest {
            request_id: json!(request_id),
            session_id: session_id.to_owned(),
            tool_call: serde_json::from_value(tool_call).unwrap(),
            options: serde_json::from_value(json!([{"optionId":"allow_once"}])).unwrap(),
        })
    }

    // -------------------------------------------------------- pure helpers

    /// The `serde(default)` on `Settings` is the difference between an upgrade
    /// that keeps your server and one that silently forgets it: the storage
    /// layer falls back to `Default` on a parse error, so a settings blob
    /// written before the Code tab existed would take the goose URL, the
    /// secret and the pin down with it.
    #[test]
    fn settings_saved_before_the_code_tab_existed_keep_their_server() {
        let old = json!({
            "server_url": "https://brain.tailnet.ts.net",
            "secret_key": "hunter2",
            "fingerprint": "AA:BB",
            "working_dir": "/srv/work"
        });
        let parsed: Settings = serde_json::from_value(old).expect(
            "settings written by a build without the code-agent fields no longer parse, so \
             every upgrading user is handed a blank Settings screen",
        );
        assert_eq!(parsed.server_url, "https://brain.tailnet.ts.net");
        assert_eq!(parsed.secret_key, "hunter2");
        assert_eq!(parsed.working_dir, "/srv/work");
        // The absent fields fall back to the same values a first launch has —
        // compared against `Default` rather than against "" because a debug
        // build may have been seeded with `GOOSE_DEV_*`.
        let fresh = Settings::default();
        assert_eq!(parsed.code_server_url, fresh.code_server_url);
        assert_eq!(parsed.code_password, fresh.code_password);

        // And the degenerate case the storage layer can hand back.
        assert!(serde_json::from_str::<Settings>("{}").unwrap() == fresh);
    }

    /// The same rule one level down, for the Code tab's on-device transcript
    /// cache. Without the default on `attachments`, one cached chat written by
    /// an older build fails to parse and the whole cache goes with it — which
    /// is the offline-readable transcript, gone.
    #[test]
    fn a_cached_transcript_from_before_attachments_still_parses() {
        let old = json!([
            {"User": {"text": "have a look at this"}},
            {"Assistant": {"message_id": "m1", "text": "looking"}}
        ]);
        let items: Vec<ChatItem> = serde_json::from_value(old).expect(
            "a transcript cached before messages carried attachments no longer parses, so the \
             whole on-device cache is discarded",
        );
        assert_eq!(
            transcript(&items),
            ["user:have a look at this:[]", "assistant:m1:looking"]
        );
    }

    /// The pin travels or the connection is refused; it never quietly becomes
    /// "no pin". A `?` dropped from the fingerprint line would connect to a
    /// server whose certificate nobody checked.
    #[test]
    fn a_malformed_fingerprint_refuses_the_connection_rather_than_dropping_the_pin() {
        let pinned = Settings {
            server_url: "https://brain.tailnet.ts.net".to_owned(),
            secret_key: "hunter2".to_owned(),
            fingerprint: "AA:".to_owned() + &"BB:".repeat(30) + "CC",
            ..Settings::default()
        };
        let cfg = connect_config(&pinned).expect("a 32-byte colon-separated fingerprint parses");
        assert_eq!(cfg.base_url, "https://brain.tailnet.ts.net");
        assert_eq!(cfg.secret, "hunter2");
        assert_eq!(
            cfg.fingerprint.map(|fp| fp[0]),
            Some(0xAA),
            "the pin reached the connect config"
        );

        let unpinned = Settings {
            fingerprint: "   ".to_owned(),
            ..Settings::default()
        };
        assert_eq!(
            connect_config(&unpinned).unwrap().fingerprint,
            None,
            "a blank fingerprint box means no pin, not a broken one"
        );

        let broken = Settings {
            fingerprint: "not-a-fingerprint".to_owned(),
            ..Settings::default()
        };
        let err = connect_config(&broken)
            .expect_err("a fingerprint that is not 32 hex bytes was accepted and thrown away");
        assert!(
            err.contains("32 hex bytes"),
            "the error has to name the format the box wants: {err}"
        );
    }

    /// A list nobody has fetched yet is not a list that is loading. Derived
    /// `Default` cannot be used here (it would demand `T: Default`), so this
    /// is hand-written and could disagree with `new` — a `loading: true` would
    /// put a spinner on every feature screen before its first request.
    #[test]
    fn an_unfetched_list_shows_neither_a_spinner_nor_a_failure() {
        let fresh = RemoteList::<u8>::default();
        assert!(fresh.items.is_empty());
        assert!(
            !fresh.loading(),
            "a screen that has not asked yet is not busy"
        );
        assert!(!fresh.unsupported());
        assert!(fresh.inline_error.is_none());
    }

    /// The rule that draws a time separator into the transcript. Too eager and
    /// every pause for thought becomes a rule across the chat; too slow and
    /// yesterday's conversation runs into today's with nothing between them.
    #[test]
    fn only_a_pause_of_minutes_puts_a_rule_in_the_transcript() {
        let now = now_secs();

        // The very first append has nothing to measure against.
        let (mut marks, mut last_at) = (Vec::new(), 0);
        mark_gap(0, &mut marks, &mut last_at);
        assert!(marks.is_empty(), "a first message is not a resumption");
        assert!(last_at >= now, "the append was stamped");

        // A reply moments later belongs to the same conversation.
        last_at = now - 30;
        mark_gap(1, &mut marks, &mut last_at);
        assert!(marks.is_empty(), "a 30-second pause is thinking, not a gap");

        // Under the ten-minute threshold, still nothing.
        last_at = now - 570;
        mark_gap(1, &mut marks, &mut last_at);
        assert!(marks.is_empty(), "nine and a half minutes is not a gap");

        // Over it, and the mark points at the item about to be pushed.
        last_at = now - 630;
        mark_gap(7, &mut marks, &mut last_at);
        assert_eq!(marks.len(), 1, "a ten-minute pause went unmarked");
        assert_eq!(marks[0].0, 7, "the rule sits before the resuming item");
        assert!(
            marks[0].1 >= now,
            "the rule is stamped with when things resumed, not when they stopped"
        );
    }

    /// The badge on a list row. Each unit is what the reader is actually
    /// tracking, and an off-by-one in a threshold reads as a chat that
    /// happened "60m" ago rather than "1h".
    #[test]
    fn a_recent_row_is_counted_in_the_unit_the_reader_thinks_in() {
        let now = now_secs();
        assert_eq!(relative_time(now - 5), "now");
        assert_eq!(relative_time(now - 30), "now");
        assert_eq!(relative_time(now - 130), "2m");
        assert_eq!(relative_time(now - 3_500), "58m");
        assert_eq!(relative_time(now - 3_700), "1h");
        assert_eq!(relative_time(now - 40_000), "11h");
        assert_eq!(relative_time(now - 90_000), "1d");
        assert_eq!(relative_time(now - 500_000), "5d");
        // A clock that has gone backwards (or a server stamp from the near
        // future) must still produce a badge rather than a negative one.
        assert_eq!(relative_time(now + 3_600), "now");
    }

    /// Past a week the badge becomes a date, and the civil-date arithmetic
    /// behind it is written out by hand here rather than pulled from a crate.
    /// A month index off by one puts every row in the wrong month.
    #[test]
    fn an_old_row_is_dated_rather_than_counted() {
        let on = |ts: &str| relative_time(rfc3339_to_epoch(ts).expect("a valid RFC3339 stamp"));
        assert_eq!(on("2021-01-01T00:00:00Z"), "Jan 1");
        assert_eq!(on("2020-02-29T12:00:00Z"), "Feb 29", "a leap day");
        assert_eq!(on("2020-03-01T12:00:00Z"), "Mar 1", "the day after one");
        assert_eq!(on("2021-03-01T12:00:00Z"), "Mar 1", "and a non-leap year");
        assert_eq!(on("2019-07-04T23:59:59Z"), "Jul 4");
        assert_eq!(on("2018-12-31T00:00:00Z"), "Dec 31");
        assert_eq!(on("1999-11-15T06:30:00Z"), "Nov 15", "before the epoch era");
        assert_eq!(on("1968-05-20T00:00:00Z"), "May 20", "before the epoch");
    }

    /// The `OpenCode` API reports timestamps as floats. The truncating cast is
    /// what lets one badge function serve both backends; if it rounded the
    /// wrong way the two tabs would disagree about the same instant.
    #[test]
    fn a_fractional_timestamp_reads_the_same_as_a_whole_one() {
        let epoch = rfc3339_to_epoch("2019-07-04T23:59:59Z").unwrap();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a 2019 epoch second is far inside f64's exact-integer range"
        )]
        let as_float = epoch as f64;
        assert_eq!(relative_time_secs(as_float + 0.75), "Jul 4");
        assert_eq!(relative_time_secs(as_float), relative_time(epoch));
    }

    // ------------------------------------------- lifecycle, toasts, loading

    /// The state the window opens in. "Connecting is an explicit user action"
    /// is a promise about a phone on somebody else's network: a launch that
    /// landed on Chats, or one that dialled out on its own, would reach for
    /// the tailnet before anyone asked it to.
    #[test]
    fn the_app_opens_disconnected_on_settings() {
        let app = App::mount();
        app.run(|ctx| {
            assert!(matches!(*ctx.screen.peek(), Screen::Settings));
            assert!(matches!(*ctx.tab.peek(), Tab::Home));
            assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
            assert!(!ctx.conn.peek().is_connected());
            assert!(!*ctx.want_connected.peek(), "nothing is dialling out yet");
            assert!(ctx.client.peek().is_none());
            assert!(!*ctx.drawer_open.peek());
            assert!(
                *ctx.code_diff_wrap.peek(),
                "the review screen soft-wraps until somebody turns it off"
            );
        });
    }

    /// A toast says the newest thing, not the first thing. Two failures in
    /// quick succession that left the older sentence up would report a problem
    /// the reader has already moved past.
    #[test]
    fn a_toast_says_the_most_recent_thing() {
        let app = App::mount();
        assert_eq!(app.toast(), None, "nothing has gone wrong yet");
        app.run(|ctx| show_toast(ctx, "Failed to list sessions"));
        assert_eq!(app.toast().as_deref(), Some("Failed to list sessions"));
        app.run(|ctx| show_toast(ctx, format!("Rename failed: {}", "timed out")));
        assert_eq!(app.toast().as_deref(), Some("Rename failed: timed out"));
    }

    /// Disconnect has to take the *intent* down with the socket. The reconnect
    /// loop and the pump's `Disconnected` arm both read `want_connected`, so a
    /// disconnect that left it set would have the phone dialling back out
    /// every thirty seconds after the user asked it to stop.
    #[test]
    fn disconnecting_stops_the_app_wanting_to_be_connected() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.want_connected.clone().set(true);
            disconnect(ctx);
            assert!(
                !*ctx.want_connected.peek(),
                "Disconnect left the app still trying to reconnect"
            );
        });
    }

    /// A server address that cannot be dialled is reported on the Settings
    /// screen rather than swallowed, and it must not leave the app believing
    /// it is connected — `want_connected` is what arms the reconnect loop, and
    /// arming it here would retry a URL that can never work.
    #[test]
    fn an_unusable_server_address_fails_the_connection_rather_than_hanging() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: String::new(),
                ..Settings::default()
            });
            let connected = establish(ctx)
                .now_or_never()
                .expect("a blank address is refused before any socket is opened");
            assert!(!connected);
            match &*ctx.conn.peek() {
                ConnState::Failed(message) => assert!(
                    message.contains("empty"),
                    "the Settings screen has to say what is wrong with the address: {message}"
                ),
                _ => panic!("a blank server address did not fail the connection"),
            }
            assert!(!*ctx.want_connected.peek(), "nothing to reconnect to");

            // And the other refusal, one step earlier: the pin is unreadable,
            // so the connection is not attempted at all.
            ctx.settings.clone().set(Settings {
                server_url: "https://brain.tailnet.ts.net".to_owned(),
                fingerprint: "nonsense".to_owned(),
                ..Settings::default()
            });
            assert!(!establish(ctx)
                .now_or_never()
                .expect("a bad pin is refused without opening a socket"));
            match &*ctx.conn.peek() {
                ConnState::Failed(message) => assert!(message.contains("32 hex bytes")),
                _ => panic!("a malformed pin did not fail the connection"),
            }
        });
    }

    /// The shared fetch-into-a-list helper, driven through all three of its
    /// endings. Every feature screen goes through it, so a mistake here is the
    /// same mistake on five screens at once.
    #[test]
    fn a_feature_load_keeps_its_spinner_and_its_failure_in_step() {
        let app = App::mount();
        app.run(|ctx| {
            // A failure over nothing stays on screen: a toast would fade and
            // leave a blank page with no explanation on it. So it must not
            // toast — checked while nothing has toasted yet, which is the only
            // moment the absence can be told apart from a stale sentence.
            let empty: Signal<RemoteList<u8>> =
                Signal::new_in_scope(RemoteList::new(), ScopeId::ROOT);
            load_remote(
                ctx,
                empty,
                std::future::ready(Err(AcpError::Timeout)),
                std::convert::identity,
            )
            .now_or_never()
            .expect("a ready fetch settles without an executor");
            assert_eq!(empty.peek().inline_error.as_deref(), Some("timed out"));
            assert!(!empty.peek().loading(), "the spinner outlived the failure");
            assert_eq!(
                *ctx.toast.peek(),
                None,
                "a failure kept on screen was ALSO toasted, so the reader is told twice \
                 and one of the two disappears"
            );

            let slot: Signal<RemoteList<u8>> =
                Signal::new_in_scope(RemoteList::new(), ScopeId::ROOT);
            load_remote(
                ctx,
                slot,
                std::future::ready(Ok(vec![1, 2, 3])),
                std::convert::identity,
            )
            .now_or_never()
            .unwrap();
            assert_eq!(slot.peek().items, vec![1, 2, 3]);
            assert!(!slot.peek().loading(), "the spinner outlived the response");
            assert_eq!(*ctx.toast.peek(), None, "a success is not worth a sentence");

            // A failure over a list you can still read is a toast, and the
            // rows stay put underneath it.
            load_remote(
                ctx,
                slot,
                std::future::ready(Err(AcpError::Timeout)),
                std::convert::identity,
            )
            .now_or_never()
            .unwrap();
            assert_eq!(slot.peek().items, vec![1, 2, 3], "the list is still there");
            assert!(slot.peek().inline_error.is_none());
            assert_eq!(ctx.toast.peek().as_deref(), Some("timed out"));
        });
    }

    // ------------------------------------------- the pump: folding a stream

    /// The stream carries every session the agent is running, not just the one
    /// on screen. Folding another chat's words into this transcript would put
    /// a stranger's conversation in front of the reader.
    #[test]
    fn a_chunk_for_another_session_never_reaches_the_open_chat() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                notify(
                    "s2",
                    json!({"sessionUpdate": "agent_message_chunk",
                           "content": {"type": "text", "text": "not yours"}}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "agent_message_chunk",
                           "content": {"type": "text", "text": "yours"}}),
                ),
            ],
        );
        assert_eq!(app.items(), ["assistant:-:yours"]);
    }

    /// goose streams a reply a token at a time. Each chunk becoming a bubble
    /// of its own is the difference between a paragraph and forty stacked
    /// cards; a new `messageId` starting a bubble is what keeps two answers
    /// apart.
    #[test]
    fn streamed_chunks_of_one_message_are_one_bubble() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        let chunk = |id: Option<&str>, text: &str| {
            notify(
                "s1",
                json!({"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": text},
                       "messageId": id}),
            )
        };
        pump_events(
            &app,
            vec![
                chunk(Some("m1"), "The deploy "),
                chunk(Some("m1"), "is green."),
                // An empty chunk is not a bubble and not a break in one.
                chunk(Some("m1"), ""),
                chunk(Some("m2"), "Anything else?"),
                // No id at all: goose's older shape, which appends to whatever
                // is being written rather than starting a new bubble.
                chunk(None, " (I'll wait.)"),
            ],
        );
        assert_eq!(
            app.items(),
            [
                "assistant:m1:The deploy is green.",
                "assistant:m2:Anything else? (I'll wait.)"
            ]
        );
    }

    /// Reasoning and reply are two different things on screen — one is folded
    /// away, the other is the answer — so a thought must never land in the
    /// bubble beside it even when the two share a message id.
    #[test]
    fn a_thought_and_a_reply_do_not_share_a_bubble() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        let of = |tag: &str, text: &str| {
            notify(
                "s1",
                json!({"sessionUpdate": tag,
                       "content": {"type": "text", "text": text},
                       "messageId": "m1"}),
            )
        };
        pump_events(
            &app,
            vec![
                of("agent_thought_chunk", "check the logs "),
                of("agent_thought_chunk", "first"),
                of("agent_message_chunk", "Logs look fine."),
                of("agent_thought_chunk", "done"),
            ],
        );
        assert_eq!(
            app.items(),
            [
                "thought:m1:check the logs first",
                "assistant:m1:Logs look fine.",
                "thought:m1:done"
            ]
        );
    }

    /// Replaying a session hands back the reader's own turns. A photo comes
    /// back as bytes and a mime type, and hanging it off the message is what
    /// keeps the transcript from reading "[image: image/jpeg]" where a picture
    /// used to be — with the name and the thumbnail this device still holds.
    #[test]
    fn a_replayed_photo_hangs_off_the_message_rather_than_becoming_its_text() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState {
                session_id: Some("s1".to_owned()),
                attach_replay: vec![crate::attach::Attachment {
                    name: "roof.jpg".to_owned(),
                    mime: "image/jpeg".to_owned(),
                    size: 3,
                    thumb: "THUMB".to_owned(),
                }],
                ..ChatState::default()
            });
        });
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "user_message_chunk",
                           "content": {"type": "text", "text": "what is "}}),
                ),
                // goose splits a replayed message into blocks, and an
                // untagged second one belongs to the turn already open — a
                // bubble per block would break one sentence into two.
                notify(
                    "s1",
                    json!({"sessionUpdate": "user_message_chunk",
                           "content": {"type": "text", "text": "this?"}}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "user_message_chunk",
                           "content": {"type": "image", "data": "QUJD", "mimeType": "image/jpeg"}}),
                ),
            ],
        );
        assert_eq!(
            app.items(),
            ["user:what is this?:[roof.jpg]"],
            "the photo either became text of its own or opened a second turn"
        );
        assert_eq!(
            app.run(|ctx| ctx.chat.peek().items.len()),
            1,
            "one message with a photo is one turn, not two"
        );

        // A message that is nothing but a photo has no bubble to hang off, so
        // it opens one — with an empty text, not a placeholder.
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "agent_message_chunk",
                           "content": {"type": "text", "text": "a roof"}}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "user_message_chunk",
                           "content": {"type": "image", "data": "REVG", "mimeType": "image/png"}}),
                ),
            ],
        );
        assert_eq!(
            app.items(),
            [
                "user:what is this?:[roof.jpg]",
                "assistant:-:a roof",
                "user::[Image]"
            ]
        );
    }

    /// A tool call and everything that happens to it are one row that changes,
    /// not a row per notification. goose sends the title, the kind, the status
    /// and the output in separate updates, and a row that failed to find its
    /// call would leave the transcript showing "pending" forever.
    #[test]
    fn a_tool_call_and_its_updates_are_one_row() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                // Only the id: everything else falls back.
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "call_1"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "call_2",
                           "title": "shell: uname -a", "kind": "execute", "status": "pending"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_2",
                           "status": "completed",
                           "content": [{"type": "content",
                                        "content": {"type": "text", "text": "Linux brain"}}]}),
                ),
                // A second batch of output is appended, on its own line.
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_2",
                           "title": "shell", "kind": "other",
                           "content": [{"type": "content",
                                        "content": {"type": "text", "text": "6.1.0"}}]}),
                ),
                // And an update for a call that never arrived changes nothing.
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "ghost",
                           "status": "failed"}),
                ),
            ],
        );
        assert_eq!(
            app.items(),
            [
                "tool:call_1:tool:other:pending:",
                "tool:call_2:shell:other:completed:Linux brain\n6.1.0"
            ]
        );
    }

    /// A FILE EDIT KEEPS BOTH HALVES ALL THE WAY TO THE ITEM.
    ///
    /// `content_text` renders a diff as `[diff: path]` and the NEW text only —
    /// that is what the phone's `<pre>` has always shown and it does not move
    /// here. The deletions are what a reader opens a diff for, and until this
    /// field existed they were decoded by the client (#191) and then dropped
    /// again by the item, one layer from the view.
    ///
    /// Both arrival routes are exercised, because they are different code: the
    /// call carries the array on the way in, and an update appends to it
    /// beat by beat.
    #[test]
    fn a_tool_call_carrying_a_diff_keeps_the_old_side_of_it() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "e1",
                           "title": "edit", "kind": "edit", "status": "in_progress",
                           "content": [{"type": "diff", "path": "src/scheduler.rs",
                                        "oldText": "fn tick() {}",
                                        "newText": "fn tick() { run(); }"}]}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1",
                           "status": "completed",
                           "content": [{"type": "diff", "path": "src/main.rs",
                                        "newText": "fn main() {}"},
                                       {"type": "terminal", "terminalId": "term_1"}]}),
                ),
            ],
        );

        let diffs = app.run(|ctx| {
            let items = ctx.chat.peek().items.clone();
            let ChatItem::Tool { contents, .. } = items.first().expect("the tool item") else {
                panic!("the first item is not a tool call")
            };
            contents.clone()
        });
        assert_eq!(
            diffs,
            [
                ToolCallContent::Diff(goose_acp_client::FileDiff {
                    path: Some("src/scheduler.rs".to_owned()),
                    old_text: Some("fn tick() {}".to_owned()),
                    new_text: Some("fn tick() { run(); }".to_owned()),
                }),
                // A file that did not exist before: `old_text: None` is a
                // different claim from `Some("")` and both survive.
                ToolCallContent::Diff(goose_acp_client::FileDiff {
                    path: Some("src/main.rs".to_owned()),
                    old_text: None,
                    new_text: Some("fn main() {}".to_owned()),
                }),
                ToolCallContent::Terminal,
            ],
            "the update replaced the call's entries instead of appending to them, \
             or a half of an edit was dropped"
        );
        // And the flat string is byte for byte what it always was.
        assert_eq!(
            app.items(),
            ["tool:e1:edit:edit:completed:[diff: src/scheduler.rs]\n\
              fn tick() { run(); }\n[diff: src/main.rs]\nfn main() {}\n[terminal output]"]
        );
    }

    /// A transcript cached by a build that predates `contents` still loads.
    ///
    /// The Code tab's cache holds `ChatItem`s as JSON, so an upgrade meets its
    /// own older writes. Without `serde(default)` the missing field is a parse
    /// error, and a parse error here takes the WHOLE cached transcript down,
    /// not one item — the same reason the attribute is on `User::attachments`.
    #[test]
    fn a_tool_item_cached_before_this_field_existed_still_decodes() {
        let older = json!({"Tool": {
            "id": "a", "title": "read", "kind": "read",
            "status": "completed", "output": "Cargo.toml"
        }});
        let item: ChatItem = serde_json::from_value(older).expect("an older cache entry");
        assert_eq!(
            transcript(std::slice::from_ref(&item)),
            ["tool:a:read:read:completed:Cargo.toml"]
        );
        let ChatItem::Tool { contents, .. } = &item else {
            panic!("an older cache entry decoded as something other than a tool")
        };
        assert!(contents.is_empty());
        // And a round trip of the structured half is lossless, which is what
        // makes caching one worth doing at all.
        let with = ChatItem::Tool {
            id: "b".to_owned(),
            title: "edit".to_owned(),
            kind: "edit".to_owned(),
            status: "completed".to_owned(),
            output: "[diff: a.rs]".to_owned(),
            contents: vec![ToolCallContent::Diff(goose_acp_client::FileDiff {
                path: Some("a.rs".to_owned()),
                old_text: Some("was".to_owned()),
                new_text: Some("is".to_owned()),
            })],
        };
        let json = serde_json::to_string(&with).expect("serialize");
        assert!(
            serde_json::from_str::<ChatItem>(&json).expect("deserialize") == with,
            "a cached edit lost a half on the way through the store: {json}"
        );
    }

    /// When a tool reports no readable content, the raw result is better than
    /// a blank row — it is the only thing on screen that says what happened.
    /// And a later real output must not be replaced by it.
    #[test]
    fn a_tool_with_no_readable_content_falls_back_to_its_raw_result() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "a", "title": "read"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                           "rawOutput": "just a string"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "b", "title": "list"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "b",
                           "rawOutput": {"count": 2}}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "c", "title": "grep"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "c",
                           "rawOutput": true}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "d", "title": "find"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "d",
                           "rawOutput": ["a", "b"]}),
                ),
            ],
        );
        assert_eq!(
            app.items(),
            [
                "tool:a:read:other:pending:just a string",
                "tool:b:list:other:pending:{\n  \"count\": 2\n}",
                // Neither a string nor a container: there is nothing worth
                // putting in a transcript, so the row stays empty.
                "tool:c:grep:other:pending:",
                "tool:d:find:other:pending:[\n  \"a\",\n  \"b\"\n]"
            ]
        );
    }

    /// goose names a session from its first message and then changes its mind.
    /// The name has to reach both places it is shown at once — the bar over the
    /// open chat and the row in the list — because a refetch of the list would
    /// take the reader's scroll position with it.
    #[test]
    fn a_generated_title_reaches_both_the_chat_and_its_row() {
        let app = App::mount();
        app.open_chat("s1", "quick question");
        app.run(|ctx| {
            ctx.sessions.clone().set(vec![
                session("s1", Some("quick question")),
                session("s2", None),
            ]);
        });
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "session_info_update", "title": "Tailscale cert rotation"}),
                ),
                // Another session's rename reaches its row and stops there.
                notify(
                    "s2",
                    json!({"sessionUpdate": "session_info_update", "title": "Nightly standup"}),
                ),
                // An update with no title at all leaves both alone.
                notify(
                    "s1",
                    json!({"sessionUpdate": "session_info_update", "updatedAt": "2026-08-29T09:00:00Z"}),
                ),
            ],
        );
        app.run(|ctx| {
            assert_eq!(ctx.chat.peek().title, "Tailscale cert rotation");
            let titles: Vec<Option<String>> = ctx
                .sessions
                .peek()
                .iter()
                .map(|s| s.title.clone())
                .collect();
            assert_eq!(
                titles,
                vec![
                    Some("Tailscale cert rotation".to_owned()),
                    Some("Nightly standup".to_owned())
                ],
                "a rename reached the bar but not the list, or the wrong row"
            );
        });
    }

    /// The context meter. It is the only warning a reader gets before a long
    /// chat starts dropping its own history, so a usage update from a chat
    /// they are not looking at must not move it.
    #[test]
    fn the_context_meter_follows_the_open_chat_only() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        let goose = |session_id: &str, update: Value| AcpEvent::GooseUpdate {
            session_id: session_id.to_owned(),
            update,
        };
        pump_events(
            &app,
            vec![goose(
                "s1",
                json!({"sessionUpdate": "usage_update", "used": 12_000, "contextLimit": 200_000}),
            )],
        );
        assert_eq!(app.run(|ctx| *ctx.usage.peek()), Some((12_000, 200_000)));

        pump_events(
            &app,
            vec![
                goose(
                    "s2",
                    json!({"sessionUpdate": "usage_update", "used": 1, "contextLimit": 2}),
                ),
                // The right session, but a different kind of goose update.
                goose("s1", json!({"sessionUpdate": "status", "text": "thinking"})),
                // The right kind, but only half the numbers: a meter with no
                // limit has nothing to draw.
                goose("s1", json!({"sessionUpdate": "usage_update", "used": 99})),
            ],
        );
        assert_eq!(
            app.run(|ctx| *ctx.usage.peek()),
            Some((12_000, 200_000)),
            "the meter moved for something that was not this chat's usage"
        );
    }

    /// The agent pushes the option set after every change, including changes
    /// made from another client — but an empty push is goose saying nothing,
    /// not goose saying "no options", and taking it literally would empty the
    /// model picker mid-conversation.
    #[test]
    fn a_pushed_option_set_replaces_the_picker_and_an_empty_one_does_not() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![notify(
                "s1",
                json!({"sessionUpdate": "config_option_update", "configOptions": [
                    {"id": "model", "name": "Model", "type": "select", "currentValue": "sonnet",
                     "options": [{"value": "sonnet", "name": "Sonnet"},
                                 {"value": "opus", "name": "Opus"}]}
                ]}),
            )],
        );
        app.run(|ctx| {
            let opts = ctx.config_options.peek();
            assert_eq!(opts.len(), 1);
            assert_eq!(opts[0].config_id, "model");
            assert_eq!(opts[0].current_label(), Some("Sonnet"));
        });

        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "config_option_update", "configOptions": []}),
                ),
                // And one for a session that is not open, which the picker
                // still takes: the options belong to the agent, not the screen.
                notify(
                    "s2",
                    json!({"sessionUpdate": "config_option_update", "configOptions": [
                        {"id": "mode", "name": "Mode", "type": "select"}]}),
                ),
            ],
        );
        app.run(|ctx| {
            let opts = ctx.config_options.peek();
            assert_eq!(opts.len(), 1);
            assert_eq!(
                opts[0].config_id, "mode",
                "an empty push emptied the picker, or a push from another \
                 session was ignored"
            );
        });
    }

    // ------------------------------------------- asks, and how they are lost

    /// An ask is written to the journal BEFORE it is queued, and what is
    /// written has to be readable months later by someone whose app was killed
    /// mid-turn. Both strings are resolved now because "now" is the only time
    /// they are knowable: a reconnect rebuilds the chat and refetches the list.
    #[test]
    fn an_ask_is_written_down_under_a_name_the_reader_will_recognise() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        app.run(|ctx| {
            ctx.sessions
                .clone()
                .set(vec![session("s2", Some("Nightly standup"))]);
        });
        pump_events(
            &app,
            vec![
                ask(
                    1,
                    "s1",
                    json!({"toolCallId": "t1", "title": "shell: uname -a"}),
                ),
                ask(2, "s2", json!({"toolCallId": "t2"})),
                ask(3, "s3", json!({"toolCallId": "t3"})),
            ],
        );

        let named: Vec<(String, String)> = app
            .journal()
            .into_iter()
            .map(|r| (r.tool_call_id, r.session_title))
            .collect();
        assert_eq!(
            named,
            vec![
                ("t1".to_owned(), "Deploy".to_owned()),
                ("t2".to_owned(), "Nightly standup".to_owned()),
                // Nothing knows this one's name, so the id is the honest
                // answer rather than a blank card.
                ("t3".to_owned(), "s3".to_owned()),
            ]
        );
        assert!(
            app.journal()
                .iter()
                .all(crate::ask_journal::AskRecord::is_open),
            "an ask that has just arrived is open, not already lost"
        );

        // Queued in arrival order and never replaced: each one blocks a turn
        // until it is answered, so dropping one hangs the agent.
        let queued: Vec<String> = app.run(|ctx| {
            ctx.goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect()
        });
        assert_eq!(queued, ["t1", "t2", "t3"]);
    }

    /// The measured case the whole journal exists for (docs/permission-
    /// durability.md section 0): the app is killed with an ask on screen, so
    /// nothing in that process ever got to say what became of it. The
    /// reconcile at the next launch is the only thing that can, and it has to
    /// write its verdict back — a launch that only decided in memory would
    /// call the same ask a fresh loss on every launch after this one.
    #[test]
    fn an_ask_the_app_was_killed_on_is_reported_at_the_next_launch() {
        let stranded = crate::ask_journal::AskRecord::open(
            "s1".to_owned(),
            "Deploy".to_owned(),
            "t1".to_owned(),
            "shell: uname -a".to_owned(),
            now_secs() - 60,
        );
        let app = App::mount_over(&vec![stranded]);
        let journal = app.journal();
        assert_eq!(journal.len(), 1, "the stranded ask was dropped at launch");
        assert_eq!(journal[0].title, "shell: uname -a");
        assert!(
            matches!(
                journal[0].state,
                crate::ask_journal::AskState::Lost {
                    cause: crate::ask_journal::LostCause::AppEnded,
                    ..
                }
            ),
            "an ask left open by a killed process is still being called open, so the \
             round it belonged to is lost in silence"
        );

        // A launch with nothing to reconcile changes nothing — and costs no
        // write, which is what the return value of the reconcile is for.
        let settled = app.journal();
        drop(app);
        let again = App::mount_over(&settled);
        assert_eq!(
            again.journal(),
            settled,
            "a second launch re-dated the loss"
        );
    }

    /// The card names the ask the way the modal named it. The fallback chain
    /// has to be the same one, or a loss is reported for a tool the reader
    /// never saw under that name.
    #[test]
    fn an_ask_with_no_title_falls_back_to_its_tool_and_then_to_a_sentence() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(
                    1,
                    "s1",
                    json!({"toolCallId": "t1", "title": "shell: uname -a"}),
                ),
                ask(
                    2,
                    "s1",
                    json!({"toolCallId": "t2",
                           "_meta": {"goose": {"toolCall": {"toolName": "developer__shell"}}}}),
                ),
                ask(3, "s1", json!({"toolCallId": "t3"})),
            ],
        );
        let titles: Vec<String> = app.journal().into_iter().map(|r| r.title).collect();
        assert_eq!(
            titles,
            ["shell: uname -a", "developer__shell", "Run a tool"],
            "a card with no name on it says nothing about what was lost"
        );
    }

    /// The agent can take its own question back. There is then nothing left to
    /// tell anyone, so the entry goes — a journal that kept it would report a
    /// lost round that was never lost.
    #[test]
    fn an_ask_the_agent_takes_back_leaves_nothing_behind() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "one"})),
                ask(2, "s1", json!({"toolCallId": "t2", "title": "two"})),
                AcpEvent::RequestCancelled {
                    request_id: json!(1),
                },
            ],
        );
        let left: Vec<String> = app.journal().into_iter().map(|r| r.tool_call_id).collect();
        assert_eq!(left, ["t2"], "the withdrawn ask is still being reported");
        let queued: Vec<String> = app.run(|ctx| {
            ctx.goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect()
        });
        assert_eq!(queued, ["t2"], "a withdrawn ask is still on screen");
    }

    /// The measured case (docs/permission-durability.md section 0): the socket
    /// goes, the round is destroyed on the server, and nothing in the
    /// transcript says so. This arm is the only thing that records the loss —
    /// and it must clear the queue too, because a modal offering Allow over a
    /// dead socket is a lie.
    #[test]
    fn a_dropped_connection_is_recorded_as_a_lost_round() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        app.run(|ctx| {
            ctx.want_connected.clone().set(true);
            ctx.running_sessions
                .clone()
                .set(std::iter::once("s1".to_owned()).collect());
            ctx.chat.clone().write().running = true;
        });
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                AcpEvent::Disconnected {
                    reason: "socket closed".to_owned(),
                    cause: DisconnectCause::Transport,
                },
            ],
        );

        let journal = app.journal();
        assert_eq!(journal.len(), 1);
        assert!(
            journal[0].is_unreported_loss(),
            "the round was destroyed and the journal still calls the ask open"
        );
        assert!(matches!(
            journal[0].state,
            crate::ask_journal::AskState::Lost {
                cause: crate::ask_journal::LostCause::Connection,
                ..
            }
        ));
        app.run(|ctx| {
            assert!(
                ctx.goose_pending_permissions.peek().is_empty(),
                "an unanswerable ask is still on screen"
            );
            assert!(ctx.client.peek().is_none());
            assert!(!ctx.chat.peek().running, "the spinner outlived the socket");
            assert!(ctx.running_sessions.peek().is_empty());
            match &*ctx.conn.peek() {
                ConnState::Failed(message) => {
                    assert_eq!(message, "Connection lost: socket closed");
                }
                _ => panic!("a dropped connection did not report itself"),
            }
        });
    }

    /// The other cause, and the reason the transport reports one at all. The
    /// user pressed Disconnect: they chose it, so there is nothing to narrate,
    /// and the app must not come back to a card telling them a round was lost.
    #[test]
    fn a_disconnect_the_user_asked_for_narrates_nothing() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                AcpEvent::Disconnected {
                    reason: "closed by client".to_owned(),
                    cause: DisconnectCause::Local,
                },
            ],
        );
        assert!(
            app.journal().is_empty(),
            "pressing Disconnect left a lost-round card behind it"
        );
        app.run(|ctx| {
            assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
        });
    }

    /// The third combination of cause and flag, and the one that had no test:
    /// `Local` while `want_connected` is still set.
    ///
    /// That is not a reader who disconnected — they would have dropped the
    /// flag first. It is `establish` closing the old socket in the middle of
    /// opening its replacement, which is the case `DisconnectCause` was
    /// declared for. The socket that died is not the app's connection any
    /// more, so this event may not speak for one: no wiped client, no
    /// "Connection lost" over a badge that says connected, and above all no
    /// dialler, which would close the connection that had just come up and
    /// start the whole thing again.
    #[test]
    fn a_socket_a_reconnect_replaced_says_nothing_about_the_one_that_took_over() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        app.run(|ctx| {
            // Pointed at the server so that a dialler, if one were armed,
            // would reach it and be counted.
            ctx.settings.clone().set(Settings {
                server_url: server.base_url.clone(),
                ..Settings::default()
            });
            ctx.want_connected.clone().set(true);
            ctx.conn.clone().set(ConnState::Connected {
                agent: "goose".to_owned(),
            });
        });

        pump_events(
            &app,
            vec![AcpEvent::Disconnected {
                reason: "closed by client".to_owned(),
                cause: DisconnectCause::Local,
            }],
        );
        app.settle();

        app.run(|ctx| {
            assert!(
                ctx.client.peek().is_some(),
                "the socket that was replaced took the replacement's client with it"
            );
            assert!(
                ctx.conn.peek().is_connected(),
                "the badge says Connection lost over a connection that is up"
            );
        });
        assert!(
            server.traffic().is_empty(),
            "a dialler was armed against a connection that had already come \
             up: {:?}",
            server.traffic()
        );
    }

    /// …AND PRESSING CONNECT TWICE LEAVES THE APP CONNECTED ONCE.
    ///
    /// The end-to-end version of the test above, and the shape the defect
    /// actually had. The socket the second `establish` closed is reported by a
    /// pump that is still running, and that report used to wipe `ctx.client`,
    /// paint Failed over the live connection and arm a dialler at it — which
    /// closed the connection that had just come up, whose own pump then did
    /// the same thing again. Measured with the reconnect loop's sleep behind
    /// its attempt rather than in front of it: 149 requests against the second
    /// server before the harness stopped polling, and the app left holding no
    /// client at all. With the ramp's sleep still in front, the same run made
    /// no requests inside the window and ALSO ended with no client — the bug
    /// was there the whole time and the sleep was hiding its rate, not its
    /// existence.
    ///
    /// The two `config/read`s are `learn_default_model`, one per `establish`.
    /// Both are spawned on the Dioxus runtime and neither is polled until
    /// `settle`, by which time the current client is the second server's, so
    /// both land there. Anything past those two is a connection nobody asked
    /// for.
    #[test]
    fn connecting_over_a_live_connection_leaves_one_connection_and_no_dialler() {
        let mut app = App::mount();
        let first = serve(happy);
        let second = serve(happy);
        assert!(app.dial(&first), "the first goose refused the handshake");
        assert!(app.dial(&second), "the second goose refused the handshake");
        app.settle();

        app.run(|ctx| {
            assert!(
                ctx.conn.peek().is_connected(),
                "two presses of Connect left the app reporting a lost connection"
            );
            assert!(
                ctx.client.peek().is_some(),
                "two presses of Connect left the app with nothing to send over"
            );
        });
        assert!(
            first.methods().is_empty(),
            "the first server was still being talked to: {:?}",
            first.methods()
        );
        assert_eq!(
            second.methods(),
            ["_goose/unstable/config/read", "_goose/unstable/config/read"],
            "a reconnect storm: every connection here closed the one before it"
        );
    }

    /// Answering an ask over a dead socket is theatre, so `send_prompt`'s
    /// `Closed` arm drops the queue instead. What it must NOT do is decide the
    /// round was lost: it cannot tell a dropped tailnet from a press of
    /// Disconnect, and the pump's arm — which can — is the only place that
    /// decides. An entry marked here would narrate a loss to a user who
    /// pressed the button themselves.
    #[test]
    fn abandoning_a_dead_sessions_asks_leaves_the_verdict_to_the_pump() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                ask(2, "s2", json!({"toolCallId": "t2", "title": "write"})),
            ],
        );
        app.run(|ctx| abandon_pending_permissions(ctx, "s1"));

        let queued: Vec<String> = app.run(|ctx| {
            ctx.goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect()
        });
        assert_eq!(queued, ["t2"], "another session's ask was dropped with it");
        assert!(
            app.journal()
                .iter()
                .all(crate::ask_journal::AskRecord::is_open),
            "the abandon path decided a round was lost, which is not its call"
        );
    }

    /// Answering is keyed on the JSON-RPC id — one reply can settle several
    /// queued asks — while the journal is keyed on the tool call, because the
    /// id belongs to a socket that is gone by the time any of this matters.
    /// Resolving the wrong one leaves a card reporting an ask that was
    /// answered.
    #[test]
    fn answering_an_ask_clears_it_from_the_queue_and_the_journal() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                ask(1, "s1", json!({"toolCallId": "t2", "title": "shell again"})),
                ask(2, "s1", json!({"toolCallId": "t3", "title": "write"})),
            ],
        );
        app.run(|ctx| {
            answer_permission(
                ctx,
                &LivePermission::capture(ctx, &json!(1)),
                Some("allow_once".to_owned()),
            );
        });
        app.settle();

        let queued: Vec<String> = app.run(|ctx| {
            ctx.goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect()
        });
        assert_eq!(queued, ["t3"]);
        let left: Vec<String> = app.journal().into_iter().map(|r| r.tool_call_id).collect();
        assert_eq!(left, ["t3"], "an answered ask is still reported as pending");
    }

    /// Dismissal has to stick. The entry is kept rather than deleted so a
    /// second sighting of the same ask cannot undo it, but it stops being a
    /// loss the moment the reader has read it.
    #[test]
    fn a_dismissed_loss_stops_being_reported() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                AcpEvent::Disconnected {
                    reason: "socket closed".to_owned(),
                    cause: DisconnectCause::Transport,
                },
            ],
        );
        assert_eq!(
            crate::ask_journal::loss_count(&app.journal(), "s1"),
            1,
            "the loss was never reported in the first place"
        );

        app.run(|ctx| dismiss_lost_ask(ctx, &ctx.journal_key("s1", "t1".into())));
        assert_eq!(
            crate::ask_journal::loss_count(&app.journal(), "s1"),
            0,
            "a dismissed card came straight back"
        );
        assert_eq!(
            app.journal().len(),
            1,
            "the entry was deleted, so the next sighting of this ask would \
             undo the dismissal"
        );
    }

    // ---------------------------------------- opening, sending, and offline

    /// Walking into a different conversation. The draft, the attachment tray
    /// and the transcript all belong to the chat that was open, and carrying
    /// any of them across is how a photo picked for one chat ends up in
    /// another chat's next message.
    #[test]
    fn opening_a_different_chat_leaves_the_last_ones_draft_and_tray_behind() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState {
                session_id: Some("s1".to_owned()),
                title: "Deploy".to_owned(),
                items: vec![ChatItem::User {
                    text: "look".to_owned(),
                    attachments: vec![crate::attach::Attachment {
                        name: "roof.jpg".to_owned(),
                        ..crate::attach::Attachment::default()
                    }],
                }],
                ..ChatState::default()
            });
            ctx.chat_draft.clone().set("half typed".to_owned());
            ctx.attachments
                .clone()
                .set(vec![crate::attach::PendingAttachment {
                    record: crate::attach::Attachment::default(),
                    data: "QUJD".to_owned(),
                    text: None,
                }]);
            ctx.running_sessions
                .clone()
                .set(std::iter::once("s2".to_owned()).collect());
            ctx.usage.clone().set(Some((10, 100)));

            open_session(ctx, session("s2", None));

            let chat = ctx.chat.peek();
            assert!(matches!(*ctx.screen.peek(), Screen::Chat));
            assert_eq!(chat.session_id.as_deref(), Some("s2"));
            assert_eq!(
                chat.title, "s2",
                "a session goose never named is shown by its id, not blank"
            );
            assert_eq!(chat.cwd, "/", "a session with no cwd still has one");
            assert!(
                chat.items.is_empty(),
                "the last chat's transcript is still on screen"
            );
            assert!(
                chat.loading(),
                "the replay is under way and nothing says so"
            );
            assert!(chat.running, "a session with a turn in flight opened idle");
            assert!(
                chat.attach_replay.is_empty(),
                "another conversation's photos are waiting to be adopted here"
            );
            assert_eq!(
                *ctx.chat_draft.peek(),
                "",
                "half a message followed the reader out"
            );
            assert!(ctx.attachments.peek().is_empty(), "the tray followed too");
            assert_eq!(
                *ctx.usage.peek(),
                None,
                "the old chat's context meter is still up"
            );
        });
    }

    /// Backing out of a chat and going straight back in used to replay it from
    /// scratch; since #309 it does not replay at all. So the transcript keeps
    /// itself rather than being wiped and rebuilt — photos, scroll position and
    /// all — and so does what was being typed, because the conversation never
    /// changed.
    #[test]
    fn reopening_the_same_chat_keeps_what_was_typed_and_what_was_sent() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState {
                session_id: Some("s3".to_owned()),
                title: "Roof".to_owned(),
                cwd: "/srv/app".to_owned(),
                items: vec![ChatItem::User {
                    text: "look".to_owned(),
                    attachments: vec![crate::attach::Attachment {
                        name: "roof.jpg".to_owned(),
                        mime: "image/jpeg".to_owned(),
                        size: 3,
                        thumb: "THUMB".to_owned(),
                    }],
                }],
                ..ChatState::default()
            });
            ctx.chat_draft.clone().set("keep me".to_owned());
            // The gesture this is about is performed from a list, and on the
            // phone that list is a screen of its own.
            ctx.screen.clone().set(Screen::Sessions);

            let info: SessionInfo = serde_json::from_value(
                json!({"sessionId": "s3", "title": "Roof", "cwd": "/srv/app"}),
            )
            .unwrap();
            open_session(ctx, info);

            let chat = ctx.chat.peek();
            assert!(
                matches!(*ctx.screen.peek(), Screen::Chat),
                "the row that was clicked did not open the chat it names"
            );
            assert_eq!(
                transcript(&chat.items),
                ["user:look:[roof.jpg]"],
                "the conversation on screen was thrown away and asked for again"
            );
            assert!(
                !chat.loading(),
                "the spinner went up over a transcript that never left, and the \
                 composer is disabled while it is"
            );
            assert_eq!(chat.title, "Roof");
            assert_eq!(chat.cwd, "/srv/app");
            assert_eq!(
                *ctx.chat_draft.peek(),
                "keep me",
                "leaving a chat and coming back ate what was being written"
            );
        });
    }

    /// …AND THE SKIP REACHES THE SOCKET, which is the whole point of it: the
    /// saving is a round trip, not a signal write.
    ///
    /// The replay is folded in by hand between the two opens because the mock
    /// server answers `session/load` without pushing any history — and goose
    /// replays as live-shaped `session/update` notifications, so a hand-folded
    /// chunk is the same thing arriving the same way.
    #[test]
    fn reopening_the_open_chat_asks_the_server_for_nothing() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        let info = session("chat_7", Some("Roof"));

        app.run(|ctx| open_session(ctx, info.clone()));
        app.settle_until(Duration::from_secs(5), |ctx| !ctx.chat.peek().loading());
        pump_events(
            &app,
            vec![notify(
                "chat_7",
                json!({"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": "the roof is fine"}}),
            )],
        );
        assert_eq!(
            server.methods(),
            ["session/load"],
            "the first open is the one that has to pay"
        );

        app.run(|ctx| open_session(ctx, info.clone()));
        app.settle();
        assert_eq!(
            server.methods(),
            ["session/load"],
            "a re-click went back over the tailnet for a transcript that was \
             already on screen: {:?}",
            server.methods()
        );
        assert_eq!(
            app.items(),
            ["assistant:-:the roof is fine"],
            "the transcript was cleared even though nothing was fetched to \
             replace it"
        );
    }

    /// A chat with nothing in it yet is asked for again, and that clause of the
    /// guard is the difference between a retry and a dead row.
    ///
    /// Opening a chat while disconnected leaves the id in place, the items
    /// empty and a toast telling the reader to go and connect. If the guard
    /// were "the same id" they would come back, click the same row, and watch
    /// it do nothing for ever.
    #[test]
    fn a_chat_whose_replay_never_landed_is_asked_for_again() {
        let mut app = App::mount();
        app.run(|ctx| open_session(ctx, session("s2", Some("Nightly standup"))));
        app.drain();
        assert_eq!(
            app.toast().as_deref(),
            Some("Not connected — reconnect in Settings"),
            "the offline open is the setup for this test and it did not happen"
        );
        app.run(|ctx| {
            assert!(!ctx.chat.peek().loading(), "the spinner is still up");
            open_session(ctx, session("s2", Some("Nightly standup")));
            assert!(
                ctx.chat.peek().loading(),
                "the second try was refused, so the only way back into an empty \
                 chat is to open a different one first"
            );
        });
    }

    /// And a replay that is still running restarts rather than being skipped —
    /// with the photos' names carried across the wipe it does, because that
    /// path still ends in a replay that cannot name them.
    #[test]
    fn reopening_a_chat_mid_replay_restarts_it_and_keeps_the_photos() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState {
                session_id: Some("s3".to_owned()),
                replay: Some(ReplayStatus::Loading),
                items: vec![ChatItem::User {
                    text: "look".to_owned(),
                    attachments: vec![crate::attach::Attachment {
                        name: "roof.jpg".to_owned(),
                        mime: "image/jpeg".to_owned(),
                        size: 3,
                        thumb: "THUMB".to_owned(),
                    }],
                }],
                ..ChatState::default()
            });
            ctx.chat_draft.clone().set("keep me".to_owned());

            open_session(ctx, session("s3", Some("Roof")));

            let chat = ctx.chat.peek();
            assert!(chat.items.is_empty(), "the restarted replay will double up");
            assert!(chat.loading());
            let carried: Vec<&str> = chat.attach_replay.iter().map(|a| a.name.as_str()).collect();
            assert_eq!(
                carried,
                ["roof.jpg"],
                "the replay has nothing to give the photo its name back with"
            );
            assert_eq!(
                *ctx.chat_draft.peek(),
                "keep me",
                "the conversation did not change, so the draft should not have"
            );
        });
    }

    /// Opening a chat with no connection has to end the spinner and say why.
    /// The load runs on a task of its own, so the arm that answers this is
    /// reached only after the scheduler gets a turn — which is exactly the
    /// half of the function a test that never drains would miss.
    #[test]
    fn opening_a_chat_offline_stops_the_spinner_and_says_so() {
        let mut app = App::mount();
        app.run(|ctx| open_session(ctx, session("s2", Some("Nightly standup"))));
        assert!(app.run(|ctx| ctx.chat.peek().loading()));
        assert_eq!(app.toast(), None, "nothing has been tried yet");

        app.drain();
        assert_eq!(
            app.toast().as_deref(),
            Some("Not connected — reconnect in Settings")
        );
        assert!(
            !app.run(|ctx| ctx.chat.peek().loading()),
            "the chat is stuck showing a replay that will never arrive"
        );
    }

    /// The working directory is a path on the *server*, and goose refuses a
    /// relative one. Catching it here is the difference between a sentence
    /// naming the Settings field and an RPC error nobody can act on.
    #[test]
    fn a_new_chat_needs_an_absolute_working_directory_before_anything_is_sent() {
        let mut app = App::mount();
        for bad in ["", "   ", "work/goose", "~/work"] {
            app.run(|ctx| {
                ctx.toast.clone().set(None);
                ctx.settings.clone().set(Settings {
                    working_dir: bad.to_owned(),
                    ..Settings::default()
                });
                start_chat(ctx);
            });
            let toast = app.toast();
            assert_eq!(
                toast.as_deref(),
                Some("Set an absolute working directory (a path on the server) in Settings first"),
                "`{bad}` was accepted as a working directory"
            );
            assert!(
                matches!(app.run(|ctx| *ctx.screen.peek()), Screen::Settings),
                "a refused new chat navigated anyway"
            );
        }

        // An absolute one gets as far as the transport, and stops there.
        app.run(|ctx| {
            ctx.toast.clone().set(None);
            ctx.settings.clone().set(Settings {
                working_dir: "  /srv/work  ".to_owned(),
                ..Settings::default()
            });
            start_chat_with_metadata(ctx, String::new(), json!({"recipeId": "standup"}));
        });
        assert_eq!(app.toast(), None, "the request has not been made yet");
        app.drain();
        assert_eq!(
            app.toast().as_deref(),
            Some("Not connected — reconnect in Settings")
        );
    }

    /// A send that could not be handed to the transport must report false and
    /// leave the composer alone — the caller clears the draft and the tray on
    /// a `true`, so a wrong answer here is a message and its photos deleted
    /// without ever being sent.
    #[test]
    fn a_send_that_cannot_reach_the_transport_keeps_the_message() {
        let app = App::mount();
        app.run(|ctx| {
            // No chat open at all: nothing to send into, and nothing to say
            // about it either.
            assert!(!send_prompt(ctx, "hello".to_owned(), &[]));
            assert_eq!(*ctx.toast.peek(), None);
            assert!(ctx.chat.peek().items.is_empty());
        });

        app.open_chat("s1", "Deploy");
        app.run(|ctx| {
            assert!(!send_prompt(ctx, "hello".to_owned(), &[]));
            assert_eq!(
                ctx.toast.peek().as_deref(),
                Some("Not connected — reconnect in Settings")
            );
            assert!(
                ctx.chat.peek().items.is_empty(),
                "the message was drawn into the transcript as though it had been sent"
            );
            assert!(
                !ctx.chat.peek().running,
                "a turn that never started is spinning"
            );
        });
    }

    /// Stop answers the open asks "cancelled" first, over a live socket. With
    /// no socket there is nothing to answer into, so it does nothing — and
    /// doing nothing has to include not quietly emptying the queue, or an ask
    /// still blocking the agent would vanish off the screen.
    #[test]
    fn stopping_a_turn_with_no_socket_does_not_swallow_the_open_asks() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"}))],
        );
        app.run(|ctx| {
            stop_turn(ctx);
            assert_eq!(
                ctx.goose_pending_permissions.peek().len(),
                1,
                "the ask was dropped unanswered"
            );
        });

        // And with no chat open there is not even a session to cancel.
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState::default());
            stop_turn(ctx);
            assert_eq!(ctx.goose_pending_permissions.peek().len(), 1);
        });
    }

    /// Every route out of this module that needs the transport has to fail
    /// closed: no spinner left up, no row rewritten, no picker changed, and
    /// above all no transcript emptied for a replay that is never coming.
    #[test]
    fn nothing_pretends_to_have_reached_a_server_that_is_not_there() {
        let app = App::mount();
        app.run(|ctx| {
            ctx.sessions
                .clone()
                .set(vec![session("s1", Some("old name"))]);
            ctx.chat.clone().set(ChatState {
                session_id: Some("s1".to_owned()),
                title: "old name".to_owned(),
                items: vec![ChatItem::Assistant {
                    message_id: None,
                    text: "yesterday's answer".to_owned(),
                }],
                ..ChatState::default()
            });
            ctx.config_options
                .clone()
                .set(serde_json::from_value(json!([{"id": "mode", "name": "Mode"}])).unwrap());

            // A list refresh with no client must not arm the spinner it will
            // never take back down.
            refresh_sessions(ctx, false).now_or_never().unwrap();
            assert!(
                !*ctx.sessions_loading.peek(),
                "an offline refresh left a spinner up"
            );
            assert_eq!(*ctx.sessions_epoch.peek(), 0, "it claimed the list anyway");

            // A rename that never reached the server must not rewrite the row.
            rename_session(ctx, "s1", "  ").now_or_never().unwrap();
            rename_session(ctx, "s1", "new name")
                .now_or_never()
                .unwrap();
            assert_eq!(
                ctx.sessions.peek()[0].title.as_deref(),
                Some("old name"),
                "the row shows a name the server never agreed to"
            );
            assert_eq!(ctx.chat.peek().title, "old name");

            // A reload must not clear the transcript it cannot replace.
            reload_chat(ctx, "s1".to_owned(), "/srv".to_owned())
                .now_or_never()
                .unwrap();
            assert_eq!(
                transcript(&ctx.chat.peek().items),
                ["assistant:-:yesterday's answer"],
                "an offline reload blanked the chat and left it blank"
            );
            assert!(!ctx.chat.peek().loading());

            // And a tap on the mode chip must not redraw it as though it took.
            set_config_option(ctx, "mode", "chat");
            assert_eq!(ctx.config_options.peek()[0].config_id, "mode");
            assert_eq!(ctx.config_options.peek().len(), 1);
        });
    }

    /// Typing in the search box retires the page after this one the instant
    /// the query changes: goose ties a cursor to the filters it was minted
    /// under and rejects a mismatched pair outright, so a "Load more" left
    /// armed across a new search is an `invalid_params` waiting to happen.
    /// A search that is not actually different must leave it alone, or every
    /// space bar throws away the list you are reading.
    #[test]
    fn changing_the_search_retires_the_page_that_belonged_to_the_last_one() {
        let app = App::mount();
        app.run(|ctx| {
            let armed = SessionQuery::new(&SessionKind::ALL, Some("deploy"))
                .next_page(&page(&["chat_1"], Some("cursor-of-deploy")));
            assert!(armed.is_some(), "the fixture never armed the button");

            ctx.sessions_query.clone().set("deploy".to_owned());
            ctx.sessions_next.clone().set(armed.clone());

            search_sessions(ctx, "  deploy ".to_owned())
                .now_or_never()
                .unwrap();
            assert_eq!(
                *ctx.sessions_next.peek(),
                armed,
                "a trailing space threw away the page the reader was about to ask for"
            );

            search_sessions(ctx, "rollback".to_owned())
                .now_or_never()
                .unwrap();
            assert_eq!(*ctx.sessions_query.peek(), "rollback");
            assert_eq!(
                *ctx.sessions_next.peek(),
                None,
                "\"Load more\" is still armed with the previous search's cursor"
            );
        });
    }

    // ------------------------------------------------ a goose on a loopback port
    //
    // Everything above this line runs with no socket, and that is only half of
    // this file. The other half — the successful arm of `establish`, the
    // reconnect loop, and the body of every request — is reachable only with a
    // live `AcpClient`, which has no constructor that is not `connect`. So the
    // tests below put a server in front of it: a plain-`ws://` JSON-RPC
    // listener on a loopback port that logs every frame it is sent and answers
    // from a script. `ws_url` only reaches for TLS on an `https://` base, so
    // `http://` here means no certificate and no pin.
    //
    // The technique is `src/scheduler.rs`'s. What is different is that these
    // tests mount the REAL provider through `App`, so the pump reading the
    // socket is the app's own and the ask journal is a real file.

    /// The reply to one request: how long the server sits on it, then a
    /// JSON-RPC `result` or `error`.
    ///
    /// The delay is not decoration. Two of the rules in this file are about
    /// *ordering* — a page that answers after a newer search has claimed the
    /// list must write nowhere, and must not take that newer fetch's spinner
    /// down on its way past — and neither can be provoked on a server that
    /// answers in the order it was asked.
    type Reply = (Duration, Result<Value, Value>);

    /// What a server answers, per method. A plain `fn` and never a closure, so
    /// a test's whole script is one readable `match`.
    type Script = fn(&str, &Value) -> Reply;

    fn ok(result: Value) -> Reply {
        (Duration::ZERO, Ok(result))
    }

    fn rpc_error(code: i64, message: &str) -> Reply {
        (
            Duration::ZERO,
            Err(json!({ "code": code, "message": message })),
        )
    }

    /// Not a reply at all: the server hangs up instead of answering. The only
    /// way to reach [`AcpError::Closed`], which `send_prompt` treats
    /// differently from every other failure.
    fn hang_up() -> Reply {
        (Duration::ZERO, Err(Value::Null))
    }

    /// One `configOptions` entry in goose's own spelling — `id`, not
    /// `configId` — so a test cannot assert against a shape no server sends.
    fn wire_option(id: &str, current: &str) -> Value {
        json!({"id": id, "name": id, "type": "select", "currentValue": current,
               "options": [{"value": current, "name": current}]})
    }

    /// A goose that answers everything.
    ///
    /// The stop reason it ends a turn with is whatever the message said, so
    /// one script can drive every arm of `send_prompt`'s post-turn match.
    fn happy(method: &str, params: &Value) -> Reply {
        match method {
            "initialize" => ok(json!({
                "protocolVersion": 1,
                "agentInfo": {"name": "goose", "version": "1.46.0"},
            })),
            "session/list" => ok(json!({"sessions": [{"sessionId": "chat_1"}]})),
            "session/load" => ok(json!({"configOptions": [wire_option("model", "sonnet")]})),
            "session/new" => ok(json!({
                "sessionId": "s_new",
                "configOptions": [wire_option("mode", "auto")],
            })),
            "session/prompt" => ok(json!({"stopReason": prompt_text(params)})),
            "session/set_config_option" => {
                ok(json!({"configOptions": [wire_option("mode", "chat")]}))
            }
            _ => ok(json!({})),
        }
    }

    /// The first text block of a `session/prompt`, which the scripts read as
    /// the test's instruction to the server.
    fn prompt_text(params: &Value) -> String {
        params
            .pointer("/prompt/0/text")
            .and_then(Value::as_str)
            .unwrap_or("end_turn")
            .to_owned()
    }

    struct Server {
        base_url: String,
        /// Every frame the app sent, in order: requests, notifications, and the
        /// answers it gave to the agent's own asks.
        frames: Arc<Mutex<Vec<Value>>>,
    }

    impl Server {
        fn log(&self) -> Vec<Value> {
            self.frames
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        /// What the app sent, in order, one word each: the method it called, or
        /// `answer` for a reply to one of the agent's own requests. The
        /// handshake is left out — it is the harness's, not the screen's.
        fn traffic(&self) -> Vec<String> {
            self.log()
                .iter()
                .map(|frame| {
                    frame
                        .get("method")
                        .and_then(Value::as_str)
                        .unwrap_or("answer")
                        .to_owned()
                })
                .filter(|word| word != "initialize")
                .collect()
        }

        fn methods(&self) -> Vec<String> {
            self.traffic()
                .into_iter()
                .filter(|w| w != "answer")
                .collect()
        }

        fn count(&self, method: &str) -> usize {
            self.methods().iter().filter(|m| *m == method).count()
        }

        /// The params of the `n`th call to `method`.
        fn params(&self, method: &str, n: usize) -> Value {
            self.log()
                .iter()
                .filter(|frame| frame.get("method").and_then(Value::as_str) == Some(method))
                .nth(n)
                .and_then(|frame| frame.get("params").cloned())
                .expect("the call the assertion is about was never made")
        }

        /// The outcome of every permission reply the app sent, in order.
        fn answers(&self) -> Vec<Value> {
            self.log()
                .iter()
                .filter(|frame| frame.get("method").is_none())
                .filter_map(|frame| frame.get("result").cloned())
                .collect()
        }
    }

    /// Stand a goose up on a loopback port, answering from `script`.
    fn serve(script: Script) -> Server {
        serve_with(move |method, params| std::future::ready(script(&method, &params)))
    }

    /// An asynchronous script can hold a logged request while the socket keeps reading.
    fn serve_with<F, Fut>(script: F) -> Server
    where
        F: Fn(String, Value) -> Fut + Clone + Send + 'static,
        Fut: std::future::Future<Output = Reply> + Send + 'static,
    {
        let listener = tokio_rt()
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a loopback port for the mock server");
        let port = listener
            .local_addr()
            .expect("the listener has an address")
            .port();
        let frames: Arc<Mutex<Vec<Value>>> = Arc::default();
        let log = Arc::clone(&frames);
        tokio_rt().spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let log = Arc::clone(&log);
                tokio::spawn(session_loop(socket, log, script.clone()));
            }
        });
        Server {
            base_url: format!("http://127.0.0.1:{port}"),
            frames,
        }
    }

    async fn session_loop<F, Fut>(
        socket: tokio::net::TcpStream,
        log: Arc<Mutex<Vec<Value>>>,
        script: F,
    ) where
        F: Fn(String, Value) -> Fut + Clone + Send + 'static,
        Fut: std::future::Future<Output = Reply> + Send + 'static,
    {
        let Ok(ws) = tokio_tungstenite::accept_async(socket).await else {
            return;
        };
        let (mut sink, mut stream) = ws.split();
        let (out, mut outbox) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            while let Some(text) = outbox.recv().await {
                if text.is_empty() {
                    // The hang-up: a close frame and no answer, which is what
                    // reaches the client as `AcpError::Closed`.
                    let _ = sink.send(Message::Close(None)).await;
                    break;
                }
                if sink.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
        });
        while let Some(Ok(msg)) = stream.next().await {
            let Message::Text(text) = msg else { continue };
            let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
                continue;
            };
            log.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(frame.clone());
            // A frame with no method is the app ANSWERING one of the agent's
            // own asks, and one with no id is a notification. Neither is a
            // question, so neither gets a reply.
            let (Some(method), Some(id)) = (
                frame
                    .get("method")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                frame.get("id").cloned(),
            ) else {
                continue;
            };
            let params = frame.get("params").cloned().unwrap_or(Value::Null);
            let out = out.clone();
            // Answered on a task of its own, so a scripted delay holds up one
            // reply rather than the whole socket.
            let script = script.clone();
            tokio::spawn(async move {
                let (delay, body) = script(method, params).await;
                tokio::time::sleep(delay).await;
                let reply = match body {
                    Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                    Err(Value::Null) => {
                        let _ = out.send(String::new());
                        return;
                    }
                    Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
                };
                let _ = out.send(reply.to_string());
            });
        }
    }

    /// Wait for a connection's event stream to say it is over, and report who
    /// ended it.
    fn ended(events: &mut mpsc::Receiver<AcpEvent>) -> Option<DisconnectCause> {
        tokio_rt().block_on(async {
            loop {
                match tokio::time::timeout(Duration::from_secs(2), events.recv()).await {
                    Ok(Some(AcpEvent::Disconnected { cause, .. })) => return Some(cause),
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => return None,
                }
            }
        })
    }

    /// A loopback address with nothing listening on it: bound to learn a free
    /// port and then let go. A connection to it is refused at once, which is
    /// what a tailnet that is not up yet does — and is not the 20-second
    /// connect timeout a blackholed address would cost.
    fn dead_port() -> String {
        let listener = tokio_rt()
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a loopback port to let go of again");
        let port = listener
            .local_addr()
            .expect("the listener has an address")
            .port();
        drop(listener);
        format!("http://127.0.0.1:{port}")
    }

    /// A photo in the composer, picked and read and not yet sent.
    fn pending(name: &str) -> crate::attach::PendingAttachment {
        crate::attach::PendingAttachment {
            record: crate::attach::Attachment {
                name: name.to_owned(),
                mime: "image/jpeg".to_owned(),
                size: 3,
                thumb: "THUMB".to_owned(),
            },
            data: "QUJD".to_owned(),
            text: None,
        }
    }

    // ------------------------------------------------------- the connection

    /// The successful half of Connect, which the Settings button and every
    /// reconnect run through. The agent's name is what the connection badge
    /// shows — the only thing on screen that says which server this is — and
    /// `want_connected` is what arms the reconnect loop, so a connection that
    /// came up without setting it would never come back from a tailnet blink.
    #[test]
    fn connecting_names_the_agent_and_arms_the_reconnect_loop() {
        let mut app = App::mount();
        let server = serve(happy);
        assert!(
            app.dial(&server),
            "the handshake failed against a server that answered it"
        );
        app.run(|ctx| {
            match &*ctx.conn.peek() {
                ConnState::Connected { agent } => assert_eq!(
                    agent, "goose 1.46.0",
                    "the badge names the agent and the version it reported"
                ),
                _ => panic!("a handshake that succeeded did not leave the app connected"),
            }
            assert!(
                ctx.client.peek().is_some(),
                "connected with nothing to make a request over"
            );
            assert!(
                *ctx.want_connected.peek(),
                "a connection that came up did not arm the reconnect loop"
            );
        });
        // ONE QUESTION, AND IT IS NOT ABOUT A SESSION. This assertion read
        // `is_empty()` until connecting started asking what model a chat begun
        // right now would run on ([`learn_default_model`], #280) — and it is
        // settled for rather than raced, because the ask is spawned beside the
        // pump and would otherwise be caught or missed by timing. This
        // `happy` has no value for `GOOSE_MODEL`, so the walk stops at the
        // first read and never reaches the 134 KB catalogue.
        app.settle_until(Duration::from_millis(500), |_| false);
        assert_eq!(
            server.methods(),
            ["_goose/unstable/config/read"],
            "connecting asked the server for something else"
        );
    }

    /// A connection that comes up forgets what the last one was told (#317).
    ///
    /// All four are checked because all four are the fix: two of them
    /// (`recipes`, `extensions`) re-fetch on every arrival anyway and would
    /// have hidden this, and the two that do not (`skills`, `scheduler`) are
    /// exactly the ones whose `ensure_loaded` guard is `items.is_empty()`. The
    /// whole `RemoteList` is checked and not just `items`, because `unsupported`
    /// and `inline_error` are statements about a server too — a goose that lacks the
    /// scheduler must not make the next one look as though it lacks it as well.
    #[test]
    fn a_new_connection_forgets_the_last_servers_lists() {
        let app = App::mount();
        let server = serve(happy);
        // The shapes the mock server sends, parsed rather than constructed so
        // a test cannot seed a row no goose could answer with.
        let skill: goose_acp_client::SourceEntry = serde_json::from_value(json!({
            "type": "skill", "name": "deploy", "description": "", "content": "",
            "path": "/skills/deploy", "global": true,
        }))
        .unwrap();
        let extension: goose_acp_client::GooseExtensionEntry = serde_json::from_value(json!({
            "extension": {"type": "builtin", "name": "developer"}, "enabled": true,
        }))
        .unwrap();
        app.run(|ctx| {
            let mut skills = ctx.skills.list;
            skills.write().settle(vec![skill.clone()]);
            let mut scheduler = ctx.scheduler.list;
            scheduler.write().status = ListStatus::Unsupported;
            let mut recipes = ctx.recipes.list;
            recipes.write().inline_error = Some("the last goose fell over".to_owned());
            let mut extensions = ctx.extensions.list;
            extensions.write().settle(vec![extension.clone()]);
        });

        assert!(app.dial(&server), "the mock server refused the handshake");

        app.run(|ctx| {
            assert!(
                ctx.skills.list.peek().items.is_empty(),
                "the new goose's Skills screen is showing the old goose's skills"
            );
            assert!(
                !ctx.scheduler.list.peek().unsupported(),
                "a goose without the scheduler taught the app to stop offering \
                 it against every goose after it"
            );
            assert!(
                ctx.recipes.list.peek().inline_error.is_none(),
                "the last server's failure is on screen under this one's list"
            );
            assert!(
                ctx.extensions.list.peek().items.is_empty(),
                "the new goose's Extensions screen is showing the old goose's"
            );
        });
    }

    /// …AND THAT IS WHAT MAKES `ensure_loaded` ASK AGAIN, which is the whole
    /// point of emptying them: the guard it reads is `items.is_empty()`.
    ///
    /// Two servers rather than one, because the bug this closes is not "a list
    /// went stale" — a list is allowed to be as old as its connection — it is
    /// that a list outlived the goose it came from. Skills is the one checked
    /// because it is the half of the Chat home's one grid that was never
    /// refreshed by anything.
    ///
    /// THE SERVER HAS TO ANSWER WITH A SKILL, and this test was vacuous until
    /// it did. `happy` replies `{}` to `sources/list`, which does not parse as
    /// a `ListSourcesResponse` — so `RemoteList::fail` leaves `items` EMPTY, and
    /// `ensure_loaded`'s guard would have re-fetched against the second server
    /// whether or not anything had been forgotten. A test that passes without
    /// the change it is for is worse than no test.
    #[test]
    fn and_so_the_once_per_connection_lists_are_fetched_from_the_new_server() {
        fn with_a_skill(method: &str, params: &Value) -> Reply {
            if method == "_goose/unstable/sources/list" {
                return ok(json!({"sources": [{
                    "type": "skill", "name": "deploy", "description": "",
                    "content": "", "path": "/skills/deploy", "global": true,
                }]}));
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let first = serve(with_a_skill);
        let second = serve(with_a_skill);

        assert!(app.dial(&first), "the first goose refused the handshake");
        app.run(crate::skills::ensure_loaded);
        app.settle();
        assert_eq!(
            first.count("_goose/unstable/sources/list"),
            2,
            "the first fetch is two calls — filesystem skills and built-ins"
        );
        app.run(|ctx| {
            assert!(
                !ctx.skills.list.peek().items.is_empty(),
                "the setup did not land a skill, so the guard under test is \
                 satisfied for the wrong reason"
            );
        });

        assert!(app.dial(&second), "the second goose refused the handshake");
        app.run(crate::skills::ensure_loaded);
        app.settle();
        assert_eq!(
            second.count("_goose/unstable/sources/list"),
            2,
            "connecting to another goose left `ensure_loaded` believing it had \
             already loaded, so this server was never asked: {:?}",
            second.methods()
        );
    }

    /// The other half of the same line. goose's `agentInfo` may carry no
    /// version, and joining on it unconditionally would put a trailing space
    /// in the badge.
    #[test]
    fn an_agent_that_reports_no_version_is_named_by_itself() {
        fn versionless(method: &str, params: &Value) -> Reply {
            if method == "initialize" {
                return ok(json!({"protocolVersion": 1, "agentInfo": {"name": "goose"}}));
            }
            happy(method, params)
        }
        let app = App::mount();
        let server = serve(versionless);
        assert!(app.dial(&server));
        app.run(|ctx| match &*ctx.conn.peek() {
            ConnState::Connected { agent } => assert_eq!(agent, "goose"),
            _ => panic!("a handshake that succeeded did not leave the app connected"),
        });
    }

    /// Pressing Connect over a live connection has to hang the old socket up
    /// before opening another. Left running, that connection goes on answering
    /// the agent's asks from a screen nobody is looking at — and holds a
    /// session open on the server for as long as the app lives.
    #[test]
    fn connecting_over_a_live_connection_hangs_the_old_socket_up() {
        let app = App::mount();
        let old = serve(happy);
        let mut old_events = app.attach(&old);
        // A second handle on that connection, held here so that *replacing*
        // `ctx.client` cannot be what ends it. Only `close` can.
        let held = app
            .run(|ctx| ctx.client.peek().clone())
            .expect("the client the harness just attached");

        let fresh = serve(happy);
        assert!(app.dial(&fresh));
        assert!(
            matches!(ended(&mut old_events), Some(DisconnectCause::Local)),
            "the previous connection is still up after Connect opened another"
        );
        drop(held);
    }

    /// Disconnect has to reach the socket and not just the flag. The other
    /// half of it — that the app stops wanting to be connected — is checked
    /// above; this is the half that lets go of the connection.
    #[test]
    fn disconnecting_hangs_the_socket_up() {
        let app = App::mount();
        let server = serve(happy);
        let mut events = app.attach(&server);
        let held = app
            .run(|ctx| ctx.client.peek().clone())
            .expect("the client the harness just attached");
        app.run(disconnect);
        assert!(
            matches!(ended(&mut events), Some(DisconnectCause::Local)),
            "Disconnect left the socket open"
        );
        drop(held);
    }

    /// The whole recovery path, end to end: the tailnet drops mid-chat, the
    /// pump records it and arms a retry, the retry dials back out, and the open
    /// chat is replayed.
    ///
    /// `session/load` is the ONE channel through which goose could ever
    /// re-raise an ask it still holds, so a reconnect that skipped it would
    /// close the only door a parked round can come back through.
    #[test]
    fn a_dropped_tailnet_dials_back_out_and_replays_the_open_chat() {
        let mut app = App::mount();
        let server = serve(happy);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: server.base_url.clone(),
                ..Settings::default()
            });
            ctx.want_connected.clone().set(true);
            ctx.chat.clone().set(ChatState {
                session_id: Some("s1".to_owned()),
                cwd: "/srv/work".to_owned(),
                title: "Deploy".to_owned(),
                items: vec![ChatItem::Assistant {
                    message_id: None,
                    text: "before the drop".to_owned(),
                }],
                ..ChatState::default()
            });
        });
        pump_events(
            &app,
            vec![AcpEvent::Disconnected {
                reason: "socket closed".to_owned(),
                cause: DisconnectCause::Transport,
            }],
        );

        // The first attempt goes out with no rung of the ramp in front of it,
        // so the budget is slack for the round trips and nothing else.
        app.settle_until(Duration::from_secs(15), |ctx| {
            !ctx.config_options.peek().is_empty()
        });

        app.run(|ctx| {
            assert!(
                ctx.conn.peek().is_connected(),
                "the phone never dialled back out"
            );
            assert!(ctx.client.peek().is_some());
            let chat = ctx.chat.peek();
            assert!(
                chat.items.is_empty(),
                "the transcript survived the reconnect, so the replay lands underneath \
                 a copy of itself"
            );
            assert!(!chat.loading(), "the replay's spinner was never taken down");
            assert_eq!(
                ctx.config_options.peek()[0].config_id,
                "model",
                "the options the reload answered with were dropped, so the model \
                 picker stays empty until the agent happens to push another set"
            );
        });
        assert_eq!(
            server.params("session/load", 0),
            json!({"sessionId": "s1", "cwd": "/srv/work", "mcpServers": []}),
            "the replay went out for the wrong session or against the wrong directory"
        );
    }

    /// The reconnect loop asks both of its questions immediately before every
    /// attempt, so both are asked at the moment they matter.
    ///
    /// THIS COMMENT USED TO ARGUE FOR A DIFFERENT ORDER — sleep first, ask
    /// afterwards — on the grounds that "a loop that asked before sleeping
    /// would dial out for a user who pressed Disconnect during the ramp, and
    /// would hang a second connection off a phone that had already come back
    /// some other way". Both objections are real and both are still answered,
    /// because they are about where the guards sit RELATIVE TO THE ATTEMPT and
    /// not about the sleep: an attempt that is preceded by its guards cannot
    /// dial out for either of those readers whether it sleeps first or not.
    /// What sleeping first also bought was a two-second floor under every
    /// reconnect, which is what #319 took away.
    ///
    /// So the assertion is unchanged and the property it pins is unchanged —
    /// and it is now pinned in microseconds rather than in the four seconds
    /// this test used to spend waiting out two first rungs, because under the
    /// new order the attempt these guards refuse is the first thing the loop
    /// would otherwise do.
    #[test]
    fn a_reconnect_gives_up_when_there_is_nothing_left_to_reconnect() {
        let app = App::mount();
        let server = serve(happy);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: server.base_url.clone(),
                ..Settings::default()
            });
        });

        // The user pressed Disconnect before the loop got its first turn.
        app.drive(|ctx| async move { reconnect_loop(&ctx).await });
        app.run(|ctx| {
            assert!(
                ctx.client.peek().is_none(),
                "the phone dialled back out after the user pressed Disconnect"
            );
            assert!(matches!(*ctx.conn.peek(), ConnState::Disconnected));
        });

        // And a connection that came back another way ends the loop rather
        // than being closed and replaced by one of its own.
        app.run(|ctx| {
            ctx.want_connected.clone().set(true);
            ctx.conn.clone().set(ConnState::Connected {
                agent: "goose".to_owned(),
            });
        });
        app.drive(|ctx| async move { reconnect_loop(&ctx).await });
        app.run(|ctx| {
            assert!(
                ctx.client.peek().is_none(),
                "a second connection was opened over a live one"
            );
        });
        assert!(
            server.traffic().is_empty(),
            "the loop reached the server: {:?}",
            server.traffic()
        );
    }

    /// The loop is a *loop*. A phone coming out of a tunnel finds a tailnet
    /// that is not up yet, and the attempt that finally works is rarely the
    /// first one — a loop that gave up on a refused connection would leave the
    /// app disconnected with nothing left to bring it back but the user
    /// noticing. And a phone with no chat open has nothing to replay, so it
    /// must not ask the server to load one.
    #[test]
    fn a_reconnect_keeps_trying_until_the_server_is_there() {
        let mut app = App::mount();
        let server = serve(happy);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: dead_port(),
                ..Settings::default()
            });
            ctx.want_connected.clone().set(true);
            let ctx = *ctx;
            spawn_forever(async move { reconnect_loop(&ctx).await });
        });

        // The first attempt goes out before any rung of the ramp, and it is
        // refused.
        app.settle_until(Duration::from_secs(15), |ctx| {
            matches!(*ctx.conn.peek(), ConnState::Failed(_))
        });
        app.run(|ctx| {
            assert!(
                ctx.client.peek().is_none(),
                "a connection that was refused was kept anyway"
            );
        });

        // The tailnet comes up while the first rung is sleeping.
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: server.base_url.clone(),
                ..Settings::default()
            });
        });
        app.settle_until(Duration::from_secs(20), |ctx| {
            ctx.conn.peek().is_connected()
        });
        app.run(|ctx| {
            assert!(
                ctx.conn.peek().is_connected(),
                "the loop gave up after one refused connection"
            );
        });
        // NAMED RATHER THAN COUNTED, and the difference is one method: a
        // connection that comes up now asks `config/read` what a new chat
        // would run on ([`learn_default_model`]), which is a question about
        // the SERVER and not about a session. What this assertion has always
        // been about is the other kind.
        assert!(
            !server
                .methods()
                .iter()
                .any(|method| method == "session/load"),
            "a reconnect with no chat open asked the server to replay one: {:?}",
            server.methods()
        );
    }

    /// …AND THE FIRST OF THOSE ATTEMPTS COSTS NOTHING TO WAIT FOR.
    ///
    /// A budget shorter than the ramp's first rung is the assertion. Under the
    /// old order — sleep, then guards, then attempt — this connection could not
    /// have come up in under two seconds no matter how fast the server
    /// answered, and the banner would have said "Connection lost" for all of
    /// it. A loopback goose answers the handshake in single-digit milliseconds
    /// (`establish` is marked and reports about 2 ms here), so a one-second
    /// budget is three orders of magnitude of slack against the thing being
    /// measured and half a rung away from the thing being refuted.
    #[test]
    fn a_reconnect_tries_before_it_sleeps() {
        let mut app = App::mount();
        let server = serve(happy);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                server_url: server.base_url.clone(),
                ..Settings::default()
            });
            ctx.want_connected.clone().set(true);
            let ctx = *ctx;
            spawn_forever(async move { reconnect_loop(&ctx).await });
        });
        app.settle_until(Duration::from_secs(1), |ctx| ctx.conn.peek().is_connected());
        app.run(|ctx| {
            assert!(
                ctx.conn.peek().is_connected(),
                "a reconnect that would have succeeded instantly waited out a \
                 rung of the ramp first"
            );
        });
    }

    /// A `session/load` takes as long as the transcript is — the server
    /// replays the whole thing before it answers — and the reader can walk
    /// into another chat while it does. An answer that lands in a chat nobody
    /// is looking at has to write nothing at all: not the spinner, not the
    /// options, and above all not a failure about a session that is no longer
    /// on screen.
    #[test]
    fn a_replay_that_answers_after_the_reader_moved_on_writes_nothing() {
        fn dawdles(method: &str, params: &Value) -> Reply {
            if method == "session/load"
                && params.get("sessionId").and_then(Value::as_str) == Some("slow")
            {
                return (
                    Duration::from_millis(400),
                    Err(json!({"code": -32000, "message": "too late to matter"})),
                );
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(dawdles);
        let _events = app.attach(&server);

        let slow: SessionInfo =
            serde_json::from_value(json!({"sessionId": "slow", "cwd": "/srv"})).unwrap();
        app.run(|ctx| open_session(ctx, slow));
        app.settle_until(Duration::from_millis(80), |_| false);
        let quick: SessionInfo =
            serde_json::from_value(json!({"sessionId": "quick", "cwd": "/srv"})).unwrap();
        app.run(|ctx| open_session(ctx, quick));
        app.settle_until(Duration::from_millis(900), |_| false);

        assert_eq!(
            app.toast(),
            None,
            "a chat the reader had already left reported its own failure over the \
             one they are now reading"
        );
        app.run(|ctx| {
            assert_eq!(ctx.chat.peek().session_id.as_deref(), Some("quick"));
            assert!(!ctx.chat.peek().loading());
        });
        assert_eq!(server.count("session/load"), 2);

        // The same rule one function over, for the reload a reconnect runs.
        app.run(|ctx| {
            let ctx = *ctx;
            spawn_forever(async move {
                reload_chat(&ctx, "slow".to_owned(), "/srv".to_owned()).await;
            });
        });
        app.settle_until(Duration::from_millis(80), |_| false);
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState {
                session_id: Some("quick".to_owned()),
                replay: Some(ReplayStatus::Loading),
                ..ChatState::default()
            });
        });
        app.settle_until(Duration::from_millis(900), |_| false);
        assert_eq!(app.toast(), None, "the same failure, one function over");
        app.run(|ctx| {
            assert!(
                ctx.chat.peek().loading(),
                "a reload belonging to a chat the reader had left took down the \
                 spinner of the chat that replaced it"
            );
        });
    }

    /// A reload that the server refuses still empties the transcript — the
    /// replay is what refills it and there is no half measure — so the failure
    /// has to be said out loud, and what this device knows about the photos in
    /// it has to be kept for the replay that will bring them back.
    #[test]
    fn a_reload_the_server_refuses_says_so_and_keeps_the_photos_for_the_replay() {
        fn refuses(method: &str, params: &Value) -> Reply {
            if method == "session/load" {
                return rpc_error(-32602, "unknown session id");
            }
            happy(method, params)
        }
        let app = App::mount();
        let server = serve(refuses);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState {
                session_id: Some("s1".to_owned()),
                cwd: "/srv".to_owned(),
                items: vec![ChatItem::User {
                    text: "look".to_owned(),
                    attachments: vec![crate::attach::Attachment {
                        name: "roof.jpg".to_owned(),
                        mime: "image/jpeg".to_owned(),
                        size: 3,
                        thumb: "THUMB".to_owned(),
                    }],
                }],
                ..ChatState::default()
            });
        });
        app.drive(|ctx| async move { reload_chat(&ctx, "s1".to_owned(), "/srv".to_owned()).await });

        assert_eq!(
            app.toast().as_deref(),
            Some("Failed to reload session: unknown session id"),
            "a replay that never happened left the chat blank and said nothing"
        );
        app.run(|ctx| {
            let chat = ctx.chat.peek();
            assert!(
                !chat.loading(),
                "the chat is stuck showing a replay that is not coming"
            );
            let carried: Vec<&str> = chat.attach_replay.iter().map(|a| a.name.as_str()).collect();
            assert_eq!(
                carried,
                ["roof.jpg"],
                "the replay has nothing left to give the photo its name back with"
            );
        });
    }

    // -------------------------------------------------------- the chats list

    /// Paging. goose binds a cursor to the filters it was minted under, so the
    /// only cursor that may go out is the one the last page answered with —
    /// and "Load more" over a list that is already whole must ask for nothing,
    /// rather than silently re-fetching page one on top of itself.
    #[test]
    fn the_chats_list_pages_from_the_cursor_the_server_minted() {
        fn paged(method: &str, params: &Value) -> Reply {
            if method == "session/list" {
                return match params.get("cursor").and_then(Value::as_str) {
                    None => {
                        ok(json!({"sessions": [{"sessionId": "chat_1"}], "nextCursor": "cursor-1"}))
                    }
                    Some("cursor-1") => {
                        ok(json!({"sessions": [{"sessionId": "chat_2"}], "nextCursor": null}))
                    }
                    Some(_) => rpc_error(-32602, "session list cursor does not match filters"),
                };
            }
            happy(method, params)
        }
        let app = App::mount();
        let server = serve(paged);
        let _events = app.attach(&server);

        app.drive(|ctx| async move { refresh_sessions(&ctx, false).await });
        app.run(|ctx| {
            assert_eq!(ids(&ctx.sessions.peek()), ["chat_1"]);
            assert!(
                ctx.sessions_next.peek().is_some(),
                "the server offered another page and \"Load more\" is not armed"
            );
            assert!(
                !*ctx.sessions_loading.peek(),
                "the spinner outlived the page"
            );
            assert_eq!(
                *ctx.sessions_epoch.peek(),
                1,
                "the fetch never claimed the list"
            );
        });
        assert_eq!(
            server.params("session/list", 0),
            json!({"_meta": {
                "types": ["user", "scheduled", "acp"],
                "goose": {"includeLastMessageSnippet": true},
            }}),
            "page one went out with a cursor on it, or asking for the wrong kinds"
        );

        app.drive(|ctx| async move { refresh_sessions(&ctx, true).await });
        app.run(|ctx| {
            assert_eq!(
                ids(&ctx.sessions.peek()),
                ["chat_1", "chat_2"],
                "\"Load more\" replaced the list instead of adding to it"
            );
            assert_eq!(
                *ctx.sessions_next.peek(),
                None,
                "the last page still offers one after it"
            );
        });
        assert_eq!(
            server.params("session/list", 1).get("cursor"),
            Some(&json!("cursor-1")),
            "the next page was asked for without the cursor that names it"
        );

        // The list is whole, so there is nothing left to ask for.
        app.drive(|ctx| async move { refresh_sessions(&ctx, true).await });
        assert_eq!(
            server.count("session/list"),
            2,
            "\"Load more\" over a complete list re-fetched page one"
        );
    }

    /// The three ways a `session/list` ends other than well, and what each one
    /// is allowed to touch.
    #[test]
    fn a_list_that_fails_or_answers_late_leaves_the_chats_on_screen_alone() {
        /// Keyed on the search box: `boom` fails at once, `late` fails slowly,
        /// and the empty search answers slowly.
        fn contrary(method: &str, params: &Value) -> Reply {
            if method != "session/list" {
                return happy(method, params);
            }
            match params.pointer("/_meta/query").and_then(Value::as_str) {
                Some("boom") => rpc_error(-32000, "the session store is unavailable"),
                Some(_) => (
                    Duration::from_millis(120),
                    Err(json!({"code": -32000, "message": "too late to matter"})),
                ),
                None => (
                    Duration::from_millis(120),
                    Ok(json!({"sessions": [{"sessionId": "stale"}],
                              "nextCursor": "cursor-of-a-search-nobody-is-running"})),
                ),
            }
        }
        let mut app = App::mount();
        let server = serve(contrary);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.sessions
                .clone()
                .set(vec![session("chat_1", Some("Deploy"))]);
            ctx.sessions_query.clone().set("boom".to_owned());
        });

        // A failure over a list you can still read is a toast, and the rows
        // stay put underneath it. `-32601` would be too: `session/list` is base
        // ACP, so a server that cannot answer it is broken rather than one with
        // a feature switched off.
        app.drive(|ctx| async move { refresh_sessions(&ctx, false).await });
        assert_eq!(
            app.toast().as_deref(),
            Some("Failed to list sessions: the session store is unavailable")
        );
        app.run(|ctx| {
            assert_eq!(
                ids(&ctx.sessions.peek()),
                ["chat_1"],
                "a failed refresh emptied the list the reader was looking at"
            );
            assert!(!*ctx.sessions_loading.peek());
        });

        // A page that answers after a newer fetch has claimed the list writes
        // nowhere: not the rows, not the cursor, and not the spinner — that one
        // belongs to the fetch which superseded it and is still running.
        app.run(|ctx| {
            ctx.sessions_query.clone().set(String::new());
            ctx.toast.clone().set(None);
            let ctx = *ctx;
            spawn_forever(async move { refresh_sessions(&ctx, false).await });
        });
        app.settle_until(Duration::from_secs(2), |ctx| *ctx.sessions_loading.peek());
        app.run(|ctx| ctx.sessions_epoch.clone().set(99));
        app.settle_until(Duration::from_millis(500), |_| false);
        app.run(|ctx| {
            assert_eq!(
                ids(&ctx.sessions.peek()),
                ["chat_1"],
                "a superseded page landed in the list under another search's rows"
            );
            assert_eq!(
                *ctx.sessions_next.peek(),
                None,
                "and re-armed \"Load more\" with a cursor minted under filters \
                 nobody is looking at any more"
            );
            assert!(
                *ctx.sessions_loading.peek(),
                "the superseded fetch took down a spinner belonging to the fetch \
                 that replaced it"
            );
        });

        // And the same for a failure that arrives late: the fetch that
        // superseded it will report its own, and two sentences about one list
        // is one more than there is news.
        app.run(|ctx| {
            ctx.sessions_query.clone().set("late".to_owned());
            ctx.sessions_epoch.clone().set(0);
            let ctx = *ctx;
            spawn_forever(async move { refresh_sessions(&ctx, false).await });
        });
        app.settle_until(Duration::from_secs(2), |ctx| {
            *ctx.sessions_epoch.peek() == 1
        });
        app.run(|ctx| ctx.sessions_epoch.clone().set(99));
        app.settle_until(Duration::from_millis(500), |_| false);
        assert_eq!(
            app.toast(),
            None,
            "a superseded failure was reported over a list it no longer says anything about"
        );
    }

    /// A rename the server agreed to has to reach both places the name is
    /// shown — the bar over the open chat and the row in the list — because a
    /// refetch of the list would take the reader's scroll position with it. And
    /// the title goes out trimmed: the sheet leaves whatever was typed.
    #[test]
    fn a_rename_the_server_agreed_to_reaches_both_the_row_and_the_bar() {
        fn picky(method: &str, params: &Value) -> Reply {
            if method == "_goose/unstable/session/rename"
                && params.get("title").and_then(Value::as_str) == Some("no")
            {
                return rpc_error(-32000, "titles are immutable here");
            }
            happy(method, params)
        }
        let app = App::mount();
        let server = serve(picky);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.sessions.clone().set(vec![
                session("s1", Some("quick question")),
                session("s2", None),
            ]);
        });
        app.open_chat("s1", "quick question");

        app.drive(
            |ctx| async move { rename_session(&ctx, "s1", "  Tailscale cert rotation  ").await },
        );
        assert_eq!(
            server.params("_goose/unstable/session/rename", 0),
            json!({"sessionId": "s1", "title": "Tailscale cert rotation"}),
            "the title went out with the whitespace the sheet left on it"
        );
        app.run(|ctx| {
            let titles: Vec<Option<String>> = ctx
                .sessions
                .peek()
                .iter()
                .map(|s| s.title.clone())
                .collect();
            assert_eq!(
                titles,
                vec![Some("Tailscale cert rotation".to_owned()), None],
                "the rename reached the wrong row, or every row"
            );
            assert_eq!(
                ctx.chat.peek().title,
                "Tailscale cert rotation",
                "the bar over the chat being renamed still shows the old name"
            );
        });

        // A rename the server refused changes nothing on screen.
        app.drive(|ctx| async move { rename_session(&ctx, "s1", "no").await });
        assert_eq!(
            app.toast().as_deref(),
            Some("Rename failed: titles are immutable here")
        );
        app.run(|ctx| {
            assert_eq!(
                ctx.sessions.peek()[0].title.as_deref(),
                Some("Tailscale cert rotation"),
                "the row shows a name the server refused"
            );
        });
    }

    // -------------------------------------------------- opening and creating

    /// Opening a chat replays its history and takes the agent's option set off
    /// the reply, which is the only place a `session/load` carries one. A
    /// replay the server cannot do has to end the spinner and say why, or the
    /// chat sits under "Loading…" for the rest of the session.
    #[test]
    fn opening_a_chat_replays_it_and_takes_the_agents_options_off_the_reply() {
        fn picky(method: &str, params: &Value) -> Reply {
            if method == "session/load"
                && params.get("sessionId").and_then(Value::as_str) == Some("gone")
            {
                return rpc_error(-32602, "no such session");
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(picky);
        let _events = app.attach(&server);

        let info: SessionInfo = serde_json::from_value(
            json!({"sessionId": "s2", "title": "Nightly standup", "cwd": "/srv/work"}),
        )
        .unwrap();
        app.run(|ctx| open_session(ctx, info));
        app.settle_until(Duration::from_secs(5), |ctx| !ctx.chat.peek().loading());
        assert_eq!(
            server.params("session/load", 0),
            json!({"sessionId": "s2", "cwd": "/srv/work", "mcpServers": []}),
            "the replay went out against the wrong directory"
        );
        assert_eq!(app.toast(), None, "a replay that worked reported itself");
        app.run(|ctx| {
            assert_eq!(
                ctx.config_options.peek()[0].config_id,
                "model",
                "the picker is empty over a session whose load listed its models"
            );
        });

        let missing: SessionInfo =
            serde_json::from_value(json!({"sessionId": "gone", "cwd": "/srv/work"})).unwrap();
        app.run(|ctx| open_session(ctx, missing));
        app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
        assert_eq!(
            app.toast().as_deref(),
            Some("Failed to load session: no such session")
        );
        app.run(|ctx| {
            assert!(
                !ctx.chat.peek().loading(),
                "the chat is stuck on a replay that will never arrive"
            );
        });
    }

    // ------------------------------------- the model the home composer shows
    //
    // THE GAP #280 FELL THROUGH, and it was not in the rendering.
    // `home::compose_chips` has always drawn the chip correctly given the
    // data, and its own tests seed `ctx.config_options` directly to prove it.
    // What no test in the repository asked was whether the data ARRIVES —
    // against a real server it did not, and the whole chip row was a host and
    // an extension count. Everything below is about arrival, and the fixtures
    // are recorded responses rather than invented ones for the same reason.

    /// The three questions the chat home asks of `ctx.config_options` before
    /// it draws its model chip, as one answer: the label, and whether the
    /// chip is a control or a fact.
    ///
    /// A stand-in for the screen, so a test here can say "there would be a
    /// chip" without mounting it — `src/shell/desktop/home.rs` finds the
    /// `model` entry, reads `current_label`, and asks `is_adjustable` to
    /// decide between `Chip::control` and `Chip::fact`. `None` is the state
    /// this whole section exists to make rare: no chip at all.
    fn home_model_chip(ctx: &AppCtx) -> Option<(String, bool)> {
        let options = ctx.config_options.peek();
        let option = options.iter().find(|o| o.config_id == "model")?;
        Some((option.current_label()?.to_owned(), option.is_adjustable()))
    }

    /// A `session/load` reply from `goose 1.46.0`, VERBATIM — the envelope,
    /// the `_meta`, the `modes` block and all four options, `id`-keyed the way
    /// that server keys them, with only the long lists cut: 19 extension
    /// results to two and each option's choices to two of theirs (`model` had
    /// 168).
    ///
    /// The point of carrying the whole shape rather than the one array this
    /// module reads is that the failure being guarded against is a decode
    /// that stops working — a renamed key, a nested `configOptions`, an
    /// envelope that grows a wrapper — and none of those is visible in a
    /// fixture trimmed to what already parses.
    fn a_real_session_load_reply() -> Value {
        json!({
          "_meta": {
            "extensionResults": [
              {"name": "workspace-mcp", "success": true},
              {"name": "Extension Manager", "success": true}
            ]
          },
          "configOptions": [
            {"category": null, "currentValue": "together", "id": "provider", "name": "Provider",
             "options": [{"name": "Goose (Default)", "value": "goose"},
                         {"name": "Alibaba (Qwen)", "value": "alibaba"}],
             "type": "select"},
            {"category": "mode", "currentValue": "auto", "id": "mode", "name": "Mode",
             "options": [{"description": "Automatically approve tool calls",
                          "name": "auto", "value": "auto"},
                         {"description": "Ask before every tool call",
                          "name": "approve", "value": "approve"}],
             "type": "select"},
            {"category": "model", "currentValue": "deepseek-ai/DeepSeek-V4-Pro-0813",
             "id": "model", "name": "Model",
             "options": [{"name": "Hcompany/Holo3-35B-A3B", "value": "Hcompany/Holo3-35B-A3B"},
                         {"name": "MiniMaxAI/MiniMax-M1-40k", "value": "MiniMaxAI/MiniMax-M1-40k"}],
             "type": "select"},
            {"category": "thought_level", "currentValue": "off",
             "description": "Controls reasoning effort for models that support extended thinking.",
             "id": "thinking_effort", "name": "Thinking effort",
             "options": [{"name": "off", "value": "off"}],
             "type": "select"}
          ],
          "modes": {
            "availableModes": [
              {"description": "Automatically approve tool calls", "id": "auto", "name": "auto"},
              {"description": "Ask before every tool call", "id": "approve", "name": "approve"}
            ],
            "currentModeId": "auto"
          }
        })
    }

    /// THE HOLE, CLOSED: a real `session/load` reply has to leave a chip
    /// behind it.
    ///
    /// The recorded workaround for #280's cold launch was "open a conversation
    /// first, then come back", and this is the test that says the workaround
    /// still works — which nothing asserted before, because the only tests
    /// over this path used a two-field script option of their own invention.
    /// If goose renames a key, nests the array, or stops sending
    /// `currentValue`, this fails and names the screen it broke.
    #[test]
    fn a_real_session_load_reply_gives_the_home_composer_a_model() {
        fn brain(method: &str, params: &Value) -> Reply {
            if method == "session/load" {
                return ok(a_real_session_load_reply());
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(brain);
        let _events = app.attach(&server);

        assert_eq!(
            app.run(home_model_chip),
            None,
            "the home had a model before anything had said one"
        );

        let info: SessionInfo = serde_json::from_value(
            json!({"sessionId": "20260907_17", "title": "Greeting", "cwd": "/home/agent"}),
        )
        .unwrap();
        app.run(|ctx| open_session(ctx, info));
        app.settle_until(Duration::from_secs(5), |ctx| !ctx.chat.peek().loading());

        assert_eq!(
            app.run(home_model_chip),
            Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), true)),
            "a real replay left nothing for the composer to show"
        );
        // And the other three options survived the same reply, because a
        // decode that dropped them would leave the chip standing and the
        // session settings sheet empty.
        app.run(|ctx| {
            let ids: Vec<String> = ctx
                .config_options
                .peek()
                .iter()
                .map(|o| o.config_id.clone())
                .collect();
            assert_eq!(ids, ["provider", "mode", "model", "thinking_effort"]);
        });
        assert_eq!(app.toast(), None);
    }

    /// `providers/list`, cut to what a test needs and shaped as the server
    /// sends it: `providerId` beside `configured`, models keyed on `id`.
    fn a_real_provider_list() -> Value {
        json!({"entries": [
            {"providerId": "alibaba", "providerName": "Alibaba (Qwen)", "configured": false,
             "defaultModel": "qwen3.7-max", "models": [{"id": "qwen3.7-max",
                                                        "name": "Qwen3.7 Max"}]},
            {"providerId": "together", "providerName": "Together AI", "configured": true,
             "defaultModel": "Hcompany/Holo3-35B-A3B",
             "models": [{"id": "Hcompany/Holo3-35B-A3B", "name": "Hcompany/Holo3-35B-A3B"},
                        {"id": "MiniMaxAI/MiniMax-M1-40k", "name": "MiniMaxAI/MiniMax-M1-40k"}]}
        ]})
    }

    /// A goose that answers both of the session-free questions.
    fn a_configured_goose(method: &str, params: &Value) -> Reply {
        match method {
            "_goose/unstable/config/read" => match params.get("key").and_then(Value::as_str) {
                Some("GOOSE_MODEL") => ok(json!({"value": "deepseek-ai/DeepSeek-V4-Pro-0813"})),
                Some("GOOSE_PROVIDER") => ok(json!({"value": "together"})),
                _ => ok(json!({"value": null})),
            },
            "_goose/unstable/providers/list" => ok(a_real_provider_list()),
            _ => happy(method, params),
        }
    }

    /// THE FIX ITSELF: the composer knows what the next chat will run on
    /// before there is a chat, which is the whole of #280.
    ///
    /// It is a control and not a fact, because the catalogue has more than one
    /// model in it — and the value it reads is `GOOSE_MODEL` rather than the
    /// provider's own `defaultModel`, which on the measured server was a
    /// different model entirely.
    #[test]
    fn a_cold_home_learns_its_model_before_any_conversation_exists() {
        let mut app = App::mount();
        let server = serve(a_configured_goose);
        let _events = app.attach(&server);

        app.drive(|ctx| async move { learn_default_model(&ctx).await });
        app.settle_until(Duration::from_secs(5), |ctx| {
            !ctx.config_options.peek().is_empty()
        });

        assert_eq!(
            app.run(home_model_chip),
            Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), true)),
            "a connected server left the composer with nothing to press"
        );
        assert_eq!(
            server.methods(),
            [
                "_goose/unstable/config/read",
                "_goose/unstable/config/read",
                "_goose/unstable/providers/list"
            ],
            "the walk asked for something it did not need, or in the wrong order"
        );
        assert_eq!(
            server.params("_goose/unstable/config/read", 0),
            json!({"key": "GOOSE_MODEL"}),
            "the model is read first, so an unconfigured goose never pays for the catalogue"
        );
        assert_eq!(app.toast(), None);
    }

    /// The one state where there is still nothing to show, and it is now a
    /// statement about the server: a goose nobody has run `goose configure`
    /// against has no model, so there is no chip and no menu — design rule
    /// 11's control that does nothing, refused. It costs one request, not
    /// three: the catalogue is never fetched.
    #[test]
    fn a_goose_with_no_model_configured_leaves_the_composer_saying_nothing() {
        fn unconfigured(method: &str, params: &Value) -> Reply {
            if method == "_goose/unstable/config/read" {
                return ok(json!({"value": null}));
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(unconfigured);
        let _events = app.attach(&server);

        app.drive(|ctx| async move { learn_default_model(&ctx).await });
        app.settle_until(Duration::from_millis(300), |_| false);

        assert_eq!(app.run(home_model_chip), None);
        assert_eq!(server.count("_goose/unstable/providers/list"), 0);
        assert_eq!(app.toast(), None, "nobody asked, so nobody is told");
    }

    /// An older goose has neither method. `-32601` is its own signal for "this
    /// feature is absent", and the answer is the same silence: the reader gets
    /// the composer that shipped, and no toast about a catalogue they never
    /// asked for.
    #[test]
    fn a_goose_too_old_to_answer_leaves_the_composer_alone_and_stays_quiet() {
        fn older(method: &str, params: &Value) -> Reply {
            if method.starts_with("_goose/unstable/") {
                return rpc_error(-32601, "Method not found");
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(older);
        let _events = app.attach(&server);

        app.drive(|ctx| async move { learn_default_model(&ctx).await });
        app.settle_until(Duration::from_millis(300), |_| false);

        assert_eq!(app.run(home_model_chip), None);
        assert_eq!(app.toast(), None);
        assert_eq!(
            server.count("_goose/unstable/config/read"),
            1,
            "a refusal was retried rather than believed"
        );
    }

    /// A catalogue that will not come costs the reader the MENU and not the
    /// FACT. The composer says what the next chat runs on; it just cannot
    /// offer to change it, which `is_adjustable` already draws as a fact
    /// rather than as a dead control.
    #[test]
    fn a_model_without_a_catalogue_is_still_worth_saying() {
        fn half(method: &str, params: &Value) -> Reply {
            if method == "_goose/unstable/providers/list" {
                return rpc_error(-32603, "the provider index is being rebuilt");
            }
            a_configured_goose(method, params)
        }
        let mut app = App::mount();
        let server = serve(half);
        let _events = app.attach(&server);

        app.drive(|ctx| async move { learn_default_model(&ctx).await });
        app.settle_until(Duration::from_secs(5), |ctx| {
            !ctx.config_options.peek().is_empty()
        });

        assert_eq!(
            app.run(home_model_chip),
            Some(("deepseek-ai/DeepSeek-V4-Pro-0813".to_owned(), false)),
            "a failed catalogue took the model down with it"
        );
        assert_eq!(server.count("_goose/unstable/providers/list"), 1);
        assert_eq!(app.toast(), None);
    }

    /// AN OPEN CONVERSATION OUTRANKS THE DEFAULT, and the ask does not even
    /// happen. A reconnect runs the replay and this walk at the same moment;
    /// the replay answers with the options of the session the reader is
    /// looking at, which are the truth for that screen.
    #[test]
    fn the_open_conversations_options_are_not_replaced_by_the_default() {
        let mut app = App::mount();
        let server = serve(a_configured_goose);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.config_options
                .clone()
                .set(vec![
                    serde_json::from_value(wire_option("model", "sonnet")).unwrap()
                ]);
        });

        app.drive(|ctx| async move { learn_default_model(&ctx).await });
        app.settle_until(Duration::from_millis(300), |_| false);

        app.run(|ctx| {
            assert_eq!(
                ctx.config_options.peek()[0].current_value.as_deref(),
                Some("sonnet"),
                "the conversation on screen was overwritten by the server's default"
            );
        });
        assert!(
            server.methods().is_empty(),
            "the walk ran anyway: {:?}",
            server.methods()
        );
    }

    /// `_meta` is how goose is told *why* a session exists — a recipe launch is
    /// a session with `_meta.recipeId` on it — and it is the server that acts
    /// on it, so the app cannot fake it afterwards by prompting the session
    /// into character. Everything belonging to the last conversation goes with
    /// the new one opening.
    #[test]
    fn a_new_chat_carries_its_reason_to_the_server_and_opens_what_comes_back() {
        fn picky(method: &str, params: &Value) -> Reply {
            if method == "session/new"
                && params.pointer("/_meta/recipeId").and_then(Value::as_str) == Some("boom")
            {
                return rpc_error(-32000, "the working directory does not exist");
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(picky);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                working_dir: "  /srv/work  ".to_owned(),
                ..Settings::default()
            });
        });

        // The refusal first, so that "the screen stayed put" means something.
        app.run(|ctx| start_chat_with_metadata(ctx, String::new(), json!({"recipeId": "boom"})));
        app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
        assert_eq!(
            app.toast().as_deref(),
            Some("Failed to create session: the working directory does not exist")
        );
        app.run(|ctx| {
            assert!(
                matches!(*ctx.screen.peek(), Screen::Settings),
                "a chat that was never created was navigated into"
            );
            assert!(ctx.chat.peek().session_id.is_none());
        });

        app.run(|ctx| {
            ctx.usage.clone().set(Some((10, 100)));
            ctx.attachments.clone().set(vec![pending("roof.jpg")]);
            start_chat_with_metadata(ctx, String::new(), json!({"recipeId": "standup"}));
        });
        app.settle_until(Duration::from_secs(5), |ctx| {
            matches!(*ctx.screen.peek(), Screen::Chat)
        });
        assert_eq!(
            server.params("session/new", 1),
            json!({"cwd": "/srv/work", "mcpServers": [],
                   "_meta": {"client": "goose-mobile", "recipeId": "standup"}}),
            "the reason the session exists did not travel with the request that created it"
        );
        app.run(|ctx| {
            let chat = ctx.chat.peek();
            assert_eq!(chat.session_id.as_deref(), Some("s_new"));
            assert_eq!(
                chat.cwd, "/srv/work",
                "the chat runs in the untrimmed directory the box held"
            );
            assert_eq!(chat.title, "New chat");
            assert!(!chat.loading() && !chat.running);
            assert_eq!(
                ctx.config_options.peek()[0].config_id,
                "mode",
                "the options `session/new` answered with were thrown away"
            );
            assert!(
                ctx.attachments.peek().is_empty(),
                "a photo picked for the last chat is sitting in the new one's tray"
            );
            assert_eq!(
                *ctx.usage.peek(),
                None,
                "the last chat's context meter is still on screen"
            );
        });
    }

    /// THE FIRST MESSAGE GOES OUT WITH THE SESSION IT WAS TYPED FOR.
    ///
    /// The desktop home screen's composer carried the reader's sentence into
    /// the new chat and left it sitting there unsent, on a written argument
    /// that `send_prompt` cannot work without a `session_id` that "only arrives
    /// after a round trip". The round trip is made here, and by the line after
    /// `chat.set(…)` this function is holding the id — which is what this test
    /// asserts, at the only place it can be asserted: a real `session/prompt`
    /// on the wire, in order, after a real `session/new`.
    ///
    /// The transcript is checked as well as the traffic, because they are two
    /// different claims: one says the server was told, the other says the
    /// reader can see that it was.
    ///
    /// REPRODUCED: delete the `send_prompt` call in `create_session`'s `Ok` arm
    /// and the first assertion fails with `["session/new"]`.
    #[test]
    fn the_home_composers_first_message_is_sent_with_the_session() {
        fn sending(method: &str, params: &Value) -> Reply {
            if method == "session/prompt" {
                return ok(json!({"stopReason": "end_turn"}));
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(sending);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                working_dir: "/srv/work".to_owned(),
                ..Settings::default()
            });
            // The composer the press came from. `chat_draft` stands in for the
            // home screen's own local one, which no test can reach without
            // mounting a component — and it is the same TYPE playing the same
            // role, which is all this entry point knows about it.
            ctx.chat_draft
                .clone()
                .set("  rotate the tailscale cert  ".to_owned());
            start_chat_and_send_prompt(ctx, ctx.chat_draft, None);
        });
        app.settle_until(Duration::from_secs(5), |ctx| {
            matches!(*ctx.screen.peek(), Screen::Chat)
        });
        app.settle();

        assert_eq!(
            server.methods(),
            ["session/new", "session/prompt"],
            "the sentence the reader pressed send on never reached the server, \
             so it is sitting unsent in the composer of a chat they did not \
             have to type it into twice"
        );
        assert_eq!(
            prompt_text(&server.params("session/prompt", 0)),
            "rotate the tailscale cert",
            "the prompt went out untrimmed or carrying something else"
        );
        assert_eq!(
            app.items(),
            ["user:rotate the tailscale cert:[]"],
            "the server was told and the reader was not"
        );
        app.run(|ctx| {
            assert_eq!(
                *ctx.chat_draft.peek(),
                "",
                "the sentence was sent AND left in the composer, so the reader \
                 is looking at a message they have already sent with the send \
                 button lit"
            );
        });
    }

    /// AND THE MODEL THE HOME COMPOSER CHOSE IS ON THE SESSION BEFORE THE
    /// FIRST WORD IS — #194.
    ///
    /// The owner's report, against a real server: *"i can't actually change the
    /// model or anything else from this thing."* The chip named the model and
    /// could not change it, because [`set_config_option`] needs a `session_id`
    /// and the home screen's whole premise is that there is not one — so the
    /// choice has to travel as a value and be applied to the session this call
    /// makes.
    ///
    /// THE ORDER IS THE ASSERTION. A model applied after `session/prompt` is a
    /// model that did not answer the message it was chosen for, and the traffic
    /// is the only place that shows: both requests go out either way, and both
    /// succeed.
    ///
    /// REPRODUCED: move the `set_config_option` block below the `send_prompt`
    /// call and this fails on the order; drop it entirely and it fails with
    /// `["session/new", "session/prompt"]`.
    #[test]
    fn the_model_the_home_composer_chose_is_set_before_the_first_prompt() {
        fn sending(method: &str, params: &Value) -> Reply {
            if method == "session/prompt" {
                return ok(json!({"stopReason": "end_turn"}));
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(sending);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                working_dir: "/srv/work".to_owned(),
                ..Settings::default()
            });
            ctx.chat_draft.clone().set("summarise the run".to_owned());
            start_chat_and_send_prompt(ctx, ctx.chat_draft, Some("claude-opus-5".to_owned()));
        });
        app.settle_until(Duration::from_secs(5), |ctx| {
            matches!(*ctx.screen.peek(), Screen::Chat)
        });
        app.settle();

        assert_eq!(
            server.methods(),
            ["session/new", "session/set_config_option", "session/prompt"],
            "the model chosen on the home screen never reached the session, or \
             reached it after the turn it was chosen for had already run"
        );
        let sent = server.params("session/set_config_option", 0);
        assert_eq!(sent["configId"], "model");
        assert_eq!(sent["value"], "claude-opus-5");
        assert_eq!(
            sent["sessionId"], "s_new",
            "the option was set on some other session than the one just created"
        );
    }

    /// NO CHOICE, NO ROUND TRIP.
    ///
    /// Every caller that is not that chip passes `None`, and a session that
    /// starts on whatever the server starts it on must not pay for a request
    /// saying so. An empty string is the same answer: nothing offers one, and
    /// setting `model` to `""` is a value the agent would have to refuse.
    #[test]
    fn a_session_started_without_a_model_asks_the_server_for_nothing_extra() {
        fn sending(method: &str, params: &Value) -> Reply {
            if method == "session/prompt" {
                return ok(json!({"stopReason": "end_turn"}));
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(sending);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                working_dir: "/srv/work".to_owned(),
                ..Settings::default()
            });
            ctx.chat_draft.clone().set("summarise the run".to_owned());
            start_chat_and_send_prompt(ctx, ctx.chat_draft, Some("   ".to_owned()));
        });
        app.settle_until(Duration::from_secs(5), |ctx| {
            matches!(*ctx.screen.peek(), Screen::Chat)
        });
        app.settle();

        assert_eq!(
            server.methods(),
            ["session/new", "session/prompt"],
            "a blank model was pushed to the server as though it were a choice"
        );
    }

    /// A MODEL THE SERVER REFUSES IS SAID OUT LOUD AND THE MESSAGE STILL GOES.
    ///
    /// The session exists and the reader's sentence is in hand by the time the
    /// refusal lands. Dropping the send would spend their message on the app's
    /// own bookkeeping — and there would be nowhere to give it back to, since
    /// the composer it came from is a screen behind.
    #[test]
    fn a_model_the_server_refuses_does_not_swallow_the_first_message() {
        fn refusing(method: &str, params: &Value) -> Reply {
            match method {
                "session/set_config_option" => rpc_error(-32602, "unknown model"),
                "session/prompt" => ok(json!({"stopReason": "end_turn"})),
                _ => happy(method, params),
            }
        }
        let mut app = App::mount();
        let server = serve(refusing);
        let _events = app.attach(&server);
        app.run(|ctx| {
            ctx.settings.clone().set(Settings {
                working_dir: "/srv/work".to_owned(),
                ..Settings::default()
            });
            ctx.chat_draft.clone().set("summarise the run".to_owned());
            start_chat_and_send_prompt(ctx, ctx.chat_draft, Some("gpt-9".to_owned()));
        });
        app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
        app.settle();

        assert_eq!(
            app.toast().as_deref(),
            Some("Could not start on gpt-9: unknown model"),
            "the model was refused and the reader was not told"
        );
        assert!(
            server.methods().contains(&"session/prompt".to_owned()),
            "the refusal took the reader's first message with it: {:?}",
            server.methods()
        );
    }

    // ---------------------------------------------------------- sending, and
    // what a turn leaves behind

    /// What the reader is told when a turn ends. An ordinary ending is silence
    /// — the transcript is the answer — and every other ending is a sentence,
    /// because a turn that stopped for a reason nobody named looks exactly like
    /// one that finished.
    #[test]
    fn how_a_turn_ended_is_reported_only_when_it_was_not_ordinary() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");

        // An empty composer sends nothing. goose answers `invalid_params` to a
        // turn with no content in it, and the transport refuses it one step
        // earlier, so a message drawn into the transcript here would sit there
        // permanently over a turn that was never started.
        app.run(|ctx| {
            assert!(
                !send_prompt(ctx, String::new(), &[]),
                "an empty message was handed to the transport"
            );
            assert!(ctx.chat.peek().items.is_empty());
        });

        for (stop, said) in [
            ("end_turn", None),
            ("cancelled", None),
            ("max_tokens", Some("Stopped: max tokens reached")),
            ("refusal", Some("The agent declined to continue")),
            ("recursion_limit", Some("Turn ended: recursion_limit")),
        ] {
            app.run(|ctx| {
                ctx.toast.clone().set(None);
                assert!(
                    send_prompt(ctx, stop.to_owned(), &[]),
                    "the send never reached the transport"
                );
                assert!(
                    ctx.chat.peek().running,
                    "the composer never showed the turn as running"
                );
                assert!(ctx.running_sessions.peek().contains("s1"));
            });
            app.settle_until(Duration::from_secs(5), |ctx| !ctx.chat.peek().running);
            assert_eq!(
                app.toast().as_deref(),
                said,
                "a turn that ended `{stop}` was reported wrongly"
            );
            app.run(|ctx| {
                assert!(
                    ctx.running_sessions.peek().is_empty(),
                    "the chats list still shows a turn in flight for `{stop}`"
                );
            });
        }
        assert_eq!(server.count("session/prompt"), 5);
    }

    /// A send that died on the wire. The message did reach the transcript, so
    /// it stays — it may well have arrived, and a bubble the reader can see and
    /// re-send beats a photo that is simply gone — and the files go back into
    /// the tray they were picked into, which is the only place they can come
    /// back to.
    #[test]
    fn a_send_that_died_on_the_wire_puts_the_photos_back_in_the_composer() {
        fn broken(method: &str, params: &Value) -> Reply {
            if method == "session/prompt" {
                return rpc_error(-32000, "provider is unreachable");
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(broken);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");

        app.run(|ctx| {
            assert!(send_prompt(
                ctx,
                "look at this".to_owned(),
                &[pending("roof.jpg")]
            ));
        });
        app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
        assert_eq!(
            app.toast().as_deref(),
            Some(
                "Prompt failed: provider is unreachable — its attachments are back in the composer"
            ),
            "the toast has to say what went wrong AND where the files went"
        );
        app.run(|ctx| {
            let back: Vec<String> = ctx
                .attachments
                .peek()
                .iter()
                .map(|f| f.record.name.clone())
                .collect();
            assert_eq!(
                back,
                ["roof.jpg"],
                "a send that never landed ate the photo it was carrying"
            );
            assert!(
                !ctx.chat.peek().running,
                "the turn that failed is still spinning"
            );
        });
        assert_eq!(
            app.items(),
            ["user:look at this:[roof.jpg]"],
            "the message was taken back out of the transcript"
        );
        assert_eq!(server.count("session/prompt"), 1);
    }

    /// The turn is over and the socket is still there, so every ask this
    /// session left open is answered "cancelled" — on the wire, not merely off
    /// the screen — and the journal stops reporting them, because they got a
    /// reply. Another chat's ask is another turn's, and is left alone.
    #[test]
    fn a_turn_that_ended_cleanly_answers_the_asks_it_left_behind() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                ask(2, "s1", json!({"toolCallId": "t2", "title": "write"})),
                ask(
                    3,
                    "s2",
                    json!({"toolCallId": "t3", "title": "another chat"}),
                ),
            ],
        );

        app.run(|ctx| assert!(send_prompt(ctx, "end_turn".to_owned(), &[])));
        app.settle_until(Duration::from_secs(5), |ctx| {
            ctx.goose_pending_permissions.peek().len() == 1
        });
        app.settle();
        assert_eq!(
            server.answers(),
            vec![
                json!({"outcome": {"outcome": "cancelled"}}),
                json!({"outcome": {"outcome": "cancelled"}})
            ],
            "the asks the turn left open went off the screen without an answer \
             reaching goose, so the agent is still parked on them"
        );
        app.run(|ctx| {
            let queued: Vec<String> = ctx
                .goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect();
            assert_eq!(
                queued,
                ["t3"],
                "another chat's ask was answered with this turn's"
            );
        });
        let open: Vec<String> = app
            .journal()
            .into_iter()
            .filter(crate::ask_journal::AskRecord::is_open)
            .map(|r| r.tool_call_id)
            .collect();
        assert_eq!(
            open,
            ["t3"],
            "an ask that got a reply is still being reported as pending"
        );
    }

    /// The other side of that fork. `respond_permission` over a dead transport
    /// pushes a command into a channel whose receiver is gone: it looks like an
    /// answer and is not one. So the queue is dropped instead — this session's
    /// only — and the verdict is deliberately left to the pump, which is the
    /// one place that can tell a dropped tailnet from a press of Disconnect.
    #[test]
    fn a_turn_that_lost_its_socket_drops_its_asks_without_pretending_to_answer() {
        fn dies(method: &str, params: &Value) -> Reply {
            if method == "session/prompt" {
                return hang_up();
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(dies);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                ask(2, "s2", json!({"toolCallId": "t2", "title": "write"})),
            ],
        );

        app.run(|ctx| assert!(send_prompt(ctx, "go".to_owned(), &[])));
        app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
        assert_eq!(
            app.toast().as_deref(),
            Some("Prompt failed: connection closed")
        );
        app.run(|ctx| {
            let queued: Vec<String> = ctx
                .goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect();
            assert_eq!(
                queued,
                ["t2"],
                "another chat's ask was dropped along with this one's"
            );
        });
        assert!(
            app.journal()
                .iter()
                .all(crate::ask_journal::AskRecord::is_open),
            "the abandon path called a round lost, which is the pump's decision \
             and not its own"
        );
        assert_eq!(server.count("session/prompt"), 1);
    }

    /// Stop answers the open asks BEFORE it cancels. The frames travel in
    /// order, so the parked run unparks and then observes the cancel; the other
    /// way round the cancel lands on a run that is still waiting to be told
    /// what to do, and the turn never ends at all.
    #[test]
    fn stopping_a_turn_answers_the_open_asks_before_it_cancels() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                ask(
                    2,
                    "s2",
                    json!({"toolCallId": "t2", "title": "another chat"}),
                ),
            ],
        );

        app.run(stop_turn);
        app.settle();
        assert_eq!(
            server.traffic(),
            ["answer", "session/cancel"],
            "the cancel went out first, so it reached a run still parked on an ask"
        );
        assert_eq!(
            server.params("session/cancel", 0),
            json!({"sessionId": "s1"})
        );
        app.run(|ctx| {
            let queued: Vec<String> = ctx
                .goose_pending_permissions
                .peek()
                .iter()
                .map(|p| p.tool_call.tool_call_id.clone())
                .collect();
            assert_eq!(queued, ["t2"], "Stop swallowed another chat's ask");
        });
    }

    /// Allow and Deny have to reach goose, not just the screen. The modal
    /// coming down is the whole of the feedback, so an answer that never left
    /// the phone looks exactly like one that worked — and the agent stays
    /// parked forever.
    #[test]
    fn answering_an_ask_reaches_goose_and_not_just_the_screen() {
        let mut app = App::mount();
        let server = serve(happy);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                ask(1, "s1", json!({"toolCallId": "t1", "title": "shell"})),
                ask(2, "s1", json!({"toolCallId": "t2", "title": "write"})),
            ],
        );

        app.run(|ctx| {
            answer_permission(
                ctx,
                &LivePermission::capture(ctx, &json!(1)),
                Some("allow_once".to_owned()),
            );
        });
        app.settle();
        assert_eq!(
            server.answers(),
            vec![json!({"outcome": {"outcome": "selected", "optionId": "allow_once"}})],
            "Allow took the modal off the screen without telling goose"
        );
    }

    /// The mode and model chips. The agent applies the change and answers with
    /// the full option set, so what comes back is what the picker shows — but
    /// an answer with nothing in it is goose saying nothing, not goose saying
    /// "no options", and emptying the sheet on it would leave a control with no
    /// values mid-conversation.
    #[test]
    fn switching_a_session_option_takes_the_answer_the_agent_gives_back() {
        fn picky(method: &str, params: &Value) -> Reply {
            if method == "session/set_config_option" {
                return match params.get("value").and_then(Value::as_str) {
                    Some("boom") => rpc_error(-32602, "no such mode"),
                    Some("quiet") => ok(json!({})),
                    _ => happy(method, params),
                };
            }
            happy(method, params)
        }
        let mut app = App::mount();
        let server = serve(picky);
        let _events = app.attach(&server);
        app.open_chat("s1", "Deploy");
        app.run(|ctx| {
            ctx.config_options
                .clone()
                .set(serde_json::from_value(json!([wire_option("mode", "auto")])).unwrap());
        });

        app.run(|ctx| set_config_option(ctx, "mode", "chat"));
        app.settle();
        assert_eq!(
            server.params("session/set_config_option", 0),
            json!({"sessionId": "s1", "configId": "mode", "type": "id", "value": "chat"}),
            "goose routes the option by id and takes the value flattened beside it"
        );
        app.run(|ctx| {
            assert_eq!(
                ctx.config_options.peek()[0].current_value.as_deref(),
                Some("chat"),
                "the picker still shows the value the tap replaced"
            );
        });

        app.run(|ctx| set_config_option(ctx, "mode", "quiet"));
        app.settle();
        app.run(|ctx| {
            assert_eq!(
                ctx.config_options.peek().len(),
                1,
                "an answer with no options in it emptied the picker"
            );
        });

        app.run(|ctx| set_config_option(ctx, "mode", "boom"));
        app.settle_until(Duration::from_secs(5), |ctx| ctx.toast.peek().is_some());
        assert_eq!(
            app.toast().as_deref(),
            Some("Could not switch: no such mode")
        );
        app.run(|ctx| {
            assert_eq!(
                ctx.config_options.peek()[0].current_value.as_deref(),
                Some("chat"),
                "a switch the agent refused was drawn as though it had taken"
            );
        });

        // The sheet can be reached with no chat open — the option set outlives
        // the conversation it arrived with — and there is then no session for
        // the agent to apply anything to.
        let before = server.count("session/set_config_option");
        app.run(|ctx| {
            ctx.chat.clone().set(ChatState::default());
            set_config_option(ctx, "mode", "chat");
        });
        app.settle();
        assert_eq!(
            server.count("session/set_config_option"),
            before,
            "a config change went out naming no session at all"
        );
    }

    // ------------------------------------------------------- the leftover bits

    /// A toast takes itself off the screen, and the timer that does it belongs
    /// to the toast that armed it. Without cancellation, the older
    /// toast's timer wipes whatever is on screen when it fires — so a failure
    /// reported three seconds after another one is shown for one second and
    /// then silently withdrawn.
    #[test]
    fn a_toast_clears_itself_and_the_older_ones_timer_does_not_clear_it() {
        let mut app = App::mount();
        app.run(|ctx| show_toast(ctx, "Failed to list sessions"));
        app.settle_until(Duration::from_secs(3), |_| false);
        assert_eq!(
            app.toast().as_deref(),
            Some("Failed to list sessions"),
            "the toast went away well before its four seconds"
        );

        // Armed a second before the first one's timer fires, and still on
        // screen a second after it.
        app.run(|ctx| show_toast(ctx, "Rename failed: timed out"));
        app.settle_until(Duration::from_secs(2), |_| false);
        assert_eq!(
            app.toast().as_deref(),
            Some("Rename failed: timed out"),
            "the previous toast's timer cleared the one that replaced it"
        );

        // And it does eventually go, which is the other half of the rule.
        app.settle_until(Duration::from_secs(10), |ctx| ctx.toast.peek().is_none());
        assert_eq!(app.toast(), None, "the toast never cleared itself");
    }

    /// A generated title has to reach the bar over the open chat even when the
    /// list behind it holds no row for that session — walking into a chat from
    /// a recipe or a scheduled run does exactly that, and a title that only
    /// ever arrived through the list would leave the bar reading "New chat"
    /// for the rest of the conversation.
    #[test]
    fn a_generated_title_reaches_the_bar_with_no_row_to_put_it_in() {
        let app = App::mount();
        app.open_chat("s1", "New chat");
        pump_events(
            &app,
            vec![notify(
                "s1",
                json!({"sessionUpdate": "session_info_update", "title": "Tailscale cert rotation"}),
            )],
        );
        app.run(|ctx| {
            assert_eq!(ctx.chat.peek().title, "Tailscale cert rotation");
            assert!(
                ctx.sessions.peek().is_empty(),
                "a row was invented in a list that has never been fetched"
            );
        });
    }

    /// goose's older shape sends a chunk with no message id at all, and it
    /// belongs to whatever is being written. The reply arm already relies on
    /// that; the reasoning arm has to agree, or a stream of untagged thought
    /// chunks becomes one folded card per token.
    #[test]
    fn an_untagged_thought_chunk_continues_the_one_being_written() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "agent_thought_chunk", "messageId": "m1",
                           "content": {"type": "text", "text": "check the logs"}}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "agent_thought_chunk",
                           "content": {"type": "text", "text": " first"}}),
                ),
            ],
        );
        assert_eq!(app.items(), ["thought:m1:check the logs first"]);
    }

    /// An update that carries no output must leave the row's output alone.
    /// goose sends one of these the moment a call starts running, and again
    /// when it finishes with a raw result beside output that is already there —
    /// a row that took either as "here is the output" would blank what the call
    /// had printed.
    #[test]
    fn a_tool_update_carrying_no_output_leaves_the_row_as_it_was() {
        let app = App::mount();
        app.open_chat("s1", "Deploy");
        pump_events(
            &app,
            vec![
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call", "toolCallId": "a", "title": "read"}),
                ),
                // Nothing but a status, over a row with no output yet.
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                           "status": "in_progress"}),
                ),
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                           "content": [{"type": "content",
                                        "content": {"type": "text", "text": "Cargo.toml"}}]}),
                ),
                // And a raw result over a row that already has output.
                notify(
                    "s1",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "a",
                           "status": "completed", "rawOutput": {"lines": 3}}),
                ),
            ],
        );
        assert_eq!(app.items(), ["tool:a:read:other:completed:Cargo.toml"]);
    }

    /// A timestamp with a negative year. Nothing sends one, but a four-digit
    /// slice with a minus in it parses as one, and both halves of this file's
    /// date arithmetic have a branch that only a negative era reaches —
    /// Hinnant's `days_from_civil` and, in `relative_time`, its inverse. They
    /// are copied whole for exactly that reason, and a badge is what has to
    /// come out either way.
    #[test]
    fn a_timestamp_from_before_the_year_zero_still_produces_a_badge() {
        let epoch = rfc3339_to_epoch("-100-05-20T00:00:00Z")
            .expect("four characters, a minus among them, still parse as a year");
        assert!(epoch < 0, "the fixture is not before the epoch at all");
        assert_eq!(
            relative_time(epoch),
            "May 20",
            "the two halves of the date arithmetic disagree on the far side of \
             the era split"
        );
    }

    /// And the shapes that are not timestamps at all. Every list row's badge
    /// goes through this, so a `None` that turned into a `0` would date the row
    /// to January 1970 instead of saying nothing.
    #[test]
    fn a_string_that_is_not_a_timestamp_is_not_a_date() {
        assert_eq!(rfc3339_to_epoch(""), None);
        assert_eq!(rfc3339_to_epoch("nonsense"), None);
        assert_eq!(rfc3339_to_epoch("2026-08"), None, "a date with no day");
        assert_eq!(rfc3339_to_epoch("2026-XX-29T00:00:00Z"), None);
        // The time is the optional half: goose's schedule rows carry bare
        // dates, and midnight is the honest reading of one.
        assert_eq!(
            rfc3339_to_epoch("2026-08-29"),
            rfc3339_to_epoch("2026-08-29T00:00:00Z"),
            "a bare date stopped being a date"
        );
    }
}
