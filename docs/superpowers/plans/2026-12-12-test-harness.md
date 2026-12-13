# Test Harness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove a regression can fail for the right reason in the shared Rust harness and the installed iOS app.

**Architecture:** Reuse the existing scripted ACP server, mounted Dioxus controls and isolated storage. Keep platform adapters mutable and independent of protected actions and expected results.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, Tokio, serde_json, XCUITest, Python 3.

**Spec:** [Goose Mobile review findings](../../review-findings.md#where-tests-live) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose is primary for now. iOS comes first. Code must work independently. Retain Android compatibility and the desktop shell in development.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Use the binary target `goose-mobile`, `tests/behavior/mod.rs` and the installed bundle `com.goosemobile.app`. Keep test-only imports behind `#[cfg(test)]`.
- Do not use fixed sleeps, screen coordinates or ordinal inputs. Hold replies after receipt and release them deliberately.

## Review Focus

- **F1 · Task 1.** A validation toast from an earlier refusal must never satisfy a later wait.
- **F2 · Task 2.** Two servers with overlapping method names must release only the selected reply.
- **F3 · Task 3.** Two Delete controls after a redraw must not let an ambiguous query choose the first.
- **F4 · Task 4.** A class found only in a nested test fixture must not satisfy a production scan.
- **F5 · Task 6.** After cancelling one swipe, confirming a second swipe must delete only its row.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phase 1. Start with the recorded Phase 0 inventory. New tests always live in separate files.

## File map

- `src/state/tests/refusal.rs` isolates the intermittent case. `src/serverkit.rs` and `src/testkit.rs` own AppCtx setup, fresh storage and controlled replies.
- `src/views/press.rs` owns traversal. `tests/support/` owns the UI driver. `tests/behavior/` owns journeys. `src/main.rs` wires both into the app binary.
- `src/selfscan.rs`, `src/viewport.rs`, `src/citations.rs`, `src/inherit.rs` and `src/voice.rs` own source checks.
- `tests/ios/GooseUITests.xcodeproj` builds a separate UI runner. `tests/ios/Driver/` contains queries and `tests/ios/Cases/` contains scenarios.
- `crates/mock-goose-server/examples/ios_sessions.rs` independently checks all pages. `crates/mock-goose-server/src/main.rs` records a minimal opt-in event log for synthetic pilot runs.

### Harness conventions

Use `cargo test --locked -p goose-mobile --bin goose-mobile behavior::` for the protected Rust scenarios. Each named Rust test in the plan is a standalone `#[test]` or `#[tokio::test]` as appropriate. Place new cases in the Test paths, and declare each parent before running Step 2. Use the [single-case check](2026-12-12-goose-mobile-refactor.md#task-2-capture-and-compare-cargo-discovery) for individual cases. Never count zero matches. Capture local bindings at the stated observation point. When harness changes alter existing private tests, list both old and new names in `docs/refactor/test-moves.tsv` and compare passing sets. Test fixtures may include synthetic strings only.

### Driver boundary

Expose per-scenario fixture control in `tests/support/`. `Journey::hold(&self, method_or_route: &str) -> ReplyGate` delegates to the ACP gate or a matching HTTP gate. `Journey::wait_for(&mut self, text: &str) -> bool` pumps up to 5 seconds for rendered text. `Journey::calls` returns recorded parameter objects or HTTP bodies in arrival order, scoped to that server. Use `Journey::routes(&self) -> Vec<String>` for the observed HTTP verb, path and query. `Journey::relaunch(&mut self)` remounts from the same isolated storage with no in-memory state. `Journey::visible_count(&self, scope: &str, label: &str) -> usize` counts matching rendered controls in that region. Never expose internal queue lengths, stream flags or layout selectors to protected cases. Keep named actions and actual expectations in the case. Helpers must not infer success from the selected screen or return canned observations. Use `use crate::support::Journey;` in the binary tests. Record all intentional name changes, including the split refusal case.

## Tasks

### Task 1: Separate local validation from server refusal

**Coverage** · Flake

**Files:**
- Create: `src/state/tests/refusal.rs`, `docs/refactor/test-moves.tsv`
- Modify: `src/state.rs`
- Test: `src/state/tests/refusal.rs`

**Interfaces:**
- Consumes: `App::mount()`, `serve(refusing)`, `app.settle_until(Duration, predicate)` from the existing state tests.
- Produces: `missing_directory_keeps_draft` and `refused_create_restores_draft`, with fresh mounts and separate request logs.

- [x] **Step 1: Write `refused_create_restores_draft`**

Declare `mod refusal;` inside the existing inline state tests module, loading `src/state/tests/refusal.rs` with private access through `super`. Split `a_refused_create_gives_the_first_message_back`. First keep the old wait. Seed “rotate the tailscale cert”. Leave the directory empty in the first case, set `/srv/work` in the second and reply with RPC error -32000. Inject a previous validation toast in a diagnostic run.

```rust
assert_eq!(app.toast().as_deref(), Some("Failed to create session: the working directory does not exist"));
assert_eq!(server.count("session/new"), 1);
assert_eq!(server.count("session/prompt"), 0);
assert_eq!(draft, "rotate the tailscale cert");
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one refused_create_restores_draft`

Expected — With the old any-toast wait and stale toast, the exact message assertion fails.

- [x] **Step 3: Wait for the correct outcome**

Wait up to 5 seconds for the exact server message, retain the Settings assertion, and check zero new and prompt requests for local validation. Record the original case as retired by this split and the two replacement names as additions in `docs/refactor/test-moves.tsv` using the [mapping format](2026-12-12-protected-baselines.md#task-2-migrate-one-private-module-per-commit).

- [x] **Step 4: Verify the result**

Run

```bash
python3 scripts/test-inventory.py one missing_directory_keeps_draft
for n in {1..20}; do python3 scripts/test-inventory.py one refused_create_restores_draft || exit 1; done
```

Expected — Both cases pass, including 20 consecutive isolated executions with 20 named passes of the server case. Repeat the workspace run and preserve every failure.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- src/state/tests/refusal.rs docs/refactor/test-moves.tsv src/state.rs
git commit -m "isolate validation and session refusal waits"
```

### Task 2: Unify mock setup and explicit reply ordering

**Coverage** · ORG-04 · CLEAN-09

**Files:**
- Create: `src/serverkit/tests.rs`
- Modify: `src/serverkit.rs`, `src/testkit.rs`, `src/recipes.rs`, `src/scheduler.rs`, `src/skills.rs`, `src/extensions.rs`, `src/views/chat.rs`, `src/views/sessions.rs`
- Test: `src/serverkit/tests.rs`

**Interfaces:**
- Consumes: Existing `Script = fn(&str, &Value) -> Reply`, `Harness::connected(script: Script) -> (Harness, Server)` and `testkit::in_storage_scope`.
- Produces: In `src/serverkit.rs` expose `fn memory_ctx() -> AppCtx` inside a mounted scope, `Server::hold(&self, method: &str) -> ReplyGate`, `async fn ReplyGate::received(&mut self) -> Value` and `release(self) -> ()`. Retain `Server::count(&self, method: &str) -> usize`.

- [x] **Step 1: Write `held_reply_belongs_to_one_server`**

Declare `mod tests;` in test-only serverkit and start with a minimal shared release channel to exercise the isolation assertion. Await receipts while driving the mounted runtime. Hold session/load for both A and B before issuing requests. Capture the two parameter objects. Release only B, pump the mounted harness and capture completed session IDs.

```rust
assert_eq!(a_params["sessionId"], "one");
assert_eq!(b_params["sessionId"], "two");
assert_eq!(completed, ["two"]);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one held_reply_belongs_to_one_server`

Expected — A global release or a sleep lets A complete or times out.

- [x] **Step 3: Move the test server**

Consolidate the Recipes, Scheduler and serverkit builder and the matching Skills and Extensions socket loops. Preserve feature-specific scripts, refusals and disconnects. Key barriers per server and method in FIFO order. Use a channel for receipt and a one-shot release, fail after 5 seconds of wall time while pumping the runtime for live socket tests. Never block the thread responsible for making progress. Use paused time only in isolated timer tests. B must progress independently.

- [x] **Step 4: Rewire test callers**

Remove imports of `scheduler::tests` from other features. Give every mount fresh storage and mock data. Keep actual persistence tests on their real storage path with isolated keys.

- [x] **Step 5: Verify the result**

Run `cargo test --locked --workspace`

Expected — The new test and existing feature tests pass. No cross-feature imports of private Scheduler tests remain.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/serverkit/tests.rs src/serverkit.rs src/testkit.rs src/recipes.rs src/scheduler.rs src/skills.rs src/extensions.rs src/views/chat.rs src/views/sessions.rs
git commit -m "share scoped ACP test setup and reply barriers"
```

### Task 3: Resolve live controls after every redraw

**Coverage** · ORG-05 · CX-07

**Files:**
- Create: `src/views/press/tests.rs`
- Modify: `src/views/press.rs`, `src/views/chat.rs`, `src/views/code.rs`, `src/views/sessions.rs`
- Test: `src/views/press/tests.rs`

**Interfaces:**
- Consumes: `Pressable::mount(seed: fn(&AppCtx), view: fn() -> Element) -> Self`, `Mounted` in Sessions, and `hydration_ids` in press.
- Produces: One `fn control(dom: &VirtualDom, scope: &str, role: &str, label: &str) -> Result<ElementId, String>` in `src/views/press.rs`. Scope is a visible row or dialog label. Empty scope searches the entire view.

- [x] **Step 1: Write `nested_duplicate_buttons_require_scope`**

Declare `mod tests;` in test-only press.rs. Adapt the existing first-match lookup to the new signature for the first run. Mount two rows containing Delete, redraw with reversed rows and activate the button in row B. Count events before and after a text input and Enter.

```rust
assert!(control(&dom, "", "button", "Delete").is_err());
assert_eq!(deleted, ["B"]);
assert_eq!(submitted, ["notool"]);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one nested_duplicate_buttons_require_scope`

Expected — A first-match or positional selector deletes A or accepts ambiguity.

- [x] **Step 3: Share traversal**

Extract nested template, dynamic and component traversal once. Match role and associated label within the selected subtree on each action. Reject zero or multiple matches. Requery after rendering. Delegate existing Chat, Code and Sessions helpers to it without combining their assertions.

- [x] **Step 4: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — The ambiguity check, typing, Enter and redraw cases each dispatch exactly once. Run all press and mounted tests.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- src/views/press/tests.rs src/views/press.rs src/views/chat.rs src/views/code.rs src/views/sessions.rs
git commit -m "share scoped live control lookup across views"
```

### Task 4: Preserve source-check coverage through moves

**Coverage** · TEST-02 · ORG-06 · ORG-07 · CX-08 · CLEAN-02

**Files:**
- Create: `src/selfscan/tests.rs`
- Modify: `src/selfscan.rs`, `src/viewport.rs`, `src/inherit.rs`, `src/voice.rs`, `src/citations.rs`, `src/views/code.rs`
- Test: `src/selfscan/tests.rs`

**Interfaces:**
- Consumes: Existing class extraction, literal scanning, pull-to-refresh names, Code headings and citation resolver.
- Produces: `selfscan::production_files(root: &Path) -> std::io::Result<Vec<PathBuf>>` returns sorted production module paths. `selfscan::production_source(path: &Path) -> std::io::Result<String>` masks test-only regions while retaining line numbers.

- [x] **Step 1: Write `nested_sources_exclude_test_decoys`**

Register the new child via `mod tests;` in selfscan.rs. Drive the existing flat reader against a temporary tree with a nested Code view, an external test module, quoted comment delimiters, a class only in tests, a selector list, a valid citation and a broken path at line 3. Collect refresh declarations, class set and unresolved path locations.

```rust
assert_eq!(refresh, ["code", "diff", "pulls"]);
assert!(!classes.contains("only-in-tests"));
assert_eq!(broken, [("view.rs", 3)]);
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one nested_sources_exclude_test_decoys`

Expected — Flat traversal misses the nested declarations. Text matching includes the decoy.

- [x] **Step 3: Replace the citation count**

Replace the 600-citation minimum with the two path fixtures. Keep diagnostics for real broken paths, including the line number. Separate lexing from policy and preserve escapes, comments and genuine mobile-only exclusions.

- [x] **Step 4: Switch source readers**

Discover nested production modules and follow external test-only declarations accurately. Cover desktop and shared class extraction and heading checks. Capture sorted production class, literal and heading sets before and after a temporary move. Require all nine refresh declarations at the reference, including code, diff and pulls.

- [x] **Step 5: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — All nine remain visible. In disposable copies an unhandled refresh and a dropped heading each fail. The class, wording and citation fixtures pass.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- src/selfscan/tests.rs src/selfscan.rs src/viewport.rs src/inherit.rs src/voice.rs src/citations.rs src/views/code.rs
git commit -m "make production scans independent of test and view locations"
```

### Task 5: Prove the shared journey can catch a wrong destination

**Coverage** · CORE-02 · CROSS-06

**Files:**
- Create: `tests/support/mod.rs`, `tests/support/goose.rs`, `tests/support/code.rs`, `tests/behavior/mod.rs`, `tests/behavior/goose.rs`
- Modify: `src/main.rs`, `src/views/sessions.rs`, `src/views/settings.rs`
- Test: `tests/behavior/goose.rs`

**Interfaces:**
- Consumes: Task 2 barriers, Task 3 controls, Sessions `Mounted`, `testkit::in_storage_scope` and existing local HTTP route fixtures.
- Produces: In `tests/support/mod.rs` implement `Journey::goose() -> Self`, `Journey::code() -> Self`, `tap(&mut self, scope: &str, label: &str)`, `type_text(&mut self, label: &str, value: &str)`, `visible(&self, text: &str) -> bool`, `calls(&self, method_or_route: &str) -> Vec<serde_json::Value>` and `draft(&self) -> String`. Use full RPC methods or HTTP verb plus path.

- [x] **Step 1: Register the binary tests and write `confirmed_delete_targets_only_the_selected_chat`**

In `src/main.rs` load `mod behavior;` with `#[cfg(test)]` and `#[path = "../tests/behavior/mod.rs"]`. Load `mod support;` the same way from `../tests/support/mod.rs`. Register `mod goose;` in behavior/mod.rs, and `mod goose;` and `mod code;` in support/mod.rs. Build the minimum working Goose driver from the mounted view, isolated storage, labelled controls and event recorder before testing. Keep all AppCtx, navigation, element and mock imports in support.

Configure Settings through labels, then list A and B. Search twice, return the older response last, clear search, cancel deletion of A, record count and confirm deletion of B. Test a refusal separately. Use a mock that records raw parameters independently of the app.

```rust
assert_eq!(before_confirm, 0);
assert_eq!(deleted_ids, ["B"]);
assert!(app.visible("A"));
assert!(!app.visible("B"));
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one behavior::goose::confirmed_delete_targets_only_the_selected_chat`

Expected — Original flow passes. In a disposable copy retarget the delete to A. The exact ID assertion must fail even if the list refreshes.

- [x] **Step 3: Prove the adapter survives a move**

On the unmodified flow capture the name and passing result, move only the handler in another disposable copy, then run the identical test and driver. Restore the clean reference. Retain both results and the wrong-ID failure.

- [x] **Step 4: Complete the session cases**

Include creation, paging, resume, rename and refusal. Assert ordered result IDs, refreshed titles and no write on cancellation. Implement the Code adapter against loopback, retaining raw route, query and body. Keep unrelated reads unconstrained.

- [x] **Step 5: Verify the result**

Repeat Step 2 and run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose`. Expected — The single named case runs exactly once, the whole session set passes and returning a wrong destination or stale search results fails in a disposable copy.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- tests/support/mod.rs tests/support/goose.rs tests/support/code.rs tests/behavior/mod.rs tests/behavior/goose.rs src/main.rs src/views/sessions.rs src/views/settings.rs
git commit -m "protect session actions with observable request assertions"
```

### Task 6: Drive the installed iOS application

**Coverage** · IOS-01 · CORE-03

**Files:**
- Create: `tests/ios/GooseUITests.xcodeproj/project.pbxproj`, `tests/ios/GooseUITests.xcodeproj/xcshareddata/xcschemes/GooseUITests.xcscheme`, `tests/ios/Driver/Phone.swift`, `tests/ios/Cases/GooseTests.swift`, `crates/mock-goose-server/examples/ios_sessions.rs`
- Modify: `docs/refactor/platforms.md`, `crates/mock-goose-server/src/main.rs`
- Test: `tests/ios/Cases/GooseTests.swift`, `crates/mock-goose-server/examples/ios_sessions.rs`

**Interfaces:**
- Consumes: Phase 0 Mac setup and the real Goose mock on port 3285, Code unset.
- Produces: Functional-only `GooseUITests` shared scheme and target, `Phone.app: XCUIApplication` and driver methods `connectGoose()`, `open(_ title: String)`, `send(_ text: String)`, `text(_ label: String) -> XCUIElement`, `rowExists(_ title: String) -> Bool` and `transcriptCount(_ text: String) -> Int`. Keep selectors, swipe, confirmation and scoped transcript queries in `Phone.swift`.
- Produces: `ios_sessions before DIR` stores synthetic IDs by title. `ios_sessions after DIR` checks the new list and `DIR/events.jsonl`. Both use loopback 3285, mock-secret and a fresh ACP connection. Exit nonzero on an incomplete or ambiguous observation.

- [x] **Step 1: Install the independent observer**

Implement the example using `SessionQuery::new(&SessionKind::ALL, None)` and `query.next_page(&page)` until exhausted. Reject repeated IDs, cursors or titles and require all seven starting IDs. In the mock, only when `MOCK_PILOT_LOG` is set, append method and synthetic session ID in receive order for list, load, prompt and delete. Record no text, headers or credentials. Start a fresh process on the Mac in a separate terminal with the same absolute RUN_DIR for each trial.

```bash
MOCK_PILOT_LOG="$RUN_DIR/events.jsonl" cargo run --locked -p mock-goose-server -- 3285
```

- [ ] **Step 2: Register and install the UI runner**
  - [x] Build the shared scheme, install the clean reference and inspect the live WebView via [XCUITest and screenshots](../../refactor/platforms.md#installed-ios-pilot-ios-01-core-03).
  - [ ] Repeat the inspection in the Accessibility Inspector GUI.

Create the Xcode project, UI-testing target, shared scheme and both Swift file memberships. Use `XCUIApplication(bundleIdentifier: "com.goosemobile.app")`. Install the reference Simulator .app from Phase 0 with `xcrun simctl install "$UDID" "$APP_BUNDLE"` on a clean dedicated Simulator. Inspect the WebView in Accessibility Inspector. Implement the driver against actual unique labels. Use `launch()` for a fresh process and `activate()` for resume. Keep transport addresses in the driver. For Simulator use the loopback defaults below. For signed runs inject the equivalent authenticated private route to the same isolated fixtures through the local runner. Keep real credentials outside this scheme.

- [x] **Step 3: Write `testConnectSendReplayAndSwipe`**

On Simulator use `http://127.0.0.1:3285`, `mock-secret` and `/home/demo`. Require both rows below before acting. Open Seeded example chat, send `notool` once and wait for the completed assistant answer. Open Tailscale certificate rotation, return to the list, swipe that row and cancel. Refresh to create a list-request boundary. Require both rows before swiping the same row again to confirm. Refresh, reopen the survivor and verify its transcript. Use fixture titles on the first page. Keep the three-page case in the independent observer.

```swift
XCTAssertTrue(seedVisibleAfterCancel && certificateVisibleAfterCancel)
XCTAssertEqual(replayedPromptCount, 1)
XCTAssertEqual(replayedSeedQuestionCount, 1)
XCTAssertTrue(completedAnswerAppearsOnce)
XCTAssertFalse(deletedRowExistsAfterRefresh)
```

Use `rowExists` for both labels after cancelling and for the deleted row after confirmation. On reopening count `notool` and `What files are in my project?` with `transcriptCount`. Require the new response’s final text, excluding indicators and the seeded answer.

- [x] **Step 4: Run the pilot on the reference app**

```bash
cargo run --locked -p mock-goose-server --example ios_sessions -- before "$RUN_DIR"
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO -only-testing:GooseUITests/GooseTests/testConnectSendReplayAndSwipe -resultBundlePath "$RUN_DIR/Pilot.xcresult"
cargo run --locked -p mock-goose-server --example ios_sessions -- after "$RUN_DIR"
```

Expected — One named test passes. Require zero deletes through the post-cancel refresh, one subsequent delete for the chosen ID, exactly the original IDs minus that ID across all pages, one prompt and a subsequent real load of the survivor after visiting the other chat. Reject a missing boundary. Before the first swipe explicitly refresh the list, then refresh after cancel. Capture the two distinct list completions in the driver. Require no delete between them. Check the prompt and later reload share the original seeded ID. Keep raw results local.

- [x] **Step 5: Prove sensitivity**

[Simulator evidence](../../refactor/platforms.md#installed-trial-results) covers both mock faults, a wrong app request, an extracted handler and the restored reference.

Repeat Steps 1–4 with fresh directories, fixtures and app data. In separate disposable copies acknowledge deletion without removing anything and redirect deletion to the survivor. Require both negative controls to fail. Any inaccessible control gets a specific recorded gap and a separate label fix before rerunning the original check. Restore the clean reference and repeat the pilot.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- tests/ios/GooseUITests.xcodeproj/project.pbxproj tests/ios/GooseUITests.xcodeproj/xcshareddata/xcschemes/GooseUITests.xcscheme tests/ios/Driver/Phone.swift tests/ios/Cases/GooseTests.swift docs/refactor/platforms.md crates/mock-goose-server/examples/ios_sessions.rs crates/mock-goose-server/src/main.rs
git commit -m "exercise the installed iOS Goose conversation and swipe flow"
```

## Exit

Run the common checks and the installed pilot. The pilot must fail for a deliberately wrong request ID, survive moving the handler in a disposable copy and pass again on the untouched implementation. If iOS controls are inaccessible, record the exact control and manual alternative. Work on shared tests can continue, but do not mark the device proof complete.
