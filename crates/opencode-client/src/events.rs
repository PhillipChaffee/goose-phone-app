//! Server-sent events for one Code chat.

use crate::{require_id, CodeClient, CodeError, CodePermission, MessageInfo, Part};
use futures_util::StreamExt as _;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::mpsc;

/// Events off a chat's SSE stream, pre-dispatched on the `type` tag.
/// Unknown kinds are preserved so new server events degrade gracefully.
#[derive(Clone, Debug)]
pub enum CodeEvent {
    /// The wire's `message.updated`: a message record was written or changed.
    /// Its parts hang off this record, so this event is what gives them
    /// somewhere to attach to.
    MessageUpdated {
        /// The record as the server now holds it. One that cannot be decoded
        /// stays inside this event as an empty record — the write itself is
        /// the news, so the event must survive an unreadable body.
        info: MessageInfo,
    },
    /// The wire's `message.part.updated`: one part now stands as `part` says.
    PartUpdated {
        /// The part as the server now holds it; one that cannot be decoded
        /// degrades to an empty part rather than a different kind of event.
        part: Part,
        /// Just the text appended by this update, when the server names an
        /// increment at all; absent means `part` is the whole content.
        delta: Option<String>,
    },
    /// An ask the chat's server has parked — the wire's `permission.asked` or
    /// `permission.updated`, and only those payloads that name an id.
    PermissionAsked(CodePermission),
    /// The wire's `permission.replied`: an ask was answered from somewhere
    /// this device is not, so it must not stay open.
    PermissionReplied {
        /// The answered ask's id, read from the wire's `permissionID` with
        /// `id` as the other spelling in the wild; an empty name closes
        /// nothing.
        id: String,
    },
    /// The wire's `session.idle`: the session has no turn in flight.
    SessionIdle {
        /// The wire's `sessionID`.
        session_id: String,
    },
    /// The wire's `session.status` payload, kept whole — its shape follows
    /// the status it carries.
    SessionStatus(Value),
    /// The wire's `server.connected`: the hello a fresh stream opens with.
    Connected,
    /// Any event this client has no case for, named and kept intact so the
    /// wire can grow without the fold losing its balance.
    Unknown {
        /// The wire's `type`, verbatim — an event carrying none reads as "".
        tag: String,
        /// The payload, kept whole for diagnosis rather than discarded.
        raw: Value,
    },
    /// The stream ended (network drop, chat spin-down, gateway restart).
    Disconnected {
        /// What ended it — the transport error's message, or a plain phrase
        /// when the server closed the stream cleanly.
        reason: String,
    },
}

pub(super) fn dispatch_event(raw: Value) -> CodeEvent {
    // Gateway `/global/event` wraps payloads as {directory, payload}; the
    // per-chat `/event` sends them bare. Accept both.
    let evt = raw.get("payload").cloned().unwrap_or(raw);
    let tag = evt
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let props = evt.get("properties").cloned().unwrap_or(Value::Null);
    match tag.as_str() {
        "server.connected" => CodeEvent::Connected,
        "server.heartbeat" => CodeEvent::Unknown {
            tag,
            raw: Value::Null,
        },
        "message.updated" => {
            let info = props
                .get("info")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            CodeEvent::MessageUpdated { info }
        }
        "message.part.updated" => {
            let part = props
                .get("part")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let delta = props
                .get("delta")
                .and_then(Value::as_str)
                .map(str::to_string);
            CodeEvent::PartUpdated { part, delta }
        }
        "permission.updated" | "permission.asked" => {
            match serde_json::from_value::<CodePermission>(props.clone()) {
                Ok(p) if !p.id.is_empty() => CodeEvent::PermissionAsked(p),
                _ => CodeEvent::Unknown { tag, raw: props },
            }
        }
        "permission.replied" => CodeEvent::PermissionReplied {
            id: props
                .get("permissionID")
                .or_else(|| props.get("id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        },
        "session.idle" => CodeEvent::SessionIdle {
            session_id: props
                .get("sessionID")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        },
        "session.status" => CodeEvent::SessionStatus(props),
        _ => CodeEvent::Unknown { tag, raw: evt },
    }
}

impl CodeClient {
    /// Attach to a chat's SSE stream. Events (including a final
    /// [`CodeEvent::Disconnected`]) arrive on the returned receiver; drop it
    /// to detach. Reconnection policy belongs to the caller.
    #[must_use]
    pub fn events(&self, chat_id: &str) -> mpsc::Receiver<CodeEvent> {
        let (tx, rx) = mpsc::channel(256);
        let this = self.clone();
        let chat_id = chat_id.to_string();
        tokio::spawn(async move {
            let reason = match this.stream_events(&chat_id, &tx).await {
                Ok(()) => "stream ended".to_string(),
                Err(e) => e.to_string(),
            };
            let _ = tx.send(CodeEvent::Disconnected { reason }).await;
        });
        rx
    }

    async fn stream_events(
        &self,
        chat_id: &str,
        tx: &mpsc::Sender<CodeEvent>,
    ) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        // No overall timeout on the SSE request: heartbeats every ~10s keep
        // it alive; a silent dead stream is caught by the read inactivity
        // window below.
        let resp = self
            .http
            .get(format!(
                "{}{}",
                self.base,
                Self::chat_path(chat_id, "/event")
            ))
            .basic_auth("opencode", Some(&self.password))
            .timeout(Duration::from_hours(24))
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(CodeError::Status { status, body });
        }
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        loop {
            let chunk = tokio::time::timeout(Duration::from_secs(60), stream.next()).await;
            let eof = match chunk {
                Err(_) => return Err(CodeError::Other("stream silent for 60s".into())),
                Ok(None) => true,
                Ok(Some(c)) => {
                    buf.extend_from_slice(&c?);
                    false
                }
            };
            while let Some(frame) = take_event_frame(&mut buf, eof) {
                if let Some(evt) = parse_sse_frame(&frame) {
                    if tx.send(evt).await.is_err() {
                        return Ok(()); // receiver dropped — detach
                    }
                }
            }
            if eof {
                return Ok(());
            }
        }
    }
}

/// A blank line ends a frame. A trailing CR may be half of CRLF until EOF,
/// where it counts as a line ending but a missing blank line stays missing.
pub(super) fn take_event_frame(buffer: &mut Vec<u8>, eof: bool) -> Option<Vec<u8>> {
    let mut start = 0;
    while start < buffer.len() {
        let line = &buffer[start..];
        let end = line
            .iter()
            .position(|&byte| matches!(byte, b'\r' | b'\n'))?;
        let width = match &line[end..] {
            [b'\r', b'\n', ..] => 2,
            [b'\r'] if !eof => return None,
            _ => 1,
        };
        start += end + width;
        if end == 0 {
            return Some(buffer.drain(..start).collect());
        }
    }
    None
}

/// Parse one SSE frame: concatenated `data:` lines → JSON → [`CodeEvent`].
pub(super) fn parse_sse_frame(frame: &[u8]) -> Option<CodeEvent> {
    let text = String::from_utf8_lossy(frame);
    let mut data = String::new();
    for line in text.split(['\r', '\n']) {
        if let Some(rest) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest.trim_start());
        }
    }
    if data.is_empty() {
        return None;
    }
    let raw: Value = serde_json::from_str(&data).ok()?;
    let evt = dispatch_event(raw);
    // Heartbeats parse as Unknown with a null payload — drop them here.
    if matches!(&evt, CodeEvent::Unknown { tag, raw } if tag == "server.heartbeat" && raw.is_null())
    {
        return None;
    }
    Some(evt)
}

#[cfg(test)]
mod frame_tests;
