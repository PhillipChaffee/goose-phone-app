//! WebSocket setup, command writes, keepalives and connection teardown.

use std::collections::HashMap;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async_tls_with_config, MaybeTlsStream, WebSocketStream};

use super::dispatch::handle_incoming;
use super::{validate_transport, ws_url, Cmd, ConnectConfig, EventTx};
use crate::error::AcpError;
use crate::tls;
use crate::types::{AcpEvent, DisconnectCause};

pub(super) async fn connect(cfg: &ConnectConfig) -> Result<Socket, AcpError> {
    let url = ws_url(&cfg.base_url)?;
    validate_transport(&url, cfg.fingerprint)?;
    let mut request = url
        .into_client_request()
        .map_err(|e| AcpError::Config(e.to_string()))?;
    if !cfg.secret.is_empty() {
        let value = HeaderValue::from_str(&cfg.secret)
            .map_err(|_| AcpError::Config("secret key contains invalid characters".into()))?;
        request.headers_mut().insert("X-Secret-Key", value);
    }

    let connector = tls::build_connector(cfg.fingerprint);
    let connect = connect_async_tls_with_config(request, None, false, Some(connector));
    let (socket, _response) = tokio::time::timeout(Duration::from_secs(20), connect)
        .await
        .map_err(|_| AcpError::Timeout)?
        .map_err(|e| AcpError::Connect(describe_ws_error(&e)))?;
    Ok(socket)
}

pub(super) fn describe_ws_error(e: &tokio_tungstenite::tungstenite::Error) -> String {
    use tokio_tungstenite::tungstenite::Error as WsError;
    match e {
        WsError::Http(resp) => match resp.status().as_u16() {
            401 | 403 => "authentication failed — check the secret key".to_string(),
            code => format!("server rejected the connection (HTTP {code})"),
        },
        _ => e.to_string(),
    }
}

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// How many pings may go unanswered before the connection counts as dead. A
/// phone that moves between networks — or a NAT/VPN gateway that drops an idle
/// mapping — leaves a half-open socket: sends still "succeed" into a dead
/// connection. Any inbound frame proves liveness; silence across two ping
/// intervals means the connection is gone.
const MAX_MISSED_PONGS: u32 = 2;

/// Whether the actor keeps looping, or stops with the reason it ended.
pub(super) enum Step {
    Continue,
    Stop(DisconnectCause, String),
}

pub(super) async fn actor(
    socket: Socket,
    mut cmd_rx: mpsc::UnboundedReceiver<Cmd>,
    event_tx: EventTx,
) {
    let (mut sink, mut stream) = socket.split();
    let mut pending: HashMap<u64, oneshot::Sender<Result<Value, AcpError>>> = HashMap::new();
    let mut next_id: u64 = 1;
    let mut keepalive = tokio::time::interval(Duration::from_secs(30));
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    keepalive.reset(); // don't ping immediately

    // Pings we have sent with nothing heard back since.
    let mut unanswered_pings: u32 = 0;

    let (cause, reason) = loop {
        let step = tokio::select! {
            cmd = cmd_rx.recv() => {
                handle_command(cmd, &mut sink, &mut pending, &mut next_id).await
            }
            msg = stream.next() => {
                // Anything received — data, pong, even a ping — proves the
                // peer is still there.
                unanswered_pings = 0;
                handle_frame(msg, &mut pending, &event_tx, &mut sink).await
            }
            _ = keepalive.tick() => {
                if unanswered_pings >= MAX_MISSED_PONGS {
                    Step::Stop(
                        DisconnectCause::Transport,
                        "server stopped responding (no pong)".to_string(),
                    )
                } else if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                    Step::Stop(DisconnectCause::Transport, "keepalive failed".to_string())
                } else {
                    unanswered_pings += 1;
                    Step::Continue
                }
            }
        };
        if let Step::Stop(cause, reason) = step {
            break (cause, reason);
        }
    };

    // Release queued write receipts before a full event channel can block teardown.
    drop(cmd_rx);
    for (_, reply) in pending.drain() {
        let _ = reply.send(Err(AcpError::Closed));
    }
    event_tx
        .send(AcpEvent::Disconnected { reason, cause })
        .await;
}

