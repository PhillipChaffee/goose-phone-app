//! Async client for the goose ACP WebSocket endpoint.
//!
//! One background task owns the socket. Requests are correlated by JSON-RPC
//! id; notifications and agent-initiated requests are surfaced through an
//! [`AcpEvent`] channel. `session/prompt` stays pending for the whole agent
//! turn, so requests carry no default timeout — callers opt in per call.
//!
//! The client opens the connection and initializes ACP. The transport owns
//! the socket, and dispatch routes incoming JSON-RPC messages. Session calls
//! live in [`session`], with Goose-specific methods in [`crate::goose`].

mod dispatch;
mod session;
mod transport;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::AcpError;
use crate::types::{AcpEvent, InitializeInfo};
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};

/// The name this client presents to the goose server — `clientInfo.name` in
/// the `initialize` handshake.
///
/// It is also the default `client` marker in `session/new` `_meta`, and that
/// value is what keeps phone-originated sessions distinguishable from goose
/// Desktop's.
pub const CLIENT_NAME: &str = "goose-mobile";

/// How to reach the server.
#[derive(Debug, Clone, Default)]
pub struct ConnectConfig {
    /// Base URL, e.g. `https://goose-box.tailnet.ts.net`,
    /// `http://100.101.102.103:3284`, or `myhost:3284` (scheme defaults to
    /// `http`, which the tailnet already encrypts).
    pub base_url: String,
    /// The `GOOSE_SERVER__SECRET_KEY` value. Empty only for a server started
    /// with `--dangerously-unauthenticated`.
    pub secret: String,
    /// SHA-256 pin for a `goose serve --tls` self-signed cert
    /// (`GOOSED_CERT_FINGERPRINT`). `None` = normal `WebPKI` validation.
    pub fingerprint: Option<[u8; 32]>,
}

/// Split user input into the `(scheme, host[:port])` pair the public URL
/// helpers are built from. A missing scheme defaults to `http`; any path,
/// query or fragment is dropped.
///
/// Whitespace is trimmed and trailing slashes are not, deliberately: taking
/// them off ahead of the scheme split turned a half-typed `http://` into the
/// bare word `http:`, which then read as a *host* by that name and came back
/// as `http://http:`. The path split below already drops a trailing slash on
/// any input that has a host, so the earlier trim bought nothing and cost the
/// one input it was most likely to meet.
fn split_base_url(input: &str) -> Result<(&'static str, &str), AcpError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AcpError::Config("server URL is empty".into()));
    }
    let (scheme, rest) = trimmed.split_once("://").unwrap_or(("http", trimmed));
    let scheme = match scheme {
        "http" | "ws" => "http",
        "https" | "wss" => "https",
        other => {
            return Err(AcpError::Config(format!(
                "unsupported URL scheme `{other}` (use http, https, ws, or wss)"
            )))
        }
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err(AcpError::Config("server URL has no host".into()));
    }
    Ok((scheme, host))
}

/// Normalize user input to an `http(s)://host[:port]` base with no trailing
/// slash or path.
///
/// # Errors
///
/// [`AcpError::Config`] if the input is blank, carries no host, or names a
/// scheme other than `http`, `https`, `ws` or `wss`.
pub fn normalize_base_url(input: &str) -> Result<String, AcpError> {
    let (scheme, host) = split_base_url(input)?;
    Ok(format!("{scheme}://{host}"))
}

/// Both URL helpers emit canonical schemes. A pin on a plaintext route
/// would be silently ignored by either transport.
pub(crate) fn validate_transport(
    url: &str,
    expected_fingerprint: Option<[u8; 32]>,
) -> Result<(), AcpError> {
    if expected_fingerprint.is_some() && !(url.starts_with("https://") || url.starts_with("wss://"))
    {
        return Err(AcpError::Config(
            "a certificate fingerprint requires https:// or wss://".into(),
        ));
    }
    Ok(())
}

