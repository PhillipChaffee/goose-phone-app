//! A manager chat can outlive its selected view. Only the captured connection
//! can submit a turn, and only its own session can receive the result.

use std::collections::{HashMap, HashSet};

use dioxus::prelude::*;
use opencode_client::{CodeClient, CodeError, MessageWithParts, ModelRef, PromptPart};

use super::{apply_history, follow_chat, load_history, spawn_code, write_cache, CodeChatState};
use crate::attach::{self, AttachTarget, PendingAttachment};
use crate::state::ownership::{is_current, Owner, RequestId};
use crate::state::{show_toast, AppCtx, ChatItem};

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct CodeChatId(pub(super) String);
#[derive(Clone, Eq, Hash, PartialEq)]
struct OpenCodeSessionId(String);
#[derive(Clone)]
pub(crate) struct PermissionId(String);

#[derive(Clone)]
pub(crate) struct CodeTarget {
    owner: Owner,
    chat: CodeChatId,
    session: OpenCodeSessionId,
}

impl CodeTarget {
    pub(super) fn current(ctx: &AppCtx) -> Option<Self> {
        let c = ctx.code.chat.peek();
        Some(Self {
            owner: ctx.code.owner.peek().clone(),
            chat: CodeChatId(c.chat_id.clone()?),
            session: OpenCodeSessionId(c.session_id.clone()?),
        })
    }

    pub(super) async fn diff(
        &self,
        client: &CodeClient,
    ) -> Result<Vec<opencode_client::FileDiff>, CodeError> {
        client.diff(&self.chat.0, &self.session.0).await
    }

    fn selected(&self, ctx: &AppCtx, turn: RequestId) -> bool {
        self.matches_chat(ctx) && ctx.code.chat.peek().turn_id == turn
    }

    pub(super) fn matches_chat(&self, ctx: &AppCtx) -> bool {
        let c = ctx.code.chat.peek();
        is_current(&ctx.code.owner.peek(), &self.owner)
            && c.chat_id.as_ref() == Some(&self.chat.0)
            && c.session_id.as_ref() == Some(&self.session.0)
    }
}

#[derive(Default)]
pub(super) struct Turns {
    next: RequestId,
    pending: HashMap<CodeChatId, RequestId>,
    unchecked: HashMap<(CodeChatId, OpenCodeSessionId), Turn>,
    recovery: HashMap<(CodeChatId, Option<OpenCodeSessionId>), Recovery>,
}

struct Recovery {
    text: String,
    files: Vec<PendingAttachment>,
    reason: String,
    uncertain: bool,
}

pub(super) fn recover(ctx: &AppCtx) {
    let c = ctx.code.chat.peek();
    let Some(chat) = c.chat_id.clone().map(CodeChatId) else {
        return;
    };
    let session = c.session_id.clone().map(OpenCodeSessionId);
    let unchecked = session.as_ref().is_some_and(|id| {
        ctx.code
            .requests
            .peek()
            .turns
            .unchecked
            .contains_key(&(chat.clone(), id.clone()))
    });
    drop(c);
    if unchecked {
        ctx.code.chat.clone().write().delivery_uncertain = true;
        return;
    }
    if attach::conversation_key(ctx, AttachTarget::Code) != chat.0 {
        return;
    }
    let saved = {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        let recovery = &mut state.turns.recovery;
        recovery
            .remove(&(chat.clone(), session))
            .or_else(|| recovery.remove(&(chat.clone(), None)))
    };
    if let Some(saved) = saved {
        ctx.code.chat.clone().write().delivery_uncertain = saved.uncertain;
        if !saved.text.is_empty() {
            let mut draft = ctx.code.draft;
            let mut current = draft.write();
            if !current.is_empty() {
                current.insert(0, '\n');
            }
            current.insert_str(0, &saved.text);
        }
        let note = attach::return_to_tray(ctx, AttachTarget::Code, &chat.0, saved.files);
        show_toast(ctx, format!("{}{note}", saved.reason));
    }
}

