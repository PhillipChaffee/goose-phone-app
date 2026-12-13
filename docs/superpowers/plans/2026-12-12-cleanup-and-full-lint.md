# Codebase Cleanup and Advisory Linting Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Cut verified dead material and quantify the remaining work for full-lint.

**Architecture:** Preserve working constraints before deleting historical material. Separate removal batches from the disposable full-lint trial and keep the existing checks authoritative.

**Tech Stack:** Rust 1.98.0, Dioxus 0.7.10, Git, Python 3, Playwright, full-lint.

**Spec:** [Goose Mobile review findings](../../review-findings.md#cleanup) at source revision `0641583`, [vocabulary](../../../CONTEXT.md) and [project guide](../../../AGENTS.md). Read these alongside this plan.

## Global Constraints

- Goose is primary for now. iOS comes first. Code must work independently. Retain Android compatibility and the desktop shell in development.
- The project owner decides what to simplify or remove. Keep undecided features and coverage. Follow `CONTEXT.md` for names and preserve wire and storage keys.
- Keep test bodies and fixtures in dedicated files. Use synthetic data. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks.
- Preserve `missing_docs`, public contracts, the empty `desktop` feature and both shells. Never edit generated gallery HTML by hand.
- Trial full-lint at `8b2d924b2381f85a6477b34df284528cc8d1b5c3`. Use a disposable Linux x86_64 checkout for the installer.

## Review Focus

- **F1 · Task 1.** A proposal or public field without an app reader may still be needed downstream.
- **F2 · Task 2.** Historical research may contain the only surviving permission contract.
- **F3 · Task 4.** Dynamically generated CSS classes must keep their declarations.
- **F4 · Task 5.** Comment-like text in embedded JS, URLs and raw literals must survive.
- **F5 · Task 7.** The real extension key TODOIST_API_KEY must stay intact while genuine task markers fail.

---

[Sequence and common checks](2026-12-12-goose-mobile-refactor.md) · **Entry.** Phases 4–5. Requires the passing freeze and reference measurements. Keep unrelated owner decisions out of the critical path.

## File map

- `docs/refactor/decisions.md` records conditional work. `README.md`, `docs/index.html`, `AGENTS.md`, `CONTEXT.md` and retained guides carry active constraints.
- `src/`, `assets/` and the app and client manifests contain confirmed removals. `scripts/` and the crate examples contain operational tooling to assess.
- `docs/refactor/lint.md` records gate evidence. Trial `gates`, lint configuration and workflows stay in the disposable checkout until enforcement.

### Batch rules

Apply the [common checks](2026-12-12-goose-mobile-refactor.md) to every batch. Run shell assertions from the root in a disposable clean checkout. Use `git add -p` for mixed files. Stage a removed path with `git add -u -- PATH` if needed. Keep source citations in historical findings resolvable at `0641583` and refresh live references after each move.

## Tasks

### Task 1: Isolate decisions that require the owner

**Coverage** · DEAD-02 · CLEAN-15 · CLEAN-16 · CLEAN-17 · CLEAN-18 · CLEAN-19

**Files:**
- Create: `docs/refactor/decisions.md`
- Test: `docs/refactor/decisions.md`

**Interfaces:**
- Consumes: Public fields and methods in both clients, `src/diff.rs`, `docs/push-notifications.md` and associated tests.
- Produces: One record per candidate with current consumers, consequence, alternatives, owner decision, evidence and affected IDs. Default status **Open, preserve**.

- [ ] **Step 1: Check `open_decisions_keep_their_contracts`**

Check every row exists. Exercise decoding with missing, malformed and extra fields, using existing client and diff tests.

```bash
for id in DEAD-02 CLEAN-15 CLEAN-16 CLEAN-17 CLEAN-18 CLEAN-19
do
  grep -F "$id" docs/refactor/decisions.md || exit 1
done
```

- [ ] **Step 2: Check the starting behavior**

Run `git status --short`

Expected — Confirm no unrelated changes to the APIs under consideration.

- [ ] **Step 3: Record separate choices**

Cover BranchRef.is_default and default_branch, explicit container wake and stop, recipes_encode and extensions_available separately, tool locations and initialization metadata separately, old-side diff numbering and the push proposal. Include any unresolved scope identity and UI-copy choices. Retain contracts, tests and proposal by default. Record external consumers or uncertainty. Schedule approved changes outside pure refactors.

- [ ] **Step 4: Verify the result**

Run

```bash
cargo test --locked --workspace
git diff --check
```

Expected — Step 1 finds each ID. Git diff for this commit contains only the decision record.

- [ ] **Step 5: Commit the reviewed change**

```bash
git add -- docs/refactor/decisions.md
git commit -m "track optional removals without changing product behavior"
```

### Task 2: Consolidate guides and remove obsolete research

**Coverage** · DEAD-07 · DEAD-08 · DEAD-09 · CLEAN-05 · CLEAN-06 · CLEAN-07 · CLEAN-08

**Files:**
- Modify: `README.md`, `AGENTS.md`, `CONTEXT.md`, `docs/index.html`, `docs/design.md`, `docs/permission-durability.md`, `docs/where-state-lives.md`, `docs/agents`, `docs/approval-modes.md`, `docs/desktop-roadmap.md`, `docs/shared-artifacts.md`, `docs/code-plane-library.md`, `docs/corrected-findings.md`, `docs/review-findings.md`, `src/citations.rs`, `src/state.rs`, `src/views/chat.rs`
- Test: `docs/iphone-setup.md`

**Interfaces:**
- Consumes: Current navigation registry, [obsolete file list](../../review-findings.md#obsolete-files-and-references), legacy fixtures and verified private setup constraints.
- Produces: One active vocabulary, one permission guide, one storage ownership table and a phone-first public entry point.

- [ ] **Step 1: Check `active_guides_resolve`**

Check active references separately from historical evidence. Use the search below as a failure check while old links exist.

```bash
rg -n 'docs/agents/|approval-modes\.md|desktop-roadmap\.md|shared-artifacts\.md|corrected-findings\.md|code-plane-library\.md|CLAUDE\.md' README.md AGENTS.md CONTEXT.md docs/design.md docs/permission-durability.md docs/where-state-lives.md src scripts
```

- [ ] **Step 2: Check the starting behavior**

Run `rg -n "docs/agents/" AGENTS.md`

Expected — Old instructions point into docs/agents.

- [ ] **Step 3: Preserve contracts**

Read sections 4–6 and 8 of corrected-findings with its two companion reports. Migrate unique server/version constraints, unresolved questions, verified reproduction steps and approval mode semantics. Preserve build exceptions in design or AGENTS. Document settings, code_cache, inspector_open, lost_asks, server history, ephemeral credentials and drafts by owner, write and recovery.

- [ ] **Step 4: Publish phone-first guidance**

Lead with iPhone and private Goose. Explain optional Code and Android, seven destinations, shipped attachments and rename, all five packages and the actual workspace coverage command. Mention desktop briefly as “in development”. Link CONTEXT from the main guide. Preserve Dynamic Type, platform exceptions, visual checks and capture commands.

- [ ] **Step 5: Retire superseded material**

Remove the obsolete Agent skills section and three docs/agents files. Remove the three linked reports together, approval-modes after merging and desktop-roadmap after migration. Redirect active references and replace historical links with revision-qualified references. Keep implementation and Goose Skills intact.

- [ ] **Step 6: Verify the result**

Run

```bash
git diff --check
python3 scripts/check-baseline.py verify
```

Expected — Step 1 returns no active hits. Check links and run the PHONE setup walkthrough plus CORE-05, CORE-07, CORE-08, IOS-06 and CROSS-05. Loss dismissal never grants permission.

- [ ] **Step 7: Commit the reviewed change**

```bash
git add -- README.md AGENTS.md CONTEXT.md docs/index.html docs/design.md docs/permission-durability.md docs/where-state-lives.md docs/agents docs/approval-modes.md docs/desktop-roadmap.md docs/shared-artifacts.md docs/code-plane-library.md docs/corrected-findings.md docs/review-findings.md src/citations.rs src/state.rs src/views/chat.rs docs/iphone-setup.md
git commit -m "consolidate iPhone setup and preserve live contracts from retired guides"
```

### Task 3: Retire unreachable draft transfer and redundant declarations

**Coverage** · DEAD-01 · DEAD-05a · DEAD-05b · DEAD-06

**Files:**
- Modify: `src/state.rs`, `src/serverkit.rs`, `src/recipes.rs`, `src/scheduler.rs`, `src/code.rs`, `src/views/code.rs`, `src/shell/desktop/home.rs`, `src/voice.rs`, `Cargo.toml`, `crates/goose-acp-client/Cargo.toml`, `docs/refactor/test-moves.tsv`, `src/state/tests`, `src/recipes/tests`, `src/scheduler/tests`
- Test: `src/views/code/tests`, `src/voice.rs`

**Interfaces:**
- Consumes: Protected `new_code_chat_reopens_blank`, real New screen reopen, desktop Home submit, the source scanner and separate Cargo package builds.
- Produces: Keep `new_where`, `new_attachments` and `code_draft`. Use local `let mut task = use_signal(String::new);` in the new Code chat form.

- [ ] **Step 1: Rerun the protected `new_code_chat_reopens_blank` case unchanged**

Before cutting, type and submit, open the form again, then check an independently submitted desktop task. Use the previously protected UI test for these outcomes.

```rust
assert_eq!(reopened_task, "");
assert_eq!(desktop_prompt_count, 1);
assert_eq!(submitted_files, ["a.txt"]);
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one new_code_chat_reopens_blank`

Expected — Real flows must already pass. The synthetic carried-task unit test is the only writer of new_task.

- [ ] **Step 3: Remove the unused state**

Locate the moved initializers with `rg -n 'new_task|the_new_screen_opens_with_the_task_the_home_screen_carried' src`. Remove those and the artificial private test only. Record retirement and its protected replacement. Keep all other form state.

- [ ] **Step 4: Simplify the wording check**

Remove ADDRESSING_A_PHONE, covers and empty exception bookkeeping. Assert empty sightings with file, line and wording. Check a shared violation fails and mobile-only copy passes.

- [ ] **Step 5: Trim dependency declarations separately**

Remove regular app futures-util only, preserving dev sink. In the ACP dev table remove redundant tokio-tungstenite, futures-util and serde_json. Keep regular features and dev tokio full. Test each package separately to catch feature unification.

- [ ] **Step 6: Verify the result**

Run

```bash
cargo build --locked -p goose-mobile
cargo test --locked -p goose-acp-client
cargo test --locked -p goose-mobile --bin goose-mobile
python3 scripts/check-baseline.py verify
```

Expected — No new_task references. App and client build and the frozen journeys remain unchanged.

- [ ] **Step 7: Commit the reviewed change**

```bash
git add -- src/state.rs src/serverkit.rs src/recipes.rs src/scheduler.rs src/code.rs src/views/code.rs src/shell/desktop/home.rs src/voice.rs Cargo.toml crates/goose-acp-client/Cargo.toml docs/refactor/test-moves.tsv src/state/tests src/recipes/tests src/scheduler/tests src/views/code/tests
git commit -m "remove obsolete draft transfer and redundant declarations"
```

### Task 4: Remove unused icon arms and style tokens

**Coverage** · DEAD-03 · DEAD-04a · DEAD-04b · CLEAN-14

**Files:**
- Modify: `src/icons.rs`, `assets/shared.css`, `assets/desktop/00-tokens.css`
- Test: `src/icons/tests.rs`, `src/views/chrome/tests.rs`

**Interfaces:**
- Consumes: `path_for(name: &str) -> Option<&str>`, RowFace and the two-shell gallery.
- Produces: Resolve every rendered icon and preserve known dynamic tool classes, adjacent grouped selectors and declarations.

- [ ] **Step 1: Write `every_rendered_icon_resolves`**

Collect shared, desktop and mobile names from production call sites and dynamic inputs. Replace the brittle >40 threshold. Verify unknown names remain empty.

```rust
assert!(!rendered_names.is_empty());
assert!(rendered_names.iter().all(|name| path_for(name).is_some()));
assert!(path_for("not-an-icon").is_none());
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 scripts/test-inventory.py one every_rendered_icon_resolves` and `cargo test --locked -p goose-mobile --bin goose-mobile icons::`.

Expected — A known missing icon must fail the replacement check even when the inventory is large.

- [ ] **Step 3: Trim verified icons**

Change the two ordinary row fixtures to `RowFace::plain("Rename", "pencil")`. Remove only refresh, home, cloud and archive after rechecking uses. Preserve destructive styling.

- [ ] **Step 4: Trim CSS independently**

Remove .session-snippet, .glass, .list-actions and its last-child variant, --bg-disabled, --text-disabled, --lh-2xl and --shell-gap. Check CSS, JS, inline styles and all themes. Retain visual tools, fonts and licenses, generated JSON and HTML in docs.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked -p goose-mobile --bin goose-mobile icons::
node docs/audit.js both
```

Expected — No changed disabled-control appearance, spacing or typography. Audit and both shell checks pass with the same capture keys.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- src/icons.rs assets/shared.css assets/desktop/00-tokens.css src/icons/tests.rs src/views/chrome/tests.rs
git commit -m "remove unreferenced icon and style definitions"
```

### Task 5: Strip commentary without changing executable text

**Coverage** · CLEAN-01 · CLEAN-02 · CLEAN-03 · CLEAN-04

**Files:**
- Modify: `AGENTS.md`, `src/citations.rs`, `src/state.rs`, `src/views/code.rs`, `src/shell/desktop/home.rs`, `assets/shared.css`, `assets/desktop`, `docs/audit.js`
- Test: `src/selfscan/tests.rs`

**Interfaces:**
- Consumes: Source scanner fixtures, rustdoc gates and existing visual measurement scripts.
- Produces: Short comment policy in AGENTS and unchanged public docs contracts, examples, directives, raw strings, JS and CSS token boundaries.

- [ ] **Step 1: Run `embedded_source_stays_executable`**

Use the pinned [visual reference](2026-12-12-goose-mobile-refactor.md#task-4-establish-the-visual-reference) and record each script’s exit status independently. Check extraction and the measured rendered controls. Run `node docs/measure-ptr.js` under its new name `node docs/measure-pull-to-refresh.js` after Phase 9. Compare fixtures with escaped literals, URLs, CSS separators and JS comments inside Rust raw strings.

```bash
node --check docs/audit.js
node docs/measure-scroll-bottom.js
node docs/measure-composer.js
node docs/measure-ptr.js
```

- [ ] **Step 2: Check the starting behavior**

Run `cargo test --locked -p goose-mobile --bin goose-mobile selfscan`

Expected — Source-reader fixtures pass before any deletion. Preserve a copy of baseline measurements.

- [ ] **Step 3: Replace obsolete policy**

Prefer clear names and small functions. Remove issue narratives, repeated signatures, banners, commented-out implementations and measurement diaries. Keep brief safety or protocol constraints that code cannot express, required API docs, license notices, shebangs and tool directives. Shrink ANOTHER_REPO and DELIBERATELY_GONE when references vanish.

- [ ] **Step 4: Repeat by language and file**

Use `git ls-files '*.rs' '*.css' '*.js' '*.py' '*.sh' '*.toml' '*.yml'`. Start with files above and repeat one syntax-aware batch per remaining source family, including mocks and tests outside the protected manifest. Skip generated data and protected cases. Preserve TRANSCRIPT_BOTTOM, pin_script and jump_script extraction. Re-run common checks per batch.

- [ ] **Step 5: Verify the result**

Run

```bash
cargo test --locked --workspace
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps
node docs/audit.js both
```

Expected — All Step 1 scripts still execute. Require zero new or worsened composer failures and preserve any previously classified failure status. No broken public docs or changed behavior. Only intentional prose changes in the current file group are staged.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- AGENTS.md src/citations.rs src/state.rs src/views/code.rs src/shell/desktop/home.rs assets/shared.css assets/desktop docs/audit.js src/selfscan/tests.rs
git commit -m "remove redundant commentary while preserving executable contracts"
```

### Task 6: Keep distinct diagnostics and remove launcher assumptions

**Coverage** · CLEAN-12 · CLEAN-13a · CLEAN-13b · CX-09

**Files:**
- Create: `docs/refactor/diagnostics.md`, `scripts/tests/test_saved_settings.py`, `crates/goose-acp-client/examples/goose_smoke.rs`, `crates/opencode-client/examples/code_smoke.rs`
- Modify: `scripts/serve-real.sh`, `scripts/read-saved-settings.py`, `crates/goose-acp-client/examples/perm_loss.rs`, `crates/opencode-client/examples/sse_probe.rs`, `scripts/verify/permission-loss-experiment.sh`, `scripts/verify/side-effect-experiment.sh`, `crates/goose-acp-client/examples/smoke.rs`, `crates/opencode-client/examples/smoke.rs`
- Test: `scripts/tests/test_saved_settings.py`

**Interfaces:**
- Consumes: Current Mac Keychain lookup, saved-settings reader and mock permission and event-stream diagnostics.
- Produces: Keep existing launcher arguments and `BRAIN_HOST`. Document configurable host, working directory, independent Code endpoint, saved values and fresh-start precedence. Retain probes without proved replacements.

- [ ] **Step 1: Write `test_saved_settings_never_export_credentials`**

Feed a temporary settings fixture through the reader with synthetic values and a stubbed launcher. Record variable names and sanitized output only. Check saved and fresh startup on Mac.

```python
self.assertNotIn("mock-secret", output)
self.assertNotIn("mock-code-secret", output)
self.assertNotEqual(goose_url, code_url)
```

- [ ] **Step 2: Check the starting behavior**

Run `python3 -m unittest discover -s scripts/tests -p test_saved_settings.py`

Expected — An accidental credential export fails. Preserve keychain, pin and saved-setting precedence.

- [ ] **Step 3: Separate configuration from machine defaults**

Retain pin checking, Keychain lookup and the reader while used. Use stub processes for tests. Compare permission interruption and side-effect counters with mock tests and SSE order, reconnect and timing with stream tests. Split complex scenario setup from observation in retained examples. Keep any unique diagnostic. Do not run destructive probes against a live host.

- [ ] **Step 4: Resolve the example collision separately**

If workspace builds still warn, rename `crates/goose-acp-client/examples/smoke.rs` to `goose_smoke.rs` and `crates/opencode-client/examples/smoke.rs` to `code_smoke.rs` in their current directories. Update example commands and references together in a separate commit. Update `docs/refactor/mock-compatibility.md` and rerun the no-prompt smoke pair with the new name. Stage the affected references plus the four example paths with `git add -- crates/goose-acp-client/examples/{smoke,goose_smoke}.rs crates/opencode-client/examples/{smoke,code_smoke}.rs` and commit with `git commit -m "distinguish the client smoke examples"` after building both examples.

- [ ] **Step 5: Verify the result**

Run

```bash
python3 -m unittest discover -s scripts/tests -p test_saved_settings.py
bash -n scripts/serve-real.sh
cargo build --locked --workspace --examples
```

Expected — No credential output, both launches behave as recorded and both client example binaries build without a collision. Record distinct evidence for every retained probe.

- [ ] **Step 6: Commit the reviewed change**

```bash
git add -- docs/refactor/diagnostics.md scripts/tests/test_saved_settings.py scripts/serve-real.sh scripts/read-saved-settings.py
git add -p -- crates/goose-acp-client/examples/perm_loss.rs crates/opencode-client/examples/sse_probe.rs scripts/verify
git commit -m "make local launch settings reproducible and document probe coverage"
```

### Task 7: Trial pinned full-lint on the reduced tree

**Coverage** · LINT-01 · LINT-02 · LINT-03 · LINT-04

**Files:**
- Create: `docs/refactor/lint.md`
- Test: `docs/refactor/lint.md`

**Interfaces:**
- Consumes: [Pinned installation procedure](../../review-findings.md#adopting-full-lint), clean disposable Linux x86_64 checkout, Git, curl, rustup, Node/npm, Python 3, GTK, WebKitGTK and libxdo.
- Produces: `docs/refactor/lint.md` contains the full pin, runner, tool versions and per-gate exit status, file, limit, observed value, proposed correction and phase. Only the report lands here.

- [ ] **Step 1: Run `upstream_policies_are_measurable`**

These are verification commands for Step 4. Run only in the prepared disposable checkout after inspecting and invoking the installer. There, run each command and preserve each exit separately. Test the task marker policy with the real extension key and a synthetic standalone marker in separate temporary copies.

```bash
./gates tools
./gates list
./gates sync-check file-length cognitive
./gates --serial
```

- [ ] **Step 2: Check the starting behavior**

Run `git status --short`

Expected — The trial starts clean. Reference counts were 19 of 95 files over 1,000 effective lines and 31 functions above 15. Remeasure after cuts.

- [ ] **Step 3: Reconcile configuration**

Inside the trial only, follow LINT-02 exactly. Wrap existing workspace lint tables with the upstream markers before sync. Keep all five opt-ins, Rust 1.98.0, llvm-tools-preview, missing_docs, rustdoc denial and justified project exceptions. Compare clippy.toml and the five local Clippy keys to the pinned defaults.

- [ ] **Step 4: Inspect then trial the installer**

Use the LINT-03 commands from the tracker at `8b2d924b2381f85a6477b34df284528cc8d1b5c3`. Inspect the fetched file before invoking `bash "$installer" rust --ref "$pin" --github`. Review generated files, diffs and untracked paths. Run Step 1 in the trial only.

- [ ] **Step 5: Record integration blockers**

Measure 95% thresholds separately for lines, regions and functions. Record duplication, licenses, dependency rules, links, spelling, secrets, shell and workflow failures. Check the 37 original TODOIST matches against a real task marker. Seek an upstream boundary correction before repinning every consumer. Never rename TODOIST_API_KEY or silently weaken a rule.

- [ ] **Step 6: Verify the result**

Run

```bash
git status --short
git diff --check
```

Expected — The live checkout has only the advisory report. Every failing gate has a remediation task or an explicit blocker. A red trial is acceptable here and blocks enforcement later.

- [ ] **Step 7: Commit the reviewed change**

```bash
git add -- docs/refactor/lint.md
git commit -m "record full-lint trial on the reduced codebase"
```

## Exit

The reduced app passes the fixed tests and visual checks. The only open removals are documented decisions or unproved equivalences. Preserve the complete list of lint failures, command versions, timing and gate owners. Existing CI remains required.
