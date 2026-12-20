//! Wire types for the base Agent Client Protocol (ACP) as served by
//! `goose serve`.
//!
//! Field names on the wire are camelCase; enum discriminants are `snake_case`.
//! Discriminated unions are internally tagged: `ContentBlock` by `type`,
//! session updates by `sessionUpdate`. Base ACP is uniformly camelCase by
//! specification, so the blanket `#[serde(rename_all = "camelCase")]` on the
//! types here is a statement of that spec — unlike goose's own namespace,
//! where casing varies per type and the rule is the opposite (see
//! [`crate::goose`]).

mod config;
mod session;

pub use config::*;
pub use session::*;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A block of prompt/message content (ACP `ContentBlock`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    /// Prose or streamed message text, tagged `text` on the wire.
    Text {
        /// The chunk's message text. A long message arrives as streamed chunks,
        /// and each one is its own `Text` here.
        text: String,
        /// MCP's annotations (audience, priority), omitted from the wire when
        /// absent and never consumed by this client.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        annotations: Option<Value>,
        /// ACP's `_meta` extension slot, kept as raw JSON; `None` when the
        /// server sent none.
        #[serde(rename = "_meta", default, skip_serializing_if = "Option::is_none")]
        meta: Option<Value>,
    },
    /// A base64-encoded image, tagged `image` on the wire.
    Image {
        /// The image bytes, base64, sent under `data`.
        data: String,
        /// The image's media type, spelled `mimeType` on the wire.
        #[serde(rename = "mimeType")]
        mime_type: String,
        /// A URI naming the image, omitted when `None` — this client's own
        /// blocks never carry one, because the agent cannot resolve a path
        /// on the phone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uri: Option<String>,
        /// ACP's `_meta` extension slot, kept as raw JSON; `None` when the
        /// server sent none.
        #[serde(rename = "_meta", default, skip_serializing_if = "Option::is_none")]
        meta: Option<Value>,
    },
    /// A base64-encoded audio clip, tagged `audio` on the wire.
    Audio {
        /// The audio bytes, base64, sent under `data`.
        data: String,
        /// The audio's media type, spelled `mimeType` on the wire.
        #[serde(rename = "mimeType")]
        mime_type: String,
        /// Everything else the block carries, kept by `#[serde(flatten)]` so
        /// an unmodelled field parses instead of failing the whole block.
        #[serde(flatten)]
        extra: serde_json::Map<String, Value>,
    },
    /// A link to a resource that stays where it is, tagged `resource_link`
    /// on the wire.
    ResourceLink {
        /// The address the link opens.
        uri: String,
        /// A display name for the `uri`, omitted when `None` — the
        /// transcript falls back to the URI itself.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Everything else the block carries, kept by `#[serde(flatten)]` so
        /// an unmodelled field parses instead of failing the whole block.
        #[serde(flatten)]
        extra: serde_json::Map<String, Value>,
    },
    /// An embedded resource — MCP's `ResourceContents` carried verbatim,
    /// tagged `resource` on the wire.
    Resource {
        /// The resource object itself, left raw because MCP types it as
        /// either `TextResourceContents` (carrying `text`) or
        /// `BlobResourceContents` (carrying a base64 `blob`).
        resource: Value,
        /// Everything else the block carries, kept by `#[serde(flatten)]` so
        /// an unmodelled field parses instead of failing the whole block.
        #[serde(flatten)]
        extra: serde_json::Map<String, Value>,
    },
}

