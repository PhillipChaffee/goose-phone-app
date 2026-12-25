# Feature Boundaries Implementation Plan

Follow the [Simulator milestones](2026-12-12-goose-mobile-refactor.md#simulator-milestones) for every task in this plan. Routine steps use host checks. Each phase ends with one Goose and Code smoke check. Reserve full Simulator runs for baseline freeze and release.


> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Separate feature state, transport and views in independently verifiable moves.

**Architecture:** Move the already tested code behind small module entry points. Rust re-exports preserve established callers during each move. Migrate one consumer group at a time and retire temporary forwarding imports once unused.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, Cargo, Tokio, ACP, SSE.

**Spec:** [Goose Mobile review findings](../../review-findings.md#module-boundaries-and-reuse) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose Mobile targets iOS and Android only. Prioritize Goose on iOS and keep Code independently usable. Desktop work belongs in Herdr.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Keep `crates/` and the five package names. Use `src/chats/` for Goose and `src/code/` for Code. Retain the phone drawer in `src/shell/mod.rs`.
- Keep Dioxus hooks unconditional. Run protected tests unchanged. Separate mechanical moves, renames, behavior fixes and dependency upgrades.

## Review Focus

- **F1 · Task 1.** Typing a draft should not redraw the entire transcript.
- **F2 · Task 2.** Leaving Chats must not stop its connection or replace a newer one.
- **F3 · Task 3.** A raw tool update must not overwrite prior structured output.
- **F4 · Task 6.** An older full snapshot following streamed deltas must not duplicate text.
- **F5 · Task 7.** Ties in diff alignment must keep deletions before additions.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phases 6–7. Begin with fixed tests, advisory lint results and a clean protected diff. Respect the move order below.

## File map

- `src/state/mod.rs` wires providers. `connection.rs` and `remote.rs` keep lifecycle and list handling separate. `src/chats/` owns sessions, transcripts and permissions.
- `src/code/` separates catalogue, chat lifecycle, events, cache and review. `src/views/code/` exposes the five screens. `src/diff.rs` retains parsing.
- `crates/goose-acp-client/src/client/` owns ACP transport. `crates/opencode-client/src/` keeps HTTP setup at the root with manager, chat, events and types below it.
- Existing child tests stay in dedicated files. Rebase their private imports, never the protected cases.

### Move protocol

Use the [common checks](2026-12-12-goose-mobile-refactor.md) after each extraction. Paths describe the tree left by the previous task. Run `git grep -n` for both names and update every caller in the same buildable change. Use ordinary file moves followed by staging the old and new paths. Work through one destination at a time. Stage impacted caller hunks and module declarations with `git add -p` in addition to the listed paths. Rerun `python3 scripts/check-baseline.py verify` after staging and again on the commit.

For a pure move use the green protected tests and the indicated private test. New internal assertions live in test children. Move first, then rename, then simplify branch logic in separate commits with the same tests. Keep a re-export during migration only if a real consumer needs it. Never change a protected expectation to make an extraction pass. When a measured function still exceeds 15, split one decision from its effect and repeat the focused gate in the trial checkout.

## Tasks

### Task 1: Split context providers without widening subscriptions

**Coverage** · ORG-08 · NAME-18 · CX-01

**Files:**
- Create: `src/state/mod.rs`, `src/chats/mod.rs`, `src/code/mod.rs`, `src/chats/tests.rs`
- Modify: `src/state.rs`, `src/code.rs`, `src/main.rs`, `src/app.rs`, `src/serverkit.rs`, `src/testkit.rs`
- Test: `src/chats/tests.rs`

**Interfaces:**
- Consumes: `use_app_ctx_provider() -> AppCtx`, `use_app_ctx() -> AppCtx` and existing feature `use_ctx() -> Ctx` pattern.
- Produces: `chats::Ctx` and `code::Ctx`, each with `pub(crate) fn use_ctx() -> Ctx`. Fields `AppCtx.chats` and `AppCtx.code` hold independent Copy signal handles.

- [x] **Step 1: Write `draft_only_redraws_the_composer`**

Start with a separate case in `src/testkit/redraw.rs` on the original tree and declare it in testkit.rs. In a test-only mounted view count transcript renders after settling, then type several characters. Record counts, draft rendering and traffic. Move the case to `src/chats/tests.rs` after the module exists and keep its assertions unchanged.

```rust
assert_eq!(after_transcript, before_transcript);
assert!(after_composer > before_composer);
assert_eq!(prompt_count, 0);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one draft_only_redraws_the_composer`

Expected — The current journeys pass. Verify the counter by intentionally reading the draft in the test transcript before removing that read.

- [x] **Step 3: Change module roots**

Move state.rs and code.rs into their mod.rs files, retaining children including ownership, target and private tests. Declare chats in main.rs. Rebase readers and relative includes. Verify a move-only build first.

- [x] **Step 4: Move signals by ownership**

Construct contexts unconditionally using the existing Skills pattern. Migrate Goose draft, tray, selection, transcript, pending decisions and status first, then Code catalogue, chat, creation, review and stream signals. Keep app-wide settings and shell navigation in AppCtx. Adapt memory_ctx without changing fixtures.

- [x] **Step 5: Verify the result**

Run

```bash
python3 scripts/test-inventory.py one draft_only_redraws_the_composer
cargo test --locked --workspace
```

Expected — Render counts and workspace pass. No whole-context subscription or extra provider per screen.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/state/mod.rs src/chats/mod.rs src/code/mod.rs src/chats/tests.rs src/state.rs src/code.rs src/main.rs src/app.rs src/serverkit.rs src/testkit.rs
git commit -m "separate chat and Code state providers"
```

### Task 2: Extract connection lifecycle and shared loading

**Coverage** · ORG-09 · NAME-06 · NAME-11 · STATE-03 · STATE-06

**Files:**
- Create: `src/state/connection.rs`, `src/state/remote.rs`
- Modify: `src/state/mod.rs`, `src/code/mod.rs`, `src/views/settings.rs`, `src/recipes.rs`, `src/scheduler.rs`, `src/skills.rs`, `src/extensions.rs`
- Test: `src/state/tests/connection.rs`

**Interfaces:**
- Consumes: `Owner`, `RequestId`, `RemoteList<T>`, `AppCtx` and the corrected predicates.
- Produces: `connection::connect_goose(ctx: &AppCtx) -> bool` and `code::connect_code(ctx: &AppCtx) -> bool` are async.
- Keep the existing four-argument `load_remote(ctx, slot, fetch, rows)` in `remote.rs`. It claims the request and starts the loading state before it returns its future. Only the latest request for the current account may run the row callback that publishes a partial-result warning in Skills or Extensions. Recipes and Scheduler pass their rows through directly.

- [x] **Step 1: Run `retired_connection_cannot_clear_replacement`**

Run the existing server-switch and disconnect cases before and after. Leave Chats while reconnecting and settle features in reverse order.

```bash
python3 scripts/test-inventory.py one retired_connection_cannot_clear_replacement
python3 scripts/test-inventory.py one replacement_never_exposes_previous_account
python3 scripts/test-inventory.py one behavior::cross_feature::refresh::scheduling_save_reaches_only_b
python3 scripts/test-inventory.py one behavior::cross_feature::storage::code_manager_restart_isolates_equal_chat_ids
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one retired_connection_cannot_clear_replacement`

Expected — B’s active turn and approval survive. Changing screens keeps the live client.

- [x] **Step 3: Extract transport ownership**

The shared list loader uses the app-wide Goose account and request IDs. This part of Step 3 landed after the draft-render check at `1402634`. The owner subsequently approved the feature-context reference updates. The connection move still follows the verified context split.

Move validation, connect, default model lookup, disconnect, reconnect and pump supervision together. Move list lifecycle and latest-only settlement into remote.rs. Preserve guard drops before toasts and owner and request checks before every side effect, including Skills toasts, Extensions warnings and Scheduler polling.

- [x] **Step 4: Standardize connection names**

Rename establish and code_connect after the move. Use the approved “Code server” wording in the five connection errors and their four existing test expectations and keep `BRAIN_HOST` stable. The four mounted error cases verify the shared text. The iOS milestone verified independent conversations, and Android compiled. The error messages were not directly inspected on either installed platform.

- [x] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::`

Expected — Both targeted tests and all feature lists pass. Reserve LIVE-01 and LIVE-03 for authorized private-service testing. See the [Phase 6 results](../../refactor/results.md#current-status) for the completed synthetic checks.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/state/connection.rs src/state/remote.rs src/state/mod.rs src/code/mod.rs src/views/settings.rs src/recipes.rs src/scheduler.rs src/skills.rs src/extensions.rs src/state/tests/connection.rs
git commit -m "isolate connection lifecycle and remote list state"
```

### Task 3: Separate Goose sessions, event folding and permissions

**Coverage** · ORG-09 · CX-02 · NAME-13

**Files:**
- Create: `src/chats/sessions.rs`, `src/chats/transcript.rs`, `src/chats/permissions.rs`, `src/chats/transcript/tests.rs`
- Modify: `src/state/mod.rs`, `src/state/connection.rs`, `src/chats/mod.rs`, `src/ask_journal.rs`, `src/views/sessions.rs`, `src/views/chat.rs`
- Test: `src/chats/transcript/tests.rs`

**Interfaces:**
- Consumes: `ChatStart`, `ReplayStatus`, `Delivery`, `JournalKey`, `LivePermission` and the connection guard.
- Produces: `sessions::open_session(ctx: &AppCtx, info: SessionInfo)`, `transcript::apply_update(ctx: &AppCtx, session_id: &str, update: SessionUpdate)`, `permissions::answer_permission(ctx: &AppCtx, target: &LivePermission, option_id: Option<String>)`.

- [x] **Step 1: Write `structured_output_precedes_raw_fallback`**

Load `src/chats/transcript/tests.rs` as a test-only child via `#[path = "../chats/transcript/tests.rs"]` in `src/state/mod.rs` for the initial test against apply_update. When the transcript module exists, replace this temporary declaration with `#[cfg(test)] mod tests;` there. Start two tools with the same display label and distinct IDs. Deliver structured output then raw fallback for the newer ID. Complete it and replay.

```rust
assert_eq!(newer_lines, ["first", "second"]);
assert_eq!(older_output, "kept");
assert_eq!(replayed_lines, newer_lines);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one structured_output_precedes_raw_fallback` and `cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose`.

Expected — Original complete and interrupted replay cases pass.

- [x] **Step 3: Move the session actions**

Put list, search, rename, creation, resume, send and stop into sessions.rs. Preserve the session_list_generation counter, latest-only application and the first-send contract. Rename Fetch to SessionListRequest and land to apply_if_current with the existing argument and return types.

- [x] **Step 4: Split the event pump**

Reject retired owners once before dispatch, then separate usage, permission, cancellation, disconnect and transcript updates. Resolve tools by latest matching ID, apply optional fields independently, append output in order and use raw fallback only for empty output. Move LivePermission and the original-owner check together into permissions.rs. Keep queue and journal effects together. Rerun `python3 scripts/test-inventory.py one behavior::cross_feature::permissions::retired_click_cannot_answer_reused_request_id`.

- [x] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — New tool test, history, pending permissions, late searches, cancellation and both disconnect causes pass.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/chats/sessions.rs src/chats/transcript.rs src/chats/permissions.rs src/chats/transcript/tests.rs src/state/mod.rs src/state/connection.rs src/chats/mod.rs src/ask_journal.rs src/views/sessions.rs src/views/chat.rs
git commit -m "separate Goose session actions transcript folding and approvals"
```

### Task 4: Separate ACP wire concerns from the mock oracle

**Coverage** · CX-09 · CLEAN-10a · CLEAN-11 · NAME-17

**Files:**
- Create: `crates/goose-acp-client/src/client/transport.rs`, `crates/goose-acp-client/src/client/dispatch.rs`, `crates/mock-goose-server/src/features/tests.rs`
- Modify: `crates/goose-acp-client/src/client.rs`, `crates/goose-acp-client/src/lib.rs`, `crates/mock-goose-server/src/main.rs`, `crates/mock-goose-server/src/features/mod.rs`, `crates/mock-goose-server/src/features/recipes.rs`, `crates/mock-goose-server/src/features/scheduler.rs`, `crates/mock-goose-server/src/turn.rs`
- Test: `crates/mock-goose-server/src/features/tests.rs`

**Interfaces:**
- Consumes: Existing `AcpClient`, `Cmd`, `AcpEvent`, `assert_round_trip<T: DeserializeOwned + Serialize>(value: &Value) -> T` and independent integration scripts.
- Produces: Keep public client exports and session API. In mock features/mod.rs expose `pub(super) fn required_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (i64, String)>`.

- [x] **Step 1: Write `required_string_names_the_missing_field`**

Register `#[cfg(test)] mod tests;` in mock features/mod.rs. Exercise both RPC handlers with missing, non-string and valid IDs. Bind the first two error pairs and the accepted reference.

```rust
assert_eq!(missing.0, -32602);
assert_eq!(wrong_type.0, -32602);
assert!(missing.1.contains("id") && wrong_type.1.contains("id"));
assert!(scheduler_error.1.contains("scheduleId"));
assert_eq!(accepted, "job-1");
```

- [x] **Step 2: Check the starting behavior**

Run `cargo test --locked -p mock-goose-server --bin mock-goose-server features::tests::required_string_names_the_missing_field -- --exact` and require one executed case. Run `cargo test --locked -p goose-acp-client --test integration` separately.

Expected — Existing protocol oracle passes. A misspelled field must fail the round-trip diagnostic.

- [x] **Step 3: Move ACP internals**

Extract socket lifecycle and command writes into transport, dispatch incoming requests and notifications in dispatch. Preserve session.rs, re-exports, frame order, timers and cancellation. Keep the public round-trip helper and private key_diff unless all downstream users have a compatible replacement.

- [x] **Step 4: Consolidate the mock validator**

Share required_str between Recipes and Scheduler. Separate serve_ws routing from per-frame behavior. Use request_id and session_id in permission frames. Do not derive mock expectations from the real decoder.

- [x] **Step 5: Verify the result**

Run `cargo test --locked --workspace`

Expected — Workspace, client integration, wire and contract suites pass, including unknown and misspelled fields.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- crates/goose-acp-client/src/client/transport.rs crates/goose-acp-client/src/client/dispatch.rs crates/mock-goose-server/src/features/tests.rs crates/goose-acp-client/src/client.rs crates/goose-acp-client/src/lib.rs crates/mock-goose-server/src/main.rs crates/mock-goose-server/src/features/mod.rs crates/mock-goose-server/src/features/recipes.rs crates/mock-goose-server/src/features/scheduler.rs crates/mock-goose-server/src/turn.rs
git commit -m "split ACP transport and share mock input validation"
```

### Task 5: Extract the Code catalogue and chat lifecycle

**Coverage** · ORG-10 · NAME-13 · NAME-14 · CX-03

**Files:**
- Create: `src/code/catalogue.rs`, `src/code/chat_lifecycle.rs`
- Modify: `src/code/mod.rs`, `src/code/target.rs`, `src/views/code.rs`
- Test: `src/code/tests`

**Interfaces:**
- Consumes: `CodeTarget`, `NewCodeChatSpec`, `RepoSelection`, `ModelRef` and `CodeDecision` from Phase 2B.
- Produces: `catalogue::ensure_code_branches(ctx: &AppCtx, repo: &str)`, `chat_lifecycle::open_code_chat(ctx: &AppCtx, meta: ChatMeta)` and `send_code_prompt(ctx: &AppCtx, text: String, files: &[PendingAttachment]) -> bool`.

- [ ] **Step 1: Run `delayed_first_prompt_keeps_its_target`**

Use both sessionless and existing-session fixtures with a user-selected model, nested model ID, variant, agent and attachments.

```bash
python3 scripts/test-inventory.py one delayed_first_prompt_keeps_its_target
python3 scripts/test-inventory.py one create_claims_submission_once
```

- [ ] **Step 2: Check the starting behavior**

Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::code`

Expected — Baseline routes, payloads and creation counts match.

- [ ] **Step 3: Move selection and policy**

Keep repo and base defaults, allowed models, effort and agent choice in catalogue. Preserve wire branch names. Rename counters to code_chat_generation and code_poll_generation, and the active stream field to streaming_chat_id where it holds an ID.

- [ ] **Step 4: Isolate lifecycle**

Put manager chat creation, OpenCode session resolution, wake, cancellation and target binding in chat_lifecycle.rs. Keep request_started distinct from completion and retain selected values during delayed attachment.

- [ ] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::`

Expected — Both checks pass unchanged. Cold start with Goose unavailable and switching during first send are green.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/code/catalogue.rs src/code/chat_lifecycle.rs src/code/mod.rs src/code/target.rs src/views/code.rs src/code/tests
git commit -m "isolate Code catalogue and chat lifecycle"
```

### Task 6: Separate Code event reduction and cache persistence

**Coverage** · ORG-10 · CX-03 · STATE-09 · ERR-12

**Files:**
- Create: `src/code/events.rs`, `src/code/cache.rs`, `src/code/events/tests.rs`
- Modify: `src/code/mod.rs`, `src/code/chat_lifecycle.rs`
- Test: `src/code/events/tests.rs`

**Interfaces:**
- Consumes: `StreamKey`, `CacheWriteResult`, existing `fold_text_part` and the failed-write fixture.
- Produces: `events::apply_text(text: &mut String, full: &str, delta: Option<&str>)` for current-stream parts, `cache::write_cache(ctx: &AppCtx)` and `cache::drain_cache_writes()`. Keep incremental part handling separate.

- [ ] **Step 1: Write `late_snapshot_does_not_double_count_deltas`**

Register `src/code/events/tests.rs` by test-only path in `src/code/mod.rs` before running it. Exercise the current fold_text_part using a fixture adapter for the calls below. Move the test declaration into events.rs and bind directly to apply_text after extraction. Replay deltas "he", "llo", then a duplicate full update and an authoritative shorter correction. Deliver an old stream snapshot after a replacement is active. Repeat identical text under another message ID.

```rust
let mut text = String::from("he");
apply_text(&mut text, "", Some("llo"));
apply_text(&mut text, "hello", None);
assert_eq!(text, "hello");
apply_text(&mut text, "he", None);
assert_eq!(text, "he");
assert_eq!(independent_part_count, 2);
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one late_snapshot_does_not_double_count_deltas` and `python3 scripts/test-inventory.py one old_stream_cleanup_cannot_end_a_new_stream`.

Expected — Old stream termination leaves the new listener attached. Capture original full-snapshot semantics before extraction.

- [ ] **Step 3: Move stream processing**

Separate history selection, delta folding, snapshots, permission catch-up and attachment cleanup. Preserve ordering by part ID and message ID. Reject retired streams before folding. For the current part append a delta or replace with the full snapshot, even a shorter correction. Keep both identical messages if IDs differ.

- [ ] **Step 4: Move cache operations**

Use `StoredKey` for persisted records. Validate the live `Owner` and request before writes. Retain scoped storage, failure diagnostics, worker lifetime and flush behavior. Verify initial cached render, authoritative reconcile, interrupted stream and a later good write after failure.

- [ ] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — The independent part test and all Code behavior pass. No double text or stale write on reconnect.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/code/events.rs src/code/cache.rs src/code/events/tests.rs src/code/mod.rs src/code/chat_lifecycle.rs
git commit -m "separate Code stream folding from cache persistence"
```

### Task 7: Separate review state and simplify patch alignment

**Coverage** · ORG-10 · CX-05 · NAME-09 · NAME-16

**Files:**
- Create: `src/code/review.rs`
- Modify: `src/code/mod.rs`, `src/diff.rs`
- Test: `src/diff/tests.rs`

**Interfaces:**
- Consumes: `DiffLine`, `FileView`, `PullRequest` and the scoped refresh and merge paths from Phase 2B.
- Produces: `review::open_code_diff(ctx: &AppCtx)`, `review::merge_pull(ctx: &AppCtx, number: u64)`, `diff::parse(patch: &str) -> Vec<DiffLine>` and `diff::between(old: &str, new: &str) -> Vec<DiffLine>`.

- [ ] **Step 1: Write `alignment_preserves_delete_first`**

Compare two single-line replacements and a multi-hunk fixture. Verify removal before addition on ties, old and new numbering, unchanged context, no-newline marker and gap expansion.

```rust
let rows = parse("@@ -1 +1 @@\n-old\n+new\n");
assert_eq!((rows[0].kind, rows[0].old_no), (LineKind::Del, 1));
assert_eq!((rows[1].kind, rows[1].new_no), (LineKind::Add, 1));
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one alignment_preserves_delete_first` and `cargo test --locked -p goose-mobile --bin goose-mobile diff::tests::`.

Expected — All original 20 tests remain and the new assertion passes before simplification.

- [ ] **Step 3: Extract review state**

Keep refresh, review fingerprints, file toggling, pull states and confirmation in review.rs. Preserve scoped refresh and explicit reviewed status.

- [ ] **Step 4: Simplify diff mechanics**

Separate hunk parsing from emission. Split table construction from pair traversal. Retain the 800-row render cap, delete-first tie rule, old_no, new_no and hidden-line expansion.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-mobile --bin goose-mobile diff::tests::
python3 scripts/test-inventory.py one behavior::code::diff::diff_refresh_keeps_last_good_files
cargo test --locked -p goose-mobile --bin goose-mobile behavior::code
```

Expected — All diff tests and CODE-04 and CODE-05 pass, including a reversed refresh.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/code/review.rs src/code/mod.rs src/diff.rs src/diff/tests.rs
git commit -m "isolate Code review and preserve patch alignment"
```

### Task 8: Split the five Code screens

**Coverage** · ORG-11 · ORG-06 · ORG-07 · NAME-07 · CX-10

**Files:**
- Create: `src/views/code/mod.rs`, `src/views/code/list.rs`, `src/views/code/new.rs`, `src/views/code/chat.rs`, `src/views/code/diff.rs`, `src/views/code/pulls.rs`
- Modify: `src/views/code.rs`, `src/nav.rs`, `src/viewport.rs`, `src/views/mod.rs`
- Test: `src/views/code/tests`

**Interfaces:**
- Consumes: Current public view functions, `CodeScreen`, navigation registry and recursive scanner.
- Produces: Re-export `CodeSessionsView`, `CodeNewView`, `CodeChatView`, `CodeDiffView`, `CodePullsView` and `CodePermissionModal` as `fn() -> Element` from mod.rs while callers migrate.

- [ ] **Step 1: Run `nested_code_views_keep_all_destinations`**

Run the established named refresh test, source fixtures and iOS navigation before and after each view move.

```bash
python3 scripts/test-inventory.py one every_scroller_that_names_a_refresh_has_an_arm_that_answers_to_it
python3 scripts/test-inventory.py one nested_sources_exclude_test_decoys
node docs/audit.js both
```

- [ ] **Step 2: Check the starting behavior**

Run `cargo test --locked -p goose-mobile --bin goose-mobile views::code::`

Expected — List, creation, chat, diff and pulls are reachable through the same registry.

- [ ] **Step 3: Move one view per commit**

Keep shared permission presentation in mod.rs and move each screen’s private controls beside it. Keep root mounting, Back, selection, headings and test siblings stable. Split validation and submission decisions from markup before extracting stateful controls.

- [ ] **Step 4: Align navigation terminology**

Where approved, migrate list and new to CodeChatListView and NewCodeChatView. Keep Home covering both Settings and Chats. Use ChatList and ChatDetail only for their screen variants. Preserve destination labels, dump keys and all nine refresh names.

- [ ] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — Mobile navigation, pressing helpers, heading inventory and pull-to-refresh pass. Run IOS-01 and IOS-04 and regenerate captures only if markup changed.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/views/code/mod.rs src/views/code/list.rs src/views/code/new.rs src/views/code/chat.rs src/views/code/diff.rs src/views/code/pulls.rs src/views/code.rs src/nav.rs src/viewport.rs src/views/mod.rs src/views/code/tests
git commit -m "split Code screens behind the navigation registry"
```

### Task 9: Separate OpenCode routes, events and protocol types

**Coverage** · ORG-16 · CX-09 · CLEAN-10b · NAME-17

**Files:**
- Create: `crates/opencode-client/src/manager.rs`, `crates/opencode-client/src/chat.rs`, `crates/opencode-client/src/events.rs`, `crates/opencode-client/src/types.rs`, `crates/opencode-client/src/tests/diffstat.rs`
- Modify: `crates/opencode-client/src/lib.rs`, `crates/mock-opencode-server/src/main.rs`, `crates/mock-opencode-server/src/routes.rs`, `crates/mock-opencode-server/src/turn.rs`
- Test: `crates/opencode-client/src/tests/mod.rs`, `crates/opencode-client/src/tests/diffstat.rs`

**Interfaces:**
- Consumes: Existing public `CodeClient`, raw route, pull, mock and SSE tests. `ChatStat::diffstat` and `PullRequest::diffstat` return `Option<(u32, u32)>`.
- Produces: Unchanged public imports and signatures. Private `const fn diffstat(added: Option<u32>, removed: Option<u32>) -> Option<(u32, u32)>` for complete pairs only, preserving each method’s truncation semantics.

- [ ] **Step 1: Write `diff_counts_require_both_halves`**

Declare `mod diffstat;` in the client’s test-only tests/mod.rs. Use the public methods on decoded records with missing counts, zero counts and a truncated record. Compare both against their original outcomes.

```rust
assert_eq!(missing_pair, None);
assert_eq!(zero_pair, Some((0, 0)));
assert_eq!(truncated_after, truncated_before);
```

- [ ] **Step 2: Check the starting behavior**

Run `cargo test --locked -p opencode-client --lib tests::diffstat::diff_counts_require_both_halves -- --exact` and require one executed case, then `cargo test --locked -p opencode-client`.

Expected — Existing public imports and all route tests pass. Verify a swapped chat ID is detected by the independent route fixtures.

- [ ] **Step 3: Separate the client**

Move ModelRef and its parser together with existing public re-exports. Keep private frame tests beside the relocated decoder and accessible through a test-only child. Keep shared auth, HTTP client, errors and root re-exports in lib.rs. Put manager routes in manager.rs, per-chat operations in chat.rs, SSE in events.rs and protocol records in types.rs. Share count handling only where semantics match. Keep client and mock encoders independent.

- [ ] **Step 4: Simplify mock handlers**

Split chat_server routing from handlers and pump_events setup from event delivery. Use chat_id, pull_number, chat and pull_request in nested merge logic. Preserve IDs, delays, status codes, fixture order and exit behavior.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p opencode-client
cargo test --locked --workspace
```

Expected — Public imports compile and route, pull, stream, attachment and full workspace tests pass. Protected clients remain byte-identical.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- crates/opencode-client/src/manager.rs crates/opencode-client/src/chat.rs crates/opencode-client/src/events.rs crates/opencode-client/src/types.rs crates/opencode-client/src/tests/diffstat.rs crates/opencode-client/src/lib.rs crates/mock-opencode-server/src/main.rs crates/mock-opencode-server/src/routes.rs crates/mock-opencode-server/src/turn.rs crates/opencode-client/src/tests/mod.rs
git commit -m "separate manager and per-chat OpenCode operations"
```

## Exit

Run all five packages, source checks, iOS and Android checks and pinned file and cognitive measurements. No protected artifact differs. Both backends still work alone. Carry remaining UI complexity into the next plan with its observed score.
