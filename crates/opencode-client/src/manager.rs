//! Session-manager routes behind the shared gateway.

use serde_json::{json, Value};

use crate::{
    decode, decode_target, list, require_id, ChatMeta, CodeClient, CodeError, MergeOutcome,
    PermissionReport, PullRequest, RepoBranches, RepoEntry,
};

/// Decode one array of pull requests, entry by entry.
///
/// An entry this client cannot make sense of is dropped on its own rather
/// than collapsing the answer to "no pull requests" — and it would be
/// unrenderable anyway, having neither a number nor a URL.
fn parse_pull_list(items: &Value) -> Vec<PullRequest> {
    items
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|item| item.is_object())
                .filter_map(|item| serde_json::from_value(item.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Decode `{"pulls": [...]}` — one chat's own list.
pub(super) fn parse_pulls(body: &Value) -> Vec<PullRequest> {
    body.get("pulls").map(parse_pull_list).unwrap_or_default()
}

/// Decode `{"pulls": {chat id: [...]}}` — the whole plane's, chat by chat.
///
/// The same leniency [`parse_pulls`] takes, and here it is safe for a second
/// reason: the caller MERGES this map into what it already holds rather than
/// replacing it, so a body this client cannot read costs the board nothing it
/// already had. That is the difference from
/// [`CodeClient::decode_permission_report`], which is read as authority over
/// what is *not* pending and so must refuse a shape it does not recognise.
pub(super) fn parse_pulls_by_chat(
    body: &Value,
) -> std::collections::HashMap<String, Vec<PullRequest>> {
    body.get("pulls")
        .and_then(Value::as_object)
        .map(|chats| {
            chats
                .iter()
                .filter(|(_, list)| list.is_array())
                .map(|(id, list)| (id.clone(), parse_pull_list(list)))
                .collect()
        })
        .unwrap_or_default()
}

/// Percent-encode one URL path segment.
///
/// A repo name comes out of the manager's own allowlist — a file the owner
/// writes by hand — so it is trusted, but it is not guaranteed to be URL-safe,
/// and a space in one would build a request line the gateway rejects. Encoded
/// here rather than by taking a dependency: this is the only place in this
/// client that puts anything but a generated id in a path.
pub(super) fn urlencode(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(byte));
            }
            _ => {
                let hex = |nibble: u8| {
                    char::from_digit(u32::from(nibble), 16)
                        .unwrap_or('0')
                        .to_ascii_uppercase()
                };
                out.push('%');
                out.push(hex(byte >> 4));
                out.push(hex(byte & 0x0f));
            }
        }
    }
    out
}

impl CodeClient {
    /// The manager's liveness probe (`GET /api/health`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 401 when `password` is wrong, 502 while the manager behind
    /// the gateway is restarting. A successful probe requires `{"ok": true}`.
    pub async fn health(&self) -> Result<Value, CodeError> {
        let body = Self::required_json(self.req(reqwest::Method::GET, "/api/health").send().await?)
            .await?;
        if body["ok"] != true {
            return Err(CodeError::Other("manager did not report healthy".into()));
        }
        Ok(body)
    }

    /// The manager's repo allowlist (`GET /api/repos`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer (401 for a wrong `password`). A 2xx body that does not decode
    /// as `{"repos": [...]}` returns an error.
    pub async fn repos(&self) -> Result<Vec<RepoEntry>, CodeError> {
        let mut v =
            Self::required_json(self.req(reqwest::Method::GET, "/api/repos").send().await?).await?;
        decode(
            v.get_mut("repos").map_or_else(Value::default, Value::take),
            "repos",
        )
    }

    /// The branches of an allowlisted repo
    /// (`GET /api/repos/<name>/branches`), default first and marked.
    ///
    /// A manager route, not a proxied one: the manager reads these from GitHub
    /// with its own credential, exactly as it does [`Self::pulls`]. No
    /// container is touched and none is woken — which is what lets the
    /// new-session screen, which has no chat of its own, offer a base branch
    /// at all.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 403 for a repo outside the allowlist, 502 when GitHub refused
    /// the credential or is unreachable, and 404 from a manager predating the
    /// route. The caller treats every one of those as "cannot list branches"
    /// rather than as an error worth a toast: the pill still says what it will
    /// do without one.
    pub async fn branches(&self, repo: &str) -> Result<RepoBranches, CodeError> {
        let path = format!("/api/repos/{}/branches", urlencode(repo));
        let v = Self::required_json(self.req(reqwest::Method::GET, &path).send().await?).await?;
        if !v["branches"].is_array() {
            return Err(CodeError::Other("expected a branch list".into()));
        }
        decode(v, "branches")
    }

    /// The metadata index of every chat the manager knows (`GET /api/chats`).
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer (401 for a wrong `password`). A 2xx body that does not decode
    /// as `{"chats": [...]}` returns an error.
    pub async fn chats(&self) -> Result<Vec<ChatMeta>, CodeError> {
        let mut v =
            Self::required_json(self.req(reqwest::Method::GET, "/api/chats").send().await?).await?;
        list(
            v.get_mut("chats").map_or_else(Value::default, Value::take),
            "chat",
        )?
        .into_iter()
        .map(|row| decode_target(row, "chat"))
        .collect()
    }