struct Turn {
    owner: Owner,
    chat: CodeChatId,
    id: RequestId,
    epoch: u64,
    session: Option<OpenCodeSessionId>,
    session_list_empty: bool,
    needs_follow: bool,
    model: Option<ModelRef>,
    variant: Option<String>,
    agent: Option<String>,
    text: String,
    files: Vec<PendingAttachment>,
    known_messages: Option<HashSet<String>>,
}

/// Local acceptance lets the composer clear its own draft. A refusal restores
/// the submitted input alongside edits made while the request was pending.
pub(crate) fn send_code_prompt(ctx: &AppCtx, text: String, files: &[PendingAttachment]) -> bool {
    let Some(client) = ctx.code.client.peek().clone() else {
        show_toast(ctx, "Code server not connected — check Settings");
        return false;
    };
    let mut chat = ctx.code.chat;
    let mut c = chat.write();
    let Some(chat_id) = c
        .chat_id
        .clone()
        .filter(|id| !id.trim().is_empty())
        .map(CodeChatId)
    else {
        return false;
    };
    if c.turn_in_progress || (text.is_empty() && files.is_empty()) {
        return false;
    }
    let model = match ModelRef::parse(c.model.as_deref()) {
        Ok(model) => model,
        Err(error) => {
            show_toast(ctx, error.to_string());
            return false;
        }
    };
    if c.session_id.as_ref().is_some_and(|id| {
        ctx.code
            .requests
            .peek()
            .turns
            .unchecked
            .contains_key(&(chat_id.clone(), OpenCodeSessionId(id.clone())))
    }) {
        show_toast(
            ctx,
            "Reopen this chat to check delivery before sending again.",
        );
        return false;
    }
    let id = {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        let turns = &mut state.turns;
        if turns.pending.contains_key(&chat_id) {
            show_toast(ctx, "Waiting for the previous prompt response.");
            return false;
        }
        turns.next = turns.next.next();
        turns.pending.insert(chat_id.clone(), turns.next);
        turns.next
    };
    c.turn_id = id;
    c.turn_in_progress = true;
    c.delivery_uncertain = false;
    if c.session_id.is_none() {
        c.session_attempt = c.session_attempt.next();
    }
    let turn = Turn {
        owner: ctx.code.owner.peek().clone(),
        chat: chat_id,
        id,
        epoch: *ctx.code.epoch.peek(),
        session: c
            .session_id
            .clone()
            .filter(|id| !id.trim().is_empty())
            .map(OpenCodeSessionId),
        session_list_empty: std::mem::take(&mut c.session_list_empty),
        needs_follow: c.needs_follow,
        model,
        variant: c.effort.clone(),
        agent: opencode_client::resolve_agent(c.agent.as_deref(), &ctx.code.agents.peek())
            .map(str::to_owned),
        text,
        files: files.to_vec(),
        known_messages: c.history_loaded.then(|| c.roles.keys().cloned().collect()),
    };
    drop(c);
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let owner = turn.owner.clone();
        let key = turn.chat.clone();
        turn.submit(&ctx, client).await;
        if is_current(&ctx.code.owner.peek(), &owner)
            && ctx.code.requests.peek().turns.pending.get(&key) == Some(&id)
        {
            ctx.code.requests.clone().write().turns.pending.remove(&key);
        }
    });
    true
}

impl Turn {
    fn current(&self, ctx: &AppCtx) -> bool {
        is_current(&ctx.code.owner.peek(), &self.owner)
            && ctx.code.requests.peek().turns.pending.get(&self.chat) == Some(&self.id)
    }