impl ContentBlock {
    /// Plain-text rendering of the block for a chat transcript.
    pub fn text_repr(&self) -> String {
        match self {
            Self::Text { text, .. } => text.clone(),
            Self::Image { mime_type, .. } => format!("[image: {mime_type}]"),
            Self::Audio { mime_type, .. } => format!("[audio: {mime_type}]"),
            Self::ResourceLink { uri, name, .. } => {
                format!("[{}]({uri})", name.as_deref().unwrap_or(uri))
            }
            Self::Resource { resource, .. } => resource
                .get("text")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    // A blob has no text to show, but it does have a name.
                    // "[resource]" for every attached PDF told the reader
                    // nothing about which one.
                    Some(format!(
                        "[{}]",
                        resource.get("uri").and_then(Value::as_str)?
                    ))
                })
                .unwrap_or_else(|| "[resource]".to_string()),
        }
    }

    /// Wraps plain text as a `Text` block with no annotations and no `_meta`.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            annotations: None,
            meta: None,
        }
    }

    /// An attached image. `data` is base64 of the file's bytes.
    ///
    /// By value, not by reference: the agent runs on another machine and
    /// cannot open a path on this phone, so `uri` is left off entirely
    /// rather than carrying a name the agent would be unable to resolve.
    #[must_use]
    pub fn image(data: impl Into<String>, mime_type: impl Into<String>) -> Self {
        Self::Image {
            data: data.into(),
            mime_type: mime_type.into(),
            uri: None,
            meta: None,
        }
    }

    /// An attached text file, as an embedded resource — MCP's
    /// `TextResourceContents`, which ACP embeds verbatim. `uri` is what the
    /// agent will call the file, so it carries the name the picker gave it.
    #[must_use]
    pub fn resource_text(uri: &str, mime_type: &str, text: &str) -> Self {
        Self::Resource {
            resource: serde_json::json!({
                "uri": uri,
                "mimeType": mime_type,
                "text": text,
            }),
            extra: serde_json::Map::new(),
        }
    }

    /// An attached binary file — MCP's `BlobResourceContents`, whose `blob`
    /// is base64. Used for anything that is neither an image nor text (a PDF
    /// today), so the agent at least receives the bytes and the name.
    #[must_use]
    pub fn resource_blob(uri: &str, mime_type: &str, blob: &str) -> Self {
        Self::Resource {
            resource: serde_json::json!({
                "uri": uri,
                "mimeType": mime_type,
                "blob": blob,
            }),
            extra: serde_json::Map::new(),
        }
    }

    /// Whether this block is an attachment rather than prose — an image, an
    /// audio clip, a linked resource or an embedded one.
    ///
    /// The transcript renders those as attachments beside the message rather
    /// than as the `text_repr` placeholder that used to stand in for them.
    #[must_use]
    pub const fn is_attachment(&self) -> bool {
        !matches!(self, Self::Text { .. })
    }
}

/// A streamed message chunk (`agent_message_chunk` / `agent_thought_chunk` /
/// `user_message_chunk`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageChunk {
    /// The chunk's body — prose blocks in practice, but any `ContentBlock`,
    /// so a replayed user chunk can be an attachment block.
    pub content: ContentBlock,
    /// `messageId` on the wire, `None` when the server sent none: goose tags
    /// each streamed message with one, and the transcript folds chunks of
    /// the same message into one bubble by it.
    #[serde(default)]
    pub message_id: Option<String>,
    /// The chunk's `_meta`, kept as raw JSON and `None` when absent; goose
    /// addresses its `goose` namespace there — a `created` timestamp beside
    /// the message id — and nothing here reads it.
    #[serde(rename = "_meta", default)]
    pub meta: Option<Value>,
}

/// A `tool_call` or `tool_call_update` payload. In updates every field except
/// `tool_call_id` is optional, so everything is lenient here.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolCallUpdate {
    /// The server's id for the call (`toolCallId`), the key later
    /// `tool_call_update` notifications match against.
    pub tool_call_id: String,
    /// A human-readable summary of the call — `shell: ls`, a file path —
    /// `None` when the server sent none.
    pub title: Option<String>,
    /// The call's class per ACP's tool vocabulary — `execute`, `read`,
    /// `edit`, `delete`, `move`, `search`, `fetch`, `think`, `other` — or
    /// `None` when goose sent no `kind` at all.
    pub kind: Option<String>,
    /// Where the call stands — goose sends `pending`, `in_progress`,
    /// `completed` or `failed` — `None` while an update omits the field.
    pub status: Option<String>,
    /// The `content` entries, carried as raw JSON (ACP `ToolCallContent`
    /// objects) and decoded by hand in `contents()`, which keeps only the
    /// entry shapes this client knows; `None` when there were none.
    pub content: Option<Vec<Value>>,
    /// Locations on disk the call is said to touch — files and line
    /// ranges, still raw JSON; nothing in this client consumes them.
    pub locations: Option<Vec<Value>>,
    /// The arguments the tool was invoked with, under the wire key
    /// `rawInput` and left untyped so any tool's schema can be rendered
    /// from them.
    pub raw_input: Option<Value>,
    /// The call's undecorated result, under the wire key `rawOutput` —
    /// goose puts things like a `stdout` object there — read when
    /// `content` arrived empty.
    pub raw_output: Option<Value>,
    /// The call's `_meta`, kept as raw JSON: goose's `toolCall` entry
    /// there names the underlying tool, which `tool_name()` digs out.
    #[serde(rename = "_meta")]
    pub meta: Option<Value>,
}

