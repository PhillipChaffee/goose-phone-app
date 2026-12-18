# Phase 2A verification on Mac and iOS

Request ID: phase-2a-08e0d8c-03
Commit: 08e0d8cbb8cb792b8c38942377ee1cd5ae1093ae

## Objective

Verify both corrections from the [a6c9dc7 hold](mac-verification-results.md#phase-2a-a6c9dc7-02). Fetch `origin/refactor/mobile`, verify the target is an ancestor and use a clean detached worktree at that exact revision for app, mocks and harness. This request lives in a later commit. Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [current results](results.md#current-status) and [acceptance checks](../superpowers/plans/2026-12-12-goose-correctness.md#follow-up-from-the-a6c9dc7-rerun). Use synthetic loopback mocks only.

## Required checks and expected outcomes

1. Run `cargo test --locked --workspace` and `cargo check --locked -p goose-acp-client --examples`. Expect 1,632 passes including 189 behavior cases and no ignores. Record the first result and any retries separately.
2. Follow [Build and pilot](platforms.md#build-and-pilot) for the iPhone target and desktop build and launch. On a dedicated iOS 26.5 Simulator complete [keyboard setup](platforms.md#phase-2a-installed-rerun-at-a6c9dc7) before the counted run. Reinstall cleanly. Use the [unchanged pilot](platforms.md#reproduce-the-trials) with Code blank and fresh mocks. Require one pass, both Back to Chats returns, both observers and zero skips. Keep the separate [wrong-name control](platforms.md#named-chat-back-control) isolated.
3. Follow [both reproduction recipes](visual-reference.md#timestamp-contrast-and-code-output). Allow at least 600 seconds between seed turns while running independent checks. Preserve the real gap marker in chat-confirm. Verify at least 4.5:1 in light and dark for the 12 px timestamp, including system and explicit themes. Check the timestamp when the permission backdrop is dismissed too.
4. In the Code chip-row seed retain both the post-rejection and reopened chats. Verify Output opens by touch while Jump is visible and still works after a short scroll to reveal the entire summary. Jump must return to the bottom and disappear. Repeat with an action row in another session. Check Send and Jump with a pending text file and large type. Record viewport and keyboard constraints separately for [IOS-02](visual-reference.md#code-keyboard-case-for-ios-02). In Chromium at 320 × 568 root 23 require 9/9 Output hits in both themes with Jump visible and the summary fully in view. Check the 48 px threshold and Jump separately.
5. [Capture both shells](visual-reference.md#capture-and-repeat) in a disposable export. Require all 49 original phone and 21 original desktop keys. Retain distinct repeats separately, including the timestamp, both Code states, both fenced Bash replies, both settings sheets and drilled Model views. Recheck [Bash gestures and readable settings](visual-reference.md#phase-2a-fenced-code-and-session-settings). Record any unavailable variants including searchable Code choices. Run `node docs/audit.js both` twice each on fresh and expanded sets including all distinct repeats. Check no new findings and no recurrence of the 418 layout, 64 Bash, 16 timestamp or eight Output observations.
6. Separately run the checked-in `node docs/audit.js both`, `node docs/measure-composer.js` (15,552 cases), `node docs/measure-scroll-bottom.js both` and all seven browser suites from [CI](../../.github/workflows/ci.yml) including chat-timestamp and code-jump. Expect 53 passes and zero skips.

## Scope and reporting

Preserve existing installations, personal devices, working copies, tracked harness, baselines and gallery. No live services, spending, signing changes or Phase 2B work. Leave iOS 27.2 UIScene compatibility for owner review. Record signed-device, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux checks as unrun for this request.

Append one sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch, preserving all earlier entries. Include exact request ID, full tested SHA, completion time with time zone, environment, commands, counts, initial failures, reproductions, skips, blockers and verdict. Keep raw logs, screenshots and personal identifiers outside Git. Publish only the results file under the existing local monitoring instructions. If publication fails, retain the report and retry publishing without repeating the checks.
