# Continue Goose Mobile Refactor — Phase 3

We're continuing a substantial Goose Phone App refactor from a previous Codex cloud conversation. You are taking over as the primary cloud development agent.

## Environment and repositories

The cloud environment has three repositories.

- `/workspace/goose-phone-app` — **primary repository**
- `/workspace/goose` — Goose server and upstream reference
- `/workspace/goose-mobile` — additional reference implementation

Work on [PhillipChaffee/goose-phone-app, branch refactor/mobile](https://github.com/PhillipChaffee/goose-phone-app/tree/refactor/mobile). The last known checkpoint before this handoff was `ee11d9150468150f65922a7d5332832bc0ff544e`.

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

The previous cloud agent updated the master plan and all eight related implementation plans to reflect this decision. Phase 3 Task 6a covers complete desktop removal before collecting the signed performance reference and freezing the baseline. At the handoff checkpoint, the desktop implementation was still present.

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

Phase 0 established the reference and inventory. Phase 1 established the test harness. Phase 2A behavioral verification passed. Phase 2B automated and Simulator verification passed, including the 36/36 installed interaction matrix. **Phase 3 is in progress.**

The previous cloud session pushed five commits.

- `b603165` — Mobile-only master plan and desktop removal inventory
- `b98e738` — Retained Simulator replay evidence checker
- `d39700a` — Mobile Code double-submission regression coverage
- `9824ff4` — Corrected mock streaming cadence and cancellation coverage
- `ee11d91` — Recorded Phase 3 results and remaining verification

The latest successful cloud verification covered 1,732 Rust tests, 327 Python tests, 111 browser tests, Cargo formatting, workspace checks, Clippy and rustdoc.

An initial Rust workspace run exposed accumulated scheduling drift in the mock streaming workload. The fix uses periodic deadlines and preserves the timing tolerances. The complete rerun passed. Read the results log for the outstanding limitations.

## Current Simulator policy

The [milestone policy](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#simulator-milestones) supersedes the earlier cadence. No per-task Simulator requests. At each phase boundary request the [two-method smoke](device.md#phase-boundary-smoke-check). Full runs are for baseline freeze and release only. Requests 13 through 17 are resolved in the published reports. Do not repeat those checks.

## Local Mac verification worker

Reuse the existing Codex desktop conversation on my Mac for testing that requires macOS, Xcode and the iOS Simulator.

**[Verify Phase 2A on Mac and iOS](codex://threads/01a27d1d-808d-79e0-a8c2-ecf1af95493b)**

- Thread ID `01a27d1d-808d-79e0-a8c2-ecf1af95493b`
- Host `local`
- Direct URI `codex://threads/01a27d1d-808d-79e0-a8c2-ecf1af95493b`

Use the Codex app thread-reading tools to inspect its latest status when available. The worker has an existing monitoring automation for verification requests published on the shared GitHub branch.

Follow the established handoff protocol in the master plan. Publish focused requests in `docs/refactor/mac-verification-request.md` using unique request IDs and full, already-pushed commit SHAs. Have the Mac worker verify the exact revision and publish its sanitized results to `docs/refactor/mac-verification-results.md` on `refactor/mobile`.

Prefer headless Simulator execution where supported. Continue independent cloud work while awaiting Mac verification. Avoid repeating completed checks.

### Outstanding Mac report at handoff

- Request ID `phase-3-1b5bdd1-13`
- Tested SHA `1b5bdd1791ddbda49999bad986cb2a0ffb86f97c`

The Mac worker reported that both seeded and delayed replay tests passed. Video confirmed that the delayed response was readable while the composer was still loading.

The report was saved locally, but publication was blocked by a locked SSH signing key. Check whether the report has since been published. If it is still pending, coordinate publication without repeating those tests. Do not bypass signing requirements or change signing settings.

Keep the iOS 27.2 UIScene launch issue separate for owner review.

## Remaining work

Resume Phase 3 from the latest verified checkpoint.

1. Reconcile the current GitHub state and the Mac worker's latest results.
2. Review Task 5 calibration and Task 6 measurement implementation.
3. Continue outstanding implementation and verification work.
4. Execute Task 6a desktop removal with appropriate regression protection.
5. Complete the signed reference and baseline freeze only when their actual prerequisites are satisfied.
6. Proceed through the remaining master plan phases in order.

At handoff, the signed physical-device performance baseline, private live-server checks, Android verification, accessibility verification and pinned visual comparisons still had outstanding work. Confirm their latest status from the repository. Never mark unavailable device checks as passed.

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
