# Shared UI and Required Checks Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Share proven interactions across the two backends and make full-lint enforceable without losing current coverage.

**Architecture:** Move the existing renderer first. Keep server decisions in each feature and move only common interactions into views. Promote checks after a clean checkout demonstrates parity.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, XCUITest, Playwright, full-lint, GitHub Actions.

**Spec:** [Goose Mobile review findings](../../review-findings.md#organization) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose is primary for now. iOS comes first. Code must work independently. Retain Android compatibility and the desktop shell in development.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Keep stylesheet order `STYLES`, `SHELL`, `PLATFORM`. `UNDECIDED` may only shrink. Regenerate from both running shells after markup changes.
- Full-lint thresholds are 1,000 effective lines, cognitive complexity ≤15, 95% each for lines, regions and functions and 85% mutation. Preserve history secret scanning.

## Review Focus

- **F1 · Task 1.** A pending or failed tool surrounded by completed tools must remain visible.
- **F2 · Task 2.** Changing schedule row order cannot expose Never when editing an existing job.
- **F3 · Task 3.** Approving an item in a row must not trigger navigation.
- **F4 · Task 4.** Shift+Enter or an image-only message must work with either backend.
- **F5 · Task 8.** A scheduled mutation runner lacking WebKit packages must fail visibly.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phases 8–9. Both backend splits and the protected baseline must pass. Read `docs/design.md` before style changes.

## File map

- `src/views/{transcript,schedule_editor,chrome,composer}.rs` own shared rendering and interactions. `src/views/chat.rs` and `src/views/code/` still supply actions.
- `src/shell/desktop/` retains in-development behavior. `assets/` owns tokens and styling. `docs/gallery-states.json` and `docs/style-gallery.html` are generated from both shells.
- `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`, `gates` and `.github/workflows/` own lint enforcement.
- `.github/workflows/replay-benchmark.yml` runs only the advisory, synthetic client replay comparison. This remains independent of the required functional and lint checks.

### UI checks for every task

Use the [pinned visual reference](2026-12-12-goose-mobile-refactor.md#task-4-establish-the-visual-reference). Read [common checks](2026-12-12-goose-mobile-refactor.md) and run the functional scheme after every shared interaction change. Keep `docs/gallery-states.json` and `docs/style-gallery.html` together in the commit when regenerated. Compare original and candidate state keys, focused element, scroll position and text at all four font sizes. For CSS moves compare computed styles on every element across both themes, six phone sizes and the desktop grid. Preserve existing stylesheet ordering and all three ordering consumers. Keep pure renames separate from changed appearance or copy.

## Tasks

### Task 1: Reuse one transcript renderer

**Coverage** · ORG-14 · CX-04 · CORE-04 · CORE-06

**Files:**
- Create: `src/views/transcript.rs`, `src/views/transcript/tests.rs`
- Modify: `src/views/mod.rs`, `src/views/chat.rs`, `src/views/code/chat.rs`, `src/attach.rs`, `src/views/session_settings.rs`
- Test: `src/views/transcript/tests.rs`

**Interfaces:**
- Consumes: `ChatItem`, gap marks, existing `render_transcript`, `mode_icon` and thumbnail restoration.
- Produces: `transcript::render_transcript(items: &[ChatItem], marks: &[(usize, i64)]) -> Element`, `fn completed_run(items: &[ChatItem]) -> usize` and unchanged `restore_thumbnails(thumbs: &HashMap<(String, u64), String>, items: &mut [ChatItem])`.

- [ ] **Step 1: Write `adjacent_completed_tools_only`**

Before the move place the new case in `src/views/chat/transcript_tests.rs` and declare it with `#[cfg(test)] mod transcript_tests;` directly in chat.rs. Move it into the shared view’s test file with its subject. Render one completed, two completed, pending then failed, with speaker changes and an attachment. Collect collapsed run lengths, visible statuses and the original thumbnail. Exercise overlapping and unknown modes.

```rust
assert_eq!(collapsed_lengths, [2]);
assert!(pending_visible && failed_visible && existing_thumbnail_kept);
assert_eq!(mode_icon("PLAN-chat"), "list");
assert_eq!(mode_icon("unknown"), "bolt");
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one adjacent_completed_tools_only` and `cargo test --locked -p goose-mobile --bin goose-mobile behavior::`.

Expected — Original live and replay cases pass. The mixed status fixture must expose an attempt to hide failures.

- [ ] **Step 3: Extract before simplifying**

Move the renderer out of Chat, import from both views and retain stable keys, order, marks and speaker labels. Group only contiguous completed runs of at least two. Restore missing thumbnails only by identity. Preserve ordered case-insensitive mode matching. Keep event decoding in each feature.

- [ ] **Step 4: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — Both views pass identical live and replay evidence, including attachments, reasoning and failed tools. No Chat renderer import remains in Code.

- [ ] **Step 5: Commit the reviewed change**

```bash
git add -- src/views/transcript.rs src/views/transcript/tests.rs src/views/mod.rs src/views/chat.rs src/views/code/chat.rs src/attach.rs src/views/session_settings.rs
git add -- docs/gallery-states.json docs/style-gallery.html
git commit -m "share transcript rendering across both chat views"
```

### Task 2: Share the schedule editor without positional rules

**Coverage** · ORG-15 · GOOSE-01 · GOOSE-03

**Files:**
- Create: `src/views/schedule_editor.rs`, `src/views/schedule_editor/tests.rs`
- Modify: `src/views/mod.rs`, `src/views/recipes.rs`, `src/views/scheduler.rs`, `src/recipes.rs`, `src/scheduler.rs`
- Test: `src/views/schedule_editor/tests.rs`

**Interfaces:**
- Consumes: Existing `Schedule`, `SettingRow`, `CronSheet` and cron parser.
- Produces: `schedule_editor::CronSheet(title: String, current: Option<Schedule>, allow_never: bool, on_save: EventHandler<Option<String>>, on_close: EventHandler<()>) -> Element` and `schedule_rows(schedule: Schedule, on: bool, allow_never: bool) -> Vec<SettingRow>`.

- [ ] **Step 1: Write `never_is_explicit_policy`**

Start from the existing cadence tests in the dedicated test child of `src/views/scheduler.rs`. Transfer the new case with its subject. Build both row sets with a leading non-cadence row. Choose Never in Recipes, cancel Scheduler and save one supported cadence in Scheduler.

```rust
assert!(recipe_labels.contains(&"Never"));
assert!(!job_labels.contains(&"Never"));
assert_eq!((recipe_removals, cancelled_writes, job_updates), (1, 0, 1));
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one never_is_explicit_policy` and `cargo test --locked -p goose-mobile --bin goose-mobile cadence`.

Expected — Existing cadence and cancel checks pass. Removing the first item positionally fails the reordered fixture.

- [ ] **Step 3: Move the sheet and rows together**

Build Never only when allow_never is true. Pass true for Recipes and false for an existing scheduled job. Remove first-row removal. Keep the two save callbacks independent and reject unsupported cron edits as before.

- [ ] **Step 4: Verify the result**

Run `cargo test --locked -p goose-mobile --bin goose-mobile`

Expected — No cross-feature imports for the editor. Never, cancel and save counts match, including after row reordering.

- [ ] **Step 5: Commit the reviewed change**

```bash
git add -- src/views/schedule_editor.rs src/views/schedule_editor/tests.rs src/views/mod.rs src/views/recipes.rs src/views/scheduler.rs src/recipes.rs src/scheduler.rs
git add -- docs/gallery-states.json docs/style-gallery.html
git commit -m "share schedule controls and make removal availability explicit"
```

### Task 3: Use the active backend for navigation and row actions

**Coverage** · ORG-12 · IOS-01 · CODE-03 · CROSS-07

**Files:**
- Create: `src/views/chrome/row_tests.rs`
- Modify: `src/views/mod.rs`, `src/views/chrome.rs`, `src/views/code/list.rs`, `src/views/code/mod.rs`, `src/views/sessions.rs`
- Test: `src/views/chrome/row_tests.rs`

**Interfaces:**
- Consumes: Existing `ConnState`, `TopBar`, `RowFace`, `RowAction` and `ListRow`.
- Produces: `ConnBadge(state: ConnState) -> Element`. Replace TopBar’s `conn: bool` with optional `connection: Option<ConnState>`. Give ListRow an optional `accessory: Option<Element>` for approval controls, preserve other props.

- [ ] **Step 1: Write `approving_a_row_does_not_open_it`**

Declare `#[cfg(test)] mod row_tests;` in chrome.rs. Run with only Goose connected, then only Code. Swipe and cancel, approve a background chat, tap a delete tray and finally open a normal row. Requery after every redraw.

```rust
assert_ne!(goose_badge, code_badge);
assert_eq!((approval_posts, opens_after_approval, deletes_after_cancel), (1, 0, 0));
assert_eq!(opened, ["two"]);
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one approving_a_row_does_not_open_it` and `cargo test --locked -p goose-mobile --bin goose-mobile views::chrome`.

Expected — Existing gesture and selection semantics establish the reference. A deliberately bubbled approval must open the wrong row and fail.

- [ ] **Step 3: Consolidate chrome**

Replace Code’s duplicated menu, badge and delete tray with TopBar and ListRow. Feed each badge its actual backend. Keep actions clear of the primary navigation hit area and preserve keyboard access, desktop row selection and mobile swipe.

- [ ] **Step 4: Verify the result**

Run

```bash
cargo test --locked -p goose-mobile --bin goose-mobile
node docs/audit.js both
```

Expected — Both shells display independent statuses. Tapping approval or delete never navigates. IOS-01 passes after recapture.

- [ ] **Step 5: Commit the reviewed change**

```bash
git add -- src/views/chrome/row_tests.rs src/views/mod.rs src/views/chrome.rs src/views/code/list.rs src/views/code/mod.rs src/views/sessions.rs
git add -- docs/gallery-states.json docs/style-gallery.html
git commit -m "reuse navigation and row actions with explicit connection state"
```

### Task 4: Extract composer interactions after both backends stabilize

**Coverage** · ORG-13 · CX-10 · IOS-02 · IOS-03 · IOS-05

**Files:**
- Create: `src/views/composer.rs`, `src/views/composer/tests.rs`
- Modify: `src/views/mod.rs`, `src/views/chat.rs`, `src/views/code/chat.rs`, `src/views/settings.rs`, `src/viewport.rs`
- Test: `src/views/composer/tests.rs`

**Interfaces:**
- Consumes: Draft and tray signals owned by each feature, `AttachTarget`, existing viewport hooks, Send and Stop actions.
- Produces: `Composer(draft: Signal<String>, tray: Signal<Vec<PendingAttachment>>, target: AttachTarget, ready: bool, running: bool, on_send: EventHandler<()>, on_stop: EventHandler<()>, children: Element) -> Element`. Backend owns success and recovery.

- [ ] **Step 1: Write `composer_preserves_input_and_focus`**

Start with an independent `src/views/composer/tests.rs` test module loaded from views/mod.rs by test-only path, then mount the shared component through the same driver. For Goose and Code type multiline text, Shift+Enter, Enter, send a photo only, try when unavailable and stop while streaming. Compare draft, focus, scroll and captured sends.

```rust
assert_eq!((shift_enter_sends, enter_sends, photo_only_sends), (0, 1, 1));
assert_eq!(blocked_draft, "keep me");
assert_eq!(stops, 1);
assert!(focus_retained && history_position_retained);
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one composer_preserves_input_and_focus` and `cargo test --locked -p goose-mobile --bin goose-mobile composer`.

Expected — Record existing focus and counts on each app. An unavailable send must leave its draft untouched.

- [ ] **Step 3: Separate decisions first**

Extract settings validation, readiness and Code action visibility from markup using current decision inputs. Leave Dioxus hooks at their mounted owner. Keep model and agent chips and send semantics backend-specific.

- [ ] **Step 4: Share common controls**

Move typing, attachment interaction, scroll, keyboard handling and Send or Stop button markup into composer.rs. Migrate Goose first then Code. Avoid remounting input on keystroke or stream update. Keep viewport listeners singular.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-mobile --bin goose-mobile
node docs/measure-composer.js
node docs/measure-scroll-bottom.js
```

Expected — The new case and original keyboard and picker journeys pass. Compare each width and text size with the pinned sweep. Require a clean result against a clean reference, otherwise report surviving classified problems and block any new, worsened or unexplained ones. Verify scroll and input position during a real iPhone keyboard transition.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/views/composer.rs src/views/composer/tests.rs src/views/mod.rs src/views/chat.rs src/views/code/chat.rs src/views/settings.rs src/viewport.rs
git add -- docs/gallery-states.json docs/style-gallery.html
git commit -m "share composer interactions while preserving feature ownership"
```

### Task 5: Keep desktop working while simplifying the shell

**Coverage** · CX-06 · CX-10 · NAME-21

**Files:**
- Create: `src/shell/desktop/home/board.rs`, `src/shell/desktop/home/composition.rs`, `src/shell/desktop/home/schedule.rs`
- Modify: `src/shell/desktop/home.rs`, `src/shell/desktop/mod.rs`, `src/shell/desktop/inspector.rs`, `assets/desktop/97-home-code.css`, `assets/desktop/40-home-chat.css`
- Test: `src/shell/desktop/home/tests`

**Interfaces:**
- Consumes: Existing `Plane`, `BoardFilter`, inspector inputs and protected first-send coverage.
- Produces: Preserve `code_board(ctx: &AppCtx, now: i64, filter: BoardFilter) -> Vec<RepoGroup>`, `compose_chips(ctx: &AppCtx, plane: Plane, picked: Option<&str>) -> Vec<Chip>`, `Inspector(plane: Plane, on_subject: bool) -> Element` and `band_after(ctx: &AppCtx, plane: Plane) -> Option<String>`.

- [ ] **Step 1: Run `desktop_home_preserves_both_backends`**

Use captured board ordering and chip choices for each plane, test shortcuts, disconnected states and draft restoration. Confirm only the selected plane submits.

```bash
cargo test --locked -p goose-mobile --bin goose-mobile shell::desktop::
python3 scripts/test-inventory.py one first_send_keeps_the_created_session
node docs/audit.js both
```

- [ ] **Step 2: Check the starting behavior**

Run `cargo test --locked -p goose-mobile --bin goose-mobile shell::desktop::`

Expected — Record ordered group keys, chip labels and available counts. No fabricated server values.

- [ ] **Step 3: Split desktop decisions**

Move board grouping and sorting, schedule summaries and composition choices into the named children. Keep stateful HomeCompose hooks mounted. Separate selection and connected counts from inspector and band rendering.

- [ ] **Step 4: Rename desktop internals**

Use Tree.diffstat and permission_title, .tree-permission-title, Sched.schedule_summary and other_active_job_count. Update producers, selectors and the actual desktop captures together. Retain “in development” in public material.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-mobile --bin goose-mobile
node docs/audit.js both
```

Expected — Existing desktop suite, first-send test and shell grid pass. Device regression checks still pass for shared styles.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/shell/desktop/home/board.rs src/shell/desktop/home/composition.rs src/shell/desktop/home/schedule.rs src/shell/desktop/home.rs src/shell/desktop/mod.rs src/shell/desktop/inspector.rs assets/desktop/97-home-code.css assets/desktop/40-home-chat.css src/shell/desktop/home/tests
git add -- docs/gallery-states.json docs/style-gallery.html
git commit -m "simplify desktop decisions and preserve shared actions"
```

### Task 6: Finish vocabulary, source and stylesheet consistency

**Coverage** · NAME-19 · NAME-20 · NAME-22 · CLEAN-14

**Files:**
- Create: `src/platform_copy.rs`, `src/desktop_style_coverage.rs`, `src/external_links.rs`, `docs/measure-pull-to-refresh.js`, `src/external_links/tests.rs`
- Modify: `src/main.rs`, `src/voice.rs`, `src/inherit.rs`, `src/external.rs`, `src/views/code/new.rs`, `docs/measure-ptr.js`, `docs/measure-scroll-bottom.js`, `docs/audit.js`, `assets/shared.css`, `assets/desktop/70-overrides.css`, `assets/desktop/80-measure.css`, `CONTEXT.md`, `AGENTS.md`, `src/external/tests.rs`
- Test: `src/selfscan/tests.rs`

**Interfaces:**
- Consumes: Original names and corresponding source references, style selectors, generated captures, project guide and `CONTEXT.md`.
- Produces: Keep `is_web_url(url: &str) -> bool` and `open_external(url: &str)` in external_links.rs. New form selectors .new-code-chat and .new-code-chat-field remain distinct from .composer.

- [ ] **Step 1: Check `new_names_preserve_rendered_states`**

Record original production classes and sorted gallery keys. After each rename run the following with live recaptures. Check that intentional class substitutions are the only differences.

```bash
node docs/measure-pull-to-refresh.js
node docs/measure-scroll-bottom.js
node docs/audit.js both
```

- [ ] **Step 2: Check the starting behavior**

Run `git grep -n -E "measure-ptr|tree-say|[.]compose([^a-zA-Z-]|$)|mod (voice|inherit|external)" -- src assets docs/*.js`

Expected — Locate each current use, including dynamic names, exports, selectors and class inventories.

- [ ] **Step 3: Rename by responsibility**

Move voice, inherit and external to the new filenames, including any private test children. Update module declarations, source checks and citations. Rename measure-ptr and migrate look and act to readScrollState(page) and performScrollAction(page, action) in the scroll script. Preserve the three viewport extraction hooks.

- [ ] **Step 4: Verify naming as a whole**

Apply approved form selectors consistently across both shells, captures and scripts. Search all 23 NAME IDs for remaining old spellings and list justified external exceptions. Recheck serialization fixtures, public imports, gallery keys and accessible names. Keep CONTEXT as the single vocabulary.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked --workspace
node docs/audit.js both
```

Expected — Step 1 passes, old names remain only in documented compatibility or historical contexts, and CSS order agrees in Rust, JS and Python.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/platform_copy.rs src/desktop_style_coverage.rs src/external_links.rs docs/measure-pull-to-refresh.js src/external_links/tests.rs src/main.rs src/voice.rs src/inherit.rs src/external.rs src/views/code/new.rs docs/measure-ptr.js docs/measure-scroll-bottom.js docs/audit.js assets/shared.css assets/desktop/70-overrides.css assets/desktop/80-measure.css CONTEXT.md AGENTS.md src/external/tests.rs src/selfscan/tests.rs
git add -- docs/gallery-states.json docs/style-gallery.html
git commit -m "finish source and presentation naming consistently"
```

### Task 7: Publish advisory replay benchmarks

**Coverage** · PERF-02 · [Performance history and automation](../../review-findings.md#performance-history-and-automation)

**Files:**
- Create: `.github/workflows/replay-benchmark.yml`, `crates/mock-goose-server/examples/replay_bench.rs`, `scripts/tests/test_replay_report.py`
- Modify: `scripts/compare-performance.py`, `docs/refactor/performance.md`
- Test: `scripts/tests/test_replay_report.py`, `crates/mock-goose-server/tests/workload.rs`

**Interfaces:**
- Consumes: [Phase 3 fixtures and sample schema](2026-12-12-protected-baselines.md#task-4-provide-repeatable-mock-workloads), `AcpClient::session_load(&self, session_id: &str, cwd: &str) -> Result<Value, AcpError>` and the event receiver. Use a dedicated stable Linux x86_64 machine. Keep the signed iPhone suite on demand on the Mac.
- Produces: `replay_bench --controller URL --revision SHA --output PATH` emits [Phase 3 Task 6](2026-12-12-protected-baselines.md#task-6-implement-workload-measurements-and-comparison) JSONL with profile `client-replay`, interval `load_to_decoded_history` and unit `ms`. `compare-performance.py --profile client-replay REF NEW` checks only the three client workloads. Never combine this with iOS display times or private Goose data.

- [ ] **Step 1: Write `test_replay_report_rejects_wrong_hardware`**

Feed two valid sets, a fast partial replay, a changed runner image and a signed iOS input. Require all three sizes, count failures independently and reject cross-profile comparisons.

```python
self.assertEqual(report["item_counts"], [50, 200, 600])
self.assertEqual(report["failures"], 1)
self.assertEqual(changed_runner["status"], "incomparable")
self.assertEqual(ios_input["status"], "incomparable")
```

- [ ] **Step 2: Verify mixing is detected**

Run `python3 -m unittest discover -s scripts/tests -p test_replay_report.py`. Expected — An unguarded comparison fails the mixed-machine or mixed-method assertion. Start with the existing comparator and then add the profile-specific checks. Define the three expected groups directly in the advisory profile. Leave the frozen iOS manifest unchanged.

- [ ] **Step 3: Measure public client replay**

For each size, reset the fixture per invocation including warm-up, then connect and resolve the seeded ID outside timing. Start a monotonic timer before session/load. Drain the event receiver concurrently. Stop only after the successful reply and final expected update. Fail on timeout, wrong order or content digest. Report ten samples per set in two sets, with immutable run IDs. Keep generator work and startup out of timing.

- [ ] **Step 4: Schedule the advisory job**

Trigger weekly on the trusted default branch and by manual dispatch on that branch. Use a dedicated runner label `goose-replay` with one job at a time, read-only contents access, no secrets and no untrusted pull request execution. Capture image digest, CPU, OS, power profile and toolchain. Choose the last successful compatible artifact. Publish the first valid set as a reference if none exists. Publish the sanitized JSONL and comparison as artifacts named by commit, fixture digest, machine key, build and run ID. Retain history by commit. Keep latency thresholds advisory. Report absent hardware as Unrun.

- [ ] **Step 5: Verify on the same machine**

Start the [Phase 3 controller](2026-12-12-protected-baselines.md#task-4-provide-repeatable-mock-workloads) after `cargo build --locked --release -p mock-goose-server -p mock-opencode-server` with `--bin-dir target/release`. Exercise the workflow’s commands locally on two separate fresh sets. Set PREVIOUS to the first artifact before comparing the second.

```bash
python3 -m unittest discover -s scripts/tests -p test_replay_report.py
cargo test --locked -p mock-goose-server --test workload
cargo run --locked --release -p mock-goose-server --example replay_bench -- --controller http://127.0.0.1:4385 --revision "$(git rev-parse HEAD)" --output "$RUN_DIR/current.jsonl"
python3 scripts/compare-performance.py --profile client-replay "$PREVIOUS" "$RUN_DIR/current.jsonl"
```

Expected — The report lists median, variation, failures and signed absolute and percentage changes at all three sizes. Confirm a scheduled or dispatched run produces downloadable sanitized artifacts before claiming automation. Keep functional failures visible regardless of timing.

- [ ] **Step 6: Commit the advisory job**

```bash
git add -- .github/workflows/replay-benchmark.yml crates/mock-goose-server/examples/replay_bench.rs scripts/tests/test_replay_report.py scripts/compare-performance.py docs/refactor/performance.md
git commit -m "publish advisory mock replay measurements from stable hardware"
```

### Task 8: Prove CI parity and require full-lint

**Coverage** · LINT-01 · LINT-02 · LINT-03 · LINT-04 · LINT-05 · TEST-04

**Files:**
- Create: `gates`, `.github/workflows/full-lint.yml`, `.github/workflows/full-lint-mutation.yml`
- Modify: `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`, `.github/workflows/ci.yml`, `AGENTS.md`, `docs/refactor/lint.md`
- Test: `.github/workflows/secret-scan.yml`, `scripts/tests/test_check_baseline.py`

**Interfaces:**
- Consumes: Reviewed advisory configuration and recorded gate failures from the cleanup plan, passing protected manifest and historical CI outputs.
- Produces: One reviewed upstream SHA in gates and both workflows. Standard job with `apt-packages: "libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev"`. Scheduled mutation job with equivalent native dependencies. Keep `8b2d924b2381f85a6477b34df284528cc8d1b5c3` unless a separately reviewed upstream fix replaces it.

- [ ] **Step 1: Check `clean_checkout_lint_parity`**

Use the prepared disposable trial from Phase 5 for the first run, then the clean configured runner in Step 6. Execute the commands below individually. Record each threshold, scheduled runner duration, installed packages, status check name and whether the original protection remains. Omit a native package in a disposable runner image and require a failed prerequisite check before mutation starts.

```bash
dpkg-query -W libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev
./gates tools
./gates sync-check file-length cognitive
./gates --serial
./gates tools mutation
./gates mutation
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/check-baseline.py verify`

Expected — The unchanged baseline must pass before landing any configuration. Unresolved upstream false positives block enforcement.

- [ ] **Step 3: Land reviewed tooling separately**

Reproduce the pinned trial. Review every generated path and preserve the workspace and documentation policies, toolchain and scoped exceptions. Fix each remaining coverage, duplication, formatting or policy failure in a small independently checked commit. Keep dependency changes separate. Verify the real token and synthetic marker pair from the trial.

- [ ] **Step 4: Prove the scheduled job**

Check whether the pinned reusable mutation workflow exposes packages. If absent, use a repository scheduled job installing the same native packages before the mutation commands. Verify the 60-minute budget and at least 85% mutation. A missing package or timeout is a failed run.

- [ ] **Step 5: Switch required checks after parity**

Compare clean-checkout outputs to the existing jobs. Keep coverage upload, history secret scan, iOS compile, Android verification, gallery, test layout and protected comparisons. Preserve the separate advisory replay job. Document exact required statuses and use the authorized repository settings workflow only once parity is green. Leave existing protections in place if settings access is unavailable.

- [ ] **Step 6: Verify the result**

Run

```bash
python3 scripts/check-baseline.py verify
./gates --serial
```

Expected — All Step 1 gates pass, each coverage dimension reaches 95%, and a deliberate test-layout violation still fails. Confirm the required statuses with a fresh run. Record any blocked external configuration.

- [ ] **Step 7: Commit the reviewed change**

```bash
git add -- gates .github/workflows/full-lint.yml .github/workflows/full-lint-mutation.yml Cargo.toml rust-toolchain.toml clippy.toml .github/workflows/ci.yml AGENTS.md docs/refactor/lint.md
git commit -m "adopt pinned full-lint checks with platform and coverage parity"
```

## Exit

A fresh checkout runs the pinned checks and original coverage protections. Require the nightly evidence separately. The frozen scenarios, signed phone cases, visual checks and desktop smoke checks pass. Preserve explicit unrun records for unavailable hardware and block any dependent claims.
