# Phase 2A verification on Mac and iOS

Request ID: phase-2a-f87059e-01
Commit: f87059e7c4838986aec54e6376d6811da4c6f48e

## Objective

Verify the four corrections made after the Mac run recorded in `b0a6021`. Use a clean, detached worktree at the exact commit above for the app, mocks and harness. Confirm the commit belongs to the fetched `origin/refactor/mobile` history. The request itself lives in a later commit.

Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [current results](results.md#current-status) and the [Phase 2A follow-up](../superpowers/plans/2026-12-12-goose-correctness.md#follow-up-from-the-mac-verification). Follow the [corrected Mac checklist](platforms.md#repeat-on-the-corrected-mac-build) using only local synthetic fixtures.

## Required checks and expected outcomes

1. Run `cargo test --locked --workspace` and the [20 exact Stop repeats](platforms.md#intermittent-mac-assertion). Expect 1,630 workspace tests and 20 individual passes with no skips. Preserve the first result and any retries. Never modify the assertion.
2. Follow [Build and pilot](platforms.md#build-and-pilot) on a fresh, dedicated iOS 26.5 Simulator. Check the device compilation target, build and launch the development desktop shell and run the unchanged [installed pilot](platforms.md#reproduce-the-trials) with Code blank. Require one executed pass, zero skips and both independent observers.
3. Repeat the [installed interactions](platforms.md#additional-installed-checks-on-265). Switch between two existing Goose chats with distinct text and files, edit and reopen both, then check clearing, sending once and Restore. Require each chat to retain only its own input without unsolicited sends. Check both mock disconnect modes. The notice must agree with the local interruption regardless of replay. Dismiss must send nothing.
4. [Capture both running shells](visual-reference.md#capture-and-repeat) in a disposable export. Keep all 49 phone and 21 desktop keys and separate repeated samples. Audit the fresh captures twice in both themes. Recheck [all eight affected states](visual-reference.md#phase-2a-layout-follow-up), especially Remove, Jump, keyboard transitions, large text, permission actions and Schedule. Report any missing states or residual issues. Run the checked-in gallery audit and stock composer sweep separately.

## Scope and reporting

Keep personal devices, existing installations, working copies, production code, tests and reference captures intact. No live services, model spending or signing changes. Leave iOS 27.2 UIScene compatibility for owner review. Keep signed-device, LIVE-01 through LIVE-03, Android, Accessibility Inspector and digest-pinned Linux checks explicitly unrun for this request. Do not start Phase 2B.

Append a sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch, preserving previous entries. Include the request ID, tested SHA, completion time with time zone, environment, commands, counts, initial failures, reproduction steps, blocked or skipped checks and overall verdict. Keep raw logs, screenshots and identifiers outside Git. Publish only the results file under the local monitoring instructions. If publication fails, retain the report and retry publication without repeating the checks.
