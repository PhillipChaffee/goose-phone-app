//! Client for the brain's code-agent plane (personal-ai-setup issue #17,
//! this repo issue #2): the session manager's API plus the per-chat `OpenCode`
//! servers it fronts, all behind one TLS + Basic-auth gateway on the tailnet.
//!
//! Two layers, one base URL:
//! - manager: `/api/...` — chat lifecycle + the metadata index
//! - per chat: `/chat/<id>/...` — that chat's own `opencode serve` HTTP
//!   API (sessions, messages, prompts,
//!   permissions, diff) + SSE at `/event`
//!
//! The gateway wakes a stopped chat on any request to it, so this client
//! never needs explicit wake logic beyond tolerating slow first responses.
//!
//! UI-framework agnostic: reqwest (rustls) + tokio, same stack as
//! `goose-acp-client`. The gateway's certificate is a real Let's Encrypt
//! cert on the tailnet name, so standard verification applies — no pinning.

mod chat;
mod events;
mod manager;
mod types;

pub use events::CodeEvent;
pub use types::{
    resolve_agent, Agent, AgentMode, BranchRef, ChatMeta, ChatStat, Checks, CodePermission,
    FileDiff, FileStatus, MergeOutcome, MessageInfo, MessageWithParts, ModelInfo, ModelLimit,
    ModelRef, Part, PendingAsk, PermissionReport, PromptPart, PullRequest, PullState, RepoBranches,
    RepoEntry, SessionMeta, SessionModel, DEFAULT_AGENT,
};

use serde_json::Value;
use std::time::Duration;

/// Why a code-plane call failed: the transport said no, the gateway refused
/// with a status, or this client refused the answer itself.
#[derive(Debug, thiserror::Error)]
pub enum CodeError {
    /// The transport's own verdict, carried as-is: an unreachable gateway, a
    /// request that outran the 150s cap, or a stream chunk that never arrived.
    #[error("{0}")]
    Http(#[from] reqwest::Error),
    /// The gateway answered — with a real status and a refusal.
    #[error("server said {status}: {body}")]
    Status {
        /// The HTTP status of the refusal — `401` for a wrong password,
        /// `502` while the manager restarts.
        status: u16,
        /// Up to the first 300 characters of the refused body — the slice
        /// [`Self::message`] looks for the manager's `{"error": …}` sentence
        /// in.
        body: String,
    },
    /// A failure this client names itself: an empty configured URL, a body
    /// that is not the contracted shape, a stream gone silent.
    #[error("{0}")]
    Other(String),
}

impl CodeError {
    /// The sentence to put in front of a reader.
    ///
    /// The manager answers a refused request with `{"error": "..."}` and that
    /// sentence is the only part worth showing — `Display` wraps it in the
    /// status code and the braces it arrived in, which is a stack trace in a
    /// toast. Falls back to the status when the body is not one of those.
    #[must_use]
    pub fn message(&self) -> String {
        let Self::Status { status, body } = self else {
            return self.to_string();
        };
        serde_json::from_str::<Value>(body)
            .ok()
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map_or_else(|| format!("server said {status}"), str::to_owned)
    }
}

/// Connection settings for the code plane: one gateway base and the Basic-auth
/// secret every request to it carries.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CodeConfig {
    /// Gateway base, e.g. `https://brain.tailnet.ts.net:4300`.
    pub base_url: String,
    /// `OPENCODE_SERVER_PASSWORD` (username is free-form; we send `opencode`).
    pub password: String,
}

fn require_id(id: &str, kind: &str) -> Result<(), CodeError> {
    if id.trim().is_empty() {
        return Err(CodeError::Other(format!("missing {kind} ID")));
    }
    Ok(())
}

fn decode<T: serde::de::DeserializeOwned>(value: Value, kind: &str) -> Result<T, CodeError> {
    serde_json::from_value(value).map_err(|e| CodeError::Other(format!("bad {kind} payload: {e}")))
}

// Serde also accepts positional arrays for structs, which the gateway never sends.
fn decode_target<T: serde::de::DeserializeOwned>(value: Value, kind: &str) -> Result<T, CodeError> {
    if value["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
        return Err(CodeError::Other(format!("bad {kind} payload: missing ID")));
    }
    decode(value, kind)
}

fn list(value: Value, kind: &str) -> Result<Vec<Value>, CodeError> {
    match value {
        Value::Array(rows) => Ok(rows),
        _ => Err(CodeError::Other(format!("expected a {kind} list"))),
    }
}

/// Every request the code plane makes, over one shared reqwest client and
/// one Basic-auth gateway: the manager's `/api/...` surface and each chat's
/// own `/chat/<id>/...` server behind it.
///
/// A missing or whitespace-only chat, session or permission ID fails locally.
/// Data routes require JSON even on a 2xx status. Malformed JSON or a
/// missing required list returns [`CodeError::Other`]. Actions returning unit
/// accept a successful status without a response body.
///
/// `Clone` shares the pooled connections rather than duplicating a state
/// machine, so clones are free and stay equivalent. The `Debug` form is
/// hand-written and never prints the password.
#[derive(Clone)]
pub struct CodeClient {
    http: reqwest::Client,
    base: String,
    password: String,
}

/// Hand-written so the gateway password never reaches a log line; the
/// derived form would print it verbatim.
impl std::fmt::Debug for CodeClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeClient")
            .field("base", &self.base)
            .field("password", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl CodeClient {
    /// Build a client for the gateway described by `cfg`.
    ///
    /// # Errors
    ///
    /// [`CodeError::Other`] if `cfg.base_url` is blank once trimmed, and
    /// [`CodeError::Http`] if reqwest cannot build its TLS-backed client
    /// (a broken rustls or root-certificate setup on the device).
    pub fn new(cfg: &CodeConfig) -> Result<Self, CodeError> {
        let base = cfg.base_url.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            return Err(CodeError::Other("code server URL is empty".into()));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Generous default: any request may transparently wake a stopped
            // chat (container start + server boot ≈ up to 90s gateway-side).
            .timeout(Duration::from_secs(150))
            .build()?;
        Ok(Self {
            http,
            base,
            password: cfg.password.clone(),
        })
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("{}{}", self.base, path))
            .basic_auth("opencode", Some(&self.password))
    }

    async fn checked_response(resp: reqwest::Response) -> Result<reqwest::Response, CodeError> {
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let body = body.chars().take(300).collect::<String>();
            return Err(CodeError::Status {
                status: status.as_u16(),
                body,
            });
        }
        Ok(resp)
    }

    async fn required_json(resp: reqwest::Response) -> Result<Value, CodeError> {
        let body = Self::checked_response(resp).await?.bytes().await?;
        serde_json::from_slice(&body).map_err(|_| CodeError::Other("invalid JSON response".into()))
    }

    async fn action_result(resp: reqwest::Response) -> Result<(), CodeError> {
        Self::checked_response(resp).await.map(drop)
    }

    fn chat_path(chat_id: &str, sub: &str) -> String {
        format!("/chat/{chat_id}{sub}")
    }
}

#[cfg(test)]
#[expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "test assertions: an unexpected event kind or a fixture that does not decode is a test failure, and the panic carries the offending value into the report"
)]
mod tests;
