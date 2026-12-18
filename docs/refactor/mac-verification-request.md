# Phase 2B verification on Mac and iOS

Request ID: phase-2b-c64c557-01
Commit: c64c557002c96286d46e7b24189f51009cd8f93a

## Objective

Verify the [IOS-02 keyboard correction](visual-reference.md#code-keyboard-case-for-ios-02) against the [installed failure](mac-verification-results.md#ios-02-keyboard-constraint). Fetch `origin/refactor/mobile`, verify ancestry, and use a clean detached worktree at exactly the commit above, even if further Code work has landed. This revision only changes layout and browser tests since the last installed build. Use dedicated Simulators and synthetic loopback mocks only.

## Required checks

1. Read [AGENTS.md](../../AGENTS.md), [CONTEXT.md](../../CONTEXT.md), [platforms](platforms.md#build-and-pilot) and [current results](results.md#current-status). Run `cargo test --locked --workspace` (1,632 including 189 behavior cases), ACP examples check, iOS target check, iOS build and development desktop build and launch. Record initial outcomes and retries separately.
2. Follow [keyboard setup](platforms.md#phase-2a-installed-rerun-at-a6c9dc7), reinstall, and run the [unchanged installed pilot](platforms.md#reproduce-the-trials) with Code blank, both observers, both Back actions and zero skips.
3. On iOS 26.5 with software keyboard enabled, use the same iPhone 17 and a small dedicated SE Simulator. Check maximum text and normal text, light and dark. In the sidebar search Code chat with Diff and Pull requests, attach a 24-byte text file, focus and type a multiline caption. **Keep the keyboard up.** Record screen, keyboard toolbar and Send bounds. Check Send is fully visible and directly tappable. Send once and verify exactly one matching prompt with text and file. Repeat without a file and in the chip-row session without actions. Keep results separate. Check Stop during a slow reply.
4. Exercise read-back, Jump, Output, latest line, Back and menu, access to chips and file removal by scrolling, keyboard dismissal and refocus, and preservation of an unsent draft. Verify Jump hides again at the bottom and does not intercept Output. Check that Goose still works with the keyboard.
5. Run all seven [CI browser suites](../../.github/workflows/ci.yml) (60 tests), `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` and `node docs/audit.js both` on the checked-in inputs. [Capture both shells](visual-reference.md#capture-and-repeat) in a disposable export retaining all 49 phone and 21 desktop keys. Include repeated Code samples, pending files, actions and the prior Output states. Repeat fresh and expanded audits twice. Report any new findings and unavailable variants.

## Scope and reporting

Preserve existing installations, working copies, tracked harness, gallery and baselines. No implementation edits, private traffic, spending, signing or physical-device actions. Keep signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux explicit as unrun. Leave iOS 27.2 UIScene for owner review.

Append one sanitized entry to `docs/refactor/mac-verification-results.md` on the latest branch, preserving all earlier entries. Include exact request ID, full tested SHA, completion time with time zone, environment, commands, counts, initial failures, reproductions, skips, blockers and verdict. Keep raw logs, screenshots and personal identifiers outside Git. Publish only the results file under the existing local monitoring instructions. If publication fails, retain the report and retry publishing without repeating the checks.