    async fn resolve(
        &self,
        ctx: &AppCtx,
        client: &CodeClient,
    ) -> Result<OpenCodeSessionId, String> {
        if let Some(session) = self.session.as_ref().filter(|_| !self.needs_follow) {
            return Ok(session.clone());
        }
        if !self.session_list_empty {
            let sessions = client
                .sessions(&self.chat.0)
                .await
                .map_err(|e| format!("Session lookup failed: {e}"))?;
            // A failed lookup leaves the cached transcript visible. A later
            // list can change order without changing the user's destination.
            if let Some(preferred) = &self.session {
                if sessions.iter().any(|session| session.id == preferred.0) {
                    return Ok(preferred.clone());
                }
                return Err("Session lookup failed: the open session is unavailable".into());
            }
            if let Some(session) = sessions.into_iter().next() {
                return Ok(OpenCodeSessionId(session.id));
            }
        }
        if !self.current(ctx) {
            return Err("Session lookup superseded".into());
        }
        client
            .create_session(&self.chat.0)
            .await
            .map(|session| OpenCodeSessionId(session.id))
            .map_err(|e| format!("Session create failed: {e}"))
    }

    fn preview(&self, ctx: &AppCtx, target: &CodeTarget) {
        if target.selected(ctx, self.id) {
            let mut chat = ctx.code.chat;
            let mut c = chat.write();
            c.optimistic_index = Some(c.items.len());
            let CodeChatState {
                items,
                marks,
                last_at,
                ..
            } = &mut *c;
            crate::state::mark_gap(items.len(), marks, last_at);
            items.push(ChatItem::User {
                text: self.text.clone(),
                attachments: attach::records(&self.files),
            });
            ctx.code.diff.clone().write().status = super::DiffStatus::Initial;
        }
    }

    async fn submit(mut self, ctx: &AppCtx, client: CodeClient) {
        let resolved = self.resolve(ctx, &client).await;
        if !self.current(ctx) {
            return;
        }
        let session = match resolved {
            Ok(session) => session,
            Err(reason) => {
                self.failed(ctx, reason, false);
                return;
            }
        };
        let target = CodeTarget {
            owner: self.owner.clone(),
            chat: self.chat.clone(),
            session: session.clone(),
        };
        self.session = Some(session);
        if *ctx.code.epoch.peek() == self.epoch {
            ctx.code.chat.clone().write().session_id = Some(target.session.0.clone());
            if self.needs_follow {
                let key = super::StreamKey::begin(ctx, self.chat.clone());
                load_history(ctx, &client, &key, &target.session.0).await;
                if !self.current(ctx) {
                    return;
                }
                if key.current(ctx) && target.selected(ctx, self.id) {
                    let mut chat = ctx.code.chat;
                    let mut c = chat.write();
                    c.loading = false;
                    c.waking = false;
                    c.turn_in_progress = true;
                    c.needs_follow = false;
                    self.known_messages =
                        c.history_loaded.then(|| c.roles.keys().cloned().collect());
                    drop(c);
                    follow_chat(ctx, &client, key);
                }
            }
        }
        self.preview(ctx, &target);
        let parts = attach::code_parts(&self.text, &self.files);
        let result = client
            .prompt_with_model(
                &target.chat.0,
                &target.session.0,
                &parts,
                self.model.as_ref(),
                self.variant.as_deref(),
                self.agent.as_deref(),
            )
            .await;
        if !self.current(ctx) {
            return;
        }
        match result {
            Ok(()) => {
                if target.selected(ctx, self.id) {
                    ctx.code.chat.clone().write().optimistic_index = None;
                    write_cache(ctx);
                }
            }
            Err(
                e @ CodeError::Status {
                    status: 400 | 401 | 403 | 404 | 409 | 422 | 429,
                    ..
                },
            ) => {
                self.failed(ctx, format!("Prompt failed: {e}"), false);
            }
            Err(_) => self.reconcile(ctx, &client, target, &parts).await,
        }
    }