    /// Every pending permission ask across the chats that are **already
    /// running** (`GET /api/permissions`).
    ///
    /// This is a manager-side aggregate, and it has to be: the alternative is
    /// [`Self::permissions`] once per chat, and every `/chat/<id>/…` request
    /// goes through the transparent proxy, which wakes a stopped container.
    /// Polling the list that way would hold every container open and undo the
    /// idle spin-down the whole code plane is built on. Restricting the
    /// aggregate to running containers costs nothing real — a container that
    /// is down has no live turn, so it has nothing parked on an ask.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, [`CodeError::Status`] on a non-2xx
    /// answer — 401 for a wrong `password`, 404 from a manager too old to
    /// have this route — and [`CodeError::Other`] for a 2xx body that is not
    /// the contracted shape. The permissions array is required, with nonblank
    /// chat, permission and session IDs on each ask. The unreachable list is
    /// optional. A single container that fails to answer does
    /// **not** fail the aggregate: the manager names it in
    /// [`PermissionReport::unreachable`] and still returns 200.
    pub async fn pending_permissions(&self) -> Result<PermissionReport, CodeError> {
        Self::decode_permission_report(
            Self::required_json(
                self.req(reqwest::Method::GET, "/api/permissions")
                    .send()
                    .await?,
            )
            .await?,
        )
    }

    /// The caller clears cards absent from the report. Only an explicit
    /// permission list with addressable asks can establish that absence.
    pub(super) fn decode_permission_report(body: Value) -> Result<PermissionReport, CodeError> {
        if !body["permissions"].is_array() {
            return Err(CodeError::Other(
                "bad permission aggregate: expected a permissions array".into(),
            ));
        }
        let report: PermissionReport = serde_json::from_value(body)
            .map_err(|e| CodeError::Other(format!("bad permission aggregate: {e}")))?;
        for ask in &report.permissions {
            require_id(&ask.chat_id, "chat")?;
            ask.permission.validate_target()?;
        }
        Ok(report)
    }

    /// Create a chat on `repo` with `task` as its opening instruction.
    /// `model` is `provider/model`; `None` leaves the manager's default.
    /// `base_branch` is the ref the chat's own branch is cut from; `None` is
    /// the repo's default HEAD.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout,
    /// [`CodeError::Status`] on a non-2xx answer — 403 for a repo outside the
    /// allowlist, 400 for a base branch that is malformed or does not exist,
    /// 401 for a wrong `password` — and [`CodeError::Other`] if the created
    /// chat's payload does not decode as a [`ChatMeta`] with a nonblank ID.
    /// The manager checks the base *before* it builds anything, so a refusal
    /// leaves no half-built chat behind.
    pub async fn create_chat(
        &self,
        repo: &str,
        task: &str,
        model: Option<&str>,
        base_branch: Option<&str>,
    ) -> Result<ChatMeta, CodeError> {
        let mut body = json!({"repo": repo, "task": task});
        if let Some(m) = model {
            body["model"] = json!(m);
        }
        // Omitted rather than sent empty: a manager that does not understand
        // the field must cut from the repo's default, and `""` is a branch
        // name it would go looking for.
        if let Some(b) = base_branch.filter(|b| !b.is_empty()) {
            body["base"] = json!(b);
        }
        let v = Self::required_json(
            self.req(reqwest::Method::POST, "/api/chats")
                .json(&body)
                .send()
                .await?,
        )
        .await?;
        decode_target(v, "chat")
    }

