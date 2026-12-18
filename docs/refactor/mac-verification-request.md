# Phase 2A verification on Mac and iOS

Request ID: phase-2a-a6c9dc7-02
Commit: a6c9dc7bbc17d033d79f53f1cea1371e1db50382

## Objective

Verify the fixes for the [hold at f87059e](mac-verification-results.md#phase-2a-f87059e-01). Use a clean detached worktree at the exact commit above for app, mocks and harness after verifying ancestry on the fetched `origin/refactor/mobile`. This request lives in a later commit. Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [current results](results.md#current-status) and the [follow-up checklist](../superpowers/plans/2026-12-12-goose-correctness.md#follow-up-from-the-f87059e-rerun). Use only local synthetic fixtures.

## Required checks and expected outcomes

1. Run `cargo test --locked --workspace` and `cargo check --locked -p goose-acp-client --examples`. Expect 1,632 tests including 189 behavior cases and zero failures or ignores. Keep the first run and any retries distinct. Include both new mounted cases in the count.
2. Follow [Build and pilot](platforms.md#build-and-pilot) on a fresh dedicated iOS 26.5 Simulator. Check the iPhone compilation target and build and launch the development desktop. Run the [clean installed pilot](platforms.md#reproduce-the-trials) with Code blank. The case is unchanged. The driver now requires one banner button named Back to Chats. Require both returns, one clean pass, zero skips and both observers. Follow the separate [wrong-name negative control](platforms.md#named-chat-back-control) with isolated output and mock state. Never relax the query or edit the tracked driver.
3. Send `notool` with a text attachment in the seed. Inspect the [fenced Bash command](visual-reference.md#phase-2a-fenced-code-and-session-settings) in the installed WebView at large text. With sheets closed, swipe horizontally over the command and back, then vertically over it. Check both ends, transcript movement, intact lines and no page-wide spill. Record the device size and whether the line actually overflows. Use a narrower dedicated Simulator or a longer synthetic fenced line if needed to exercise the gesture. Keep the original mock command for the two gallery states.
4. At large accessibility text in both themes inspect Goose and Code Session settings. Verify full model and effort values in the sheet, readable choices and correct selection. Include long similar-prefix model names and a searchable list if feasible using a disposable mock. Check Back, search, keyboard dismissal and Send reachability. Record any unavailable variants. The single-line composer chip may truncate.
5. [Capture both running shells](visual-reference.md#capture-and-repeat) in a disposable export. Require all 49 original phone and 21 original desktop keys. Preserve repeated samples separately. Keep the Bash command in both `chat-menu` and `chat-picker`, and capture both settings sheets and the drilled Model view. Check the actual markup for the named Back button and the Session settings marker. Run `node docs/audit.js both` twice on fresh captures, also checking repeated variants. Require no new findings at the [affected widths](visual-reference.md#phase-2a-fenced-code-and-session-settings) or in the [eight earlier states](visual-reference.md#phase-2a-layout-follow-up). Separately run the checked-in gallery audit, `node docs/measure-composer.js`, `node docs/measure-scroll-bottom.js both` and all five browser suites listed in CI.

## Scope and reporting

Preserve existing installations, personal devices, working copies, tracked harness, baselines and gallery. No live services, spending, signing changes or Phase 2B work. Leave iOS 27.2 UIScene compatibility for owner review. Record signed-device, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux checks as unrun for this request.

Append one sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch, preserving all earlier entries. Include exact request ID, full tested SHA, completion time with time zone, environment, commands, counts, initial failures, reproductions, skips, blockers and verdict. Keep raw logs, screenshots and personal identifiers outside Git. Publish only the results file under the existing local monitoring instructions. If publication fails, retain the report and retry publishing without repeating the checks.