    async fn reconcile(
        self,
        ctx: &AppCtx,
        client: &CodeClient,
        target: CodeTarget,
        parts: &[PromptPart],
    ) {
        let history = client.messages(&target.chat.0, &target.session.0).await;
        if !self.current(ctx) {
            return;
        }
        if let Ok(messages) = history {
            if target.selected(ctx, self.id) {
                apply_history(ctx, &messages);
            }
            if messages
                .iter()
                .any(|msg| received(msg, &target.session, parts, self.known_messages.as_ref()))
            {
                return;
            }
            self.failed(ctx, "Delivery uncertain".into(), true);
        } else {
            if target.selected(ctx, self.id) {
                let mut chat = ctx.code.chat;
                let mut c = chat.write();
                c.turn_in_progress = false;
                c.delivery_uncertain = true;
            }
            ctx.code
                .requests
                .clone()
                .write()
                .turns
                .unchecked
                .insert((target.chat, target.session), self);
        }
    }

    fn failed(self, ctx: &AppCtx, reason: String, uncertain: bool) {
        if ctx.code.chat.peek().turn_id == self.id && *ctx.code.epoch.peek() == self.epoch {
            let mut chat = ctx.code.chat;
            let mut c = chat.write();
            c.turn_in_progress = false;
            c.loading = false;
            c.waking = false;
            if let Some(index) = c.optimistic_index.take() {
                c.items.remove(index);
                c.marks.retain(|(i, _)| *i != index);
                for (i, _) in &mut c.marks {
                    if *i > index {
                        *i -= 1;
                    }
                }
                c.part_index.retain(|_, i| *i != index);
                for i in c.part_index.values_mut() {
                    if *i > index {
                        *i -= 1;
                    }
                }
            }
        }
        let selected = {
            let c = ctx.code.chat.peek();
            c.chat_id.as_ref() == Some(&self.chat.0) && !c.loading
        };
        ctx.code.requests.clone().write().turns.recovery.insert(
            (self.chat, self.session),
            Recovery {
                text: self.text,
                files: self.files,
                reason,
                uncertain,
            },
        );
        if selected {
            recover(ctx);
        }
    }
}

// If even the verification read failed, keep the original input out of the
// composer until a successful history load can check it.
pub(super) fn check_delivery(ctx: &AppCtx, messages: &[MessageWithParts]) {
    let c = ctx.code.chat.peek();
    let (Some(chat), Some(session)) = (c.chat_id.clone(), c.session_id.clone()) else {
        return;
    };
    drop(c);
    let session = OpenCodeSessionId(session);
    let pending = ctx
        .code
        .requests
        .clone()
        .write()
        .turns
        .unchecked
        .remove(&(CodeChatId(chat), session.clone()));
    if let Some(turn) = pending {
        ctx.code.chat.clone().write().delivery_uncertain = false;
        let parts = attach::code_parts(&turn.text, &turn.files);
        if !messages
            .iter()
            .any(|msg| received(msg, &session, &parts, turn.known_messages.as_ref()))
        {
            turn.failed(ctx, "Delivery uncertain".into(), true);
        }
    }
}

// OpenCode may add synthetic text for an inline file. Its original file part
// must still agree byte for byte, including the data URL.
fn received(
    message: &MessageWithParts,
    session: &OpenCodeSessionId,
    parts: &[PromptPart],
    known: Option<&HashSet<String>>,
) -> bool {
    let Some(known) = known else {
        return false;
    };
    let info = &message.info;
    if info.role != "user"
        || info.session_id != session.0
        || info.id.trim().is_empty()
        || known.contains(&info.id)
    {
        return false;
    }
    let mut sent = parts.iter();
    for part in message.parts.iter().filter(|part| !part.synthetic) {
        if part.message_id != info.id
            || (!part.session_id.is_empty() && part.session_id != session.0)
        {
            return false;
        }
        match sent.next() {
            Some(PromptPart::Text { text })
                if part.kind == "text" && part.text.as_ref() == Some(text) => {}
            Some(PromptPart::File {
                mime,
                filename,
                url,
            }) if part.kind == "file"
                && part.mime.as_ref() == Some(mime)
                && part.filename == *filename
                && part.url.as_ref() == Some(url) => {}
            _ => return false,
        }
    }
    sent.next().is_none()
}

