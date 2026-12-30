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

#[derive(Clone, Copy)]
pub(crate) struct Ctx {
    pub sessions: Signal<Vec<SessionInfo>>,
    pub sessions_next: Signal<Option<SessionQuery>>,
    pub sessions_loading: Signal<bool>,
    pub sessions_query: Signal<String>,
    pub session_list_generation: Signal<u64>,
    pub chat: Signal<ChatState>,
    pub running_sessions: Signal<HashSet<String>>,
    pub goose_turns: Signal<HashMap<String, GooseTurn>>,
    pub replay_drain: Signal<Option<mpsc::UnboundedSender<tokio::sync::oneshot::Sender<()>>>>,
    pub session_creations: Signal<HashMap<String, RequestId>>,
    pub draft_sessions: Signal<HashMap<String, DraftSession>>,
    pub chat_drafts: Signal<HashMap<String, ChatDraft>>,
    pub goose_picker_generations: Signal<HashMap<String, u64>>,
    pub goose_pending_permissions: Signal<Vec<PermissionRequest>>,
    pub permission_tokens: Signal<HashMap<Value, PermissionToken>>,
    pub permission_writes: Signal<HashMap<Value, Rc<[JournalKey]>>>,
    pub usage: Signal<Option<Usage>>,
    pub config_options: Signal<Vec<ConfigOption>>,
    pub config_requests: Signal<ConfigRequests>,
    pub chat_draft: Signal<String>,
    pub chat_start_request: Signal<RequestId>,
    pub unsent_prompts: Signal<Vec<UnsentPrompt>>,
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