    /// Start a stopped chat's container. Any request to the chat wakes it
    /// anyway; this is the explicit form, useful to pay the start cost early.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure, or if the container start
    /// outruns the client's 150s request timeout; [`CodeError::Status`] on a
    /// non-2xx answer (404 for a `chat_id` the manager does not know).
    pub async fn wake_chat(&self, chat_id: &str) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        Self::action_result(
            self.req(reqwest::Method::POST, &format!("/api/chats/{chat_id}/wake"))
                .send()
                .await?,
        )
        .await
    }

    /// Stop a running chat's container; its workspace and branch survive.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for a `chat_id` the
    /// manager does not know).
    pub async fn stop_chat(&self, chat_id: &str) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        Self::action_result(
            self.req(reqwest::Method::POST, &format!("/api/chats/{chat_id}/stop"))
                .send()
                .await?,
        )
        .await
    }

    /// Delete a chat. With `purge`, its workspace is discarded too.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer (404 for a `chat_id` the
    /// manager does not know).
    pub async fn delete_chat(&self, chat_id: &str, purge: bool) -> Result<(), CodeError> {
        require_id(chat_id, "chat")?;
        let q = if purge { "?purge=1" } else { "" };
        Self::action_result(
            self.req(reqwest::Method::DELETE, &format!("/api/chats/{chat_id}{q}"))
                .send()
                .await?,
        )
        .await
    }

    /// The pull requests **this chat's branch** has produced
    /// (`GET /api/chats/<id>/pulls`), newest first.
    ///
    /// A manager route, not a proxied one: the manager makes these calls to
    /// GitHub itself with its own credential, so asking costs nothing on the
    /// container and — the property the whole feature hangs on — does not wake
    /// a sleeping chat. That is why a chat can carry a pull-request count the
    /// moment it is opened, while the diff has to wait for a container.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 404 for a `chat_id` the manager does not know, 409 when the
    /// chat's repo has left the allowlist (there is no clone URL left to ask
    /// GitHub about), 502 when GitHub is unreachable or refuses the
    /// credential. An entry that does not decode is dropped on its own rather
    /// than collapsing the list, the same way [`CodeClient::diff`] does it.
    pub async fn pulls(&self, chat_id: &str) -> Result<Vec<PullRequest>, CodeError> {
        require_id(chat_id, "chat")?;
        let body = Self::required_json(
            self.req(reqwest::Method::GET, &format!("/api/chats/{chat_id}/pulls"))
                .send()
                .await?,
        )
        .await?;
        if !body["pulls"].is_array() {
            return Err(CodeError::Other("expected a pull request list".into()));
        }
        Ok(parse_pulls(&body))
    }

    /// **Every** chat's pull requests in one request (`GET /api/pulls`), keyed
    /// by chat id.
    ///
    /// The manager answers this one out of the cache its own sweep thread
    /// fills, so it costs a dict read and spends **no GitHub call at any
    /// rate** — which is what makes it the route a whole board may poll, and
    /// what retires the app's per-chat fan-out over the route above.
    /// [`Self::pulls`] itself stays and is unchanged: that is the interactive
    /// request, made because a reader just opened one chat, and it may spend
    /// GitHub calls for exactly that reason.
    ///
    /// An explicit empty array clears that chat's pulls. A malformed list
    /// is omitted so the caller keeps the last answer for that chat.
    ///
    /// **A chat with no entry in the map was not answered for.** The manager
    /// names it in `unreachable` (asked, would not say — retryable) or in
    /// `no_remote` (nothing to ask: a `_probe` chat, or a repo that left the
    /// allowlist — settled, and not the same fact), and it is never given an
    /// empty list, because an empty list means "nothing is open" and a failure
    /// is not that. Neither list is decoded here, and that is a decision rather
    /// than an omission: the caller merges this map into what it already has,
    /// so a chat missing from it keeps its last answer — which is what
    /// `unreachable` asks for — and one that never had an answer stays at "not
    /// asked", which is what `no_remote` asks for.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] if the gateway is unreachable or the request
    /// outruns the client timeout, and [`CodeError::Status`] on a non-2xx
    /// answer — 401 for a wrong `password`, 404 from a manager predating the
    /// route. A GitHub outage is **not** an error here: this serves a cache and
    /// the failure is per chat, already on the wire, and already handled by the
    /// paragraph above. A valid JSON body outside the contracted shape yields an
    /// empty map rather than an error, for `parse_pulls_by_chat`'s reason.
    pub async fn all_pulls(
        &self,
    ) -> Result<std::collections::HashMap<String, Vec<PullRequest>>, CodeError> {
        let body =
            Self::required_json(self.req(reqwest::Method::GET, "/api/pulls").send().await?).await?;
        Ok(parse_pulls_by_chat(&body))
    }

    /// Merge one of this chat's pull requests
    /// (`POST /api/chats/<id>/pulls/<n>/merge`).
    ///
    /// The empty body takes the manager's merge method. The manager checks
    /// that `number` is really on this chat's branch before it does anything,
    /// so this cannot be used to merge a pull request that has nothing to do
    /// with the chat whose id is in the path.
    ///
    /// A scalar gateway response retains the unconfirmed default outcome.
    /// A caller must corroborate a positive result before reporting success.
    ///
    /// # Errors
    ///
    /// [`CodeError::Http`] on transport failure or timeout, and
    /// [`CodeError::Status`] on a non-2xx answer — 404 for an unknown chat or
    /// a pull request that is not on its branch, 409 when the pull request is
    /// not in a state that can be merged, 422 when GitHub itself refused
    /// (branch protection, a required review, a head that moved), 502 when
    /// GitHub is unreachable. Use [`CodeError::message`] for what to show.
    /// [`CodeError::Other`] for malformed JSON or incompatible field types.
    pub async fn merge_pull(&self, chat_id: &str, number: u64) -> Result<MergeOutcome, CodeError> {
        require_id(chat_id, "chat")?;
        let body = Self::required_json(
            self.req(
                reqwest::Method::POST,
                &format!("/api/chats/{chat_id}/pulls/{number}/merge"),
            )
            .json(&json!({}))
            .send()
            .await?,
        )
        .await?;
        if !body.is_object() && !body.is_array() {
            return Ok(MergeOutcome::default());
        }
        // Struct deserialization also accepts positional arrays. Only named
        // fields on manager objects carry evidence of a completed merge.
        if !body.is_object() || (!body["pull"].is_null() && !body["pull"].is_object()) {
            return Err(CodeError::Other(
                "expected a merge object and optional pull object".into(),
            ));
        }
        decode(body, "merge")
    }
}
