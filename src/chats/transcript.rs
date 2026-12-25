//! Fold Goose session updates into the displayed transcript.

use dioxus::prelude::{ReadableExt as _, Signal, WritableExt as _};
use goose_acp_client::{MessageChunk, SessionUpdate, ToolCallUpdate};

use crate::state::{apply_config_update, mark_gap, AppCtx, ChatItem, ChatState};

pub(crate) fn apply_update(ctx: &AppCtx, session_id: &str, update: SessionUpdate) {
    // Above the match, so the mark is "a frame for this session reached the
    // fold" rather than "a frame of a shape this arm happens to handle".
    // Silent unless a `session/load` for this same session is in flight.
    #[cfg(debug_assertions)]
    let report_fold = crate::timing::replay_frame(session_id);

    let mut chat = ctx.chats.chat;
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
                    .chats
                    .goose_turns
                    .clone()
                    .write()
                    .get_mut(session_id)
                    .and_then(|turn| turn.recovery.as_mut())
                {
                    prompt.check_file(load, index, &chunk);
                }
                for prompt in ctx
                    .chats
                    .unsent_prompts
                    .clone()
                    .write()
                    .iter_mut()
                    .filter(|item| item.session_id == session_id)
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
                let mut sessions = ctx.chats.sessions;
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

#[cfg(test)]
mod tests;
