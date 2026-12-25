//! Open and manage Code chats and the turns sent to their captured targets.

use std::collections::{HashMap, HashSet};

use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use opencode_client::{ChatMeta, CodeClient, CodeError, MessageWithParts, ModelRef, PromptPart};

use super::cache::{update_cache, write_cache};
use super::catalogue::{refresh_code_agents, resolve_default_model};
use super::events::{apply_history, catch_up_permissions, load_history, stream_events};
use super::review::{fetch_diff, marks_to_view, refresh_pulls, DiffState, PullsState};
use super::target::{CodeChatId, CodeTarget, OpenCodeSessionId};
use super::{refresh_code_chats, spawn_code, CodeChatState, CodeScreen, Creation, StreamKey};
use crate::attach::{self, AttachTarget, PendingAttachment};
use crate::state::ownership::{is_current, Owner, RequestId};
use crate::state::{show_toast, AppCtx, ChatItem};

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
    let mut epoch = ctx.code.code_chat_generation;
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
    screen.set(CodeScreen::ChatDetail);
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
    StreamKey::begin(ctx, CodeChatId(meta.id))
}

// A reconnect reports the last submitted turn. The model sheet and the
// mode sheet can each have an independent, more recent local selection.
pub(super) fn apply_session_choices(
    chat: &mut CodeChatState,
    session: &opencode_client::SessionMeta,
) {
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
pub(super) async fn attach_chat(ctx: &AppCtx, key: StreamKey) {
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
    recover(ctx);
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
/// a tray of its own ([`super::Ctx::new_attachments`]), and these
/// have to be lifted out of it before the create, because by the time the
/// prompt goes out the screen has been replaced by the chat it made. The tray
/// is emptied here rather than by the composer, so a create that fails leaves
/// the photos where the reader can still see them.
pub(crate) fn new_code_chat(
    ctx: &AppCtx,
    attempt: RequestId,
    spec: NewCodeChatSpec,
    files: Vec<PendingAttachment>,
) {
    let Some(client) = ctx.code.client.peek().clone() else {
        show_toast(ctx, "Code server not connected — check Settings");
        return;
    };
    if let Err(error) = ModelRef::parse(spec.model.as_deref()) {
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
                e @ CodeError::Status {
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

fn recover(ctx: &AppCtx) {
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
        epoch: *ctx.code.code_chat_generation.peek(),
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
            ctx.code.diff.clone().write().status = super::review::DiffStatus::Initial;
        }
    }

    // Opening another chat only changes the visible screen. The prompt still
    // belongs to the target captured by this turn.
    async fn bind_session(
        &mut self,
        ctx: &AppCtx,
        client: &CodeClient,
        target: &CodeTarget,
    ) -> bool {
        if *ctx.code.code_chat_generation.peek() != self.epoch {
            return true;
        }
        ctx.code.chat.clone().write().session_id = Some(target.session.0.clone());
        if !self.needs_follow {
            return true;
        }
        let key = StreamKey::begin(ctx, self.chat.clone());
        load_history(ctx, client, &key, &target.session.0).await;
        if !self.current(ctx) {
            return false;
        }
        if key.current(ctx) && target.selected(ctx, self.id) {
            let mut chat = ctx.code.chat;
            let mut c = chat.write();
            c.loading = false;
            c.waking = false;
            c.turn_in_progress = true;
            c.needs_follow = false;
            self.known_messages = c.history_loaded.then(|| c.roles.keys().cloned().collect());
            drop(c);
            follow_chat(ctx, client, key);
        }
        true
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
        if !self.bind_session(ctx, &client, &target).await {
            return;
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
        if ctx.code.chat.peek().turn_id == self.id
            && *ctx.code.code_chat_generation.peek() == self.epoch
        {
            let mut chat = ctx.code.chat;
            let mut c = chat.write();
            c.turn_in_progress = false;
            c.loading = false;
            c.waking = false;
            c.remove_optimistic_item();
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

impl CodeChatState {
    fn remove_optimistic_item(&mut self) {
        let Some(index) = self.optimistic_index.take() else {
            return;
        };
        self.items.remove(index);
        self.marks.retain(|(i, _)| *i != index);
        for (i, _) in &mut self.marks {
            if *i > index {
                *i -= 1;
            }
        }
        self.part_index.retain(|_, i| *i != index);
        for i in self.part_index.values_mut() {
            if *i > index {
                *i -= 1;
            }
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
    let epoch = *ctx.code.code_chat_generation.peek();
    drop(c);
    let Some(client) = ctx.code.client.peek().clone() else {
        return;
    };
    let ctx = *ctx;
    spawn_code(&ctx, async move {
        let result = client.abort(&target.chat.0, &target.session.0).await;
        if *ctx.code.code_chat_generation.peek() != epoch || !target.selected(&ctx, turn) {
            return;
        }
        if let Err(e) = result {
            show_toast(&ctx, format!("Stop failed: {e}"));
        } else {
            ctx.code.chat.clone().write().turn_in_progress = false;
        }
    });
}