/// A file edit as ACP describes one: where, what it was, and what it became.
///
/// BOTH HALVES, WHICH IS THE WHOLE POINT OF THE TYPE. `oldText` used to be
/// read nowhere in this workspace: [`ToolCallUpdate::content_text`] turned a
/// `{"type":"diff"}` block into `"[diff: " + path + "]"` followed by `newText`
/// and threw the rest away, so by the time an edit reached a transcript there
/// were no `−` lines to colour and no counts to add up. That did not make the
/// mockups' inline diff card unbuilt; it made it **unbuildable**, one crate
/// away from where the data arrives. #191 is that finding and this is its
/// answer.
///
/// Every field is optional because the server may omit any of them and a
/// half-described edit is still worth showing. `old_text: None` is a file that
/// did not exist before — every line an addition — and is a different claim
/// from `Some("")`, which is a file that existed and was empty; a renderer
/// that wants to say "new file" needs to be able to tell those apart, so the
/// `Option` is kept rather than flattened to a default.
///
/// Serde derives for the reason `ChatItem` in the app has them: a decoded diff
/// that reaches a transcript has to survive the Code tab's on-device cache.
/// The decode from the WIRE is hand-written in [`ToolCallUpdate::contents`] and
/// per-field, not `serde_json::from_value` over the whole object — a block
/// whose `path` is a number must still yield its `newText`, and a whole-struct
/// parse would drop both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FileDiff {
    /// The file that was edited, or `None` when the server sent no
    /// readable path — a pathless diff still displays, under the name
    /// `file`.
    pub path: Option<String>,
    /// What the file contained before the edit (`oldText` on the wire),
    /// the half a diff card colors as deletions; `None` is a file that
    /// did not exist before, which is unlike `Some("")`, an empty file.
    pub old_text: Option<String>,
    /// What replaced it (`newText` on the wire), absent when the server
    /// described the edit without its result.
    pub new_text: Option<String>,
}

impl FileDiff {
    /// What to call the file when the server named no path.
    ///
    /// `"file"` is the word [`ToolCallUpdate::content_text`] has always used
    /// for a pathless diff, kept here so the display string has one definition
    /// rather than two that can drift.
    #[must_use]
    pub fn display_path(&self) -> &str {
        self.path.as_deref().unwrap_or("file")
    }
}

/// One entry of a tool call's `content` array — ACP's `ToolCallContent`, as a
/// type rather than as a line of prose.
///
/// The three shapes the protocol defines, and only the ones this client can
/// read: an entry with an unknown `type`, or a `content` entry whose body is
/// not a [`ContentBlock`], yields nothing at all. That is the same silence
/// [`ToolCallUpdate::content_text`] has always kept, and it is deliberate — a
/// tool result must not be emptied by one entry a newer goose added to it.
///
/// Serde derives for [`FileDiff`]'s reason, one level up: `ChatItem::Tool` in
/// the app now carries a `Vec<Self>` beside the flat string, and that item is
/// what the Code tab's on-device transcript cache holds. **These derive the
/// CACHE's shape, not the wire's** — externally tagged, because the wire's own
/// tag is `type` and [`ContentBlock`] has already claimed that key inside the
/// `Content` variant; an internal tag here would collide with it. The decode
/// from the wire stays hand-written in [`ToolCallUpdate::contents`] and does
/// not go through this impl.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolCallContent {
    /// `{"type":"content"}` — a message block the tool produced.
    Content(ContentBlock),
    /// `{"type":"diff"}` — a file edit, both halves.
    Diff(FileDiff),
    /// `{"type":"terminal"}` — output that lives in a terminal on the agent's
    /// machine.
    ///
    /// A UNIT VARIANT, and `terminalId` is a recorded drop rather than an
    /// oversight. Reading that output means `terminal/output` and a terminal
    /// this client never creates, releases or waits on; carrying the id would
    /// be a handle to a resource nothing here can open. When something does
    /// attach to one, the id goes on this variant and this paragraph comes
    /// out.
    Terminal,
}

