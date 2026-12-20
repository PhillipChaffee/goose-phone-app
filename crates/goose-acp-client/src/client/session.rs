//! Convenience wrappers over the base ACP session methods.
//!
//! One method per RPC: they build the params object, apply the timeout that
//! suits that call, and type the reply. The transport itself is in the parent
//! module; nothing here touches the socket directly except
//! [`AcpClient::respond_permission`], which answers an agent-initiated request
//! and so has no reply to await.

use std::time::Duration;

use serde_json::{json, Map, Value};

use super::{AcpClient, Cmd, PermissionToken, CLIENT_NAME};
use crate::error::AcpError;
use crate::goose::{LIST_TIMEOUT, MUTATE_TIMEOUT};
use crate::types::{
    config_options_from, ConfigOption, ContentBlock, NewSessionResponse, SessionInfo,
    SessionListResponse, SessionQuery,
};

/// The `_meta` object `session/new` sends: the client's own marker, with any
/// caller-supplied keys merged over it.
///
/// The merge is shallow and the caller wins, so a caller can override
/// `client` as well as add to it. A `meta` that is not a JSON object is
/// ignored rather than replacing the default — `_meta` has a shape, and
/// silently sending a non-object would be rejected by the server for a reason
/// that never reaches the caller.
fn new_session_meta(meta: Option<&Value>) -> Value {
    let mut merged = Map::new();
    merged.insert("client".to_string(), Value::String(CLIENT_NAME.to_string()));
    if let Some(Value::Object(extra)) = meta {
        for (key, value) in extra {
            merged.insert(key.clone(), value.clone());
        }
    }
    Value::Object(merged)
}

/// The `session/list` params for `query`.
///
/// Everything but the cursor rides in `_meta`: `types` and `query` are goose
/// extensions to the base ACP request, and `goose.includeLastMessageSnippet`
/// is what makes a list row able to show its last line without loading the
/// session. `query` is omitted rather than sent as `null` when there is no
/// search — an absent key and a null both mean "no keyword" to goose, but
/// only the absent one matches what a hand-written request looks like.
fn session_list_params(query: &SessionQuery) -> Value {
    let types: Vec<&str> = query.kinds().iter().map(|kind| kind.as_wire()).collect();
    let mut meta = json!({
        "types": types,
        "goose": {"includeLastMessageSnippet": true},
    });
    if let Some(keyword) = query.query() {
        meta["query"] = Value::String(keyword.to_string());
    }
    let mut params = json!({"_meta": meta});
    if let Some(cursor) = query.cursor() {
        params["cursor"] = Value::String(cursor.to_string());
    }
    params
}

impl AcpClient {
    /// Create a session. `cwd` must be an absolute path on the *server*.
    ///
    /// # Errors
    ///
    /// [`AcpError::Rpc`] if the server rejects `cwd` (relative paths and paths
    /// it cannot open are refused), [`AcpError::Timeout`] after 60 s,
    /// [`AcpError::Closed`] if the connection drops, or
    /// [`AcpError::Transport`] if the reply is not a [`NewSessionResponse`].
    pub async fn session_new(&self, cwd: &str) -> Result<NewSessionResponse, AcpError> {
        self.session_new_with(cwd, None).await
    }

    /// Create a session, merging `meta` into the `_meta` object.
    ///
    /// `_meta` is how goose is told *why* a session exists — launching a
    /// recipe means starting a session with `_meta.recipeId` set — so the
    /// extra keys go alongside the client marker rather than replacing it.
    ///
    /// # Errors
    ///
    /// As [`AcpClient::session_new`].
    pub async fn session_new_with(
        &self,
        cwd: &str,
        meta: Option<&Value>,
    ) -> Result<NewSessionResponse, AcpError> {
        let result = self
            .request_with_timeout(
                "session/new",
                json!({
                    "cwd": cwd,
                    "mcpServers": [],
                    "_meta": new_session_meta(meta),
                }),
                Duration::from_secs(60),
            )
            .await?;
        serde_json::from_value(result).map_err(|e| AcpError::Transport(e.to_string()))
    }

    /// Load an existing session. The server replays its history as
    /// `session/update` events *before* this resolves.
    ///
    /// # Errors
    ///
    /// [`AcpError::Rpc`] if the server does not know `session_id` or refuses
    /// `cwd`, [`AcpError::Timeout`] if the replay takes longer than 120 s, or
    /// [`AcpError::Closed`] if the connection drops mid-replay.
    pub async fn session_load(&self, session_id: &str, cwd: &str) -> Result<Value, AcpError> {
        self.request_with_timeout(
            "session/load",
            json!({
                "sessionId": session_id,
                "cwd": cwd,
                "mcpServers": [],
            }),
            Duration::from_secs(120),
        )
        .await
    }

