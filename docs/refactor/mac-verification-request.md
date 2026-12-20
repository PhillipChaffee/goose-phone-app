# Phase 2B verification on Mac and iOS

Request ID: phase-2b-2777262-04
Commit: 2777262b65122222f8ca23dddb0cb1ec16eeb5ab

## Objective

Use a fresh detached worktree at exactly the published revision above after checking ancestry on `origin/refactor/mobile`. Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [results](results.md), [platforms](platforms.md), [visual reference](visual-reference.md) and the [Simulator matrix](device.md). Use disposable Simulators and synthetic loopback services only. Record first attempts, setup failures and retries separately. Continue independent checks after any failure.

## Required checks

1. Build the checked-in test target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO`. Record SDK diagnostics and discovery. Keep any modified diagnostic copy separate from counted trials.
2. Run `cargo test --locked --workspace` (Linux expected 1,713 tests including 252 behavior cases), `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, ACP examples, both mock builds, iOS target check and iOS and development desktop builds. Launch desktop with isolated storage. Report warnings and any count differences.
3. Run the [unchanged pilot](platforms.md#reproduce-the-trials) first on a clean iOS 26.5 installation with Code blank. Require both independent observers, both returns to Chats, one execution and zero skips. Then run all eight [device.md](device.md) methods independently with fresh installs, fixtures and mock processes. Preserve failures and continue other methods. Record discovery, executions, skips and independent counts for sends, attachments, loads and permission responses.
4. Terminate idle Simulator peers before each run. Repeat the combined streaming method and three independent Code keyboard cases on SE and iPhone 17, both themes, Large and Accessibility XXXL. Count the 36 independent first trials separately from diagnostics. Check the unique Files menu selection, Cancel, removal and exact 24-byte upload. Confirm drawer renewal, all seven destinations, clipped Rename and Delete on the correct row after the short swipe, full swipe, cancel and Back.
5. On SE Large check first-line follow through the draft and keyboard transitions. During read-back require a visible numbered anchor to stay fixed as the stream grows. Confirm Jump, Stop before Line 40, keyboard-up Jump, draft retention and the Code file send. Pair a clean pass and a disposable forced-follow failure on the same configuration. If follow fails, record line, header, Jump and transcript bounds and, if available, visualViewport and scroll event timing, separating any instrumented reproduction from stock trials.
6. Run all nine CI browser suites, the scroll and composer measurements and the unchanged original audit. Collect fresh DOM from both shells in a disposable export. Include the [two desktop notices](visual-reference.md#desktop-code-creation-notices) after a synthetic manager 503 and successful retry. Check the input, Jump, live region, titlebar, narrow sidebar and scrim, including 480 × 560 with navigation closed and inspector open. Repeat fresh and expanded audits twice. Preserve all 70 original keys and both earlier Thinking samples. Report the eight fractional findings separately from touchscreen taps. No baseline replacements.

## Scope and reporting

Preserve existing installations, working copies, tracked harness, gallery and baselines. No implementation edits, private traffic, spending, signing or physical-device actions. Keep signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux explicit as unrun. Leave iOS 27.2 UIScene for owner review.

Append one sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch. Include the exact request ID and full tested SHA above, completion time with zone, environment, commands, counts, evidence, initial failures, reproductions, skips, blockers and verdict. Preserve earlier entries. Keep raw logs, screenshots and identifiers outside Git. Publish only the results file under the existing local monitoring instructions. If publication fails, retain the report and retry publishing without repeating checks.