/// One string field of a JSON object, when it is a string.
///
/// Per FIELD and not per object, which is [`FileDiff`]'s own note: the flatten
/// this replaces read `path` and `newText` independently, so a block with a
/// numeric `path` still showed its new text. Keeping that leniency is what
/// makes this change invisible to the phone.
fn string_at(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

impl ToolCallUpdate {
    /// Name of the underlying goose tool, e.g. `developer__shell`, when present.
    #[must_use]
    pub fn tool_name(&self) -> Option<&str> {
        self.meta
            .as_ref()?
            .get("goose")?
            .get("toolCall")?
            .get("toolName")?
            .as_str()
    }

    /// The `content` entries this client understands, decoded.
    ///
    /// The structured half of what [`content_text`](Self::content_text)
    /// renders, and the one that keeps `oldText`. Entries arrive in the order
    /// the server sent them and the ones this client cannot read are dropped,
    /// so an empty vector means "nothing here to show" and not "nothing here".
    #[must_use]
    pub fn contents(&self) -> Vec<ToolCallContent> {
        self.content
            .iter()
            .flatten()
            .filter_map(|item| match item.get("type").and_then(Value::as_str) {
                Some("content") => {
                    serde_json::from_value::<ContentBlock>(item.get("content")?.clone())
                        .ok()
                        .map(ToolCallContent::Content)
                }
                Some("diff") => Some(ToolCallContent::Diff(FileDiff {
                    path: string_at(item, "path"),
                    old_text: string_at(item, "oldText"),
                    new_text: string_at(item, "newText"),
                })),
                Some("terminal") => Some(ToolCallContent::Terminal),
                _ => None,
            })
            .collect()
    }

    /// Concatenated human-readable text from the `content` entries.
    ///
    /// Written over [`contents`](Self::contents) rather than over the raw
    /// JSON, so the display string and the structure can no longer disagree
    /// about what a tool call contained. Byte for byte what it produced
    /// before — which is the promise this refactor is under, because
    /// `src/views/chat.rs` renders this into the phone's tool card and the
    /// phone's markup must not move.
    #[must_use]
    pub fn content_text(&self) -> String {
        let mut out = String::new();
        for item in self.contents() {
            if !out.is_empty() {
                out.push('\n');
            }
            match item {
                ToolCallContent::Content(block) => out.push_str(&block.text_repr()),
                ToolCallContent::Diff(diff) => {
                    out.push_str("[diff: ");
                    out.push_str(diff.display_path());
                    out.push(']');
                    if let Some(new_text) = &diff.new_text {
                        out.push('\n');
                        out.push_str(new_text);
                    }
                }
                ToolCallContent::Terminal => out.push_str("[terminal output]"),
            }
        }
        out
    }
}

/// One `session/update` notification payload, dispatched on its
/// `sessionUpdate` tag. Unknown variants are preserved rather than dropped.
#[derive(Debug, Clone)]
pub enum SessionUpdate {
    /// Tag `user_message_chunk`: one piece of the user's own turn,
    /// replayed back while a session loads.
    UserMessageChunk(MessageChunk),
    /// Tag `agent_message_chunk`: streamed prose of the reply as it
    /// builds.
    AgentMessageChunk(MessageChunk),
    /// Tag `agent_thought_chunk`: streamed reasoning, kept apart from
    /// what the agent said out loud.
    AgentThoughtChunk(MessageChunk),
    /// Tag `tool_call`: the announcement of a call, with the id later
    /// revisions revise it by.
    ToolCall(ToolCallUpdate),
    /// Tag `tool_call_update`: a revision of a call already announced.
    ToolCallUpdate(ToolCallUpdate),
    /// Tag `plan`: the agent's task list, kept raw.
    Plan(Value),
    /// Tag `session_info_update`: session metadata on the move, chiefly
    /// an auto-generated title.
    SessionInfoUpdate(SessionInfoUpdate),
    /// Tag `usage_update`: the working turn's token spend and context
    /// window fill, kept raw.
    UsageUpdate(Value),
    /// Tag `current_mode_update`: which agent mode is in force now,
    /// kept raw.
    CurrentModeUpdate(Value),
    /// Tag `config_option_update`: the session's configuration options
    /// re-sent in full after any change — where a picker refresh comes
    /// from.
    ConfigOptionUpdate(Value),
    /// Tag `available_commands_update`: the slash commands the agent
    /// accepts, kept raw.
    AvailableCommandsUpdate(Value),
    /// Any payload this crate could not type — a tag it does not know,
    /// or a known tag whose body failed to parse — kept whole rather
    /// than dropped.
    Unknown {
        /// The `sessionUpdate` string that routed here, or the empty
        /// string when the notification carried no such field.
        tag: String,
        /// The payload exactly as it arrived, whatever the tag turned
        /// out to be.
        raw: Value,
    },
}

/// Deserialize a whole `session/update` payload into one of the typed
/// variants, or `None` if it does not fit the shape that tag implies.
fn parse<T: serde::de::DeserializeOwned>(raw: &Value) -> Option<T> {
    serde_json::from_value(raw.clone()).ok()
}

impl SessionUpdate {
    /// Dispatches one `session/update` notification on its `sessionUpdate`
    /// tag. A missing or unrecognised tag, and a known tag whose body does
    /// not fit the shape it implies, all fall to [`SessionUpdate::Unknown`] —
    /// every input becomes an event, and nothing is dropped.
    pub fn from_value(raw: Value) -> Self {
        let tag = raw
            .get("sessionUpdate")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        match tag.as_str() {
            "user_message_chunk" => match parse::<MessageChunk>(&raw) {
                Some(c) => Self::UserMessageChunk(c),
                None => Self::Unknown { tag, raw },
            },
            "agent_message_chunk" => match parse::<MessageChunk>(&raw) {
                Some(c) => Self::AgentMessageChunk(c),
                None => Self::Unknown { tag, raw },
            },
            "agent_thought_chunk" => match parse::<MessageChunk>(&raw) {
                Some(c) => Self::AgentThoughtChunk(c),
                None => Self::Unknown { tag, raw },
            },
            "tool_call" => match parse::<ToolCallUpdate>(&raw) {
                Some(c) => Self::ToolCall(c),
                None => Self::Unknown { tag, raw },
            },
            "tool_call_update" => match parse::<ToolCallUpdate>(&raw) {
                Some(c) => Self::ToolCallUpdate(c),
                None => Self::Unknown { tag, raw },
            },
            "session_info_update" => match parse::<SessionInfoUpdate>(&raw) {
                Some(c) => Self::SessionInfoUpdate(c),
                None => Self::Unknown { tag, raw },
            },
            "plan" => Self::Plan(raw),
            "usage_update" => Self::UsageUpdate(raw),
            "current_mode_update" => Self::CurrentModeUpdate(raw),
            "config_option_update" => Self::ConfigOptionUpdate(raw),
            "available_commands_update" => Self::AvailableCommandsUpdate(raw),
            _ => Self::Unknown { tag, raw },
        }
    }
}

/// One choice offered by a `session/request_permission` request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionOption {
    /// The choice's id, spelled `optionId` on the wire and echoed back to
    /// the agent when the user picks this one.
    pub option_id: String,
    /// The label the agent wrote for the button, `None` when it offered
    /// the choice with no words and the display then falls back to
    /// `kind` or the raw id.
    #[serde(default)]
    pub name: Option<String>,
    /// Which grant the choice represents — one of ACP's `allow_once`,
    /// `allow_always`, `reject_once` or `reject_always` — read for the
    /// button's styling and as a name fallback; `None` when the server
    /// sent nothing.
    #[serde(default)]
    pub kind: Option<String>,
}

