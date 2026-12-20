# Phase 3 Simulator workload calibration

Request ID: phase-3-f9b6847-01
Commit: f9b68479f0a7c4d6e2267765c7c02fc3a6efb1d7

[Trial 13](mac-verification-results.md#phase-2b-0b203fb-13) completed the Phase 2B installed gate. Use this branch request before checking out the target, whose handoff is historical. Confirm ancestry on origin/refactor/mobile. Use a clean detached worktree, a disposable iPhone 17 Simulator on iOS 26.5, Large light, software keyboard and a fresh unseeded install per invocation. Keep the host awake with a temporary assertion. No persistent changes, private traffic, spending, signed devices, baseline edits or Phase 2B reruns.

Follow AGENTS.md, CONTEXT.md and the [workload procedure](performance.md#loopback-fixture-controller) at the target. Build the app and both mocks from the exact revision. Use the isolated loopback controller and v1.json. Trial 12 already established discovery. Select only the following GoosePerformance methods, one at a time, with fresh results and the documented TEST_RUNNER overrides.

- [WorkloadTests/testRecovery](performance.md#recovery-calibration-on-the-simulator) in resume, close and silent modes. Confirm requested mode, retry before restoration where applicable, fresh replay, original session and exactly one probe prompt and answer. Record connection attempts, loads and prompts. Run the stale-load control separately for close.
- [WorkloadTests/testAttachments](performance.md#attachment-calibration-on-the-simulator) in image and tray modes. Verify staged bytes independently, ten image cycles, six ordered additions and removals, one load and zero sends. Check the missing-thumbnail control separately.
- [WorkloadTests/testCode](performance.md#code-calibration) once. Confirm cold content, streamed turn, read-only cache before delayed refresh, enabled composer, all 100 files, totals and boundary lines. Run the wrong-final-filename control separately.

Use the [Simulator wrapper](performance.md#record-one-simulator-calibration-run) for positives. Keep each control in a disposable copy and verify the specific failure with a restored positive. Preserve first results and independent controller evidence. Compare visible rendering order with accessibility observations, including keyboard recovery and unresolved first-query timings. Check both xcresulttool views, manifest logical names, test identifiers, mode and receipt chronology against the actual exports. If extraction fails, preserve the bundle and report sanitized observed fields and the exact failing check. Distinguish harness rejection from a native failure. Continue independent cases. No changes to tracked tests or thresholds.

Append one sanitized final report to docs/refactor/mac-verification-results.md on refactor/mobile with exact ID, tested SHA, environment, commands, timestamp and zone, counts, controls, gaps and verdict. Keep raw bundles and identifiers local. Publish only the report. Simulator intervals cannot establish signed performance, memory or energy. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain unrun. Keep iOS 27.2 UIScene separate for owner review.