/// Write one JSON-RPC frame; a failed send means the socket is already gone.
async fn send_frame<S>(sink: &mut S, frame: &Value) -> Step
where
    S: futures_util::Sink<Message> + Unpin,
{
    if sink
        .send(Message::Text(frame.to_string().into()))
        .await
        .is_err()
    {
        Step::Stop(DisconnectCause::Transport, "send failed".to_string())
    } else {
        Step::Continue
    }
}

/// Handle one queued command. `None` means every [`super::AcpClient`] handle was
/// dropped, which closes the connection just like [`super::AcpClient::close`].
pub(super) async fn handle_command<S>(
    cmd: Option<Cmd>,
    sink: &mut S,
    pending: &mut HashMap<u64, oneshot::Sender<Result<Value, AcpError>>>,
    next_id: &mut u64,
) -> Step
where
    S: futures_util::Sink<Message> + Unpin,
{
    match cmd {
        // The only local stop there is. `None` means the last [`super::AcpClient`]
        // handle was dropped, which is app teardown and just as deliberate.
        // Everything else that ends this loop is the transport, and telling
        // the two apart is the whole reason [`DisconnectCause`] exists.
        None | Some(Cmd::Close) => {
            let _ = sink.send(Message::Close(None)).await;
            Step::Stop(DisconnectCause::Local, "closed by client".to_string())
        }
        Some(Cmd::Request {
            method,
            params,
            reply,
        }) => {
            let id = *next_id;
            *next_id += 1;
            let frame = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": method,
                "params": params,
            });
            match send_frame(sink, &frame).await {
                Step::Continue => {
                    pending.insert(id, reply);
                    Step::Continue
                }
                stop @ Step::Stop(..) => {
                    let _ = reply.send(Err(AcpError::Closed));
                    stop
                }
            }
        }
        Some(Cmd::Notify { method, params }) => {
            let frame = json!({
                "jsonrpc": "2.0",
                "method": method,
                "params": params,
            });
            send_frame(sink, &frame).await
        }
        Some(Cmd::Respond {
            id,
            result,
            written,
            permission,
        }) => {
            if permission.is_some_and(|(permissions, token)| !permissions.consume(&id, &token)) {
                if let Some(written) = written {
                    let _ =
                        written.send(Err(AcpError::Config("permission request withdrawn".into())));
                }
                return Step::Continue;
            }
            let frame = match result {
                Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
                Err((code, message)) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": code, "message": message},
                }),
            };
            let step = send_frame(sink, &frame).await;
            if let Some(written) = written {
                let _ = written.send(match &step {
                    Step::Continue => Ok(()),
                    Step::Stop(_, reason) => Err(AcpError::Transport(reason.clone())),
                });
            }
            step
        }
    }
}

/// Handle one frame off the socket. `None` is a clean end of stream.
pub(super) async fn handle_frame<S>(
    msg: Option<Result<Message, tokio_tungstenite::tungstenite::Error>>,
    pending: &mut HashMap<u64, oneshot::Sender<Result<Value, AcpError>>>,
    event_tx: &EventTx,
    sink: &mut S,
) -> Step
where
    S: futures_util::Sink<Message> + Unpin,
{
    match msg {
        None => Step::Stop(DisconnectCause::Transport, "connection closed".to_string()),
        Some(Err(e)) => Step::Stop(DisconnectCause::Transport, e.to_string()),
        Some(Ok(Message::Text(text))) => {
            if let Ok(value) = serde_json::from_str::<Value>(text.as_str()) {
                match value {
                    Value::Array(batch) => {
                        for item in batch {
                            handle_incoming(item, pending, event_tx, sink).await;
                        }
                    }
                    other => handle_incoming(other, pending, event_tx, sink).await,
                }
            }
            Step::Continue
        }
        Some(Ok(Message::Ping(payload))) => {
            let _ = sink.send(Message::Pong(payload)).await;
            Step::Continue
        }
        // A Close frame FROM the server is still the transport ending under
        // us, however politely: nothing on this side asked for it.
        Some(Ok(Message::Close(frame))) => Step::Stop(
            DisconnectCause::Transport,
            frame.map_or_else(
                || "closed by server".to_string(),
                |frame| format!("closed by server: {}", frame.reason),
            ),
        ),
        Some(Ok(_)) => Step::Continue,
    }
}
