# Phase 2B final candidate sign-off on Mac and iOS

Request ID: phase-2b-10fdbef-10
Commit: 10fdbefd07c66e86196bad998531eeb5e98e47ed

[Trial 09](mac-verification-results.md#phase-2b-d34da19-09) cleared the focused SE failure. This is the comprehensive Phase 2B run. Verify ancestry on origin/refactor/mobile and use a clean detached worktree at the exact SHA above. Read AGENTS.md, CONTEXT.md, [results](results.md), [platforms](platforms.md), [device procedure](device.md) and [visual reference](visual-reference.md). Use disposable iOS 26.5 Simulators, unseeded installs and isolated loopback mocks. Preserve v1.json. No private traffic, signed devices, spending, production installs, tracked harness changes or baseline replacements.

## Build and discovery

- Build the checked-in UI target first. Enumerate both schemes unfiltered. Expect nine functional and three performance methods on Simulator. Report SDK diagnostics. Keep diagnostic copies separate from counted trials. No need to repeat the Phase 3 calibration timings.
- Run `cargo test --locked --workspace`, `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, ACP examples, both mock builds, iOS target check and iOS and development desktop builds. Launch desktop with isolated storage. Report warnings and count differences. Linux discovered 1,723 cases including the new mounted Code file control. Expect 253 behavior cases.

## Installed sign-off

1. Run the [unchanged pilot](platforms.md#reproduce-the-trials) separately first, Code blank, both independent observers, both returns to Chats, exactly one execution and zero skips.
2. Require **36/36 independent first attempts with zero skips** in addition to the pilot. Run the four single methods once each (drawer, picker cancellation, resume during approval, Goose with unreachable Code). Run testKeyboardAndFollow and all three independent Code keyboard methods on each combination of SE third generation and iPhone 17, light and dark, Large and Accessibility XXXL. Use one explicit selector per clean install, fresh fixtures, software keyboard, Files setup and fresh output path. Terminate idle peers. Preserve each intentional restart within its trial. Record first attempts, setup failures, retries and diagnostics separately. Continue independent checks after a failure.
3. Use the existing independent observers. The optional [fresh mock helper](device.md#fresh-mocks-for-one-method) can supply upstreams behind the relays. Preserve the established manual setup if needed. Check loads, prompts, exact caption and 24 fixture bytes, permission replies, cancellation and removal. Check drawer renewal, seven destinations, short and full swipes, correct row actions, cancel and Back.
4. Preserve Send from history without an extra Jump. Verify latest paragraph after Done, reader anchor during growth, both Jumps, Stop before Line 40, draft retention, keyboard-up displacement over 48 points without accidental activation, then the exact Code upload. Pair one SE Accessibility XXXL light positive with a separate disposable forced-follow negative. On failure preserve the first failing step, labels, bounds and line numbers. For follow failures use the trial 09 probe separately to compare the reflow pin, incoming line, scroll, viewport, keyboard and safe area.

## Visual and browser checks

Run the nine CI browser suites (91 cases on Linux), scroll and composer measurements and original audit. Recapture both shells including all 70 original keys and the [two desktop notices](visual-reference.md#desktop-code-creation-notices). Use the same synthetic 503 before forwarding creation with the expanded four-row draft and model selected. Capture desktop-code-list-toast-compose with .home-dock .input, retry once and check preparing-workspace. Compare the input, toast, sidebar, scrim and titlebar across the 12 focused width and panel combinations. Check Jump on chat only. Repeat fresh and expanded audits twice with unchanged thresholds. Record raw findings and actual Thinking taps. Only the eight documented fractional Thinking observations are nonblocking when comparison confirms no worsening. New or worse findings, missed taps and functional failures block sign-off.

## Report

Append one sanitized final report to docs/refactor/mac-verification-results.md on the latest mobile branch with the exact ID and tested SHA, completion time and zone, environment, commands, execution counts, first attempts, controls, skips, retries, evidence, verdict and gaps. Keep raw artifacts and identifiers local. Publish only that report, preserving earlier entries and concurrent commits. If publication fails, retain the report and retry publication without repeating checks. Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux remain unrun. Keep iOS 27.2 UIScene for separate owner review.
