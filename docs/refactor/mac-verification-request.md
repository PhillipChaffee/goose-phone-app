# Phase 2B verification on Mac and iOS

Request ID: phase-2b-a34d313-02
Commit: a34d3134fca047e3d045559e08da7f2673dfebec

## Objective

Use a fresh detached worktree at exactly the published revision above after checking ancestry on `origin/refactor/mobile`. Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [results](results.md), [platforms](platforms.md), [visual reference](visual-reference.md) and the [Simulator matrix](device.md). Use disposable Simulators and synthetic loopback services only. Record first attempts, setup failures and retries separately. Continue independent checks after any failure.

## Required checks

1. Run `cargo test --locked --workspace`, the ACP examples check, mock builds and iOS target check, then build iOS and the development desktop. Launch the desktop with isolated storage. Verify both the complete workspace count and the count of behavior tests. Report warnings and gaps separately.
2. On iOS 26.5 run the [unchanged installed Goose pilot](platforms.md#reproduce-the-trials) first with Code blank, clean reinstall, both independent observers, both returns to Chats and zero skips. Preserve the pilot and its fixtures.
3. Execute every method listed in [device.md](device.md) independently, with fresh mocks and a clean app per method. Run the forced-follow negative control in a separate disposable copy. Record test discovery, compilation and selector failures with sanitized diagnostics. If a case is blocked, continue the others. Check the keyboard cases on iPhone 17 and SE, normal and maximum text, light and dark. Confirm direct Send with keyboard up, one request with the expected caption and attachment where applicable, visible Stop and retained edits. Do not count manual substitutes as automated passes.
4. Exercise the phone and desktop Code creation forms with the mock manager. Check rapid submissions create one workspace, retry preserves selection, empty and unavailable branch choices are distinguishable, and canceling deletion keeps the workspace. On synthetic disposable workspaces only, confirm list and menu deletion target the selected workspace once. Verify switching chats leaves the other chat intact. Record any unavailable fixture as a gap.
5. Run all seven CI browser suites, `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` and `node docs/audit.js both`. Capture both shells in a disposable export, retaining all 49 phone and 21 desktop keys. Repeat fresh and expanded audits twice. Retain the two [Thinking samples](visual-reference.md#thinking-at-the-transcript-boundary) from the previous report and exercise both themes and long text at 360 × 800, root 16. For each sample compare the unchanged fractional audit, the action row and transcript bounds, actual touchscreen taps at all three flagged positions and fully scrolled hit counts with Jump active. Check that Thinking toggles and no unrelated action triggers. Preserve every finding even if touch succeeds. Keep prior Output and keyboard cases.

## Scope and reporting

Preserve existing installations, working copies, tracked harness, gallery and baselines. No implementation edits, private traffic, spending, signing or physical-device actions. Keep signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux explicit as unrun. Leave iOS 27.2 UIScene for owner review.

Append one sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch. Include the exact request ID and full tested SHA above, completion time with zone, environment, commands, counts, evidence, initial failures, reproductions, skips, blockers and verdict. Preserve earlier entries. Keep raw logs, screenshots and identifiers outside Git. Publish only the results file under the existing local monitoring instructions. If publication fails, retain the report and retry publishing without repeating checks.
