# Phase 2B focused Stop verification on Mac and iOS

Request ID: phase-2b-0b203fb-11
Commit: 0b203fb4f0f4fbabf6bc66aecf476b860bd9f08a

[Trial 10](mac-verification-results.md#phase-2b-10fdbef-10) passed 35/36. The first relay saw a cancel after Line 24 but did not prove its destination or delivery. This candidate fixes two reproduced mock cancellation races. Verify ancestry on origin/refactor/mobile and use a clean detached worktree at the exact commit above. Read AGENTS.md, CONTEXT.md, [results](results.md) and [device procedure](device.md). Keep all runs local to disposable iOS 26.5 Simulators with loopback mocks. No private traffic, signed devices, tracked edits, baseline changes or Phase 3 work.

## One affected method and configuration

Build the iOS app and both full mock binaries from the target. Run `cargo test --locked -p mock-goose-server --bin mock-goose-server turn::tests::`. Use only **iPhone 17, Accessibility XXXL, light**, software keyboard and the 24-byte mobile-fixture.txt. For each attempt use a fresh unseeded install, fresh mocks, independent Goose and Code relays as in trial 10, and a separate result bundle.

```sh
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
  -destination "platform=iOS Simulator,id=${UDID:?}" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/MobileTests/testKeyboardAndFollow \
  -resultBundlePath "$(mktemp -d)/Stop.xcresult"
```

1. Run the unchanged candidate first. Require one execution, zero skips and the full journey. Keep Send from history, Done, growth, anchor, both Jumps, keyboard-up displacement over 48 pt, exact retained draft and single matching Code upload. Preserve every gesture, wait, assertion and the 800 ms cadence.
2. In a separate negative run, drop only the second Goose prompt's matching session/cancel notification at the relay. Record the observed and suppressed frame. Keep observing upstream through Line 40 and stopReason end_turn. Expect the Stop assertion to fail. Record the actual first assertion if the 15-second Send wait expires earlier. An earlier setup or interaction failure is inconclusive.
3. Restore forwarding and repeat the unchanged candidate. Require the same positive evidence as step 1. Report first attempt, negative, restoration and any diagnostic retries separately.

For each positive correlate the single load and both prompts with the connection and session. Record Stop tap and relay timing, last numbered chunk before cancellation, any subsequent chunks, and the prompt response by JSON-RPC ID. Require exactly one matching session/cancel notification without an ID, forwarded to the mock, stopReason cancelled from the mock for the second prompt and no Line 40. The terminal response establishes mock handling. The pilot request log alone omits notifications. If any mismatch recurs, preserve the first failure and use a separate scratch mock with timestamps at receipt, active handle lookup, cancellation wake and prompt completion. Keep raw identifiers and artifacts local.

Append one sanitized final report to docs/refactor/mac-verification-results.md on the latest mobile branch with the request ID, exact tested SHA, completion time and zone, observations, verdict and gaps. Publish only the report, preserving concurrent commits. No full matrix, pilot, browser or gallery rerun during this focused check. A pass only qualifies the candidate for comprehensive sign-off. Keep signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux unrun. Leave iOS 27.2 UIScene for separate owner review.