pub(crate) fn stop_code_turn(ctx: &AppCtx) {
    let c = ctx.code.chat.peek();
    let (Some(chat), Some(session)) = (c.chat_id.clone(), c.session_id.clone()) else {
        return;
    };
    if !c.turn_in_progress {
        return;
    }
    let target = CodeTarget {
        owner: ctx.code.owner.peek().clone(),
        chat: CodeChatId(chat),
        session: OpenCodeSessionId(session),
    };
    let turn = c.turn_id;
    let epoch = *ctx.code.epoch.peek();
    drop(c);
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let result = client.abort(&target.chat.0, &target.session.0).await;
        if *ctx.code.epoch.peek() != epoch || !target.selected(&ctx, turn) {
            return;
        }
        if let Err(e) = result {
            show_toast(&ctx, format!("Stop failed: {e}"));
        } else {
            ctx.code.chat.clone().write().turn_in_progress = false;
        }
    });
}

#[derive(Clone, Copy)]
pub(crate) enum CodeDecision {
    Once,
    Always,
    Reject,
}

impl CodeDecision {
    const fn as_wire(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Always => "always",
            Self::Reject => "reject",
        }
    }
}

/// A list action belongs to the rendered ask even when another chat is open.
pub(crate) fn permission_target(
    ctx: &AppCtx,
    chat: &str,
    ask: &opencode_client::CodePermission,
) -> (CodeTarget, PermissionId) {
    (
        CodeTarget {
            owner: ctx.code.owner.peek().clone(),
            chat: CodeChatId(chat.to_owned()),
            session: OpenCodeSessionId(ask.session_id.clone()),
        },
        PermissionId(ask.id.clone()),
    )
}

pub(crate) fn answer_code_permission(
    ctx: &AppCtx,
    target: CodeTarget,
    id: PermissionId,
    decision: CodeDecision,
) {
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    if !is_current(&ctx.code.owner.peek(), &target.owner) {
        return;
    }
    let key = super::PermissionKey {
        chat: target.chat.0,
        session_id: target.session.0,
        id: id.0,
    };
    let mut queue = ctx.code.permissions;
    let Some(index) = queue
        .peek()
        .iter()
        .position(|(chat, ask)| key.matches(chat, ask))
    else {
        return;
    };
    let (_, original) = queue.write().remove(index);
    // A partial stream event cannot be retried or suppress a later, routable ask.
    if key.session_id.trim().is_empty() || key.chat.trim().is_empty() || key.id.trim().is_empty() {
        show_toast(ctx, "Permission reply failed: missing request details");
        return;
    }
    ctx.code.answered.clone().write().insert(key.clone());
    let attempt = {
        let mut requests = ctx.code.requests;
        let mut state = requests.write();
        let next = state.permission_attempt.next();
        state.permission_attempt = next;
        state.pending_answers.insert(key.clone(), next);
        next
    };

    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let current = || ctx.code.requests.peek().pending_answers.get(&key) == Some(&attempt);
        let result = client
            .reply_permission(&key.chat, &key.session_id, &key.id, decision.as_wire())
            .await;
        if !current() {
            return;
        }
        let retry = match result {
            Ok(())
            | Err(CodeError::Status {
                status: 404 | 410, ..
            }) => None,
            Err(error) => {
                show_toast(&ctx, format!("Permission reply failed: {error}"));
                // The aggregate skips live streams. Only the target container
                // can confirm this ask, and a failed read proves no expiry.
                match client.permissions(&key.chat).await {
                    Ok(pending) => pending
                        .into_iter()
                        .find(|p| p.id == key.id && p.session_id == key.session_id),
                    Err(_) => Some(original),
                }
            }
        };
        if !current() {
            return;
        }
        ctx.code
            .requests
            .clone()
            .write()
            .pending_answers
            .remove(&key);
        if let Some(ask) = retry {
            ctx.code.answered.clone().write().remove(&key);
            queue.write().push((key.chat, ask));
        }
    });
}
