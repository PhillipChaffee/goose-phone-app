# Continue Goose Mobile Refactor — Functional splits

We're continuing a substantial Goose Phone App refactor from a previous Codex cloud conversation. You are taking over as the primary cloud development agent.

## Environment and repositories

The cloud environment has three repositories.

- `/workspace/goose-phone-app` — **primary repository**
- `/workspace/goose` — Goose server and upstream reference
- `/workspace/goose-mobile` — additional reference implementation

Work on [PhillipChaffee/goose-phone-app, branch refactor/mobile](https://github.com/PhillipChaffee/goose-phone-app/tree/refactor/mobile). See the [current checkpoint](results.md#current-status) and fetch any later verification reports.

Check the current checkout, preserve existing work, and fetch the latest branch before starting. Check for newer commits, particularly verification reports from the Mac worker. A fresh cloud checkout may start on `work` at an older revision of `main`. Fetch `refs/heads/refactor/mobile` explicitly if needed. Continue on `refactor/mobile`.

## Required workflow

I installed my Magic plugin containing the Superpowers skills. Verify which skills this session can access. Discover and read the available Superpowers skills, beginning with `using-superpowers`. Use `executing-plans` or `subagent-driven-development`, `test-driven-development`, `systematic-debugging`, `verification-before-completion`, and other applicable skills.

You are explicitly authorized to use subagents and parallel development where appropriate.

Follow the existing Superpowers implementation plans. Do not restart the planning process or create a competing implementation plan.

Read these files first from the working branch.

- [AGENTS.md](../../AGENTS.md)
- [CONTEXT.md](../../CONTEXT.md)
- [Review findings](../review-findings.md)
- [Superpowers master plan](../superpowers/plans/2026-12-12-goose-mobile-refactor.md)
- [Phase 3 protected baselines](../superpowers/plans/2026-12-12-protected-baselines.md)
- [Execution results](results.md)
- [Performance procedures](performance.md)
- [Mac verification requests](mac-verification-request.md)
- [Mac verification results](mac-verification-results.md)
- [Desktop removal coverage inventory](desktop-removal.md)

The master plan links to the remaining implementation plans.

## Important product decision

I have decided to completely remove the desktop application from this repository. I will handle desktop functionality separately through Herdr.

The previous cloud agent updated the master plan and all eight related implementation plans to reflect this decision. Phase 3 Task 6a covers complete desktop removal before collecting the Simulator reference and freezing the baseline. The implementation was removed in `41e18b3`. Preserve the host-side test harness and the empty Cargo feature until the phone build checks are complete.

Preserve the following capabilities.

- iOS as the first priority and Android compatibility
- Goose as the primary backend
- Independent mobile Code and OpenCode functionality
- Shared mobile functionality and all seven destinations
- Host-side Rust tests and mock servers
- Browser-based mobile layout verification
- macOS tooling required for iOS development and verification

Identify and migrate meaningful mobile coverage currently exercised through desktop tests before deleting those tests. Do not remove other functionality without discussing it with me.

## Progress at handoff

Phase 0 established the reference and inventory. Phase 1 established the test harness. Phase 2A behavioral verification passed. Phase 2B automated and Simulator verification passed, including the 36/36 installed interaction matrix. **Phase 3 has a frozen Simulator reference. The Phase 4 installed checks passed, and Phase 5 has both its [advisory gate report](lint.md) and [passing installed checks](mac-verification-results.md#phase-5-68847b5-26).** Phase 6 passed its [host, Android and iOS checks](results.md#current-status) on `4601157`. Phase 7 separated the Goose and Code chat logic, clients and Code screens. The [two installed checks passed](mac-verification-results.md#phase-7-0631a63-28) on `0631a63`. Phase 8 shared the chat controls and verified the corrected list targets in [request 30](mac-verification-results.md#phase-8-c22fff1-30). Phase 9 implementation and the Phase 10 host audits are complete. The [signed request 31 report](mac-verification-results.md#phase-9-a154aaa-31) closes the pre-release sign-off on `a154aaa`.

The milestone schedule landed at `60be329`. The [desktop removal](desktop-removal.md#mobile-only-change) and guide updates landed at `41e18b3` and `95169c9`. The [calibration checks](performance.md#fixture-definitions) at `df4908d` cover both measurement inventories. The [immutable manifest](protected.json) pins the reference to the clean mobile build verified in [request 24](mac-verification-results.md#phase-3-89b9fff-24). The v1 fixture contains Simulator intervals. Physical-device metric resolutions were deferred. The owner selected a [Simulator reference](performance.md#simulator-reference) and waived physical-device measurements. This supersedes all earlier requirements for signed iPhone measurements.

## Current Simulator policy

The [milestone policy](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#simulator-milestones) supersedes the earlier cadence. No per-task Simulator requests. At each phase boundary request the [two-method smoke](device.md#phase-boundary-smoke-check). Full runs are for baseline freeze and release only. Requests through 37 are closed. The [first release run](mac-verification-results.md#phase-10-c004dd9-35) passed on `c004dd9`. After the [list correction](visual-reference.md#list-controls-at-large-text), [requests 36 and 37](mac-verification-results.md#phase-10-576ae0c-37) verified all 36 checks on `576ae0c`. The only second attempt was an owner-approved continuation of one interrupted keyboard check with no verdict. The five prior passes were preserved. The [41-case comparison](final-comparison.md), [test audit](test-audit.md) and [performance audit](performance-audit.md) record the host evidence and release work. [Request 29](mac-verification-results.md#phase-8-7bc8d80-29) found an unreachable title in both chat lists. [Request 30](mac-verification-results.md#phase-8-c22fff1-30) verified the correction. [Request 21](mac-verification-results.md#phase-3-2fad85a-21) found seven imported copies after eight Opens. [Request 22](mac-verification-results.md#phase-3-ac67347-22) found an extra deletion request before the move in three failures. This comparison used retained evidence only. [Request 23](mac-verification-results.md#phase-3-a0bcbd4-23) attributed the deletion to scheduled UIKit cleanup at the reused inbox name. The owner chose one photo attachment. Request 24 passed all 54 trials. The owner also approved the Phase 4 icon check and the ordinary Rename row example. Consult the owner before changing other tests. See the [test review and decisions](test-scope-review.md). Never combine different builds or repeat completed requests.

## Local Mac verification worker

Reuse the existing Codex desktop conversation on my Mac for testing that requires macOS, Xcode and the iOS Simulator.

**[Verify Phase 2A on Mac and iOS](codex://threads/01a27d1d-808d-79e0-a8c2-ecf1af95493b)**

- Thread ID `01a27d1d-808d-79e0-a8c2-ecf1af95493b`
- Host `local`
- Direct URI `codex://threads/01a27d1d-808d-79e0-a8c2-ecf1af95493b`

Use the Codex app thread-reading tools to inspect its latest status when available. Do not assume the worker is polling GitHub. Confirm receipt at the next milestone.

Follow the established handoff protocol in the master plan. Publish focused requests in `docs/refactor/mac-verification-request.md` using unique request IDs and full, already-pushed commit SHAs. Keep exactly one request ID and one matching full SHA in the active file. Move closed instructions to [the archive](mac-verification-archive.md) before publishing a new request. Have the Mac worker verify the exact revision and publish its sanitized results to `docs/refactor/mac-verification-results.md` on `refactor/mobile`.

Prefer headless Simulator execution where supported. Continue independent cloud work while awaiting Mac verification. Avoid repeating completed checks.

### Published Mac evidence

[Request 13](mac-verification-results.md#phase-3-1b5bdd1-13) resolved the replay hold. [Request 17](mac-verification-results.md#phase-3-bf3621f-17) supplied the approved phone captures. [Request 18](mac-verification-results.md#phase-3-02bb7c9-18) passed device SDK type checking without launching tests. All three reports are reconciled. The owner approved the iOS 27.2 launch repair after [request 32](mac-verification-results.md#phase-10-a154aaa-32) reproduced the startup crash. [Request 34](mac-verification-results.md#phase-10-c004dd9-34) verified both builds on 27.2 and captured the mock gallery on 26.5. The [compatibility record](platforms.md#ios-272-release-check) explains the platform split.

## Remaining work

Use the [shared UI plan](../superpowers/plans/2026-12-12-shared-ui-and-ci.md), the [master phase sequence](../superpowers/plans/2026-12-12-goose-mobile-refactor.md) and the [current results](results.md#current-status).

1. Preserve the frozen mobile cases and the [approved future test schedule](test-scope-review.md).
2. Review the [Phase 5 gate report](lint.md). Keep remaining lint changes scoped to the relevant phases. The [Phase 8 smoke](mac-verification-results.md#phase-8-c22fff1-30) passed. The final candidate passed [request 31](mac-verification-results.md#phase-9-a154aaa-31). The [gallery checks](visual-reference.md#new-code-form-at-release) and [release comparison](performance.md#release-simulator-comparison) cover the integrated iOS layout. The owner approved the [two browser changes](test-scope-review.md#release-browser-decisions). All 116 cases and the full screen audit passed. The owner authorized a disposable Android emulator with local mocks. Keep the [emulator outcome](mobile-targets.md#android-webview-diagnosis) separate from ARM64 compilation.
3. Phase 6 separated shared state by feature. The owner approved the Phase 6 updates to paths, imports, field names and in-memory fixture handles that keep each test checking the same behavior. The owner also approved matching the four connection-error expectations to the five “Code server not connected” messages. For Phase 7, the owner approved moving existing private tests with their modules, updating imports, helper names and source paths, and adding the five checks in Tasks 3, 4, 6, 7 and 9. Preserve existing assertions, fixtures and all frozen paths. For Phase 8, the owner approved moving private UI tests with their components, updating references, and adding the four shared UI host checks. Phase 9 approval covers the external-links test move, the four new Code form references, the rendered-state check and the same-machine replay test. Keep current CI required and track the shared rules in the [separate follow-up](lint.md#shared-ci-follow-up). Keep their existing assertions and the frozen paths. Consult the owner before other test changes.

The [pinned comparison](visual-reference.md#release-composer-checks) reproduced all 84 existing Min clipping findings. The corrected Android package created its private folder. The [emulator’s WebView](mobile-targets.md#android-webview-diagnosis) crashed before rendering Settings. Android’s own browser tester reproduced the crash. The [remaining Android checks](mobile-targets.md#android-chat-check) need a working WebView. Private live-server checks and VoiceOver verification remain open. Confirm their latest status from the repository. Never mark unavailable device checks as passed.

## Development expectations

- Work autonomously and persistently. Use Superpowers throughout the implementation.
- Use subagents for independent work where beneficial.
- Follow the repository's lint, naming and testing conventions.
- Preserve existing behavioral evidence and coverage. Require meaningful regression tests and negative controls.
- Keep changes focused and independently reviewable. Commit and push completed work to `refactor/mobile` regularly.
- Keep the implementation plans, checkboxes and results log current.
- Coordinate native verification with the existing Mac worker.
- Do not weaken tests or verification requirements to obtain a pass. Do not freeze an incomplete baseline.
- Do not use paid providers, private services or physical devices without appropriate authorization.
- Ask me about genuine product decisions or blockers requiring my input. Otherwise, keep working through the plan without stopping for routine confirmations or after every small task.

## Start now

First confirm that you can access the Superpowers skills, the working branch and the existing Mac verification conversation. Then read the plans, reconcile the latest state, briefly summarize where we are, and immediately continue implementation.

You do not need to wait for me to approve a restatement of the existing plan. The plan and the mobile-only product direction are already approved.
