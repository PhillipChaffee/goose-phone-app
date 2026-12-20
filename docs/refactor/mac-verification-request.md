# Verify SE follow and Simulator calibration

Request ID: phase-2b-d34da19-09
Commit: d34da19b348e8000dad6c813f2e3063eb1eb9c46

Verify ancestry on origin/refactor/mobile and use a fresh detached worktree at the exact published SHA above. Only disposable iOS 26.5 Simulators, fresh unseeded installs, isolated loopback mocks and separate output paths. Preserve v1.json in diagnostic copies. Do not run the full workspace, pilot, matrix, gallery or desktop checks. Report independent verdicts below.

## SE follow

1. Build the test target and unseeded app. Use [device.md](device.md) for the keyboard, Files, fresh Goose and Code mocks, and both observers. Run only `GooseUITests/MobileTests/testKeyboardAndFollow` on SE (3rd generation), Accessibility XXXL light. Preserve direct Send from history. Record one unchanged first attempt, including the latest line after Done, stable reader anchor, both Jumps, Stop before Line 40, keyboard-up displacement >48 pt, retained draft, one load, two prompts and one exact Code upload.
2. Repeat separately with the [trial 08](mac-verification-results.md#phase-2b-3c370fe-08) in-memory probe. Check the new pin when the side rail disappears, visible latest paragraph and follow through the next append. Capture before and after resize, scroll and pin with the last top/height, current geometry, touch movement and follow state. Distinguish an observed append between resize and scroll from a pass without that ordering. Preserve all first failures and stop after a matching failure or up to three instrumented trials. Match a positive with a separate forced-follow negative bypassing only the away-from-bottom return. It must fail on the first intentional read-back.

## Independent calibration

Stop ordinary mocks before starting the [fixture controller](performance.md#loopback-fixture-controller). Use a disposable 17 Large light. Enumerate both schemes unfiltered first (nine functional and three performance methods expected). Preserve build diagnostics. Use fresh installations per selector and scenario, new invocation receipts, separate result paths and no parallel testing.

- Run only [testLaunchAndConnect](performance.md#launch-calibration-on-the-simulator) with the blank Settings check, distinct warm-up and retained receipts, missing-row negative and clean restoration. Check the reset waiter, populated list and resume.
- Follow [stream and Stop calibration](performance.md#stream-and-stop-calibration-on-the-simulator) with seeded and answer-delay for testStreamAndStop and seeded and load-delay for testReplayAndWarmOpen. Check actual receipt scenarios, counts, interval attachments, negative first-paragraph control and clean restoration. Preserve ties and identify any unobserved timing boundaries. No inference of hitches or rendering order from accessibility alone.

Publish a single sanitized report in docs/refactor/mac-verification-results.md on the latest mobile branch with exact ID, SHA, completion time with zone, environment, commands, independent results, first attempts, controls, retries, skips, blockers and gaps. No tracked implementation, fixture or baseline edits. Keep raw artifacts local. No signing, private traffic, physical devices or spending. Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and pinned Linux remain unrun. Keep iOS 27.2 UIScene for owner review.
