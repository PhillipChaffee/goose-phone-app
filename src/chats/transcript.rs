use dioxus::prelude::{ReadableExt as _, Signal, WritableExt as _};
use goose_acp_client::{MessageChunk, SessionUpdate, ToolCallUpdate};

use crate::state::{apply_config_update, mark_gap, AppCtx, ChatItem, ChatState};

pub(crate) fn apply_update(ctx: &AppCtx, session_id: &str, update: SessionUpdate) {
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
            check_replayed_attachment(ctx, session_id, &chunk);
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

fn check_replayed_attachment(ctx: &AppCtx, session_id: &str, chunk: &MessageChunk) {
    if !ctx.chats.chat.peek().loading() || !chunk.content.is_attachment() {
        return;
    }
    let load = ctx.replay_id();
    let current = ctx.chats.chat.peek();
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
        prompt.check_file(load, index, chunk);
    }
    for prompt in ctx
        .chats
        .unsent_prompts
        .clone()
        .write()
        .iter_mut()
        .filter(|item| item.session_id == session_id)
    {
        prompt.check_file(load, index, chunk);
    }
}

#[derive(Clone, Copy)]
enum ChunkKind {
    User,
    Assistant,
    Thought,
}

fn push_chunk(chat: &mut Signal<ChatState>, chunk: MessageChunk, kind: ChunkKind) {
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

fn push_user_attachment(chat: &mut Signal<ChatState>, block: &goose_acp_client::ContentBlock) {
    let mut record = crate::attach::from_content_block(block);
    let mut c = chat.write();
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
    contents.extend(update.contents());
    append_tool_output(output, update);
}

fn append_tool_output(output: &mut String, update: &ToolCallUpdate) {
    let text = update.content_text();
    if !text.is_empty() {
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&text);
        return;
    }
    if !output.is_empty() {
        return;
    }
    match update.raw_output.as_ref() {
        Some(serde_json::Value::String(raw)) => output.push_str(raw),
        Some(raw) if raw.is_object() || raw.is_array() => {
            *output = serde_json::to_string_pretty(raw).unwrap_or_default();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
