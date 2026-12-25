//! Apply server history and live events to the current Code chat.

use std::collections::HashMap;
use std::time::Duration;

use dioxus::prelude::*;
use opencode_client::{CodeClient, CodeEvent, CodePermission, MessageWithParts, Part};
use serde_json::Value;

use super::cache::write_cache;
use super::chat_lifecycle::{attach_chat, check_delivery};
use super::review::fetch_diff;
use super::{spawn_code, CodeChatState, PermissionKey, StreamKey};
use crate::state::{show_toast, AppCtx, ChatItem, Tab};

/// Replace the transcript with the server's history. Returns false when a
/// different chat was opened while the fetch was in flight, meaning the
/// caller must stop touching this chat's state.
pub(super) async fn load_history(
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
            check_delivery(ctx, &msgs);
        }
        Err(e) => show_toast(ctx, format!("History load failed: {e}")),
    }
    true
}

pub(super) fn apply_history(ctx: &AppCtx, msgs: &[MessageWithParts]) {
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
pub(super) async fn catch_up_permissions(ctx: &AppCtx, client: &CodeClient, key: &StreamKey) {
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
pub(super) async fn stream_events(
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
            CodeEvent::SessionIdle { session_id } => finish_session(ctx, &session_id),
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

fn finish_session(ctx: &AppCtx, session_id: &str) {
    let mut chat = ctx.code.chat;
    if chat.peek().session_id.as_deref() != Some(session_id) {
        return;
    }
    chat.write().turn_in_progress = false;
    write_cache(ctx);
    // A finished turn is the one moment the diff is known to
    // have moved, and until now the only fetch was on chat
    // open — so the chip's `+N −M` was whatever the tree
    // looked like before anything was said to it, for the
    // whole life of the screen. Free, because the container
    // has just answered a turn and is as awake as it gets.
    fetch_diff(ctx, false);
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
pub(super) struct GapSink<'a> {
    pub(super) marks: &'a mut Vec<(usize, i64)>,
    pub(super) last_at: &'a mut i64,
}

/// The single folding rule for both history and live updates:
///   - known part id + delta  -> append the delta
///   - known part id, no delta -> replace with the full snapshot
///   - new part id            -> new transcript item
pub(super) fn fold_part_into(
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

/// Deltas extend the current part; a complete snapshot replaces its text.
fn apply_text(text: &mut String, full: &str, delta: Option<&str>) {
    if let Some(delta) = delta {
        text.push_str(delta);
    } else {
        full.clone_into(text);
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
    let full = part.text.as_deref().unwrap_or_default();
    if let Some(&idx) = part_index.get(&part.id) {
        if let Some(
            ChatItem::Assistant { text, .. }
            | ChatItem::Thought { text, .. }
            | ChatItem::User { text, .. },
        ) = items.get_mut(idx)
        {
            apply_text(text, full, delta);
        }
        return;
    }
    if full.is_empty() && delta.is_none() {
        return;
    }
    let text = if full.is_empty() {
        delta.unwrap_or_default().to_string()
    } else {
        full.to_owned()
    };
    // The prompt goes into the transcript the moment it is sent, so the
    // bubble does not wait on a round trip. The server then streams the same
    // message back as a part of its own, and with nothing matching the two up
    // every code session opened with the task written out twice. Adopt the
    // optimistic bubble instead: it is always the last item, and its text is
    // exactly what was sent.
    if let ("user", Some((item, preceding))) = (role, items.split_last_mut()) {
        let idx = preceding.len();
        let bound = part_index.values().any(|&i| i == idx);
        match item {
            ChatItem::User { text: t, .. } if *t == text && !bound => {
                part_index.insert(part.id.clone(), idx);
                return;
            }
            // A bubble that exists only because this message's
            // attachments were folded before its text: fill it in rather
            // than opening a second bubble underneath it.
            ChatItem::User {
                text: t,
                attachments,
            } if t.is_empty() && !attachments.is_empty() => {
                *t = text;
                part_index.insert(part.id.clone(), idx);
                return;
            }
            _ => {}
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

#[cfg(test)]
mod tests;
