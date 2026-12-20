# Focused SE verification and isolated replay calibration

Request ID: phase-2b-639d2d4-07
Commit: 639d2d4a31bed8a2dcbfb3cd0afb67d0a019e40e

Use a fresh detached worktree at the exact published commit above. Verify ancestry on origin/refactor/mobile. Use only disposable iOS 26.5 Simulators and synthetic loopback services. Keep existing installations and checkouts intact. These are targeted diagnostics. Skip the full workspace, gallery, desktop, pilot and 36-trial matrix until phase sign-off.

## SE streaming

1. Build the unseeded iOS app and both mocks. Follow [device.md](device.md) for fresh installs, keyboard, Files setup and independent observers. Run only `-only-testing:GooseUITests/MobileTests/testKeyboardAndFollow` on SE (3rd generation) Large and Accessibility XXXL in both themes. Use fresh output paths and isolated services per first attempt. Continue the other configuration after failures.
2. Preserve Send from history without an extra Jump. Check the latest line, stable reading anchor during growth, Jump, refocus without a hittable Jump, Stop before Line 40, keyboard-up drag with displacement strictly greater than 48 pt, Jump, retained draft and exact single Code file send. Record independent prompt, load and upload counts. Pair one positive with a separate disposable forced-follow negative on the same SE configuration. Expect the first history drag to catch the fault.
3. On failure record the first failing assertion, line and viewport bounds. In a separate diagnostic capture Jump accessibility frame, opacity, visibility and follow at refocus. For a stalled pan capture actual start/end and hit element, touch movement/cancellation, scrollTop, scrollHeight, clientHeight and keyboard/Done bounds. Check the rail and whether the composer received any action. Preserve first attempts separately.

## Independent replay check

Stop the ordinary mocks. Use a fresh 17 Large light Simulator and follow [replay calibration](performance.md#replay-calibration-on-the-simulator) only. Verify scheme discovery and run only `GoosePerformance` with `-only-testing:GooseUITests/CoreMeasurements/testReplayAndWarmOpen`. Run the disposable missing-seed_m1 negative and clean restoration. Record whether the question appeared before missing-answer failure, both interval outcomes and independent load and prompt counts. Keep this verdict separate from the SE results. No signed measurements.

## Report

Append one sanitized final report with this exact request ID and full tested SHA to docs/refactor/mac-verification-results.md on the latest refactor/mobile branch. Include environment and completion time with zone, build errors, first attempts, controls, skips, diagnostics and both verdicts. Keep raw artifacts private. Publish only that report, retrying publication without repeating verification if needed. No tracked harness or baseline edits, private traffic, spending, signing or device actions. Keep signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and pinned Linux explicitly unrun. Leave iOS 27.2 UIScene for owner review.
