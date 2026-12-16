# Goose Mobile vocabulary and naming

Use this reference for code, files, UI copy, tests, issues and documentation in `goose-phone-app`. Each term appears alongside the names to use in code.

[Product and navigation](#product-and-navigation) · [Connection and trust](#connection-and-trust) · [Chats and sessions](#chats-sessions-and-turns) · [Permissions](#tool-permissions) · [Goose features](#goose-features) · [Naming conventions](#naming-conventions) · [Before a rename](#before-a-rename)

**Before introducing a name**, search this document, the owning module and its callers. Reuse the established term when the meaning and scope match. Call existing APIs by their current names, even where the preferred spelling differs. Avoid creating a wrapper just to introduce a synonym.

The examples guide new work. The [naming audit](docs/review-findings.md#naming) records proposals for existing code. The [keeper terminology](#the-keeper-and-its-notifications) belongs to a proposed architecture.

## Language

### Product and navigation

| Term | Meaning | Naming guidance |
| --- | --- | --- |
| Goose Mobile | The app. | `goose-phone-app` is the repository, `goose-mobile` the Rust package and binary, and `com.goosemobile.app` the bundle ID. |
| Goose | The primary agent backend. The **Goose server** runs `goose serve`. The phone is the **ACP client**. | Use `goose` for the executable and preserve the lowercase spelling in existing product copy. |
| Code | The secondary area for code agents. The **Code server** is the endpoint in Settings. Its **manager** owns Code chats and routes requests to each chat’s **OpenCode server**. | Use `OpenCode` for the per-chat service. The **host** is the machine running services. Avoid “brain” as a new service name. |
| Shell | The platform-specific UI around shared views. The mobile shell runs on iOS and Android. The desktop shell is in development. | Qualify shell-specific behavior with `mobile` or `desktop`. |
| Destination | A named place in the [navigation registry](src/nav.rs#L576). | Use **Chats**, **Code**, **Recipes**, **Skills**, **Scheduler**, **Extensions** and **Settings** as displayed. |
| Screen | A particular view within a destination, such as the chat list or a chat detail. | A **tab** retains navigation state. Reserve `Plane` for the desktop grouping of destinations under Chat or Code. Neither term names a server. |
| Composer | The controls for writing and sending a message. | The **draft** is unsent text. The **attachment tray** holds pending files. |
| Attachment | A file associated with a message. A picker request, a pending file, a sent attachment and a thumbnail have different lifetimes. | Reuse `PendingAttachment` for a file ready to send and `Attachment` for a transcript record. Keep the [conversation key](src/attach.rs#L507) separate from a server ID. |

### Connection and trust

| Term | Meaning | Naming guidance |
| --- | --- | --- |
| Connect surface | The connection fields and Test connection / Save & Connect controls within **Settings**. | Use Settings for the destination and connect surface for the form. Avoid “login screen” and “Settings screen” as names for the form. |
| Pairing | First-time manual entry of the Goose server URL and secret key. Subsequent connections are reconnects. | Avoid “login”, “sign-in” and “provisioning”. |
| Goose connection | The ACP connection authenticated with the Goose **secret key**. Existing `AppCtx.client`, `conn` and `Settings.server_url` refer to Goose. | Use `connect_goose`, `goose_client`, `goose_connection`, `goose_server_url` and `goose_secret_key` in mixed code. Within a Goose-only module, `client` is clear. |
| Code connection | The connection to the Code server using the separate **Code password**. | Use `connect_code`, `code_client`, `code_connection`, `code_server_url` and `code_password`. Keep the two backends’ credentials distinct. |
| Local account | The saved selection for one backend and server on this device. It groups Code history and review marks or Goose interruption notices across reconnects. | Use **Use a different account** to change the selection. A local account does not verify a remote identity. Never use a credential or its hash to name one. |
| Live owner | The scope and connection generation allowed to update the active view. | Use `Owner` for live work. Check the current request as well when a newer request can replace a result. Never write a live connection generation into a saved account key. |
| Fingerprint pin | The expected SHA-256 fingerprint of the server’s TLS certificate. On the pinned WebSocket path the fingerprint replaces chain and hostname validation. | Distinguish `expected_fingerprint` from `fingerprint_verified`. A configured pin alone gives no proof of verification. Avoid “TOFU” or “cert pinning” as names for the value. |
| Tailscale-blind | The client accepts a server URL and credentials. Tailscale is a common route to the host. | Describe the private route in setup instructions. The app does not configure the network. |

### Chats, sessions and turns

| Term | Meaning | Naming guidance |
| --- | --- | --- |
| Chat | A conversation the user can open. The **transcript** is its ordered content. | Use **Goose chat** or **Code chat** when both backends are in scope. |
| Goose session | The server-side ACP record behind a Goose chat. The phone [connects directly over ACP](src/state.rs#L925) and loads history from the server. | Use `session_id` within Goose and `goose_session_id` when both backends are in scope. |
| Code chat | The manager’s record for a repository, branch and workspace. Some controls currently call it a “session”. Deleting the chat can also delete its workspace. | Use `chat_id` for the manager record. For a new chat, use `NewCodeChatSpec`, `repo`, `base_branch` for the starting ref, `branch` for the working branch and `initial_prompt` for the first input. |
| OpenCode session | An agent conversation inside a Code chat. A chat may exist before its session does. Sending a prompt requires [both IDs](crates/opencode-client/src/lib.rs#L1913). | Keep `session_id` distinct from `chat_id`. Use `opencode_session_id` alongside Goose sessions. Avoid `sid` and unqualified `id` when multiple IDs are present. |
| Container | The runtime hosting a chat’s OpenCode server. It can be awake with no turn in progress. | Use `is_container_running`, `wake_container` or `stop_container` for availability. |
| Message / prompt | A message is a transcript entry. A prompt is the input submitted to start a turn, including attachments. | Use `send_prompt` for submission. A draft can exist before a chat or session has an ID. |
| Start a chat | Choose whether the new conversation opens blank, opens with editable text or immediately sends a prompt. | Use `ChatStart::Blank`, `ChatStart::Draft` and `ChatStart::Send`. Only the last requests a send. Keep the returned Goose session and its client together in `PromptTarget`. |
| Draft session | A created Goose session that may be absent from the server list because it has no messages yet. | Use `DraftSession` only for the local list row. |
| Inactive Goose draft | Unsent composer text and independently picked files for a chat the user left. | Use `ChatDraft` keyed by session within the current Goose login. An existing chat can have a draft without a local row. Use `UnsentPrompt` for a submitted prompt available for review or explicit restoration. |
| Turn | One agent response to a submitted prompt, including tool calls and permission requests. **Prompt run** refers to the lifetime of this work on the server, owned by one connection in the Goose flow. | Use `turn_in_progress` and `stop_turn` for agent work. Keep cancelling a turn separate from stopping a container. See [what happens on disconnect](docs/permission-durability.md#L112). |
| Replay | Loading an existing Goose session’s history. An empty successful replay counts as complete. | Use `ReplayStatus` to distinguish loading, incomplete and complete history. A partial transcript alone does not prove completion. |
| Delivery | What the client knows about a submitted prompt. | Use `Delivery` for pending, confirmed, refused or unknown outcomes. Keep a confirmed response separate from evidence that the user message appears in history. Never automatically resend an uncertain turn. |
| Model / effort / mode | A **model** belongs to a provider. **Thinking effort** is the model’s effort setting. **Mode** is the composer control for a Goose mode or an OpenCode agent. | Use `model_id` and `provider_id` separately, or `model_ref` for a combined `provider/model`. Use `mode` for Goose or the shared control, `agent` for OpenCode and `effort` in the app. Preserve `variant` in OpenCode requests. |
| Configuration request | A request to change a provider, model, thinking effort or mode. | Use `ConfigRequest` for one choice. A successful response can confirm a choice. An independent agent notification can also change the available options. Use **unconfirmed** when the effective value remains unknown. |
| Diff / review | A diff shows file changes. **Reviewed** means the user marked that version reviewed. Opening a file only changes whether it is expanded. A **pull request** is the separate proposed branch merge. | Use `is_reviewed`, `reviewed_file_count`, `reviewed_fingerprint`, `pull_request` and `pull_number`. A reviewed patch can change. Preserve `pulls` in API routes. |

### Tool permissions

| Term | Meaning | Naming guidance |
| --- | --- | --- |
| Tool call | An agent’s invocation of a tool. A tool call may require a permission decision. | Use `tool_call_id` to identify the invocation. |
| Permission request | A pending question from a backend. Existing code also says “ask”. A **decision** is the answer. Reserve `approval` for an affirmative decision. | Use `permission_request`, `permission_decision` and `pending_permissions`. Prefix shared fields with the backend, such as `goose_pending_permissions`. |
| Permission journal | The phone’s local record of Goose requests. A record can be open, waiting for a write, lost or acknowledged. Writing records the attempt without storing the decision. Acknowledging a loss dismisses a notice and grants no permission. | Use `permission_journal` in code and preserve the storage key `lost_asks`. A journal entry (`AskRecord`) can outlive a request. Code’s `PendingAsk` represents a pending decision. |
| Live permission | A single arrival of a permission request on one connection. | Preserve the JSON type of `request_id`. Capture the owner and the arrival’s `PermissionToken` in `LivePermission`. Use `JournalKey` for the saved account, session and tool call. Never answer a request from a journal entry. |
| Request ID / tool call ID | ACP replies target a [live request](crates/goose-acp-client/src/types/mod.rs#L541). The [journal](src/ask_journal.rs#L93) tracks tool calls across connection loss. | Use `request_id` for the ACP reply and `tool_call_id` in the journal. For a Code decision use `chat_id` and the [OpenCode permission ID](crates/opencode-client/src/lib.rs#L624), `permission_id`. |

### Goose features

| Term | Meaning | Naming guidance |
| --- | --- | --- |
| Recipe | A reusable workflow that can include instructions, parameters and an initial draft. | Starting a chat from a recipe and sending its draft are separate actions. |
| Skill | A named capability. Selecting one prepares an editable invocation in the current chat or starts one if needed. | Use an action name such as `prepare_skill_draft`. |
| Schedule / scheduled job / run | A schedule defines when a recipe runs. The scheduled job is the server record. A run is one execution with its own history. | Use `schedule_id`, `scheduled_job` and `run_history`. Give the run’s session ID a separate name. Distinguish `stop_run`, `set_paused` and deleting the job. |
| Extension | A configured integration that can expose tools. | Distinguish server support, configuration, enabled state and a successful connection. |
| Extension setup | Connecting a service can require saving credentials, adding a configuration, verifying it and starting the extension. | `SetupStage` tracks which step to resume. Keep a configured or enabled extension distinct from a verified, running one. |
| Remote list | The rows from the last successful load and the state of the current request. | Use `RemoteList<T>` and `ListStatus`. An empty success is `Ready`. A refresh can keep earlier rows visible. Use `inline_error` for a message that stays on screen. |
| Scheduling support | Whether the active server supports scheduling. | Use `scheduling_unsupported` for an explicit unsupported response. A failed request alone does not establish this. Use `recipes::use_ctx()` to create the Recipes context. |
| Canned prompt | The request for a reusable prompt snippet. | Use **recipe** for this feature. Goose’s `config/prompts` edits registered system templates and cannot create a snippet library. |

### The keeper and its notifications

These terms belong to the [notification design](docs/push-notifications.md#L459). The current app uses the direct ACP connection described above.

- **Keeper** is a proposed host-side daemon that would own the prompt connection, keep permission requests durable and expose an HTTP API to the phone.
- **Single prompt path** means exactly one connection owns a session’s prompt path at a time. Concurrent owners can interleave one transcript.
- **Parked ask** is a permission request the keeper would hold until answered. The phone’s journal alone cannot keep the server’s pending request alive.
- **Turn finished** is the notification for completed work with no pending decision.
- **Blocked on ask** is the notification for work waiting on a permission decision.
- **Content-free payload** carries only a count and kind. Details would be fetched after opening the app.

## Naming conventions

### Choose verbs by effect

| Use | Meaning at a call site |
| --- | --- |
| `use_*` | A Dioxus hook called during render. Use `feature::use_ctx()` for a feature context. Name event actions by their effect, such as `prepare_skill_draft`. |
| `open_*` / `close_*` | Navigate to or dismiss a view. Include the destination when the function also initiates a load. |
| `fetch_*` / `load_*` | Fetch returns data from a source. Load puts data into feature state. Use `ensure_*_loaded` when an existing result can satisfy the request. |
| `refresh_*` / `apply_*` | Refresh requests current data again. Apply updates state from a known result. A background poll should say what it polls. |
| `create_*` / `send_*` | Create allocates a record. Send transmits a message. Name both effects when combined, such as `create_session_and_send_prompt`. A prepared draft has not been sent. |
| `is_*`, `has_*`, `can_*`, `should_*` | State, presence, capability and a policy decision, respectively. A count ends in `_count`. Use an explicit state when a boolean would hide “unknown”. |

Name the result a caller actually gets. For example, `request_started` describes a boolean returned after queuing a request. `delivered` would promise a server acknowledgement. At a consequential call such as deleting a workspace, prefer an explicit operation or named option over an unexplained `true`.

### Keep names readable in context

- **Rust.** Use `snake_case` for modules, files, fields, methods and locals, `UpperCamelCase` for types, variants and Dioxus components, and `SCREAMING_SNAKE_CASE` for constants and statics. Follow established spellings such as `AcpClient`, `CodeClient`, `AppCtx` and `session_id`. Keep protocol initialisms uppercase in prose, including ACP, TLS and SSE.
- **Scope.** Prefer `recipes::Ctx` and `scheduler::Screen` when qualified. Use a descriptive import alias if both are needed locally. A shared struct needs enough context to distinguish its fields. Keep the subject in long functions, closures that outlive a screen and values used after an `await`. Short names such as `ctx`, `i` and `err` work in small, obvious scopes.
- **Time and ownership.** Include units on raw numbers, such as `elapsed_ms`, `updated_at_secs` and `size_bytes`. Prefer `Duration` for intervals. Use `_generation` for stale-response checks, `_id` for identity and `_index` for position. A timestamp, request generation and stream owner can all be integers with different meanings.
- **Files and folders.** Match the feature name, as in `src/skills.rs` and `src/views/skills.rs`. Keep shared logic under the feature, views under `views/`, platform UI under `shell/` and independent clients and mocks under `crates/`. Choose the subject over `misc`, `helpers` or `common` for a new module. Cargo’s existing `tests/common/mod.rs` is intentional shared test setup.
- **Components and CSS.** Match the existing component family, such as `SkillsView` and `SkillDetailView`. Use lowercase hyphenated CSS names that identify the element or state, such as `.session-title`. Preserve the [ordered desktop stylesheet prefixes](AGENTS.md#L202). In shared copy, use the displayed destination label and avoid platform-specific gestures.
- **Tooling.** Use descriptive hyphenated script filenames, `snake_case` Python and shell functions, `lowerCamelCase` JavaScript bindings and uppercase environment keys. Prefer `readScrollState(page)` over `look(p)`. Expand unfamiliar abbreviations in filenames.
- **Tests.** Name the behavior and the condition that changes it, such as `failed_session_creation_restores_draft`. A failure should be recognizable in a test runner. Use the same nouns in the fixture, test and failure message.

### Before a rename

1. Follow the identifier across the app, clients, mocks, tests, scripts and docs. Check string-based consumers too. The [scroll measurement](docs/measure-scroll-bottom.js#L83) even finds Rust functions by source text.
2. Preserve public APIs, ACP methods, routes, JSON spelling, persisted data, environment keys, bundle IDs, gallery keys and CSS/DOM hooks. For example, ACP `sessionId` and OpenCode `sessionID` can both map to Rust `session_id`. An internal rename must still read existing `lost_asks` and `code_cache` data. Use explicit serialization names or a compatible migration when needed.
3. Keep pure renames separate from behavior and UI changes. Preserve the [frozen test cases](docs/review-findings.md#when-refactoring-can-start). A changed label needs separate review and an accessibility check.
4. For a genuinely new concept, define it under [Language](#language) and distinguish it from similar terms. If two meanings are plausible, record the ambiguity in the review log for the owner. Avoid creating a competing alias.
