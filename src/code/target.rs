//! Typed Code chat and session targets, including permission decisions.

use dioxus::prelude::{ReadableExt as _, WritableExt as _};
use opencode_client::{CodeClient, CodeError};

use super::spawn_code;
use crate::state::ownership::{is_current, Owner, RequestId};
use crate::state::{show_toast, AppCtx};

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct CodeChatId(pub(super) String);
#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct OpenCodeSessionId(pub(super) String);
#[derive(Clone)]
pub(crate) struct PermissionId(String);

#[derive(Clone)]
pub(crate) struct CodeTarget {
    pub(super) owner: Owner,
    pub(super) chat: CodeChatId,
    pub(super) session: OpenCodeSessionId,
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

    pub(super) fn selected(&self, ctx: &AppCtx, turn: RequestId) -> bool {
        self.matches_chat(ctx) && ctx.code.chat.peek().turn_id == turn
    }

    pub(super) fn matches_chat(&self, ctx: &AppCtx) -> bool {
        let c = ctx.code.chat.peek();
        is_current(&ctx.code.owner.peek(), &self.owner)
            && c.chat_id.as_ref() == Some(&self.chat.0)
            && c.session_id.as_ref() == Some(&self.session.0)
    }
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