/// A tool-permission request from the agent that the client must answer.
#[derive(Debug, Clone)]
pub struct PermissionRequest {
    /// JSON-RPC id of the incoming request; pass back to
    /// [`crate::AcpClient::respond_permission`].
    pub request_id: Value,
    /// The nonblank `sessionId` the request came in under.
    pub session_id: String,
    /// The call being asked about, in the same shape as a `tool_call`
    /// update, with a required nonblank `toolCallId`.
    pub tool_call: ToolCallUpdate,
    /// At least one choice, with distinct nonblank IDs in server order.
    pub options: Vec<PermissionOption>,
}

impl PermissionRequest {
    pub(crate) fn decode(request_id: Value, params: &Value) -> Option<Self> {
        let session_id = params.get("sessionId")?.as_str()?;
        let tool = params.get("toolCall")?;
        let choices = params.get("options")?;
        if session_id.trim().is_empty()
            || !tool.is_object()
            || !choices.as_array()?.iter().all(Value::is_object)
        {
            return None;
        }
        let tool_call: ToolCallUpdate = serde_json::from_value(tool.clone()).ok()?;
        let options: Vec<PermissionOption> = serde_json::from_value(choices.clone()).ok()?;
        let mut ids = std::collections::HashSet::new();
        if tool_call.tool_call_id.trim().is_empty()
            || options.is_empty()
            || options
                .iter()
                .any(|o| o.option_id.trim().is_empty() || !ids.insert(&o.option_id))
        {
            return None;
        }
        Some(Self {
            request_id,
            session_id: session_id.to_owned(),
            tool_call,
            options,
        })
    }
}

