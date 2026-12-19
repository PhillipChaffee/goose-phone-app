# Phase 2B verification on Mac and iOS

Request ID: phase-2b-1b7bb8a-03
Commit: 1b7bb8aa0aade0cae1d799e74549645734069fd9

## Objective

Use a fresh detached worktree at exactly the published revision above after checking ancestry on `origin/refactor/mobile`. Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [results](results.md), [platforms](platforms.md), [visual reference](visual-reference.md) and the [Simulator matrix](device.md). Use disposable Simulators and synthetic loopback services only. Record first attempts, setup failures and retries separately. Continue independent checks after any failure.

## Required checks

1. Build the checked-in test target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO`. Record SDK diagnostics and discovery. Keep any modified diagnostic copy separate from counted trials.
2. Run `cargo test --locked --workspace` (Linux expected 1,713 tests including 252 behavior cases), `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, ACP examples, both mock builds, iOS target check and iOS and development desktop builds. Launch desktop with isolated storage. Report warnings and any count differences.
3. Run the [unchanged pilot](platforms.md#reproduce-the-trials) first on a clean iOS 26.5 installation with Code blank. Require both independent observers, both returns to Chats, one execution and zero skips. Then run all eight [device.md](device.md) methods independently with fresh installs, fixtures and mock processes. Preserve failures and continue other methods. Record discovery, executions, skips and independent counts for sends, attachments, loads and permission responses.
4. On SE and iPhone 17, Large and Accessibility XXXL, light and dark, repeat the combined keyboard and streaming method and three independent Code keyboard cases. Confirm one direct Send with keyboard up and correct bytes, Stop before Line 40, draft preservation, Jump, offscreen Settings and list access, and unique visible Files choice. Record native bounds and actual Web Inspector viewport when available. For streaming record numbered accessibility labels and frames if grouped or late, reader position through growth and latest visible line after Jump. Pair a clean positive with a disposable forced-follow negative on the same configuration. A setup failure cannot prove the control.
5. For the drawer trial use G-refresh. Observe cursor requests and row presence through the first failed refresh, two successful pulls and intervening repagination. If Nightly is missing record Load more bounds and enabled state, toast, list position and mock response order. Check all destinations and swipe cancellation. Confirm no prompt from picker cancellation, and replay with one interrupted approval across Home and restart.
6. Check the integrated Code changes with synthetic sessions. Verify switching during a pending send, return to the original history, permission outcomes and review state across reconnect, and retry after a refused manager operation. Record fixture limitations explicitly. Repeat the seven CI browser suites and fresh gallery audit for both shells in a disposable export. Retain all original keys. Keep the [eight expanded findings](visual-reference.md#thinking-at-the-transcript-boundary) separate from successful touchscreen taps. Repeat expanded comparisons if captured geometry changed. No baseline replacements.

## Scope and reporting

Preserve existing installations, working copies, tracked harness, gallery and baselines. No implementation edits, private traffic, spending, signing or physical-device actions. Keep signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux explicit as unrun. Leave iOS 27.2 UIScene for owner review.

Append one sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch. Include the exact request ID and full tested SHA above, completion time with zone, environment, commands, counts, evidence, initial failures, reproductions, skips, blockers and verdict. Preserve earlier entries. Keep raw logs, screenshots and identifiers outside Git. Publish only the results file under the existing local monitoring instructions. If publication fails, retain the report and retry publishing without repeating checks.
