//! Goose session navigation, listing, drafts and prompt delivery.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use goose_acp_client::{
    AcpClient, AcpError, MessageChunk, SessionInfo, SessionKind, SessionListResponse, SessionQuery,
};
use serde_json::Value;

use super::permissions::{abandon_pending_permissions, answer_pending_permissions};
use crate::state::ownership::{GooseSessionId, Owner, RequestId};
use crate::state::{
    connection, mark_gap, show_toast, AppCtx, ChatItem, ChatState, ConfigRequests, ReplayStatus,
    Screen,
};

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
pub(crate) struct SessionListRequest {
    /// Which fetch this is. Compared against `chats.session_list_generation` when the
    /// response arrives; a mismatch means a later one has claimed the list.
    pub(crate) generation: u64,
    /// The next page of the list on screen, rather than a new list.
    more: bool,
    /// The filters that went out, kept because the cursor in the response is
    /// only meaningful beside them.
    query: SessionQuery,
}

impl SessionListRequest {
    /// Claim the list for a new request: one generation past `epoch`, which
    /// the caller writes back before it awaits anything.
    pub(crate) const fn claim(epoch: u64, more: bool, query: SessionQuery) -> Self {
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
    pub(crate) fn apply_if_current(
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
    let mut sessions = ctx.chats.sessions;
    let mut next = ctx.chats.sessions_next;
    let mut loading = ctx.chats.sessions_loading;
    let mut epoch = ctx.chats.session_list_generation;

    // `more` with no next page is not a re-fetch of page one: the list is
    // already whole, so there is nothing to ask for.
    let query = if more {
        let Some(query) = next.peek().clone() else {
            return;
        };
        query
    } else {
        SessionQuery::new(&SessionKind::ALL, Some(&ctx.chats.sessions_query.peek()))
    };

    // Claim the list. Whatever was already in flight is a previous fetch from
    // this moment on, and finds that out where it lands.
    let fetch = SessionListRequest::claim(*epoch.peek(), more, query);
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
            if !fetch.apply_if_current(latest, page, &mut list, &mut next_page) {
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
    let mut current = ctx.chats.sessions_query;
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
    // [`SessionListRequest`]'s generation, which the refresh below takes out.
    let mut next = ctx.chats.sessions_next;
    next.set(None);

    refresh_sessions(ctx, false).await;
}

/// Whether a search box's new contents describe a different request.
///
/// Trimmed on both sides because `SessionQuery::new` trims too, and the server
/// before it: a half-typed word with a trailing space is the same search as
/// the word, and re-fetching for the space would throw away the list you are
/// reading and scroll it back to the top.
pub(crate) fn search_changed(current: &str, next: &str) -> bool {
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
        let mut sessions = (self.chats.sessions)();
        if self.chats.sessions_query.read().trim().is_empty() {
            for (id, draft) in self.chats.draft_sessions.read().iter() {
                let visible = draft.keep_empty
                    || self.chats.chat_drafts.read().contains_key(id)
                    || (self.chats.chat.read().session_id.as_ref() == Some(id)
                        && (!self.chats.chat_draft.read().is_empty()
                            || !self.chats.attachments.read().is_empty()));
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
        let mut drafts = self.chats.chat_drafts;
        let mut drafts = drafts.write();
        let mut composer = self.chats.chat_draft;
        let mut text = composer.write();
        let mut tray = self.chats.attachments;
        let mut files = tray.write();
        // The preview still belongs to its recovery. Only independently
        // picked files should come back with the user's current text.
        let preview = UnsentPrompt::take_preview(&mut self.chats.unsent_prompts.clone().write());
        files.drain(..preview);
        if let Some(previous) = self
            .chats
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
        self.chats.session_creations.peek().get(session_id).copied()
    }

    // A successful delete or a new creation bearing the same ID retires
    // every pending recovery for the previous chat.
    fn forget_session(&self, session_id: &str) {
        self.chats
            .session_creations
            .clone()
            .write()
            .remove(session_id);
        self.chats.goose_turns.clone().write().remove(session_id);
        self.chats.draft_sessions.clone().write().remove(session_id);
        self.chats.chat_drafts.clone().write().remove(session_id);
        crate::attach::retire_goose_picks(self, session_id);
        self.chats
            .unsent_prompts
            .clone()
            .write()
            .retain(|entry| entry.session_id != session_id);
        self.chats
            .sessions
            .clone()
            .write()
            .retain(|row| row.session_id != session_id);
        self.chats
            .running_sessions
            .clone()
            .write()
            .remove(session_id);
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
            ctx.chats.chat.clone().set(ChatState::default());
            ctx.chats.chat_draft.clone().write().clear();
            ctx.chats.attachments.clone().write().clear();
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

    if let Some(draft) = ctx.chats.draft_sessions.clone().write().get_mut(session_id) {
        title.clone_into(&mut draft.title);
    }
    let mut sessions = ctx.chats.sessions;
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
    let mut chat = ctx.chats.chat;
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
    let mut chat = ctx.chats.chat;
    let mut usage = ctx.chats.usage;
    let cwd = info.cwd.clone().unwrap_or_else(|| "/".to_string());
    let running = ctx.chats.running_sessions.peek().contains(&info.session_id);

    let (same_session, worth_keeping) = {
        let current = ctx.chats.chat.peek();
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
        let current = ctx.chats.chat.peek();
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
    let load = ctx.chats.config_requests.peek().session;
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
        if !ctx.owns_goose(&owner) || ctx.chats.config_requests.peek().session != load {
            return;
        }
        let Some(client) = ctx.client.peek().clone() else {
            let mut chat = ctx.chats.chat;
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
        connection::drain_replay(&ctx, &owner).await;
        if !ctx.owns_goose(&owner) {
            return;
        }
        #[cfg(debug_assertions)]
        crate::timing::replay_resolved("session/load", t, returned);
        if session.is_open(&ctx) && ctx.chats.config_requests.peek().session == load {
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
    let request = ctx.chats.chat_start_request.peek().next();
    ctx.chats.chat_start_request.clone().set(request);
    request
}

enum ChatStart {
    Blank,
    Draft { text: String, meta: Value },
}

/// A new chat starts empty even when another chat's composer holds a draft.
pub(crate) fn start_chat(ctx: &AppCtx) {
    create_session(ctx, ChatStart::Blank);
}

/// Pass Recipe metadata to Goose with creation. Prepared text remains editable.
pub(crate) fn start_chat_with_metadata(ctx: &AppCtx, text: String, meta: Value) {
    create_session(ctx, ChatStart::Draft { text, meta });
}

pub(crate) struct UnsentPrompt {
    review: Option<Receipt>,
    // Only one recovery can preview files in the live Goose tray. Its
    // files form a prefix because picks append. Removing a chip shortens
    // ownership of this prefix, even if the same bytes are picked later.
    preview_files: usize,
    pub files: Vec<crate::attach::PendingAttachment>,
    pub session_id: String,
    pub text: String,
}

impl ChatStart {
    // Prepare an offline draft only when there is no conversation to displace.
    fn recover_offline(self, ctx: &AppCtx) {
        if let Self::Draft { text, .. } = self {
            if ctx.chats.chat.peek().session_id.is_none() {
                ctx.chats.chat_draft.clone().set(text);
            }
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
        intent.recover_offline(ctx);
        return;
    }
    let request = claim_chat_navigation(ctx);
    let ctx = *ctx;
    spawn_forever(async move {
        if !ctx.owns_goose(&owner) {
            return;
        }
        let Some(client) = client else {
            show_toast(&ctx, "Not connected — reconnect in Settings");
            intent.recover_offline(&ctx);
            return;
        };
        let meta = match &intent {
            ChatStart::Draft { meta, .. } if !meta.is_null() => Some(meta),
            _ => None,
        };
        let result = client.session_new_with(&working_dir, meta).await;
        if !ctx.owns_goose(&owner) {
            return;
        }
        let resp = match result {
            Ok(resp) if !resp.session_id.trim().is_empty() => resp,
            invalid => {
                let reason = invalid
                    .err()
                    .map_or_else(|| "missing session ID".to_owned(), |e| e.to_string());
                show_toast(&ctx, format!("Failed to create session: {reason}"));
                return;
            }
        };
        let session = GooseSessionId(resp.session_id);
        ctx.forget_session(&session.0);
        ctx.chats
            .session_creations
            .clone()
            .write()
            .insert(session.0.clone(), request);
        let open = *ctx.chats.chat_start_request.peek() == request;
        let prepared = match intent {
            ChatStart::Draft { text, .. } if !text.is_empty() => Some(text),
            _ => None,
        };
        ctx.chats.draft_sessions.clone().write().insert(
            session.0.clone(),
            DraftSession {
                cwd: working_dir.clone(),
                title: format!("Draft · {}", session.0),
                keep_empty: prepared.is_some(),
            },
        );
        if let Some(text) = prepared {
            ctx.chats.chat_drafts.clone().write().insert(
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
            ctx.chats.config_requests.clone().write().retire();
            ctx.chats.config_options.clone().set(resp.config_options);
            ctx.switch_chat_draft(&session.0);
            ctx.chats.chat.clone().set(ChatState {
                session_id: Some(session.0),
                cwd: working_dir,
                title: "New chat".to_owned(),
                ..ChatState::default()
            });
            ctx.chats.usage.clone().set(None);
            if open {
                ctx.screen.clone().set(Screen::Chat);
            }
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
                .chats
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
    pub(super) recovery: Option<UnsentPrompt>,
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
    pub(super) fn check_file(&mut self, load: ReplayId, index: usize, chunk: &MessageChunk) {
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
        UnsentPrompt::take_preview(&mut self.chats.unsent_prompts.clone().write());
        self.chats.attachments.clone().write().clear();
    }

    pub(crate) fn removed_goose_file(&self, index: usize) {
        if let Some(item) = self
            .chats
            .unsent_prompts
            .clone()
            .write()
            .iter_mut()
            .find(|item| index < item.preview_files)
        {
            item.preview_files -= 1;
        }
    }

    pub(crate) fn restore_unsent_message(&self, session_id: &str) {
        if self.chats.chat.peek().session_id.as_deref() != Some(session_id) {
            return;
        }
        let mut composer = self.chats.chat_draft;
        let mut entries = self.chats.unsent_prompts;
        let mut entries = entries.write();
        let Some(index) = entries
            .iter()
            .position(|item| item.session_id == session_id)
        else {
            return;
        };
        {
            // A preview belongs to its own recovery, even if we are
            // restoring a different one. Park only independent picks.
            let preview = UnsentPrompt::take_preview(&mut entries);
            let mut tray = self.chats.attachments;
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
    pub(crate) fn interrupt_turns(&self) {
        let mut chat = self.chats.chat;
        let mut chat = chat.write();
        if chat.loading() || chat.running {
            chat.replay = Some(ReplayStatus::Incomplete);
        }
        for turn in self.chats.goose_turns.clone().write().values_mut() {
            if turn.delivery == Delivery::Pending {
                turn.delivery = Delivery::Unknown;
            }
        }
    }

    fn finish_turn(&self, session_id: &str, delivery: Delivery) -> String {
        if self.chats.chat.peek().session_id.as_deref() == Some(session_id) {
            let mut chat = self.chats.chat;
            let mut chat = chat.write();
            chat.running = false;
            if let Some((_, state @ Delivery::Pending)) = chat.deliveries.last_mut() {
                *state = delivery;
            }
            if delivery == Delivery::Unknown {
                chat.replay = Some(ReplayStatus::Incomplete);
            }
        }
        let mut turns = self.chats.goose_turns;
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
                self.chats.unsent_prompts.clone().write().push(prompt);
                note.unwrap_or_default()
            }
            Delivery::Confirmed => {
                turns.remove(session_id);
                String::new()
            }
            Delivery::Pending | Delivery::Unknown => String::new(),
        }
    }

    pub(super) fn replay_id(&self) -> ReplayId {
        (
            *self.goose_attempt.peek(),
            self.chats.config_requests.peek().session,
        )
    }

    fn finish_replay(&self, session_id: &str, complete: bool) {
        self.chats.chat.clone().write().replay = Some(if complete {
            ReplayStatus::Complete
        } else {
            ReplayStatus::Incomplete
        });
        if !complete {
            return;
        }
        let mut entries = self.chats.unsent_prompts;
        let mut entries = entries.write();
        if let Some(turn) = self.chats.goose_turns.clone().write().get_mut(session_id) {
            if turn.delivery == Delivery::Unknown {
                if let Some(prompt) = turn.recovery.take() {
                    entries.push(prompt);
                }
            }
        }
        // A receipt can appear on a later reconnect. Keep evidence with
        // each review entry until the user reviews it or Goose returns it.
        let chat = self.chats.chat.peek();
        let load = self.replay_id();
        let mut claimed = HashSet::new();
        entries.retain_mut(|item| {
            item.session_id != session_id || !item.in_history(&chat, load, &mut claimed)
        });
    }
}

struct PromptTarget {
    owner: Owner,
    client: AcpClient,
    session: GooseSessionId,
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
    let Some(session_id) = ctx.chats.chat.peek().session_id.clone() else {
        return false;
    };
    if !ctx.chats.chat.peek().can_send() || ctx.chats.running_sessions.peek().contains(&session_id)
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
    target.send(ctx, text, files)
}

impl PromptTarget {
    fn begin_turn(&self, ctx: &AppCtx, text: String, files: &[crate::attach::PendingAttachment]) {
        if let Some(draft) = ctx
            .chats
            .draft_sessions
            .clone()
            .write()
            .get_mut(&self.session.0)
        {
            draft.keep_empty = true;
        }
        let previous_users = if self.session.is_open(ctx) {
            let chat = ctx.chats.chat.peek();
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
        let mut recoveries = ctx.chats.unsent_prompts;
        let preview = recoveries.peek().iter().position(|item| {
            item.preview_files > 0
                && item.preview_files == files.len()
                && item.session_id == self.session.0
                && item.text.trim() == text.trim()
                && item.files == files
        });
        if let Some(index) = preview {
            recoveries.write().remove(index);
        }
        ctx.chats.goose_turns.clone().write().insert(
            self.session.0.clone(),
            GooseTurn {
                stop_target: Rc::new(StopTarget {
                    owner: self.owner.clone(),
                    session: self.session.clone(),
                }),
                delivery: Delivery::Pending,
                stop_requested: false,
                recovery: Some(UnsentPrompt {
                    session_id: self.session.0.clone(),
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

    fn send(self, ctx: &AppCtx, text: String, files: &[crate::attach::PendingAttachment]) -> bool {
        let blocks = crate::attach::goose_blocks(&text, files);
        if blocks.is_empty() {
            return false;
        }
        self.begin_turn(ctx, text.clone(), files);
        if self.session.is_open(ctx) {
            let mut chat = ctx.chats.chat;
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
        let mut running_sessions = ctx.chats.running_sessions;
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
                ctx.chats.draft_sessions.clone().write().remove(&session_id);
            }
            ctx.chats
                .running_sessions
                .clone()
                .write()
                .remove(&session_id);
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

            if ctx.chats.chat.peek().session_id.as_deref() != Some(&session_id) {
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
    let Some(session_id) = ctx.chats.chat.peek().session_id.clone() else {
        return;
    };
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    if let Some(turn) = ctx.chats.goose_turns.clone().write().get_mut(&session_id) {
        if turn.delivery != Delivery::Pending || turn.stop_requested {
            return;
        }
        turn.stop_requested = true;
    }
    answer_pending_permissions(ctx, &session_id);
    client.cancel(&session_id);
}

pub(crate) async fn reload_chat(ctx: &AppCtx, session_id: String, cwd: String) {
    let Some(client) = ctx.client.peek().clone() else {
        return;
    };
    let mut chat = ctx.chats.chat;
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
    let load = ctx.chats.config_requests.peek().session;
    let result = client.session_load(&session_id, &cwd).await;
    #[cfg(debug_assertions)]
    let returned = crate::timing::start();
    connection::drain_replay(ctx, &owner).await;
    if !ctx.owns_goose(&owner) {
        return;
    }
    #[cfg(debug_assertions)]
    crate::timing::replay_resolved("session/load.reload", t, returned);
    if chat.peek().session_id.as_deref() == Some(session_id.as_str())
        && ctx.chats.config_requests.peek().session == load
    {
        ctx.finish_replay(&session_id, result.is_ok());
        match result {
            Ok(raw) => ConfigRequests::apply_load(ctx, config_revision, &raw),
            Err(e) => show_toast(ctx, format!("Failed to reload session: {e}")),
        }
    }
}
