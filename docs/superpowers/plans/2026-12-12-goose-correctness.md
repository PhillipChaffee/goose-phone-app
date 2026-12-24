# Goose Connection and Conversation Correctness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove that Goose operations reach the right account and conversation exactly once and recover honestly from interruption.

**Architecture:** Add small ownership types at the current call sites before moving modules. Test public ACP traffic independently of the app, then prove the effects through the shared driver.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, rustls, reqwest, Tokio, ACP, serde_json.

**Spec:** [Goose Mobile review findings](../../review-findings.md#first-cases-to-lock-down) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose Mobile targets iOS and Android only. Prioritize Goose on iOS and keep Code independently usable. Desktop work belongs in Herdr.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Run Goose with Code unconfigured. Keep `settings`, `lost_asks` and `code_cache` readable. Never store passwords, secret keys or credential-derived identifiers.
- Use only throwaway TLS, synthetic chats and mock servers for fault injection. Keep unknown optional ACP fields and opaque option IDs.

## Review Focus

- **F1 · Task 1.** A malformed pin or a redirect must never send the secret to another origin.
- **F2 · Task 2.** Changing credentials at an unchanged URL must not reveal an earlier account’s state.
- **F3 · Task 4.** A late model refusal during navigation must never redirect the first prompt.
- **F4 · Task 6.** History that failed after one frame must not be treated as a complete warm reopen.
- **F5 · Task 7.** ACP integer 7 and string "7" are distinct requests even for the same tool label.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phase 2A. Use the harness plan, Tasks 1–6. Run Tasks 1–3 before dependent session work. Reproduce each inspection finding in isolation first.

## File map

- `crates/goose-acp-client/src/{tls,probe,client}.rs` and `client/session.rs` own trust, wire validation, timeouts and write status.
- `src/state/ownership.rs` names scopes, generations and destination IDs. `src/state.rs`, `src/ask_journal.rs` and `src/views/settings.rs` own active state and persistence.
- `src/{recipes,skills,scheduler,extensions,attach}.rs` and matching views own feature behavior. `tests/behavior/{goose,cross_feature}.rs` hold visible outcomes and request assertions.
- `crates/goose-acp-client/tests/` houses public protocol cases. Keep its oracle independent of production encoders.

### Contracts to settle before relying on them

Use the [harness plan](2026-12-12-test-harness.md) Tasks 2–5. For each fault exercise the same successful path first. Use `Journey::calls` for recorded requests, `visible`, `visible_count` and `draft` for UI outcomes and `relaunch` for recovery. Inspect only documented storage formats for compatibility and secret checks. Name scopes A and B and use equal session IDs deliberately. Check wire fields independently. Keep internal state assertions in private children outside the freeze.

The following internal signatures are proposed. Preserve existing public client imports and methods. For an incompatible public contract, add the typed entry point, migrate the app and examples, document compatibility behavior and keep the old surface safe. If server versions disagree on semantics, record the supported versions and defer only the affected change until resolved.

## Tasks

### Task 1: Apply the same certificate checks on both connection paths

**Coverage** · CORE-01 · NAME-01 · TYPE-01

**Files:**
- Create: `crates/goose-acp-client/tests/trust.rs`
- Modify: `crates/goose-acp-client/src/probe.rs`, `crates/goose-acp-client/src/tls.rs`, `crates/goose-acp-client/src/client.rs`, `crates/goose-acp-client/src/lib.rs`, `crates/goose-acp-client/examples/goose_smoke.rs`, `src/views/settings.rs`, `src/state.rs`
- Test: `crates/goose-acp-client/tests/trust.rs`, `tests/behavior/goose.rs`

**Interfaces:**
- Consumes: `parse_fingerprint` and the existing rustls verifier accepting `Option<[u8; 32]>`. Reuse the loopback certificate setup in the current TLS and probe tests.
- Produces: `pub async fn probe_with_fingerprint(base_url: &str, secret: &str, expected_fingerprint: Option<[u8; 32]>) -> ProbeOutcome` exported in lib.rs. `fn client_config(expected_fingerprint: Option<[u8; 32]>) -> rustls::ClientConfig` in tls.rs.

- [x] **Step 1: Write `mismatch_never_transmits_a_secret`**

Register the client case against the existing boolean probe. Separately exercise both Settings actions against a disposable server, counting credential-bearing requests on original and redirect origins. Exercise malformed hex, valid mismatch, pin on plaintext, matching pin, valid default roots, untrusted roots, 401/403, unavailable server and recovery.

```rust
assert_eq!((probe_secrets, connect_secrets, redirect_secrets), (0, 0, 0));
assert_eq!(matching_probe, ProbeOutcome::Ok);
assert_eq!(wrong_secret, ProbeOutcome::AuthFailed);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one mismatch_never_transmits_a_secret --package goose-acp-client --test trust`

Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose` separately to exercise the actual Settings paths.

Expected — The old true flag can send the synthetic secret despite a mismatch. Capture that failing case before changing the API.

- [x] **Step 3: Share trust configuration**

Pass the validated fingerprint bytes to both connectors. Use the existing rustls verifier for pinned HTTPS and WSS. Keep default verification with no pin. Disable redirects for the probe, reject invalid pins and pins without TLS before opening a socket. Require status success and authenticated 406. Preserve the 10 s connect and 15 s total probe timeouts.

- [x] **Step 4: Migrate callers**

Remove the certificate bypass. Keep legacy `probe(base_url: &str, secret: &str, pinned: bool)` safe by failing closed for true without bytes. Move the old positive self-signed case to the typed method. Update examples, documented errors and Settings.

- [x] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-acp-client
cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose
```

Expected — Both paths block mismatches before credentials and still authenticate correctly. Run `cargo check --locked -p goose-acp-client --examples`.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- crates/goose-acp-client/tests/trust.rs crates/goose-acp-client/src/probe.rs crates/goose-acp-client/src/tls.rs crates/goose-acp-client/src/client.rs crates/goose-acp-client/src/lib.rs crates/goose-acp-client/examples/goose_smoke.rs src/views/settings.rs src/state.rs tests/behavior/goose.rs
git commit -m "verify the configured certificate on both Goose connection paths"
```

### Task 2: Separate draft settings, active identity and stored ownership

**Coverage** · STATE-01 · STATE-02 · STATE-08 · CORE-08 · CROSS-02

**Files:**
- Create: `src/state/ownership.rs`, `tests/fixtures/legacy/settings.json`, `tests/fixtures/legacy/code_cache.json`, `tests/fixtures/legacy/lost_asks.json`, `tests/behavior/cross_feature.rs`
- Modify: `src/state.rs`, `src/views/settings.rs`, `src/code.rs`, `src/ask_journal.rs`, `docs/where-state-lives.md`, `tests/behavior/mod.rs`
- Test: `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: A live `AppCtx`, validated Settings and the three saved formats. Test the same URL with changed credentials as well as different hosts.
- Produces: In `src/state/ownership.rs` add `ServerScope(String)`, `ConnectionId(u64)`, `RequestId(u64)`, `GooseSessionId(String)`, `struct Owner { scope: ServerScope, connection: ConnectionId }`. `fn is_current(active: &Owner, captured: &Owner) -> bool` compares both.
- Produces: `StoredKey { scope: ServerScope, resource_id: String }` per backend namespace for durable records. Keep the journal’s additional session/tool fields in Task 7. Reserve `Owner` for live work.

- [x] **Step 1: Write `replacement_never_exposes_previous_account`**

Register `mod cross_feature;` in `tests/behavior/mod.rs` first. Load Goose chat_1 on A and leave a draft. Test B without saving, refuse replacement, then connect B with the same ID. Reverse two connection completions. Verify settings, interrupted requests, the three legacy formats and unknown ownership on restart. Never derive account identity from a credential hash.

```rust
assert_eq!(old_refresh_count, 0);
assert_eq!(b_load_ids, ["chat_1"]);
assert!(!app.visible("A-only"));
assert!(!persisted.contains("mock-secret") && !persisted.contains("mock-code-secret"));
```

- [x] **Step 2: Write `code_manager_restart_isolates_equal_chat_ids`**

Use two Code managers with the same chat ID and distinct OpenCode session IDs. Warm A’s cache, review a file and queue an approval. Switch Code alone, leave Goose configured, then cold-relaunch on B. Observe offline and waking screens before fresh history. Repeat with a different account at the same URL and a verified same-account restart. Delay A’s polls, models, repositories, chat lists and pull requests.

```rust
assert!(a_only_labels_visible_offline_or_waking.is_empty());
assert_eq!(requests_to_a_after_switch, 0);
assert_eq!(b_visible_session_text, "B-only");
assert!(same_account_cached_text_visible && same_account_mark_visible);
assert!(goose_chat_still_usable);
```

- [x] **Step 3: Check the starting behavior**

Run independently.

```bash
python3 scripts/test-inventory.py one behavior::cross_feature::replacement_never_exposes_previous_account
python3 scripts/test-inventory.py one behavior::cross_feature::code_manager_restart_isolates_equal_chat_ids
```

Expected — Current ID-only reuse can display A with zero B loads. Invalid settings can route an operation to A.

- [x] **Step 4: Confirm the identity source**

Determine whether each supported service actually supplies a stable non-secret server/account identifier and record the evidence. A URL alone cannot distinguish users. When none exists, propose explicit local profile binding and get the owner’s decision before durable reuse. Until ownership is proven, isolate prior records, preserve their bytes and use an ephemeral scope. Require same-account restart coverage before declaring persistence complete.

- [x] **Step 5: Implement isolated replacement**

Separate form values, probe target and active client. Block ambiguous actions on failure. Only the newest validated attempt replaces the client and scope atomically. Key cache and marks by stable scope and chat. Retain same-account data across reconnects. Check captured connection and request before live effects including cache writes. Isolate drafts, trays, running work, models, lists and pending permissions. Preserve verified legacy recovery.

- [x] **Step 6: Verify the result**

Repeat both focused commands. Both backends pass old-data, offline, failed replacement, same-account restart and different-account isolation cases. No automatic adoption or destructive migration.

- [x] **Step 7: Commit the reviewed change**

```bash
git add -- src/state/ownership.rs tests/fixtures/legacy/settings.json tests/fixtures/legacy/code_cache.json tests/fixtures/legacy/lost_asks.json tests/behavior/cross_feature.rs src/state.rs src/views/settings.rs src/code.rs src/ask_journal.rs docs/where-state-lives.md tests/behavior/mod.rs
git commit -m "scope connection state and storage to a verified owner"
```

### Task 3: Guard asynchronous ownership and feature lists

**Coverage** · STATE-03 · STATE-06 · ORG-03 · TYPE-10 · NAME-11 · NAME-12

**Files:**
- Modify: `src/state.rs`, `src/recipes.rs`, `src/skills.rs`, `src/scheduler.rs`, `src/extensions.rs`, `src/views/recipes.rs`, `src/views/scheduler.rs`, `src/state/ownership.rs`
- Test: `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: Task 2 `Owner`, `RequestId` and the existing `load_remote` and `pump` call sites.
- Produces: `fn accepts_reply(active: &Owner, latest: RequestId, source: &Owner, reply: RequestId) -> bool` in ownership.rs. `RemoteList<T>` keeps prior data beside `ListStatus::{Initial,Loading,Ready,Refreshing,Unsupported,Failed}` and `inline_error: Option<String>`.

- [x] **Step 1: Write `retired_connection_cannot_clear_replacement`**

Deliver an old local close and transport close after B has a live turn, a request and a journal entry. Return success, unsupported and partial warnings from A after B refreshes. Reverse refreshes on B. Release a further B chunk and check its interrupted approval on restart in a separate run. For `scheduling_save_reaches_only_b` deliver A’s unsupported result after switching to B. Open B’s editor and save once. Reconnect to B and deliver an old response before and after the latest refresh in separate trials.

```rust
assert!(app.visible("B next chunk") && b_approval_actionable && b_interruption_visible_on_restart);
assert!(app.visible("B skill"));
assert_eq!((saves_on_a, saves_on_b), (0, 1));
assert!(app.visible("Schedule") && refreshed_b_job_visible);
assert!(!stale_skills_toast_visible && !stale_extension_warning_visible);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::cross_feature::retired_connection_cannot_clear_replacement`

Run `python3 scripts/test-inventory.py one behavior::cross_feature::scheduling_save_reaches_only_b` independently.

Expected — An old close clears state or late unsupported disables a capability.

- [x] **Step 3: Check ownership at each completion**

Advance generations at attempt and request boundaries. Check before success, error, warning, poll, disconnect and spinner cleanup. Guard the partial Skills toast inside `src/skills.rs` and the Extensions warning write inside `src/extensions.rs` with the same captured owner and request. Both occur before the outer loader settles. Guard scheduler history polling too. Retire A’s own work once. Reset scheduling support when changing owners, retain valid background messages from the current connection.

- [x] **Step 4: Make names explicit**

In a pure follow-up rename `scheduler_off` to `scheduling_unsupported`, `Remote` to `RemoteList`, `sticky` to `inline_error` and `use_recipes` to `recipes::use_ctx() -> Ctx`. Cover initial failure, refresh with prior data, empty success and retry in each feature.

- [x] **Step 5: Verify the result**

Repeat Step 2. New state survives both close causes, latest refresh wins and B can schedule after A lacked support.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/state.rs src/recipes.rs src/skills.rs src/scheduler.rs src/extensions.rs src/views/recipes.rs src/views/scheduler.rs src/state/ownership.rs tests/behavior/cross_feature.rs
git commit -m "guard connection teardown and remote list completions"
```

### Task 4: Bind creation and initial sends to explicit intent

**Coverage** · ORG-02 · TYPE-09 · STATE-04 · CROSS-04 · NAME-10 · GOOSE-02

**Files:**
- Modify: `src/state.rs`, `src/skills.rs`, `src/recipes.rs`, `src/views/sessions.rs`, `src/views/skills.rs`, `src/views/recipes.rs`, `src/shell/desktop/home.rs`
- Test: `tests/behavior/goose.rs`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: `GooseSessionId`, `Owner`, `Signal<String>`, `serde_json::Value` metadata and existing `send_prompt` file conversion.
- Produces: `enum ChatStart { Blank, Draft { text: String, meta: Value }, Send { text: String, model: Option<String>, composer: Signal<String> } }`. `start_chat(ctx: &AppCtx)`, `start_chat_with_metadata(ctx: &AppCtx, text: String, meta: Value)`, `start_chat_and_send_prompt(ctx: &AppCtx, composer: Signal<String>, model: Option<String>)` call `fn create_session(ctx: &AppCtx, intent: ChatStart)` in state.rs.

- [x] **Step 1: Write `first_send_keeps_the_created_session`**

Start blank with an old draft and file, select a Skill with and without an active chat, start a Recipe with and without a prompt, reopen the same chat, refuse creation with original text and a.txt, type a newer draft while another attempt is pending, then hold first model selection for s_new and open second. Refuse only the model in a separate run.

```rust
assert_eq!((blank_text, blank_files), (String::new(), 0));
assert_eq!((skill_reuse_creates, skill_fresh_creates, draft_prompts), (0, 1, 0));
assert_eq!((creation_refusal_prompts, session_after_refusal), (0, "original"));
assert_eq!((restored_text, restored_files), ("keep me", ["a.txt"]));
assert_eq!((reopened_text, draft_after_late_failure), ("keep me", "newer"));
assert_eq!(recipe_drafts, ["recipe prompt", ""]);
assert_eq!(model_refusal_targets, ["s_new"]);
assert_eq!(second_draft, "B");
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one first_send_keeps_the_created_session`, then `cargo test --locked -p goose-mobile --bin goose-mobile behavior::`.

Expected — The old blank flow inherits text. A delayed desktop prompt can reach second.

- [x] **Step 3: Capture the creation intent**

Preserve Recipe ID in `_meta.recipeId`. Leave prepared drafts editable. Reuse the open chat for a Skill. Clear stale text and attachments only for the new blank chat. Leave the source session and tray intact until creation succeeds. Restore refused text to its originating composer, preserving newer input with separate unsent recovery. Bind first send to the returned ID and originating client. Model refusal reports the error and still sends once to that ID. Unusable targets keep unsent content for their owner.

- [x] **Step 4: Verify the result**

Repeat Step 2. All variants pass including the desktop Home action. Check a late success too. No automatic Skill or Recipe submission.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- src/state.rs src/skills.rs src/recipes.rs src/views/sessions.rs src/views/skills.rs src/views/recipes.rs src/shell/desktop/home.rs tests/behavior/goose.rs tests/behavior/cross_feature.rs
git commit -m "bind new Goose chats and first prompts to their origin"
```

### Task 5: Keep model replies and agent notifications distinct

**Coverage** · CORE-07 · STATE-05 · ERR-09 · CROSS-06

**Files:**
- Create: `crates/goose-acp-client/src/client/session/timeout_tests.rs`
- Modify: `crates/goose-acp-client/Cargo.toml`, `Cargo.lock` if resolution changes, `crates/goose-acp-client/src/client/session.rs`, `src/state.rs`, `src/views/session_settings.rs`
- Test: `crates/goose-acp-client/src/client/session/timeout_tests.rs`, `crates/goose-acp-client/tests/integration.rs`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: `set_config_option(&self, session_id: &str, config_id: &str, value: &str) -> Result<Vec<ConfigOption>, AcpError>` and `MUTATE_TIMEOUT`.
- Produces: Same public signature. In state.rs add `fn accepts_config_reply(active: &GooseSessionId, target: &GooseSessionId, latest: RequestId, reply: RequestId) -> bool` after the Owner check.

- [x] **Step 1: Write `late_config_preserves_newer_selection`**

Hold A’s mode reply, load B with sonnet, release A. Reverse two choices in B. Send a valid agent-wide push. Test a late released reply using receipt barriers. Exercise the deadline independently without a socket.

```rust
assert_eq!(selected_in_b, "sonnet");
assert_eq!(newest_mode, "chat");
assert!(push_applied);
assert_eq!(automatic_config_resends, 0);
```

- [x] **Step 2: Register `config_timeout_does_not_retry` with a paused clock**

Add `test-util` to Tokio’s ACP client dev features. Wire `#[cfg(test)] mod timeout_tests;` in `client/session.rs`. Use `#[tokio::test(start_paused = true)]` with the client’s in-memory request and response channels. Poll until the configuration request is received, hold its response, advance 29 seconds, then one more. At each boundary let ready work run and use a nonblocking result check. Keep the five-second wall deadline for live network ordering only.

```rust
assert!(!finished_at_29_seconds);
assert!(matches!(result_at_30_seconds, Some(Err(AcpError::Timeout))));
assert_eq!(config_requests, 1);
assert!(!long_prompt_finished_at_30_seconds);
```

- [x] **Step 3: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::cross_feature::late_config_preserves_newer_selection`

Separately run `cargo test --locked -p goose-acp-client --lib client::session::timeout_tests::config_timeout_does_not_retry -- --exact` and require one executed case. The old unbounded request should still be pending at 30 seconds.

Expected — A’s reply overwrites B or an unbounded operation leaves the composer waiting.

- [x] **Step 4: Apply the bounded request**

Use `request_with_timeout` and the existing 30 s `MUTATE_TIMEOUT` for config alone. Confirm scope from supported Goose responses. Track latest choice per session and option. On timeout reread effective config and retain the initial text without replaying a write. Preserve legitimate agent-wide notifications and refused selections.

- [x] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-acp-client
cargo test --locked -p goose-mobile --bin goose-mobile behavior::cross_feature
```

Expected — Provider, model, effort and mode affect the next prompt only as confirmed. Test a late answer after timeout and a long prompt unaffected by the config deadline.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- crates/goose-acp-client/Cargo.toml Cargo.lock crates/goose-acp-client/src/client/session/timeout_tests.rs crates/goose-acp-client/src/client/session.rs src/state.rs src/views/session_settings.rs crates/goose-acp-client/tests/integration.rs tests/behavior/cross_feature.rs
git commit -m "bound config waits and reject stale session replies"
```

### Task 6: Separate partial replay, completion and uncertain delivery

**Coverage** · TYPE-10 · ERR-05 · ERR-06 · ERR-08 · CORE-03 · CORE-04 · CROSS-01 · CROSS-05

**Files:**
- Modify: `crates/goose-acp-client/src/client.rs`, `crates/goose-acp-client/src/client/session.rs`, `src/state.rs`, `src/views/chat.rs`, `src/attach.rs`
- Test: `crates/goose-acp-client/tests/integration.rs`, `tests/behavior/goose.rs`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: `async fn prompt(&self, session_id: &str, blocks: &[ContentBlock]) -> Result<String, AcpError>` and `open_session(ctx: &AppCtx, info: SessionInfo)`.
- Produces: `ReplayStatus::{Loading,Incomplete,Complete}` per scoped Goose session and `Delivery::{Pending,Confirmed,Refused,Unknown}` per originating turn in state.rs. Keep the client signature.

- [x] **Step 1: Write `partial_replay_reloads_without_resending`**

Inject a chunk then fail session/load. Reopen twice after successful reload. Compare ordered Markdown, lists, table, code, reasoning, photo and failed tool with live output. Disconnect after receipt, switch chats, then reconcile history.

```rust
assert_eq!(load_counts, [1, 2, 2]);
assert_eq!(user_message_copies, 1);
assert_eq!(prompt_targets, ["A"]);
assert_eq!(draft_in_b, "newer");
assert!(failed_tool_visible);
assert_eq!(empty_success_then_reopen_load_counts, [1, 1]);
assert!(empty_history_visible && send_enabled_after_empty_success);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one partial_replay_reloads_without_resending`, then `cargo test --locked -p goose-mobile --bin goose-mobile behavior::`.

Expected — Incomplete history suppresses reload. A missing stop reason can report end_turn.

- [x] **Step 3: Validate completion**

Record supported version samples before tightening. Preserve explicit cancellation, refusal, token limit and unfamiliar reason strings. Missing result, missing reason and wrong types must not synthesize a successful end. Report uncertainty without resubmission.

- [x] **Step 4: Reconcile by owner**

Mark partial replay visibly. Retry incomplete history and deduplicate the partial chunk. Record an empty successful load as complete even with zero turns. A failed load with zero frames remains retryable. Verify both on reopen. Make refused text recoverable beyond the toast. Keep new drafts and full trays intact. Stop only the intended turn and never repeat an uncertain tool or prompt automatically.

- [x] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-acp-client
cargo test --locked -p goose-mobile --bin goose-mobile behavior::
```

Expected — Live and replay order agree. Exactly one cancel for Stop. Refusal, explicit retry and post-receipt loss preserve the intended destination and content.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- crates/goose-acp-client/src/client.rs crates/goose-acp-client/src/client/session.rs src/state.rs src/views/chat.rs src/attach.rs crates/goose-acp-client/tests/integration.rs tests/behavior/goose.rs tests/behavior/cross_feature.rs
git commit -m "distinguish incomplete history and uncertain Goose sends"
```

### Task 7: Keep permission routing and interruption records distinct

**Coverage** · CORE-05 · TYPE-03 · TYPE-04 · ERR-01 · NAME-04 · CROSS-03 · CROSS-05

**Files:**
- Modify: `crates/goose-acp-client/src/client.rs`, `crates/goose-acp-client/src/client/session.rs`, `crates/goose-acp-client/src/types/mod.rs`, `src/ask_journal.rs`, `src/state.rs`, `src/views/chat.rs`
- Test: `crates/goose-acp-client/tests/integration.rs`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: ACP request ID as `serde_json::Value`, `Owner`, `GooseSessionId`, existing `AskRecord` and `AskState`.
- Produces: `JournalKey { scope: ServerScope, session: GooseSessionId, tool_call_id: String }` passed by reference to resolve and acknowledge. `async fn write_permission(&self, request_id: Value, option_id: Option<String>) -> Result<(), AcpError>` reports socket write. Define `LivePermission { owner: Owner, request_id: Value }` and `answer_permission(ctx: &AppCtx, target: &LivePermission, option_id: Option<String>)` in state.rs. Keep `respond_permission` for compatible callers.

- [x] **Step 1: Write `permission_delivery_retains_unresolved_owner`**

Inject requests 7 and "7" for tool ID repeat in different sessions. In the successful variant answer each once, including A while B is visible. Cancel one before answering and restart in a separate trial. In `retired_click_cannot_answer_reused_request_id` hold an A response action, install B with the same numeric request ID 7, then release A’s click. B stays actionable until its own choice. Exercise no client, closed channel, failure during write and later server cancellation. Include malformed session, tool or options and unknown option IDs.

```rust
assert!(both_requests_visible_by_chat);
assert_eq!(interrupted_chat_labels_after_restart, ["B"]);
assert_eq!((b_replies_after_retired_click, b_replies_after_own_click), (0, 1));
assert_eq!(wire_ids, [serde_json::json!(7), serde_json::json!("7")]);
assert_eq!(automatic_replies_after_restart, 0);
assert_eq!(invalid_grants, 0);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::cross_feature::permission_delivery_retains_unresolved_owner`

Also run `python3 scripts/test-inventory.py one behavior::cross_feature::retired_click_cannot_answer_reused_request_id`. Require zero effects on B from the stale action.

Expected — A tool-only key collapses two records. An unsent answer can disappear.

- [x] **Step 3: Validate and deliver once**

Require usable IDs, tool and options at decode. Return an explicit protocol error for malformed requests. Preserve extensions. Capture the connection in the rendered action. Reject stale owners before queue lookup and check ownership again after writing. Route live replies by connection and original JSON request ID, deliver the offered Allow once, Always allow or Reject ID verbatim, and report enqueue and socket errors separately from remote outcome.

- [x] **Step 4: Partition the journal**

Apply the full key to note, lookup, resolve and acknowledge. Keep actionable requests pending or mark interruption visibly. Verify legacy loss, restart, dismissal and no automatic grant. Use `goose_pending_permissions` and `permission_journal` internally, preserve `lost_asks` on disk.

- [x] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-acp-client
cargo test --locked -p goose-mobile --bin goose-mobile behavior::cross_feature
```

Expected — Both IDs round-trip independently in the successful variant. Missing writes preserve unresolved state and one dismissal clears only its notice.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- crates/goose-acp-client/src/client.rs crates/goose-acp-client/src/client/session.rs crates/goose-acp-client/src/types/mod.rs src/ask_journal.rs src/state.rs src/views/chat.rs crates/goose-acp-client/tests/integration.rs tests/behavior/cross_feature.rs
git commit -m "route live permission replies separately from journal recovery"
```

### Task 8: Pin Recipe, Skill and schedule behavior

**Coverage** · GOOSE-01 · GOOSE-02 · GOOSE-03 · TYPE-08 · NAME-05

**Files:**
- Create: `src/state/date_tests.rs`
- Modify: `src/recipes.rs`, `src/skills.rs`, `src/scheduler.rs`, `src/state.rs`, `src/views/recipes.rs`, `src/views/skills.rs`, `src/views/scheduler.rs`
- Test: `tests/behavior/goose.rs`, `src/state/date_tests.rs`

**Interfaces:**
- Consumes: Task 4 chat intents, `rfc3339_to_epoch(ts: &str) -> Option<i64>`, existing cron grammar and mock jobs.
- Produces: Keep the timestamp signature. Rename `prepare_skill_draft(ctx: &AppCtx, name: &str)` and `start_chat_from_recipe(ctx: &AppCtx, entry: &RecipeListEntry)` at their owners. Retain `scheduler::run_now(ctx: &AppCtx, id: &str)`.

- [x] **Step 1: Write `schedule_offsets_are_instants`**

Declare `#[cfg(test)] mod date_tests;` in state.rs. Assert the exact cases below in the private date test. Separately add `recipe_and_schedule_actions_are_scoped`. Browse, inspect scan warnings, launch an editable recipe, schedule and remove it. Create a job, edit frequency, pause, resume, run, stop and refresh history. Refuse then accept mock recipe deletion.

```rust
assert_eq!(rfc3339_to_epoch("2026-10-01T02:00:00+02:00"), rfc3339_to_epoch("2026-10-01T00:00:00Z"));
assert_eq!(rfc3339_to_epoch("2026-02-31Txx:xx:xxZ"), None);
assert!(rfc3339_to_epoch("2024-02-29").is_some());
assert_eq!(rfc3339_to_epoch("2026-10-01T00:00:00Z"), Some(1_790_812_800));
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one schedule_offsets_are_instants`

Expected — The current parser differs by 7,200 seconds and accepts invalid input.

- [x] **Step 3: Validate instants**

Reject invalid dates and times, subtract signed offsets and retain supported bare dates, missing timestamps and fractional seconds. Check leap-day boundaries and UTC values independently.

- [x] **Step 4: Separate action names**

Apply the two handler renames in a separate commit after the date fix. Verify an existing Skill chat is reused, a new one is created only when needed and only Run now starts an immediate job.

- [x] **Step 5: Verify the result**

Run

```bash
python3 scripts/test-inventory.py one schedule_offsets_are_instants
cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose
```

Expected — Date assertions pass. The refreshed job ID and history match, no stray prompts are logged and a refused deletion preserves the saved recipe.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/state/date_tests.rs src/recipes.rs src/skills.rs src/scheduler.rs src/state.rs src/views/recipes.rs src/views/skills.rs src/views/scheduler.rs tests/behavior/goose.rs
git commit -m "validate schedule dates and separate draft actions from runs"
```

### Task 9: Expose partial extension configuration safely

**Coverage** · GOOSE-04 · ERR-11

**Files:**
- Modify: `src/extensions.rs`, `src/views/extensions.rs`
- Test: `tests/behavior/goose.rs`

**Interfaces:**
- Consumes: `add_from_catalog(ctx: &AppCtx, index: usize, values: Vec<String>)`, `set_enabled` and the mock configure and startup replies.
- Produces: In extensions.rs `enum SetupStage { Secret(usize), Configure, Verify, Start }` and `fn validate_fields(keys: &[String], values: &[String]) -> Result<(), usize>` identifying the first invalid position.

- [x] **Step 1: Write `partial_extension_setup_is_retryable`**

Browse and inspect a synthetic two-key extension. Test missing key, rejected second secret, configuration, verification and startup separately. Toggle enable and disable after recovery and refresh.

```rust
assert_eq!(writes_for_incomplete_input, 0);
assert_eq!(writes_before_second_failure, 2);
assert!(!error_text.contains("synthetic-key-value"));
assert!(!connected_before_start);
assert_eq!(deleted_credentials, 0);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::goose::partial_extension_setup_is_retryable`

Expected — Any write with incomplete fields, false connected state or value in an error fails.

- [x] **Step 3: Separate setup stages**

Validate pairing before writing. Identify failed stage without secret values, reread server state and retry only unresolved work after explicit action. Preserve configured-but-failed startup status, prior credentials and independent enabled state.

- [x] **Step 4: Verify the result**

Repeat Step 2. All four injected failures are distinguishable. After retry, refreshed rows reflect the actual server state.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- src/extensions.rs src/views/extensions.rs tests/behavior/goose.rs
git commit -m "report and recover partial extension configuration"
```

### Task 10: Protect both attachment encodings

**Coverage** · CORE-06 · CROSS-04

**Files:**
- Create: `tests/behavior/code.rs`
- Modify: `src/attach.rs`, `src/views/attach.rs`
- Test: `tests/behavior/goose.rs`, `tests/behavior/code.rs`, `tests/behavior/mod.rs`

**Interfaces:**
- Consumes: `goose_blocks(text: &str, files: &[PendingAttachment]) -> Vec<ContentBlock>` and `code_parts(text: &str, files: &[PendingAttachment]) -> Vec<PromptPart>`.
- Produces: `attachments_keep_owner_and_limits` in both behavior modules. Keep existing outbound signatures and the picker’s conversation key.

- [x] **Step 1: Write `attachments_keep_owner_and_limits`**

Create `tests/behavior/code.rs` and declare `mod code;` in behavior/mod.rs before either first run. Use deterministic encoded synthetic photos, screenshots and files. Compare decoded bytes and target on both mocks. Exercise 6 vs 7 valid small files (keep the first six), 4,000,000 vs 4,000,001 bytes each and 8,000,000 vs 8,000,001 total. Test unsupported MIME and a late picker return after switching.

```rust
assert_eq!(accepted_counts, [6, 6]);
assert_eq!(accepted_at_total_limit, 8_000_000);
assert_eq!(decoded_bytes, fixture_bytes);
assert!(error_text.contains("over.bin"));
assert_eq!(files_in_other_chat, 0);
```

- [x] **Step 2: Check the starting behavior**

Run each by full name.

```bash
python3 scripts/test-inventory.py one behavior::goose::attachments_keep_owner_and_limits
python3 scripts/test-inventory.py one behavior::code::attachments_keep_owner_and_limits
```

Expected — At-limit files must pass. In a disposable copy accept one excess byte and expect the rejection assertion to fail.

- [x] **Step 3: Bind the fixtures to both drivers**

Check 1280 px image edge, 800 px fallback and thumbnail retention separately from byte-exact binary inputs. Keep valid files after a rejection. Only change picker handling if a failing ownership or limit test requires it.

- [x] **Step 4: Verify the result**

Repeat both single-case checks, then run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::`

Expected — Both backends pass. A file selected for A never enters B and a full tray preserves recoverable content.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- tests/behavior/code.rs src/attach.rs src/views/attach.rs tests/behavior/goose.rs tests/behavior/mod.rs
git commit -m "cover attachment boundaries and destination ownership"
```

## Follow-up from the Mac verification

The original steps above describe the implementation tested at `66861b7`. The documentation-only checkpoint is `b0a6021`. Keep [the observed failures](../../refactor/platforms.md#phase-2a-on-mac-2026-12-16) alongside the corrective checks below. Run the [common checks](2026-12-12-goose-mobile-refactor.md#common-checks) on the combined revision. Keep the original installed pilot, gallery, inventory and reference measurements. Record corrective evidence and remaining gaps in [results](../../refactor/results.md#current-status).

- [x] **Tasks 2, 4, 6 and 10 · Protect inactive drafts.** Reproduce the empty composer in `tests/behavior/goose/drafts.rs` before changing `src/state.rs`. Run `python3 scripts/test-inventory.py one listed_chats_keep_their_edited_drafts_and_files`. Require `retain123` with only `a.txt` in A, `draft B` with only `b.txt` in B and zero prompts. Run the whole module after the change. Check that sent and erased drafts stay empty, a successful deletion retires its draft and a late picker cannot follow a reused ID.
- [x] **Tasks 6 and 7 · Observe cancellation at the mock.** Preserve the [first read and extra round trip](../../refactor/platforms.md#intermittent-mac-assertion) as diagnostic evidence. In `tests/behavior/cross_feature/permissions/stop.rs`, check that the stale control emits nothing. After completion require exactly one cancelled response for numeric request 9 and no session cancellation. Run `python3 scripts/test-inventory.py one completed_stop_cannot_cancel_a_later_turn_in_the_same_chat` after deferring the usual round trip until the mock observes the response. In a disposable export exercise the [four traffic controls](../../refactor/platforms.md#phase-2a-follow-up-from-linux).
- [x] **Task 7 · Reconcile notices with replay.** Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::cross_feature::permissions::notice`. Check the transcript with zero and one copy of the interrupted message. The list and chat must make no claim about an unobserved server outcome. Keep an interrupted write distinct from an unanswered request. Dismissal sends nothing.
- [x] **Tasks 6–8 and 10 · Check the eight phone states.** Run `MOBILE_LAYOUT_MODE=full node --test scripts/tests/chat-recovery.js scripts/tests/mobile-actions.js`. Before changing `assets/shared.css`, reproduce the covered Remove control at 402×874 root 16 and the 648/568 overflow at 320×568 root 53. Afterward verify both themes, Jump, Restore, Send, both permission actions, Schedule, Run and both sheet headings. Keep the 280 px visual viewport in the test matrix. Check that Tab skips covered notices, the status remains accessible and the four-second timeout pauses only while focused. Run `cargo test --locked -p goose-mobile --bin goose-mobile app::tests::` and `node docs/measure-scroll-bottom.js both`.
- [x] **Repeat on iOS 26.5.** [Passed at `f87059e`](../../refactor/platforms.md#phase-2a-installed-rerun-at-f87059e). Install the corrected build in a fresh dedicated Simulator. Follow the [corrected-build checklist](../../refactor/platforms.md#repeat-on-the-corrected-mac-build) and the [clean pilot](../../refactor/platforms.md#reproduce-the-trials) and require one pass, zero skips and both observers. Repeat the [installed draft and permission steps](../../refactor/platforms.md#additional-installed-checks-on-265) with the two disconnect modes. Confirm both drafts and their files, no stray sends and accurate recovery guidance.
- [x] **Repeat the fresh gallery comparison.** [Captured at `f87059e`](../../refactor/mac-verification-results.md#visual-checks) with all original keys. The eight affected states passed. Both fresh audits failed on the Bash command. Follow [the capture procedure](../../refactor/visual-reference.md#capture-and-repeat) and audit twice on the corrected shells. Preserve all original keys, retain separate samples for repeated keys and recheck [each affected state](../../refactor/visual-reference.md#audit-outcomes). Record the pinned comparison separately. Do not replace the reference to resolve a failure.
### Follow-up from the f87059e rerun

The [Mac report](../../refactor/mac-verification-results.md#phase-2a-f87059e-01) holds sign-off. Preserve its raw outcome. Keep the checked-in gallery, `docs/audit.js` and `tests/ios/Cases/GooseTests.swift` unchanged. Use [the reproduction steps](../../refactor/visual-reference.md#phase-2a-fenced-code-and-session-settings) for all three checks.

- [x] **Reproduce the 64 Bash findings.** Add `scripts/tests/chat-code-block.js`. Run `node --test scripts/tests/chat-code-block.js` before editing `assets/shared.css`. Confirm both computed axes are auto and the transcript stays within the viewport.
- [x] **Protect code block scrolling.** Limit the change to Markdown fences. Repeat the test with one and three lines in both themes. Require local horizontal travel, all lines visible, and a fitting control at 440 root 16. Check touch movement separately with the sheet closed.
- [x] **Expose the chat Back action.** Add `tests/behavior/goose/navigation.rs` and register it in `tests/behavior/goose.rs`. Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose::navigation` before and after naming the button in `src/views/chat.rs`. Require one Back to Chats button and both list rows after pressing it. In `tests/ios/Driver/Phone.swift` require the same exact name in the banner. Keep the count, tap and Search messages wait.
- [x] **Reproduce the clipped sheet values.** Run `node --test scripts/tests/session-settings.js` on the two phone sheets before changing layout. Confirm the visible text clips at 320 root 53. Add `tests/behavior/cross_feature/session_settings.rs` and register it in `tests/behavior/cross_feature.rs`. Verify that the mounted test detects the missing sheet marker.
- [x] **Restore full values and choices.** Scope wrapping in `assets/shared.css` to the Session settings modal in `src/views/session_settings.rs`. Keep the chip on one line. Repeat the browser checks with and without search. Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::cross_feature::session_settings`. Require two distinguishable choices, one request with the selected ID and return to the settings list.
- [x] **Verify the combined revision.** [Linux results](../../refactor/results.md#current-status) at `d0c897f`. Share the model choice fixture in `scripts/tests/phone-fixture.js` and run all five browser suites listed in `.github/workflows/ci.yml`. Run the [common checks](2026-12-12-goose-mobile-refactor.md#common-checks), `node docs/measure-scroll-bottom.js both` and `node docs/audit.js both`. Compare the inventoried and executed tests against `docs/refactor/test-moves.tsv` and preserve previous names. Commit the checked integration and evidence separately.
- [x] **Repeat the installed checks on the published revision.** [Report phase-2a-a6c9dc7-02](../../refactor/mac-verification-results.md#phase-2a-a6c9dc7-02) recorded a clean retry after keyboard setup and a hold for two additional findings at `a6c9dc7bbc17d033d79f53f1cea1371e1db50382`. Use the [named Back control procedure](../../refactor/platforms.md#named-chat-back-control) and [fresh gallery procedure](../../refactor/visual-reference.md#capture-and-repeat). Require one clean pilot pass, zero skips, both observers, a failing wrong-name control, readable settings and local code scrolling. Audit the new captures twice and compare the full stock composer sweep. Record the matching request ID, tested SHA and verdict before reassessing Phase 2A.

### Follow-up from the a6c9dc7 rerun

Use the [two reproductions](../../refactor/visual-reference.md#timestamp-contrast-and-code-output). Keep the gallery, allowance lists, installed pilot, messages, timing and 48 px Jump threshold intact.

- [x] **Measure timestamp contrast first.** Run `node --test scripts/tests/chat-timestamp.js` at 402 × 874 root 16 with the system and explicit theme paths. Confirm 2.20:1 and 2.87:1 before editing `.timemark` in `assets/shared.css`. Require the same 12 px type and at least 4.5:1 in every cell after the fix.
- [x] **Reproduce the lost tap.** In `scripts/tests/code-jump.js` mount the chip-row seed with no Diff or Pull requests. At 320 × 568 root 23 require nine of nine Output hits in both themes. Confirm eight before changing Jump positioning.
- [x] **Separate Jump from the transcript.** In `assets/shared.css` keep the button clear of disclosures when reading back. Run `node --test scripts/tests/code-jump.js` with and without the action row. Verify a touch actually opens Output, Jump stays reachable, and returning to the bottom hides it. Check short keyboard heights separately.
- [x] **Verify the combined fixes.** [Linux evidence at d30e8b3](../../refactor/results.md#current-status). Register both files in `.github/workflows/ci.yml`. Run the seven browser suites, `node docs/measure-scroll-bottom.js both`, the [common checks](2026-12-12-goose-mobile-refactor.md#common-checks) and `node docs/audit.js both` on original and supplemented inputs. Require no changed allowances, dropped tests or new findings. Record results and commit the reviewed batch.
- [x] **Verify the installed build.** [Passed at 08e0d8c](../../refactor/mac-verification-results.md#phase-2a-08e0d8c-03). Use [first-use keyboard setup](../../refactor/platforms.md#phase-2a-installed-rerun-at-a6c9dc7), then run the clean pilot with both observers and zero skips. Repeat the fresh and repeated audits twice. Include both the gap timestamp and post-rejection and reopened Code disclosures. Confirm the underlying states are present even when a later capture replaces a key.
- [ ] **Record device and service proof.** Use [the isolated signed install and private checks](../../refactor/platforms.md#signed-device-and-live-services). Record each result in `docs/refactor/results.md` and keep iOS 27.2 UIScene compatibility separate for owner review. Reassess the exit below before starting Phase 2B.

## Exit

[Behavioral exit passed at 08e0d8c](../../refactor/results.md#current-status). Continue local Phase 2B work. The signed-device and service proof above remains unrun. Preserve these gaps for baseline review.

Run the workspace, ACP examples and all Goose and cross-feature cases. All intentional faults must have recorded evidence. No unresolved trust, session ownership or approval failure can enter the protected passing baseline. Record observed behavior separately from inspection hypotheses.
