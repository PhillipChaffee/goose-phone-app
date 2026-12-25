//! Dispatch incoming JSON-RPC replies, agent requests and notifications.

use std::collections::HashMap;

use futures_util::SinkExt as _;
use serde_json::{json, Value};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;

use super::EventTx;
use crate::error::AcpError;
use crate::types::{AcpEvent, PermissionRequest, SessionUpdate};

pub(super) async fn handle_incoming<S>(
    value: Value,
    pending: &mut HashMap<u64, oneshot::Sender<Result<Value, AcpError>>>,
    event_tx: &EventTx,
    sink: &mut S,
) where
    S: futures_util::Sink<Message> + Unpin,
{
    let method = value.get("method").and_then(Value::as_str);
    let id = value.get("id").cloned();

    match (method, id) {
        // Response to one of our requests.
        (None, Some(id)) => complete_request(&value, &id, pending),
        // Request from the agent — must be answered.
        (Some(method), Some(id)) => answer_agent_request(method, id, &value, event_tx, sink).await,
        // Notification from the agent.
        (Some(method), None) => forward_notification(method, &value, event_tx).await,
        (None, None) => {}
    }
}

/// Resolve the caller waiting on this JSON-RPC id, if it is still waiting.
fn complete_request(
    value: &Value,
    id: &Value,
    pending: &mut HashMap<u64, oneshot::Sender<Result<Value, AcpError>>>,
) {
    let Some(id) = id.as_u64() else { return };
    let Some(reply) = pending.remove(&id) else {
        return;
    };
    let result = if let Some(error) = value.get("error") {
        Err(AcpError::Rpc {
            code: error.get("code").and_then(Value::as_i64).unwrap_or(-32603),
            message: error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown error")
                .to_string(),
            data: error.get("data").cloned(),
        })
    } else {
        value.get("result").cloned().ok_or_else(|| {
            AcpError::Transport("JSON-RPC response has no result or error".to_owned())
        })
    };
    let _ = reply.send(result);
}

fn session_id_of(params: &Value) -> String {
    params
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Answer an agent-initiated request. Permission prompts go to the UI; we
/// advertise no fs/terminal/elicitation capabilities, so anything else is out
/// of contract and is refused politely.
async fn answer_agent_request<S>(
    method: &str,
    id: Value,
    value: &Value,
    event_tx: &EventTx,
    sink: &mut S,
) where
    S: futures_util::Sink<Message> + Unpin,
{
    let (id, code, message) = if method == "session/request_permission" {
        if !(id.is_i64() || id.is_u64() || id.as_str().is_some_and(|s| !s.trim().is_empty())) {
            (
                Value::Null,
                -32600,
                "invalid permission request ID".to_owned(),
            )
        } else if let Some(request) = PermissionRequest::decode(id.clone(), &value["params"]) {
            event_tx.send(AcpEvent::Permission(request)).await;
            return;
        } else {
            (id, -32602, "invalid permission parameters".to_owned())
        }
    } else {
        (
            id,
            -32601,
            format!("method not supported by this client: {method}"),
        )
    };
    let frame = json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
    let _ = sink.send(Message::Text(frame.to_string().into())).await;
}

/// Turn an agent notification into an [`AcpEvent`]. Unknown methods are
/// ignored, as JSON-RPC requires.
async fn forward_notification(method: &str, value: &Value, event_tx: &EventTx) {
    let params = value.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "session/update" => {
            let session_id = session_id_of(&params);
            let update = params.get("update").cloned().unwrap_or(Value::Null);
            event_tx
                .send(AcpEvent::Update {
                    session_id,
                    update: SessionUpdate::from_value(update),
                })
                .await;
        }
        "_goose/unstable/session/update" => {
            let session_id = session_id_of(&params);
            let update = params.get("update").cloned().unwrap_or(Value::Null);
            event_tx
                .send(AcpEvent::GooseUpdate { session_id, update })
                .await;
        }
        "$/cancel_request" => {
            if let Some(request_id) = params.get("requestId").cloned() {
                event_tx
                    .send(AcpEvent::RequestCancelled { request_id })
                    .await;
            }
        }
        _ => {}
    }
}
