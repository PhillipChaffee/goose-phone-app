# Goose Mobile Refactor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Preserve a reproducible reference for the mobile refactor and give each subsequent change an observable acceptance check.

**Architecture:** This is the entry point and Phase 0 of ten numbered follow-on phases. Keep the findings as the evidence record and use the linked plans as the working checklists. Protect user actions, rendered outcomes and server traffic across the moves.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, Cargo, Git, Python 3, Dioxus CLI, Xcode.

**Spec:** [Goose Mobile review findings](../../review-findings.md#refactoring-sequence-and-full-lint) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose Mobile targets iOS and Android only. Prioritize Goose on iOS and keep Code independently usable. Desktop work belongs in Herdr.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Run from the workspace root containing `Cargo.lock`. Keep the five package names and locked build. Preserve `missing_docs`, rustdoc denial and 95% workspace line coverage.
- The goal is zero edits to the behavior tests during a pure refactor. Establish repeatable measurements before cutting and refactoring.
- Save the initial performance audit and subsequent optimization (hill climbing) until after that work is complete. Schedule the full test audit then too.

## Review Focus

- **F1 · Task 1.** A fresh checkout must include both review documents and the vocabulary.
- **F2 · Task 2.** Identical test names in different targets must survive inventory.
- **F3 · Task 2.** An omitted doctest or silently skipped binary must change the inventory.
- **F4 · Task 3.** A desktop window on the Mac cannot establish that the mobile drawer rendered.
- **F5 · Task 3.** A blocked Android build needs an explicit gap recorded against the same revision.

---

**Entry.** Start in `goose-phone-app`. Verify `git rev-parse --show-toplevel` and `git status --short --branch`. The phase order is proposed. Review it with the owner before implementation. Only verified steps are checked off.

## File map

- `AGENTS.md`, `CONTEXT.md`, `docs/review-findings.md`, `docs/review-format.md` and `docs/superpowers/plans/` carry the decisions and historical evidence.
- `scripts/test-inventory.py` records Cargo discovery. `scripts/tests/test_inventory.py` tests parsing. `docs/refactor/` holds sanitized manifests, environment notes, results and owner decisions.
- `scripts/test-inventory.py one` checks single-case execution. `docs/refactor/visual-reference.md` records the browser, fonts, gallery and composer evidence for later comparisons.
- `.github/workflows/ci.yml`, `rust-toolchain.toml`, `docs/iphone-setup.md` and `Dioxus.toml` define current build inputs. No runtime change in Phase 0.

## Mobile-only scope and restart point

On `refactor/mobile`, the [Phase 10 comparison](../../refactor/final-comparison.md) is published. The [signed request 31 report](../../refactor/mac-verification-results.md#phase-9-a154aaa-31) verifies the pre-release app candidate `a154aaa`. The [iOS 27.2 checks](../../refactor/platforms.md#ios-272-release-check) and [full release matrix](../../refactor/performance.md#release-simulator-comparison) passed on `c004dd9` and on the [corrected layout](../../refactor/mac-verification-results.md#phase-10-576ae0c-37) at `576ae0c`. Phases 4–8 passed their installed milestones. The [Phase 8 report](../../refactor/mac-verification-results.md#phase-8-c22fff1-30) covers the corrected shared controls on `c22fff1`. The [protected reference](../../refactor/protected.json) pins the clean mobile-only build measured in [request 24](../../refactor/mac-verification-results.md#phase-3-89b9fff-24). The signed report covers 37 functional trials, 15 ordinary performance scenarios and two delay controls. Use the [current results](../../refactor/results.md#current-status) for outstanding platform gaps and release evidence.

The desktop app was removed in `41e18b3`. Review [the coverage and replacement ledger](../../refactor/desktop-removal.md#mobile-only-change) and [remaining phone checks](../../refactor/mobile-targets.md) before selecting a Simulator reference. Historical desktop observations describe the original checkout only. This decision supersedes desktop preservation in the review findings and earlier plans.

Keep both mobile backends, all seven destinations, wire and storage compatibility, host Rust tests, loopback mocks, browser checks of mobile layouts, Xcode and the Mac verification worker. Future desktop features belong in Herdr. No Herdr changes are required here.

## How to execute

Read the plan for the next unblocked row and the linked spec before work. Follow the task index below. See the [execution record](../../refactor/results.md) for verified results and gaps. A repeated migration or cleanup task represents one review cycle per unit, so the total number of commits will be larger. Use this sequence for execution. All examples refer to the checkout root. Complete the registration and test step before attempting to reproduce a defect. The [five-stage overview](../../review-findings.md#refactoring-sequence-and-full-lint) and [organization order](../../review-findings.md#refactoring-order) explain intent. Their overlapping work is scheduled once here. The original code is `06415837a9694b4267baf38b2a5d5a2e557c3716`. Resolve historical source citations with `git show 0641583:src/state.rs` and equivalent paths. Keep active references current as files move.

| Phase | Work and task numbers | Depends on | Evidence to finish |
| --- | --- | --- | --- |
| 0 | [Preserve the reference · 1–4](#task-1-preserve-the-reviewed-revision-and-all-planning-files) | Start here | Original SHA, inventory, device observations and classified visual reference |
| 1 | [Test harness · 1–6](2026-12-12-test-harness.md#task-1-separate-local-validation-from-server-refusal) | 0 | One installed journey, a harmless move and a caught fault |
| 2A | [Goose correctness · 1–10](2026-12-12-goose-correctness.md#task-1-apply-the-same-certificate-checks-on-both-connection-paths) | 1 | Trust, ownership, sending, replay and approvals proven |
| 2B | [Code and phone behavior · 1–10](2026-12-12-code-and-mobile.md#task-1-validate-response-envelopes-before-replacing-history) | 1 and all of 2A, including Code test registration | Standalone Code, iOS matrix and separate private checks |
| 3 | [Protected baselines · 1–8 including 6a](2026-12-12-protected-baselines.md#task-1-enforce-test-separation-by-syntax) | 2A and 2B for the freeze | Desktop removed, test bodies separated, mobile cases and comparable samples pinned |
| 4 | [Cleanup · 1–6](2026-12-12-cleanup-and-full-lint.md#task-1-isolate-decisions-that-require-the-owner) | 3 | Confirmed removals verified, owner choices kept separate |
| 5 | [Advisory full-lint · 7](2026-12-12-cleanup-and-full-lint.md#task-7-trial-pinned-full-lint-on-the-reduced-tree) | 4 | Disposable trial and gate report |
| 6 | [Feature contexts · 1–2](2026-12-12-feature-boundaries.md#task-1-split-context-providers-without-widening-subscriptions) | 3–5 | Narrow subscriptions and clear connection ownership |
| 7 | [Functional splits · 3–9](2026-12-12-feature-boundaries.md#task-3-separate-goose-sessions-event-folding-and-permissions) | 6 | Goose, Code, clients and views split with protected checks unchanged |
| 8 | [Shared UI · 1–4](2026-12-12-shared-ui-and-ci.md#task-1-reuse-one-transcript-renderer) | 7 | Mobile interactions checked on both backends |
| 9 | [Consistency and CI · 6–8](2026-12-12-shared-ui-and-ci.md#task-6-finish-vocabulary-source-and-stylesheet-consistency) | 8 | Naming and replay verified locally. Both installed smoke tests and the iOS SDK check passed in request 31. Current CI stays required by owner decision. [Shared rules follow-up](../../refactor/lint.md#shared-ci-follow-up) |
| 10 | [Comparison and audits · 1–5](2026-12-12-post-refactor-audits.md#task-1-compare-the-same-cases-on-the-finished-build) | 9 | Unchanged rerun, test audit, performance audit and controlled optimization |

The table gives the default order. Complete Phase 2A Task 10 before starting 2B. Run private cases only after the trust checks pass. Begin Phase 3 inventory preparation after Phase 1 source checks. Move tests only after their Phase 2 tasks land. Finish both branches before capturing the baseline. Keep the Goose pilot first. Isolate any unproved server or account identity before working on persistence. Review proposed structural names and component boundaries with the plan. Scope and product changes stay with the owner. The proposed names and signatures describe the intended implementation once the plan is approved.

### Finding and test index

Each link opens the task that owns the indicated review findings or acceptance cases. A repeated ID has more than one verification point. Phase 10 also rechecks the full inventory.

| Phase | Task | Tracker IDs |
| --- | --- | --- |
| 0 | [1. Preserve the reviewed revision and all planning files](#task-1-preserve-the-reviewed-revision-and-all-planning-files) | Reference |
| 0 | [2. Capture and compare Cargo discovery](#task-2-capture-and-compare-cargo-discovery) | TEST-01 |
| 0 | [3. Prove the mobile build and record platform checks](#task-3-prove-the-mobile-build-and-record-platform-checks) | Platform |
| 0 | [4. Establish the visual reference](#task-4-establish-the-visual-reference) | Visual prerequisites |
| 1 | [1. Separate local validation from server refusal](2026-12-12-test-harness.md#task-1-separate-local-validation-from-server-refusal) | Flake |
| 1 | [2. Unify mock setup and explicit reply ordering](2026-12-12-test-harness.md#task-2-unify-mock-setup-and-explicit-reply-ordering) | ORG-04, CLEAN-09 |
| 1 | [3. Resolve live controls after every redraw](2026-12-12-test-harness.md#task-3-resolve-live-controls-after-every-redraw) | ORG-05, CX-07 |
| 1 | [4. Preserve source-check coverage through moves](2026-12-12-test-harness.md#task-4-preserve-source-check-coverage-through-moves) | TEST-02, ORG-06, ORG-07, CX-08, CLEAN-02 |
| 1 | [5. Prove the shared journey can catch a wrong destination](2026-12-12-test-harness.md#task-5-prove-the-shared-journey-can-catch-a-wrong-destination) | CORE-02, CROSS-06 |
| 1 | [6. Drive the installed iOS application](2026-12-12-test-harness.md#task-6-drive-the-installed-ios-application) | IOS-01, CORE-03 |
| 2A | [1. Apply the same certificate checks on both connection paths](2026-12-12-goose-correctness.md#task-1-apply-the-same-certificate-checks-on-both-connection-paths) | CORE-01, NAME-01, TYPE-01 |
| 2A | [2. Separate draft settings, active identity and stored ownership](2026-12-12-goose-correctness.md#task-2-separate-draft-settings-active-identity-and-stored-ownership) | STATE-01, STATE-02, STATE-08, CORE-08, CROSS-02 |
| 2A | [3. Guard asynchronous ownership and feature lists](2026-12-12-goose-correctness.md#task-3-guard-asynchronous-ownership-and-feature-lists) | STATE-03, STATE-06, ORG-03, TYPE-10, NAME-11, NAME-12 |
| 2A | [4. Bind creation and initial sends to explicit intent](2026-12-12-goose-correctness.md#task-4-bind-creation-and-initial-sends-to-explicit-intent) | ORG-02, TYPE-09, STATE-04, CROSS-04, NAME-10, GOOSE-02 |
| 2A | [5. Keep model replies and agent notifications distinct](2026-12-12-goose-correctness.md#task-5-keep-model-replies-and-agent-notifications-distinct) | CORE-07, STATE-05, ERR-09, CROSS-06 |
| 2A | [6. Separate partial replay, completion and uncertain delivery](2026-12-12-goose-correctness.md#task-6-separate-partial-replay-completion-and-uncertain-delivery) | TYPE-10, ERR-05, ERR-06, ERR-08, CORE-03, CORE-04, CROSS-01, CROSS-05 |
| 2A | [7. Keep permission routing and interruption records distinct](2026-12-12-goose-correctness.md#task-7-keep-permission-routing-and-interruption-records-distinct) | CORE-05, TYPE-03, TYPE-04, ERR-01, NAME-04, CROSS-03, CROSS-05 |
| 2A | [8. Pin Recipe, Skill and schedule behavior](2026-12-12-goose-correctness.md#task-8-pin-recipe-skill-and-schedule-behavior) | GOOSE-01, GOOSE-02, GOOSE-03, TYPE-08, NAME-05 |
| 2A | [9. Expose partial extension configuration safely](2026-12-12-goose-correctness.md#task-9-expose-partial-extension-configuration-safely) | GOOSE-04, ERR-11 |
| 2A | [10. Protect both attachment encodings](2026-12-12-goose-correctness.md#task-10-protect-both-attachment-encodings) | CORE-06, CROSS-04 |
| 2B | [1. Validate response envelopes before replacing history](2026-12-12-code-and-mobile.md#task-1-validate-response-envelopes-before-replacing-history) | ERR-07, TYPE-06 |
| 2B | [2. Protect workspace creation and deletion](2026-12-12-code-and-mobile.md#task-2-protect-workspace-creation-and-deletion) | CODE-01, STATE-10, ERR-10, TYPE-05, NAME-02, NAME-14, DEAD-01 |
| 2B | [3. Capture immutable turn destinations](2026-12-12-code-and-mobile.md#task-3-capture-immutable-turn-destinations) | ORG-01, STATE-07, TYPE-02, TYPE-11, ERR-05, NAME-03, NAME-08, CODE-03, CROSS-01 |
| 2B | [4. Decode SSE across arbitrary chunk boundaries](2026-12-12-code-and-mobile.md#task-4-decode-sse-across-arbitrary-chunk-boundaries) | TYPE-07, CODE-03 |
| 2B | [5. Reconcile cache, stream and review ownership](2026-12-12-code-and-mobile.md#task-5-reconcile-cache-stream-and-review-ownership) | TYPE-10, CODE-02, CODE-04, STATE-09, ERR-12, NAME-09, NAME-15 |
| 2B | [6. Preserve unresolved permission decisions](2026-12-12-code-and-mobile.md#task-6-preserve-unresolved-permission-decisions) | ERR-02, ERR-03, TYPE-05, CODE-03, CROSS-03 |
| 2B | [7. Require positive merge evidence](2026-12-12-code-and-mobile.md#task-7-require-positive-merge-evidence) | CODE-05, ERR-04, NAME-16 |
| 2B | [8. Exercise native controls and independent services](2026-12-12-code-and-mobile.md#task-8-exercise-native-controls-and-independent-services) | IOS-01, IOS-02, IOS-03, IOS-04, IOS-05, IOS-06, IOS-07, IOS-08, CROSS-07 |
| 2B | [9. Prove real replay separately from warm reopening](2026-12-12-code-and-mobile.md#task-9-prove-real-replay-separately-from-warm-reopening) | LIVE-01, LIVE-02, LIVE-03, CORE-04, IOS-07 |
| 2B | [10. Compare the mock with pinned local Goose](2026-12-12-code-and-mobile.md#task-10-compare-the-mock-with-pinned-local-goose) | Mock compatibility |
| 3 | [1. Enforce test separation by syntax](2026-12-12-protected-baselines.md#task-1-enforce-test-separation-by-syntax) | TEST-04 |
| 3 | [2. Migrate one private module per commit](2026-12-12-protected-baselines.md#task-2-migrate-one-private-module-per-commit) | TEST-03 |
| 3 | [3. Split oversized suites and settle names](2026-12-12-protected-baselines.md#task-3-split-oversized-suites-and-settle-names) | NAME-23, CX-09, TEST-03 |
| 3 | [4. Provide repeatable mock workloads](2026-12-12-protected-baselines.md#task-4-provide-repeatable-mock-workloads) | PERF-02, PERF-03, PERF-05, PERF-06 |
| 3 | [5. Calibrate launch, replay and streaming on iOS](2026-12-12-protected-baselines.md#task-5-calibrate-launch-replay-and-streaming-on-ios) | PERF-01, PERF-02, PERF-03 |
| 3 | [6. Implement workload measurements and comparison](2026-12-12-protected-baselines.md#task-6-implement-workload-measurements-and-comparison) | PERF-04, PERF-05, PERF-06 |
| 3 | [6a. Remove the desktop app](2026-12-12-protected-baselines.md#task-6a-remove-the-desktop-app) | CX-06, CX-10, NAME-21 |
| 3 | [7. Capture the Simulator reference from a clean commit](2026-12-12-protected-baselines.md#task-7-capture-the-simulator-reference-from-a-clean-commit) | PERF-01, PERF-02, PERF-03, PERF-04, PERF-05, PERF-06 |
| 3 | [8. Freeze the reviewed artifacts and passing names](2026-12-12-protected-baselines.md#task-8-freeze-the-reviewed-artifacts-and-passing-names) | TEST-01, TEST-04, CORE-01, CROSS-01 |
| 4 | [1. Isolate decisions that require the owner](2026-12-12-cleanup-and-full-lint.md#task-1-isolate-decisions-that-require-the-owner) | DEAD-02, CLEAN-15, CLEAN-16, CLEAN-17, CLEAN-18, CLEAN-19 |
| 4 | [2. Consolidate guides and remove obsolete research](2026-12-12-cleanup-and-full-lint.md#task-2-consolidate-guides-and-remove-obsolete-research) | DEAD-07, DEAD-08, DEAD-09, CLEAN-05, CLEAN-06, CLEAN-07, CLEAN-08 |
| 4 | [3. Retire unreachable draft transfer and redundant declarations](2026-12-12-cleanup-and-full-lint.md#task-3-retire-unreachable-draft-transfer-and-redundant-declarations) | DEAD-01, DEAD-05a, DEAD-05b, DEAD-06 |
| 4 | [4. Remove unused icon arms and style tokens](2026-12-12-cleanup-and-full-lint.md#task-4-remove-unused-icon-arms-and-style-tokens) | DEAD-03, DEAD-04a, DEAD-04b, CLEAN-14 |
| 4 | [5. Strip commentary without changing executable text](2026-12-12-cleanup-and-full-lint.md#task-5-strip-commentary-without-changing-executable-text) | CLEAN-01, CLEAN-02, CLEAN-03, CLEAN-04 |
| 4 | [6. Keep distinct diagnostics and remove launcher assumptions](2026-12-12-cleanup-and-full-lint.md#task-6-keep-distinct-diagnostics-and-remove-launcher-assumptions) | CLEAN-12, CLEAN-13a, CLEAN-13b, CX-09 |
| 5 | [7. Trial pinned full-lint on the reduced tree](2026-12-12-cleanup-and-full-lint.md#task-7-trial-pinned-full-lint-on-the-reduced-tree) | LINT-01, LINT-02, LINT-03, LINT-04 |
| 6 | [1. Split context providers without widening subscriptions](2026-12-12-feature-boundaries.md#task-1-split-context-providers-without-widening-subscriptions) | ORG-08, NAME-18, CX-01 |
| 6 | [2. Extract connection lifecycle and shared loading](2026-12-12-feature-boundaries.md#task-2-extract-connection-lifecycle-and-shared-loading) | ORG-09, NAME-06, NAME-11, STATE-03, STATE-06 |
| 7 | [3. Separate Goose sessions, event folding and permissions](2026-12-12-feature-boundaries.md#task-3-separate-goose-sessions-event-folding-and-permissions) | ORG-09, CX-02, NAME-13 |
| 7 | [4. Separate ACP wire concerns from the mock oracle](2026-12-12-feature-boundaries.md#task-4-separate-acp-wire-concerns-from-the-mock-oracle) | CX-09, CLEAN-10a, CLEAN-11, NAME-17 |
| 7 | [5. Extract the Code catalogue and chat lifecycle](2026-12-12-feature-boundaries.md#task-5-extract-the-code-catalogue-and-chat-lifecycle) | ORG-10, NAME-13, NAME-14, CX-03 |
| 7 | [6. Separate Code event reduction and cache persistence](2026-12-12-feature-boundaries.md#task-6-separate-code-event-reduction-and-cache-persistence) | ORG-10, CX-03, STATE-09, ERR-12 |
| 7 | [7. Separate review state and simplify patch alignment](2026-12-12-feature-boundaries.md#task-7-separate-review-state-and-simplify-patch-alignment) | ORG-10, CX-05, NAME-09, NAME-16 |
| 7 | [8. Split the five Code screens](2026-12-12-feature-boundaries.md#task-8-split-the-five-code-screens) | ORG-11, ORG-06, ORG-07, NAME-07, CX-10 |
| 7 | [9. Separate OpenCode routes, events and protocol types](2026-12-12-feature-boundaries.md#task-9-separate-opencode-routes-events-and-protocol-types) | ORG-16, CX-09, CLEAN-10b, NAME-17 |
| 8 | [1. Reuse one transcript renderer](2026-12-12-shared-ui-and-ci.md#task-1-reuse-one-transcript-renderer) | ORG-14, CX-04, CORE-04, CORE-06 |
| 8 | [2. Share the schedule editor without positional rules](2026-12-12-shared-ui-and-ci.md#task-2-share-the-schedule-editor-without-positional-rules) | ORG-15, GOOSE-01, GOOSE-03 |
| 8 | [3. Use the active backend for navigation and row actions](2026-12-12-shared-ui-and-ci.md#task-3-use-the-active-backend-for-navigation-and-row-actions) | ORG-12, IOS-01, CODE-03, CROSS-07 |
| 8 | [4. Extract composer interactions after both backends stabilize](2026-12-12-shared-ui-and-ci.md#task-4-extract-composer-interactions-after-both-backends-stabilize) | ORG-13, CX-10, IOS-02, IOS-03, IOS-05 |
| 9 | [6. Finish vocabulary, source and stylesheet consistency](2026-12-12-shared-ui-and-ci.md#task-6-finish-vocabulary-source-and-stylesheet-consistency) | NAME-19, NAME-20, NAME-22, CLEAN-14 |
| 9 | [7. Publish advisory replay benchmarks](2026-12-12-shared-ui-and-ci.md#task-7-publish-advisory-replay-benchmarks) | PERF-02 |
| 9 | [8. Prove CI parity and require full-lint](2026-12-12-shared-ui-and-ci.md#task-8-prove-ci-parity-and-require-full-lint) | LINT-01, LINT-02, LINT-03, LINT-04, LINT-05, TEST-04 |
| 10 | [1. Compare the same cases on the finished build](2026-12-12-post-refactor-audits.md#task-1-compare-the-same-cases-on-the-finished-build) | LIVE-01, LIVE-02, LIVE-03, PERF-01, PERF-02, PERF-03, PERF-04, PERF-05, PERF-06 |
| 10 | [2. Perform the full test audit](2026-12-12-post-refactor-audits.md#task-2-perform-the-full-test-audit) | Test audit |
| 10 | [3. Run the first performance audit on the reduced app](2026-12-12-post-refactor-audits.md#task-3-run-the-first-performance-audit-on-the-reduced-app) | PERF-01, PERF-02, PERF-03, PERF-04, PERF-05, PERF-06 |
| 10 | [4. Run controlled optimization experiments](2026-12-12-post-refactor-audits.md#task-4-run-controlled-optimization-experiments) | Performance iteration |
| 10 | [5. Leave optional reviews available to the owner](2026-12-12-post-refactor-audits.md#task-5-leave-optional-reviews-available-to-the-owner) | Owner decision |

### Reading a task

- Read the named IDs in [the tracker](../../review-findings.md) for the full input matrix and acceptance criteria. For each applicable ID exercise success, failure, interruption, recovery and isolation. For a grouped case, run each named variant independently. The assertion blocks give the test body’s essential observations. Bind local variables to the UI, parsed server recordings or documented inputs in the setup. Never generate observations from the expected values.
- For a new defect, the failing test must exercise the intended fault. Adapt the current public call for the initial run when a proposed interface does not exist. A build error, missing dependency or empty test selection is setup work. Capture the failed assertion before the fix. For a tooling task with an initially absent command, create the minimal runnable target first and exercise its failing fixture. For behavior already correct, verify it passes on the reference, then prove sensitivity with the specified negative control in a disposable copy. For a move, retain the original green test. Never introduce an intentional fault into a commit. Stage only the task’s changes. Check `git diff --cached --check` before each commit. When a task calls for separate commits use its Step 1 and verification cycle per change, selecting only that change’s paths and message each time. When the plan lists a test path for reference only, leave it untouched. Stage only files actually created, modified or removed. Resolve the initial documentation checkpoint before creating an isolated implementation worktree so the new checkout includes the plans. Use the execution skill’s worktree procedure for implementation.
- Wire the target, parent modules, test discovery, minimal driver and runnable fixture **in the test-writing step**. For new Python tools provide an importable minimal implementation first. Register Swift files in the intended target and shared scheme before calling Xcode. Use `python3 scripts/test-inventory.py one NAME` for focused app cases from Task 2 onward. Repeat each focused check after the fix before the broader suite. For broader filters compare the discovered and executed full names in that target, require all expected cases once, and reject empty, skipped or retried runs. Record the failure reason separately from setup mistakes.
- Keep the execution record under `docs/refactor/`. For each change record task, IDs, exact test names or manual steps, command, revision, environment, result, artifacts and remaining gaps in `docs/refactor/results.md`. Use **Pending**, **Blocked**, **Passed**, **Failed** or **Unrun**. Mark an item **Verified** in the findings only when its checks pass. Keep plan checkboxes and results together in follow-up documentation commits. Never put private data, logs, signing material, local paths or credentials in Git.
- A failing check stops the dependent change. Keep unrelated work moving. A new defect gets a separate failing assertion and fix. A product choice stays open until the owner decides. No implicit removals. A performance signal calls for a repeat and a recorded comparison. Optimization waits for Phase 10.

### Common checks

Set `RUN_DIR=$(mktemp -d)` and `export PYTHONDONTWRITEBYTECODE=1` in each shell session. Keep temporary evidence outside Git. Run affected tests from the repository root before and after each production change. Keep task-specific controls, CI requirements and inventory checks. Run the complete commands below on the phase sign-off candidate. A nonzero exit from a required check, missing case or unexpected retry blocks the batch. The only visual exception is an audit whose failures consist entirely of documented unchanged pre-existing findings under the rule below. Preserve expected negative-control failures separately. Apply the classified composer comparison in Task 4 to the diagnostic sweep. Commands in tasks are additional focused checks.

```bash
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps
```

After Phase 3 run `python3 scripts/check-baseline.py verify`. Use the [frozen Simulator reference](../../refactor/performance.md#verified-reference-for-the-refactor) for comparison and the [current functional matrix](../../refactor/performance.md#functional-matrix) for a release candidate. Intermediate phases need only the boundary smoke.

CI must retain `cargo llvm-cov --workspace --fail-under-lines 95 --lcov --output-path lcov.info` and its upload until replacement parity. For shared changes run both platform checks in Task 3. After trust succeeds, repeat LIVE-01, LIVE-02 and LIVE-03 independently for trust, messaging or recovery changes. Follow the isolated usage limits in [real Goose checks](../../review-findings.md#real-goose-server-checks).

### Simulator baseline decision

On 2026-12-24 the owner selected Simulator evidence for the refactor and skipped signed iPhone measurement. This replaces physical iPhone prerequisites throughout all phases, including subsequent comparisons and phase sign-offs. Use synthetic fixtures and loopback only. Keep device-only results such as energy, memory, hitches, cellular, camera and hardware accessibility **Unrun**. Never infer those values from a Simulator. Retain the older device procedures for a separately authorized future study. This decision grants no private service or hardware access.

### Simulator milestones

The owner chose milestone-only Simulator testing on 2026-12-24. This policy supersedes earlier instructions about when to run installed Simulator cases, including tasks that refer to the common checks. Keep completed evidence as recorded. Do not reopen past phases.

| Point in the refactor | Simulator work |
| --- | --- |
| Task, extraction, commit, or ordinary fix | None. Use Rust tests, loopback mocks, browser checks and relevant build checks. Record any native question for the next milestone. |
| Each phase boundary | One short [Goose and Code smoke check](../../refactor/device.md#phase-boundary-smoke-check) on the phase candidate. Submit both methods in one Mac request. |
| Before the Phase 3 baseline freeze and on the release candidate | Run the complete functional matrix and pilot on the candidate. Include the applicable native calibration and visual evidence. The full run covers the boundary smoke if the candidates coincide. |

Phase 10 alone does not trigger the release suite. Run the ordinary smoke there if release is later. At a failed milestone, retain the failure and diagnose with host checks. Recheck the failing journey on the corrected milestone candidate and complete the required scope on that candidate. Do not restart a full matrix for an ordinary boundary. Unavailable checks stay unrun. Do not request a new native run for report-only changes.

Android, security, baseline integrity and CI obligations remain separate. A smoke pass covers only the two selected journeys. Regressions in other native flows may surface later, so preserve small commits and record the last passing candidate.

### Mac checks and parallel work

- At a Simulator milestone, follow the scope above. Use a unique request ID and a previously published full SHA in `docs/refactor/mac-verification-request.md`. Match both in `docs/refactor/mac-verification-results.md` before recording a result. Keep first attempts separate from retries.
- While waiting, run independent tasks in parallel with separate file ownership. Continue fixture preparation and other work without unmet prerequisites. Preserve the active request. Recheck dependencies before integrating and never freeze a baseline on pending evidence.
- Record confirmed pre-existing visual issues as nonblocking follow-ups in [visual-reference.md](../../refactor/visual-reference.md) with the older revision, identical reproduction, raw audit status and interaction evidence. Preserve thresholds, samples and baselines. New or worsened findings, missed touches and functional failures block sign-off.

During visual debugging check affected states and interactions. Run `MOBILE_LAYOUT_MODE=full node --test scripts/tests/mobile-actions.js` for layout changes and the release candidate. At baseline freeze and release cover the mobile states of both backends. Read `docs/design.md`. At those milestones regenerate from a complete set of mobile logs with `python3 scripts/capture-gallery.py /tmp/applog.txt` after markup changes. Run `node docs/audit.js both` for light and dark themes. Apply [Task 4](#task-4-establish-the-visual-reference) to compare against the pinned environment. Preserve the raw status of existing problems. Review and stage `docs/gallery-states.json` and `docs/style-gallery.html` together whenever regenerated, in addition to each task’s file list. Check available accessibility, reachability and affected gestures on the Simulator. Keep hardware VoiceOver separate. Preserve all existing mobile state keys, classes with dynamic consumers and the CSS order. Re-run the installed tests on the Mac using fresh output folders.

```bash
RUN_DIR=$(mktemp -d)
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  "-only-testing:GooseUITests/${CASE:?}" -resultBundlePath "$RUN_DIR/Goose.xcresult"
```

`UDID` identifies a dedicated simulator from `xcrun simctl list devices available`. At a phase boundary use only the two smoke selectors. For baseline freeze and release run the pilot separately and repeat per method on a clean install with the matching mocks from [device.md](../../refactor/device.md). Use the shared scheme’s functional configuration and start fresh isolated mocks. After Phase 3 check the bundle using the matching functional manifest in [Phase 3 Task 8](2026-12-12-protected-baselines.md#task-8-freeze-the-reviewed-artifacts-and-passing-names). Expect every selected case once with zero skips. Keep associated sanitized results outside the repository.

## Tasks

### Task 1: Preserve the reviewed revision and all planning files

**Coverage** · Reference

**Files:**
- Create: `docs/refactor/results.md`
- Modify: `AGENTS.md`, `CONTEXT.md`, `docs/review-findings.md`, `docs/review-format.md`, `docs/superpowers/plans`
- Test: `docs/review-findings.md`, `docs/review-format.md`

**Interfaces:**
- Consumes: `git rev-parse HEAD` and the existing working tree, including untracked documents.
- Produces: A documentation-only checkpoint. Record the original 40-character SHA in `docs/refactor/results.md`.

- [x] **Step 1: Check `fresh_checkout_has_the_review`**

Run the following against the staged tree from the repository root.

```bash
for file in AGENTS.md CONTEXT.md docs/review-findings.md docs/review-format.md docs/superpowers/plans/2026-12-12-*.md
do
  git ls-files --error-unmatch "$file" || exit 1
done
test "$(git ls-files 'docs/superpowers/plans/2026-12-12-*.md' | wc -l)" -eq 9
```

- [x] **Step 2: Check the starting behavior**

Run `git ls-files --error-unmatch docs/review-findings.md docs/review-format.md`

Expected — The review docs must exist and be tracked. If they are untracked, Step 1 fails as expected. Inspect their content before staging.

- [x] **Step 3: Document the reference**

Record the SHA, clean/dirty status, `rustc -Vv`, `cargo -V`, `dx --version`, `git hash-object Cargo.lock` and the five packages. Include the results columns above. Preserve the prepared edits in the four guides.

- [x] **Step 4: Stage the documentation**

Run the task’s `git add` line. Confirm `git diff --cached --name-only` lists only these docs.

- [x] **Step 5: Verify the result**

Run `git diff --cached --check`

Expected — Exit 0. Run the Step 1 loop and require every file listed. Confirm the fresh-tree check again after committing.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/results.md AGENTS.md CONTEXT.md docs/review-findings.md docs/review-format.md docs/superpowers/plans
git commit -m "preserve Goose Mobile review and reference revision"
```

### Task 2: Capture and compare Cargo discovery

**Coverage** · TEST-01

**Files:**
- Create: `scripts/test-inventory.py`, `docs/refactor/original-tests.tsv`, `scripts/tests/test_inventory.py`
- Modify: `docs/refactor/results.md`
- Test: `scripts/tests/test_inventory.py`

**Interfaces:**
- Consumes: `cargo test --locked --workspace -- --list` output with stderr target headings, `cargo metadata --locked --no-deps --format-version 1` and doctest headings.
- Produces: `python3 scripts/test-inventory.py` writes sorted TSV on stdout with `package, target-kind, target, full-name` and fails on missing headings or nonzero Cargo status. `parse_listing(lines: list[str], package: str) -> list[tuple[str, str, str, str]]` receives one package at a time.
- Produces: In the same script `select_one(names: list[str], requested: str) -> str` and `check_one(name: str, results: list[tuple[str, str]]) -> None`. `one NAME` defaults to `-p goose-mobile --bin goose-mobile`. `one NAME --package PKG --test TARGET` selects an integration binary. Discovery and execution must use the same locked target.

- [x] **Step 1: Write `test_inventory_retains_targets`**

Create the importable parser and selectors with empty results first. In Python unittest pass synthetic Cargo headings for binary a, integration b and Doc-tests demo with names same, same and docs. Parse in one stream per package. Assert the sorted rows and compare again with the doctest omitted.

```python
self.assertEqual({(kind, name) for _, kind, _, name in rows},
                 {("bin", "same"), ("test", "same"), ("doctest", "docs")})
self.assertNotEqual(rows, without_docs)
self.assertEqual(select_one(["a::x", "b::x"], "a::x"), "a::x")
for names in ([], ["a::x", "b::x"], ["a::x", "a::x"]):
    with self.assertRaises(ValueError):
        select_one(names, "x")
for rows in ([], [("a::x", "ignored")], [("b::x", "ok")], [("a::x", "ok")] * 2):
    with self.assertRaises(ValueError):
        check_one("a::x", rows)
self.assertIsNone(check_one("a::x", [("a::x", "ok")]))
```

- [x] **Step 2: Check the starting behavior**

Run `python3 -m unittest discover -s scripts/tests -p test_inventory.py`

Expected — The synthetic assertion fails on lost targets or invalid selections that were accepted. Import and discovery must succeed.

- [x] **Step 3: Implement the inventory**

Use metadata to enumerate each package and target, then run `cargo test --locked -p "$package" -- --list` with stdout and stderr merged for each metadata package name. Import the hyphenated scripts in unittest via `importlib.util.spec_from_file_location`. Resolve headings from target paths and executable names, including criterion-free doctest output. Preserve duplicates. Normalize only executable hashes and checkout prefixes.

For `one` list test names in the selected binary with `-- --list`. Resolve an exact name or unique whole-component suffix. Reject ambiguous and empty matches. Run the full name with `-- --exact FULL_NAME --test-threads=1`, parse actual result lines and require only that name once with status `ok`. Preserve a failed test’s output and exit nonzero on any Cargo failure or mismatch. Print the fully qualified name on success.

- [x] **Step 4: Record the untouched run**

Capture `cargo test --locked --workspace -- --list` and `cargo test --locked --workspace` separately. Compare workspace and per-package counts and explain differences before saving `python3 scripts/test-inventory.py > docs/refactor/original-tests.tsv`. Record the known intermittent refusal without discarding failures.

- [x] **Step 5: Verify the result**

Run

```bash
python3 -m unittest discover -s scripts/tests -p test_inventory.py
python3 scripts/test-inventory.py | diff -u docs/refactor/original-tests.tsv -
if python3 scripts/test-inventory.py one missing_case_for_inventory_check; then exit 1; fi
```

Expected — Three synthetic rows, no inventory diff. The nonexistent selection fails with a zero-match diagnostic. Exercise `one` on an actual full name from the app inventory and require one pass. The reviewed Linux run reported 1,394 tests including one ACP doctest. Investigate drift by target and revision.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- scripts/test-inventory.py docs/refactor/original-tests.tsv scripts/tests/test_inventory.py docs/refactor/results.md
git commit -m "record Cargo test inventory by package and target"
```

### Task 3: Prove the mobile build and record platform checks

**Coverage** · Platform

**Files:**
- Create: `docs/refactor/platforms.md`
- Modify: `docs/refactor/results.md`
- Test: `docs/refactor/platforms.md`

**Interfaces:**
- Consumes: `rust-toolchain.toml`, `Dioxus.toml`, `docs/iphone-setup.md`, Xcode, iOS SDK, Android SDK plus NDK.
- Produces: `docs/refactor/platforms.md` rows for revision, SDK, target, build, shell observation, command, outcome and gap.

- [x] **Step 1: Run `mobile_build_uses_mobile_shell`**

Use the command below to distinguish a mobile install from a desktop-only launch. Record the initial result before installation, then repeat after Step 3.

```bash
xcrun simctl get_app_container "$UDID" com.goosemobile.app app
cargo check --locked -p goose-mobile --target aarch64-apple-ios
```

- [x] **Step 2: Check the starting behavior**

Run `xcrun simctl get_app_container "$UDID" com.goosemobile.app app`

Expected — An empty dedicated simulator has no app. A desktop-only run changes nothing.

- [x] **Step 3: Prove iOS first**
  - [x] [Verify the installed Simulator shell on iOS 26.5](../../refactor/platforms.md#mac-verification-2026-12-13) with explicit bundle targeting. The same build failed to launch on 27.2.
  - [x] The owner approved an iOS-specific fix. [Debug and optimized builds](../../refactor/mac-verification-results.md#phase-10-c004dd9-34) both launched on iOS 27.2 and returned to the same screen in the original process. The [full iOS 26.5 run](../../refactor/mac-verification-results.md#phase-10-c004dd9-35) passed all 36 trials.
  - [x] On the corrected layout, [requests 36 and 37](../../refactor/mac-verification-results.md#phase-10-576ae0c-37) verified both profiles on iOS 27.2, the lower rows and Load more at XXXL, and all 36 release checks on iOS 26.5. The owner approved finishing only the 31 unfinished checks after the interruption.
  - Signed iPhone testing was waived by the owner.

Run `dx serve --ios` on the dedicated simulator, then Step 1. Verify the mobile drawer and disconnected Settings. Record SDK and build versions without personal identifiers.

- [ ] **Step 4: Verify Android**
  - [x] [Build and package for ARM64, then install the x86_64 debug package](../../refactor/mobile-targets.md#corrected-android-packages). Android created the app’s private directory on cold launch.
  - [ ] Open the drawer, connect to the Goose mock, open a chat and send. **Blocked** on the software emulator. The [stock WebView tester](../../refactor/mobile-targets.md#android-webview-diagnosis) also crashed on a page containing only text.

On an NDK-configured runner with target installed execute the Android check below and `dx serve --android` on an emulator. For an ARM64 emulator use the aarch64 target. Use `adb reverse tcp:3285 tcp:3285` on a single dedicated emulator to reach the host’s loopback mock. Start `cargo run --locked -p mock-goose-server -- 3285` separately. Verify drawer, connect, open and send against the local mock.

- [x] **Step 5: Verify the result**

The [locked ARM64 check](../../refactor/platforms.md#android-release-check) exited 0 on `eb088ee`. The [emulator record](../../refactor/mobile-targets.md#android-webview-diagnosis) separates startup and interaction from packaging.

Run `cargo check --locked -p goose-mobile --target aarch64-linux-android`

Expected — Android check exits 0 with emulator observations recorded. Record any unavailable SDK or device explicitly as Unrun. Preserve that gap for affected verification.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/platforms.md docs/refactor/results.md
git commit -m "record reproducible mobile checks"
```

### Task 4: Establish the visual reference

**Coverage** · [Visual checks before changes](../../review-findings.md#when-refactoring-can-start)

**Files:**
- Create: `docs/refactor/visual-reference.md`
- Test: `docs/audit.js`, `docs/measure-composer.js`, `docs/gallery-states.json`, `docs/style-gallery.html`

**Interfaces:**
- Consumes: Original app and gallery, Node 22, Playwright, Chromium, `docs/fonts/` and the [capture instructions](../../../AGENTS.md).
- Produces: A reviewed environment record, the mobile state keys and one row per composer failure with width, text size, control, measured value, cause, disposition and evidence path.

- [x] **Step 1: Establish the failure control**

In a disposable copy of the reference add a forced overflow to the composer’s Send control. Run `node docs/measure-composer.js`. Require a new failure for that control even when another width already fails. Discard the copy.

- [x] **Step 2: Pin the reference environment**

Use a clean Linux runner with a recorded image digest. Record Node patch, Playwright package and browser revision, locale, device scale, installed fallback font versions and font hashes. Use the same image and browser executable on each rerun. Keep personal data out of captures.

```bash
npm install --no-save --package-lock=false playwright@1.62.1
./node_modules/.bin/playwright install chromium
node -v
./node_modules/.bin/playwright --version
sha256sum docs/fonts/*.woff2
fc-list | LC_ALL=C sort | sha256sum
```

- [x] **Step 3: Measure the unchanged checkout**
  - [x] Compare [fresh iOS captures](../../refactor/visual-reference.md#fresh-ios-capture) to the 49 original phone keys.
  - [x] Repeat the combined comparison on the pinned runner.

Run individually and preserve exit status and raw output outside Git. Use the checked-in gallery first. Compare the phone state keys against fresh synthetic captures from the reference mobile build in a disposable checkout.

```bash
node docs/audit.js both
node docs/measure-composer.js
```

- [x] **Step 4: Classify existing failures**

Reconcile the historical 84 Linux findings with the actual run. Identify font-dependent differences and reproducible layout defects before using the sweep for acceptance. Review any fixes separately. Preserve the original gallery. Compare each width, size and control, since equal totals can hide a regression.

- [x] **Step 5: Verify the comparison**

The [completed comparison](../../refactor/visual-reference.md#completed-pinned-comparisons) reproduced the existing red sweep. Repeat Step 3 unchanged and repeat the overflow control. Expected — Identical keys and classified observations on rerun, one detected regression in the disposable copy. Keep required gallery checks green. Block new, worsened or unexplained differences. Report an existing red sweep as red until resolved. Require a reviewed clean reference before demanding a completely clean sweep.

- [x] **Step 6: Commit the evidence**

```bash
git add -- docs/refactor/visual-reference.md
git commit -m "record visual reference and triage the composer sweep"
```

## Exit

The checkout includes this plan, the original test inventory and a reproducible description of each platform run. Begin [Phase 1](2026-12-12-test-harness.md) with unresolved platform gaps visible. Do not infer a passing baseline from an unrun case.