/// Derive the ACP WebSocket URL from a normalized base URL.
///
/// # Errors
///
/// [`AcpError::Config`] for the same inputs [`normalize_base_url`] rejects:
/// blank, host-less, or an unsupported scheme.
pub fn ws_url(base_url: &str) -> Result<String, AcpError> {
    let (scheme, host) = split_base_url(base_url)?;
    let ws_scheme = if scheme == "https" { "wss" } else { "ws" };
    Ok(format!("{ws_scheme}://{host}/acp"))
}

/// A single arrival on a single connection. Keep this alongside the
/// rendered action, since the agent may withdraw and reuse its JSON ID.
#[derive(Clone, Debug)]
pub struct PermissionToken(Arc<()>);

impl PartialEq for PermissionToken {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for PermissionToken {}

#[derive(Clone, Debug, Default)]
struct Permissions(Arc<Mutex<HashMap<Value, PermissionToken>>>);

impl Permissions {
    fn active(&self) -> std::sync::MutexGuard<'_, HashMap<Value, PermissionToken>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn consume(&self, id: &Value, token: &PermissionToken) -> bool {
        let mut active = self.active();
        if active.get(id) != Some(token) {
            return false;
        }
        active.remove(id);
        true
    }
}

enum EventTarget {
    Standard(mpsc::Sender<AcpEvent>),
    Tracked(mpsc::Sender<(AcpEvent, Option<PermissionToken>)>),
}

struct EventTx {
    target: EventTarget,
    permissions: Permissions,
}

impl EventTx {
    async fn send(&self, event: AcpEvent) {
        // Invalidate before publishing the withdrawal, even when the UI
        // event channel is backlogged and a reply is already queued.
        let token = match &event {
            AcpEvent::Permission(request) => {
                let token = PermissionToken(Arc::new(()));
                self.permissions
                    .active()
                    .insert(request.request_id.clone(), token.clone());
                Some(token)
            }
            AcpEvent::RequestCancelled { request_id } => {
                self.permissions.active().remove(request_id);
                None
            }
            _ => None,
        };
        match &self.target {
            EventTarget::Standard(tx) => {
                let _ = tx.send(event).await;
            }
            EventTarget::Tracked(tx) => {
                let _ = tx.send((event, token)).await;
            }
        }
    }
}

enum Cmd {
    Request {
        method: String,
        params: Value,
        reply: oneshot::Sender<Result<Value, AcpError>>,
    },
    Notify {
        method: String,
        params: Value,
    },
    Respond {
        id: Value,
        result: Result<Value, (i64, String)>,
        written: Option<oneshot::Sender<Result<(), AcpError>>>,
        permission: Option<(Permissions, PermissionToken)>,
    },
    Close,
}

/// Only the newest request for a method can mark it unsupported.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MethodState {
    Requested(u64),
    Unsupported,
}

/// Cloneable handle to a live ACP connection.
#[derive(Clone, Debug)]
pub struct AcpClient {
    tx: mpsc::UnboundedSender<Cmd>,
    permissions: Permissions,
    /// Clones share one connection's capabilities. A refusal applies only
    /// to that method, since servers can implement part of a feature.
    pub(crate) methods: Arc<Mutex<HashMap<&'static str, MethodState>>>,
}

impl AcpClient {
    /// Connect, perform the ACP `initialize` handshake, and return the handle
    /// together with the event stream and the agent's identity.
    ///
    /// # Errors
    ///
    /// [`AcpError::Config`] if `base_url` is unusable, a pin is supplied
    /// without TLS, or the secret cannot go
    /// in an HTTP header; [`AcpError::Timeout`] if the socket is not up within
    /// 20 s or `initialize` is unanswered for 15 s; [`AcpError::Connect`] if
    /// the server refuses the upgrade — a 401/403 there means the secret was
    /// rejected; [`AcpError::Rpc`] if the agent itself fails `initialize`.
    pub async fn connect(
        cfg: &ConnectConfig,
    ) -> Result<(Self, mpsc::Receiver<AcpEvent>, InitializeInfo), AcpError> {
        let (tx, rx) = mpsc::channel(1024);
        let (client, info) = Self::open(cfg, EventTarget::Standard(tx)).await?;
        Ok((client, rx, info))
    }

