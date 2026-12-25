//! Goose chat sessions, transcripts and composer state.

pub(crate) mod permissions;
pub(crate) mod sessions;
pub(crate) mod transcript;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use dioxus::prelude::*;
use goose_acp_client::{
    ConfigOption, PermissionRequest, PermissionToken, SessionInfo, SessionQuery,
};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::ask_journal::JournalKey;
use crate::state::ownership::RequestId;
use crate::state::{ChatState, ConfigRequests, Usage};
use sessions::{ChatDraft, DraftSession, GooseTurn, UnsentPrompt};

/// Signal handles for Goose chats.
#[derive(Clone, Copy)]
pub(crate) struct Ctx {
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
    /// newest writes nothing at all. The Code tab's `code.code_chat_generation` parks a
    /// stale SSE pump the same way, and this is deliberately the same shape.
    pub session_list_generation: Signal<u64>,
    pub chat: Signal<ChatState>,
    /// Sessions with a turn currently in flight (client-side view).
    pub running_sessions: Signal<HashSet<String>>,
    /// Each session has one active turn. Keep its recovery in the same
    /// account across a reconnect, including while another chat is open.
    pub goose_turns: Signal<HashMap<String, GooseTurn>>,
    pub replay_drain: Signal<Option<mpsc::UnboundedSender<tokio::sync::oneshot::Sender<()>>>>,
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
    pub usage: Signal<Option<Usage>>,
    /// Session config the agent offers — provider, model, mode, thinking
    /// effort — with the model list already in it. Arrives with session/new
    /// and `session/load`, and is refreshed by `config_option_update`.
    pub config_options: Signal<Vec<ConfigOption>>,
    pub config_requests: Signal<ConfigRequests>,
    /// What is typed in the goose composer but not yet sent.
    ///
    /// Not component-local, for the same reason `code.draft` is not:
    /// navigating away unmounts the view and a `use_signal` draft dies with
    /// the scope. Two of the screens arriving after this one fill it in from
    /// elsewhere — a recipe's prompt, a scheduled run's instructions — which
    /// only works if the draft outlives the screen that shows it.
    pub chat_draft: Signal<String>,
    /// A later open or create supersedes a pending request to navigate.
    pub chat_start_request: Signal<RequestId>,
    pub unsent_prompts: Signal<Vec<UnsentPrompt>>,
    /// Files picked in the goose composer and not yet sent.
    ///
    /// On the context rather than in the view because the picker is one
    /// document-level listener installed at the app root (`src/attach.rs`
    /// says why the gesture has to live there), and it has to be able to hand
    /// what it read to a composer it does not own.
    pub attachments: Signal<Vec<crate::attach::PendingAttachment>>,
}

pub(crate) fn use_ctx() -> Ctx {
    Ctx {
        sessions: use_signal(Vec::new),
        sessions_next: use_signal(|| None),
        sessions_loading: use_signal(|| false),
        sessions_query: use_signal(String::new),
        session_list_generation: use_signal(|| 0),
        chat: use_signal(ChatState::default),
        running_sessions: use_signal(HashSet::new),
        goose_turns: use_signal(HashMap::new),
        replay_drain: use_signal(|| None),
        session_creations: use_signal(Default::default),
        draft_sessions: use_signal(Default::default),
        chat_drafts: use_signal(Default::default),
        goose_picker_generations: use_signal(Default::default),
        goose_pending_permissions: use_signal(Vec::new),
        permission_tokens: use_signal(HashMap::new),
        permission_writes: use_signal(HashMap::new),
        usage: use_signal(|| None),
        config_options: use_signal(Vec::new),
        config_requests: use_signal(ConfigRequests::default),
        chat_draft: use_signal(String::new),
        chat_start_request: use_signal(Default::default),
        unsent_prompts: use_signal(Vec::new),
        attachments: use_signal(Vec::new),
    }
}

#[cfg(test)]
mod tests;
