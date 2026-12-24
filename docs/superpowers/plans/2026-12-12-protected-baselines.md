# Test Migration and Protected Baselines Implementation Plan

Follow the [Simulator milestones](2026-12-12-goose-mobile-refactor.md#simulator-milestones) for every task in this plan. Routine steps use host checks. Each phase ends with one Goose and Code smoke check. Reserve full Simulator runs for baseline freeze and release.


> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish moving tests into dedicated files and protect a passing, measurable pre-refactor build.

**Architecture:** Use Cargo discovery to compare each mechanical migration. Keep a versioned manifest of protected scenarios, names and fixtures separate from their adapters. Collect reference samples on unchanged hardware.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, Cargo, syn, Python 3, XCTest metrics, GitHub Actions.

**Spec:** [Goose Mobile review findings](../../review-findings.md#when-refactoring-can-start) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose Mobile targets iOS and Android only. Prioritize Goose on iOS and keep Code independently usable. Desktop work belongs in Herdr.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Include doctests. Fail on zero matches, skips, changed expectations or unexplained retries. No protected scenario edits to make a move pass.
- Start with two sets of ten measured repetitions on one unchanged optimized build per core mock case. Keep raw durations and separate private server results.

## Review Focus

- **F1 · Task 1.** A quoted Rust test inside a source fixture must not count as an inline test.
- **F2 · Task 2.** A test can keep its name while accidentally reading the wrong source file.
- **F3 · Task 3.** A helper extracted as a new integration binary must be detected.
- **F4 · Task 5.** A faster empty replay that omits the answer is a correctness failure.
- **F5 · Task 8.** A shallow CI checkout must fetch the reviewed commit or fail visibly.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phase 3. Prepare the inventory after Phase 1 source checks. Move each file only after its Phase 2 changes land. Complete both Phase 2 plans before collecting results.

## File map

- `scripts/test-inventory.py` and `tools/test-layout/` verify names, discovery and separation. `docs/refactor/test-moves.tsv` is the explicit migration map.
- `tests/fixtures/performance/` and mock workload modules generate repeatable inputs. `scripts/performance-fixtures.py` manages isolated mock processes and resets.
- `tests/ios/Performance/` owns measurements. `scripts/measure-ios.py` binds results to the installed build. `scripts/compare-performance.py` compares sanitized samples. `docs/refactor/performance.md` records procedures and evidence.
- `docs/refactor/protected.json`, `scripts/check-baseline.py` and `.github/workflows/ci.yml` enforce a pinned comparison. Keep raw traces and signed apps outside Git.

### Migration queue

The reviewed 1,238 inline declarations span the following 55 production files. Recompute this queue after the harness changes. `src/{citations,inherit,selfscan,testkit,voice}.rs` are already test-only modules. Keep their own helper tests separate. Do not infer production status from the presence of `#[test]` alone.

- `crates/goose-acp-client/src/` — `client.rs`, `error.rs`, `lib.rs`, `probe.rs`, `tls.rs`
- `crates/goose-acp-client/src/client/` — `session.rs`
- `crates/goose-acp-client/src/goose/` — `extensions.rs`, `providers.rs`, `recipes.rs`, `scheduler.rs`, `skills.rs`
- `crates/goose-acp-client/src/types/` — `config.rs`, `mod.rs`, `session.rs`
- `crates/mock-goose-server/src/features/` — `core.rs`, `extensions.rs`, `recipes.rs`, `scheduler.rs`, `skills.rs`
- `crates/mock-goose-server/src/` — `rpc.rs`, `state.rs`
- `crates/opencode-client/src/` — `lib.rs`
- `src/` — `ask_journal.rs`, `attach.rs`, `code.rs`, `cron.rs`, `css.rs`, `diff.rs`, `extensions.rs`, `external.rs`, `icons.rs`, `markdown.rs`, `nav.rs`, `recipes.rs`, `scheduler.rs`, `skills.rs`, `state.rs`, `viewport.rs`
- `src/shell/desktop/` — `home.rs`, `inspector.rs`, `mod.rs`, `sidebar.rs`
- `src/shell/` — `mod.rs`
- `src/views/` — `attach.rs`, `chat.rs`, `chrome.rs`, `code.rs`, `extensions.rs`, `mod.rs`, `recipes.rs`, `scheduler.rs`, `session_settings.rs`, `sessions.rs`, `settings.rs`, `skills.rs`

A regular `dir/name.rs` maps to `dir/name/tests.rs`. For `mod.rs`, `lib.rs` and `main.rs` use `tests.rs` beside the file. For state.rs use `src/state/tests/mod.rs` from the outset because `src/state/tests/refusal.rs` is already a child. A module named `pressing` maps to `pressing.rs`. For suites exceeding 1,000 effective lines use `tests/mod.rs` plus scenario files. Examples are `src/views/code/tests/{creation,review,permissions}.rs` and `src/state/tests/{connection,replay,permission}.rs`. Give each test module one declaration. Keep the existing standalone deadline, date and frame tests as siblings of the extracted modules. In the loop below, `SOURCE` and `CHILD` are the current pair in this queue. Use one reviewed commit per child. Keep `src/views/chat.rs`, `src/views/code.rs` and `src/views/sessions.rs` in the ledger until both `tests` and `pressing` have been extracted. Preserve sibling visibility and rerun the checker after each child.

### Applying the freeze

Use [the phase sequence](2026-12-12-goose-mobile-refactor.md). Do not set BASE to the original pre-fix app. Keep the original inventory as reference, a passing post-fix measurement commit for comparison and a later enforcement commit pointing to it. A moving branch name cannot serve as BASE.

## Tasks

### Task 1: Enforce test separation by syntax

**Coverage** · TEST-04

**Files:**
- Create: `tools/test-layout/Cargo.toml`, `tools/test-layout/Cargo.lock`, `tools/test-layout/src/main.rs`, `tools/test-layout/tests/layout.rs`, `docs/refactor/mixed-files.txt`
- Modify: `.github/workflows/ci.yml`
- Test: `tools/test-layout/tests/layout.rs`

**Interfaces:**
- Consumes: Production module graph above, external declarations, `syn` 2 with full and visit features and per-file `#[cfg(test)]` context.
- Produces: Independent locked tool manifest with its own `[workspace]` to keep the app at five packages. `test-layout --root . --allow-file docs/refactor/mixed-files.txt` exits 1 on new inline cases or stale allowed paths, 0 on an exact match.

- [x] **Step 1: Write `distinguishes_inline_tests_from_source_strings`**

First create the isolated tool manifest with a package named `test-layout`, edition 2021 and its own `[workspace]`. Add a minimal entry point in `tools/test-layout/src/main.rs` and the stated syn dependency. Run `cargo generate-lockfile --manifest-path tools/test-layout/Cargo.toml`. Use one synthetic crate containing plain and async test functions, an inline test module, a raw string looking like Rust, a declared external test module and a production child. Collect reported relative paths.

```rust
assert_eq!(violations, ["src/async_case.rs", "src/inline.rs", "src/plain.rs"]);
assert!(external_test_violations.is_empty());
```

- [x] **Step 2: Check the starting behavior**

Run `cargo test --locked --manifest-path tools/test-layout/Cargo.toml`

Expected — With the isolated tool manifest and lock generated, a text-only matcher reports the decoy or misses async tests.

- [x] **Step 3: Implement the syntax walk**

Walk the actual module graph, including cfg and path attributes. Distinguish files that ship from test-only child files. Keep examples containing executable tests in dedicated files and include them in public docs where required. Generate the sorted remaining-file ledger.

- [x] **Step 4: Require the check**

Run the verification command in CI alongside the regular tests. Remove an entry only when the final inline child leaves its source file. Finish with an empty ledger. Keep new script and Swift tests in separate files during review.

- [x] **Step 5: Verify the result**

Run

```bash
cargo test --locked --manifest-path tools/test-layout/Cargo.toml
cargo run --locked --manifest-path tools/test-layout/Cargo.toml -- --root . --allow-file docs/refactor/mixed-files.txt
```

Expected — Fixture tests pass and only declared existing mixed files are accepted. Test adding a new mixed file in a temporary tree.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- tools/test-layout/Cargo.toml tools/test-layout/Cargo.lock tools/test-layout/src/main.rs tools/test-layout/tests/layout.rs docs/refactor/mixed-files.txt .github/workflows/ci.yml
git commit -m "check test placement from Rust module context"
```

### Task 2: Migrate one private module per commit

First iteration complete at `43397cb`. All 20 parser identities and the entire 1,712-case inventory matched. Layout rejected the stale entry and passed after removal. Completed the queue through `88960fb`. All 55 paths left the allowance list. See the [results](../../refactor/results.md#checks) for per-batch evidence. Keep the freeze open.

**Coverage** · TEST-03

**Files:**
- Create: `src/diff/tests.rs`
- Modify: `src/diff.rs`, `docs/refactor/mixed-files.txt`, `docs/refactor/test-moves.tsv`
- Test: `src/diff/tests.rs`

**Interfaces:**
- Consumes: `python3 scripts/test-inventory.py`, the queue above, production-source coverage fixtures and the existing private modules.
- Produces: First pair `src/diff.rs` → `src/diff/tests.rs`. Repeat per child. Use tab-separated `old_package, old_kind, old_target, old_name, new_package, new_kind, new_target, new_name, reason` in `docs/refactor/test-moves.tsv`. Use a blank side for explicit additions or retirements in the historical log. Never apply those rows to justify a mechanical move. Keep identity-preserving extractions out of the rename map. Record each batch in order with its own change reference in the reason field.

- [x] **Step 1: Run `diff_module_keeps_its_twenty_cases`**

For each pair export SOURCE and CHILD (first `SOURCE=src/diff.rs` and `CHILD=src/diff/tests.rs`), then save the current inventory before moving. Run the following checks for the first pair.

```bash
python3 scripts/test-inventory.py > "$RUN_DIR/before.tsv"
cargo test --locked -p goose-mobile --bin goose-mobile diff::tests::
```

- [x] **Step 2: Check the starting behavior**

Run `cargo test --locked -p goose-mobile --bin goose-mobile diff::tests::`

Expected — All 20 parser tests pass before touching the first file. Run the originating package tests for later pairs.

- [x] **Step 3: Extract one child**

Keep `#[cfg(test)] mod tests;`, attributes, module names, `use super::*`, assertion text and fixture bytes. Move shared helpers first. Preserve sibling access. Rebase `include_str!`, `include_bytes!` and `#[path]` against the real source. Recheck the scanner’s sorted inputs. Ensure the standalone `src/state/tests/refusal.rs` child continues to resolve when the parent becomes tests/mod.rs. Keep the ACP doctest discoverable by including its example from `crates/goose-acp-client/tests/fixtures/client_example.md` if moved.

- [x] **Step 4: Update the migration ledger**

Rerun the syntax checker. Keep the source listed while any inline tests remain. Remove only a fully migrated path. Verify the first sibling extraction passes with its entry present and a stale entry fails after the last. A pure extraction must preserve all four discovery columns. Reserve intentional renames and large-suite mappings for Task 3.

- [x] **Step 5: Verify the result**

Run

```bash
python3 scripts/test-inventory.py | diff -u "$RUN_DIR/before.tsv" -
cargo test --locked --workspace
cargo run --locked --manifest-path tools/test-layout/Cargo.toml -- --root . --allow-file docs/refactor/mixed-files.txt
```

Expected — No changed test names or target counts on a pure move. A temporary change to a scanned production heading still fails. Run the remaining-file check from Task 1 after each move. Keep the first 20 diff names identical.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- "$SOURCE" "$CHILD" docs/refactor/mixed-files.txt docs/refactor/test-moves.tsv
git commit -m "move one private test module without changing coverage"
```

### Task 3: Split oversized suites and settle names

**Coverage** · NAME-23 · CX-09 · TEST-03

**Files:**
- Create: `scripts/check-test-moves.py`, `scripts/tests/test_check_test_moves.py`, `crates/goose-acp-client/tests/integration/transport.rs`, `crates/goose-acp-client/tests/integration/prompts.rs`, `crates/goose-acp-client/tests/integration/permissions.rs`
- Modify: `crates/opencode-client/tests/routes.rs` and `crates/opencode-client/tests/routes/` children if required, `crates/goose-acp-client/tests/integration.rs`, `docs/refactor/test-moves.tsv`, `src/code/tests`, `src/shell/desktop/home/tests`, `crates/opencode-client/src/tests`
- Test: `scripts/tests/test_check_test_moves.py`, `crates/opencode-client/tests/routes.rs`, `crates/goose-acp-client/tests/integration.rs`

**Interfaces:**
- Consumes: `handle_ws(sock: TcpStream, behavior: PromptBehavior, renames: Arc<AtomicUsize>)`, the current Cargo inventory and module mapping.
- Produces: One integration target with private child modules. A validated one-to-one name mapping for every split or approved rename, with behavior case IDs in the reason.
- Produces: `check_moves(before: list[tuple], after: list[tuple], mapping: list[tuple]) -> None` in check-test-moves.py. CLI arguments are two four-column inventory paths and the current batch’s nine-column translations. Reject stale, ambiguous, many-to-one, added and retired mappings. Compare translated rows as multisets, including kind and target.

Inventory preparation at `d1ef8c8` and `a515c5d` passed all 13 Python checks. The count-only control missed a replaced case. The inventory producer also missed an empty integration helper until the new check. Capture fresh inventories and exercise the integration target for each actual split. The [move ledger](../../refactor/test-moves.tsv) records the subsequent splits through `2fb82b9` and the 27 verified renames in `7c68cd2`. All 1,713 cases still run. For Task 8 exclude only the artificial DEAD-01 case `goose-mobile / bin / goose-mobile / views::code::tests::new_session::the_new_screen_opens_with_the_task_the_home_screen_carried` from the protected set. Keep running it until the cleanup task. The freeze is still pending.

- [x] **Step 1: Write `test_equal_counts_can_hide_missing_cases`**

Supply an importable checker that initially compares counts. Create two cases with equal short names in distinct targets. Test one intentional move and a dropped case replaced by a duplicate, plus an accidental extra helper binary. Check approved target renames explicitly.

```python
a = ("p", "test", "routes", "a::same")
b = ("p", "test", "other", "a::same")
c = ("p", "test", "routes", "child::same")
self.assertIsNone(check_moves([a, b], [b, c], [(*a, *c, "split")]))
for rows in ([a, a], [b], [a, b, c], [a, c]):
    with self.assertRaises(ValueError):
        check_moves([a, b], rows, [])
```

- [x] **Step 2: Verify the control and capture the source inventory**

Run `python3 -m unittest discover -s scripts/tests -p test_check_test_moves.py`. Expected — A count-only check misses the same-count replacement. Implement the comparison with `collections.Counter` over full rows. Rerun to green. Before each split save `python3 scripts/test-inventory.py > "$RUN_DIR/before.tsv"` and write only the current translations to `"$RUN_DIR/moves.tsv"`. Verify `cargo test --locked -p goose-acp-client --test integration` passes as one target.

- [x] **Step 3: Split scenario modules**

Keep handshake and independent frame validation in transport, prompt and cancellation scripts in prompts, request and response cases in permissions. Use explicit `mod` wiring. Keep true common helpers in `tests/common/mod.rs`. Check payloads and frame order after splitting.

- [x] **Step 4: Complete pre-freeze renames**

Review the 26 `says_so` names individually. For example use `missing_session_marks_diff_loaded_and_empty` where that is the actual assertion. Record approved target changes as well as names. Retain `the_client_can_read_what_the_mock_writes` if no target rename is approved. Also create `src/code/tests/mod.rs`, `src/shell/desktop/home/tests/mod.rs` and `crates/opencode-client/src/tests/mod.rs` for oversized private suites. Keep source file coverage tests separate. Explicitly exclude the artificial DEAD-01 unit case from the protected set.

Recount every proposed protected Rust file, including new suites and fixture support, using the [pinned effective-line definition](../../review-findings.md#adopting-full-lint) before locking names. The OpenCode route suite started at 947 effective lines. If it exceeds 1,000, retain routes.rs as the single integration target and split into `crates/opencode-client/tests/routes/{history,events,permissions,prompts}.rs` by behavior. Repeat per oversized file until all are within the limit. Recheck new workload tests at Task 7.

- [x] **Step 5: Verify the result**

Run after each approved split.

```bash
python3 scripts/test-inventory.py > "$RUN_DIR/after.tsv"
python3 scripts/check-test-moves.py "$RUN_DIR/before.tsv" "$RUN_DIR/after.tsv" "$RUN_DIR/moves.tsv"
python3 -m unittest discover -s scripts/tests -p test_check_test_moves.py
cargo test --locked --workspace
```

On a clean comparison append the batch translations to the historical log once. Retain the observed passing results per target. A name mismatch blocks the commit.

Expected — The comparison and workspace pass, no unexplained additions or losses, no mixed production files. No protected client split remains for the lint phase.

- [x] **Step 6: Commit the reviewed change**

For an OpenCode split stage `git add -- crates/opencode-client/tests/routes.rs crates/opencode-client/tests/routes docs/refactor/test-moves.tsv` in that batch. Use only paths changed by the current split.

```bash
git add -- scripts/check-test-moves.py scripts/tests/test_check_test_moves.py crates/goose-acp-client/tests/integration/transport.rs crates/goose-acp-client/tests/integration/prompts.rs crates/goose-acp-client/tests/integration/permissions.rs crates/goose-acp-client/tests/integration.rs docs/refactor/test-moves.tsv src/code/tests src/shell/desktop/home/tests crates/opencode-client/src/tests
git commit -m "split ACP integration cases before freezing test identities"
```

### Task 4: Provide repeatable mock workloads

**Coverage** · PERF-02 · PERF-03 · PERF-05 · PERF-06

**Files:**
- Create: `tests/fixtures/performance/v1.json`, `scripts/performance-fixtures.py`, `scripts/tests/test_performance_fixtures.py`, `crates/mock-goose-server/src/workload.rs`, `crates/mock-opencode-server/src/workload.rs`
- Modify: `crates/mock-goose-server/src/main.rs`, `crates/mock-goose-server/src/state.rs`, `crates/mock-goose-server/src/turn.rs`, `crates/mock-opencode-server/src/main.rs`, `crates/mock-opencode-server/src/state.rs`
- Test: `crates/mock-goose-server/tests/workload.rs`, `crates/mock-opencode-server/tests/workload.rs`, `scripts/tests/test_performance_fixtures.py`

**Interfaces:**
- Consumes: Default mocks, supported session/load replay and Code diff routes, and the [measurement controls](../../review-findings.md#deciding-whether-performance-regressed).
- Produces: `python3 scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json` binds a local controller on 4385 and manages only its own children on 3285 and 4399. Use the scenario names `seeded`, `history-50`, `history-200`, `history-600`, `even`, `burst`, `slow`, `answer-delay`, `load-delay`, `recovery` and `code-diff`. `POST /reset` takes `{version, scenario, invocation}`, starts fresh children and returns the same fields plus fixture digest, counts and readiness. `POST /transport` selects `close`, `silent` or `restore` for that invocation only. Restrict control to isolated, synthetic runs through loopback or an authenticated private route. Never expose controls in production services.
- Produces: The controller defaults to binaries in `target/debug` and accepts `--bin-dir target/release` for optimized runs. Both mock binaries accept opt-in `MOCK_WORKLOAD` pointing to a validated per-run JSON file. `workload::read(path: &std::path::Path) -> Result<serde_json::Value, String>` rejects unknown versions and cases before binding. With the variable unset preserve all existing fixtures and CLI behavior.

- [x] **Step 1: Write `workload_matches_manifest_after_reset` in each integration target**

Define v1 data in the manifest. Include the untouched seeded pilot, 50, 200 and 600 visible items cycling user Markdown, a completed tool card and a fenced answer, plus a Code patch with 100 named files of 20 changed lines each. Specify exact ordered payloads or a deterministic generator with expected SHA-256 digests. Hash ordered content bytes independently of cadence. Count tool updates folded into one card once. Pin two 40-chunk schedules over the same answer, one chunk every 40 ms or groups of ten every 400 ms. Keep the original slow prompt at 40 × 400 ms.

```rust
assert_eq!(observed_item_counts, [50, 200, 600]);
assert_eq!(even_answer_bytes, burst_answer_bytes);
assert_eq!((even_chunks, burst_chunks), (40, 40));
```

In the Code target assert `assert_eq!((files, changed_lines), (100, 2_000));`. Read real protocol traffic. Independently compare byte lengths, hashes, order and arrival patterns with the manifest.

- [x] **Step 2: Confirm the default mocks cannot supply the new cases**

Run `cargo test --locked -p mock-goose-server --test workload` and `cargo test --locked -p mock-opencode-server --test workload` separately against the current binaries. Expected — The synthetic counts differ. Missing processes or connection errors are setup failures.

- [x] **Step 3: Implement the workload switches**

Declare the workload modules, seed both stores from validated data and apply the delivery schedule in turn.rs. Add separate variants `answer-delay` and `load-delay`. Delay only the first answer by 500 ms or only the successful session/load reply by 500 ms after emitting replay notifications in main.rs. Never delay both. Maintain the normal ready, untouched and slow variants.

- [x] **Step 4: Write `test_reset_isolates_each_invocation`**

Exercise the controller on loopback with two invocations of the same scenario after a send. Include a bad version, stale control ID and a busy port. An unrelated listener must survive.

```python
self.assertEqual(first["digest"], second["digest"])
self.assertNotEqual(first["invocation"], second["invocation"])
self.assertEqual(restored_prompt_count, 0)
self.assertTrue(bad_version_rejected and stale_control_rejected and unrelated_listener_alive)
```

Run `python3 -m unittest discover -s scripts/tests -p test_performance_fixtures.py` before implementing reset. Expected — Reusing the mutated fixture fails.

- [x] **Step 5: Implement reset and transport controls**

In the controller implement `reset(version: int, scenario: str, invocation: str) -> dict`. Terminate only owned mocks, validate hashes and spawn the selected profiles from prebuilt binaries. Report ready after probing both listeners. Implement transport control with a per-invocation local proxy on 4386 forwarding to 3285. Close the stream for explicit loss, hold the socket open without forwarding in either direction for silent loss, and restore forwarding to the same server for reconnect. Use this route throughout recovery cases. Keep control independent from the stalled connection.

- [x] **Step 6: Verify the result**

```bash
cargo build --locked -p mock-goose-server -p mock-opencode-server
cargo test --locked -p mock-goose-server --test workload
cargo test --locked -p mock-opencode-server --test workload
python3 -m unittest discover -s scripts/tests -p test_performance_fixtures.py
```

Expected — Repeatable resets, correct decoded counts and byte digests, separate delay signals, distinct transport outcomes, and unchanged default mocks. Reset state before rerunning the [no-prompt compatibility check](2026-12-12-code-and-mobile.md#task-10-compare-the-mock-with-pinned-local-goose).

- [x] **Step 7: Commit the verified producer**

```bash
git add -- tests/fixtures/performance/v1.json scripts/performance-fixtures.py scripts/tests/test_performance_fixtures.py crates/mock-goose-server/src/{workload,main,state,turn}.rs crates/mock-opencode-server/src/{workload,main,state}.rs crates/{mock-goose-server,mock-opencode-server}/tests/workload.rs
git commit -m "provide resettable Goose and Code measurement fixtures"
```

Verified in `16f9dbd` with the [loopback controller procedure](../../refactor/performance.md). The case count is now 1,722. No signed baseline was collected.

### Task 5: Calibrate launch, replay and streaming on iOS

**Coverage** · PERF-01 · PERF-02 · PERF-03

**Simulator replay confirmed.** [Trial 13](../../refactor/mac-verification-results.md#phase-3-1b5bdd1-13) matches `1b5bdd1791ddbda49999bad986cb2a0ffb86f97c`. Both native replay attempts and extraction passed. The video shows the delayed answer while the composer is loading. It cannot distinguish the order of events within one frame. Keep the launch, stream and signed-device checks separate.

**Files:**
- Create: `tests/ios/Driver/Workloads.swift`, `tests/ios/Performance/CoreMeasurements.swift`, `tests/ios/GooseUITests.xcodeproj/xcshareddata/xcschemes/GoosePerformance.xcscheme`, `docs/refactor/performance.md`
- Modify: `tests/ios/GooseUITests.xcodeproj/project.pbxproj`, `tests/ios/Driver/Phone.swift`
- Test: `tests/ios/Performance/CoreMeasurements.swift`

**Interfaces:**
- Consumes: Harness `Phone`, Task 4 controller with the seeded pilot, and the manual pilot from the performance spec. Start the controller from the workspace root with the Task 4 command. Use loopback in Simulator and private authenticated routes from the phone.
- Produces: Dedicated `GoosePerformance` shared scheme. `CoreMeasurements.testLaunchAndConnect()`, `testReplayAndWarmOpen()` and `testStreamAndStop()`. Retain .xcresult and sanitized samples.
- Produces: In Workloads.swift, `func reset(_ scenario: String, invocation: UUID) async throws` validates the fresh invocation, version, counts and SHA-256 from Task 4. Configure private endpoints only in the local test runner. Record scenario and digest in result attachments.

- [x] **Step 1: Write `testReplayAndWarmOpen`**

[Trial 07](../../refactor/mac-verification-results.md#phase-2b-639d2d4-07) passed scheme enumeration, the seeded replay, missing-answer negative control and clean restoration. The accessibility observations tied. Trial 13 supplied the missing video evidence.

Restore the starting state manually first. Create the shared scheme, register CoreMeasurements.swift and the driver in the existing target, and select only performance cases in GoosePerformance. Exclude them from GooseUITests. Implement reset before the first run. Use a disposable fixture missing the final answer as the negative control. Verify the seeded question, completed shell: ls and final answer in order. Observe first readable text, complete answer and enabled Send as independent intervals. Count each semantic event.

```swift
XCTAssertEqual(eventOrder, ["question", "completed-tool", "answer"])
XCTAssertEqual(answerCopies, 1)
XCTAssertTrue(send.isEnabled)
XCTAssertTrue(answerLabel.contains("Your project contains"))
```

- [ ] **Step 2: Check the starting behavior**

[Trial 10](../../refactor/mac-verification-results.md#phase-3-0444d31-10) covered visible burst and slow completion. [Trial 11](../../refactor/mac-verification-results.md#phase-3-68145fd-11) checked retained launch parsing. [Trial 13](../../refactor/mac-verification-results.md#phase-3-1b5bdd1-13) resolved the replay hold. These reports predate the mobile-only build.

At the pre-freeze milestone run each required method separately on a fresh unseeded install with its own output directory. Start with `METHOD=testReplayAndWarmOpen`. For Step 3 repeat with `METHOD=testLaunchAndConnect` and for Step 4 add `METHOD=testStreamAndStop` after registration. Follow the [Simulator procedure](../../refactor/performance.md#replay-calibration-on-the-simulator).

```sh
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  "-only-testing:GooseUITests/CoreMeasurements/${METHOD:?}" -resultBundlePath "${RUN_DIR:?}/$METHOD.xcresult"
```

Expected — A missing final answer must fail even when a first frame arrives. Validate accessibility timestamps against the visible phone.

- [ ] **Step 3: Instrument the launch and replay intervals**

Separate terminated launch with `XCTApplicationLaunchMetric`, usable Settings, Save & Connect to populated list, real replay, retained reopen and resume. Time first content, answer and readiness separately. Use monotonic event times and `XCTClockMetric`. For each measured iteration and discarded warm-up, reset both mocks, restore a clean app state and establish the named cache state outside timing. Use a fresh invocation UUID. Keep deliberate warm reopens within one invocation. Exclude setup, typing and final assertions from timing. Use explicit start and stop boundaries for custom intervals.

- [ ] **Step 4: Validate timing attribution**

Measure `notool` tap to local echo, first assistant text and completion. On `slow notool` type a draft, scroll back, jump, stop and record hitches and control recovery. Run Task 4’s answer-delay and load-delay separately against the normal case. Verify the first shifts first answer by about 500 ms without shifting local echo. Confirm replay text precedes the delayed load acknowledgement. Record the observed readiness shift separately. Correlate dispatch, receive, state update and observed display using monotonic intervals within each process. Calibrate against actual phone rendering and count hitches only if scrolling emits data.

- [ ] **Step 5: Verify the result**

Repeat Step 2. Three cases pass. Exclude typing indicators, thinking text and debug logs from the visible-answer endpoint. Save the observed delay and unchanged local echo evidence.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- tests/ios/Driver/Workloads.swift tests/ios/Performance/CoreMeasurements.swift tests/ios/GooseUITests.xcodeproj/xcshareddata/xcschemes/GoosePerformance.xcscheme docs/refactor/performance.md tests/ios/GooseUITests.xcodeproj/project.pbxproj tests/ios/Driver/Phone.swift
git commit -m "calibrate installed Goose performance journeys"
```

### Task 6: Implement workload measurements and comparison

The independent synthetic controls passed at `73cc2a8` and `0a3501d`. The first unfiltered median incorrectly returned 55.5 ms instead of 110 ms. The initial collector accepted stale evidence. See the [capture and comparison checks](../../refactor/performance.md). Continue independent implementation and synthetic checks during Task 5. Use the completed calibration for sign-off. The injected runner does not install an app on a device, parse native attachments or produce reference samples.

**Coverage** · PERF-04 · PERF-05 · PERF-06

**Files:**
- Create: `tests/ios/Performance/WorkloadTests.swift`, `scripts/measure-ios.py`, `scripts/tests/test_measure_ios.py`, `tests/fixtures/performance/photo.png`, `scripts/compare-performance.py`, `scripts/tests/test_compare_performance.py`
- Modify: `tests/fixtures/performance/v1.json`, `tests/ios/GooseUITests.xcodeproj/xcshareddata/xcschemes/GoosePerformance.xcscheme`, `docs/refactor/performance.md`, `tests/ios/GooseUITests.xcodeproj/project.pbxproj`
- Test: `scripts/tests/test_measure_ios.py`, `scripts/tests/test_compare_performance.py`, `tests/ios/Performance/WorkloadTests.swift`

**Interfaces:**
- Consumes: Task 4 fixtures and Task 5 timings. Each JSONL interval records run and invocation UUID, set, iteration, warm-up, case, scenario, source SHA, installed app hash and build configuration, scheme, symbols reference, device model and pseudonymous device key, OS, Xcode, Rust, mock revision, fixture digest and size, cadence, route, cache state, power, thermal state, observation method, metric, unit, value, pass, failure and trace reference. Keep device identifiers and private routes out of published data.
- Produces: `compare(reference: list[dict], candidate: list[dict]) -> dict` in compare-performance.py. CLI `python3 scripts/compare-performance.py "$REFERENCE" "$CANDIDATE"` accepts paths to sanitized JSONL. For a compatible metric emit `reference_median`, `candidate_median`, `absolute_change` (candidate minus reference), `percent_change`, `failures` and `status`. Use `incomparable` for different units, fixture, device, OS, route or measurement conditions. `WorkloadTests.testAttachments()`, `testRecovery()`, `testCode()`.
- Produces: In `scripts/measure-ios.py`, `collect(revision: str, app: Path, device: str, out: Path) -> Path`. CLI `--revision SHA --app APP --device UDID --out DIR` creates a fresh directory with `samples.jsonl`, `functional.xcresult`, `performance-1.xcresult`, `performance-2.xcresult` and sidecar metadata per bundle. Exit nonzero on incorrect identity, incomplete execution or functional failure. Retain failed rows for diagnosis.

- [x] **Step 1: Write `test_failure_is_never_a_fast_sample`**

Compare 100 and 120 ms against a 1 ms wrong-chat failure and valid 110 ms. Change the fixture hash on a separate copy. Require failures outside the median.

```python
self.assertEqual(report["reference_median"], 110)
self.assertEqual(report["candidate_median"], 110)
self.assertEqual(report["failures"], 1)
self.assertEqual(other["status"], "incomparable")
for invalid in (empty, missing_interval, all_failed, duplicate_invocation, reused_run):
    with self.assertRaises(ValueError):
        compare(reference, invalid)
for changed in (build_mode, cache, cadence, method, thermal, route, os_change):
    self.assertEqual(compare(reference, changed)["status"], "incomparable")
```

- [x] **Step 2: Write `test_capture_rejects_stale_results`**

Use temporary Git repositories, a fake installer and synthetic Xcode summaries. Reject a dirty checkout, mismatched build record, previous run’s bundle, wrong scheme, partial iteration set and unexpected device. Start with a collector that accepts pre-existing artifacts.

```python
for trial in (dirty, wrong_build, old_bundle, wrong_scheme, partial_set, wrong_device):
    with self.assertRaises(ValueError):
        trial.collect()
```

- [x] **Step 3: Check the starting behavior**

Run `python3 -m unittest discover -s scripts/tests -p test_compare_performance.py`

Run `python3 -m unittest discover -s scripts/tests -p test_measure_ios.py` too. Expect the stale bundle control to fail before validation.

Expected — An unfiltered median includes the failed result or mixes incompatible fixtures.

- [ ] **Step 4: Version the input set**

The [picker inputs](../../refactor/performance.md#picker-inputs) landed in `45043ed`. Run `python3 -B -m unittest discover -s scripts/tests -p 'test_performance_*.py'` for the versioned inputs, changed-digest controls and reset behavior. At `df4908d`, the mock controller, collector and comparator validate [the same v1 inventories](../../refactor/performance.md#fixture-definitions). Keep this step open for measured resolutions, directions and native validation.

Use Task 4’s controller and manifest for the histories, stream cadences, transport states and Code. In the test driver reset the default seeded stores between standalone functional cases, preserving each intentional interruption or replay within its own case. Stop ordinary mock processes before starting the controller on the same ports. Add a fixed synthetic 4,096 × 3,072 image, dimension and byte digest and a near-limit tray set. Register every required case, scenario, interval and unit in v1.json. Define the six test IDs from Tasks 5 and 6 and include each under the performance scheme only. Keep control variants and phone-only metrics separate from the ordinary Simulator smoke run.

- [ ] **Step 5: Implement the remaining cases**

Device registration and [mock route selection](../../refactor/device.md#device-mock-routes) landed in `02bb7c9`. Both the standalone controls and [device SDK type-check](../../refactor/mac-verification-results.md#phase-3-02bb7c9-18) passed on the Mac. Native execution, physical observations and the signed runner remain open.

First demonstrate a missing thumbnail, stale recovery and wrong Code file each fail in independent test fixtures. Track selection return to thumbnail and peak and settled memory over ten add/remove cycles. Compare resume, silent loss and close through detection and usable recovery. Measure equal idle and stream windows at fixed brightness on phone. Record reconnects, wakeups and duplicate actions. Separate cached, fresh and ready Code history, active stream and large diff.

- [ ] **Step 6: Implement clean-build collection**

The [device build preflight](../../refactor/performance.md#capture-validation-before-native-calibration) at `b751894` runs before installation and independently with `--check-app`. Synthetic signing controls passed. The [separate physical observations](../../refactor/performance.md#joining-device-observations) passed synthetic collection, replay and export at `0d85a99`. Retain this open step for real Mac verification, installation and collection.

Validate the clean Git SHA against the build record from Task 7. Verify the signed app’s binary hash and bundle ID. Install that exact .app with `xcrun devicectl device install app --device "$PHONE_UDID" "$APP_BUNDLE"`. Record successful install, device, build identity and start time locally. Disable debugger, sanitizers, coverage and hot reload. Prevent Xcode from rebuilding or replacing the app. Use an independent runner and confirm the installed identity before each scheme. Record the digest and successful install of the app, independently of the runner build number. For Simulator-only checks capture the test start and the executable digest at `xcrun simctl get_app_container "$UDID" com.goosemobile.app app` in a local run record, and pair it with the result bundle and source revision at completion.

Run the following command once with `SCHEME=GooseUITests` and once per set with `SCHEME=GoosePerformance`. Set BUNDLE to the matching new output path. Reset mocks and app between functional cases and performance invocations. Schedule two sets of ten measured repetitions per core mock case, plus fresh warm-ups, preserving deliberate warm states only within each invocation. Use the manual signed companion procedure for energy or picker observations unavailable to XCTest. Flag unavailable observations individually.

```bash
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme "$SCHEME" -destination "platform=iOS,id=$PHONE_UDID" -parallel-testing-enabled NO -resultBundlePath "$BUNDLE"
xcrun xcresulttool get test-results tests --path "$BUNDLE"
```

Parse results and interval attachments with the pinned Xcode toolchain. Bind each sidecar to its bundle digest, start time, unique run ID, source SHA, installed binary hash, scheme, expected cases and destination. Reject existing outputs, missing intervals and repeated measurement IDs. Report timeouts and incorrect outcomes explicitly. Exclude warm-up and failed timings from latency summaries.

- [x] **Step 7: Summarize compatible samples**

All 39 comparator checks passed at `df4908d`, including complete synthetic inputs and a changed fixture rejection. Signed comparison still requires calibration.

Group by case, scenario, metric and unit. Match measurement conditions and build configuration while tracking the two source revisions and app hashes separately. Reject missing groups against the manifest, sample overlap across sets or inputs, empty and all-failed groups. `--control` permits identical inputs only for the self-check. Separate run IDs from iteration IDs. Preserve failures alongside valid observations. Report median, range, count, timeouts, failures, absolute and percentage changes, including undefined percent for zero reference. Compare against observed repeat variation. Classify each compatible metric as improved, regressed or within variation according to the direction and resolution recorded per metric. Unknown variation stays unclassified. No p95 or mandatory latency threshold from ten runs.

- [ ] **Step 8: Verify the result**

Run

```bash
python3 -m unittest discover -s scripts/tests -p test_compare_performance.py
python3 -m unittest discover -s scripts/tests -p test_measure_ios.py
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO
```

Expected — Both Python suites and Simulator-compatible journeys pass. Unsupported phone observations remain Unrun here. Collect the signed baseline only after the following commit.

- [ ] **Step 9: Commit the reviewed change**

```bash
git add -- scripts/measure-ios.py scripts/tests/test_measure_ios.py tests/fixtures/performance/photo.png tests/ios/GooseUITests.xcodeproj/xcshareddata/xcschemes/GoosePerformance.xcscheme tests/ios/Performance/WorkloadTests.swift tests/fixtures/performance/v1.json scripts/compare-performance.py scripts/tests/test_compare_performance.py docs/refactor/performance.md tests/ios/GooseUITests.xcodeproj/project.pbxproj
git commit -m "implement repeatable measurement and build identity checks"
```

### Task 6a: Remove the desktop app

**Coverage** · CX-06 · CX-10 · NAME-21

The owner moved desktop development to Herdr. Complete this scope change before Tasks 7 and 8. Preserve the old inventory and evidence by revision so the difference is reviewable.

- [x] Port the three Code notice checks to [mobile actions](../../../scripts/tests/mobile-actions.js) and verify blocked controls fail.
- [x] Add a [phone gallery check](../../../scripts/check-phone-gallery.js) for missing keys, mislabeled desktop markup and the two borrowed Goose fixtures.
- [x] Map all 18 mounted desktop cases, exercise six faults and restore the mobile draft, configuration, Stop and Code checks. See [the behavior map](../../refactor/mobile-behavior-coverage.md).
- [x] Move the shared selector and class-writer helpers and three scanner cases. Verify the exact [inventory comparison](../../refactor/desktop-removal.md#phase-3-inventory-comparison).
- [x] Check ARM64 Android compilation and decouple the Code-only connection from desktop navigation. Keep the empty feature until the phone build checks are complete.
- [x] Obtain and review the [requested phone captures](../../refactor/mac-verification-results.md#phase-3-bf3621f-17) at `bf3621f`. Verified both digests, all 49 existing keys, three additional states, the formatted reply and all four permission choices from `df9f3ac`.
- [x] **Inventory coverage before deletion.** Start with the [coverage inventory](../../refactor/desktop-removal.md). Record the clean SHA, discovered Rust names by target, browser cases and phone gallery keys. Classify each desktop test as window-only or covering a mobile contract. Port shared assertions first, including Goose draft recovery, first model selection, Stop ownership after a switch, exactly one initial Code prompt and failed creation recovery. Check `tests/behavior/goose.rs`, its desktop children, `tests/behavior/code/create.rs`, `tests/behavior/cross_feature/permissions/stop.rs` and `scripts/tests/desktop-code-toast.js`. Prove each replacement detects a broken phone action. List retired names and reasons separately from one-to-one test moves.
- [x] **Remove the executable desktop path.** Delete desktop window setup, `src/shell/desktop/`, desktop Home, sidebar, inspector, shortcuts, desktop navigation and target-specific branches in shared views. Remove desktop-only dependencies, bundle settings, commands and helpers. Keep host-side test and mock entry points usable without opening a window. Verify Dioxus 0.7.10 target detection on both phone builds before changing the empty Cargo feature. Document any required tooling stub and prove no host command launches the app.
- [x] **Remove desktop presentation and fixtures.** Delete `assets/desktop/`, `assets/platform/macos.css`, the desktop inheritance and wording checks in `src/inherit.rs` and `src/voice.rs`, and desktop-only snapshots. First migrate any shared scanner tests. Update `src/css.rs`, capture, audit, composer and browser scripts together. Preserve ordering of surviving sheets. Regenerate the gallery from complete phone logs and compare every phone key, computed style and interaction against the preceding revision in both themes. Require all 49 original phone keys and account for subsequent additions.
- [x] **Reconcile docs and automation.** Remove desktop run instructions, roadmap, screenshots, desktop-only jobs and selectors from CI, guides, site and scripts. Keep iOS tooling on macOS, Android checks, both mock servers, all five packages, coverage upload and the 95% workspace line floor. Preserve the pinned Goose server's platform option where needed for protocol compatibility.
- [x] Build and inspect the [ARM64 debug APK](../../refactor/mobile-targets.md#arm64-debug-apk). Confirm both native and Gradle minimums are API 24.
- [ ] **Verify the reduced tree.** Compare before and after inventories and resolve every unexplained deletion. Run the [common checks](2026-12-12-goose-mobile-refactor.md#common-checks), phone audits and Android compile and emulator checks. Include the iOS functional and performance cases in the [pre-freeze milestone](2026-12-12-goose-mobile-refactor.md#simulator-milestones). Exercise Goose and Code independently. Record unrun checks in the results log. Select a clean mobile-only SHA for signed measurement only after the required checks pass. Keep the previous evidence immutable.

### Task 7: Capture the signed reference from a clean commit

**Coverage** · PERF-01 · PERF-02 · PERF-03 · PERF-04 · PERF-05 · PERF-06

**Files:**
- Modify: `docs/refactor/performance.md`, `docs/refactor/results.md` in the later evidence commit only
- Test: `scripts/measure-ios.py`, `tests/fixtures/performance/v1.json`, `tests/ios/Performance/CoreMeasurements.swift`, `tests/ios/Performance/WorkloadTests.swift`

**Interfaces:**
- Consumes: A clean passing SHA including all test bodies, v1 fixture bytes and the collector from Task 6. Use a private authenticated route to the isolated mocks. On iPhone, loopback refers to the phone.
- Produces: `MEASURED_SHA` and `REFERENCE` pointing to immutable, sanitized JSONL outside Git. Preserve the full build record, symbols, raw bundles and traces locally. For later runs repeat Steps 2–4 on the selected clean revision with a new output directory. Never overwrite a previous set.

- [x] **Step 1: Prove stale evidence is rejected**

The [mobile-only recount and stale capture tests](../../refactor/results.md#current-status) passed at `df4908d`. Repeat for any change in scope before selecting a build.

Run `python3 -m unittest discover -s scripts/tests -p test_measure_ios.py`. Expected — All six rejection variants pass, including the reused bundle. Recount protected Rust files per Task 3. Finish any needed split, test and commit before choosing a revision.

- [ ] **Step 2: Select a passing build**

On the Mac run the functional common checks, repeat the workspace suite, isolate races and run the functional pilot. For the original freeze also perform the harmless move, wrong target, duplicate send and lost decision controls in disposable copies. Only the harmless move stays green. Require a clean, passing tree before recording the tested SHA.

```bash
test -z "$(git status --porcelain --untracked-files=all)" || exit 1
MEASURED_SHA=$(git rev-parse HEAD)
shasum -a 256 tests/fixtures/performance/v1.json
xcrun devicectl list devices
```

- [ ] **Step 3: Build and identify the signed app**

Set PHONE_UDID locally. Run `dx serve --ios --device --release` using the [signed setup](../../iphone-setup.md), then stop the development session. Retain the optimized signed .app as APP_BUNDLE outside the checkout. In `$APP_BUNDLE.build.json` next to the retained app record the build-time SHA, app identifier, executable SHA-256, signing mode, release configuration, toolchains, fixture digest and mock revision. Inspect `CFBundleExecutable` from Info.plist and hash that file. Verify HEAD and clean status again. Keep local signing details private. Launch the installed app independently.

- [ ] **Step 4: Collect fresh results**

Use a new RUN_DIR. Build `cargo build --locked --release -p mock-goose-server -p mock-opencode-server` and start the Task 4 controller with `--bin-dir target/release` in another terminal at the same revision. Verify the test runner can reach it. Supply the selected destination as OUT. Use `OUT="$RUN_DIR/reference"` on this first run.

```bash
python3 scripts/measure-ios.py --revision "$MEASURED_SHA" --app "$APP_BUNDLE" --device "$PHONE_UDID" --out "$OUT"
test -s "$OUT/samples.jsonl"
python3 scripts/compare-performance.py --control "$OUT/samples.jsonl" "$OUT/samples.jsonl"
```

Expected — Functional and both measurement bundles have independent fresh identities. All six cases have validated observations. Control deltas are zero for valid metrics. Record two sets of ten measured samples per core case, variation and correctness outcomes. Incomplete hardware evidence blocks the dependent comparison. Keep live runs separate.

- [ ] **Step 5: Seal the reference**

Set `REFERENCE="$OUT/samples.jsonl"` only for the original run. Record the full measured SHA, immutable reference identifier, SHA-256 of samples and sanitized summary, including failure counts. Confirm the source and test bytes still match. Keep the original values available for all later reruns. If code, fixtures or measurement tooling changed, rebuild and remeasure before sealing.

- [ ] **Step 6: Commit evidence separately**

```bash
git add -- docs/refactor/performance.md docs/refactor/results.md
git commit -m "record signed reference against the measured revision"
```

### Task 8: Freeze the reviewed artifacts and passing names

**Coverage** · TEST-01 · TEST-04 · CORE-01 · CROSS-01

**Files:**
- Create: `docs/refactor/protected.json`, `scripts/check-baseline.py`, `scripts/tests/test_check_baseline.py`
- Modify: `.github/workflows/ci.yml`, `docs/refactor/results.md`
- Test: `scripts/tests/test_check_baseline.py`

**Interfaces:**
- Consumes: Task 7’s measured SHA, passing names, immutable reference and three fresh signed bundles. The evidence-only commit points back to the measured source. Use the Task 2 inventory plus approved translations.
- Produces: `python3 scripts/check-baseline.py verify` reads `docs/refactor/protected.json` with `base`, `files`, Rust `cases` grouped by package and target, and `platforms` keyed by scheme. `verify(files: list[str], passed: list[str], expected: list[str]) -> None` raises ValueError for changed paths, empty expectations or mismatched passing names. The default Linux run executes locked Rust tests and checks protected bytes. On Mac use `verify --scheme NAME --xcresult PATH --revision SHA` for an individual scheme or `verify --signed-dir DIR --revision SHA` for a complete signed run. The latter requires all three bundles and matching sidecars.

- [x] Prepare a review candidate with `python3 -B scripts/check-baseline.py inventory --run-rust`. [The first run](../../refactor/results.md#current-status) covered 397 cases on 18 targets. Recreate this list at the measured revision before review.
- [x] **Step 1: Write `test_protected_case_cannot_disappear`**

Use a temporary repository with two commits and a shallow checkout. Change one fixture byte, remove a passing name, double it, skip it, or change only an adapter in separate runs. Pass the changed paths as `files`. Assert that any nonempty list raises ValueError. Use actual result parsers, including the zero-test path.

```python
for actual in ([], ["A"], ["A", "A", "B"]):
    with self.assertRaises(ValueError):
        verify([], actual, ["A", "B"])
self.assertIsNone(verify([], ["B", "A"], ["A", "B"]))
with self.assertRaises(ValueError):
    verify(["tests/behavior/goose.rs"], ["A"], ["A"])
with self.assertRaises(ValueError):
    verify([], [], [])
for invalid in (missing_scheme, skipped_case, duplicate_bundle, reused_run_id, stale_sha, wrong_device, wrong_app):
    with self.assertRaises(ValueError):
        invalid.check_signed_directory()
```

- [x] **Step 2: Check the starting behavior**

Run `python3 -m unittest discover -s scripts/tests -p test_check_baseline.py`

Expected — An absent BASE or a changed fixture must fail. A plain Cargo success with zero matches must also fail.

- [ ] **Step 3: Select and pin the passing commit**

Pin Task 7’s full measured SHA as BASE. Record the reviewed sample checksum in the same manifest. Resolve and rebuild that exact source in a clean checkout. Verify tracked test and fixture bytes, evidence hashes and recorded revision. Repeat the independent controls if the harness changed. A later evidence or enforcement commit cannot replace the measured SHA. For the first manifest review, compare explicitly with the reviewed Task 7 evidence. Thereafter verify the trusted branch copy in CI.

- [ ] **Step 4: Enumerate protected artifacts**

Include scenario modules under `tests/behavior/`, `tests/ios/Cases/` and `tests/ios/Performance/`, behavioral data under `tests/fixtures/` and each selected client scenario and fixture. Record original package, target and full names plus separate nonempty XCTest ID multisets for `GooseUITests` and `GoosePerformance`. Include the versioned workload data, both mock workload contract tests and `crates/mock-goose-server/examples/ios_sessions.rs` for the independent deletion assertions. Keep the controller, transport setup and raw results outside the fixed cases. Revalidate the manifest hashes and protocol digests on adapter changes. Exclude driver files, Xcode project, adapters and private unit tests. Keep driver changes separate and revalidate against the reference app with negative controls.

- [ ] **Step 5: Enforce the comparison**

Explicitly fetch the trusted SHA in CI or use full checkout history. Fail if unavailable. Load the manifest’s protected paths into the Bash array `files` and the trusted SHA into `BASE`. Compare `git diff --exit-code "$BASE" HEAD -- "${files[@]}"` and the index and working copy against BASE, detect untracked additions and missing paths. Compare actual passing test names as multisets by package and target. Reject zero, skips, retries and altered expectations. Keep the reviewed manifest protected from silent replacement by comparing with the trusted branch copy. Parse each bundle’s leaf test IDs and statuses with `xcrun xcresulttool get test-results tests --path "$BUNDLE"`. Compare each scheme against only its own expected IDs, including each performance set separately. Require both schemes for signed evidence and check bundle digest, run ID, revision, installed app and device consistently. Never combine two partial runs. Label a Simulator functional check separately. Exclude unrelated private unit cases from the frozen Rust comparison while retaining workspace and migration checks.

- [ ] **Step 6: Verify the result**

Run

```bash
python3 -m unittest discover -s scripts/tests -p test_check_baseline.py
cargo test --locked --workspace
cargo test --locked -p goose-mobile --bin goose-mobile behavior::
python3 scripts/check-baseline.py verify
```

On the Mac set `REFERENCE_DIR` to the directory containing the Task 7 samples and run `python3 scripts/check-baseline.py verify --signed-dir "$REFERENCE_DIR" --revision "$MEASURED_SHA"`. Test the Simulator bundle independently with `python3 scripts/check-baseline.py verify --scheme GooseUITests --xcresult "$RUN_DIR/Goose.xcresult" --revision "$(git rev-parse HEAD)"` against a fresh install from that checkout. For single-bundle verification require the recorded source and target from the current invocation. A passing Simulator run never substitutes for signed results.

Expected — Unchanged tests run and pass. All negative controls fail and adapter-only changes leave the protected diff empty. Confirm against a clean shallow checkout before touching production structure.

- [ ] **Step 7: Commit the reviewed change**

```bash
git add -- docs/refactor/protected.json scripts/check-baseline.py scripts/tests/test_check_baseline.py .github/workflows/ci.yml docs/refactor/results.md
git commit -m "enforce the reviewed behavioral baseline in CI"
```

## Exit

A fresh checkout fetches the exact protected commit and passes the nonempty fixed suite. A changed fixture, missing test or wrong chat fails. Block the cut until the clean measured baseline and separate enforcement commit are verified. The original inventory, move map, known defect fixes, phone sample sets and live gaps are traceable. No performance audit has begun.