/// Result of `initialize`.
#[derive(Debug, Clone)]
pub struct InitializeInfo {
    /// The agent's own name from `agentInfo/name` in the response,
    /// defaulting to `"goose"` when the server did not send one.
    pub agent_name: String,
    /// The agent's version, likewise from `agentInfo` in the response,
    /// an empty string when the server sent no version.
    pub agent_version: String,
    /// The whole `initialize` response, kept for anything beyond these two
    /// parsed fields.
    pub raw: Value,
}

/// Who ended the connection.
///
/// The distinction is not cosmetic and it is not derivable upstack. An app
/// that reports a lost turn has to be certain it is not reporting one the
/// user threw away, and the app's own `want_connected` flag cannot tell it:
/// reconnecting from Settings closes the live client while that flag is still
/// true, so "we wanted to be connected and are not" covers both a dropped
/// tailnet and a deliberate press of Connect. The transport is the only layer
/// that knows, so it is the layer that says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisconnectCause {
    /// This side asked: [`crate::AcpClient::close`], or the last handle being
    /// dropped.
    Local,
    /// The socket ended under us — EOF, a stream error, a Close frame from
    /// the server, a failed send, or the keepalive giving up.
    Transport,
}

/// Events surfaced to the application from the connection.
#[derive(Debug)]
pub enum AcpEvent {
    /// `session/update` notification.
    Update {
        /// The session the change belongs to, from the notification
        /// params' `sessionId`.
        session_id: String,
        /// The decoded payload, `sessionUpdate`-dispatched; anything this
        /// crate cannot type stays readable as [`SessionUpdate::Unknown`].
        update: SessionUpdate,
    },
    /// `_goose/unstable/session/update` notification (token usage, status
    /// messages). Payload is the raw `update` object tagged by `sessionUpdate`.
    GooseUpdate {
        /// The session the payload belongs to, from the params'
        /// `sessionId`.
        session_id: String,
        /// The raw `update` object, left untyped because the
        /// goose-unstable vocabulary changes faster than this crate can
        /// type it.
        update: Value,
    },
    /// The agent asks permission to run a tool; answer with
    /// [`crate::AcpClient::respond_permission`].
    Permission(PermissionRequest),
    /// The agent cancelled one of its own outstanding requests
    /// (`$/cancel_request`), e.g. a permission prompt that timed out.
    RequestCancelled {
        /// The JSON-RPC id of the cancelled request, carried as
        /// `requestId` in the notification; for a cancelled prompt it
        /// matches the id in [`AcpEvent::Permission`].
        request_id: Value,
    },
    /// The connection is gone. No further events will arrive.
    Disconnected {
        /// A human-readable line about how the socket ended.
        reason: String,
        /// Which side ended it, the question [`DisconnectCause`] exists
        /// to answer; a lost turn must not be reported for one the user
        /// deliberately closed.
        cause: DisconnectCause,
    },
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test assertions: a failing unwrap or a wrong-variant panic is the failing check"
)]
mod tests;
