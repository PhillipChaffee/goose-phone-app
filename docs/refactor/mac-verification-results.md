# Mac verification results

## phase-2a-f87059e-01

Completed 2026-12-17 17:24:08 UTC. **Hold Phase 2A sign-off.** The four targeted corrections passed the directed checks. The fresh gallery still fails on a fenced Bash command.

Tested `f87059e7c4838986aec54e6376d6811da4c6f48e` in a fresh detached worktree. Verified ancestry on `origin/refactor/mobile` before building. The handoff arrived in a later commit.

### Environment and first runs

- Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), iPhoneOS, iPhoneSimulator and macOS SDKs 27.2, Rust and Cargo 1.98.0, Dioxus CLI 0.7.10. Dedicated iPhone 17 Simulator running iOS 26.5 (23F77). Local synthetic data only.
- **Pass.** `cargo test --locked --workspace` passed 1,630 including 187 behavior tests on the first run with zero failures or ignores. Ran `cargo test --locked -p goose-mobile --bin goose-mobile -- --exact behavior::cross_feature::permissions::stop::completed_stop_cannot_cancel_a_later_turn_in_the_same_chat` 20 times. Each ran one test and passed. No assertion changes or retries. Cargo warned about the two clients' `smoke` example output collision and future compatibility of `block` 0.1.6. `cargo check --locked -p goose-acp-client --examples` passed.
- **Pass.** `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with the two unfulfilled lint expectations at `src/nav.rs` lines 265 and 401. Cleared development seeds. `dx build --ios` used a fresh target directory. `dx build --desktop --profile fast` and a direct launch with isolated home directories emitted `desktop-settings` and `shell-chrome`.
- **Pass.** Built both mock binaries with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins` and built and tested the `ios_sessions` example (2/2). Followed the [clean trial](platforms.md#reproduce-the-trials) with Code blank. Confirmed the app was absent initially. Dismissed the slide-to-type tutorial with a separate driver before reinstalling the same unseeded bundle. The unchanged Xcode build-for-testing and first `xcodebuild test` passed. Only `GooseTests/testConnectSendReplayAndSwipe` ran, 1 passed in 46.322 s, 0 failed, 0 skipped. Both independent observer commands exited 0. Seven sessions over three pages became six. Of 17 recorded events, one was the seed prompt and only event 14 deleted a session, the certificate chat. The seed reloaded last.

### Installed checks beyond the pilot

Used a temporary XCUITest driver in an export, character-wise entry, WebView accessibility snapshots and loopback traffic. These observations are separate from the counted pilot. A local WebSocket relay observed the two unmodified full Goose mocks and returned a synthetic RPC refusal for one designated caption. The pilot ran directly against its own mock.

- **Pass for existing drafts.** In Seeded example chat (A) pick `a.txt` with `retain123`. In Tailscale certificate rotation (B) pick `b.txt` with `draft B`. Alternate through the list twice. Before and after editing, A and B showed only their own file and text. The edits yielded `Aretain123` and `2draft B`. Tapping the restored field initially placed the caret at the start, so Delete left the text unchanged. Move to the end and delete the caption. B reopened with just its file. Remove it and revisit B via A. B stayed empty and A retained both inputs. No prompt during these changes.
- **Pass for refusal and send.** Recreate B's draft. Change A's caption to `refuse` and send with its file. One two-block request reached the relay. Message refused and Restore appeared. Visit B and return to A. The refusal preview was gone and Restore was available. Restore brought back `refuse` with just `a.txt`. B still had `draft B` and just `b.txt`. No automatic retry. Replace the restored caption with `notool` and send. One two-block prompt reached the mock, the reply acknowledged one attachment and A reopened empty.
- **Pass for both disconnect modes.** With a permission sheet showing in A, terminate the app without answering, relaunch without removing its data, reconnect and open A. Both lists reported an interrupted permission. With default park, the interrupted text was absent after load. With `MOCK_DIE_ON_CLOSE=abort` the distinct interrupted text appeared once. Both transcripts said the request was awaiting an answer when the app closed and advised reviewing the chat. Neither claimed a tool outcome or offered a live grant. Dismiss removed the notice. The relay observed no answer frame or repeat prompt in either mode. Changing servers cleared the secret. The separate interrupted-write case passed in the mounted suite only.
- **Pass for sampled controls.** Scrolled back in the recovered chat, used Jump and saw the final line and Dismiss. In light mode and dark accessibility-large, the software keyboard left the input and Send visible. Done dismissed it and preserved the text. At large text the model and effort still truncate heavily. The accessibility label and session sheet retained the full values. The chat Back control still lacked a name.
- **Pass for sampled navigation.** Used the code-review skill and ran Daily standup. Both prepared editable text without prompting. Opened the repeat choices and saved a mock schedule. Cancelled deletion and Kill. An initial swipe sequence left the scheduler row open and the auxiliary driver missed Kill and Developer. Navigating back through the drawer and opening the unswiped row reached both states. Inspected the extension detail and add sheet.
- **Pass for Code-only review.** Reinstalled on the same disposable Simulator. Left Goose blank. Rejected a synthetic ask, cancelled deletion and merge and used Mark all in the sidebar task diff. The first account showed 2/2, a new local account 0/2 and the original account 2/2 again, including after relaunch. A different mock manager cleared the password and showed 0/2. Matching histories cannot establish isolation of divergent cached content.
- **Pass for partial replay.** On a separate fixture, return a synthetic error after the first history update. The app displayed History incomplete. Reopening restored the full reply with the original question once and no new prompt.
- **Pass for delayed dispatch.** Initially delayed only the model response. B already showed Opus before release because the full mock stores one shared config. On a fresh fixture delay dispatch of A's Opus request by 14 seconds, open B before dispatch and compare after release. B stayed on Sonnet with effort Off.
- **Pass for Stop and navigation.** A new blank chat sent `slow notool` once to its own session. Stop produced one session cancellation. Send returned and the stopped history reopened. Sent the same prompt once in the seed and switched to the certificate chat while streaming. Its separate draft survived Home and activation, navigation and cancelling Files. The driver initially missed the seed outside the first page. Load more and refresh after completion exposed it. Jump reached chunk 40.
- **Pass for photo removal and failed login.** Added and removed a synthetic PNG from Photo Library without changing its caption or sending. On a new account, an invalid mock key produced an authentication error and removed Disconnect. The first replacement attempt still failed because deleting from the start left the old characters in the field. Clearing from the end and entering just the valid synthetic key restored the session list.

### Visual checks

Node 22.23.3, Playwright 1.62.1 and headless Chromium 151.0.7922.34 on macOS. The original gallery JSON and HTML hashes stayed unchanged.

- **Pass on the reference.** `node docs/audit.js both` passed with the existing one occlusion pair and two indicators. The stock `node docs/measure-composer.js` passed 15,552 cases. `node --test scripts/tests/chat-recovery.js scripts/tests/mobile-actions.js` passed 43 with zero skips. `node docs/measure-scroll-bottom.js both` passed. This includes simulated 280 px keyboard space, the long-error scroll and focus cases, and the no-Run recipe.
- **Capture coverage passed.** Launched the Simulator app with `simctl launch --console-pty`. For additional desktop states used synthetic seeds and a click sequence in the debug DOM hook in a disposable export. Two background attempts stopped after Settings and Chats with a hidden WebView. The first scratch timer driver failed to compile with an unresolved `spawn_forever`. A scoped task drove the clicks and checked for a settled DOM after 1.5 s. A separate pass held New session open. This measures running WebView markup, with native Mac pointer and keyboard behavior unverified.
- Ran `python3 scripts/capture-gallery.py` on five desktop and four phone logs together in a clean export, without carry-over. Retained 165 records separately. All 77 generated values matched the last complete nonempty record per key. Chromium mounted all 49 phone and 21 desktop reference frames and all 55 phone and 22 desktop fresh frames. No missing keys. Additions were `chat-choices`, `chat-confirm`, `chat-toast`, `chats-ask`, `code-list-ask`, `desktop-code-chat-menu` and `scheduler-drawer-swiped`.

**Eight affected states.** The earlier occlusions, vertical clipping and heading spills did not recur. In both themes, used the repository's nine-point hit test on the fresh markup, scrolling in-panel controls into view as needed.

| Fresh state | Observed result |
| --- | --- |
| chat-toast | At 402×874 root 16, Remove with the refusal visible, Restore and Send each received 9/9. |
| chat-choices | At 320×568 root 53, app scroll and client heights were both 568 with Model open and closed. All choices and the restored controls received 9/9. |
| chat | At 320×568 root 53, Output and Thinking aligned to the lower edge and Jump received 9/9 each. An initial probe tested Jump after clearing the away state, yielding 0/9. Measuring while reading back gave 9/9. At the bottom Jump hid and Dismiss received 9/9. |
| chat-confirm | The permission heading and all four actions received 9/9 at 320 root 53. |
| code-new-picker | Repositories (3) and each choice received 9/9 at 320 and 360 root 53. |
| code-list-ask | At 320 root 16, Deny, Approve and New session received 9/9. |
| recipes-detail and recipes-detail-toast | Daily standup Run and Schedule received 9/9 at 320 root 16 before and after saving. The visible notice also received 9/9. |

**Fresh audit failed twice.** Both `node docs/audit.js both` runs exited 1 with identical output. Each reported 64 `OVERFLOW-X` observations on `code.language-bash`, split evenly between `chat-menu` and `chat-picker`. No other findings, including desktop or the reference-size contrast checks. The additional 100-key gallery retained 23 earlier variants under distinct keys. Both augmented runs exited 1 with identical logs. Their 128 observations per run included the same overflow in an earlier permission sheet and recovered chat.

**Reproduction and follow-up.** Send `notool` with a text attachment in the seed. Reopen the formatted reply containing the fenced Bash command, then open More or the mode picker. Audit at width 320 root 23, or widths 320, 360 and 375 root 53. In both themes, the document, app and transcript widths matched the viewport. The code moved inside its own scrollable `pre`. At 320 root 53 its right edge moved from 386 to 292 after 94 px of horizontal scrolling. The same result held without a sheet. The audit recognizes a horizontal scroller only with hidden vertical overflow. Here both axes computed to auto. Review that distinction and check narrow-screen touch scrolling before changing the gate. The measurements do not establish a page-wide overflow or a regression. No allowances or baselines changed.

### Scope and verdict

Keep the reference and passing baseline unchanged. Review the code block scroll behavior, clipped model labels and unnamed Back control before sign-off.

**Explicitly unrun** by request were the signed iPhone, LIVE-01, LIVE-02, LIVE-03, Android, Accessibility Inspector and digest-pinned Linux checks. iOS 27.2 UIScene compatibility remains for owner review. VoiceOver traversal, physical-device keyboard and touch behavior, and real background suspension remain unverified. No Phase 2B work.

## phase-2a-a6c9dc7-02

Completed 2026-12-18 05:07:41 UTC. Tested `a6c9dc7bbc17d033d79f53f1cea1371e1db50382` after verifying ancestry on `origin/refactor/mobile`. **Hold Phase 2A sign-off.** The Bash overflow, named Back control and Session settings fixes passed. Fresh captures exposed a low-contrast timestamp and repeated Code samples exposed a Jump button intercepting Output. Both reproduce with the earlier shared stylesheet too.

### Environment and builds

Clean detached worktree, macOS 26.6.1 arm64, Xcode 27.2 (27B52), Simulator SDK 27.2, iOS 26.5 (23F77), Rust and Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1 and Chromium 151.0.7922.34. Disposable Simulators and loopback mocks only.

- **Pass on first run.** `cargo test --locked --workspace` passed 1,632 tests with zero failures or ignores. The 189 behavior cases include the named chat return and long model selection. `cargo check --locked -p goose-acp-client --examples` passed.
- **Pass.** `cargo check --locked -p goose-mobile --target aarch64-apple-ios` had two unfulfilled lint expectations in src/nav.rs at lines 265 and 401. With development seeds cleared, `dx build --ios` built a fresh Simulator app and `dx build --desktop --profile fast` built the Mac app. Direct launch with isolated home directories emitted desktop-settings with shell-chrome. The Simulator app container was absent before and after the desktop launch.
- Built both mock binaries and the ios_sessions example with locked Cargo builds. `cargo test --locked -p mock-goose-server --example ios_sessions` passed both tests.

### Installed pilot and control

Ran the [installed procedure](platforms.md#reproduce-the-trials) on a new iPhone 17 with Code blank. Each trial used a clean installation, fresh full mock, separate output, ios_sessions before and after, and serial `xcodebuild test` limited to GooseTests/testConnectSendReplayAndSwipe.

1. **Initial failure.** On first keyboard use the slide-to-type tutorial and Continue appeared in the accessibility snapshot. After Done the keyboard remained present at Phone.swift line 57. Before exited 0, UI 65 and after 1 with no completed answer.
2. **Negative control passed.** Changing only the expected name to a nonexistent label in a disposable driver copy reached Phone.swift line 129. The unique-button assertion found zero instead of one. Before exited 0, UI 65 and after 1 because the test stopped before deletion.
3. **Clean retry passed.** Reinstalling on the same Simulator after first keyboard use, with the original driver and case, passed one test in 49.626 seconds with zero failures and zero skips. Both exact Back to Chats queries, taps and returns to Search messages succeeded. All three statuses were 0. The observers verified replay, cancellation and deletion across 17 events.

### Installed interactions

- **Pass.** In the seed, restore a locally refused text attachment and send `notool` with it. The relay saw two blocks and the reply acknowledged one attachment. On iPhone 17 at 402 × 874 and maximum accessibility text the original Bash line overflowed slightly. With sheets closed, dragging left on the fence exposed the end and moved only the command by about 12 points. Dragging right restored the start. A vertical drag over the command moved the transcript by about 105 points. The line stayed intact and the page stayed fixed horizontally.
- **Pass.** At maximum accessibility text in light and dark, scrolling revealed the full Goose model Claude Sonnet 5 with effort Off and Code model Claude Sonnet 4.5 with effort Default. The Model lists wrapped and checked the current value. Back returned to the sheet. Selecting Claude Opus 5 on Goose and Medium effort on Code updated the displayed values. The Code effort picker heading shortened at this size, while its values remained readable.
- **Pass for search on Goose.** A separate iPhone SE (3rd generation) used a disposable relay adding eight similar model names. Filtering the 12 choices, dismissing the keyboard and scrolling revealed the shared prefix and distinct Alpha and Beta endings. Selecting Beta produced one config request and the whole selected name wrapped in the sheet. Done and Send worked at large size on Goose and Code. The stock Code mock offered three models without search. Long searchable Code choices remain unverified.

### Capture and browser checks

Used `simctl launch --console-pty` with a temporary XCUITest controller and a disposable fast desktop export with scripted DOM actions. The initial relay helper name shadowed a Python module, so it was renamed before use. The first desktop sequence missed library details and the permission state on Chats. Opening Library before selecting rows and returning immediately after Send captured them. A hidden Jump tap required reattaching the auxiliary driver. The first scheduler and extension attempts missed Kill and Developer with a swiped row open. Reopening the lists reached both. A Code model chip changed from its ID to its display name and the auxiliary inspection used the visible name. One scratch collection attempt ran outside the export and missed its gallery path. Binding the comparison to the checked-in gallery resolved it. No tracked harness edits.

- **Pass for coverage.** `python3 scripts/capture-gallery.py` in an export combined 148 complete dumps. All 80 last values matched their source records, including the original 49 phone and 21 desktop keys. Chromium mounted all 57 phone and 23 desktop frames and all 70 checked-in frames. Both chat-menu and chat-picker retained the original fenced command and named header button. Both settings sheets and drilled Model views had the session settings marker. Repeated samples were retained separately.
- **Pass on checked-in inputs.** `node docs/audit.js both`, `node docs/measure-composer.js` (15,552 cases) and `node docs/measure-scroll-bottom.js both` passed. `node --test` on attachment-picker, chat-code-block, chat-recovery, mobile-actions and session-settings under scripts/tests passed all 48 with zero skips.
- **Fail on fresh inputs.** Ran `node docs/audit.js both` twice on each set. Every pair had identical output and exited 1. The 80-key gallery and the 91-key set with selected repeats each returned 16 timestamp contrast findings in chat-confirm. Expanding to all 125 distinct captures plus four SE settings variants returned 24 findings each time, adding eight Code hit-test failures. These resolved to the two issues below.
- **Pass for the targeted geometry.** None of the prior 64 Bash or 418 layout findings recurred. A separate 96-case Chromium probe of the two Bash states across six widths, four root sizes and both themes confirmed local horizontal travel up to 94 px, zero vertical code overflow and no page spill. The command fit at 440 root 16.

### Reproduction and remaining work

1. **Timestamp contrast.** Leave at least ten minutes between turns in the seed, then send a tool prompt and capture chat-confirm. The long pause during this run crossed the 600-second threshold in src/state.rs. At 402 × 874 root 16 the 12 px timestamp in `.timemark span` measured 2.20 to 1 in light and 2.87 to 1 in dark against a required 4.5 to 1. Normal and long text, both Jump states and both theme paths repeat the finding. The audit measures behind the permission backdrop. Removing that backdrop only in a separate browser probe and scrolling the timestamp into view preserved the colors.
2. **Code disclosure hit target.** Open the seeded Code chat about tightening the composer chip row and reject its pending request. Keep the post-rejection and reopened captures before navigating to the sidebar chat. At 320 × 568 root 23 with the transcript at the top and Jump visible, one of nine Output summary samples hit Jump in both themes. At approximately (260.1, 431.6) Chromium dispatched the click to Jump. Hiding Jump in the probe sent the same click to Output. The two transcripts had 321 and 413 px of remaining travel, above the 48 px visibility threshold.

Both probes reproduced with the shared CSS from f87059e on the new markup. Add focused fixtures for the gap marker and this Code disclosure, address contrast and hit testing, and rerun the fresh and repeated audits. Preserve the existing ledgers and galleries.

**Unrun by scope.** Signed-device checks, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. The iOS 27.2 UIScene issue remains with the owner. No production, signing or baseline changes.

## phase-2a-08e0d8c-03

Completed 2026-12-18 06:13:39 UTC. Tested `08e0d8cbb8cb792b8c38942377ee1cd5ae1093ae` in a clean detached worktree after confirming ancestry on `origin/refactor/mobile`. **Pass for both Phase 2A corrections.** All required gallery audits were clean. The separate IOS-02 keyboard check failed with a pending file at maximum text size.

### Environment and first runs

macOS 26.6.1 arm64, Xcode 27.2 (27B52), iOS 26.5 Simulators, Rust and Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1 and Chromium 151.0.7922.34. All interactions used synthetic loopback mocks and dedicated Simulators.

- **Pass on first run.** `cargo test --locked --workspace` passed 1,632 including 189 behavior cases with zero failures or ignores. No retries. `cargo check --locked -p goose-acp-client --examples` passed.
- **Pass.** `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with existing unfulfilled lint expectations at src/nav.rs lines 265 and 401. With development seeds cleared, `dx build --ios` and `dx build --desktop --profile fast` produced fresh bundles. The desktop executable launched with isolated home directories and emitted desktop-settings with shell-chrome. Container checks on the pilot Simulator found no app before or after desktop launch.
- **Pass.** Built both mock binaries and the ios_sessions observer with locked Cargo builds. Both tests passed under `cargo test --locked -p mock-goose-server --example ios_sessions`. A separate setup launch on iPhone 17 handled the slide-to-type tutorial. Done dismissed the keyboard before reinstall.
- **Clean pilot passed first time.** Followed the [installed procedure](platforms.md#reproduce-the-trials) with Code blank, a new full mock and unchanged Swift files. Serial `xcodebuild test` ran GooseTests/testConnectSendReplayAndSwipe in 50.032 seconds. One passed, zero failed, zero skipped. Both unique Back to Chats taps returned to search. Before, UI and after exited 0 across 17 events. In a separate copy with fresh install, mock and outputs, substituting only a nonexistent button name failed the unique-count assertion at Phone.swift line 129 as required. Before exited 0, UI 65 and after 1 because the trial stopped before deletion.

### Timestamp and Output

- **Pass.** Sent `notool` with a text file in the Goose seed, waited over 600 seconds while running independent checks, then sent a tool prompt. Captured the real gap in chat-confirm, rejected the request and scrolled the timestamp into view in both themes. A second interrupted permission preserved another sample. Chromium at 402 × 874 root 16 measured the 12 px span at 5.02 to 1 in light and 7.75 to 1 in dark. System and opposite explicit themes matched with and without the backdrop. The span was directly hittable after dismissal.
- **Pass on installed Code.** On iPhone 17 at 402 × 874, reject the chip-row seed request, return to the list and reopen. At accessibility medium, Output opened by touch with Jump visible. Close it, scroll briefly and tap again. Both taps disclosed 3,140 lines. Jump returned to the bottom and disappeared. With Diff and Pull requests in the sidebar search session at maximum accessibility text, send a mock prompt and tap the visible part of Output. The chevron turned. After closing and scrolling the entire summary into view, another touch revealed 1,793 lines. Jump again returned to the bottom and disappeared.
- **Pass on captured Code markup.** Both post-rejection and reopened samples at 320 × 568 root 23 in both themes used the listener from src/viewport.rs. The listener reported pinned at 48 px from bottom and away at 49 px. After scrolling 44 px from the top, 329 and 421 px respectively remained. Output and Jump each received 9/9 hits. A touch at 85% width opened Output. Returning to the bottom hid Jump.

### IOS-02 keyboard constraint

**Failed with a pending file and keyboard open.** With maximum text, Diff and Pull requests, attach a 24-byte text file in the sidebar search session. With the keyboard closed a drag inside the transcript exposed Jump. Tapping it returned to the bottom and preserved the file. Focus the composer and type a caption. The keyboard toolbar started at y=481 and covered Send at y=495–536. Done restored access. Send then posted the file and caption. Without the file Send remained above the toolbar at y=414–455.

In Chromium set the visual viewport height of the 320 × 568 Code frame to 280 or 320 px while reading back. At root 53 Send received 0/9 hits at 280 with or without actions and at 320 with actions. It received 9/9 at 320 without actions. At root 23 all four combinations passed. Jump received 9/9 throughout. Keep IOS-02 open for keyboard handling and signed-device verification.

### Other checks and scope

- **Pass.** The original Bash command remained in chat-menu and chat-picker with the named Back button. With sheets closed at maximum text, a horizontal drag exposed the last characters, reversing restored the start and a vertical drag moved the transcript. The line stayed intact with about 12 points of local horizontal travel and no page spill.
- **Pass for available settings.** Light and dark showed full Goose and Code model and effort values, checked choices and working Back. Selecting Opus 5 on Goose and Medium effort on Code updated the sheet. On iPhone SE a relay added eight similar Goose models. Search, Done and scrolling distinguished Alpha from Beta. Selecting Beta sent one config request and showed the full name. The three stock Code choices did not offer search.
- **Pass on checked-in inputs.** `node docs/audit.js both`, `node docs/measure-composer.js` (15,552 cases), `node docs/measure-scroll-bottom.js both` and `node --test` for all seven CI suites passed. Attachment picker, Bash, recovery, timestamp, Code Jump, mobile actions and session settings totaled 53 passes with zero failures or skips.
- **Capture coverage passed.** Used `simctl launch --console-pty` with a disposable XCUITest controller and a temporary fast desktop export with scripted DOM actions. In a separate export `python3 scripts/capture-gallery.py` combined 132 complete records. All 79 final values matched their last records. Chromium mounted 57 phone and 22 desktop frames including all 49 and 21 original keys. Both settings sheets and drilled Model views contained the marker. Preserving distinct repeats and separate SE samples gave 123 keys with 117 distinct markup values. Ran `node docs/audit.js both` twice on each fresh and expanded set. Both pairs had identical output and exited 0. No new findings or recurrence of the 418 layout, 64 Bash, 16 timestamp or eight Output observations. The ledger retained one known occlusion pair and two indicators.
- **Auxiliary setup.** The first gallery controller lookup preceded the Settings render. Waiting for the view and repeating the lookup worked. A generic swipe left Jump hidden and an auxiliary tap failed as non-hittable. Reattaching and dragging inside the transcript exposed it. These occurred outside the pilot. Initial scratch probes needed a missing closing brace and a corrected fixture path before they ran.
- **Unrun by scope.** Signed device, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. The iOS 27.2 UIScene issue remains for owner review. No tracked harness, allowance, production, signing or baseline changes.

## phase-2b-c64c557-01

Completed 2026-12-19 22:31:22 UTC. Tested `c64c557002c96286d46e7b24189f51009cd8f93a` in a clean detached worktree after verifying ancestry on `origin/refactor/mobile`. **Hold for review.** The installed IOS-02 keyboard correction passed. Expanded browser captures exposed a reproducible partial overlap on Thinking with both the current and prior stylesheets.

### Environment and initial runs

macOS 26.6.1 (25G76) arm64, Xcode 27.2 (27B52), iOS 26.5 (23F77), Rust and Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1 and Chromium 151.0.7922.34. Dedicated disposable Simulators and synthetic loopback services only.

- **Pass on first run.** `cargo test --locked --workspace` passed 1,632 including 189 behavior tests, none ignored. `cargo check --locked -p goose-acp-client --examples`, mock builds, `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast` passed. The iOS checks reported unfulfilled dead_code expectations in src/nav.rs at lines 265 and 401. The development desktop launched with isolated home directories and emitted desktop-settings.
- **Pass on first counted run.** Completed software keyboard setup, removed the setup app and reinstalled cleanly on iPhone 17 with Code blank. Observer tests passed 2/2. Built for testing and ran the unchanged `GooseUITests/GooseTests/testConnectSendReplayAndSwipe` via xcodebuild. Both observers and the UI test succeeded, 1 passed, 0 failed, 0 skipped. Both Back to Chats returns occurred. The pilot recorded 17 events.

### IOS-02 installed results

Direct center taps with the software keyboard up, in points. Rectangles give x, y, width, height. iPhone 17 screen (0, 0, 402, 874), toolbar (0, 481, 402, 48). SE screen (0, 0, 375, 667), toolbar (0, 349, 375, 48). Each cell covers light and dark at the indicated text size. Normal is Large and maximum is Accessibility XXXL.

| Code session and payload | 17 normal | 17 maximum | SE normal | SE maximum |
| --- | --- | --- | --- | --- |
| Sidebar search with Diff, Pull requests and a 24-byte file | 335,414,40,40 | 335,238,40,41 | 308,190,40,40 | 308,196,40,41 |
| Sidebar search with actions, text alone | 335,414,40,40 | 335,335,40,41 | 308,244,40,40 | 308,203,40,41 |
| Composer chip row without actions, text alone | 335,414,40,40 | 335,335,40,41 | 308,244,40,40 | 308,203,40,41 |

**Pass, 24/24.** Send was fully visible before each tap with the keyboard up. Each send had a distinct two-line caption. Loopback request deltas showed one matching prompt per tap. Each file case included the exact original 24 bytes and each text-only case omitted the file. The initial maximum-text file case on the 17 ended at y=279, clearing the toolbar by 202 points. The earlier y=495–536 obstruction did not recur.

### Interaction checks and retries

- In the auxiliary capture, the first chip-row reply introduced Diff and Pull requests and left Stop visible on both phones. The next dark setup therefore found no Send before tapping. Stopped the turns, restored fresh mock sessions and rejected the seed permission before each remaining case. A first reconnect returned 401 until the synthetic password was re-entered. No affected setup was counted as a send. A separate slow sidebar reply on SE accepted Stop and issued an abort.
- At maximum text, scrolling inside the composer exposed chips and file removal. Removing the file dismissed the keyboard. Refocusing preserved both draft lines on both phones. At maximum text on SE, scrolling down to the file moved Send out of view while the lower controls were visible. Tapping the model chip opened Session settings. While reading back at maximum text, Jump occupied the right edge of the actions strip. Check these constrained layouts on hardware.
- Read back on SE at XXXL in the chip session. Tapping near the right end of Output with Jump visible opened the 3140-line summary. Jump returned to the latest reply and disappeared. Also checked Jump after read-back in sidebar search. Back and More opened the list and menu. On the 17 the initial short transcript fit, so an auxiliary attempt to tap hidden Jump failed as non-hittable. Reattached and used overflowing content. A separate auxiliary Chats tap targeted a closed drawer. Reopening it allowed Goose multiline editing, dismissal, refocus and direct Send through to a mock permission, which was rejected.

### Browser checks and capture

- **Pass on first run.** The seven CI Node suites (attachment-picker, chat-code-block, chat-recovery, chat-timestamp, code-jump, mobile-actions and session-settings) passed 60/60 with zero skips. `node docs/measure-scroll-bottom.js both` and `node docs/measure-composer.js` passed all scroll checks and 15,552 composer cases. Checked-in `node docs/audit.js both` passed across 98 phone and 42 desktop variants with one known occlusion pair and two known indicators.
- Used attached Simulator capture and a disposable fast desktop export with synthetic seeds and temporary interaction instrumentation. After correcting swipe selection and waiting for the confirmation sheet, `python3 scripts/capture-gallery.py` matched the last values from 205 complete records. All original 49 phone and 21 desktop keys survived in 57 phone and 22 desktop keys. Retained distinct repeats separately, including pending files, actions, rejection and reopening, and Output states. The stock Code settings offered model choices without a searchable list. No extended Code catalog was exercised.
- **Fresh pass, expanded fail.** Both fresh audits passed (114 phone and 44 desktop variants). Both expanded runs of `node docs/audit.js both` on 179 entries (298 phone and 60 desktop variants) exited 1 with the same eight findings. No additional findings appeared. The tracked gallery and harness were unchanged.
- **Reproduction.** Reject the permission in the chip-row session, reopen it and send a two-line prompt (`pnlc`, then `go`). Retain the two consecutive states with a new tool reply, Diff and zero pull requests. In Chromium at 360 × 800 and root 16 px, read from the top. For each state and its long-text variant in both themes the action row intercepted the bottom three of nine sample points on Thinking. A separate hit test on the two original states found 6/9 at y=634–654 for the summary and 9/9 after scrolling it fully into view. Substituting only the prior `08e0d8c` shared stylesheet in a disposable comparison gave the same result in both themes. This is newly observed coverage of an existing overlap, distinct from the previous Jump/Output issue.

### Scope and follow-up

Unrun on signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. Leave iOS 27.2 UIScene compatibility for owner review. Review the action-row overlap with the cloud worker and retain the failing samples for regression checks. No authorization blockers or production changes.

## phase-2b-a34d313-02

Completed 2026-12-19 23:29:03 UTC. Tested `a34d3134fca047e3d045559e08da7f2673dfebec` after confirming ancestry on `origin/refactor/mobile` and checking out that exact commit in a clean detached worktree.

**Hold.** The shipped XCUITest target did not compile on this Mac. All nine selected tests were blocked before launch, including the unchanged pilot. Results from separate disposable diagnostic copies below do not count as passes for the checked-in tests.

### Builds and test discovery

- macOS 26.6.1 (25G76) arm64, Xcode 27.2 (27B52), iOS 26.5 (23F77), rustc and Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34. Unseeded Simulator app, dedicated headless Simulators with software keyboard and no host pasteboard sync, synthetic loopback mocks. Development desktop launched with isolated HOME and preferences and emitted desktop-settings.
- First runs passed. `cargo test --locked --workspace` passed 1,665 tests including 208 behavior tests, none ignored. `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast` succeeded. Warnings covered the two clients' smoke example filename collision, future incompatibility in block 0.1.6 and unfulfilled dead_code expectations at src/nav.rs lines 265 and 401. Diagnostic test linking also warned about XCTest built for Simulator 17.0 against deployment target 16.0.
- **Failed selector.** `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate` found zero matches. Restore or correct the documented selector. Endpoint and credential isolation remain unverified by this command.
- **Compile failure.** Run `xcodebuild build-for-testing` on tests/ios/GooseUITests.xcodeproj with scheme GooseUITests. At Driver/Phone.swift lines 207 and 364 the SDK expects `wait(for:toEqual:timeout:)` and the driver passes `equalTo:`. The same errors occurred with `xcodebuild test`, parallel testing off, using `-only-testing:GooseUITests/<class>/<method>` independently for the pilot and every device.md method. None of these invocations reached test execution. One setup attempt found the pilot port occupied and stopped before testing. Reran with the port free. Each method used a fresh installation and mock processes.
- **Pilot diagnostic.** After keyboard tutorial and Done, clean reinstall with Code blank and fresh full mock on iPhone 17. The stock pilot passed the before observer but failed compilation. The after observer then failed as expected because the test had sent no prompt. In a disposable harness changing only those two argument labels, the unchanged testConnectSendReplayAndSwipe passed 1/1 with zero skips. The ios_sessions example built and passed its two unit tests. Both before and after observers passed, 17 pilot events, both Back to Chats taps at about 30 and 31 seconds.

### First device.md trials after the two label corrections

SE (3rd generation), normal text, light. All eight methods were discovered and ran individually in the diagnostic harness. Two passed, six failed.

| Method | Observation |
| --- | --- |
| MobileTests/testKeyboardAndFollow | Two Goose prompts. Ambiguous nested WebViews when recording web.frame at Phone.swift:299, before follow or Code. |
| testDrawerAndRefresh | Missing Nightly dependency audit on repagination after the first successful refresh. Destination and swipe checks did not finish. |
| testPickerCancellation | Same web.frame failure after editing, no prompts. |
| testResumeDuringApproval | Passed, one prompt and two loads across restart. |
| IndependentBackendTests/testCodeWithoutGoose | Ambiguous web.frame before Send. |
| testCodeWithFileWithoutGoose | Choose Files failed the hittability wait. The hidden file input and visible picker entry share a label. |
| testCodeWithUnreachableGoose | Ambiguous web.frame before Send. |
| testGooseWithUnreachableCode | Passed with one Goose prompt. |

### Diagnostic keyboard matrix

Further copies disambiguated web.frame for the attachment, used separate loopback ports, scrolled offscreen setup fields and scrolled the list back to the title after denial. The first 17 normal Code-only trials could not focus the URL at the bottom of Settings. At maximum text on the 17 the chip-row tap after denial remained in the list until repositioned. The first attempt to select the last Choose Files button by index failed on both phones. Resolved the visible entry by its frame and hittability, with a coordinate fallback, and opened the one local file. The original app and checked-in test sources were unchanged.

**Supplementary Code sends passed 24/24 across both phones, both sizes, both themes and three payload setups.** Each cell below covers light and dark. Each successful case had a clean install and fresh mocks, verified multiline text after dismissal, refocused, tapped the center of Send with the software keyboard up and got exactly one matching prompt on the intended session. Verified the two-line text-only and file captions separately, including exact 24-byte content for mobile-fixture.txt. The chip-row case had no actions and no attachment. Repeats count once per combination.

Native rectangles are x,y,width,height in points. iPhone 17 screen 402 × 874, keyboard (0,583,402,233), Done (341,486,40,38) at Large and approximately (335,486,46,38) at Accessibility XXXL. SE screen 375 × 667, keyboard (0,451,375,216), Done (314,354,40,38) and (308,354,46,38) respectively. These are native control bounds. Web Inspector visualViewport readings during editing and after Done were unavailable.

| Send | 17 Large | 17 AX XXXL | SE Large | SE AX XXXL |
| --- | --- | --- | --- | --- |
| Sidebar with Diff and Pull requests, file | 335,414,40,40 | 335,238,40,41 | 308,190,40,40 | 308,196,40,41 |
| Sidebar with actions, text only | 335,414,40,40 | 335,335,40,41 | 308,244,40,40 | 308,203,40,41 |
| Chip row without actions | 335,414,40,40 | 335,335,40,41 | 308,244,40,40 | 308,203,40,41 |

**Streaming remains open.** With the WebView query disambiguated the full follow method still failed in all eight combinations. At maximum text the single swipe did not expose Save & Connect (Phone.swift:64). At normal text both themes failed the streaming latest-line assertion at line 341. On the 17 after Jump, the reported text bottom was 1850 against a limit of 686. On SE it was 1274 against 513 before reaching Jump. Investigate both scroll timing and WebKit accessibility frames before attributing these to the app. A separate forced-follow build in a disposable export bypassed the read-back guard. The first SE negative attempt stopped at the ambiguous WebView. With the frame query disambiguated on the 17, the forced build failed waiting for hittable Jump after swiping during output. The positive and negative paths need a clean rerun together.

Separate focused Stop probes passed 8/8 using additional setup scrolling where needed. Each sent one slow Goose prompt, preserved the unsent two-line draft across dismissal, refocus and Stop, and stopped before the final chunk. Stop rectangles at Large and maximum were (335,414,40,40) and (335,404,40,41) on the 17, (308,282,40,40) and (316,272,40,41) on SE. These isolated probes did not exercise the complete follow sequence. A separate picker diagnostic on the 17 canceled Files, selected and removed the fixture, retained the two lines and sent no prompt. An independently observed approval replay saw one prompt, one permission request, two session loads and no client permission reply through resume, termination, reconnect and Dismiss.

### Creation, switching and deletion

Used only synthetic workspaces. On the installed phone and a fast desktop capture build, chose the mock repository, main, Sonnet 4.5 and a synthetic task. A loopback fixture returned 503 on creation. Both retained the draft and selection, reported uncertainty and refreshed the list. After confirming no new workspace, two rapid taps on the phone or two consecutive desktop clicks produced one accepted create per shell. The desktop's first fault injection missed a reused connection and created a real mock workspace. The retry above used a relay observing every request. The first phone empty-list fixture included a default and correctly displayed main. With no default and an empty array both forms reported no branches. A separate 404 explained that the manager could not list branches.

- On the phone canceled deletion of the ports row, confirmed it remained, then deleted it from the list. Switched between sidebar search and the chip-row chat and returned to sidebar search. Created a different workspace and removed it from its menu. One matching DELETE each, with no delete on cancel.
- On desktop canceled menu deletion, reopened it and deleted only the selected synthetic workspace once. Switched from the retried task to sidebar search and back with both histories intact. The desktop Code sidebar lacks the list-delete control available on the phone. No equivalent desktop list result claimed. The capture controller timed out on two transitions. Reading back the active form allowed checks to continue.

### Browser and capture

- First run passed all 62 tests with no skips across the seven CI Node suites (attachment-picker, chat-code-block, chat-recovery, chat-timestamp, code-jump, mobile-actions and session-settings). `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 cases) and checked-in `node docs/audit.js both` passed. Included prior Output, Jump and constrained keyboard cases.
- Captured the installed phone through a disposable XCUITest driver and the desktop with debug-only interaction instrumentation in a separate export. Initial Browse lookup occurred before the file picker settled. Retrying after it appeared succeeded. `python3 scripts/capture-gallery.py` matched all last values from 150 records, including the 49 original phone and 21 desktop keys. Fresh 56 phone and 24 desktop keys passed twice. Expanded 93 phone and 41 desktop keys retained distinct repeats and both previous Thinking samples. Both unchanged expanded audits exited 1 with identical output and eight findings. No new category of finding.
- **Fractional hits fail, touch passes.** Use prior phone4 captures 15 and 16 after rejecting, reopening and sending the two-line chip-row prompt. At 360 × 800, root 16 px, both themes and ordinary and stressed text, transcript (0,0,360,652) met action row (16,652,328,38). Thinking spanned x=16–344 and y=634.125–654.125. All eight combinations returned 6/9. The row took x=65.2, 180 and 294.8 at y=651.125. Playwright touchscreen taps at all 24 positions opened Thinking, resetting closed between taps. No unrelated click was dispatched. With Jump active and the summary scrolled fully into view both controls hit 9/9 in every combination and Thinking opened on all eight further taps. Preserve the eight audit findings separately from the touch result.

### Remaining gaps and recommended follow-up

Correct the SDK labels, make WebView and Files selectors unique, expose the settings controls and list rows before tapping, and investigate the refresh and streaming failures. Rerun the unchanged suite and forced-follow control before signing off. Correct the inventory reference. Retain the fractional findings for review. No production code, test baselines or tracked harness changed.

Skipped signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. Photos, Camera, privacy denial, physical networking transitions and stale route recovery remain unverified. Leave iOS 27.2 UIScene compatibility for owner review.

## phase-2b-1b7bb8a-03

Tested `1b7bb8aa0aade0cae1d799e74549645734069fd9` in a fresh detached worktree after confirming ancestry. Completed 2026-12-20 00:42:44 UTC.

**Verdict — fail.** The native suite builds and the unchanged pilot passes. Four of eight independent methods failed on their first iPhone 17 run. The fresh original gallery keys pass. Two additional desktop toast states fail geometry checks, separately from the eight retained Thinking findings.

### Environment and first attempts

- Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, dedicated English iOS 26.5 Simulators, Rust and Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34. Only synthetic loopback services and disposable storage.
- First ran `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO` with private DerivedData. Success. Linker warned that XCTest, libXCTestSwiftSupport and XCUIAutomation were built for 17.0 versus deployment 16.0. AppIntents metadata skipped. Flat enumeration found the pilot, four MobileTests and four IndependentBackendTests. No Swift label errors.
- `cargo test --locked --workspace` passed 1,713 including 252 behavior tests, zero ignored, matching Linux. Warnings for duplicate smoke example outputs and future incompatibility in block 0.1.6. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, build and two tests of the ios_sessions example, `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast`. iOS reported unfulfilled lint expectations in src/nav.rs at 265 and 401. The isolated desktop launch reached Settings.
- Setup used headless Simulators, software keyboards, tutorial dismissal and Done, then Browse in Files with only mobile-fixture.txt (24 bytes) in On My iPhone. An initial field-focus command was blocked by automatic review before execution. Used a coordinate tap on the empty field. No private endpoint contacted. Removed setup installations before testing.
- Ran the unchanged GooseTests/testConnectSendReplayAndSwipe first on a clean iPhone 17 with Code blank. Used the default Goose mock on 3285, ios_sessions before and after, and a separate pilot event log. Both observers passed, 17 events (12 lists, three loads, one prompt, one deletion), both Back to Chats taps, one execution, zero failures or skips.

### Native results

Used `xcodebuild test` with the same project, scheme and destination flags, one `-only-testing:GooseUITests/<class>/<method>` and a separate xcresult per install. Read summaries and exported attachments using xcresulttool. New full-fixture mocks per method, with loopback observers on 3285 and 4399 forwarding to 3286 and 4400 for independent message counts. Unused peers left unbound. First attempts below are from the checked-in target. Diagnostic copies are excluded.

- **DrawerAndRefresh failed at Phone.swift:548.** G-refresh returned page one, cursor page with Nightly, first page refresh error −32603, page one, the same cursor page with Nightly, then page one. The locked-database toast appeared, page two survived the error, both successful pulls removed it, and repagination worked. All seven headings passed. After the 14 pt short swipe, the list and certificate remained visible without a visible tray or confirmation. XCTest reported Rename hittable. In a separate diagnostic run that logged this assertion instead, all three Rename frames started at x=385 with width 84 on a 402 pt screen, all hittable. Delete began at x=469, none hittable. Full swipe, Cancel, opening the seed, Back and row survival passed there. Zero prompts in either run. The diagnostic loaded the seed once.
- **PickerCancellation failed at Phone.swift:498.** After entering both lines and tapping Attach, the live query lost index 1 while reading frames. Snapshots showed an offscreen Choose Files at (0,874,91,20) and one native item at (8,756,250,42). One load and zero prompts. A separate driver reading one immutable snapshot per menu found one visible item twice. Cancel, choose, remove and preservation of both lines passed with zero prompts.
- **ResumeDuringApproval passed.** G-abort recorded one prompt, two loads, one permission request and zero replies across Home, activation, termination, reconnect, replay and Dismiss. One original prompt, loss notice and no surviving approval. **GooseWithUnreachableCode passed** with one prompt, one load and a completed answer.
- **Standalone Code.** In each matrix cell, ran CodeWithoutGoose, CodeWithFileWithoutGoose and CodeWithUnreachableGoose independently. The text-only sidebar and chip-row cases passed 16/16. Each recorded one direct Send with keyboard up, the exact two-line text, the correct destination and no attachment. The unreachable-peer runs included one rejection each and no duplicate reply. The sidebar exposed both actions, the chip row neither. All eight file cases failed at the same index lookup as PickerCancellation, before sending. Separate snapshot-based trials on alternate loopback ports passed 8/8, each with one file caption, one file, and the exact 24 UTF-8 bytes including the exclamation mark and no newline. No diagnostic result replaces a stock failure.

### Keyboard and streaming matrix

The eight methods on iPhone 17 Large light plus seven further sets of four produced 36 first executions, 18 passed, 18 failed, zero skipped. Each combined case sent exactly two Goose prompts to one session (history and slow notool paragraphs), with no Code prompt before its failure. Each loaded once except the first SE Large light run, where the observer also logged a load before the fresh list. The previous forced-follow installation was still running on the other Simulator. Terminated it and explicitly terminated idle peers on subsequent switches. A separate clean SE Large light retry with just one load reproduced the same latest-line failure.

Each pair below is light / dark. The Jump column lists the last settled numbered label after the first Jump. Stop gives the last chunk observed at cancellation. Native rectangles are x,y,width,height in points, rounded. Code Send positions are sidebar text / diagnostic file / chip row. The values describe native frames only.

| Model and size | Jump | Stop | Combined failure | Code Send origins |
| --- | --- | --- | --- | --- |
| iPhone 17 Large | 18 / 19 | 24 / 25 | Jump after Stop | (335,414) for all three |
| iPhone 17 Accessibility XXXL | 20 / 20 | 26 / 26 | Jump after Stop | (335,335) / (335,238) / (335,335) |
| SE Large | unreached | unreached | first latest-line check | (308,244) / (308,190) / (308,244) |
| SE Accessibility XXXL | 20 / 20 | 26 / 26 | Jump after Stop | (308,203) / (308,196) / (308,203) |

- iPhone 17 screen and outer WebView 402 × 874, keyboard (0,583,402,233), Done (341,486,40,38) at Large and (335,486,46,38) at Accessibility XXXL. SE 375 × 667, keyboard (0,451,375,216), Done (314,354,40,38) and (308,354,46,38). Send and Stop measured 40 × 40 or 40 × 41. Stop origins at Large and Accessibility XXXL were (335,414) and (335,404) on 17, (256,282) and (316,272) on SE. Native Files menu frames on 17 were (8,756,250,42) and (8,671,370,126), on SE (8,583,250,42) and (8,496,343,186). Each had a single onscreen center. Offscreen Settings and session rows were reached by the independent Code tests. Web Inspector visualViewport values during editing and after Done were unavailable. The simulator proxy did not recognize the initial selector and the device-scoped attempt provided no inspector listener.
- WebKit exposed separate Line labels. On SE Large the first latest-line check failed at Phone.swift:399 before read-back. The recording showed the previous answer and Jump. With main (0,0,375,512), Line 11 was (16,967,52,23), growing to Line 14 (16,1075,55,23) in light and Line 15 (16,1111,55,23) in dark. Neither reached Stop.
- In the other cases Line 1 stayed within the two-point tolerance through growth. Jump returned to the latest line and Stop preceded Line 40. After Stop the keyboard-up swipe left Jump non-hittable at Phone.swift:30, so the final draft and Code assertions did not run. On 17 Large light, Line 24 remained at (16,334,56,23) in main (0,0,402,368), Jump at (342,323,44,45). The recording still showed the draft.
- **Control pair.** On 17 Large light the stock positive passed the streaming read-back stage, then failed later. In a disposable export bypassed only the at-bottom guard in src/viewport.rs and rebuilt iOS. This failed earlier, at the first read-back, with Jump unavailable as new chunks arrived and 40 chunks observed. Repeated the pair with the same separate diagnostic driver on another 17 Large light, using a deliberate drag from inside the transcript after Stop and snapshot-based Files selection. The clean app passed end to end. Line 1 stayed at (16,884,46,23) during growth, below the viewport, so this measures position rather than visibility. Line 19 settled after Jump, Stop ended at 25, the keyboard-up Jump at (342,315,44,45) returned to 25, the draft survived and the file send matched. The forced build again lost the first Jump after a successful setup. These controls establish a difference during streaming, leaving the stock post-Stop failure open.
### Integrated Code behavior

All 63 behavior::code cases passed, including delayed first sends, failed turns, reconnect reconciliation and patch ownership. Additionally drove the fast desktop shell from a separate export with debug interaction and capture instrumentation and a synthetic manager relay.

- Held the sidebar search prompt for eight seconds before forwarding, switched to the chip-row chat while Stop was visible, then returned. The chip-row history stayed separate. Only one prompt reached the sidebar route. The original text and its permission appeared on return. Rejected once. Marked both files reviewed, switched away and back, closed the relay connections and observed fresh session, permission and event reads. History returned, the permission stayed resolved without a second reply, and the review reopened with 2/2 marked.
- Refused the next create with HTTP 503 before forwarding. The app reported uncertain creation and kept the draft and Sonnet 4.5 selection. Retried Start a session once. Only one create reached the manager and one prompt reached the resulting chat. These mocks reuse message and part IDs. This covers one turn per synthetic session and an injected refusal, leaving real lost-response behavior and private-manager parity unverified.

### Browser and gallery

- Passed 62/62, zero skips, using `node --test` on the seven CI suites under scripts/tests (attachment-picker, chat-code-block, chat-recovery, chat-timestamp, code-jump, mobile-actions and session-settings). Passed `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 rows) and `node docs/audit.js both` on the checked-in gallery.
- Recaptured via an installed phone with a separate UI driver and the instrumented desktop export. Used scripts/capture-gallery.py in scratch only. All 70 original keys present. Each fresh audit below ran twice with byte-identical output.
- **Original keys pass.** Fresh values for 49 phone and 21 desktop keys passed. **Additional states fail.** The 82-key set (56 phone, 26 desktop) reported 1,080 findings, all in two new desktop toast states. Reproduce by capturing the uncertain-create toast in the new-session composer and the preparing-workspace toast on successful retry. At 480 × 560 with navigation closed and inspector open, check the window controls and input. Across configurations there were 468 chrome-slot findings, 576 input overlaps and 36 Jump overlaps. These are audit findings, not counts of failed real taps.
- **Expanded audit fails.** Retained distinct captures and the two earlier Thinking samples (92 phone, 52 desktop keys). 1,088 findings include the same 1,080 and eight fractional Thinking failures. At 360 × 800, root 16, light and dark, ordinary and long text, the summary spans y=634.125–654.125 and the action row starts at 652. Only 6/9 probes reached the summary. Playwright touchscreen taps at the affected positions opened Thinking 24/24 with zero unrelated actions. After scrolling, Thinking and Jump each reached 9/9 and eight further taps opened Thinking. Keep the geometry issue open separately.

### Follow-up and scope

Prioritize stable Files menu snapshots, swipe visibility within clipped rows, reader position and keyboard-up Jump. Recheck both new desktop toast captures at narrow widths and across the full audit. Repeat the unmodified suite after fixes. Preserve existing coverage, references and baselines.

Unrun by scope were signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. Photos, Camera, privacy denials, cellular and stale-route behavior remain open. Leave the iOS 27.2 UIScene issue for owner review. No production, signing, tracked harness or baseline changes.
