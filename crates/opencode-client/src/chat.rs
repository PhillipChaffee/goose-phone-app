//! HTTP operations on an individual OpenCode server.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    decode, decode_target, list, require_id, Agent, CodeClient, CodeError, CodePermission,
    FileDiff, MessageWithParts, ModelInfo, ModelRef, PromptPart, SessionMeta,
};

/// The `model` of a chat's resolved `opencode.json`, if it names one.
///
/// Pure, so the decoding is testable without a server. Anything that is not a
/// non-empty string is `None`: a config that names no model, or names one as a
/// number, has not told us which model runs.
pub(super) fn config_model(v: &Value) -> Option<String> {
    v.get("model")
        .and_then(Value::as_str)
        .filter(|m| !m.trim().is_empty())
        .map(str::to_owned)
}

/// `GET /config/providers` and `GET /provider` differ only in the key their
/// provider array hangs off; both carry the same `Provider` objects.
#[derive(Debug, Deserialize)]
pub(super) struct ProviderCatalog {
    #[serde(default)]
    providers: Vec<ProviderEntry>,
    #[serde(default)]
    all: Vec<ProviderEntry>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ProviderEntry {
    id: String,
    models: std::collections::BTreeMap<String, ModelInfo>,
}

impl ProviderCatalog {
    /// Every model, flattened, with each entry's `providerID` filled in from
    /// its provider when the server left it off.
    pub(super) fn models(self) -> Vec<ModelInfo> {
        let mut out: Vec<ModelInfo> = self
            .providers
            .into_iter()
            .chain(self.all)
            .flat_map(|p| {
                let provider_id = p.id;
                p.models.into_iter().map(move |(key, mut m)| {
                    if m.id.is_empty() {
                        m.id = key;
                    }
                    if m.provider_id.is_empty() {
                        m.provider_id.clone_from(&provider_id);
                    }
                    if m.name.is_empty() {
                        m.name.clone_from(&m.id);
                    }
                    m
                })
            })
            .collect();
        // Both keys are read because a build answers on one route or the
        // other, but a build that fills in both would otherwise hand back
        // every model twice — and two entries with the same reference are
        // indistinguishable in a picker, so there is nothing downstream can
        // do about it.
        out.sort_by(|a, b| {
            a.provider_id
                .cmp(&b.provider_id)
                .then_with(|| a.id.cmp(&b.id))
                .then_with(|| a.name.cmp(&b.name))
        });
        out.dedup_by(|a, b| a.provider_id == b.provider_id && a.id == b.id);
        out.sort_by(|a, b| {
            a.provider_id
                .cmp(&b.provider_id)
                .then_with(|| a.name.cmp(&b.name))
        });
        out
    }
}

impl CodeClient {
    /// The model this chat's container is configured to run
    /// (`GET /chat/<id>/config`).
    ///
    /// This is the rendered `<chat>/home/.config/opencode/opencode.json` the
    /// container actually reads, served back resolved. It is the only place
    /// the fact exists for a chat created without an explicit model: its own
    /// record says `null`, and its session record says nothing at all until a
    /// turn has been sent.
    ///
    /// `Ok(None)` when the config names no model.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — including the 404 an
    /// `OpenCode` build predating the route answers with. The caller degrades
    /// silently on all of them: not knowing which model runs is where the app
    /// already was.
    pub async fn default_model(&self, chat_id: &str) -> Result<Option<String>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(reqwest::Method::GET, &Self::chat_path(chat_id, "/config"))
                .send()
                .await?,
        )
        .await?;
        Ok(config_model(&v))
    }

    /// The sessions on a chat's own `OpenCode` server (`GET /session`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`). A 2xx body that does not decode as a session list with
    /// nonblank IDs returns an error.
    pub async fn sessions(&self, chat_id: &str) -> Result<Vec<SessionMeta>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(reqwest::Method::GET, &Self::chat_path(chat_id, "/session"))
                .send()
                .await?,
        )
        .await?;
        list(v, "session")?
            .into_iter()
            .map(|row| decode_target(row, "session"))
            .collect()
    }

    /// Every model a chat's `OpenCode` server can route to, with its context
    /// window and its thinking-effort tiers.
    ///
    /// Two routes carry the same catalogue. `/config/providers` is the older
    /// and more widely deployed of the two, `/provider` the newer; the
    /// container tracks a rolling `:latest` tag, so this asks for the first
    /// and falls back to the second instead of betting on which build is
    /// installed.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] from the *fallback* route when neither answers —
    /// a build that has only one of the two still succeeds.
    pub async fn models(&self, chat_id: &str) -> Result<Vec<ModelInfo>, CodeError> {
        require_id(chat_id, "chat")?;
        let mut last: Option<CodeError> = None;
        for path in ["/config/providers", "/provider"] {
            let attempt = self
                .req(reqwest::Method::GET, &Self::chat_path(chat_id, path))
                .send()
                .await;
            match attempt {
                Ok(resp) => match Self::required_json(resp).await {
                    Ok(v) => {
                        if let Ok(catalog) = serde_json::from_value::<ProviderCatalog>(v) {
                            let models = catalog.models();
                            if !models.is_empty() {
                                return Ok(models);
                            }
                        }
                    }
                    Err(e) => last = Some(e),
                },
                Err(e) => last = Some(e.into()),
            }
        }
        // Both routes answered but neither held a catalogue: an empty list is
        // the honest report, and the sheet renders it as "none offered".
        last.map_or_else(|| Ok(Vec::new()), Err)
    }

    /// The agents a chat's server offers (`GET /agent`) — what the composer
    /// calls modes.
    ///
    /// Every agent is returned, subagents included; which of them may hold a
    /// session is [`Agent::is_primary`], and that is the caller's filter to
    /// apply. Decoded entry by entry so one definition this client cannot
    /// read drops on its own rather than emptying the picker, and an agent
    /// with no name is discarded because the name *is* what the prompt body
    /// sends.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`, or for an `OpenCode` build predating the route).
    pub async fn agents(&self, chat_id: &str) -> Result<Vec<Agent>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(reqwest::Method::GET, &Self::chat_path(chat_id, "/agent"))
                .send()
                .await?,
        )
        .await?;
        let items = list(v, "agent")?;
        Ok(items
            .into_iter()
            .filter_map(|item| serde_json::from_value::<Agent>(item).ok())
            .filter(|agent| !agent.name.is_empty())
            .collect())
    }

    /// Create the chat's `OpenCode` session in its workspace.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout,
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`), and [`CodeError::Other`] if the new session's payload does
    /// not decode as a [`SessionMeta`] with a nonblank ID.
    pub async fn create_session(&self, chat_id: &str) -> Result<SessionMeta, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(chat_id, "/session?directory=/chat/workspace"),
            )
            .json(&json!({}))
            .send()
            .await?,
        )
        .await?;
        decode_target(v, "session")
    }

    /// Every message of a session with its parts (`GET .../message`), the
    /// transcript the UI folds.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id` or `session_id`). A 2xx body that does not decode as a
    /// list of `{info, parts}` messages returns an error.
    pub async fn messages(
        &self,
        chat_id: &str,
        session_id: &str,
    ) -> Result<Vec<MessageWithParts>, CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        let v = Self::required_json(
            self.req(
                reqwest::Method::GET,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/message")),
            )
            .send()
            .await?,
        )
        .await?;
        list(v, "message")?
            .into_iter()
            .map(|row| {
                if !row["info"].is_object() || !row["parts"].is_array() {
                    return Err(CodeError::Other(
                        "bad message payload: expected info and parts".into(),
                    ));
                }
                decode(row, "message")
            })
            .collect()
    }

    /// Fire-and-forget prompt: the turn runs server-side; progress arrives
    /// over the SSE stream. Omit `model` to keep the session's model or
    /// supply a [`ModelRef`] in `provider/model` form. `variant` is the
    /// thinking-effort tier and `agent` is the [`Agent::name`] to run as.
    /// All three are properties of the turn in the same way — the server
    /// applies whatever the body asked for and leaves the rest alone.
    ///
    /// `parts` is the whole message: text and any attachments, in the order
    /// the model should see them. See [`PromptPart`].
    ///
    /// # Errors
    ///
    /// [`CodeError::Other`] for a blank chat or session ID, empty `parts`,
    /// or a malformed model override. These errors prevent submission.
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — 404 for an unknown
    /// `chat_id` or `session_id`, 400 for a model or agent the server
    /// rejects. A turn that fails *after* this returns surfaces on the event
    /// stream, not here.
    pub async fn prompt_async(
        &self,
        chat_id: &str,
        session_id: &str,
        parts: &[PromptPart],
        model: Option<&str>,
        variant: Option<&str>,
        agent: Option<&str>,
    ) -> Result<(), CodeError> {
        let model = ModelRef::parse(model)?;
        self.prompt_with_model(chat_id, session_id, parts, model.as_ref(), variant, agent)
            .await
    }

    /// Send a turn whose model was validated before waiting for a session.
    /// `None` leaves the session's model unchanged.
    ///
    /// # Errors
    ///
    /// The ID, content, transport and status errors of [`Self::prompt_async`]
    /// apply here too.
    pub async fn prompt_with_model(
        &self,
        chat_id: &str,
        session_id: &str,
        parts: &[PromptPart],
        model: Option<&ModelRef>,
        variant: Option<&str>,
        agent: Option<&str>,
    ) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        if parts.is_empty() {
            return Err(CodeError::Other("prompt has no content".into()));
        }
        let body = prompt_body(parts, model, variant, agent);
        Self::action_result(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/prompt_async")),
            )
            .json(&body)
            .send()
            .await?,
        )
        .await
    }

    /// Cancel the session's in-flight turn.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id` or `session_id`).
    pub async fn abort(&self, chat_id: &str, session_id: &str) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        Self::action_result(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/abort")),
            )
            .send()
            .await?,
        )
        .await
    }

    /// The session's cumulative diff, one [`FileDiff`] per changed file.
    ///
    /// Decoded element by element: an entry this client cannot make sense of
    /// is dropped on its own rather than collapsing the whole answer to "no
    /// changes", which is what a whole-array `unwrap_or_default` would do the
    /// day upstream adds a field shape we do not expect.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id` or `session_id`).
    pub async fn diff(&self, chat_id: &str, session_id: &str) -> Result<Vec<FileDiff>, CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        let body = Self::required_json(
            self.req(
                reqwest::Method::GET,
                &Self::chat_path(chat_id, &format!("/session/{session_id}/diff")),
            )
            .send()
            .await?,
        )
        .await?;
        let items = list(body, "diff")?;
        Ok(items
            .into_iter()
            .filter_map(|item| serde_json::from_value(item).ok())
            .collect())
    }

    /// Pending permission asks (reconnect catch-up).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or waking a stopped
    /// chat outruns the client's 150s request timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for an unknown
    /// `chat_id`). A 2xx body must be a list of asks with nonblank permission
    /// and session IDs. The route supplies the chat ID.
    pub async fn permissions(&self, chat_id: &str) -> Result<Vec<CodePermission>, CodeError> {
        require_id(chat_id, "chat")?;
        let v = Self::required_json(
            self.req(
                reqwest::Method::GET,
                &Self::chat_path(chat_id, "/permission"),
            )
            .send()
            .await?,
        )
        .await?;
        list(v, "permission")?
            .into_iter()
            .map(|row| {
                let ask: CodePermission = decode_target(row, "permission")?;
                require_id(&ask.session_id, "session")?;
                Ok(ask)
            })
            .collect()
    }

    /// Answer a pending permission ask. `response`: `once` | `always` |
    /// `reject`.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — 404 for an ask that has
    /// already been answered or expired, 400 for a `response` outside the
    /// three accepted words.
    pub async fn reply_permission(
        &self,
        chat_id: &str,
        session_id: &str,
        permission_id: &str,
        response: &str,
    ) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        require_id(session_id, "session")?;
        require_id(permission_id, "permission")?;
        Self::action_result(
            self.req(
                reqwest::Method::POST,
                &Self::chat_path(
                    chat_id,
                    &format!("/session/{session_id}/permissions/{permission_id}"),
                ),
            )
            .json(&json!({"response": response}))
            .send()
            .await?,
        )
        .await
    }
}

/// The body both prompt routes take: the message, plus the three things that
/// ride a turn rather than being set on the session beforehand.
///
/// A field is sent only when there is something to say. `OpenCode` keeps
/// whatever the session already has for anything the body omits, so an empty
/// string here would not mean "leave it" — it would mean "use the model, tier
/// or agent called nothing", which is a 400.
pub(super) fn prompt_body(
    parts: &[PromptPart],
    model: Option<&ModelRef>,
    variant: Option<&str>,
    agent: Option<&str>,
) -> Value {
    let mut body = json!({ "parts": parts });
    if let Some(model) = model {
        body["model"] = json!(model);
    }
    if let Some(v) = variant.filter(|v| !v.is_empty()) {
        body["variant"] = json!(v);
    }
    if let Some(a) = agent.filter(|a| !a.is_empty()) {
        body["agent"] = json!(a);
    }
    body
}