    /// List sessions, newest first: the kinds, the keyword search and the page
    /// all come from one [`SessionQuery`], because the server binds the cursor
    /// to the filters and rejects a mismatched pair.
    ///
    /// The search is the server's, across the whole history rather than the
    /// page already loaded, and it reads the *messages*: goose splits the
    /// query on whitespace, ORs the words, and matches the text of every
    /// user-visible message. A session whose title says nothing still comes
    /// back if something in it was said.
    ///
    /// # Errors
    ///
    /// [`AcpError::Rpc`] if the server rejects the cursor,
    /// [`AcpError::Timeout`] after 30 s, [`AcpError::Closed`] if the
    /// connection drops, or [`AcpError::Transport`] if the reply is not a
    /// [`SessionListResponse`].
    pub async fn session_list(
        &self,
        query: &SessionQuery,
    ) -> Result<SessionListResponse, AcpError> {
        let result = self
            .request_with_timeout("session/list", session_list_params(query), LIST_TIMEOUT)
            .await?;
        serde_json::from_value(result).map_err(|e| AcpError::Transport(e.to_string()))
    }

    /// Send a user message; resolves at end of turn with the stop reason
    /// (`end_turn`, `max_tokens`, `refusal`, `cancelled`, …).
    ///
    /// Takes the whole `prompt` array rather than a string: ACP's message is
    /// a list of [`ContentBlock`]s, and an attached image or file is another
    /// block beside the text one, not something encoded into it.
    ///
    /// # Errors
    ///
    /// [`AcpError::Config`] if `blocks` is empty — a turn with nothing in it
    /// is a client bug, and the agent answers `invalid_params` to it anyway.
    /// [`AcpError::Rpc`] if the agent fails the turn (an unknown session id, a
    /// provider error), or [`AcpError::Closed`] if the connection drops before
    /// the turn ends. There is no timeout — a turn may legitimately run for
    /// minutes. ACP v1 requires a string `stopReason`. An absent or malformed
    /// completion returns [`AcpError::Transport`], since the agent may have
    /// already acted on the prompt.
    pub async fn prompt(
        &self,
        session_id: &str,
        blocks: &[ContentBlock],
    ) -> Result<String, AcpError> {
        if blocks.is_empty() {
            return Err(AcpError::Config("prompt has no content".into()));
        }
        let result = self
            .request(
                "session/prompt",
                json!({
                    "sessionId": session_id,
                    "prompt": blocks,
                }),
            )
            .await?;
        result
            .get("stopReason")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                AcpError::Transport("Prompt response lacks a string stopReason".to_owned())
            })
    }

    /// Cancel the running turn; the pending `prompt` resolves with
    /// `cancelled`.
    pub fn cancel(&self, session_id: &str) {
        self.notify("session/cancel", json!({"sessionId": session_id}));
    }

    /// Change one session config option — `provider`, `model`, `mode` or
    /// `thinking_effort` — and get the full option set back.
    ///
    /// Takes effect on the session immediately; the next `session/prompt`
    /// uses it. The agent also pushes a `config_option_update` notification,
    /// so a second client watching the same session stays in step.
    ///
    /// # Errors
    ///
    /// [`AcpError::Rpc`] if the server rejects the option or its value,
    /// [`AcpError::Timeout`] after 30 s, or [`AcpError::Closed`] on disconnect.
    /// A timeout leaves the outcome unknown. Read the effective selection
    /// before considering another write.
    pub async fn set_config_option(
        &self,
        session_id: &str,
        config_id: &str,
        value: &str,
    ) -> Result<Vec<ConfigOption>, AcpError> {
        // `type: "id"` is the discriminator every id-based option kind uses;
        // `value` is flattened alongside it, not nested under it.
        let raw = self
            .request_with_timeout(
                "session/set_config_option",
                json!({
                    "sessionId": session_id,
                    "configId": config_id,
                    "type": "id",
                    "value": value,
                }),
                MUTATE_TIMEOUT,
            )
            .await?;
        Ok(config_options_from(&raw))
    }

    /// Read the saved session metadata without replaying history. Goose can
    /// include `modelId` and `providerId` in `_meta` even if a write timed out.
    ///
    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if the server lacks this method,
    /// [`AcpError::Transport`] on a malformed or mismatched response.
    /// Otherwise as [`Self::session_list`].
    pub async fn session_info(&self, session_id: &str) -> Result<SessionInfo, AcpError> {
        let mut result = self
            .goose_request(
                "_goose/unstable/session/info",
                json!({"sessionId":session_id}),
                LIST_TIMEOUT,
            )
            .await?;
        let session: SessionInfo = serde_json::from_value(
            result
                .get_mut("session")
                .map(Value::take)
                .unwrap_or_default(),
        )
        .map_err(|error| AcpError::Transport(error.to_string()))?;
        if session.session_id != session_id {
            return Err(AcpError::Transport(
                "unexpected session in session/info response".into(),
            ));
        }
        Ok(session)
    }

    /// Delete a session on the server.
    ///
    /// # Errors
    ///
    /// [`AcpError::Rpc`] if the server does not know `session_id`,
    /// [`AcpError::Timeout`] after 30 s, or [`AcpError::Closed`] if the
    /// connection drops.
    pub async fn session_delete(&self, session_id: &str) -> Result<(), AcpError> {
        self.request_with_timeout(
            "session/delete",
            json!({"sessionId": session_id}),
            MUTATE_TIMEOUT,
        )
        .await
        .map(|_| ())
    }

    /// # Errors
    ///
    /// [`AcpError::Unsupported`] if this goose server does not implement the
    /// unstable rename extension, [`AcpError::Rpc`] if it does not know
    /// `session_id`, [`AcpError::Timeout`] after 30 s, or
    /// [`AcpError::Closed`] if the connection drops.
    pub async fn session_rename(&self, session_id: &str, title: &str) -> Result<(), AcpError> {
        self.goose_request(
            "_goose/unstable/session/rename",
            json!({"sessionId": session_id, "title": title}),
            MUTATE_TIMEOUT,
        )
        .await
        .map(|_| ())
    }

    /// Best-effort response for callers that do not observe delivery.
    /// Use [`Self::write_permission`] to detect a failed write.
    pub fn respond_permission(&self, request_id: Value, option_id: Option<String>) {
        let _ = self.enqueue_permission(request_id, option_id);
    }

    /// Write the offered option ID unchanged, or report cancellation for
    /// `None`. Success confirms a local socket write only. ACP does not
    /// acknowledge receipt of a JSON-RPC response.
    ///
    /// # Errors
    ///
    /// [`AcpError::Closed`] if the command could not be queued, or
    /// [`AcpError::Transport`] if the write failed or was interrupted.
    pub async fn write_permission(
        &self,
        request_id: Value,
        option_id: Option<String>,
    ) -> Result<(), AcpError> {
        self.enqueue_permission(request_id, option_id)?.await
    }

    /// Queue the reply immediately, before a subsequent `session/cancel`.
    /// Await the returned future for the same write status as [`Self::write_permission`].
    /// Dropping it does not retract the queued reply.
    ///
    /// # Errors
    ///
    /// [`AcpError::Closed`] if the connection task has already exited.
    pub fn enqueue_permission(
        &self,
        request_id: Value,
        option_id: Option<String>,
    ) -> Result<impl std::future::Future<Output = Result<(), AcpError>> + use<>, AcpError> {
        self.enqueue_permission_for(request_id, None, option_id)
    }

    /// Bind the reply to the exact event from [`Self::connect_tracked`].
    /// The actor checks again immediately before starting the socket write.
    /// Passing `None` uses the ID-only compatibility behavior of
    /// [`Self::enqueue_permission`]. Deferred actions should pass their token.
    ///
    /// # Errors
    ///
    /// [`AcpError::Closed`] for a closed command queue, or [`AcpError::Config`]
    /// for a token already withdrawn or replaced. The receipt can also report
    /// withdrawal during queueing or a transport failure during writing.
    pub fn enqueue_permission_for(
        &self,
        request_id: Value,
        expected: Option<&PermissionToken>,
        option_id: Option<String>,
    ) -> Result<impl std::future::Future<Output = Result<(), AcpError>> + use<>, AcpError> {
        let token = self.permissions.active().get(&request_id).cloned();
        if expected.is_some() && expected != token.as_ref() {
            return Err(AcpError::Config("permission request withdrawn".into()));
        }
        let outcome = match option_id {
            Some(id) => json!({"outcome": {"outcome": "selected", "optionId": id}}),
            None => json!({"outcome": {"outcome": "cancelled"}}),
        };
        let (written, receipt) = tokio::sync::oneshot::channel();
        self.tx
            .send(Cmd::Respond {
                id: request_id,
                result: Ok(outcome),
                written: Some(written),
                permission: token.map(|t| (self.permissions.clone(), t)),
            })
            .map_err(|_| AcpError::Closed)?;
        Ok(async move {
            receipt
                .await
                .map_err(|_| AcpError::Transport("permission write interrupted".to_owned()))?
        })
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap or a wrong-variant panic is the check"
)]
mod tests;

#[cfg(test)]
mod timeout_tests;