    /// Like [`Self::connect`], with a unique token accompanying each
    /// permission event for use with [`Self::enqueue_permission_for`].
    /// All other events arrive with no token.
    ///
    /// # Errors
    ///
    /// Returns the same handshake and transport errors as [`Self::connect`].
    pub async fn connect_tracked(
        cfg: &ConnectConfig,
    ) -> Result<
        (
            Self,
            mpsc::Receiver<(AcpEvent, Option<PermissionToken>)>,
            InitializeInfo,
        ),
        AcpError,
    > {
        let (tx, rx) = mpsc::channel(1024);
        let (client, info) = Self::open(cfg, EventTarget::Tracked(tx)).await?;
        Ok((client, rx, info))
    }

    async fn open(
        cfg: &ConnectConfig,
        target: EventTarget,
    ) -> Result<(Self, InitializeInfo), AcpError> {
        let socket = transport::connect(cfg).await?;

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let permissions = Permissions::default();
        let event_tx = EventTx {
            target,
            permissions: permissions.clone(),
        };
        tokio::spawn(transport::actor(socket, cmd_rx, event_tx));

        let client = Self {
            tx: cmd_tx,
            permissions,
            methods: Arc::default(),
        };
        let init = client
            .request_with_timeout(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientInfo": {
                        "name": CLIENT_NAME,
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                    "clientCapabilities": {
                        "fs": {"readTextFile": false, "writeTextFile": false},
                        "terminal": false,
                        "_meta": {"goose": {"customNotifications": true}},
                    },
                }),
                Duration::from_secs(15),
            )
            .await?;

        let agent_name = init
            .pointer("/agentInfo/name")
            .and_then(Value::as_str)
            .unwrap_or("goose")
            .to_string();
        let agent_version = init
            .pointer("/agentInfo/version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        Ok((
            client,
            InitializeInfo {
                agent_name,
                agent_version,
                raw: init,
            },
        ))
    }

    /// Send a JSON-RPC request and await its response (no timeout — used for
    /// `session/prompt`, which stays pending for the whole agent turn).
    ///
    /// # Errors
    ///
    /// [`AcpError::Closed`] if the connection task is gone or the socket dies
    /// before the response arrives, or [`AcpError::Rpc`] carrying the agent's
    /// JSON-RPC error object.
    /// A missing JSON-RPC result without an error returns [`AcpError::Transport`].
    pub async fn request(&self, method: &str, params: Value) -> Result<Value, AcpError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(Cmd::Request {
                method: method.to_string(),
                params,
                reply: reply_tx,
            })
            .map_err(|_| AcpError::Closed)?;
        reply_rx.await.map_err(|_| AcpError::Closed)?
    }

    /// # Errors
    ///
    /// [`AcpError::Timeout`] if no response arrives within `timeout`; the
    /// request is abandoned, not cancelled on the server. Otherwise as
    /// [`Self::request`]: [`AcpError::Closed`] or [`AcpError::Rpc`].
    pub async fn request_with_timeout(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, AcpError> {
        tokio::time::timeout(timeout, self.request(method, params))
            .await
            .map_err(|_| AcpError::Timeout)?
    }

    /// Sends a JSON-RPC notification: no `id`, so the server sends no response
    /// and none is awaited. Delivery is best-effort — if the connection has
    /// already ended, the notification is silently dropped.
    pub fn notify(&self, method: &str, params: Value) {
        let _ = self.tx.send(Cmd::Notify {
            method: method.to_string(),
            params,
        });
    }

    /// Close the connection. The event stream will yield `Disconnected`.
    pub fn close(&self) {
        let _ = self.tx.send(Cmd::Close);
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap or a wrong-variant panic is the check"
)]
mod tests;
