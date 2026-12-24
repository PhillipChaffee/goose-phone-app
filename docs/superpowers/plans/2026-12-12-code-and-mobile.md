# Code and Installed Phone Behavior Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Protect standalone Code and the remaining iOS, cross-feature and private Goose journeys.

**Architecture:** Test current HTTP and SSE contracts against local doubles. Pair mounted checks with an independent installed client for native interactions and use a dedicated private session only for compatibility checks.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, reqwest, serde_json, Tokio, XCUITest.

**Spec:** [Goose Mobile review findings](../../review-findings.md#functional-test-inventory) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose Mobile targets iOS and Android only. Prioritize Goose on iOS and keep Code independently usable. Desktop work belongs in Herdr.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Keep the Code manager chat ID distinct from the OpenCode session ID. Preserve `diff_seen`, `code_cache`, `once`, `always`, `reject` and the existing confirmed purge policy.
- Use `com.goosemobile.app` on the Mac Simulator and repeat device-dependent cases on an iPhone. Use no personal accounts for destructive checks.

## Review Focus

- **F1 · Task 1.** A valid 204 for abort must still work when malformed JSON reads are rejected.
- **F2 · Task 3.** A delayed session creation must not borrow B’s agent or attachments.
- **F3 · Task 4.** A CR at the end of a network chunk may be followed by LF in the next chunk.
- **F4 · Task 6.** A permission answered elsewhere must not reappear after a failed local answer.
- **F5 · Task 9.** A warm in-memory transcript alone cannot prove real server replay.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phase 2B. Requires Phase 1 and all of Phase 2A including the Code module registration in Task 10. Run the live cases only after the trust checks pass.

## File map

- `crates/opencode-client/src/lib.rs`, `tests/routes.rs` and `tests/pulls.rs` inside that crate cover transport and decoding. `crates/mock-opencode-server/` drives local manager and OpenCode responses.
- `src/code.rs`, `src/views/code.rs`, `src/views/settings.rs` and `src/attach.rs` own orchestration and UI. `tests/behavior/code.rs` and `cross_feature.rs` protect effects.
- `tests/ios/Cases/` covers native controls. `docs/refactor/device.md` records device-only steps, `docs/refactor/live.md` records private compatibility.
- `docs/refactor/mock-compatibility.md` records the separate comparison with a pinned, isolated Goose binary.

### Fixtures

Use [the mounted driver](2026-12-12-test-harness.md) and independent HTTP recorders from the route tests. Select Code chat `one` with session `sid1` and chat `two` with session `sid2`. Capture method, route, query, body and event order. Exercise Code alone, Goose alone and the other server unreachable. Verify no credentials cross endpoints.

## Tasks

### Task 1: Validate response envelopes before replacing history

**Coverage** · ERR-07 · TYPE-06

**Files:**
- Modify: `crates/opencode-client/src/lib.rs`, `src/code.rs`
- Test: `crates/opencode-client/tests/routes.rs`, `tests/behavior/code.rs`

**Interfaces:**
- Consumes: `CodeClient::json_of(resp: reqwest::Response) -> Result<Value, CodeError>`, `create_session(&self, chat_id: &str) -> Result<SessionMeta, CodeError>`.
- Produces: Private `async fn required_json(resp: reqwest::Response) -> Result<Value, CodeError>` and `async fn action_result(resp: reqwest::Response) -> Result<(), CodeError>`. Keep public signatures.

- [x] **Step 1: Write `invalid_success_cannot_replace_history`**

Feed HTTP 200 invalid JSON to health, chats and history. Compare with valid empty lists and 204 abort. Create sessions with {}, blank ID, then valid ID plus unknown metadata.

```rust
assert!(health.is_err() && chats.is_err() && history.is_err());
assert!(valid_empty.is_empty() && abort.is_ok());
assert_eq!(invalid_prompt_count, 0);
assert_eq!(cached_titles, ["one"]);
```

- [x] **Step 2: Check the starting behavior**

Run `cargo test --locked -p opencode-client --test routes`

Also run `python3 scripts/test-inventory.py one behavior::code::invalid_success_cannot_replace_history` to observe what remains visible on a bad read.

Expected — Bad JSON looks empty and blank IDs can become route components.

- [x] **Step 3: Separate read and action contracts**

Check supported shapes before decoding. Preserve documented per-entry tolerance and 204 actions. Reject missing or whitespace-only target IDs. Keep old history, restore the originating draft and reread sessions before explicit retry. Revise public fallback documentation with compatibility tests.

- [x] **Step 4: Verify the result**

Run

```bash
cargo test --locked -p opencode-client
cargo test --locked -p goose-mobile --bin goose-mobile behavior::code
```

Expected — No empty-ID route. Authoritative empty data succeeds and corrupted data cannot replace trusted state.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- crates/opencode-client/src/lib.rs src/code.rs crates/opencode-client/tests/routes.rs tests/behavior/code.rs
git commit -m "separate Code read validation from empty action responses"
```

### Task 2: Protect workspace creation and deletion

**Coverage** · CODE-01 · STATE-10 · ERR-10 · TYPE-05 · NAME-02 · NAME-14 · DEAD-01

**Files:**
- Modify: `src/code.rs`, `src/views/code.rs`, `src/shell/desktop/home.rs`
- Test: `tests/behavior/code.rs`

**Interfaces:**
- Consumes: `new_code_chat(ctx: &AppCtx, spec: NewSessionSpec, files: Vec<PendingAttachment>)`, `CodeClient::delete_chat(&self, chat_id: &str, purge: bool)`.
- Produces: Internal `RepoSelection { repo: String, base_branch: Option<String> }`, `NewCodeChatSpec`, `WorkspaceDisposition::{Keep,Purge}` and `delete_code_chat_and_workspace(ctx: &AppCtx, chat_id: String)`. Keep the lower-level API.

- [x] **Step 1: Write `create_claims_submission_once`**

Pick repo, base, model, agent and files. Hold POST /api/chats, double-submit, refuse, retry explicitly and inspect payload. Exercise empty, failed and late repo or branch loads. Cancel and refuse deletion from list and menu. Discard an unsent draft separately. Name a dedicated protected test `new_code_chat_reopens_blank`. Type a task and submit it with a.txt, open the new form again and assert an empty task. Verify desktop Home dispatches the first prompt once.

```rust
assert_eq!((creates_pending, creates_after_retry), (1, 2));
assert_eq!((discard_deletes, cancel_deletes), (0, 0));
assert_eq!(confirmed_routes, ["DELETE /api/chats/one?purge=1"]);
assert_eq!(restored_files, ["a.txt"]);
assert_eq!(reopened_task, "");
assert_eq!(desktop_prompt_count, 1);
assert_eq!(submitted_files, ["a.txt"]);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::code::create_claims_submission_once`

Expected — Two concurrent creates reach the manager.

- [x] **Step 3: Claim before dispatch**

Synchronously reserve the form before spawning. Release on definite failure, preserve fields and files, show retry and distinguish empty results. Reconcile uncertain creation before retry. Cover real desktop and phone paths before removing DEAD-01’s artificial setup.

- [x] **Step 4: Clarify names and copy**

Map NewWhere and NewSessionSpec to the names above. Retain the warning about unpushed work and current purge semantics. Review “New Code chat”, “Delete chat and workspace?” and “Discard draft” separately with the owner before changing labels. Otherwise keep existing copy and selectors.

- [x] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::code`

Expected — Both delete entry points send the exact confirmed route once. Refusal and cancellation preserve the workspace. Selection survives retry.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/code.rs src/views/code.rs src/shell/desktop/home.rs tests/behavior/code.rs
git commit -m "prevent duplicate Code workspace creation and preserve form state"
```

### Task 3: Capture immutable turn destinations

**Coverage** · ORG-01 · STATE-07 · TYPE-02 · TYPE-11 · ERR-05 · NAME-03 · NAME-08 · CODE-03 · CROSS-01

**Files:**
- Create: `src/code/target.rs`
- Modify: `src/code.rs`, `crates/opencode-client/src/lib.rs`, `src/views/code.rs`
- Test: `crates/opencode-client/tests/routes.rs`, `tests/behavior/code.rs`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: Goose plan `Owner` and `RequestId`. `send_code_prompt(ctx: &AppCtx, text: String, files: &[PendingAttachment]) -> bool` and `stop_code_turn(ctx: &AppCtx)`.
- Produces: In target.rs add `CodeChatId(String)`, `OpenCodeSessionId(String)`, `PermissionId(String)` and `CodeTarget { owner: Owner, chat: CodeChatId, session: OpenCodeSessionId }`. In the client add `pub struct ModelRef` with `pub fn parse(input: Option<&str>) -> Result<Option<ModelRef>, CodeError>`. Split at the first slash and preserve the remainder.

- [x] **Step 1: Write `delayed_first_prompt_keeps_its_target`**

Hold session creation for one, open two and release. Repeat for existing session switched before dispatch, a 400, lost reply and late stop. Read raw request parts and body from the first POST.

```rust
assert_eq!(routes, ["POST /chat/one/session/sid1/prompt_async"]);
assert_eq!(body["model"]["providerID"], "p");
assert_eq!(body["model"]["modelID"], "family/name");
assert_eq!((body["variant"].as_str(), body["agent"].as_str()), (Some("high"), Some("build")));
assert!(second_stop_visible && second_draft_unchanged);
```

- [x] **Step 2: Write `model_reference_controls_the_exact_request`**

Write `invalid_model_preserves_draft` in the app and drive it with no override, `p/m`, `p/family/name`, `missing-slash`, `/m`, `p/` and an explicitly empty selection. Distinguish absent override from malformed input. Hold all other fields fixed. In routes.rs compare the full body for accepted selections, including the unchanged parts. The app case supplies the malformed-input counts below. Assert zero prompt writes and recoverable input on every rejected app selection.

```rust
assert_eq!(absent, json!({"parts": parts, "variant":"high", "agent":"build"}));
for (actual, id) in [(simple, "m"), (nested, "family/name")] {
    assert_eq!(actual, json!({"parts": parts, "model":{"providerID":"p","modelID":id}, "variant":"high", "agent":"build"}));
}
assert_eq!(malformed_prompt_counts, [0, 0, 0, 0]);
```

- [x] **Step 3: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::code::delayed_first_prompt_keeps_its_target`

Also run `python3 scripts/test-inventory.py one model_reference_controls_the_exact_request --package opencode-client --test routes` and `python3 scripts/test-inventory.py one behavior::code::invalid_model_preserves_draft`. Check the bad selections independently from the delayed send.

Expected — A first prompt may go to two, combine one with sid2 or clear B on failure.

- [x] **Step 4: Freeze the send inputs**

Capture owner, manager chat, turn ID, model, variant, agent, text and files before spawning. Resolve a missing session within that chat, then construct CodeTarget. Validate ownership after waits. Use one validated model parser in the client for session selection and prompt serialization. Expose it additively after checking public API compatibility. The app imports the same type. Accept absent override and reject missing or empty halves.

- [x] **Step 5: Keep state with its turn**

Apply stop, error, unknown delivery and cache effects only to the origin. Verify actual text and decoded files once. Keep `model_or_effort_selected_by_user` and `agent_selected_by_user` through reconnect. Distinguish `selected_chat_id`, `turn_in_progress` and `is_container_running` while preserving the public method.

- [x] **Step 6: Verify the result**

Run

```bash
cargo test --locked -p goose-mobile --bin goose-mobile behavior::code
cargo test --locked -p goose-mobile --bin goose-mobile behavior::cross_feature
cargo test --locked -p opencode-client --test routes
```

Expected — No mixed route, duplicate sends or lost recovery. An idle awake container has no active Stop action.

- [x] **Step 7: Commit the reviewed change**

```bash
git add -- src/code/target.rs src/code.rs crates/opencode-client/src/lib.rs src/views/code.rs crates/opencode-client/tests/routes.rs tests/behavior/code.rs tests/behavior/cross_feature.rs
git commit -m "bind Code turns and cancellations to immutable destinations"
```

### Task 4: Decode SSE across arbitrary chunk boundaries

**Coverage** · TYPE-07 · CODE-03

**Files:**
- Create: `crates/opencode-client/src/frame_tests.rs`
- Modify: `crates/opencode-client/src/lib.rs`
- Test: `crates/opencode-client/src/frame_tests.rs`, `crates/opencode-client/tests/routes.rs`

**Interfaces:**
- Consumes: Existing OpenCode event decoder and raw loopback byte stream.
- Produces: `fn take_event_frame(buffer: &mut Vec<u8>, eof: bool) -> Option<Vec<u8>>` in the client. Retain public event names.

- [x] **Step 1: Write `event_framing_is_chunk_independent`**

Write two session.idle events and a comment heartbeat using LF, CRLF, lone CR and mixed endings. Split each delimiter at every byte. Close the connection, counting idle events and disconnects.

```rust
assert_eq!(observed, ["one", "two", "disconnected"]);
assert_eq!(disconnect_count, 1);
```

- [x] **Step 2: Check decoder remainder privately**

Declare `#[cfg(test)] mod frame_tests;` in lib.rs. Write `retains_only_unfinished_frame` in frame_tests.rs against the existing delimiter logic. Feed a complete first frame and the prefix of the second, then finish it. Exercise actual byte splits here because socket writes may coalesce. The public route case reads only events from `CodeClient::events`.

```rust
assert_eq!(after_first_frame, second_prefix);
assert!(remaining.is_empty());
```

- [x] **Step 3: Check the starting behavior**

Run `python3 scripts/test-inventory.py one event_framing_is_chunk_independent --package opencode-client --test routes`

Run `cargo test --locked -p opencode-client --lib frame_tests::retains_only_unfinished_frame -- --exact` as well. Require one executed result from each command.

Expected — CRLF currently yields only Disconnected.

- [x] **Step 4: Read logical lines**

Consume the actual separator length, waiting for a possible LF after trailing CR unless at EOF. Dispatch complete nonempty data frames in order, ignore heartbeats and preserve incomplete bytes between reads.

- [x] **Step 5: Verify the result**

Repeat both commands. Every split emits exactly two ordered events before one disconnect. Only the private test inspects the buffer.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- crates/opencode-client/src/frame_tests.rs crates/opencode-client/src/lib.rs crates/opencode-client/tests/routes.rs
git commit -m "parse OpenCode event boundaries across network chunks"
```

### Task 5: Reconcile cache, stream and review ownership

**Coverage** · TYPE-10 · CODE-02 · CODE-04 · STATE-09 · ERR-12 · NAME-09 · NAME-15

**Files:**
- Modify: `src/code.rs`, `src/views/code.rs`
- Test: `tests/behavior/code.rs`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: Task 3 `CodeTarget`, the versioned server scope, `drain_cache_writes()` and recorded HTTP and stream completions.
- Produces: `StreamKey { owner: Owner, chat: CodeChatId, request: RequestId }` and `CacheWriteResult::{Stored,Failed}` in code.rs. `open_code_diff(ctx: &AppCtx)` navigates and `refresh_code_diff(ctx: &AppCtx)` updates files.
- Produces: In `src/code.rs` use `DiffStatus::{Initial,Loading,Ready,Refreshing,Failed(String)}` and `DiffState.last_good: Option<Vec<DiffFile>>`, separate from display state and review marks. `Some(vec![])` is an authoritative empty success.

- [x] **Step 1: Write `old_stream_cleanup_cannot_end_a_new_stream`**

Select one, two and one again. Fail old history, delay permission catch-up, close the old stream and reverse diff replies. Compare cache-only, sleeping and reconciled versions. Force a cache write failure followed by a good write. Relaunch offline after each. Check the previously saved transcript and then the replacement.

```rust
assert!(next_chunk_visible && stop_reachable && latest_history_visible);
assert_eq!(message_copies, 1);
assert_eq!(latest_reviewed_files, ["a.rs"]);
assert_eq!(visible_after_offline_restarts, ["last good", "newly saved"]);
```

- [x] **Step 2: Write `diff_refresh_keeps_last_good_files`**

Exercise initial error, retry to populated data, failed refresh, successful empty response and a late success from a previous manager. Inspect lists and errors through the screen. Keep valid rows on refresh failure and clear them on authoritative empty success or manager replacement.

```rust
assert!(initial_error_visible && retry_reachable);
assert_eq!(files_during_refresh, ["a.rs"]);
assert_eq!(files_after_failure, ["a.rs"]);
assert!(refresh_error_visible && empty_success_visible);
assert!(!a_file_visible_on_b && !spinner_after_completion);
```

- [x] **Step 3: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::code::streams::old_stream_cleanup_cannot_end_a_new_stream`

Run `python3 scripts/test-inventory.py one behavior::code::diff_refresh_keeps_last_good_files` separately.

Expected — Chat-only checks can clear a successor. Draining a failed write looks successful.

- [x] **Step 4: Guard each continuation**

Check owner and request on errors, cleanup, cache writes and refresh after every await. Use Loading without prior data and Refreshing with prior data. Commit Ready only on success, keep prior data on Failed and clear owner-specific state on manager replacement. Preserve latest data during wake. Report only sanitized write status. Verify the independent permission journal survives a failing write.

- [x] **Step 5: Pin review semantics**

Exercise expand, hidden lines, mark, changed fingerprint, refresh, reopen and server switch. Use `is_reviewed`, `reviewed_fingerprint`, `reviewed_file_count` and `show_start_errors`. Keep `diff_seen` compatible and use `request_started` only for successful initiation.

- [x] **Step 6: Verify the result**

Repeat both named cases. Latest history, stream and marks survive. Opening a file never marks it reviewed. Last good cache restores without duplicate parts.

- [x] **Step 7: Commit the reviewed change**

```bash
git add -- src/code.rs src/views/code.rs tests/behavior/code.rs tests/behavior/cross_feature.rs
git commit -m "keep Code stream and cache completion with their owner"
```

### Task 6: Preserve unresolved permission decisions

**Coverage** · ERR-02 · ERR-03 · TYPE-05 · CODE-03 · CROSS-03

**Files:**
- Modify: `crates/opencode-client/src/lib.rs`, `src/code.rs`, `src/views/code.rs`
- Test: `crates/opencode-client/tests/routes.rs`, `tests/behavior/code.rs`

**Interfaces:**
- Consumes: Manager permission responses, `CodeTarget`, `PermissionId` and active stream events.
- Produces: In the client `fn decode_permission_report(body: Value) -> Result<PermissionReport, CodeError>`. In the app `enum CodeDecision { Once, Always, Reject }` with `as_wire(&self) -> &'static str`. `answer_code_permission(ctx: &AppCtx, target: CodeTarget, id: PermissionId, decision: CodeDecision)`.

- [x] **Step 1: Write `permission_report_requires_an_explicit_list`**

Use the public routes case for decoding and `rejected_list_decision_stays_actionable` in behavior/code.rs for app effects. Send {"version":1}, invalid entry, unreachable chat and valid empty array in separate trials. Reject a list answer with 409 while streaming. Race a concurrent remote answer. Exercise list and modal options, harmless extra fields and omitted unreachable.

```rust
assert_eq!(rendered_request_labels_after_each_report, [vec!["p1 task"], vec!["p1 task"], vec!["p1 task"], vec![]]);
assert_eq!(reply_routes, ["POST /chat/one/session/sid1/permissions/p1"]);
assert_eq!(wire_choices, ["once", "always", "reject"]);
assert_eq!(automatic_retries, 0);
assert!(retry_visible_after_409 && no_navigation && remote_answer_clears_action);
```

- [x] **Step 2: Check the starting behavior**

Run the two targets independently against the old behavior.

```bash
python3 scripts/test-inventory.py one permission_report_requires_an_explicit_list --package opencode-client --test routes
python3 scripts/test-inventory.py one behavior::code::permissions::rejected_list_decision_stays_actionable
```

Expected — Missing permissions can clear the queue and a rejected decision can disappear while attached.

- [x] **Step 3: Reconcile authoritatively**

Require the array and routing IDs. Preserve unresolved status for ambiguous results. Reconcile a rejected choice against the target session even if its stream is active. Do not revive expired or externally answered requests. Convert only the three explicit choices at the wire boundary.

- [x] **Step 4: Verify the result**

Repeat both focused cases, then run

```bash
cargo test --locked -p opencode-client --test routes
cargo test --locked -p goose-mobile --bin goose-mobile behavior::code
```

Expected — Unknown choices never grant permission. One confirmed decision targets one request. Row actions do not navigate.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- crates/opencode-client/src/lib.rs src/code.rs src/views/code.rs crates/opencode-client/tests/routes.rs tests/behavior/code.rs
git commit -m "preserve Code approvals until authoritative reconciliation"
```

### Task 7: Require positive merge evidence

**Coverage** · CODE-05 · ERR-04 · NAME-16

**Files:**
- Modify: `src/code.rs`, `src/views/code.rs`, `crates/opencode-client/src/lib.rs`
- Test: `crates/opencode-client/tests/pulls.rs`, `tests/behavior/code.rs`

**Interfaces:**
- Consumes: `PullRequest::is_mergeable(&self) -> bool` and `MergeOutcome { merged, sha, pull }`.
- Produces: App-only `fn can_offer_merge(pull: &PullRequest) -> bool` and `fn confirmed_merge(number: u64, outcome: &MergeOutcome) -> bool` in code.rs. Preserve the server field and public method.

- [x] **Step 1: Write `unconfirmed_merge_never_reports_success`**

Use mock #42. Inspect open, closed, draft and check-state eligibility. Cancel, then send once. Respond with merged false, malformed data, mismatched pull, 409, 422, lost reply and confirmed success in independent cases.

```rust
assert_eq!(cancel_posts, 0);
assert_eq!(merge_posts, 1);
assert!(!app.visible("Merged #42"));
assert!(pull_still_open && same_pull_refetched);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::code::merge::unconfirmed_merge_never_reports_success`

Expected — HTTP 200 with {"merged":false} can display Merged #42.

- [x] **Step 3: Confirm the specific operation**

Require positive merged status corroborated by a nonempty SHA or an authoritative reread of the same merged pull. Reject contradictory evidence and mismatched returned numbers. Refresh only the initiating chat and pull on uncertainty. Keep status and error visible, never repeat the write.

- [x] **Step 4: Verify the result**

Run

```bash
cargo test --locked -p opencode-client --test pulls
cargo test --locked -p goose-mobile --bin goose-mobile behavior::code
```

Expected — Negative variants never show premature success. A confirmed eligible mock merge updates only #42.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- src/code.rs src/views/code.rs crates/opencode-client/src/lib.rs crates/opencode-client/tests/pulls.rs tests/behavior/code.rs
git commit -m "require confirmation before showing a successful merge"
```

### Task 8: Exercise native controls and independent services

[Second Mac trial](../../refactor/platforms.md#phase-2b-native-suite-at-a34d313) blocked all nine methods at build time. The later [trial 13](../../refactor/mac-verification-results.md#phase-2b-0b203fb-13) passed Step 5 with the separate pilot, 36/36 first attempts, zero skips and the expected negative control failure. At sign-off build for testing first, then run the pilot and all eight methods independently. Compare a clean streaming pass with a forced-follow failure on the same configuration. Verify page two after retry and rerun the standalone selector added in `87a8388`.

[IOS-02 installed rerun](../../refactor/platforms.md#phase-2b-installed-keyboard-rerun-at-c64c557) passed 24/24 keyboard sends. Preserve this case in the repeatable suite. Track [Thinking near the action row](../../refactor/visual-reference.md#thinking-at-the-transcript-boundary) separately.

[Trial 05](../../refactor/mac-verification-results.md#phase-2b-f0fbbd4-05) passed 28 of 36 first attempts. Only the combined streaming method failed across all eight configurations. Trial 06 narrowed failures to SE Large refocus and SE Accessibility XXXL post-Stop drag in both themes. For subsequent debugging follow the [focused workflow](2026-12-12-goose-mobile-refactor.md#mac-checks-and-parallel-work). Start with the failing configuration and Step 2. Check Send from history, keyboard dismissal, the reading anchor, Jump, Stop and the final Code upload. Use the additional device size if it reproduces a distinct failure.

**Coverage** · IOS-01 · IOS-02 · IOS-03 · IOS-04 · IOS-05 · IOS-06 · IOS-07 · IOS-08 · CROSS-07

**Files:**
- Create: `tests/ios/Cases/MobileTests.swift`, `docs/refactor/device.md`
- Modify: `tests/ios/Driver/Phone.swift`, `tests/ios/GooseUITests.xcodeproj/project.pbxproj`
- Test: `tests/ios/Cases/MobileTests.swift`, `tests/behavior/cross_feature.rs`

**Interfaces:**
- Consumes: Harness `Phone` and `Journey`. Launch the Goose and Code mocks separately on 3285 and 4399 and together.
- Produces: `MobileTests.testKeyboardAndFollow()`, `testDrawerAndRefresh()`, `testPickerCancellation()`, `testResumeDuringApproval()`. Add `standalone_backends_keep_credentials_separate` in Rust.

- [x] **Step 1: Write `testKeyboardAndFollow`**

Register MobileTests.swift in the shared functional scheme first. Put accessibility queries in the driver. Send slow notool, type a multiline draft, hide keyboard, scroll up and observe a later chunk, jump to latest, switch focus and stop. Bind draft and Stop elements by accessibility labels.

The [installed failure at 08e0d8c](../../refactor/mac-verification-results.md#ios-02-keyboard-constraint) puts Send below the keyboard toolbar with a pending file. Repeat with and without the file, with Diff and Pull requests available. Include the [Code keyboard case](../../refactor/visual-reference.md#code-keyboard-case-for-ios-02). Before changing styles, add a regression in `scripts/tests/code-jump.js` at width 320, root 53 and visual heights 280 and 320, with and without an action row. Run `node --test scripts/tests/code-jump.js` and verify the missed Send hits. In MobileTests.swift check a small Simulator with maximum text size and the software keyboard visible. Record its actual viewport. Verify that the input, Send or Stop, Jump and the latest line remain reachable while editing and after keyboard dismissal. Preserve the draft and check for duplicate sends.

```swift
XCTAssertEqual(draft.value as? String, "first\nsecond")
XCTAssertTrue(stop.isHittable)
XCTAssertFalse(followedWhileReading)
XCTAssertTrue(latestVisibleAfterJump)
```

- [x] **Step 2: Check the starting behavior**

[Trial 06](../../refactor/mac-verification-results.md#phase-2b-0c79ca3-06) passed the clean 17 Large light case and caught forced follow at the first drag.

Run `xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO -only-testing:GooseUITests/MobileTests/testKeyboardAndFollow`

Expected — An empty target, wrong shell or inaccessible action is a gap. In a disposable fixture force auto-follow while reading and require failure.

- [x] **Step 3: Add the Simulator cases**

Cover all seven drawer destinations, Back, cancelled swipes, pull success and failure with spinner cleared, picker selection and cancellation, force quit, resume and relaunch. Keep state only for restart tests. Assert one original prompt and no repeated approval. Exercise each backend with the other absent and unreachable. Verify endpoints and auth headers independently without logging secrets.

- [x] **Step 4: Record the physical matrix**

In device.md give the setup, action, observable outcome and result per IOS ID. Repeat Photos, Camera, Files, denied permissions, network loss, Wi-Fi to cellular, stale connection, large accessibility text and VoiceOver on iPhone. Use small and large Simulators with both themes. Require draft recovery, reachable actions, correct replay and no duplicate send.

- [x] **Step 5: Verify the result**

Set `CASE`, a fresh `RUN_DIR`, the clean installation and matching mocks per [device.md](../../refactor/device.md). Run one method at a time.

```bash
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO "-only-testing:GooseUITests/${CASE:?}" -resultBundlePath "${RUN_DIR:?}/Phone.xcresult"
python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate
```

At sign-off run the clean pilot with both observers separately, then select each of the eight methods independently with fresh fixtures as described in [device.md](../../refactor/device.md). Count the four single runs plus the combined streaming and three Code keyboard methods on two sizes, two themes and two text sizes. Require 36/36 first attempts, zero skips and passing independent backend checks on the same revision. Report the device-only cases individually.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- tests/ios/Cases/MobileTests.swift docs/refactor/device.md tests/ios/Driver/Phone.swift tests/ios/GooseUITests.xcodeproj/project.pbxproj tests/behavior/cross_feature.rs
git commit -m "cover mobile gestures lifecycle and backend isolation"
```

### Task 9: Prove real replay separately from warm reopening

**Coverage** · LIVE-01 · LIVE-02 · LIVE-03 · CORE-04 · IOS-07

**Files:**
- Create: `docs/refactor/live.md`
- Modify: `docs/refactor/results.md`
- Test: `tests/behavior/goose.rs`

**Interfaces:**
- Consumes: A private test-only Goose endpoint, an isolated working directory, installed app and a known non-personal chat. Code unset.
- Produces: A redacted record per live ID with revision, OS, route class, server/provider/model version, prompt label and outcome. `warm_reopen_and_replay_are_distinct` verifies the distinction on the mock.

- [x] **Step 1: Write `warm_reopen_and_replay_are_distinct`**

Count session/load requests for A on initial open, same-chat reopen, B then A, and a relaunch and explicit reselect of A on the same server. Save only counts and outcome.

```rust
assert_eq!(load_counts_for_a, [1, 1, 2, 3]);
assert_eq!(complete_exchange_copies, 1);
assert_eq!(sent_prompts, 1);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one warm_reopen_and_replay_are_distinct`

Expected — Simply reopening A leaves the count at one. This proves why a fresh-process check is needed.

- [ ] **Step 3: Run LIVE-01**

Follow `docs/iphone-setup.md` on the Mac. Connect, authenticate, initialize ACP, list and open a known chat without sending a prompt. Keep credentials and private history out of captures.

- [ ] **Step 4: Run LIVE-02**

Only where test model usage is intended, send one short tool-free text prompt in a fresh test chat. Check streaming. Terminate the app, reconnect and reopen the test chat. Establish a real history load with a sanitized server observation when available. Check one complete exchange, independent of exact wording. Record warm reopening separately.

- [ ] **Step 5: Run LIVE-03**

Background the app or change the network, reconnect and verify the same test session without resubmission. Keep fault injection and all destructive operations on mocks.

- [x] **Step 6: Verify the result**

Repeat Step 2. Mock counts match. Mark each live run Passed, Failed or Unrun with the reason. Never substitute a mock pass for the private check.

- [x] **Step 7: Commit the reviewed change**

```bash
git add -- docs/refactor/live.md docs/refactor/results.md tests/behavior/goose.rs
git commit -m "distinguish cached chat reopen from private Goose replay"
```

### Task 10: Compare the mock with pinned local Goose

**Coverage** · [Public client and mock fidelity](../../review-findings.md#what-stays-fixed)

**Files:**
- Create: `docs/refactor/mock-compatibility.md`
- Test: `crates/goose-acp-client/examples/goose_smoke.rs`, `crates/mock-goose-server/src/features/core.rs`

**Interfaces:**
- Consumes: The existing smoke example’s two positional arguments, a disposable local Goose profile, synthetic secret and a fresh Goose mock. Use the measured local Goose 1.46.0 from `0641583:docs/corrected-findings.md` as the initial compatibility pin. This makes no assumption about the private deployment.
- Produces: A sanitized table with exact binary version and digest, client and mock revisions, probe outcome, initialization, user-session listing shape and any drift. After the [example rename](2026-12-12-cleanup-and-full-lint.md#task-6-keep-distinct-diagnostics-and-remove-launcher-assumptions) select `goose_smoke`.

- [x] **Step 1: Check `local_goose_list_without_prompt`**

Use a dedicated synthetic OS profile on the Mac or Linux with no private sessions or credentials. Seed one synthetic user conversation through the isolated local fixture setup so the required row fields are exercised. If only an empty list is available, report the populated-row comparison as Unrun. Set `GOOSE_BIN` to the pinned executable. Verify `"$GOOSE_BIN" --version` and `shasum -a 256 "$GOOSE_BIN"`. Record a missing pin as Unrun. Compare each service with the same client. Require the following observations.

```python
assert probe_ok and initialized and user_list_decoded
assert new_sessions == prompts == 0
```

- [x] **Step 2: Prove refusal is visible**

Start `cargo run --locked -p mock-goose-server -- 3285` in a separate terminal. Run `cargo run --locked -p goose-acp-client --example goose_smoke -- http://127.0.0.1:3285 wrong-synthetic-key`. Expected — Mock authentication fails before listing. Use deliberate failures only on the mock.

- [x] **Step 3: Start the pinned local service**

In the disposable profile run `GOOSE_SERVER__SECRET_KEY=local-synthetic-key "$GOOSE_BIN" serve --platform desktop --enable-scheduler --host 127.0.0.1 --port 3284`. Use loopback only. Confirm the installed version supports these options.

- [x] **Step 4: Compare the successful paths**

```bash
cargo run --locked -p goose-acp-client --example goose_smoke -- http://127.0.0.1:3285 mock-secret
cargo run --locked -p goose-acp-client --example goose_smoke -- http://127.0.0.1:3284 local-synthetic-key
```

Expected — Both probe, initialize and list successfully without mode flags. Compare required fields and kinds. Different session counts are valid. Verify the smoke invocation issues no create or prompt by checking the selected branch and available request records. Keep raw output local because titles and snippets are printed. Investigate drift before relying on affected fixtures. Repeat after protocol or mock changes.

- [x] **Step 5: Commit only the sanitized observations**

```bash
git add -- docs/refactor/mock-compatibility.md
git commit -m "record no-prompt mock compatibility against pinned local Goose"
```

## Exit

See [platform evidence for all 32 journeys](../../refactor/results.md#functional-coverage-by-platform). The installed Simulator suite and [visual comparison](../../refactor/visual-reference.md#thinking-at-the-transcript-boundary) passed the approved Phase 2B criteria at `0b203fb`. Signed device, [private checks](../../refactor/live.md) and digest-pinned Linux comparison remain unrun. Do not freeze the baseline.

Run `cargo test --locked --workspace` and the functional iOS scheme. Record all 32 functional IDs and three live IDs with their platform and evidence. Hold affected changes with unresolved wrong-target, unconfirmed write or lost-decision behavior.
