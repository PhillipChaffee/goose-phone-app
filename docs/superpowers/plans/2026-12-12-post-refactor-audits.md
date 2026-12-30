# Post-refactor Validation and Audits Implementation Plan

Follow the [Simulator milestones](2026-12-12-goose-mobile-refactor.md#simulator-milestones) for every task in this plan. Routine steps use host checks. Each phase ends with one Goose and Code smoke check. Reserve full Simulator runs for baseline freeze and release.


> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Compare the finished refactor with the original protected baseline before auditing tests or optimizing performance.

**Architecture:** Archive an unchanged comparison first. Audit the quality of the evidence, then use controlled experiments on one bottleneck at a time. Keep optional review choices independent.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, Xcode Instruments, XCTest, Python 3.

**Spec:** [Goose Mobile review findings](../../review-findings.md#post-refactor-test-audit) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose Mobile targets iOS and Android only. Prioritize Goose on iOS and keep Code independently usable. Desktop work belongs in Herdr.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Start with Goose on iPhone. Keep private Goose results separate. Label incompatible runs as incomparable. Retain raw durations, failed attempts and both baselines.
- The four optional post-refactor reviews require an owner decision. No feature retirement follows from this audit alone.

## Review Focus

- **F1 · Task 1.** A skipped device case cannot count as a passing comparison.
- **F2 · Task 2.** Line coverage can remain high despite an assertion that accepts the wrong chat.
- **F3 · Task 3.** An OS or fixture change can invalidate a faster measurement.
- **F4 · Task 3.** Faster launch that costs sustained memory may be a regression.
- **F5 · Task 4.** A candidate that wins only once needs a second comparison before acceptance.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phase 10 follows the mobile restructuring and its Phase 9 milestone. The current CI remains required under the [owner’s CI decision](../../refactor/lint.md#shared-ci-follow-up). Preserve the original reference, the protected commit and the final comparison revision.

## File map

- `docs/refactor/final-comparison.md`, `test-audit.md`, `performance-audit.md` and `experiments.md` hold sanitized results. Use `docs/review-format.md`.
- `scripts/compare-performance.py` compares compatible samples. `docs/refactor/decisions.md` records optional follow-up choices.

### Required inputs

Read the [Simulator measurement procedure](2026-12-12-protected-baselines.md#task-7-capture-the-simulator-reference-from-a-clean-commit) and [common checks](2026-12-12-goose-mobile-refactor.md#common-checks). Resolve only REFERENCE from the original evidence, verify its checksum and source SHA against BASE. Generate FINAL in Task 1. Use fresh comparison pairs in Task 4. Keep raw bundles, traces, signed builds and private logs outside Git. Only sanitized observations belong in evidence commits.

## Tasks

### Task 1: Compare the same cases on the finished build

The [archived comparison](../../refactor/final-comparison.md) records the exact candidate, reference and per-case outcomes. Step 3 records the release matrix and the limits of the timing comparison.

**Coverage** · LIVE-01 · LIVE-02 · LIVE-03 · PERF-01 · PERF-02 · PERF-03 · PERF-04 · PERF-05 · PERF-06

**Files:**
- Create: `docs/refactor/final-comparison.md`
- Modify: `docs/refactor/results.md`
- Test: `docs/refactor/protected.json`

**Interfaces:**
- Consumes: The original inventory, reviewed BASE, current HEAD, build instructions, case manifest, device matrix and reference workloads.
- Produces: A row per case with reference and final build, platform, fixture, correctness, comparison, raw evidence location and explicit gaps.

- [x] **Step 1: Check `same_cases_same_conditions`**

Run the negative controls in `python3 -m unittest discover -s scripts/tests -p test_check_baseline.py`. In disposable copies feed an incomplete Simulator result directory, a stale source SHA, or two functional bundles in place of measurements. Each must fail before any timing comparison.

- [x] **Step 2: Verify the finished checkout**

```bash
test -s "$REFERENCE" || exit 1
test -z "$(git status --porcelain --untracked-files=all)" || exit 1
FINAL_SHA=$(git rev-parse HEAD)
python3 scripts/check-baseline.py verify
cargo test --locked --workspace
```

Expected — All protected files and passing names match. Preserve FINAL_SHA before any audit edits. Repeat Android compatibility and advisory client workloads. Apply the Simulator milestone policy to the final candidate.

- [x] **Step 3: Compare the release Simulator build**

[Request 35](../../refactor/mac-verification-results.md#phase-10-c004dd9-35) passed all 36 first attempts on `c004dd9`. After the list correction, the [combined report](../../refactor/mac-verification-results.md#phase-10-576ae0c-37) verified five retained passes and 31 completed checks on `576ae0c`. The interrupted keyboard attempt has no verdict. The owner approved one second attempt of that check. The [release record](../../refactor/performance.md#release-simulator-comparison) preserves the checksums and explains the different Simulator identities.

Use the [milestone schedule](2026-12-12-goose-mobile-refactor.md#simulator-milestones). If Phase 10 precedes release, run only the ordinary smoke and defer the full comparison until release. At release repeat Phase 3 Task 7 on FINAL_SHA with matching fixture, tools, mock behavior, OS, configurations and profile. Verify both local summaries and their independent run IDs. Compare matching scenario and metric names, launch mode, units, observed values and correctness. Show incompatible conditions explicitly. No single-run performance classification. Preserve the final checksum. Keep private services and physical-only observations unrun without separate authorization.

- [x] **Step 4: Reconcile the record**

Compare the compiled inventory against the original plus the intentional moves, approved retirements and new cases. Flag an unexplained loss even if a package still passes. Archive the comparison before changing tests.

- [x] **Step 5: Verify the result**

Run `git diff --check`

Expected — All 32 functional, three live and six performance IDs have outcomes. Unrun and incomparable cases are explicit. No silent promotion of a later baseline.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/final-comparison.md docs/refactor/results.md
git commit -m "archive the unchanged post-refactor comparison"
```

### Task 2: Perform the full test audit

**Coverage** · Test · audit

The [test audit](../../refactor/test-audit.md) maps all 41 inventory IDs to assertions, observed results and limits. Three independent faults in a disposable copy of `ab79b73` each failed the intended assertion. All 229 focused host cases passed on stock and after restoration. The three affected production files and frozen test sources match the final candidate `a154aaa`, where all 397 protected Rust cases passed. The workspace mutation score remains part of the [separate CI follow-up](../../refactor/lint.md#shared-ci-follow-up).

**Files:**
- Create: `docs/refactor/test-audit.md`
- Modify: `docs/refactor/results.md`
- Test: `scripts/tests/test_check_baseline.py`

**Interfaces:**
- Consumes: Immutable comparison, test list, coverage by line, region and function, scheduled mutation survivors, mock contracts and installed evidence.
- Produces: A matrix of functional and performance IDs to package, target, name, actual assertion, result, weak point, recommendation and priority.

- [x] **Step 1: Run `wrong_chat_mutation_is_detected`**

In disposable copies introduce one wrong target, one duplicate prompt and one dropped permission decision separately. Run these focused suites against each applicable fault. Restore the original checkout between trials.

```bash
cargo test --locked -p goose-mobile --bin goose-mobile behavior::cross_feature
cargo test --locked -p goose-mobile --bin goose-mobile behavior::code
cargo test --locked -p goose-mobile --bin goose-mobile behavior::goose
```

- [x] **Step 2: Check the starting behavior**

Run `python3 scripts/check-baseline.py verify`

Expected — Clean reference passes. Each injected fault must fail its related assertion. A surviving mutation is a finding.

- [x] **Step 3: Trace each suite**

Start with Goose on iOS, then independent Code, native interactions, Android and shared mobile behavior. Audit unit tests, integration, end-to-end and performance. Record missing cases, flaky or duplicated tests, weak assertions, overfitted mocks, test-only pass paths and implementation coupling.

- [x] **Step 4: Rank follow-up work**

Assign keep, strengthen, add or propose retirement with evidence. Separate test quality improvements from product decisions. Preserve current protected cases and original baseline until a reviewed successor is explicitly accepted.

- [x] **Step 5: Verify the result**

Repeat Step 2. All test levels, all inventory IDs and each surviving mutation have a conclusion. The unchanged protected suite still passes.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/test-audit.md docs/refactor/results.md scripts/tests/test_check_baseline.py
git commit -m "audit post-refactor test effectiveness and gaps"
```

### Task 3: Run the first performance audit on the reduced app

The [release audit](../../refactor/performance-audit.md) covers all six timing scenarios. No slowdown reproduced under comparable conditions. The comparator rejected all 90 pairs because the original two Simulator instances were unavailable. Steps 3 and 4 remain conditional on a reproducible symptom. Physical-only profiling is waived.

**Coverage** · PERF-01 · PERF-02 · PERF-03 · PERF-04 · PERF-05 · PERF-06

**Files:**
- Create: `docs/refactor/performance-audit.md`
- Modify: `docs/refactor/performance.md`
- Test: `scripts/tests/test_compare_performance.py`

**Interfaces:**
- Consumes: Task 1 final sample sets and Task 2 validity findings. `compare(reference: list[dict], candidate: list[dict]) -> dict`.
- Produces: Ranking by user frequency, visible delay, variation, correctness failures and secondary costs, with an evidence link and a proposed experiment per confirmed bottleneck.

- [x] **Step 1: Write `test_incompatible_devices_and_memory_tradeoffs`**

Compare same-case samples with a changed OS, then a compatible faster launch paired with higher sustained memory. Exclude invalid answers and preserve failure counts.

```python
self.assertEqual(changed_os["status"], "incomparable")
self.assertLess(launch["absolute_change"], 0)
self.assertGreater(memory["absolute_change"], 0)
```

- [x] **Step 2: Check the starting behavior**

Run `python3 -m unittest discover -s scripts/tests -p test_compare_performance.py`

Expected — Only compatible samples get deltas. The memory cost remains visible alongside the speed change.

- [ ] **Step 3: Rank observed delays**

Repeat suspect comparisons with interleaved baseline and final builds. Start with the highest-impact Goose-on-iPhone symptom. Record median, range, counts, failures and absolute and percentage deltas. Keep network, model startup and client timing separate.

- [ ] **Step 4: Attribute the top result**

Match monotonic events to Instruments Time Profiler, Hangs or Animation Hitches. Use Allocations for retained memory and Web Inspector for layout or scripting where available. Distinguish the app and WebContent processes. Use a matching-symbol profiling build and confirm on the uninstrumented phone. Reserve a Criterion microbenchmark for a demonstrated Rust bottleneck.

- [x] **Step 5: Verify the result**

Run `python3 scripts/compare-performance.py "$REFERENCE" "$FINAL"`

Expected — The report identifies a reproducible interval and plausible cause or records that no reliable difference was detected. Do not infer a cause from combined latency.

- [x] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/performance-audit.md docs/refactor/performance.md scripts/tests/test_compare_performance.py
git commit -m "rank measured iPhone performance after the refactor"
```

### Task 4: Run controlled optimization experiments

The [experiment record](../../refactor/experiments.md) closes this task at its stopping rule. The release comparison supplied no reproducible bottleneck. Synthetic and Linux replay controls passed. The physical paired study below remains deferred and no optimization was attempted.

**Coverage** · Performance · iteration

**Files:**
- Create: `docs/refactor/experiments.md`
- Modify: `docs/refactor/performance-audit.md`
- Test: `scripts/tests/test_compare_performance.py`

**Interfaces:**
- Consumes: Task 3 ranked evidence, stable hardware and unchanged protected workloads.
- Produces: Per-experiment hypothesis, target metric, measured owner and file, comparison SHAs, repeated results, secondary costs, accept or reject decision and next comparison commit.

- [x] **Step 1: Verify the control**

The [signed comparison](../../refactor/mac-verification-results.md#phase-10-576ae0c-37) gave 90 zero changes in control mode and rejected both reused sets in ordinary mode. The [disposable pair](../../refactor/experiments.md) improved only once and was rejected.

Run `python3 scripts/compare-performance.py --control "$FINAL" "$FINAL"`. Expected — Valid metrics yield zero change. Run without `--control` and require the comparator to reject overlapping samples. In a disposable pair make only one comparison improve. The decision must be reject.

- [ ] **Step 2: Select one measured change**

Start with `ACCEPTED_SHA="$FINAL_SHA"` for the first experiment only. Record the selected interval, owner, hypothesis, comparison SHA, threshold based on measured variation, acceptable tradeoffs and stopping rule before editing. Stop when no bottleneck reproduces. Preserve the original and final baseline files.

- [ ] **Step 3: Measure independent pairs**

**Deferred hardware study.** The owner waived physical measurements. Use host evidence for candidate work and the milestone policy for Simulator checks. The following signed procedure is inactive unless the owner separately authorizes hardware.

Prepare a single candidate commit with targeted tests and set CANDIDATE_SHA. Using Phase 3 Task 7, install and measure the clean accepted and candidate builds alternately on the same phone. Collect two independent comparisons, reversing the starting build on the second. For each pair set ACCEPTED and CANDIDATE to its two fresh JSONL paths, then run the following.

```bash
test "$ACCEPTED_SHA" != "$CANDIDATE_SHA" || exit 1
python3 scripts/check-baseline.py verify --signed-dir "$(dirname "$ACCEPTED")" --revision "$ACCEPTED_SHA"
python3 scripts/check-baseline.py verify --signed-dir "$(dirname "$CANDIDATE")" --revision "$CANDIDATE_SHA"
python3 scripts/compare-performance.py "$ACCEPTED" "$CANDIDATE"
python3 scripts/check-baseline.py verify
cargo test --locked --workspace
```

- [ ] **Step 4: Decide and iterate**

Reject any overlap of run or invocation IDs across all four collections. Accept only when both changes exceed normal variation in the intended direction, behavior passes and costs remain acceptable. Record the evidence and decision. On acceptance advance `ACCEPTED_SHA="$CANDIDATE_SHA"`. Keep it unchanged on rejection. Remeasure that accepted build for the next pair.

- [ ] **Step 5: Verify the result**

Run `python3 scripts/check-baseline.py verify`

Expected — Both comparisons and the decision are recorded. Thresholds stay advisory until hardware stability, natural variation and meaningful user impact justify a reviewed limit.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/experiments.md docs/refactor/performance-audit.md scripts/tests/test_compare_performance.py
git commit -m "document measured performance experiments and decisions"
```

### Task 5: Leave optional reviews available to the owner

**Coverage** · Owner · decision

The [decision log](../../refactor/decisions.md#optional-post-refactor-reviews) records all four choices ahead of Phase 10. Each is pending the owner’s decision. The release comparison still follows the milestone schedule.

**Files:**
- Modify: `docs/refactor/decisions.md`, `docs/review-findings.md`
- Test: `docs/refactor/decisions.md`

**Interfaces:**
- Consumes: [Optional post-refactor reviews](../../review-findings.md#optional-post-refactor-reviews) and the decisions log.
- Produces: Four independent optional entries with rationale, known gaps and owner disposition. No automatic new audit or feature change.

- [x] **Step 1: Check `four_optional_reviews_remain_optional`**

Check the existing optional section. Verify that choosing none leaves the refactor complete.

```bash
grep -A 10 '^## Optional post-refactor reviews' docs/review-findings.md
```

- [x] **Step 2: Check the starting behavior**

Run `git diff --check`

Expected — No required cleanup or enforcement work depends on an optional review.

- [x] **Step 3: Record the four options**

Keep security and privacy, data integrity and persistence, mobile UX and accessibility, and release readiness as separate follow-ups. Cross-link known gaps and mark each as optional pending the owner’s decision.

- [x] **Step 4: Verify the result**

Run `grep -A 10 '^## Optional post-refactor reviews' docs/review-findings.md`

Expected — The same four options remain in the tracker. No unrequested review has started.

- [x] **Step 5: Commit the reviewed change**

```bash
git add -- docs/refactor/decisions.md docs/review-findings.md
git commit -m "retain optional post-refactor review choices"
```

## Exit

The owner has a preserved comparison, a full test audit, a performance ranking and a record for each experiment attempted. Keep the initial and post-refactor baselines unchanged. Open optional reviews separately only when requested.
