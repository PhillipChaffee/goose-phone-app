//! Goose permission requests, their recorded outcomes, and owner-checked replies.

use std::rc::Rc;

use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use goose_acp_client::{AcpError, DisconnectCause, PermissionRequest, PermissionToken};
use serde_json::Value;

use crate::ask_journal::{self, JournalKey};
use crate::state::ownership::{self, GooseSessionId, Owner};
use crate::state::{now_secs, show_toast, AppCtx};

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
    let chat = ctx.chats.chat.peek();
    let session_title = if chat.session_id.as_deref() == Some(request.session_id.as_str()) {
        chat.title.clone()
    } else {
        ctx.chats
            .sessions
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

/// Use the same write tracking as a manual decision. All cancellations
/// must enter the socket FIFO before Stop queues its session/cancel.
pub(crate) fn answer_pending_permissions(ctx: &AppCtx, session_id: &str) {
    let targets: Vec<_> = ctx
        .chats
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
pub(crate) fn abandon_pending_permissions(ctx: &AppCtx, session_id: &str) {
    let mut permission = ctx.chats.goose_pending_permissions;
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
            token: ctx.chats.permission_tokens.read().get(request_id).cloned(),
            request_id: request_id.clone(),
        }
    }
}

fn permission_keys(ctx: &AppCtx, request_id: &Value) -> Rc<[JournalKey]> {
    ctx.chats
        .goose_pending_permissions
        .peek()
        .iter()
        .filter(|request| request.request_id == *request_id)
        .map(|request| ctx.journal_key(&request.session_id, request.tool_call.tool_call_id.clone()))
        .collect()
}

/// A server withdrawal is definitive. A local write confirms only that
/// the response left this client, never that the tool ran.
pub(crate) fn finish_permission(ctx: &AppCtx, request_id: &Value, result: &Result<(), AcpError>) {
    ctx.chats
        .permission_tokens
        .clone()
        .write()
        .remove(request_id);
    let keys = ctx
        .chats
        .permission_writes
        .clone()
        .write()
        .remove(request_id)
        .unwrap_or_else(|| permission_keys(ctx, request_id));
    ctx.chats
        .goose_pending_permissions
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
    if ctx.chats.permission_tokens.peek().get(id) != target.token.as_ref()
        || ctx.chats.permission_writes.peek().contains_key(id)
        || !ctx
            .chats
            .goose_pending_permissions
            .peek()
            .iter()
            .any(|req| {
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
    ctx.chats
        .permission_writes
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
                .chats
                .permission_writes
                .peek()
                .get(&id)
                .is_some_and(|current| Rc::ptr_eq(current, &keys))
        {
            finish_permission(&ctx, &id, &result);
        }
    });
}

/// Record an ask before showing it so an interrupted decision is visible after restart.
pub(crate) fn receive_permission(
    ctx: &AppCtx,
    request: PermissionRequest,
    token: Option<PermissionToken>,
) {
    let record = ask_record(ctx, &request);
    ctx.update_journal(|entries| ask_journal::note(entries, record, now_secs()));
    if let Some(token) = token {
        ctx.chats
            .permission_tokens
            .clone()
            .write()
            .insert(request.request_id.clone(), token);
    }
    ctx.chats
        .goose_pending_permissions
        .clone()
        .write()
        .push(request);
}

pub(crate) fn clear_after_disconnect(ctx: &AppCtx, cause: DisconnectCause) {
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
    ctx.chats.goose_pending_permissions.clone().write().clear();
    ctx.chats.permission_tokens.clone().write().clear();
    ctx.chats.permission_writes.clone().write().clear();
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
}
