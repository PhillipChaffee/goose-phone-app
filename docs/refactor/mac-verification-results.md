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

## phase-2b-2777262-04

Tested `2777262b65122222f8ca23dddb0cb1ec16eeb5ab` at a fresh detached HEAD after confirming ancestry on origin/refactor/mobile. Completed 2026-12-20 02:02:17 UTC.

**Verdict — fail.** The pilot and seven of eight independent iPhone 17 Large light methods passed. The drawer and Files regressions from the third run cleared. The combined streaming test failed in all eight configurations. The preparing-workspace notice passed, but the desktop creation-error notice covered the input. Keep the separate Thinking findings open.

### Environment, build and pilot

- Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), iOS Simulator SDK 27.2, English iOS 26.5 on disposable iPhone 17 and SE (third generation). Rust and Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34. Isolated storage, full synthetic fixtures and loopback only.
- First built the tracked target with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO` and private DerivedData. Passed. XCTest, libXCTestSwiftSupport and XCUIAutomation linked against minimum 17.0 versus deployment 16.0. AppIntents metadata skipped. Flat enumeration found the pilot and all eight methods.
- `cargo test --locked --workspace` passed 1,713 including 252 behavior tests, zero ignored, no count difference. Warnings for the two smoke example outputs and future incompatibility in block 0.1.6. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, build and two tests of the ios_sessions example, `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast`. iOS warned of unfulfilled lint expectations at src/nav.rs 265 and 401. The isolated desktop launch reached Settings.
- Headless devices with software keyboards, tutorial and Done completed, Files opened with just mobile-fixture.txt (24 bytes) in On My iPhone. Removed setup installs. First clean GooseTests/testConnectSendReplayAndSwipe with Code blank passed unchanged. One execution, no failures or skips. Both Back to Chats taps, ios_sessions before and after checks and the separate event log passed. Twelve lists, three loads, one prompt and one deletion.
- Used `xcodebuild test` with the same project, scheme and destination flags, one `-only-testing:GooseUITests/<class>/<method>` and one result bundle per fresh install. Terminated idle peers before runs and the app after each test. Started new mocks per method. Independent loopback observers on 3285 and 4399 forwarded to 3286 and 4400 and recorded counts and payload matches. Unused endpoints stayed unbound. Checked summaries and attachments via xcresulttool. All diagnostic builds and drivers below are separate from first attempts.

### Drawer, picker and interruption

- **DrawerAndRefresh passed.** G-refresh returned page one, a cursor page including Nightly, refresh error −32603 with the locked-database toast, successful first page, the same cursor with Nightly again and another successful first page. Page two survived the error and cleared on both successes. All seven destinations passed. The short drag left Rename and Delete clipped on the certificate row. Full swipe, Cancel, seed open, Back and row survival passed. One load and no prompts.
- **PickerCancellation passed.** Each snapshot had one visible enabled Files choice. Cancel preserved both lines. Choosing then removing the fixture also preserved both lines. One load and no prompts.
- **ResumeDuringApproval passed.** One prompt, two loads, one permission request and zero replies across Home, activation, termination, reconnect, replay and Dismiss. One original prompt, loss notice, no live permission. **GooseWithUnreachableCode passed** with one prompt, one load and a completed answer.

### First-attempt matrix

One clean install per method. Across the eight methods on 17 Large light and seven further sets of four, 28 of 36 passed, 8 failed and none skipped. Each row gives the two themes in light / dark order. Values are rounded native x,y,width,height in points. Send origins are for text-only sidebar, sidebar with file and chip-row respectively.

| Device and size | Combined keyboard and follow | Stop origin | Code Send origins |
| --- | --- | --- | --- |
| 17 Large | FAIL / FAIL after second Jump | (335,414) | (335,414) for all three |
| 17 Accessibility XXXL | FAIL / FAIL on initial follow | (283,404) | (335,335) / (335,238) / (335,335) |
| SE Large | FAIL / FAIL on initial follow | (256,282) | (308,244) / (308,190) / (308,244) |
| SE Accessibility XXXL | FAIL at anchor / FAIL on initial follow | (316,272) | (308,203) / (308,196) / (308,203) |

- **Independent Code.** All 24 passed, eight each for CodeWithoutGoose, CodeWithFileWithoutGoose and CodeWithUnreachableGoose. Each direct Send occurred with the software keyboard up. Checked exact two-line caption, one request to the intended session and only the chosen parts on the mock host. The file case carried mobile-fixture.txt with exactly 24 decoded bytes and no newline. The two sidebar cases exposed both actions. The unreachable-Goose case reached the chip row without actions and posted one rejection per run. Offscreen Settings and list controls were reachable.
- 17 screen and outer WebView 402 × 874, keyboard (0,583,402,233), Done (341,486,40,38) at Large and (335,486,46,38) at Accessibility XXXL. SE 375 × 667, keyboard (0,451,375,216), Done (314,354,40,38) and (308,354,46,38). Stop and Send measured 40 × 40 or 40 × 41. No stock Web Inspector measurements. Separate viewport traces follow.
- Each combined method loaded once and delivered two prompts to one Goose session (history and slow notool paragraphs). Numbered labels were separate. No combined Code prompt before the failures.
- **17 Large.** After Done, Line 11 was visible. The visible Line 8 and Line 1 stayed fixed within two points during growth. First Jump settled at Line 20 / 19. Refocus showed Line 25 / 24 and Stop canceled at 26 / 25. The keyboard-up Jump at (342,315,44,45) was tapped. The last line started at y=737 in a 737 pt transcript with Jump hidden, failing Phone.swift:399. The tracked test stopped before draft and Code assertions.
- **Initial follow.** On SE Large both themes failed before read-back at Phone.swift:399. Line 11 was (16,967,52,23) and Line 14 (16,1075,55,23) in main (0,0,375,512). On 17 Accessibility XXXL both themes showed Line 11 (16,1778,150,65) then Line 15 (16,2158,158,65) in main (0,0,402,620). Jump was hittable. Stop was not reached.
- **SE Accessibility XXXL.** Light passed the position checks then failed at Phone.swift:443 with an invalid activation point for Line 10 despite a snapshot at (16,294,163,65). Header (16,28,343,108), main (0,0,375,447), Jump (315,447,44,45). Dark failed at the initial check with Jump hittable and Line 11 at (16,764,150,65) through Line 14 at (16,1049,159,65) in main (0,0,375,447). Lines 11 and 12 briefly returned empty frames with infinite coordinates. SE Large light also had a transient empty Line 11 frame.
### Isolated controls and instrumented reproductions

These are separate from the counted trials. The diagnostic ports forwarded only to fresh, isolated mocks. No tracked test changes.

- **Read-back control on 17 Large light.** In a disposable export bypassed only the at-bottom early return in src/viewport.rs and rebuilt with `dx build --ios`. The tracked method then failed at Phone.swift:30 at the first read-back. Jump never became hittable, with 40 chunks observed. The clean app passed that stage and failed later. For an independent pair, stopped a separate copy of the test at the end of checkFollowWhileStreaming. Its first clean attempt reported Line 1 y changing from 377 to infinity. The forced build failed at the first Jump after Line 11. The unchanged clean repeat passed with visible Line 8 fixed and Line 19 settled after Jump. This isolates the forced-follow fault. It does not establish an end-to-end pass.
- **Draft and integrated Code.** A continuation attempt first failed the initial latest-line check on 17 Large light (Line 11 at y=851 versus main height 685). Continuing after failures from the beginning in a separate trial recorded both the initial and final latest-line failures. After two Jumps and Stop at 29 the two-line draft matched, the original prompt appeared once and the subsequent Code send delivered the exact caption and 24 bytes once.
- **Timing on SE Large.** Instrumented an exported app to sample visualViewport, DOM bounds, scroll and focus events. Relative to the first Line 1 sample, about 10.75 s earlier the transcript scrolled from 177 to 0 after the history turn, leaving a 255 px bottom gap and follow false. On the timed send focus left at −2,493 ms. Scroll events at −2,473 and −2,445 ms left scrollTop at 264 with a 78 px gap. Refocus at −1,894 ms and resize at −1,845 ms returned the viewport to 375 × 339. Line 1 started at y=587 in a 236 px transcript. At +5,456 ms the draft lost focus and at +5,505 ms the viewport returned to 375 × 667. ScrollTop stayed 264 through growth. The native diagnostic recorded header (16,28,343,54), Jump (315,511,44,45), main (0,0,375,512) and Line 15 (16,1111,55,23).
- **Timing on 17 Large.** The first two instrumented attempts produced invalid activation points for Lines 20 and 19 after the first Jump. A geometry-only diagnostic omitted the latest-line hittability query. At the second Jump, focus left at click time. A scroll 15 ms later reached zero gap. At +32 ms the viewport changed from 402 × 471 to 402 × 874. At +48 ms the transcript reached 737 px with scrollTop 1011 and scrollHeight 1782. Follow remained true and Jump disappeared despite a 34 px gap. Native header (16,70,370,54), Jump (342,692,44,45), main (0,0,402,737), Line 25 (16,737,56,23). These are instrumented observations, not stock Web Inspector measurements.
- **Accessibility XXXL.** On 17 the trace showed scrollTop 2028 with a 588 px gap at Line 1, viewport 402 × 471, reverting to 402 × 874 after Done. Header (16,70,370,108), Jump (342,620,44,45), main (0,0,402,620), Line 15 (16,2158,158,65). On SE the trace followed initial chunks at zero gap in a 375 × 339 viewport. Line 10 remained fixed, Jump reached Line 19 and Stop ended at 25. At the second drag Phone.swift:411 reported no exposed transcript. The header was a side rail (4,20,94,171) to the left of main (102,20,273,151), but the driver used its bottom edge at 191 as a vertical cutoff. Jump measured (315,127,44,44), last DOM paragraph (110,84,257,87). A separate driver accounting for horizontal intersection first failed before the drag at Line 11 y=764 in a 447 pt transcript. Its forced control failed to expose the first Jump. With failures allowed to continue, the modified drag reached the keyboard-up Jump check after stopping at 25, but the button remained non-hittable at (315,127,44,45). Adjusting the header cutoff alone did not establish a pass.

### Browser and gallery

- Passed 68/68 with no skips using `node --test` on the nine CI suites in scripts/tests (attachment-picker, chat-code-block, chat-recovery, chat-timestamp, code-jump, mobile-actions, session-settings, chat-follow and desktop-code-toast). Passed `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 rows) and unchanged `node docs/audit.js both` on the original gallery.
- Collected installed-phone DOM through a separate UI driver and desktop DOM via a disposable fast build with diagnostic interaction instrumentation. Used scripts/capture-gallery.py in scratch. Each fresh audit ran twice with byte-identical output. All 70 original keys (49 phone, 21 desktop) with fresh values passed. The 81-key set (56 phone, 25 desktop) produced 192 findings, all desktop-code-list-toast-compose input overlaps.
- **Reproduction.** On desktop start a new Code session with a draft and model selected. Refuse one create with a synthetic HTTP 503 before forwarding. The live region reports uncertain creation. Keep the selection and retry once. One create reaches the manager and the preparing-workspace notice appears. At 480 × 560 with navigation closed and inspector open the first notice is (120,424,240,48) above the input in paint order, overlapping (17,387,446,108). The input receives 8/9 hits. The notice span receives the center at (240,441). Hiding the notice restores 9/9. The notice itself receives 9/9. The successful retry notice, input and Jump each receive 9/9.
- The first supplemental desktop probe queried an absent Jump on the creation form. Scoping Jump to the chat then exposed the input failure. A further measurement recorded overlap across all 12 width and panel combinations in the focused desktop test. At 480 with both panels open the first notice also intersected the sidebar. Neither notice produced a live-region overflow, window-control collision or short scrim. The successful retry state passed. Use the captured composer as well as the synthetic new-session fixture.
- **Expanded audit.** 132 keys (91 phone, 41 desktop), including distinct captures and both retained Thinking samples, yielded 200 findings. The eight additional failures are fractional hit tests at 360 × 800, root 16, both themes, ordinary and long text. The action row intercepted three probes per sample. Separate touchscreen checks opened Thinking 24/24 with zero unrelated actions. After scrolling, Thinking and Jump each reached 9/9 and eight further taps opened Thinking.

### Follow-up and scope

Check the history-to-draft scroll transition and bottom gap after keyboard dismissal. Distinguish a side header from an overlapping header and capture stable accessibility frames before asserting hittability. Check the real failed-create composer and narrow sidebar before visual sign-off. Repeat the tracked matrix after fixes.

Unrun by scope were signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. Photos, Camera, privacy denials, cellular and stale routes remain open. Leave iOS 27.2 UIScene compatibility for owner review. No production, signing, tracked harness, gallery or baseline changes.

## phase-2b-f0fbbd4-05

Tested `f0fbbd42e23e5109a875bfc07025cc0cc2a38df0`. Verification completed 2026-12-20 03:33:55 UTC.

**Verdict — fail.** The clean pilot passed. Of 36 independent first attempts, 28 passed, eight failed and none skipped. Seven of eight methods passed on iPhone 17 Large light. The combined streaming method failed on every configuration. Desktop creation notices passed. The expanded audit still flags the retained Thinking samples.

### Build, environment and pilot

- Confirmed ancestry before testing in a detached worktree. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, iOS 26.5 on disposable iPhone 17 and SE (3rd generation). Rust/Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34. Synthetic loopback traffic and isolated app storage.
- Built the unchanged target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO` using separate DerivedData. Passed. Enumeration found all nine tests. XCTest, libXCTestSwiftSupport and XCUIAutomation linked for 17.0 against deployment 16.0. AppIntents metadata generation skipped.
- `cargo test --locked --workspace` passed 1,713 including 252 behavior cases, zero ignored, matching both expected counts. Warnings included smoke output collisions and future incompatibility in block 0.1.6. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, build and two tests of the ios_sessions example, `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast`. Unfulfilled lint expectations at src/nav.rs 265 and 401. Desktop reached Settings with private storage.
- Primed the software keyboard and Files with only mobile-fixture.txt (24 bytes), removed setup apps, then ran the unchanged Goose pilot first on a clean 17 with Code blank. One pass, zero skips, two Back to Chats taps. Both ios_sessions checks and independent event log passed with 12 lists, three loads, one prompt and one deletion.
- Ran `xcodebuild test` with the same project, scheme and destination options and a single `-only-testing:GooseUITests/<class>/<method>` per trial. Inspected xcresulttool summaries and attachments. Fresh installs and mock processes, idle test peers terminated, unused services unbound. Independent observers forwarded loopback 3285 and 4399 to 3286 and 4400 and checked events and payloads.

### Standalone iPhone 17 Large light checks

- Drawer passed. The paginated list returned the injected −32603, recovered and loaded page two again. Visited Code, Recipes, Skills, Scheduler, Extensions, Settings and Chats. On the certificate row the 14 pt drag left both Rename and Delete clipped at the trailing edge. Full swipe, Delete, Cancel, opening the seeded chat and Back preserved that row. One load and no prompt or deletion.
- Picker passed. Cancel and selection followed by removal preserved the two-line draft with no transcript copy, one load and no send. Approval interruption passed with one prompt, two loads, one permission request and zero answers across background, activation and forced reconnect. The original prompt appeared once.
- With Code unreachable, Goose sent one prompt and loaded once, with one transcript occurrence.

### First attempts on iOS 26.5

Reproduce with MobileTests/testKeyboardAndFollow. Send `notool history`, wait for completion, send `slow notool paragraphs` directly from history, edit a multiline draft and tap Done. Check follow during growth, drag away, verify a stable reader anchor, Jump, refocus, Stop, drag and Jump with keyboard up. Failure locations below refer to Driver/Phone.swift. Y intervals are exposed snapshot bounds in points.

| Device | Size | Theme | Combined method, first failure |
| --- | --- | --- | --- |
| 17 | Large | Light | :440 after two Jumps and Stop at 25. Line 25 at y=737–760 missed 124–737. |
| 17 | Large | Dark | :440 after Done. Line 14 at y=959–982 missed 124–685. |
| SE | Large | Light | :440 after Done. Line 14 at y=1075–1098 missed 82–512. |
| SE | Large | Dark | :451 on refocus after first Jump. Line 24 settled but Jump remained hittable. Stop at y=282–322 cleared Done at 354 and keyboard at 451. |
| 17 | Accessibility XXXL | Light | :440 after Done. Line 15 at y=2158–2223 missed 178–620. |
| 17 | Accessibility XXXL | Dark | :440 after Done. Line 15 at y=2158–2223 missed 178–620. |
| SE | Accessibility XXXL | Light | :30 after Stop at 25. Jump stayed unavailable after both keyboard-up drags. |
| SE | Accessibility XXXL | Dark | :30 after Stop at 25. Same missing Jump. In both themes Stop occupied y=272–313 above Done at 354. |

Each combined attempt recorded one load and two prompts in the same Goose session. Three reached cancellation before Line 40. All eight stopped before checking the retained draft and sending the subsequent Code file, with zero combined Code sends. The 17 Large light keyboard-up Jump at (342,315) measured 44×45 pt and cleared Done at y=486.

All 24 independent Code keyboard trials passed, one of each method per configuration. CodeWithoutGoose and CodeWithUnreachableGoose each sent eight exact two-line text prompts. CodeWithFileWithoutGoose sent eight exact two-line captions, each with one byte-for-byte match to the 24-byte fixture through the unique visible Files menu target. Each trial recorded one message load and one prompt_async, one matching transcript entry and one reply. Only unreachable-Goose trials posted permission responses, exactly eight rejections. All captured controls cleared Done and the keyboard. Across the 36 trials Goose recorded 18 prompts, 13 loads, one permission request and no permission answers. No counted trial needed a setup retry.

### Controls and instrumented reproductions

All diagnostics used separate scratch copies. No extra Jump before the second Send. The full forced-follow build bypassed the away-from-bottom guard in src/viewport.rs and failed on 17 Large light waiting for Jump after the first history drag. For a matched shorter control, stopped the same driver after checkFollowWhileStreaming and logged settled snapshots. The first normal attempt already missed Line 14 (y=959, exposed y=124–685). The forced build reached Line 11 but lost Jump on drag. A separate clean repeat passed, keeping Line 8 at y=649 as the latest advanced 15→17 and settling Line 20 after Jump. This discriminates forced follow at the reading stage only.

The diagnostic app sampled DOM events and geometry, with separate test ports and snapshot logging. Triples below are scrollTop / scrollHeight / clientHeight in CSS pixels. Times are relative to the indicated click.

- **17 Large light.** At Send, focus left the textarea at 412/780/368. By +48 ms visualViewport grew from 402×471 to 402×874 and scrolling settled at 130/867/737. With the keyboard up the effective bottom inset was 0 while the environment inset stayed 34. Done restored 34 and briefly left a 34 px gap at 429/1200/737. Growth caught up. Line 11 was visible, Line 8 held at y=649 during growth, Jump exposed Line 20 and refocus showed Line 25 at y=304 within y=124–368. Stop at Line 26 changed 1480/1848/368 to 1047/1818/737 by +48 ms. After refocus and drag the keyboard-up Jump blurred the textarea, moved from 1330/1818/316 to 1450/1818/368 at +15 ms, resized at +32 ms and returned to 1047/1818/737 by +48 ms. Follow stayed true with a 34 px gap for 16 seconds. Line 26 began at y=737, outside y=124–737.
- **SE Large light.** Send from history at 0/741/236 briefly set follow true, then false by +17 ms at 501/828/236. The viewport expanded from 375×339 to 375×667 with both insets zero. At +49 ms the gap was 78 at 264/854/512. Refocusing and Done left scrollTop at 264 while content grew to 1979. Line 14 at y=1075 missed y=82–512. No Stop or Jump reached. The 17 Accessibility XXXL light trace also lost follow after Send, from zero gap at +19 ms to 336 at +43 ms (1830/2786/620). Line 15 reached y=2356 outside y=178–620.
- **SE Accessibility XXXL light.** Send at 844/3207/151 recovered to 2399/2898/499 by +41 ms. Done exposed Line 11. Line 10 stayed at y=314 during growth and Jump exposed Line 20. On refocus the left 102 pt was a side rail, leaving x=102–375 and y=20–171. Line 25 at y=65–129 fit. Stop at Line 26 changed 5946/6097/151 to 4929/5428/499 within 48 ms, gap zero. After refocus two short drags left 5881/6067/151 with follow still true. Jump never became hittable.

### Browser and gallery

- Passed 75/75 with zero skips via `node --test` on scripts/tests/{attachment-picker,chat-code-block,chat-recovery,chat-timestamp,code-jump,mobile-actions,session-settings,chat-follow,desktop-code-toast}.js. Passed `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 rows) and the original `node docs/audit.js both`.
- Recaptured both shells with disposable capture helpers. The desktop Code list sent a four-row draft with Sonnet 4.5 selected. A loopback proxy refused the first creation with 503 before forwarding. The uncertainty notice retained the draft in .home-dock .input. One retry forwarded one creation with the chosen model and produced one asynchronous prompt and the preparing-workspace notice.
- Replayed the focused suite against fresh desktop-code-list-toast-compose and desktop-code-chat-toast DOM and a separate synthetic notice on fresh desktop-code-new. All three passed at 480×560, 704×760, 972×800 and 1440×860 with sidebar/inspector closed/open, closed/closed and open/open. No input overlap, clipping, status or titlebar conflict, partial scrim or sidebar obstruction. Closed-sidebar hit tests passed 9/9 for toast and input, plus Jump on chat only. At 480×560 closed/open the list and chat inputs ended at y=455 and 459 respectively, both notices starting at 520.
- Exported with `scripts/capture-gallery.py` and repeated the unchanged audit twice per dataset. Outputs matched byte for byte within each pair. All 70 original keys freshly captured and the 82-key fresh set both passed. The expanded 131 keys (90 phone, 41 desktop) failed twice with eight findings confined to the two retained Thinking samples, 360×800 at 16 px in both themes and text variants. The action row intercepted three of nine fractional probes per case. After scrolling and after Jump all nine hit. Separately, touchscreen taps opened Thinking 24/24 with zero unrelated actions and eight successful Jump checks. No threshold, ledger, reference or baseline edits.

### Remaining gaps and follow-up

Prioritize the follow transition when sending from history, then reconcile the final scroll position with safe-area restoration after keyboard dismissal. On SE check whether the post-Stop gesture crosses the follow threshold and why Jump can remain hittable over a visible latest line. Repeat the full combined method through the draft and Code assertions after fixes. Retain both Thinking samples for hit-testing review.

Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux remain unrun. Leave the iOS 27.2 UIScene decision to the owner.

## phase-2b-0c79ca3-06

Tested `0c79ca300b592c7f1a5a22fb8dfbd30114b0f5ad`. Verification completed 2026-12-20 05:40:33 UTC.

**Verdict — fail.** The unchanged pilot and all eight iPhone 17 Large light methods passed. The 36 independent first attempts yielded 32 passes, four failures and zero skips. The 17 passed all four combined streaming trials. The SE failed at refocus on Large and at post-Stop displacement on Accessibility XXXL in both themes. Fresh gallery checks passed. The expanded audit still flags the retained Thinking samples.

### Build, environment and pilot

- Confirmed ancestry before testing in a detached worktree. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, iOS 26.5 on disposable iPhone 17 and SE (3rd generation). Rust/Cargo 1.98.0, Dioxus CLI 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34. Synthetic loopback traffic and isolated app storage.
- Built the unchanged target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO` using separate DerivedData. Passed. Enumeration found all nine tests. XCTest, libXCTestSwiftSupport and XCUIAutomation linked for 17.0 against deployment 16.0. AppIntents metadata generation skipped.
- `cargo test --locked --workspace` passed 1,713 including 252 behavior cases, zero ignored, matching both expected counts. Warnings included smoke output collisions and future incompatibility in block 0.1.6. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, build and two tests of the ios_sessions example, `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast`. Unfulfilled lint expectations at src/nav.rs 265 and 401. Desktop reached Settings with private storage.
- Primed the software keyboard and Files with only mobile-fixture.txt (24 bytes), removed setup apps, then ran the unchanged Goose pilot first on a clean 17 with Code blank. One pass, zero skips, two Back to Chats taps. Both ios_sessions checks and independent event log passed with 12 lists, three loads, one prompt and one deletion.
- Ran `xcodebuild test` with the same project, scheme and destination options and a single `-only-testing:GooseUITests/<class>/<method>` per trial. Inspected xcresulttool summaries and attachments. Fresh installs and mock processes, idle test peers terminated, unused services unbound. Independent observers forwarded loopback 3285 and 4399 to 3286 and 4400 and checked events and payloads.

### Standalone iPhone 17 Large light checks

- Drawer passed. The paginated list returned the injected −32603, recovered and loaded page two again. Visited Code, Recipes, Skills, Scheduler, Extensions, Settings and Chats. On the certificate row the 14 pt drag left both Rename and Delete clipped at the trailing edge. Full swipe, Delete, Cancel, opening the seeded chat and Back preserved that row. One load and no prompt or deletion.
- Picker passed. Cancel and selection followed by removal preserved the two-line draft with no transcript copy, one load and no send. Approval interruption passed with one prompt, two loads, one permission request and zero answers across background, activation and forced reconnect. The original prompt appeared once.
- With Code unreachable, Goose sent one prompt, loaded once and displayed one matching transcript entry.

### First attempts on iOS 26.5

To reproduce, run MobileTests/testKeyboardAndFollow on a clean installation. Send `notool history`, wait for completion and send `slow notool paragraphs` directly from history. Edit the multiline draft and tap Done. Check the latest line, drag into history, verify a stable reader anchor during growth, Jump, refocus, Stop, then drag and Jump with the keyboard up. Check the draft again before switching to Code and sending the file.

| Device and size | Light | Dark |
| --- | --- | --- |
| 17 Large | Passed | Passed |
| 17 Accessibility XXXL | Passed | Passed |
| SE Large | Jump hittable at Line 24 | Jump hittable at Line 24 |
| SE Accessibility XXXL | 0 pt displacement | 0 pt displacement |

All eight combined trials recorded one Goose load and two prompts in the same session. On both themes at both sizes, the 17 canceled at Line 25, exceeded 48 pt on the post-Stop drag, tapped Jump twice, preserved the draft and sent the exact Code file once. On SE Large the refocus assertion at Driver/Phone.swift:451 failed before Stop. On SE Accessibility XXXL both themes canceled at Line 26 but failed at :523 after two pans, before the keyboard-up Jump. None of the four SE attempts reached the draft and Code assertions. These are first attempts with no setup retries.

All 24 independent Code keyboard trials passed. With Goose blank, eight text trials and eight file trials each sent one exact two-line caption. Each file trial selected the unique visible Files target and uploaded the exact 24 bytes once. With Goose unreachable, each of eight trials rejected one permission request and sent one text prompt. Each standalone trial recorded one message load, one prompt_async, one matching transcript entry and one reply. Across all 36 trials the observers counted 28 Code sends (16 text, 12 with files), eight Code rejections, 18 Goose prompts, 13 Goose loads, one Goose permission request and zero Goose answers.

### Forced follow and instrumented reproductions

The unchanged 17 Large light trial passed end to end. The matched forced-follow build bypassed only the away-from-bottom return at src/viewport.rs:263. It failed as expected at Driver/Phone.swift:30 waiting for Jump on the first history drag. Both sent history and then the streaming prompt directly.

A separate diagnostic driver logged snapshots and routed traffic to isolated ports. A disposable debug build recorded scroll, resize, focus, touch, button, pin and follow events. The first probe build failed because double quotes in the added JavaScript ended a Rust string. Changing those probe labels to single quotes allowed the build to pass. No tracked file changed. Triples below give scrollTop / scrollHeight / clientHeight in CSS pixels. Times are relative to the specified click.

- **SE Large light.** Send from history at 0/741/236 regained follow by +16 ms at 592/828/236. visualViewport grew from 375×339 to 375×667. At +34 ms the previous pin (592, height 236) became 264/854/564. The 26 px gap closed at +48 ms with top 290 and follow true. Both bottom insets stayed zero. Done exposed Line 11. Line 8 held at y=476 as content grew. Jump exposed Line 19. On refocus, Line 24 at y=181–203 fit y=80–236 but XCTest still reported Jump hittable. The probe showed zero opacity, with follow true until much later during failure collection. The first unexpected loss of follow was +33,694 ms after Send at Line 40, from pin (2041, height 236) to 611/2283/236. That late sample cannot explain the earlier assertion.
- **SE Large continuation.** In a separate diagnostic only, logged Jump hittability instead of asserting it. The check again returned true on refocus at Line 25. Stop at 26, then drag moved the paragraph from 131 to 375 pt relative to the viewport, a 244 pt change. Pin 1543 at height 236 became 1537, then follow switched off at 1490/1779/236, gap 53. Jump settled Line 26 at y=530–553 in y=82–564. Retained draft and exact file send passed.
- **SE Accessibility XXXL light.** Line 11 after Done, Line 10 stable at y=314, Line 20 after Jump, Line 25 at y=65–129 on refocus. The 102 pt left rail left x=102–375 and y=20–171 for the transcript. Stop at Line 26 changed 5946/6097/151 to 4929/5428/499 by +34 ms. Refocus restored 5916/6067/151. Both pans from (302,30) to (302,344) registered touches and left the same pin, no follow change. Line 26 stayed y=95–159, 75 pt below the viewport top. Displacement was zero twice, below the required >48 pt. No second Jump reached.
- **17 Large light.** Send at 412/780/368. As visualViewport changed from 402×471 to 402×874, pin (499, height 368) became 96/867/737 at +33 ms and recovered to top 130 by +47 ms. Done exposed Line 11, Line 8 held at y=649 and Jump exposed Line 20. Line 25 fit y=124–368 on refocus. Stop at 26 changed 1480/1848/368 to 1081/1818/737 by +33 ms. The post-Stop drag moved Line 26 from 210 to 542 pt relative to the viewport, a 332 pt change. Pin 1450 at height 368 became 1444 and follow switched off at 1400, gap 50. Jump blurred the textarea and restored 1450/1818/368 by +15 ms. The effective inset returned from 0 to 34 while the environment inset stayed 34. At +34 ms the top was 1047 with 34 px remaining. At +48 ms it was 1081 with zero gap and follow true. Line 26 settled at y=703–726 inside y=124–737.
- **17 Accessibility XXXL light.** Send from 406/2536/303 regained follow at 2233/2536/303 by +17 ms. Line 11 after Done, Line 10 stable at y=487, Line 19 after Jump and Line 24 inside y=150–303 on refocus. Stop at 25 changed 4896/5199/303 to 4549/5221/672 by +31 ms. Drag moved the paragraph 306 pt, from 76 to 382 relative to the top. Pin 4866 at height 303 became 4860 and follow switched off at 4815, gap 51. Jump restored follow, then inset restoration left 4463/5221/672 at +34 ms and 4549/5221/672 at +48 ms. Both 17 traces passed through the Code upload.

All measured post-Stop pans kept the keyboard and Done present with the textarea still focused. No pan produced a composer click, focus transition or Done activation. The successful keyboard-up Jumps dismissed the keyboard on tap.

### Browser and gallery

- Passed 80/80 with zero skips via `node --test` on scripts/tests/{attachment-picker,chat-code-block,chat-recovery,chat-timestamp,code-jump,mobile-actions,session-settings,chat-follow,desktop-code-toast}.js. Passed `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 rows) and the original `node docs/audit.js both`.
- Recaptured both shells with disposable capture helpers. The first desktop capture stalled after Send in a hidden window and the command probe timed out. Retained its captures and restarted with fresh isolated storage and a fresh Goose mock. The desktop Code list sent a four-row draft with Sonnet 4.5 selected. A loopback proxy refused the first creation with 503 before forwarding. The uncertainty notice retained the draft in .home-dock .input. One retry forwarded one creation with the chosen model and produced one asynchronous prompt and the preparing-workspace notice.
- Replayed the focused suite against fresh desktop-code-list-toast-compose and desktop-code-chat-toast DOM and a separate synthetic notice on fresh desktop-code-new. All three passed at 480×560, 704×760, 972×800 and 1440×860 with sidebar/inspector closed/open, closed/closed and open/open. No input overlap, clipping, status or titlebar conflict, partial scrim or sidebar obstruction. Closed-sidebar hit tests passed 9/9 for toast and input, plus Jump on chat only. At 480×560 closed/open the list and chat inputs ended at y=455 and 459 respectively, both notices starting at 520.
- Exported with `scripts/capture-gallery.py` and repeated the unchanged audit twice per dataset. Outputs matched byte for byte within each pair. All 70 original keys freshly captured and the 81-key fresh set both passed. The expanded 139 keys (89 phone, 50 desktop) failed twice with eight findings confined to the two retained Thinking samples, 360×800 at 16 px in both themes and text variants. The action row intercepted three of nine fractional probes per case. After scrolling and after Jump all nine hit. Separately, touchscreen taps opened Thinking 24/24 with zero unrelated actions and eight successful Jump checks. No threshold, ledger, reference or baseline edits.

### Follow-up and scope

Investigate why XCTest sees a hittable Jump at refocus on SE Large even when the DOM reports zero opacity. On SE Accessibility XXXL check the drag start against the transcript hit area beside the rail and measure whether WebKit receives a pan. Keep the distance threshold and repeat both themes through the retained draft and Code send. Keep the two Thinking cases open for fractional hit testing.

Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux remain unrun. Leave iOS 27.2 UIScene compatibility to the owner.

## phase-2b-639d2d4-07

Tested `639d2d4a31bed8a2dcbfb3cd0afb67d0a019e40e` after verifying ancestry on origin/refactor/mobile. Completed 2026-12-20 06:14:53 UTC.

**SE streaming failed, 3/4 first attempts passed. Replay calibration passed**, including the missing-answer control and clean restoration. The SE failure occurred after Done, before the first history drag. The instrumented repeat passed and is excluded from first attempts.

### Environment and preparation

- Detached worktree on Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, iOS 26.5, Rust and Cargo 1.98.0, Dioxus CLI 0.7.10 and Python 3.13.3. Disposable headless SE (3rd generation) and 17 with software keyboards, tutorial dismissed and Done checked. Fresh unseeded installs, local synthetic traffic only.
- Passed `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins` and `dx build --ios`. Unfulfilled lint expectations at src/nav.rs 265 and 401. Both schemes passed `xcodebuild build-for-testing` and `test-without-building -enumerate-tests -test-enumeration-style flat`. GooseUITests enabled the original nine methods only. GoosePerformance enabled only the replay method. XCTest, libXCTestSwiftSupport and XCUIAutomation linked for iOS 17 against deployment 16. AppIntents metadata extraction skipped.
- Used `xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme <scheme> -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO` with the single selectors below. Inspected xcresulttool summaries and attachments. No skips in executed methods. The initial disposable setup helper and later diagnostic driver builds each omitted the relative v1.json resource. Both failed before execution. Restoring the manifest layout in each scratch copy fixed the builds. No tracked harness or baseline changes.

### SE first attempts

Used GooseUITests with `-only-testing:GooseUITests/MobileTests/testKeyboardAndFollow`. Primed Files with the single 24-byte mobile-fixture.txt in On My iPhone. Each run had separate output, fresh full mocks and loopback observers on 3285 and 4399 forwarding to 3286 and 4400. The Goose event log and observer agreed on one load and two prompts in the same session per run. Code payload checks decoded the attachment and compared all bytes and the two-line caption.

| Size | Theme | Result | Stop | Exact Code uploads |
| --- | --- | --- | --- | --- |
| Large | Light | Pass | Line 25 | 1 |
| Large | Dark | Pass | Line 25 | 1 |
| Accessibility XXXL | Light | Fail at Phone.swift:474 | Unreached | 0 |
| Accessibility XXXL | Dark | Pass | Line 25 | 1 |

- Reproduce with `notool history` followed directly by `slow notool paragraphs` from history. Edit the draft and tap Done. In Accessibility XXXL light, the latest paragraph did not settle inside the transcript. Exposed (x,y,w,h) was (0,136,375,311). Line 11 was (16,764,150,65) and Line 15 was (16,1144,158,65). Later checks were unreached. No extra Jump preceded Send.
- All three passes verified a visible latest line, stable reading anchor through growth, first Jump, refocus without hittable Jump, cancellation before Line 40, keyboard-up displacement strictly over 48 pt, second Jump, retained draft and single file send. The keyboard-up pan ran from (187.5,135.3) to (187.5,344) at Large and (238.5,73.7) to (238.5,344) at Accessibility XXXL.
- **Forced-follow control passed.** Matched Large light with a separate build bypassing only the away-from-bottom guard at src/viewport.rs:263. After the first drag from (276.25,92) to (276.25,222), Jump was missing at Phone.swift:11 as expected. One load, two prompts, no upload.

### Separate Accessibility XXXL light diagnostic

- The instrumented repeat passed with one load, two prompts and one exact upload. Line 11 was visible after Done. Line 10 held y=314 during growth, Jump exposed Line 20 and refocus exposed Line 25 at y=65–129. The 102 pt left rail left a transcript of (102,20,273,151). At refocus XCTest found no Jump accessibility element or frame. Its DOM rectangle was (315,127.1,44,44), opacity 0, visibility hidden, follow true.
- Stop occurred at Line 26. The pan started on a paragraph at (238.5,73.5) and ended at (238.5,344), with 65 touch moves and no cancellation. Scroll top changed from 5916 to 5656 at scroll height 6067 and client height 151. Follow switched off. Line 26 moved from 75 to 335 pt relative to the viewport. Keyboard (0,451,375,216) and Done (308,354,46,38) stayed present, focus remained on the textarea and the pan caused no click. The second Jump exposed Line 26 at y=414–479 inside y=136–499.
- No stalled pan reproduced. The first failure remains unexplained. Repeat Accessibility XXXL light with scroll and pin sampling around Send and Done before signing off.

### Independent replay calibration

Stopped ordinary mocks and checked port availability. On a fresh 17 Large light, ran `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json --bin-dir <debug-binaries>` and GoosePerformance with `-only-testing:GooseUITests/CoreMeasurements/testReplayAndWarmOpen`. Restarted the controller and installed cleanly for each run. Kept the same invocation across both intervals within each run. Verified reset receipts against the manifest and preserved receipts and available JSON intervals privately.

| Run | Server load | Retained reopen | Independent session loads / prompts |
| --- | --- | --- | --- |
| Stock | Pass, 0.36655 s | Pass, 0.38153 s | 2 / 0 |
| Missing seed_m1 | Expected failure, 0.37243 s to question and completed tool | Unreached | 2 / 0 |
| Restored stock | Pass, 0.36501 s | Pass, 0.37059 s | 2 / 0 |

Each run loaded the certificate chat once and added one seed load. Successful reopens added zero loads. Both positive runs observed question, completed tool, exactly one answer and enabled Send together in each interval. For the negative, rebuilt both mocks in a separate target after removing only the seed_m1 agent answer. The question, completed tool and ready state appeared before the missing answer failed the server-load order assertion at CoreMeasurements.swift:50. This validates the control. Tied accessibility observations do not establish render order or a signed timing baseline.

Per scope, skipped full workspace, gallery, desktop, pilot and 36-trial matrix. Signed iPhone and signed measurements, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and pinned Linux remain unrun. Leave iOS 27.2 UIScene compatibility to the owner.

## phase-2b-3c370fe-08

Tested `3c370fe987710a837fa7dbed0dfaa8bf95f3814a` after confirming ancestry on origin/refactor/mobile. Completed 2026-12-20 06:37:43 UTC.

**Reproduced the intermittent loss of follow.** The unchanged first attempt passed. The first instrumented run failed after Done, before any history drag. The scroll listener turned follow off when Line 8 arrived between the resize callback and the scroll callback. The matched forced-follow control caught the intended fault.

### Environment and method

- Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, Rust and Cargo 1.98.0, Dioxus CLI 0.7.10. One disposable headless iPhone SE (3rd generation), iOS 26.5, Accessibility XXXL, light throughout the measured runs. Primed the software keyboard, tutorial, Done and Files with one 24-byte mobile-fixture.txt. Fresh unseeded installs, full synthetic loopback mocks, independent observers and separate output paths.
- Built both mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins` and each app with `dx build --ios`. All builds passed. Existing unfulfilled lint expectations at src/nav.rs 265 and 401, XCTest family libraries built for 17 against deployment 16, and AppIntents metadata extraction skipped.
- Ran `xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO -only-testing:GooseUITests/MobileTests/testKeyboardAndFollow`. Preserved v1.json, driver, assertions, waits and gestures. Checked xcresulttool summaries and attachments. Each attempt executed one method with zero skips. The independent relay and Goose event log agreed on one load and two prompts in the same session per attempt. Code requests were checked separately.

### Outcomes

- **Unchanged pass.** Sent `notool history` then `slow notool paragraphs` directly from history. The latest line stayed visible, the reader anchor held through growth, both Jumps worked and Stop canceled at Line 26. The keyboard-up pan from (238.5,73.7) to (238.5,344) passed the strict >48 pt displacement assertion. The draft survived. One Code send matched the two-line caption and all 24 file bytes.
- **Instrumented failure, attempt 1.** After editing the draft and tapping Done, Phone.swift:474 could not settle the latest line. The exposed rectangle was (0,136,375,311). Line 11 occupied (16,764,150,65) and Line 14 reached (16,1049,159,65). No history drag, Stop or Code send. Stopped at this matching failure. Attempts 2 and 3 were unnecessary.
- **Forced-follow control passed.** Bypassed only the away-from-bottom return at src/viewport.rs:263 in a separate build. The first history drag from (276.25,146) to (276.25,276) failed as expected at Phone.swift:11 because Jump was missing. No Code send.

### First change in follow

The disposable probe buffered event and layout samples in memory through the first latest-line check. Times below are milliseconds from the second Send. Triples are scrollTop / scrollHeight / clientHeight in CSS pixels. Pin pairs are top and client height.

| Time | Event | Geometry | Follow and pin |
| --- | --- | --- | --- |
| 0 to 2 | Send from history, reset and pin | 844/3207/151 → 3056/3207/151 | False → true, pin (3056,151) |
| 32 to 34 | Keyboard closes | 3386/3537/151 → 2399/2898/499 | True, no gap |
| 7966 | Done blurs the draft at Line 7 | 4141/4292/151 | True, pin (4141,151) |
| 8019 | Resize settles at the new bottom | 3154/3653/499 | True, still holding (4141,151) |
| 8032 | Scroll starts with Line 8 present | 3154/3748/499 | True, previous pin unchanged, gap 95 |
| 8033 | Scroll settlement completes | 3154/3748/447 | False, pin deleted, gap 147 |

The textarea regained focus at +568 and received input at +4565. Only two textarea touches occurred after Send before loss, with no touch movement or pan. At +8015 visualViewport grew from 375×339 to 375×667 and both document scroll Y and viewport offset Y fell from 328 to zero. At +8019 Line 7 was (16,373.5,343,87). By +8032 Line 8 was (16,468.5,343,87). Focus remained on the body.

In src/viewport.rs, the resize observer took the movedUp branch and settled at zero gap without refreshing the old pin. The old bottom was 4292, so clampedByLayout compared top 3154 to 3793, a difference of 639. At the subsequent scroll, the top differed from the stored 4141 as well. The listener deleted the pin and called settle at lines 181–182. The 95 px gap exceeded 48 and switched follow off. Reserving Jump space then reduced client height by 52. The next effect skipped pinning. Top remained 3154 through Line 25.

**Passing comparison.** The unchanged run had no internal probe. In the passing instrumented retry from trial 07 on the same app and harness sources, Line 8 was already present before Done. Resize and scroll both saw 3249/3748/499, so the gap stayed zero. Line 9 then pinned at 3344/3843/499. This comparison supports an event-order dependency. Sampling itself can affect scheduling, so it does not establish frequency.

**Follow-up.** Add a regression that inserts a paragraph after resize settles at the new bottom but before its scroll callback. Check that the new bottom is remembered across reflow and that deliberate reader movement still suspends follow. Retain the forced-follow control.

No full suite, gallery, pilot, replay, signed-device, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver or pinned visual checks ran. Leave iOS 27.2 UIScene compatibility to the owner. No tracked code, harness or baseline edits.

## phase-2b-d34da19-09

Tested `d34da19b348e8000dad6c813f2e3063eb1eb9c46`. Verification finished 2026-12-20 07:18:58 UTC. **Pass for the requested Simulator scope.** All three deliberate faults failed at the intended checks. No open verification blocker.

Verified ancestry on origin/refactor/mobile and checked HEAD in a fresh detached worktree. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, disposable iOS 26.5, Rust and Cargo 1.98.0, dx 0.7.10. Reviewed AGENTS.md, CONTEXT.md, plans, device and performance instructions. Used unseeded `dx build --ios`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, software keyboards, fresh installs and loopback only. Diagnostic copies kept v1.json unchanged.

Both schemes passed `xcodebuild build-for-testing` and unfiltered `test-without-building -enumerate-tests -test-enumeration-style flat` with nine functional and three performance methods enabled. Diagnostics included unfulfilled lint expectations in nav.rs at 265 and 401, XCTest, XCUIAutomation and Swift support linked for 17 against deployment 16, and skipped AppIntents metadata. Used `xcodebuild test -project tests/ios/GooseUITests.xcodeproj -parallel-testing-enabled NO` with individual -only-testing selectors and unique result bundles.

### SE follow passed, including the trial 08 ordering

SE third generation, Accessibility XXXL light, GooseUITests scheme, `GooseUITests/MobileTests/testKeyboardAndFollow` only. Setup initially stopped after keyboard onboarding because a local Files automation helper was missing. Restored the helper, resumed Files setup and removed the setup install before testing.

The unchanged first attempt passed. Direct Send from history restored follow. After Done, growth reached Line 11 and the settled latest paragraph was fully visible without Jump. The success log does not number the final settled sample. The reader anchor held while streaming, both Jumps worked, Stop cancelled after 25 lines, the two-line draft survived and keyboard-up displacement passed the >48 pt assertion (exact displacement not logged). All three independent probe runs also passed on first attempt with the same counts. Both Goose observers agreed on one load and two prompts in one session per positive. Code received exactly one upload per positive with the exact two-line caption, filename and 24 fixture bytes.

The trial 08 memory probe recorded the new reflow flag. Times below are milliseconds after the second Send. Geometry is scroll top / content height / client height. The rail vanished as transcript width grew from 273 to 375. No touch movement occurred during these transitions.

- Trial 2 reproduced the critical interleaving. At +7966 Line 7 had 4141/4292/151. At +8018 the new geometry was 3154/3653/499. The reflow pin changed from (4141,151) to (3154,499) and held across resize entry and exit. Line 8 arrived before scroll. At +8031 both scroll entry and exit had 3154/3748/499, a 95 pt gap, the new pin and follow still true. Pinning then moved top from 3154 to 3249, bringing Line 8 from y=468.5 to 373.5, height 87. The next scroll retained follow at +8048. This is where trial 08 lost follow.
- Trials 1 and 3 already had Line 8 at reflow. The prior pin (4236,151) became (3249,499). Resize entry and exit at +8080 and +8215 respectively and scroll entry and exit at +8101 and +8249 held 3249/3748/499. Line 9 arrived later. Pinning advanced 3249/3843/499 to 3344/3843/499, again fully exposing the latest paragraph with follow true. Neither observed an intervening append.

Forced-follow control failed as required. Bypass only the away-from-bottom return in src/viewport.rs, rebuild separately and repeat the same selector. The first intentional history pan lacked Jump (Phone.swift line 11, exit 65). The stream reached Line 40. Later checks including upload were unreached.

### Simulator calibration

Stopped ordinary mocks and used a separate 17 Large light with `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json --bin-dir <build>` restarted per run. Used GoosePerformance with `GooseUITests/CoreMeasurements/` and the method below, setting TEST_RUNNER_GOOSE_PERF_SCENARIO per run. Checked exported xcresult attachments against reset receipts and the manifest. All intervals are seconds.

**testLaunchAndConnect passed.** Each run had two distinct seeded receipts. The synchronous waiter completed before each measurement, and the three blank Settings checks passed outside timing. Excluded first-install warm-ups (2.9482, 2.9671 for the control, 2.9409 restored). Each retained positive had one list request, unique seeded and certificate rows after Save & Connect and again after Home and activation.

| Process relaunch | XCTest launch | XCTest clock | Usable Settings | Connect | Resume |
| --- | ---: | ---: | ---: | ---: | ---: |
| First stock | 0.7135 | 2.8995 | 2.9466 | 1.4333 | 1.1671 |
| Restored | 0.7018 | 2.8826 | 2.9295 | 1.4279 | 1.1655 |

Renaming only the seeded mock title to Calibration renamed chat produced the intended failure at CoreMeasurements.swift line 49. The hierarchy contained the renamed and certificate rows. Reset and connection succeeded. No retained interval attachment followed that failure. Restoring stock passed immediately.

**testStreamAndStop passed.** Each positive confirmed one load and prompt totals 0, 1 and 2. The first prompt was `notool`. The second was `slow notool paragraphs`. The anchor held, Jump restored follow and Stop recovered usable Send with the two-line draft before Line 40.

| Scenario | Local echo | First answer | Complete with Send | Stop recovery |
| --- | ---: | ---: | ---: | ---: |
| seeded | 0.6458 | 0.7065 | 1.4797 | 2.9191 |
| answer-delay | 0.6305 | 1.1555 | 1.9150 | 2.8879 |
| seeded restored | 0.6300 | 0.6904 | 1.4752 | 2.9390 |

First answer shifted by +449 ms while echo shifted by -15 ms. Changing only the first assistant paragraph in the seeded mock preserved echo at 0.6451 and completion at 1.4364 but left first-answer absent. The unwrap failed as expected at line 136 after one prompt, before Stop. Stock restoration passed on first try.

**testReplayAndWarmOpen passed.** Each run recorded four lists and two loads including certificate setup. The target added one load on open and zero on retained reopen. The ordered question, completed tool and single answer were present with readiness.

| Scenario and phase | Question | Completed tool | Full answer | Ready |
| --- | ---: | ---: | ---: | ---: |
| seeded server | 0.3680 | 0.3680 | 0.3680 | 0.3680 |
| seeded retained | 0.3815 | 0.3815 | 0.3815 | 0.3815 |
| load-delay server | 0.3676 | 0.3676 | 0.3676 | 0.7143 |
| load-delay retained | 0.3824 | 0.3824 | 0.3824 | 0.3824 |

A separate load-delay diagnostic paired wall time immediately before the tap timer with mock timestamps. Load dispatch began at +0.1591, replay was enqueued by +0.1596, question, tool and full answer were first observed together at +0.3611, acknowledgement queued successfully at +0.6622 and readiness was observed at +0.7493. Retained observations tied at 0.3794. This locates the observations relative to the queue, leaving socket delivery, exact display onset and rendering order unresolved. No scrolling hitch samples were taken.

All 13 invocation receipts were distinct and matched v1. Timing attachments matched their respective invocations. Answer/load delays in ms were 0/0 for seeded, 500/0 for answer-delay and 0/500 for load-delay. The standalone control `cargo test --locked -p mock-goose-server --test workload only_the_selected_reply_is_delayed -- --exact` passed (one test, six filtered).

### Remaining scope

Keep the SE interleaving as regression coverage. Treat these single observations as calibration only. Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and pinned Linux remain unrun. Skipped full workspace, pilot, matrix, gallery and desktop checks. Leave iOS 27.2 UIScene to owner review. No baseline or implementation changes.

## phase-2b-10fdbef-10

**Hold Phase 2B sign-off.** The pilot passed. The installed matrix passed 35/36 with zero skips. Stop missed the end of the stream on iPhone 17 Accessibility XXXL light. Build, browser and visual checks met the requested criteria. Verification completed 2026-12-20 08:47:23 UTC.

Verified 10fdbefd07c66e86196bad998531eeb5e98e47ed as an ancestor of origin/refactor/mobile in a fresh detached worktree. Reviewed AGENTS.md, CONTEXT.md, the Phase 2B plan, results, platforms, device and visual reference. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, disposable iOS 26.5 (23F77), Rust/Cargo 1.98.0, dx 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34. Unseeded installs, isolated loopback mocks and separate output paths. Preserved v1.json.

### Build and discovery passed

- Built the unchanged target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination 'generic/platform=iOS Simulator'` and then GoosePerformance. Unfiltered `test-without-building -enumerate-tests -test-enumeration-style flat` on iOS 26.5 found nine enabled functional methods and three enabled performance methods. XCTest, libXCTestSwiftSupport and XCUIAutomation linked for 17.0 against deployment 16.0. AppIntents metadata extraction skipped. Simulator logs also reported a duplicate UIAccessibilityLoaderWebShared class.
- `cargo test --locked --workspace` passed 1,723 with 253 behavior cases and zero ignored, matching Linux. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, and build and two tests of the ios_sessions example.
- Passed `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, `dx build --ios` and `dx build --desktop --profile fast`. The stock desktop process reached Settings with isolated HOME and CFFIXED_USER_HOME. Diagnostics included smoke output collisions, future incompatibility in block 0.1.6 and unfulfilled lint expectations in src/nav.rs at 265 and 401.

### Installed checks

Used `xcodebuild test` with the same project, GooseUITests scheme, explicit Simulator destination, `-parallel-testing-enabled NO` and one `-only-testing:GooseUITests/<class>/<method>` per install. Reviewed xcresulttool summaries, bounds and independent observations. Primed software keyboards and Files with one 24-byte mobile-fixture.txt. On 17 the setup helper looked for the wrong driver log after onboarding. Corrected the path and repeated setup on a fresh install. On SE the setup helper timed out while configuring Code. Reactivated the setup driver, reconnected and confirmed Files. Removed setup installs. These were preflight failures outside the counted trials.

The separate unchanged GooseTests/testConnectSendReplayAndSwipe pilot passed on first attempt, 1/1, zero skips, 17 Large light, Code blank. Both Back to Chats taps, ios_sessions before and after and the independent log passed with 12 lists, three loads, one prompt and one deletion.

All four standalone selectors passed on 17 Large light. MobileTests/testDrawerAndRefresh recorded seven lists including the injected -32603. Page two survived the failed pull, both renewals restored page one, and Code, Recipes, Skills, Scheduler, Extensions, Settings and Chats matched. The short 14 pt drag kept actions hidden. Full swipe targeted the certificate row, Delete opened confirmation, Cancel preserved it, and opening the seeded chat and returning left both rows intact. No deletion. testPickerCancellation preserved both lines on cancel and removal, one load, no prompts. testResumeDuringApproval kept one request through activation, then reconnected and replayed after termination with the loss notice. One prompt, two loads, one ask, zero permission replies including after Dismiss. IndependentBackendTests/testGooseWithUnreachableCode showed the single Goose prompt once with one load.

### Matrix failed the 36/36 requirement

**35 passed, one failed, zero skipped** on 36 independent first attempts in addition to the pilot. Fresh installation, fresh fixtures and per-trial results, with idle peers terminated and the intentional approval restart preserved. Independent relays on 3285 and 4399 forwarded to 3286 and 4400. Compared session events, incoming chunks and HTTP payloads. No retry or control counted toward the gate.

| Device and text size | Light | Dark | Keyboard / Done top | Input top | Control top |
| --- | ---: | ---: | ---: | --- | --- |
| SE third generation Large | 4/4 | 4/4 | 451 / 354 | 195, 246, 249 | 190, 235, 244, 282 |
| SE third generation Accessibility XXXL | 4/4 | 4/4 | 451 / 354 | 179, 182, 186 | 196, 203, 272, 295 |
| 17 Large | 4/4 | 4/4 | 583 / 486 | 378 | 315, 414 |
| 17 Accessibility XXXL | 3/4 | 4/4 | 583 / 486 | 221, 314, 318 | 238, 303, 335, 404 |

Native y coordinates in points across the four selectors. Screens were 375×667 and 402×874 respectively. Attached controls cleared the toolbar. No separate Web Inspector recording across the stock matrix.

- IndependentBackendTests/testCodeWithoutGoose, testCodeWithFileWithoutGoose and testCodeWithUnreachableGoose each passed 8/8. One message load and one prompt per case. The first two used blank Goose. The unreachable case rejected one permission request each. Exact two-line captions and all eight single-file payloads matched the 24 fixture bytes.
- MobileTests/testKeyboardAndFollow passed 7/8. One load and two prompts in the same session in all eight. Seven completed direct Send from history without an extra Jump, a visible latest paragraph after Done, a stable anchor during growth, both Jumps, Stop before Line 40 (25 lines except 26 on 17 Large light), retained draft, keyboard-up motion over 48 pt without accidental activation, and exactly one Code upload with matching caption and bytes.
- Paired the SE Accessibility XXXL light pass with a separate build bypassing only the away-from-bottom return in src/viewport.rs. Expected failure on first intentional read-back at Phone.swift line 11, missing Jump after the pan (276.25,146) to (276.25,276) in (0,136,375,363). Stream continued to Line 40. No Code upload reached.

**First failure, iPhone 17 Accessibility XXXL light.** Reproduce with fresh full Goose and Code mocks and MobileTests/testKeyboardAndFollow. Send directly from history, stream `slow notool paragraphs`, edit the two-line draft and tap Done. Follow, growth through Line 10, the first history pan from (296.5,188) to (296.5,318) in (0,178,402,494), the reading anchor and the first Jump all passed. Growth reached Line 18 and the refocused latest-line assertion passed. At 84.73 s XCTest tapped Stop at the center of (335,404,40,41). The 402×874 screen had keyboard y=583, Done y=486 and input (27,314,348,75). The relay observed one session/cancel between Lines 24 and 25, followed by all 16 remaining numbered chunks. Send returned but Line 40 existed at 97.67 s. Phone.swift line 634 failed, exit 65. The second read-back, second Jump and Code upload were unreached. This failure occurred after the first Jump had restored follow.

The first relay logged the cancellation method but did not retain its session or confirm server delivery. Inspect mock-goose-server/src/main.rs at 378–385 and turn.rs at 104 and 292. The mock calls notify_waiters while the stream registers a new waiter per pause. A notification between waits is a possible explanation. The first trace cannot establish that cause. Record session matching and cancellation handling at the mock in a follow-up, then repeat the first-attempt gate without relaxing the Line 40 assertion.

**Separate retry and diagnostic, both passed.** The unchanged 17 Accessibility XXXL light retry stopped at Line 25, completed both Jumps and sent the exact file once. A disposable trial 09 probe extended through Stop initially failed to compile due to a string delimiter in the probe. Corrected that scratch copy and built again. The instrumented run passed. On Done the visual viewport grew from 402×471 to 402×874. Top inset stayed 62 and bottom went from 0 to 34. Line 8 arrived before the transcript resize. The ordinary pin (3281,303) updated to (2964,672) with content height 3636 and held across scroll. No width-change reflow flag. Line 9 advanced the pin to (3059,672). Follow first turned off on the intentional drag, recovered on Jump and held through refocus. Stop touch began on Line 24 and clicked on Line 25 at (4896,303) pinned with the keyboard up. The relay saw a matching-session cancellation notification about 67 ms after Line 25 and no further chunks. Neither additional run changes the first-attempt result.

### Browser and visual checks

- The nine CI suites passed 91/91 with zero skips via `node --test scripts/tests/{attachment-picker,chat-code-block,chat-recovery,chat-timestamp,code-jump,mobile-actions,session-settings,chat-follow,desktop-code-toast}.js`. Passed `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 cases) and original `node docs/audit.js both`.
- Captured both shells with separate disposable drivers. The first phone gallery snapshot missed the expected Reject label although the chat confirmation DOM was captured. On resume the gallery driver exited unexpectedly during a Jump tap. Relaunched the gallery, collected the remaining screens and used a fresh install for the five plain Chats states that initially carried an interrupted-request notice. These were capture retries. No counted test was replaced.
- Desktop Code had a four-row draft and Sonnet 4.5 selected. A proxy returned 503 on creation before forwarding. desktop-code-list-toast-compose retained the draft in .home-dock .input. Retrying once forwarded one creation with that model and one asynchronous prompt. Captured the preparing-workspace notice on desktop-code-chat-toast. Replayed both and a separate synthetic notice on desktop-code-new with `node --test gallery/scripts/tests/fresh.js`. Passed each at 480×560, 704×760, 972×800 and 1440×860 with sidebar/inspector closed/open, closed/closed and open/open. No input, toast, sidebar, scrim or titlebar obstruction. Jump checked on chat only. At 480×560 closed/open the list and chat inputs ended at y=455 and 459, both notices starting at 520.
- Exported using `scripts/capture-gallery.py`. Two unchanged audits per dataset produced identical output within each pair. All 70 original keys freshly recaptured and all 86 fresh keys (61 phone, 25 desktop) passed twice. Both 130-key expanded runs (94 phone, 36 desktop) exited 1 with exactly eight raw occlusion findings. Only retained Code Thinking samples 15 and 16 at 360×800 root 16 in both themes and normal and long text. Summary y=634.125–654.125, action row starts at 652. Three probes at y=651.125 hit that row, leaving 6/9 as before. Separate touchscreen replay opened Thinking 24/24 with no unrelated action, 9/9 hits after scrolling and eight successful Jump checks. No worsening or new finding. Preserve the owner-approved nonblocking follow-up and unchanged thresholds.

### Remaining scope

Keep the first Stop failure open for the implementation owner. No tracked code, harness, fixture, threshold or baseline edits. Skipped Phase 3 timings, signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux. Leave iOS 27.2 UIScene for separate owner review.

## phase-2b-0b203fb-11

Tested `0b203fb4f0f4fbabf6bc66aecf476b860bd9f08a`. Completed 2026-12-20 09:10:20 UTC.

**Focused Stop verification passed.** Both forwarded runs ended with a matching cancelled response and no Line 40. Suppressing just the matching cancellation reproduced the Stop assertion. Proceed to comprehensive sign-off. The 36/36 first-attempt requirement remains open.

### Environment and commands

Confirmed ancestry on origin/refactor/mobile and exact HEAD in a clean detached worktree. Reviewed AGENTS.md, CONTEXT.md, Phase 2B Task 8, results and device instructions. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, Rust and Cargo 1.98.0, dx 0.7.10. Used a disposable iOS 26.5 iPhone 17, Accessibility XXXL light, software keyboard and a single 24-byte mobile-fixture.txt. Removed the onboarding and Files setup installation before testing.

- Passed `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`, `cargo test --locked -p mock-goose-server --bin mock-goose-server turn::tests::` (3 passed, 80 filtered) and unseeded `dx build --ios`. Unit coverage included previous-turn cleanup, Stop between paragraphs and numbered chunk boundaries.
- Ran `xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -parallel-testing-enabled NO -only-testing:GooseUITests/MobileTests/testKeyboardAndFollow` with an explicit Simulator destination and separate result bundles. Fresh install and full mocks each time. Independent loopback relays forwarded Goose 3285 to 3286 and Code 4399 to 4400. Same binary, gestures, waits, assertions and 800 ms cadence throughout.
- Diagnostics included unfulfilled lint expectations at src/nav.rs 265 and 401, XCTest, XCUIAutomation and libXCTestSwiftSupport built for 17 against deployment 16, and skipped AppIntents metadata.

### Independent observations

Each run had one execution, zero skips and one Goose connection. One load and both prompts shared the same session. Matched each successful load and both prompt responses by distinct JSON-RPC request IDs on that connection. The history prompt ended with `end_turn`. Exactly one `session/cancel` notification without an ID matched the second prompt in each run. Terminal responses below came from the upstream mock. Timings are seconds. Tap is XCTest elapsed time. Relay receive, completion of forwarding and terminal response use the second prompt at the relay as time zero.

| Run | Stop tap | Cancel received | Forwarded | Response | Second stopReason | Last line before / lines after |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| First attempt, pass | 84.79 | 21.7147 | 21.7152 | 21.7160 | cancelled | 25 / 0 |
| Suppressed, expected failure | 85.45 | 21.8993 | Suppressed | 33.7068 | end_turn | 25 / 15 |
| Restored, pass | 85.29 | 21.8497 | 21.8501 | 21.8506 | cancelled | 25 / 0 |

Both positives passed direct Send from history, Done, visible latest paragraph, growth with a stable reading anchor, both Jumps and keyboard-up movement over 48 pt. The exact two-line draft survived and the timed prompt appeared once. Each Code relay observed one matching file prompt with the exact two-line caption, filename and 24 bytes. On the 402×874 screen the Stop frame was (335,404,40,41), Jump (342,303,44,45), Code Send (335,238,40,41), Done top 486 and keyboard top 583. The movement threshold was asserted without logging exact displacement. No separate Web Inspector measurement.

To reproduce the negative, suppress only the second Goose prompt’s matching ID-less cancellation at the relay. The recorded notification arrived 235 ms after Line 25 and was withheld. All other traffic continued. Lines 26 through 40 and the second end_turn arrived. Send returned within its 15-second wait. The first failure was Phone.swift line 637 at 98.46 s, Stop missed the end of the stream (exit 65). The second Jump and upload were unreached. Restoring forwarding passed immediately. No unexpected mismatch, setup failure or diagnostic retry. These observations do not establish the cause of trial 10.

No full matrix, pilot, browser, gallery or Phase 3 rerun. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain unrun. Keep iOS 27.2 UIScene for owner review. No tracked implementation, harness or baseline changes.

## phase-2b-0b203fb-12

Tested `0b203fb4f0f4fbabf6bc66aecf476b860bd9f08a`. Completed 2026-12-20 20:06:47 UTC. **Hold Phase 2B sign-off.** The pilot passed. Nine of 36 first attempts timed out during repeated Mac sleep and wake cycles. All nine passed on separate retries. Every completed streaming case confirmed cancellation. Build, browser and visual checks met the requested criteria.

Checked the current request and trial 11 evidence before verifying ancestry on origin/refactor/mobile and HEAD in a clean detached worktree. Reviewed AGENTS.md, CONTEXT.md, Phase 2B Task 8, results, platforms, device and visual instructions. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2, disposable iOS 26.5, Rust/Cargo 1.98.0, dx 0.7.10, Node 22.23.3, Playwright 1.62.1, Chromium 151.0.7922.34.

### Build, discovery and local checks passed

- Built the checked-in UI target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination 'generic/platform=iOS Simulator'`, then GoosePerformance. Unfiltered `test-without-building -enumerate-tests -test-enumeration-style flat` showed nine enabled functional and six enabled performance methods with no overlap. Performance discovery only. XCTest, XCUIAutomation and libXCTestSwiftSupport linked for 17.0 against deployment 16.0. AppIntents metadata extraction skipped. Simulator reported duplicate UIAccessibilityLoaderWebShared.
- `cargo test --locked --workspace` passed 1,726 tests including 253 behavior cases, zero failed or ignored. Counts matched expectations, up three overall from trial 10. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`, `cargo check --locked -p goose-acp-client --examples`, `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins` and build and two tests of the ios_sessions example.
- Passed `cargo check --locked -p goose-mobile --target aarch64-apple-ios`, unseeded `dx build --ios` and `dx build --desktop --profile fast`. Stock desktop reached Settings with isolated HOME and CFFIXED_USER_HOME. Warnings included smoke output collisions, future incompatibility in block 0.1.6 and unfulfilled lint expectations at src/nav.rs 265 and 401.

### Pilot and standalone checks

Primed software keyboards, Done and Files on both devices. Verified the sole mobile-fixture.txt (24 bytes), then removed setup installs. Used `xcodebuild test` with the same project and GooseUITests scheme, explicit Simulator destination, `-parallel-testing-enabled NO`, one `-only-testing:GooseUITests/<class>/<method>` per clean installation, fresh mocks and separate results. Reviewed xcresulttool summaries, attachments and loopback observers. Preserved the intentional restart and terminated idle peers.

The unchanged GooseTests/testConnectSendReplayAndSwipe pilot ran separately first on 17 Large light with Code blank. Passed 1/1 with zero skips, both Back to Chats taps and successful ios_sessions before and after. Independent events showed 12 lists, three loads, one prompt and one deletion.

The four standalone first attempts passed on 17 Large light.

- MobileTests/testDrawerAndRefresh preserved page two through the injected -32603. Two subsequent pulls restored page one. Seven list requests and all seven destinations confirmed. The 14 pt drag kept actions concealed. Full swipe targeted the certificate row. Delete, Cancel, opening the seeded chat and Back preserved both rows without a deletion.
- testPickerCancellation preserved the two-line draft through cancellation, selection and removal. One load, zero prompts.
- testResumeDuringApproval kept one request after activation and replayed the original prompt once after restart with a loss notice. One prompt, two loads, one permission request and zero replies through Dismiss.
- IndependentBackendTests/testGooseWithUnreachableCode completed one Goose prompt with one load and one transcript copy.

### First-attempt gate missed

**27 passed, nine failed, zero skipped** across 36 independent first attempts in addition to the pilot. The 32 keyboard cases used MobileTests/testKeyboardAndFollow and IndependentBackendTests/testCodeWithoutGoose, testCodeWithFileWithoutGoose and testCodeWithUnreachableGoose.

| iOS 26.5 configuration | Light | Dark |
| --- | ---: | ---: |
| SE third generation Large | 4/4 | 4/4 |
| SE third generation Accessibility XXXL | 1/4 | 4/4 |
| iPhone 17 Large | 4/4 | 4/4 |
| iPhone 17 Accessibility XXXL | 0/4 | 2/4 |

The Mac repeatedly entered sleep and briefly woke in the background during nine consecutive Accessibility XXXL attempts. Each produced a timed-out XCTest event, exit 65. Elapsed time gaps of 624 to 1,227 seconds appeared in the affected logs. The first 21 and last six matrix attempts passed. The nine timeouts occurred before the tested send or follow behavior. The evidence does not isolate an app defect.

- First failure on 17 light, testKeyboardAndFollow. On a clean install enter Goose settings and reveal Save & Connect. A drag on main from normalized (0.50,0.75) to (0.50,0.30) started at +578.32 s. Event synthesis timed out at +1595.87 s, Phone.swift line 45. Neither a load nor a prompt reached Goose.
- The same reveal gesture timed out at line 45 for all three 17 light Code cases, SE light Code text and file, and 17 dark combined and Code text. On SE light with unreachable Goose, typing into the Goose URL field timed out at Phone.swift line 61. No Code prompts in the nine failures. Exact failed gesture rectangles were not consistently available. No follow failure reached the point requiring a reflow probe.
- Separately paired the clean SE Accessibility XXXL light positive with a disposable build bypassing only the away-from-bottom return in src/viewport.rs. The expected negative failed at Phone.swift line 11. Jump was missing after the first intentional pan from (276.25,146) to (276.25,276) in (0,136,375,363). The stream reached Line 40. No upload reached. No suppressed-cancel trial was run.

**Separate diagnostics after the Mac woke.** Repeated only the nine interrupted cases, each once with fresh installs, fixtures and bundles. All nine passed without skips. This provides a completed journey in each configuration but does not replace the first attempts. The independent Code methods completed 17/24 on first attempts and 7/7 on retries. Each completed Code case had one message load and one prompt. Exact two-line captions matched. Each file prompt contained exactly one mobile-fixture.txt with all 24 bytes. Each unreachable-Goose case rejected exactly one permission request.

Native frames were retained locally. On SE (375×667) keyboard and Done started at y=451 and 354. Control tops were 190, 235, 244 and 282 at Large and 196, 203, 272 and 295 at Accessibility XXXL. On 17 (402×874) keyboard and Done started at y=583 and 486. Control tops were 315 and 414 at Large and 238, 303, 335 and 404 at Accessibility XXXL. All completed checks cleared the toolbar. No separate Web Inspector viewport recording.

### Streaming and Stop evidence

Used trial 11 forwarding throughout with separate Goose and Code relays on loopback 3285 to 3286 and 4399 to 4400. No previous attempts reused. Six first attempts reached the combined stream. The two interrupted 17 runs reached it on separate retries. For each completed stream, one load and two prompts shared one connection and session. All three request IDs were distinct and each upstream response matched its request. History ended with end_turn. Exactly one ID-less session/cancel for that session was forwarded during the second prompt and its matched terminal response was cancelled.

Stop tap is in XCTest elapsed seconds. The next three columns are seconds since the relay received the second prompt. The last two count numbered chunks before and after the relay received cancellation. Kept the 800 ms cadence. Observed median intervals ranged from 801.9 to 802.7 ms.

| Device, size and theme | Attempt | Stop tap | Relay received | Forwarded | Cancelled | Before | After |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| SE Large light | First | 65.42 | 21.6970 | 21.6973 | 21.6977 | 25 | 0 |
| SE Large dark | First | 65.96 | 21.8661 | 21.8666 | 21.8677 | 25 | 0 |
| SE Accessibility XXXL light | First | 97.53 | 21.8173 | 21.8175 | 21.8179 | 25 | 0 |
| SE Accessibility XXXL dark | First | 91.86 | 21.7849 | 21.7854 | 21.7861 | 25 | 0 |
| 17 Large light | First | 66.31 | 22.0164 | 22.0166 | 22.0169 | 25 | 0 |
| 17 Large dark | First | 66.08 | 21.9326 | 21.9330 | 21.9334 | 25 | 0 |
| 17 Accessibility XXXL light | Retry | 84.74 | 21.8337 | 21.8344 | 21.8352 | 25 | 0 |
| 17 Accessibility XXXL dark | Retry | 85.16 | 21.8001 | 21.8005 | 21.8013 | 25 | 0 |

All eight completed journeys passed direct Send from history without an extra Jump, latest paragraph after Done, stable reading anchor during growth, both Jumps, Stop after Line 25 with no Line 40, exact two-line draft retention, keyboard-up displacement over 48 pt without accidental activation, and one matching Code upload. The driver asserts the threshold without logging the exact displacement.

### Browser and visual checks met the acceptance criteria

- `node --test scripts/tests/{attachment-picker,chat-code-block,chat-recovery,chat-timestamp,code-jump,mobile-actions,session-settings,chat-follow,desktop-code-toast}.js` passed 91/91 with no skips. Passed `node docs/measure-scroll-bottom.js both`, `node docs/measure-composer.js` (15,552 cases) and the original `node docs/audit.js both`.
- Recaptured both shells. Revisited the desktop diff because its first visit did not emit the key. With four rows of draft and Sonnet 4.5 selected, the proxy returned 503 before forwarding creation. Captured desktop-code-list-toast-compose with .home-dock .input and the intact draft. One retry forwarded one creation with that model and one asynchronous prompt. Captured the preparing-workspace notice in desktop-code-chat-toast.
- Replayed these and a separate synthetic notice on fresh desktop-code-new with `node --test gallery/scripts/tests/fresh.js`. Passed all 12 configurations per state at 480×560, 704×760, 972×800 and 1440×860 with sidebar/inspector closed/open, closed/closed and open/open. No input, toast, sidebar, scrim or titlebar obstruction. Jump checked on chat only. At 480×560 closed/open the list and chat inputs ended at y=455 and 459. Both notices started at 520.
- Exported with `scripts/capture-gallery.py`. Ran the unchanged audit twice per dataset with byte-identical results within each pair. All 70 original keys freshly captured and all 81 fresh keys (56 phone, 25 desktop) passed twice. Both expanded runs of 123 keys (86 phone, 37 desktop) exited 1 with exactly eight raw findings. Only the two retained Thinking samples 15 and 16 at 360×800 root 16, both themes and normal and long text. Summary y=634.125–654.125 and action row y=652 reproduced the documented 6/9 hits. The same three fractional probes per case reached the action row at y=651.125. Touchscreen replay opened Thinking 24/24 with no unrelated actions. All eight scrolled checks and Jump targets had 9/9 hits. No new or worse finding. Keep this owner-approved follow-up nonblocking.

### Remaining scope

Schedule another uninterrupted first-attempt run on an awake Mac connected to power. Keep the original timeouts and the 36/36 requirement. No tracked implementation, test, fixture, threshold or baseline edits. Preserved v1.json and kept raw evidence local. No Phase 3 measurements. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain unrun. Leave iOS 27.2 UIScene for separate owner review.

## phase-2b-0b203fb-13

**PASS for the installed Phase 2B gate.** Completed 2026-12-20 22:06:48 UTC. The separate pilot and 36/36 independent first attempts passed. Zero candidate failures, retries, skips, blocked cases or setup failures. One additional negative control failed as expected.

**Power exception.** The Mac switched from AC to battery in the closing seconds of case 18 (iPhone 17 Accessibility XXXL dark, testCodeWithoutGoose). Paused before case 19 and shut down the disposable Simulators. With explicit user approval, resumed on battery with a fresh sleep assertion and rechecked both fixtures. No recorded sleep interruption. No attempt was repeated. The run used two windows.

Tested `0b203fb4f0f4fbabf6bc66aecf476b860bd9f08a` on a clean detached worktree after confirming ancestry and reading the request at `828d44f`, the trial 12 report, project guide, vocabulary, results, platforms, device procedure and visual reference.

### Environment and setup

- Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), iOS 26.5 (23F77) on disposable iPhone 17 and SE third generation Simulators, Rust 1.98.0 and dx 0.7.10. Checked power source, open lid and a temporary `caffeinate -i -w` assertion with `pmset -g batt`, `ioreg` and `pmset -g assertions` before the pilot and each case. No persistent changes.
- Built the checked-in target first with `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination 'generic/platform=iOS Simulator'`. Built both mock binaries and the ios_sessions example with `cargo build --locked`. Passed `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`. Built the unseeded candidate with `dx build --ios`. Confirmed HEAD and clean tracked files. See [trial 12](#phase-2b-0b203fb-12) for same-commit build, discovery, Rust, browser and visual coverage.
- Headless devices, no host pasteboard bridge. Both setup runs passed software keyboard, Done and Files access with only the 24-byte mobile-fixture.txt. Removed setup installations. For each independent test used a clean install, fresh loopback fixtures, idle peer terminated and `xcodebuild test` with the above project and scheme, one explicit Simulator, `-parallel-testing-enabled NO`, one `-only-testing:GooseUITests/<class>/<method>` and a unique result bundle. Preserved original timeouts and intentional restarts. Checked xcresulttool summaries, attachments and relay records.

### Pilot and standalone first attempts

- Ran GooseTests/testConnectSendReplayAndSwipe separately first with Code blank. **1/1 passed, zero skips.** Both Back to Chats taps succeeded. The ios_sessions before and after checks passed. The event snapshot before the final observer showed 12 lists, three loads, one prompt and one deletion.
- **4/4 passed** on iPhone 17 Large light. MobileTests/testDrawerAndRefresh made seven list requests. Page two survived the injected -32603 and subsequent pulls renewed page one. All seven destinations opened. The short drag kept actions hidden. The full swipe revealed the certificate row actions. Delete then Cancel, opening the seeded row and Back preserved both rows with no deletion.
- testPickerCancellation kept the two-line draft through cancel, selection and removal. One load and no prompt. testResumeDuringApproval retained one pending request on resume, then replayed the prompt once with the loss notice after restart. Two loads, one prompt, one permission request, zero replies through Dismiss.
- IndependentBackendTests/testGooseWithUnreachableCode completed one load and one prompt with a single transcript copy.

### Keyboard and streaming first attempts

Each cell covers MobileTests/testKeyboardAndFollow and IndependentBackendTests/testCodeWithoutGoose, testCodeWithFileWithoutGoose and testCodeWithUnreachableGoose.

| iOS 26.5 | Light | Dark |
| --- | ---: | ---: |
| SE third generation Large | 4/4 | 4/4 |
| SE third generation Accessibility XXXL | 4/4 | 4/4 |
| iPhone 17 Large | 4/4 | 4/4 |
| iPhone 17 Accessibility XXXL | 4/4 | 4/4 |

All eight combined cases sent directly from history without an extra Jump. Each passed the latest paragraph check after Done, held the reader anchor during growth, used both Jumps, stopped before Line 40 and kept the two-line draft. With the keyboard up, displacement exceeded 48 points without unintended activation. The final Code upload succeeded.

The Code relay recorded one history read and one prompt per case across all 32 checks. Captions matched `file notool\nsecond` or `text notool\nsecond` with a literal line break. All 16 uploads decoded to the exact 24 bytes of `Mobile keyboard fixture!` in mobile-fixture.txt. Text-only sends had no file. The eight unreachable-Goose journeys each sent one reject reply. Other Code cases sent none. Native frame checks put the action above Done and the keyboard.

### Stop observations

Normal forwarding throughout. For each row one connection and session carried a load and both prompts. The first prompt ended normally. One ID-less session/cancel matched the second prompt's session. The upstream cancelled response matched its JSON-RPC ID. The 800 ms cadence was unchanged. Tap uses XCTest elapsed seconds. Receive, forward and response use seconds after the relay received prompt two. The last columns give the last line before cancellation and the number of later chunks.

| Device, text size and theme | Tap | Receive | Forward | Response | Last line | Later chunks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 17 Accessibility XXXL dark | 84.62 | 21.6333 | 21.6338 | 21.6343 | 24 | 0 |
| 17 Accessibility XXXL light | 85.18 | 21.8339 | 21.8342 | 21.8349 | 25 | 0 |
| 17 Large dark | 66.41 | 21.9500 | 21.9505 | 21.9523 | 25 | 0 |
| 17 Large light | 65.36 | 21.7335 | 21.7342 | 21.7351 | 25 | 0 |
| SE Accessibility XXXL dark | 91.80 | 22.0180 | 22.0193 | 22.0203 | 25 | 0 |
| SE Accessibility XXXL light | 91.66 | 21.6835 | 21.6841 | 21.6849 | 25 | 0 |
| SE Large dark | 65.90 | 21.8493 | 21.8495 | 21.8499 | 25 | 0 |
| SE Large light | 65.37 | 21.7326 | 21.7331 | 21.7340 | 25 | 0 |

### Control and remaining scope

The separate SE Accessibility XXXL light forced-follow control reproduced the expected failure. In a disposable copy bypass only the away-from-bottom return in src/viewport.rs at line 269. Run testKeyboardAndFollow and pan from (276.25,146) to (276.25,276) in (0,136,375,363) after the Line 10 check. Phone.swift line 11 reported missing “Jump to the latest”. The stream reached Line 40. The unchanged positive passed. No suppressed-cancel diagnostic was repeated. No candidate follow failures required the trial 09 probe.

Proceed with the installed Phase 2B gate under the approved battery exception. Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and digest-pinned Linux remain unrun. Leave iOS 27.2 UIScene for separate owner review. No Phase 3 measurements or baseline changes.

## phase-3-f9b6847-01

**Hold Phase 3 Simulator calibration.** Tested `f9b68479f0a7c4d6e2267765c7c02fc3a6efb1d7`. Completed 2026-12-20 22:50:10 UTC. Recovery passed natively but its exports were rejected. Both picker modes and Code failed in XCTest. No accepted Simulator measurements.

### Scope and counts

- Confirmed the request at `615a43a`, target ancestry, prior results and a clean detached checkout. Reviewed AGENTS.md, CONTEXT.md and the performance procedure. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), iOS 26.5 (23F77), Rust 1.98.0, dx 0.7.10, Python 3.13.3. Disposable iPhone 17, Large light, software keyboard, battery with a temporary idle sleep assertion. Preserved v1.json, thresholds and tracked sources.
- Built `cargo build --locked -p mock-goose-server -p mock-opencode-server` and `dx build --ios`. Copied the unseeded bundle outside Git. Used a new install, results directory and invocation per run. Used `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json` with the matching binaries on loopback. Polled /counts separately, retained controller events and sampled Simulator video locally.
- For each stock run used `python3 -B scripts/run-simulator-measurement.py` with the exact revision, app, Simulator, case and new output path. Used TEST_RUNNER_GOOSE_PERF_RECOVERY for resume, close and silent, TEST_RUNNER_GOOSE_PERF_PICKER for image and tray, and no override for Code. Separate controls used `xcodebuild test` with GoosePerformance, parallel testing disabled and one explicit GooseUITests/WorkloadTests selector.
- Six initial stock runs yielded three native passes and three failures. Three stock restorations yielded one native pass and two failures. All nine wrapper runs failed overall. Three separate negative controls failed natively, only stale recovery discriminated with the checked-in driver. One execution per bundle, no skips. Setup, offline tests and exploratory diagnostics are excluded.

### Recovery passed in XCTest

| Mode | Proxy attempts | Loads | Prompts | Retry (s) | Ready (s) | Probe (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Resume | 1 to 1 | 1 | 1 | n/a | 0.1133 | 2.7996 |
| Close | 1 to 3 | 2 | 1 | 0.0052 | 2.1325 | 2.8057 |
| Close restored | 1 to 3 | 2 | 1 | 0.0042 | 2.0907 | 2.8143 |
| Silent | 1 to 2 | 2 | 1 | 88.2092 | 0.1608 | 2.8369 |

Diagnostic seconds only. Mode names matched. The controller confirmed the requested session sequence in every pass. Both loss modes saw a new attempt before restore and one additional load before the probe. Resume reused the connection. Each original chat showed one new prompt and one completed answer. Video showed replay, probe typing on the software keyboard, keyboard retraction on Send and return to an enabled composer. Ready includes activation or restore and polling. Retry bounds detection from above.

In a disposable controller copy, report one load after restore while still forwarding both. Close retried and reached three attempts. Two actual loads, one reported, zero prompts. Video showed the seeded chat but WorkloadTests.swift:181 rejected readiness after 45 seconds with “Incomplete replay or unusable composer”. No timing attachment. Restoring stock passed natively.

### Attachment selection failed before timing

Generated inputs with `python3 scripts/performance-images.py` and ran `--verify tray` and `--verify image` against the actual Simulator Files storage before selection. The six ordered files totaled 7,999,999 bytes. The separate image set contained only large.png (4096 × 3072). One load and zero prompts per attachment run.

On the checked-in driver, open Files in On My iPhone with the corresponding verified set. Both tray and image stopped at Phone.swift:892 with ambiguousFile on tray-1.txt or large.png. Video showed one copy of each file. The missing-thumbnail build and restored stock also stopped at ambiguity, before they could test the thumbnail. No stock cycles completed. A setup-only inspection found both the metadata cell and its child text matched the broad predicate in grid view. List view exposed three matching elements. The first setup tap missed List, then a busy setup port was left untouched and a fresh port used for the successful inspection.

**Seven separate exploratory runs (one pass, six failures), including controls, excluded from acceptance.** In disposable driver copies, kept the same method and timeouts. Restricting selection to cells alone still failed for tray, missing-thumbnail image and stock image. After selection Cancel disappeared while Files remained open with Open visible. No target appeared. Checking both Cancel and Open in a second copy allowed the picker to dismiss.

- Tray then passed all six ordered additions and six front removals. All six Remove controls were already present on the first return query.
- Suppressing only the picker thumbnail in a disposable build produced exactly one Remove control and zero named images, then missingAttachment as intended. The video showed a generic file chip.
- With stock app restored, seven image selections and removals completed. All seven named images appeared on the first query. On cycle eight the app displayed “Not attached: large.png could not be read” and both counts stayed zero until timeout. A fresh install and separate diagnostic retry reproduced the same message and failure on cycle eight after seven first-query hits. The staged bytes still verified. Neither reached ten.
- First-query hits leave visual onset unresolved. These observations do not measure decoding or paint time. Investigate the repeated eighth-cycle read failure independently and select only actionable file rows, confirming true dismissal before timing.

### Code failed natively

On a fresh code-diff reset, open the sidebar search chat, send slow notool, return, reopen and tap Diff. Stock, wrong filename and restored stock all reached Diff after the cold, stream and reopen assertions. Video showed the seed, echo and growing answer, then the completed cached turn with grey Send before “History refreshed.” and enabled Send. The refresh included the intentional two-second delay.

All three threw incompleteDiff at Phone.swift:759. Review was visible with 100 files, +2000 −0, zero reviewed and the first expanded patch. The stock mock workload test independently verified every filename in order and all 20 lines per file including File 100 line 1 and File 100 line 20. The installed accessibility check did not establish the full list and those final boundaries. Changing only the last file field to fixture-101.txt in a disposable mock retained patch text and totals. This control cannot discriminate because stock failed identically. Capture separate totals, element types, parsed names and last-file lines on failure to identify which predicate is missing.

### Export rejection is separate from native failures

Inspected `xcrun xcresulttool get test-results` with summary and tests, plus `xcrun xcresulttool export attachments`. The single device matched across views. Epoch-second startTime and finishTime fell inside the outer command window. Summary counts were integers. The sole configuration reported passedTests, failedTests, expectedFailures and skippedTests consistently and omitted totalTestCount. The UI test bundle was GooseUITests. Test Case nodeIdentifier and manifest testIdentifier agreed on WorkloadTests/testRecovery(), WorkloadTests/testAttachments() or WorkloadTests/testCode().

All four passing recovery bundles exited the wrapper with status 2 at simulator_timings, “expected one Simulator workload receipt”. Xcode preserved the invocation but suggestedHumanReadableName included a suffix, for example `workload-recovery-<invocation>_0_<uuid>.json` and `<invocation>-recovery-close-seconds_0_<uuid>.json`. The anchored receipt pattern requires .json immediately after the invocation. The unchanged simulator_case also rejected these original pairs. No run.json for those four. The five native stock failures exited 65 and retained run.json with the requested scenario and null measurement.

Each invocation was distinct and its receipt matched the controller profile and manifest. Export arrays placed newer JSON first. Receipt timestamps preceded inputs and timings where present. No launch cases or multi-reset chronology tested. Removing only the observed export suffix in memory for diagnosis allowed the checked-in parser to verify recovery durations. Original bundles and exports retained locally. Recommend recognizing validated export suffixes, preserving duplicates for rejection and ordering receipts by verified chronology. Recheck with actual Xcode exports.

### Offline checks and follow-up

- `cargo test --locked -p <mock> --test workload` passed 7 Goose and 3 Code tests. Python unittest discovery under scripts/tests passed test_performance_images.py (9), test_ios_intervals.py (6) and test_simulator_case.py (4).
- `python3 -B -m unittest discover -s scripts/tests -p test_performance_fixtures.py` had 17 passes and three errors on both attempts. The two busy-port tests hit macOS errno 42 reading SO_ACCEPTCONN at lines 118 and 282. The refused-upstream silent test timed out waiting for EOF one second after restore at line 326. Check listener preservation portably and investigate the restore path separately from installed silent recovery.
- Resolve the driver and export issues and repeat on stock before accepting calibration. No signed performance, memory or energy conclusions. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain unrun. iOS 27.2 UIScene remains for separate owner review.

## phase-3-70d0f1a-02

**Hold Phase 3 calibration.** Tested `70d0f1adc63014716da8c7a6784d872d47617f01`. Completed 2026-12-20 23:09:54 UTC. All four retained recovery parses and three focused fixture tests passed. Three fresh stock invocations, one native pass, two native failures, zero skips or retries. None yielded an accepted measurement. The tray wrapper rejected a changed bundle after successful extraction. Image failed again on cycle eight. Code showed Review but never obtained a Review snapshot.

### Environment and procedure

Read the handoff at `739c8b0`, prior report, AGENTS.md, CONTEXT.md and performance procedure. Verified ancestry and clean detached HEAD. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10, Python 3.13.3. A new disposable iPhone 17 matched the previous iOS 26.5 (23F77), Large light configuration. Headless, software keyboard, temporary idle sleep assertion on battery. Setup confirmed keyboard dismissal and Files access.

Built once with `cargo build --locked -p mock-goose-server -p mock-opencode-server` and `dx build --ios`. Reused the unchanged binaries and one unseeded bundle copied outside Git. Used fresh installations, loopback processes, invocations and outputs. Ran `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json` with the matching binary directory. Polled /counts independently and retained the event records. Used `python3 -B scripts/run-simulator-measurement.py` with exact revision, app, Simulator, case and output arguments. Selected WorkloadTests/testAttachments with TEST_RUNNER_GOOSE_PERF_PICKER set to tray then image and WorkloadTests/testCode without an override. Compared Simulator recordings, activities, both xcresulttool test-results views and exported attachments. No tracked modifications.

### Recovery parser diagnostics passed 4/4

Reused original bundles, controller observations, exports and fixture from `f9b68479f0a7c4d6e2267765c7c02fc3a6efb1d7`. No new recovery runs or reconstructed capture records. Ran the new read_verdict and check_verdict on original evidence. Compared exported_attachments with export_pairs as multisets of name and byte pairs, preserving multiplicity. Each had one native pass, zero skips, a matching receipt and one recovery timing file with the requested mode. The exporter suffix was removed correctly. The timestamp field was a JSON number decoded as a Python float in epoch seconds. Receipts preceded timings by timestamp despite newest-first array order.

MEASURE simulator_timings matched all distinct original invocations, fixture contents and recorded durations. Retry durations matched the independent controller milliseconds divided by 1,000. All original session sequences matched. These are old-run diagnostics only.

| Mode | Final proxy attempts | Loads | Prompts | Retry (s) | Ready (s) | Probe (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Resume | 1 | 1 | 1 | n/a | 0.1133 | 2.7996 |
| Close | 3 | 2 | 1 | 0.0052 | 2.1325 | 2.8057 |
| Restored close | 3 | 2 | 1 | 0.0042 | 2.0907 | 2.8143 |
| Silent | 2 | 2 | 1 | 88.2092 | 0.1608 | 2.8369 |

All three requested cases passed under `python3 -B -m unittest` in scripts.tests.test_performance_fixtures. Ran FunctionalTrialTests.test_busy_absent_peer_invalidates_trial_without_stopping_it, WorkloadTests.test_busy_port_keeps_unrelated_listener and WorkloadTests.test_silent_hides_refused_upstream_until_restore.

### Picker observations

Verified original inputs in the actual Simulator Files location before selection via `python3 scripts/performance-images.py --verify <mode> <directory>`. Staged just the six tray files (7,999,999 bytes) or large.png alone (4096 × 3072). Reverified image bytes after failure. Both modes had one load and zero prompts. Open replaced Cancel after selection. The driver tapped Open and waited for both to disappear. Video showed Files dismiss and the composer return.

- **Tray passed natively.** Six ordered additions and six front removals. Files 1, 2, 4, 5 and 6 were present on the first query, leaving onset unresolved. File 3 took a subsequent query. Parsed diagnostic intervals in order were 0.0523, 0.0210, 0.0699, 0.0243, 0.0237 and 0.0265 seconds. These are accessibility observations after dismissal, not paint measurements.
- **Image failed natively.** Select and remove large.png repeatedly on the same fresh install. Seven complete cycles with named images and removals. Cycle 5 needed a later query, the other six hit immediately. On the eighth Open, Files dismissed and video showed “Not attached: large.png could not be read”. Phone.swift:953 raised missingAttachment for the named thumbnail. Cycles 9–10 were never reached. Instrument decode, canvas rendering and file read failures separately. Skipped the conditional thumbnail control and restoration because stock failed.

### Code failed natively

Open the sidebar search chat, send slow notool, return, reopen and tap Diff. Cold content, stream echo and completion, keyboard dismissal, read-only cached turn before the delayed refresh, “History refreshed.” and enabled composer all preceded Diff. The controller's Goose loads and prompts stayed zero as expected for Code. Those counters do not measure Code traffic.

Diff was tapped at XCTest 41.67 seconds. Video showed Review, 100 files, +2000 −0, zero reviewed, fixture-001.txt expanded and the next header. There were 26 WebView lookups after the tap. Phone.swift:794 reported **incompleteDiff No Review snapshot**. No successful snapshot reached the type and name collector, so there were no sampled element types or parsed names to report. All 100 ordered filenames and both exact final-file boundaries remain unverified in the installed view. Capture the thrown web.snapshot() error currently discarded by try? before adjusting matching. Skipped the wrong-name control and restoration because stock failed.

### Wrapper evidence and next step

One method per bundle. Summary, tests, device, method identifier, invocation, receipt and scenario agreed. Image and Code exited 65 with failed run records and null measurements. Those were native failures. Tray exited 2 with “bundle changed while extracting results”. Its three JSON attachments passed direct parsing with the expected input, receipt and seconds. Retained capture.json and a separately verified SHA-256. recheck_capture rejected the changed bundle as incompatible.

Only database.sqlite3 had a modification time after the tray command window. It appeared about 0.22 seconds after command completion. On a disposable copy excluding only that late file, the full wrapper hash matched the original capture digest. Running `xcrun xcresulttool get test-results summary` on that copy created database.sqlite3 and changed the hash. Reading both views and exporting again on an already indexed copy left the contents stable. Preserve the original bundle and digest, perform extraction on a separate verified copy and recheck the untouched source. Do not accept this capture as a successful measurement.

Repeat the affected cases after fixes. No signed performance, energy or memory conclusions. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain outstanding. Keep iOS 27.2 UIScene for separate owner review.

## phase-3-870b018-03

**Hold Phase 3 calibration.** Tested `870b018f1fb502f58ddf9520ecceda9bf88df267`. Completed 2026-12-20 23:29:52 UTC. Two native failures in two first attempts, zero skips and zero retries. The eighth image failed at **Decode**. Review rendered but XCTest found **multiple matching elements** when resolving the WebView. The old tray capture passed the separate extraction diagnostic.

### Setup and evidence

Verified the request at `166d128`, ancestry and clean detached HEAD. Read AGENTS.md, CONTEXT.md, the performance procedure and the previous report. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10, Python 3.13.3. Disposable iPhone 17, iOS 26.5, Large light, software keyboard, temporary idle sleep assertion on battery.

Built once with `dx build --ios` in debug mode and confirmed the debug stage warning in the executable. Built the unchanged mocks once with `cargo build --locked -p mock-goose-server -p mock-opencode-server`. Used the same app and binaries across fresh unseeded installs with new loopback controllers, invocations and output directories. Ran `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json` with the debug binaries and `python3 -B scripts/run-simulator-measurement.py` with the exact revision, app, Simulator and single method. Polled /counts independently and retained events, activities, logs and video locally.

Both wrappers exited 65. Both run records had the requested scenario and null measurement. No successful native capture was available for extraction. Manual xcresulttool summary, tests and attachment reads used separate copies. Each had one failed method with the correct identifier and fixture receipt. Both original bundles still matched their recorded digests.

### Image failed on selection eight

- Ran WorkloadTests/testAttachments with `TEST_RUNNER_GOOSE_PERF_PICKER=image`. Verified the sole staged large.png in Simulator Files with `python3 scripts/performance-images.py --verify image` before use and after failure. One load and zero prompts.
- Select the same image and tap Open, then remove the named thumbnail. All seven completed cycles hit on the first return query, so onset is unresolved. After the eighth Open, Files dismissed and the app reported that large.png could not be read. Phone.swift:965 timed out waiting for the named image. No eighth removal or cycles nine and ten.
- XCTest sent stdout to the null device. The launch observer's first LLDB redirection failed on an ambiguous function name. The second succeeded during settings setup, before the first selection. Startup output was missed. The debugger detached before picker interaction. The redirected stream covered all eight selections through dismissal and yielded one fixed stage, **Decode**. This includes deferred file reads. The warning alone cannot distinguish a file-read failure from image decoding. Investigate the file data and image decode paths separately before changing rendering or timeouts.

### Code failed at WebView resolution

- Ran WorkloadTests/testCode without overrides. Open the sidebar search chat, send slow notool, reopen the chat and tap Diff. Cold content, streamed echo and answer, keyboard dismissal, read-only cached turn and delayed “History refreshed.” with enabled Send preceded Diff. Video and the completed preceding assertions agreed. The controller showed zero Goose loads and prompts, which do not count Code traffic.
- Diff was tapped at 42.02 XCTest seconds. Video showed Review, 100 files, +2000 −0, zero reviewed and the first expanded patch. Phone.swift:806 reported incompleteDiff with no Review snapshot. **Zero successful Review snapshots** across 25 WebView lookups. No parsed name or type samples were produced. The complete ordered list and both exact final-file boundaries remain unverified.
- lastSnapshotError domain `com.apple.dt.xctest.ui-testing.error`, code `10006`. The activity marked the reason unclassified. Runner diagnostics exported from the disposable result copy identified multiple matching elements when finding a single element. The driver uses `app.webViews.element`. The reason filter expects different wording. Resolve the Review WebView by its content or inspect the application snapshot and require a unique Review subtree. Retain the exact file, total and line checks.

Skipped both conditional controls and restored positives because both stock cases failed. No new tray, recovery or unrelated suite runs.

### Retained tray extraction passed as a diagnostic only

Reconstructed a scratch copy of the previous `70d0f1a` tray evidence excluding only the known late root database.sqlite3. Verified the original independently stored SHA-256 of capture.json and the full reconstructed bundle digest against that record **before** calling recheck_capture. Used the original Simulator identity and digest-matched v1 bytes. All six timings and the invocation matched the prior export exactly. In file order the rounded seconds were 0.05230, 0.02104, 0.06985, 0.02426, 0.02374 and 0.02653.

Rechecked both capture files and both bundle hashes afterward. The inputs stayed unchanged and no index appeared in the reconstructed input. The rejected historical capture remains diagnostic only. No signed performance, memory or energy conclusions. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain outstanding. Keep iOS 27.2 UIScene separate for owner review.

## phase-3-41df1b9-04

**Hold image calibration. Code passed, including extraction and the negative control.** Tested `41df1b9574385300fdb76ab0854b07b9cfa34cb8`. Completed 2026-12-20 23:50:45 UTC. Two initial stock invocations, one pass and one failure. The separate Code control failed for the intended reason and the restored stock run passed. Four executions, no skips or retries.

### Setup and evidence

Checked the request at `3810a1f`, ancestry, clean detached HEAD, AGENTS.md, CONTEXT.md, the performance procedure and previous findings. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10, Python 3.13.3. Used a new disposable iPhone 17 matching iOS 26.5, Large light, software keyboard and a temporary idle sleep assertion. Setup began on battery and the host was charging during testing.

Built one stock debug app with `dx build --ios` and the unchanged mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server`. Reused that app with fresh unseeded installs, invocation IDs, loopback controllers and output directories. Used `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json` with the matching binaries. Ran `python3 -B scripts/run-simulator-measurement.py` with the exact revision, copied app, Simulator, selected case and new output for each stock invocation.

Polled /counts separately and kept events, video, activities, receipts and logs locally. Manual xcresulttool summary, tests, activities and attachment reads used disposable copies. Confirmed one matching method per bundle. All three original wrapper bundle hashes matched the recorded digests after inspection. Verified both successful capture checksums. The direct control bundle matched its inspection copy after accounting for the new index in the copy. No tracked or baseline changes during testing.

### Image failed at FileRead

Ran WorkloadTests/testAttachments with TEST_RUNNER_GOOSE_PERF_PICKER=image. Used `python3 scripts/performance-images.py --verify image` on Simulator storage before and after. Only the verified 3,149,108-byte large.png was staged. Independent counts showed one load and zero prompts.

1. Select large.png, tap Open, wait for Files dismissal, require one named thumbnail and Remove control, remove it and repeat on the same installation.
2. Seven selections and removals completed. Cycles 1–3 and 5–7 hit on the first return query, so visual onset remains unresolved. Cycle 4 needed a subsequent query.
3. On the eighth Open, Files dismissed and video showed “Not attached: large.png could not be read”. Phone.swift:990 reported missingAttachment for the named thumbnail. No eighth removal or cycles 9–10. Native exit 65 with a null measurement. No parser failure. Skipped the conditional missing-thumbnail control and restoration because stock failed.

The launch observer redirected the disposable app's stdout with LLDB and detached before the first selection. Early startup output before redirection was unavailable. The captured stream covered all eight selections. The single fixed stage was **FileRead**. The explicit fallback read failed before a second decode. This stage includes a reader error, abort or thrown read operation. It does not distinguish them. Separate these outcomes and investigate access to the selected file across repeated picker dismissals. Preserve the original read deadline and byte limit.

### Code and Review passed

Ran WorkloadTests/testCode without overrides. The cold sidebar chat showed the seed and enabled composer. Sending slow notool produced one echo, a growing reply, keyboard dismissal and completed response. Reopening showed the retained turn with disabled Send before the delayed “History refreshed.” and enabled composer. Video agreed with the native sequence. The controller's Goose counters remained at zero as expected for Code. They do not count Code requests.

Both stock passes found one Review heading in the application snapshot and validated its WebView. All 100 filenames were in order from fixture-001.txt through fixture-100.txt, with +2000 −0 and zero reviewed. The final file had the exact File 100 line 1 and File 100 line 20 boundaries. Both wrapper runs exited zero. Original receipt and timing pairs parsed to the retained measurements. Seconds are relative to each phase's own start.

| Stock | Cold content / ready | Echo | First answer | Complete | Cached | Fresh / ready | Diff |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | 0.3793 | 0.6187 | 0.7856 | 2.0696 | 0.3843 | 2.2633 | 2.7754 |
| Restored | 0.3796 | 0.6260 | 0.9593 | 2.3181 | 0.3886 | 2.2263 | 2.8042 |

For the control, rebuilt only the Code mock in a disposable copy with the last filename changed to fixture-101.txt, leaving patch text and totals intact. Ran `xcodebuild test` under GoosePerformance with parallel testing off and only GooseUITests/WorkloadTests/testCode. The snapshot reached Review and failed incompleteDiff as intended. Static text showed unchanged totals, progress and both boundary strings. The filename buttons listed 001–099 then 101, so no boundaries qualified under file 100. Restoring the original mock and reinstalling gave the second pass above.

No new tray, recovery or full runs. No signed performance, memory or energy conclusions. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain open. Keep iOS 27.2 UIScene separate for owner review.

## phase-3-11ade4c-05

**Hold image calibration.** Tested `11ade4cf33257faf2cc360b35baca1cc28d1bd8a`. Completed 2026-12-21 00:23:00 UTC. The first stock run passed all ten cycles and extraction. The missing-thumbnail control failed for the intended reason. Restored stock failed on cycle eight. Three invocations, one method each, zero skips or retries.

### Environment and procedure

Verified the request at `f84f1c3`, ancestry and clean detached HEAD. Reviewed AGENTS.md, CONTEXT.md, the prior report and the performance procedure. Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10 and Python 3.13.3. Used a new disposable iPhone 17 matching iOS 26.5, Large light, software keyboard and a temporary idle sleep assertion on AC power.

- Built one stock debug bundle with `dx build --ios`. Built the unchanged mocks once with `cargo build --locked -p mock-goose-server -p mock-opencode-server`. Used fresh unseeded installations, isolated loopback processes, invocation IDs and results for each case. Started `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json` with the matching binaries.
- Verified the sole 3,149,108-byte large.png in Simulator Files via `python3 scripts/performance-images.py --verify image` before and after each run. Used TEST_RUNNER_GOOSE_PERF_PICKER=image and only WorkloadTests/testAttachments. Ran `python3 -B scripts/run-simulator-measurement.py` with the exact revision, stock app, Simulator and new output for both positives. Kept the original taps and timeouts.
- Checked independent /counts, events, Simulator video, both xcresulttool views, activities and exports. Manual reads used disposable copies. All three invocations recorded one session load and zero prompts each.

### Findings

The first stock install completed all ten repeated selections and removals, including cycle eight. Files replaced Cancel with Open. Each Open dismissed Files, returned to the composer, showed one named image with one Remove control and left an empty tray after removal. Only cycle 9 needed a later query (0.1724 seconds). The other nine were present on the first query. The launch observer redirected debug stdout with LLDB before any image selection and detached. Early startup output before redirection was unavailable. No fixed failure stage appeared during the selections.

For the control, changed only the picker thumbnail field to an empty string in a disposable copy and rebuilt it. Used `xcodebuild test` with GoosePerformance, parallel testing disabled and the same single selector. The first Open returned a generic file chip and visible removal control without the thumbnail. Phone.swift:990 raised missingAttachment for large.png with thumbnail required. Native exit 65, no successful timing attachment.

### Restored stock failed on the eighth Open

Reinstalled the original unseeded stock bundle and repeated the same wrapper command with fresh mocks. Seven selections and removals completed, all present on the first return query. On the eighth Open, Files dismissed and video showed “Not attached: large.png could not be read”. Phone.swift:990 raised missingAttachment for the named thumbnail. No eighth removal or cycles nine and ten. The staged file still verified. No diagnostic rerun.

The restored run did not have the initial LLDB stdout redirection. The retained diagnostics contained no fixed failure-stage warning. The stage is **inconclusive**. The first stock success and restored failure had different debugger exposure, so these runs cannot establish a cause.

Compared the retained Simulator logs around successful selection seven and failing selection eight on the restored install. Both showed the picker returning a URL and successful sandbox extension creation. Document Manager logged URL opening error 2 and private attribute lookup error 22 (invalid argument) in both windows. These observations do not isolate the failed read. No explicit denial or storage exhaustion appeared in the inspected windows. Host storage still had about 207 GiB free. Preserve identical stdout capture across the next stock and restored runs and distinguish access to returned bytes from picker completion.

### Extraction and remaining scope

The initial stock wrapper exited zero. The original receipt, input and timing attachments parsed to the same ten intervals as the retained run record. Verified the capture checksum and both original stock bundle digests. The direct control bundle matched the inspection copy after accounting for its new index. Both failures exited 65 in XCTest and had no successful timing attachment. Restored stock retained a null measurement. There was no parser rejection.

First-query hits leave visual onset unresolved. No signed performance, memory or energy conclusions. No tray, Code, recovery or broader suites ran. Signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux remain outstanding. Keep iOS 27.2 UIScene separate for owner review.

## phase-3-29317a2-06

**PASS** for the focused Files image check at `29317a2899ab84257233fcc84e73632bd068da5e`, completed 2026-12-21 00:46 UTC. Restored selection eight passed on the first query. The previous failure did not recur in these two stock runs. This does not establish that intermittent access loss is eliminated.

Verified ancestry and clean detached HEAD. Used macOS 26.6.1 (25G76) on Apple silicon, Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10 and Python 3.13.3. One disposable iPhone 17 Simulator ran iOS 26.5 with Large text, light appearance, software keyboard and temporary idle sleep prevention.

- Built stock once with `dx build --ios` and reused mocks from `cargo build --locked -p mock-goose-server -p mock-opencode-server`. Each case used a fresh unseeded install and fresh loopback `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json`. Independent counts and events confirmed one load and zero prompts per case.
- Verified the sole Files input with `python3 scripts/performance-images.py --verify image` before and after each case, including the control failure. The original large.png was 4096 × 3072 and 3,149,108 bytes.
- Both stock runs used `TEST_RUNNER_GOOSE_PERF_PICKER=image python3 -B scripts/run-simulator-measurement.py` with the exact revision, same app and Simulator, `--case WorkloadTests/testAttachments` and distinct output directories. Gestures and timeouts remained unchanged.

| First outcome | Files dismissed | Named thumbnails removed | First-query hits | Native and extraction |
| --- | --- | --- | --- | --- |
| Stock | 10/10 | 10/10 | 10/10 | Passed, wrapper exit 0 |
| Missing-thumbnail control | 1/1 | 0 | No completed sample | Expected failure, exit 65 |
| Original stock restored | 10/10 | 10/10 | 9/10 | Passed, wrapper exit 0 |

To reproduce the control, clear only the thumbnail string in a disposable source copy, rebuild and run the same image method with `xcodebuild test -scheme GoosePerformance -parallel-testing-enabled NO` and the single test selector. On the first Open, video showed a generic file icon, large.png, size and removal control. Phone.swift:990 raised missingAttachment with thumbnail required. The direct control produced no successful timing sample. No retries.

Restored cycle two missed the first query and succeeded within the original timeout (181.5 ms). Other restored observations were 29.2–32.1 ms and initial stock was 28.3–30.4 ms. First-query hits leave exact render onset unresolved. Both stock runs used the same stdout redirection and LLDB procedure. Startup output before attachment was unavailable. Detach finished at 20.93 s and 15.00 s, before first Open at 52.64 s and 50.69 s respectively. Neither capture contained an image failure stage.

Checked video and activities locally. Manual xcresulttool inspection used disposable copies. Original result bundle digests verified across all cases. Both stock captures matched extracted cycles and receipts.

Keep the regression check and watch restored cycle two for delayed presentation. Skipped unrelated suites. Signed performance, LIVE, Android, accessibility and pinned checks remain open. iOS 27.2 UIScene remains separate for owner review.

## phase-3-41b37e2-07

**PASS** for native tray behavior and extraction at `41b37e2200ffe5e5fffd1ebb5f08fe69e016a7a4`, completed 2026-12-21 01:02 UTC. One attempt, no retries or failures.

Verified ancestry and clean detached HEAD. Used macOS 26.6.1 (25G76) arm64, Xcode 27.2 (27B52), Rust 1.98.0 and Python 3.13.3. A disposable iPhone 17 Simulator ran iOS 26.5, Large text, light appearance and software keyboard. Removed the setup install before the fresh unseeded measurement.

- Reused the stock debug app built at `29317a2899ab84257233fcc84e73632bd068da5e`. Git showed unchanged app build inputs. Its executable SHA-256 matched both previous stock captures and the installed executable before and after this run. Rebuilt missing mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server`.
- Verified only tray-1.txt through tray-6.txt in the Simulator Files folder before and after with `python3 scripts/performance-images.py --verify tray` (7,999,999 bytes). Used the target revision's test resources, manifest and fresh loopback controller via `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json --bin-dir target/debug`.
- Ran `TEST_RUNNER_GOOSE_PERF_PICKER=tray python3 -B scripts/run-simulator-measurement.py` with the exact revision, stock app, disposable Simulator, `--case WorkloadTests/testAttachments` and new output. Original gestures and timeouts, exit 0.

**Native PASS.** All six Files sheets dismissed. The tray started empty, showed the expected order after each addition and each front removal, and ended empty. Independent events recorded one session list and one session load. Counts confirmed one load and zero prompts. All six controls appeared on the first return query, leaving exact presentation onset unresolved.

**Extraction PASS.** The workload receipt, invocation, tray input and manifest matched. Manual xcresulttool inspection on a disposable copy reproduced the wrapper measurements. The original result bundle digest and separately retained capture SHA-256 verified. Video and activities remain local.

| Metric | Seconds |
| --- | ---: |
| picker-tray.file-1 | 0.021492 |
| picker-tray.file-2 | 0.022266 |
| picker-tray.file-3 | 0.023266 |
| picker-tray.file-4 | 0.024464 |
| picker-tray.file-5 | 0.024849 |
| picker-tray.file-6 | 0.025128 |

Retain this as Simulator calibration. Skipped other workloads. Signed performance, LIVE, Android, accessibility and pinned checks remain open. Keep iOS 27.2 UIScene separate for owner review.

## phase-3-7509807-08

**PASS** for the four requested native and extraction checks at `7509807600ff82ee9d2cb8264e711130b58e2203`, completed 2026-12-21 01:22 UTC. All four passed on the first attempt. **Visual follow-up** for both completed streams is recommended.

Verified ancestry and clean detached HEAD. Used macOS 26.6.1 (25G76) arm64, Xcode 27.2 (27B52), Python 3.13.3 and a disposable iPhone 17 Simulator on iOS 26.5 with Large text, light appearance and software keyboard. Reused the tray run's stock debug app built at 29317a2 with Rust 1.98.0. App inputs were unchanged and the executable hash matched the tray capture and installed binaries. Built the changed Goose mock and missing Code mock once from scratch with Rust 1.91.1 via `cargo build --manifest-path <checkout>/Cargo.toml --locked -p mock-goose-server -p mock-opencode-server`.

Each row used a fresh unseeded install, invocation, output and loopback `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json --bin-dir target/debug`. Set `TEST_RUNNER_GOOSE_PERF_SCENARIO` per row and ran `python3 -B scripts/run-simulator-measurement.py` with the exact revision, app, Simulator and single case. Preserved gestures and timeouts.

| Scenario | Native / extraction | Observations in seconds | Loads / prompts |
| --- | --- | --- | --- |
| history-50 | Pass / pass | Load 0.4134, reopen 0.4247 | 2 / 0 |
| history-600 | Pass / pass | Load 0.9517, reopen 0.9023 | 2 / 0 |
| burst | Pass / pass | Echo 0.6418, first answer 0.9358, complete 2.1627 | 1 / 1 |
| slow | Pass / pass | Echo 0.6274, first answer 1.4267, complete 17.0758 | 1 / 1 |

**CoreMeasurements/testReplayAndWarmOpen.** Both opens exposed every ordered marker, one final answer and enabled Send. Video confirmed Answer 48 followed by Question 49 and completed Tool 50, and the longer history ending at Answer 600. Question, completed tool, answer, complete and ready tied within each sample, so exact presentation order remains unresolved. Independent events showed two distinct loads per scenario, starting chat then target. Reopening added none.

**CoreMeasurements/testStreamAndStop.** Both completed turns exposed one echo, all 40 ordered markers and enabled Send. Independent counts and events agreed. Video showed growing numbered paragraphs and continuous text. In both cases the viewport moved back to the opening lines as Send returned, with the jump button visible. XCTest confirmed the final marker through accessibility. Review scroll position separately before drawing conclusions about visible completion.

Verified all four workload receipts against the manifest and controller profiles, distinct invocations, 26 extracted intervals in seconds, original bundle digests and capture checksums. Manual xcresulttool reads used disposable copies. Video and activities remain local. Relied on existing cloud missing-item and repeated-item controls. No control builds or retries. Deferred history-200 and even to sign-off and skipped unrelated suites. Signed performance, LIVE, Android, accessibility and pinned checks remain open. Keep iOS 27.2 UIScene separate for owner review.

## phase-3-114677c-09

**HOLD for visible completion in both modes.** Reviewed trial 08 evidence on 2026-12-21 at 01:39 UTC. The tested SHA was `7509807600ff82ee9d2cb8264e711130b58e2203`. Verified ancestry and clean detached checkout of `114677c553d6e0479d3d16422246671577731163`. Skipped building and running that driver because both recordings locate the reset at the transition from Stop to Send.

Trial 08 used macOS 26.6.1 arm64, Xcode 27.2, iPhone 17 Simulator on iOS 26.5, Large text, light appearance, software keyboard, stock 29317a2 debug app and isolated mocks. To reproduce, use a fresh unseeded install per mode and run `TEST_RUNNER_GOOSE_PERF_SCENARIO=<mode> python3 -B scripts/run-simulator-measurement.py` with the tested revision, app, Simulator, `--case CoreMeasurements/testStreamAndStop` and a fresh output. Leave the transcript untouched after sending.

Inspected disposable copies of videos, XCTest activities, controller events and exports. Used FFmpeg 9.0.2 with `-copyts -sseof -1.3`, `showinfo` and adjacent decoded frames. Times below are seconds from the start of each recording.

| Mode | Last Stop frame | First Send frame | Jump visible |
| --- | --- | --- | --- |
| burst | 32.405, Line 30 near bottom | 32.412, opening question and Line 1 | 32.472 |
| slow | 47.442, chunk 39 near bottom | 47.463, opening question and chunk 1 | 47.477 |

The title changed with Send and the viewport moved to the opening text in that same frame. Jump then appeared and remained visible through the final frames. Neither recording showed the final marker at the bottom after completion. No scroll or Jump tap intervened.

The trial 08 driver required enabled Send, one echo and all 40 ordered markers in a WebView snapshot before the separate echo and controller counts. Activities place the final echo query 37 ms before teardown for burst and 24 ms before teardown for slow. The reset was already visible on Send's return. No separate reset appeared during teardown. This establishes the visible transition, without assuming synchronized video and XCTest clocks or identifying the underlying code path.

**Native content and extraction passed** in trial 08. Each controller recorded one load and one prompt. Python 3.13.3 replay of `exported_attachments` and `simulator_timings` matched both workload receipts, invocations and recorded measurements. Completion was 2.1627 s for burst and 17.0758 s for slow.

Review scroll retention during completion and title changes. Trial 08 lacks numeric tail geometry and Jump hittability before and after counts. The new assertions remain untested. No retries or other suites. Signed performance, LIVE, Android, accessibility and pinned checks remain open. Keep iOS 27.2 UIScene separate for owner review.

## phase-3-0444d31-10

**PASS** for visible completion, native checks and extraction in burst and slow at `0444d310047c63640923a6c57d1705baab16631e`. Completed 2026-12-21 02:01 UTC. Both passed on the first attempt. The reset documented in trial 09 did not recur.

Verified ancestry and clean detached HEAD. Used macOS 26.6.1 arm64, Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10 and Python 3.13.3. Built the stock debug app once with `dx build --ios`. The first wrapper run compiled the trial 09 driver and the second reused it. Checked unchanged trial 08 mock inputs and both retained binaries with `shasum -a 256 -c mocks.sha256`. Used retained comparison footage without rebuilding the reference.

One disposable iPhone 17 Simulator ran iOS 26.5, Large text, light appearance and software keyboard. Each mode used a fresh unseeded install, loopback `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json --bin-dir <verified-mocks>`, invocation and output. Ran `TEST_RUNNER_GOOSE_PERF_SCENARIO=<mode> python3 -B scripts/run-simulator-measurement.py` with the exact revision, app, Simulator and `--case CoreMeasurements/testStreamAndStop`. Kept gestures, observers and timeouts unchanged.

| Mode | Echo / first answer / completion (s) | Last Stop frame → first Send frame | Tail bottom before / after counts | Jump hittable before / after |
| --- | --- | --- | --- | --- |
| burst | 0.6262 / 0.9585 / 2.1745 | Line 30 → Line 40 | 726 / 726 pt | No / No |
| slow | 0.6354 / 1.3946 / 17.1400 | Chunk 39 → chunk 40 | 726 / 726 pt | No / No |

FFmpeg frame inspection showed the title change and Send return with the final marker fully visible. Both recordings held the tail through the last frame without a visible transient reset or Jump. The exposed transcript spanned y=124–737 pt. The continuous answer extended above the viewport while its bottom remained 11 pt inside.

Both runs exposed 40 ordered markers, one echo and enabled Send. Controller counts and independent events agreed on one load and one prompt each. Both wrappers exited 0. Disposable inspection copies confirmed activities, receipts, manifest and all six intervals. Verified installed executable hashes, original result bundle digests and capture checksums.

Retain both modes as regression checks. These single Simulator observations cannot establish signed performance. No retries or unrelated suites. Signed performance, LIVE, Android, accessibility and pinned checks remain open. Leave iOS 27.2 UIScene for separate owner review.

## phase-3-68145fd-11

**PASS for retained launch parsing only**, completed 2026-12-21 02:58 UTC on macOS 26.6.1 (25G76), Python 3.13.3. Verified ancestry and clean detached parser revision `68145fd990119f018ced749964fd343a85e341a4`. The three retained Xcode exports came from Phase 2B trial 09 at `d34da19b348e8000dad6c813f2e3063eb1eb9c46`.

Read the original fixture with `git show d34da19:tests/fixtures/performance/v1.json` and decoded its bytes as JSON without adding simulator_intervals. Used `python3 -B` to call `exported_attachments(folder, "CoreMeasurements/testLaunchAndConnect")` directly on each existing export, then `parse_launch_attachments(pairs, invocations, manifest)` with the resulting seeded receipt order.

All three manifests listed the two receipts newest first. Both timestamps in each pair were positive, finite, distinct numbers. Ascending order matched the independent XCTest attachment activities for both callbacks in every run. The earlier receipt matched the Settings-only first-install warm-up by invocation, even though XCTest attached that timing after both receipts.

| First outcome | Receipt separation (s) | Discarded Settings (s) | Relaunch Settings / Connect / Resume (s) |
| --- | ---: | ---: | --- |
| Stock passed | 5.318 | 2.9482 | 2.9466 / 1.4333 / 1.1671 |
| Restored passed | 4.982 | 2.9409 | 2.9295 / 1.4279 / 1.1655 |
| Renamed-row control rejected as expected | 4.964 | 2.9671 | No retained timing |

Both positives returned only process relaunch values and matched the prior report to four decimals. With both receipts and only warm-up timing, the control raised `missing measurement attachment`. No retries or missing callback evidence. Preserve the timestamp-order check and defer fresh native coverage to sign-off. No builds, XCTest runs, device actions, capture changes or baseline updates.

## phase-3-d34da19-12

**HOLD for visible replay evidence.** Historical review completed 2026-12-21 04:29 UTC. Verified ancestry and clean detached revision `d34da19b348e8000dad6c813f2e3063eb1eb9c46`. Reviewed Phase 2B trial 09 on macOS 26.6.1 with Xcode 27.2 (27B52) and Python 3.13.3. The original configuration was iPhone 17, iOS 26.5 Simulator, Large text and light appearance.

No replay recording or screenshot was retained for any of the three attempts. Each existing CoreMeasurements/testReplayAndWarmOpen export contained only a receipt and two timing JSON files. On disposable bundle copies, `xcrun xcresulttool get test-results activities` identified both target taps per attempt with no visual attachments. `xcrun xcresulttool export diagnostics` yielded logs and text only. No separate replay video was found.

| Attempt | Initial server load, text / ready (s) | Retained reopen, text / ready (s) |
| --- | --- | --- |
| Seeded control | 0.3680 / 0.3680 | 0.3815 / 0.3815 |
| Load-delay | 0.3676 / 0.7143 | 0.3824 / 0.3824 |
| Separate load-delay diagnostic | 0.3611 / 0.7493 | 0.3794 / 0.3794 |

Times are accessibility observations relative to each phase's own tap, rounded to four decimals. Question, completed tool and full answer tied in every sample. The delayed server observation preceded readiness by 0.3467 s. Whether readable text appeared while the composer was visibly loading remains unresolved, as do occlusion, frame precision and visual ordering.

The diagnostic added a wall-clock sample before the tap timer and mock queue timestamps. Its acknowledgement enqueue at +0.6622 s cannot bound the first readable frame or establish socket delivery. No cross-attempt alignment was used.

Defer the visual check to sign-off with synchronized video retained for successful runs. No builds, installs, Simulator actions, XCTest reruns or baseline changes.

## phase-3-1b5bdd1-13

**PASS for Task 5 Simulator replay** at `1b5bdd1791ddbda49999bad986cb2a0ffb86f97c`, completed 2026-12-23 03:16 UTC. Both first attempts passed native checks and extraction. Delayed replay was readable while the composer was still loading. The count-to-tap activity survived both runs.

Verified ancestry and clean detached HEAD. Used macOS 26.6.1 arm64, Xcode 27.2, Rust 1.98.0, dx 0.7.10, Python 3.13.3 and disposable iPhone 17 Simulator on iOS 26.5, Large text, light appearance and software keyboard. Built once with `dx build --ios` and `cargo build --locked -p mock-goose-server`, reusing the checksum-verified Code mock. Window-based keyboard preparation was interrupted before testing. Resumed with the approved headless DeviceSetup helper and removed the setup install.

Each fresh unseeded install used a new loopback `python3 -B scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json --bin-dir <mocks> --load-timings <new-directory>`. Set TEST_RUNNER_GOOSE_PERF_SCENARIO to seeded then load-delay and ran `python3 -B scripts/run-simulator-measurement.py --case CoreMeasurements/testReplayAndWarmOpen --replay-video` with exact revision, app, Simulator and fresh output. No replay retries or other workloads.

| Scenario and open | Accessibility text / ready from tap (s) | Last list frame → first readable frame (ms) |
| --- | --- | --- |
| Seeded server | 0.3833 / 0.3833 | −16.7 → 0 |
| Seeded reopen | 0.3880 / 0.3880 | −16.7 → 0 |
| Delayed server | 0.3683 / 0.7561 | −18.3 → 0 |
| Delayed reopen | 0.3746 / 0.3746 | −20.0 → 0 |

**Video.** Each open has its own zero at the first readable recorded frame. Adjacent FFmpeg presentation timestamps bound the transitions. The question, completed shell tool and full answer through README appeared together without occlusion. Their individual order is unresolved. On the delayed server open the Session selector and gray arrow persisted through +440 ms. Model and Auto controls appeared by +495 ms, followed by Send darkening. The seeded server already showed those controls at zero with the arrow fading in. Both reopens showed a dark Send arrow at zero. Pixels alone cannot time enablement. Recording overhead and variable frame gaps limit precision.

**Controller and queue.** Each receipt matched exactly one activity and both timing rows by invocation. Independent requests showed certificate then target, zero prompts and no third load. Counts advanced from one to two and stayed at two on reopen. Delayed count-to-tap plus full-answer observation was 0.021654 + 0.368298 = 0.389952 s. Target dispatch to acknowledgement send start took 0.504827 s. Even adding 0.020 s gives 0.409952 s, strictly earlier. This engineering allowance assumes comparable same-host monotonic rates for Simulator uptime and Rust Instant. It exceeds the 2 ms discrepancy between the delayed XCTest activity span and rounded elapsed time over 28.83 s, allowing additional rounding and drift. No interruption appeared during the run. This supports accessibility before enqueue under that assumption. Video has no shared clock anchor and socket delivery remains unknown.

Verified the original bundle, capture and video digests and inspected copies of footage and results. Keep these paired observations for Simulator sign-off. Signed performance, LIVE, Android, accessibility and pinned checks remain open. Leave iOS 27.2 UIScene for owner review.

Publication request `phase-3-1b5bdd1-14` uses the saved results above. No builds, installs or tests were repeated.

## phase-3-bf3621f-15

**Targeted Simulator checks passed. Full gallery incomplete.** Tested `bf3621f52776566a5e796b7ca8e4f1b74f98912a` on 2026-12-23 23:54 through 2026-12-24 00:05 UTC. Verified ancestry with `git merge-base --is-ancestor`, clean detached HEAD before and after, and matching built and installed executable digests. macOS 26.6.1 arm64, Xcode 27.2, iPhone 17 Simulator iOS 26.5, Large, light, software keyboard, Rust 1.98.0, Dioxus CLI 0.7.10, Python 3.13.3, Node 26.8.2 and Playwright 1.62.1.

Ran `dx build --ios`, `cargo build --locked -p mock-goose-server -p mock-opencode-server`, `xcrun simctl install`, `launch --console-pty` and `xcodebuild test` with disposable headless DeviceSetup and Gallery drivers. Used fresh installs of one debug build and loopback mocks only. Checked screenshots, accessibility snapshots, DOM logs and request counts independently. Stopped mocks and removed the disposable Simulator.

- **Goose passed on first send.** Opened the seeded chat, entered an ordinary prompt, dismissed the keyboard, then sent once. Settled chat-confirm showed shell: uname -a and Always allow, Allow once, Reject and Always reject. Tapped Allow once exactly once. Settled chat showed the completed tool, formatted answer, fenced Bash command and table. Opened the drawer separately after leaving chat. One prompt recorded.
- **Code passed with a timing caveat.** Used the existing local failure relay to return 503 before forwarding creation. The first automatic list fetch succeeded immediately, exposing the refreshed list directly. Four draft rows and Sonnet 4.5 remained visible. Scrolled the list, extended the draft to make a long transcript and explicitly resubmitted. One forwarded create and one asynchronous prompt. Scrolled away from the bottom and tapped Jump while Preparing workspace was visible. Jump returned to the answer tail. Notice, Jump and input remained separate.
- **Manual recovery passed on the second timing attempt.** In a separate install extended the disposable relay to also refuse the first list GET after each refused create. Start disabled and Refresh sessions appeared. On the first attempt periodic polling replaced the button before the driver could tap it. Recorded that miss. Repeated the fault just after a poll, tapped Refresh sessions during the notice and scrolled the returned list. The draft, model, list and re-enabled Start stayed clear of the notice. Two intentional starts, both refused, zero forwarded creates or prompts. No duplicate submissions in either case.
- **Gallery controls.** In a disposable copy ran `python3 -B scripts/capture-gallery.py` once over all three new mock logs without merging, then `node scripts/check-phone-gallery.js` against the original from `6afb6065390a8716429f315bd14ade456b57400c`. Original 49 phone entries alone failed both content checks with zero missing keys. Fresh 27 dumps produced 10 states, including new chat-confirm, code-list-ask and code-new-toast. Both content checks passed. The overall checker exited 1 for 42 missing keys.

Missing keys are `chat-menu`, `chat-picker`, `chat-sheet`, `chats-confirm-swiped`, `chats-drawer-swiped`, `chats-rename-swiped`, `chats-swiped`, `code-chat-confirm`, `code-chat-menu`, `code-chat-picker`, `code-chat-sheet`, `code-diff`, `code-list`, `code-list-confirm-swiped`, `code-list-drawer`, `code-list-drawer-swiped`, `code-list-swiped`, `code-pulls`, `code-pulls-confirm`, `extensions`, `extensions-detail`, `extensions-drawer`, `extensions-sheet`, `extensions-swiped`, `recipes-detail`, `recipes-detail-choices`, `recipes-detail-sheet`, `recipes-detail-toast`, `recipes-list`, `recipes-list-drawer`, `recipes-list-drawer-swiped`, `recipes-list-swiped`, `scheduler`, `scheduler-confirm-swiped`, `scheduler-detail`, `scheduler-detail-confirm`, `scheduler-drawer`, `scheduler-swiped`, `settings-drawer`, `skill`, `skills`, `skills-drawer`.

Separately regenerated from three retained Phase 2B trial 12 phone logs at `0b203fb4f0f4fbabf6bc66aecf476b860bd9f08a`. All 49 original keys plus seven additions and both content checks passed. Same iOS runtime and capture script, earlier app revision. Shared Code notice styling, viewport and attachment handling changed. Treat those logs as historical evidence only. No old states filled current gaps.

Initial setup issues included an incomplete cached browser package, a newer unavailable offline dependency, mock processes exiting on closed input, and an isolated Python import failure before a gesture. Used cached Playwright 1.62.1, held mock input open and loaded the scratch helper locally. Kept mock logs private. Recapture missing keys on the candidate and review both themes and browser interactions before replacing any baseline. Full regression, signed devices and live checks skipped. Leave iOS 27.2 UIScene for owner review.

## phase-3-bf3621f-16

**PASS for phone gallery coverage and both content checks.** Tested `bf3621f52776566a5e796b7ca8e4f1b74f98912a`. Completed 2026-12-24 00:25 UTC on Apple silicon, macOS 26.6.1, Xcode 27.2, iPhone 17 Simulator iOS 26.5, Large text, light appearance and software keyboard. Python 3.13.3, Node 26.8.2 and Playwright 1.62.1.

- Confirmed ancestry with `git merge-base --is-ancestor`, exact detached HEAD and clean status before and after capture. Reused request 15's debug app and loopback mocks. Matched the recorded app SHA-256 and compared installed executables byte for byte. Checked mock build logs, timestamps, unchanged mock sources and byte identity against the corresponding Cargo outputs. Recorded mock digests before reuse and verified them again afterward. Verified the three retained phone logs against request 15's checksums.
- Used headless `xcrun simctl` boot, install and launch with `--console-pty`, then `xcodebuild test` with DeviceSetup and the existing Gallery driver in disposable copies. A fresh disposable Simulator replaced the one removed after request 15. Separate Goose and Code installs captured all 42 missing states. No replay, Goose prompt or Code creation recovery tests were repeated.
- **First failures.** Copying only the iOS test project omitted the relative v1.json resource and stopped the setup build. Restoring the full test directory in scratch fixed it. After cancelling the scheduler delete dialog, tapping the still-swiped Nightly dependency audit row left the list open. The driver could not find Kill. Closed the swipe first, reopened the row, captured the detail and confirmation and cancelled. Both gallery driver sessions finished successfully. Checked actual emitted keys independently.
- **Gallery.** Ran `python3 -B scripts/capture-gallery.py` once in a disposable copy with both new logs followed by all three request 15 logs. No merge, DOM edits or checked-in values carried over. Ran `node scripts/check-phone-gallery.js original.json docs/gallery-states.json` against the original from `6afb6065390a8716429f315bd14ade456b57400c`. All 92 dumps were complete (65 new, 27 retained). All 52 generated phone entries matched the last logged markup for their key. **49/49 original, zero missing, zero desktop.** Additions were chat-confirm, code-list-ask and code-new-toast. The formatted Bash reply and all four permission choices passed. Both chat and chat-confirm matched request 15 exactly.

Retained the logs, generated JSON and HTML and checksums locally. Removed the disposable Simulator and stopped mocks. No baseline changes. Review the three additions and check browser interactions and computed styles in both themes before migration. Signed-device evidence and iOS 27.2 UIScene review remain separate.

## phase-3-bf3621f-17

**Inspection passed. Fixture transfer blocked pending owner authorization.** Reviewed retained output for `bf3621f52776566a5e796b7ca8e4f1b74f98912a` on 2026-12-24 at 00:58 UTC (macOS 26.6.1, Python 3.13.3, system shasum). Fixture commit SHA unavailable. No fixture branch created and neither shared gallery file changed.

- Verified ancestry, clean worktree HEAD and request 16 provenance. Used `cmp` on the generator and manifests and `shasum -a 256 -c` on both retained copies. All five source logs and both outputs matched. The JSON contains 52 phone states and no desktop states.
- Inspected parsed JSON and decoded HTML for routes, account data, credentials, tokens, paths and device identifiers. Path-like examples and endpoint placeholders traced to the checked-in source or mock fixtures. Password inputs had no populated values. No private endpoint, real credential, user data or device identifier identified.
- SHA-256 for `docs/gallery-states.json` is `b9b1b83f4f4fa2c7f5b2b2b969ee655ff1b9ebef1619f01917183d28776b8baf`.
- SHA-256 for `docs/style-gallery.html` is `6bb067ec8c81a603d6ad3459cf22243aa4cc03f46b691e2406934f7474801d6c`.

The standing publication permission covers verification reports only. Preserved both originals locally. Request owner approval for the two generated files on the separate review branch. No recapture, builds, installs, device checks or test reruns.

**Transfer completed after owner approval on 2026-12-24 at 01:06 UTC.** GitHub verified the signature on [fixture commit df9f3aca1f3ba8ea1902020fbebbfd58af929b25](https://github.com/PhillipChaffee/goose-phone-app/commit/df9f3aca1f3ba8ea1902020fbebbfd58af929b25) on `refactor/phone-gallery-bf3621f-17`. Its parent is the tested revision above. Only the two listed gallery files changed and both remote files matched the reviewed copies. The shared gallery is unchanged.

## phase-3-02bb7c9-18

**PASS for the offline route controls and device SDK type-check.** Tested `02bb7c925861cd21e8bb8dcd7d92f90ea984f49f`, completed 2026-12-24 02:28:48 UTC. Apple silicon, macOS 26.6.1, Xcode 27.2 (27B52), Apple Swift 6.4.2, iPhoneOS SDK 27.2. Verified branch ancestry with `git merge-base --is-ancestor` and clean detached HEAD before and after the checks. Outputs stayed outside Git.

From the repository root with RUN_DIR pointing to private temporary storage, ran:

```sh
xcrun swiftc -warnings-as-errors tests/ios/Driver/MockRoutes.swift scripts/tests/mock-routes.swift -o "$RUN_DIR/mock-routes" && "$RUN_DIR/mock-routes"
SDK=$(xcrun --sdk iphoneos --show-sdk-path)
PLATFORM=$(xcrun --sdk iphoneos --show-sdk-platform-path)
xcrun --sdk iphoneos swiftc -typecheck -swift-version 5 -target arm64-apple-ios16.0 -sdk "$SDK" \
  -F "$PLATFORM/Developer/Library/Frameworks" -I "$PLATFORM/Developer/usr/lib" \
  -module-name GooseUITests tests/ios/Driver/*.swift tests/ios/Cases/*.swift tests/ios/Performance/*.swift
```

Both first attempts exited 0 without diagnostics. The standalone controls exercised four services and invalid configurations offline. Swift checked all seven files together (three driver, two functional and two performance sources). No failures, retries or blockers. No Simulator, XCTest execution, discovery, installation, endpoint configuration, mock traffic or signing changes. Keep linking, runtime behavior, phase smoke and native measurement as separate checks.

## phase-3-3803aab-19

Tested `3803aab7499797a998526fca6fc477a77177bdcf` (clean detached ancestor of the request). Completed 2026-12-24 04:23:39 UTC.

**FAIL — incomplete Simulator reference.** All 37 functional cases passed. 14/15 ordinary timing trials and both controls passed individually. The image trial failed. The independent tray and Code trials passed on fresh installs. No retries, substitutions, gesture or timeout changes. No baseline frozen.

### First failure and reproduction

On a fresh iPhone 17 Large light install, stage only the verified 4096 × 3072 `large.png` in Files. Run `WorkloadTests/testAttachments` with `TEST_RUNNER_GOOSE_PERF_PICKER=image` through the measurement wrapper. Seven Open/remove cycles succeeded. On the eighth Open the recording shows “Not attached: large.png could not be read” and no thumbnail. The driver threw `missingAttachment("large.png", thumbnail: true)` at `Phone.swift:1017` (exit 65). The file still matched all 3,149,108 bytes after failure, SHA-256 `47ef7137d4a02fa10c52fbeb77c2a30416c9c1e5de427856d1391f8b6dc04297`. Investigate repeated Files import and read failures using the retained recording and result before requesting another baseline. The evidence does not establish a cause.

### Setup and functional evidence

- Apple silicon, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10, Python 3.13.3. AC, lid open, temporary `caffeinate -i`. Dedicated headless English iOS 26.5 iPhone 17 and SE (3rd generation), Large and Accessibility XXXL, light and dark. Software keyboard prepared before the matrix. Fresh installs, isolated synthetic loopback servers and matching app hashes.
- Ran `xcodebuild build-for-testing` and `test-without-building -enumerate-tests` for GooseUITests and GoosePerformance (9 and 6 methods). Nonfatal XCTest deployment target warnings. Built both mock binaries and the ios_sessions example with `cargo build --locked`, and unseeded debug app with `dx build --ios`.
- SHA-256 for the executable was `fddd3015d640e4ebd54a751785fc78891f90b81bdc75517bd941a62968d6bee2` and for `tests/fixtures/performance/v1.json` was `3fcfb6e9904681ade331b12473400061a36e3dc51359f2cc4408b00e3499bea5`.
- Ran `python3 -B scripts/simulator-baseline.py functional` per case. Goose pilot passed both ios_sessions observations with 12 lists, 3 loads, 1 prompt and 1 deletion. Drawer refresh, picker cancellation, interrupted permission (2 loads, 1 prompt, 1 ask, no reply) and Goose with Code unreachable passed.
- All 32 keyboard/Code cells passed independent observation. Each of 8 keyboard journeys had one load, two prompts and one matching cancellation forwarded before line 40, ending cancelled. Each Code journey had one history GET and one exact prompt. All 16 file payloads matched 24 bytes and all 8 expected rejections occurred. All 88 checked keyboard frames kept actions above the keyboard.
- Installed views showed formatted Goose text, draft and Jump, and Code draft, attachment and Send. At Accessibility XXXL titles ellipsized and attachment text appeared partly clipped on both sizes. One SE frame showed a transitioning picker menu over the draft. Review large-text layout separately. Persistent obstruction was not established.

### Measurements and controls

Ran `scripts/performance-images.py --verify` for image and six tray files, `scripts/performance-fixtures.py serve --load-timings` with fresh directories and `scripts/run-simulator-measurement.py` serially with the same revision and app. All 18 distinct resets matched independent controller observations, including the failed trial’s reset. Successful measurements matched their receipts and recorded load and prompt counts. Saved records contain 77/87 ordinary intervals plus 12 control intervals. No partial image cycles counted.

- Retained process-relaunch after the first launch sample was discarded. Settings 2.967 s, connect 1.480 s, resume 1.166 s.
- Seeded versus load-delay replay showed question, completed tool and answer together at 369.8 vs 368.0 ms (−1.8 ms). Ready moved from 369.8 to 754.9 ms (+385.1 ms). Reopen markers tied at 389.3 vs 386.9 ms. Both videos showed readable, unobscured answers and a dim send control before it darkened, more briefly on seeded. Tied observations cannot order individual renders. Video and measurement clocks are separate. Each replay had two distinct loads and zero prompts, with no extra load on reopen.
- Seeded versus answer-delay first answer moved from 695.4 to 1165.1 ms (+469.7 ms), local echo from 638.9 to 634.5 ms (−4.4 ms), completion from 1472.2 to 1931.9 ms. Recovery request checks matched for resume, close and silent. Single observations only.

`python3 -B scripts/simulator-baseline.py verify --revision … --app … --large … --se … --captures …` over all 54 original folders exited 1 at the failed attachment trial. No valid summary or baseline checksum. SHA-256 `e3906f73b9d0813bd915d511921bdb6c4b3db82a58a80bcef4a5583bcf7266c9` identifies only the incomplete redirected export output (9,550 bytes). Retained that output, the app and all first attempts locally. The full set has not passed cross-checks. No physical-device or iOS 27.2 UIScene testing. Linux, inventory and pinned visual comparison remain with cloud.

## phase-3-b648703-20

**FAIL.** Tested `b6487036b41ed351756cb1f106d763b85e294bc5` on a clean detached ancestor. Completed 2026-12-24 05:13:21 UTC. The eighth image selection failed again. Captured stage **ReadMissing**. Stopped after two original attempts as required. No retries or reused results.

### Reproduction and diagnostics

On a fresh iPhone 17 Large light install after the pilot, stage only `large.png` in On My iPhone. Run `TEST_RUNNER_GOOSE_PERF_PICKER=image python3 -B scripts/run-simulator-measurement.py` with the tested revision, stock app, disposable Simulator, `--case WorkloadTests/testAttachments`, fresh reset directory and new output. Used an isolated `scripts/performance-fixtures.py serve --load-timings` controller and the v1 manifest.

- Files dismissed eight times. Seven named thumbnails were removed. Six of seven successes hit on first query, including seven. Cycle four needed a later query. On eight the video shows “Not attached: large.png could not be read”. No thumbnail appeared by the original timeout. Native exit 65, `missingAttachment("large.png", thumbnail: true)` at `Phone.swift:1017`. No extracted image intervals. Independent reset and count observations matched one invocation, one load and zero prompts.
- Temporary LLDB stdout redirection detached about 16 s after test start, before first Open at 50.72 s. Startup before attachment was unavailable. One fixed failure warning reported `ReadMissing`. In `src/attach.rs` this corresponds to FileReader NotFoundError. The fallback after a failed original URL only retries a data URL for NotReadable or FileRead. ReadMissing bypasses it.
- Opens seven and eight occurred at 102.08 and 110.76 s. Simulator diagnostics showed Quick Look thumbnail association error 102 and private attribute lookup error 22 on both, so neither distinguishes the failure. No explicit memory pressure or storage exhaustion signal found in the inspected window. `scripts/performance-images.py --verify image` passed before and after. All 3,149,108 bytes still matched SHA-256 `47ef7137d4a02fa10c52fbeb77c2a30416c9c1e5de427856d1391f8b6dc04297`. The staged source does not prove continued access to the selected copy. Investigate the picked copy’s lifetime and add a NotFoundError control before another candidate.

### Setup and coverage

Apple silicon, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10, Python 3.13.3. Battery, lid open, temporary `caffeinate -i`. Headless disposable English iOS 26.5 iPhone 17 and SE (third generation). Software keyboard, Done and 24-byte Files setup confirmed on both.

- `xcodebuild build-for-testing` and `test-without-building -enumerate-tests` confirmed 9 functional and 6 performance methods. Built both mock binaries and ios_sessions with `cargo build --locked` and one unseeded debug app with `dx build --ios`. Rechecked executable SHA-256 `421e750e4446de8eca849f62ff7f1d2417048fd925f0912f48055abe85bead46`, fixture `3fcfb6e9904681ade331b12473400061a36e3dc51359f2cc4408b00e3499bea5`, mock, observer and both original bundle digests. Reviewed disposable result copies.
- `python3 -B scripts/simulator-baseline.py functional` passed the Goose pilot on iPhone 17. Both ios_sessions checks passed with 12 lists, 3 loads, 1 prompt and 1 deletion. Installed Goose screens and picker recording reviewed.
- Skipped remaining 36 functional cases, 14 ordinary timings, two delay controls and full verification. No timing shifts, replay pair, large-text or Code visual verdict, verified summary or freeze. Preserved both first attempts and evidence locally. iOS 27.2 UIScene remains separate.

## phase-3-2fad85a-21

**FAIL.** At `2fad85a17e724971139e289f57fd624aea218865`, Open eight again produced `ReadMissing`. The disposable app’s container held seven matching imported files after eight Opens. The staged source still matched the fixture. Verification stopped at this first failure on 2026-12-24 at 05:33:31 UTC.

### Image reproduction and evidence

On iPhone 17 Large light, pass the Goose pilot, then install the same unseeded app fresh. Stage the sole verified `large.png`. Start a new synthetic loopback invocation with `scripts/performance-fixtures.py serve --load-timings`. Run `TEST_RUNNER_GOOSE_PERF_PICKER=image python3 -B scripts/run-simulator-measurement.py` for `WorkloadTests/testAttachments` with the tested revision, Simulator, stock app, new capture and reset directory.

- Files dismissed on all eight Opens. The first seven named thumbnails were present at first query and removed. On eight the recording showed the reading indicator followed by “Not attached: large.png could not be read”. The driver timed out waiting for the named thumbnail (exit 65). Zero image intervals extracted. One independent reset receipt matched the controller invocation, one load and zero prompts.
- Read-only metadata sampling approximately every 250 ms covered the test app’s data container. The count grew from zero to seven, one per successful Open. Open seven occurred at 103.25 s. A seventh full-size copy appeared by 103.65 s and changed path with the same inode by 104.18 s. After Open eight at 111.87 s the count and sampled metadata stayed unchanged through the failure. Before uninstall, all seven copies were 3,149,108 bytes and matched SHA-256 `47ef7137d4a02fa10c52fbeb77c2a30416c9c1e5de427856d1391f8b6dc04297`. The separate staged source passed `scripts/performance-images.py --verify image` before and after. Sampling leaves shorter-lived copies and WebKit access at selection time unresolved.
- Temporary LLDB stdout redirection detached at about 15.3 s, before the first Open at 50.93 s. Startup before attachment was unavailable. The fixed warning reported `ReadMissing`. This implementation can return the original reader error after a failed direct URL and delayed read, so the warning alone cannot identify the last read’s error. At Opens seven and eight, filtered Simulator logs each showed four attribute-lookup errors (POSIX 22) and one Quick Look thumbnail association error (102). No explicit memory pressure or storage exhaustion message surfaced in that window. Investigate how the picker hands off the eighth imported copy and distinguish the final read result before another freeze attempt.

### Environment and coverage

- Clean detached ancestor, Apple silicon, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0, dx 0.7.10 and Python 3.13.3. Battery, lid open and temporary idle-sleep assertion. Fresh headless English iPhone 17 and SE (third generation), iOS 26.5. Confirmed software keyboard, Done and the 24-byte Files fixture during setup.
- Used `xcodebuild build-for-testing` and `test-without-building -enumerate-tests` for both schemes (9 functional and 6 performance methods), `cargo build --locked` for both mocks and the ios_sessions example, and one `dx build --ios`. Rechecked executable SHA-256 `f22b7921df1482e2c236753c93e2b7ba934aae8128418c391d707d6ea232029c`, fixture `3fcfb6e9904681ade331b12473400061a36e3dc51359f2cc4408b00e3499bea5`, mock, observer and both original result bundle digests. Manual XCTest inspection used a disposable copy.
- `python3 -B scripts/simulator-baseline.py functional` passed the Goose pilot. Both ios_sessions observations passed with 12 lists, 3 loads, 1 prompt and 1 deletion. The stop condition skipped 36 functional cases, 14 ordinary timings, two delay controls and full summary verification. Large-text and Code visuals, replay videos and control shifts remain unverified for this candidate. Both original attempts and their evidence are retained locally. Baseline freeze remains blocked.

## phase-3-ac67347-22

**Offline review complete.** Reviewed evidence at `ac6734700ec7fa43b738240d109144c414e67a5e` on 2026-12-24 at 05:38:26 UTC. Open eight succeeded in all three stock runs with the **longest** first-to-eighth intervals (63.20–63.74 s). All four failures occurred at 60.04–61.30 s. This argues against a simple 60-second expiry measured from the first Open. Elapsed time separates these seven observations retrospectively, but the small sample, different builds, debugger exposure and similar gesture cadence prevent a causal conclusion.

### Stock image captures

Seconds from each test’s own XCTest start, rounded to hundredths. Attach and Open are starts of tap activities. The last column is Open 8 minus Open 1 within that run. A dash means the failure stopped the method before Open 9.

| Source trial | Native outcome | First Attach | Open 1 | Open 7 | Open 8 | Open 9 | 8 minus 1 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 05 initial, `11ade4c` | Pass | 46.58 | 52.83 | 107.16 | 116.33 | 125.49 | 63.50 |
| 05 restored, `11ade4c` | Fail at 8 | 30.63 | 36.46 | 88.88 | 97.76 | — | 61.30 |
| 06 initial, `29317a2` | Pass | 46.44 | 52.64 | 106.79 | 115.84 | 124.73 | 63.20 |
| 06 restored, `29317a2` | Pass | 44.50 | 50.69 | 105.32 | 114.43 | 123.54 | 63.74 |
| 19, `3803aab` | Fail at 8 | 30.38 | 36.37 | 88.31 | 97.04 | — | 60.67 |
| 20, `b648703` | Fail at 8 | 44.71 | 50.72 | 102.08 | 110.76 | — | 60.04 |
| 21, `2fad85a` | Fail at 8 | 44.88 | 50.93 | 103.25 | 111.87 | — | 60.94 |

Selecting an item precedes tapping Open to confirm. XCTest then synthesizes the button event, checks picker dismissal and queries for the thumbnail. In 21 the eighth Open activity started at 111.87 s, event synthesis began at 111.97 s and the first image query began at 112.85 s. Those checks bound the driver sequence. The retained video showed the reading indicator and rejection after returning to the composer. Its onset and the exact dismissal frame have no common measured timestamp in this table. First-query hits do not establish render onset.

### Evidence at the handoff

- In the retained Files coordination logs, successful selections seven and eight in all three passing runs had write options 8 then 2 for the picked file. In failed runs 05 restored, 20 and 21, selection seven showed the same sequence, while eight showed **8, 1, 2**. The installed Foundation header defines these as replacing, deleting and moving, respectively. In 20 and 21 the extra deletion request concerned the same inbox URL as the move request. ImageIO then reported that the inbox file did not exist. Coordination records show requested operations. They do not identify who completed a deletion or why. Comparable per-URL coordination evidence was unavailable for 19.
- In 21, a seventh full-size copy appeared about 0.40 s after Open seven. Its inode subsequently appeared at a different path. After Open eight the approximately 250 ms samples showed seven matching copies throughout. All seven matched the staged file’s digest. A copy could have appeared and disappeared between samples. Other runs lack comparable app-container polling.
- **Follow-up.** investigate the extra deletion request and ownership of the imported copy during handoff. It distinguishes the observed successful and failed eighth Opens wherever comparable logs exist. The evidence cannot establish whether cadence contributes to that sequence.

### Provenance and limits

Verified the review revision’s ancestry and all seven stock records against the original source revisions, image case, native outcomes, fixture bytes and recorded result-bundle hashes on pristine disposable copies. All three passing captures also matched the saved capture checksums. Used `xcrun xcresulttool get test-results activities` on separate inspection copies and compared the ordered Open activities with the retained XCTest console clock. The first inspection-copy digest check failed after xcresulttool had opened it. Fresh pristine copies matched all seven recorded digests. The comparison excluded intentional controls. No new native result or baseline checksum was produced. Review host used macOS 26.6.1, Xcode 27.2 (27B52) and Python 3.13.3.

## phase-3-a0bcbd4-23

**Reproduced and attributed the deletion.** On the disposable iOS 26.5 Simulator, UIKit’s document-picker cleanup ran inside the app process and requested deletion at a reused inbox URL between import and WebKit’s move. In the timed control the new copy appeared, disappeared, and the subsequent move found the URL missing. The failure moved from selection eight to selection five. Tested clean detached `a0bcbd4dd437bc71b1506a9ae817d1041492fb80`. Completed 2026-12-24 20:45:37 UTC. The baseline remains blocked.

### Original journey and two controls

Times below are seconds from the first Open tap **within each run**. Replace, delete and move are the starts of coordinated writes to the same inbox URL.

| Fresh install and driver | Observed result | Failing Open | Replace | Delete | Move |
| --- | --- | ---: | ---: | ---: | ---: |
| Stock, same PNG each time | Seven thumbnails removed. Both first and last read reported `ReadMissing` on eight. | 8 at 60.65 | 60.902 | 60.907 | 61.553 |
| Identical bytes, distinct basename on eight only | Eight passed with `distinct.png`. Nine passed on return to `large.png` (its eighth use). Ten failed on `large.png` (its ninth use). | 10 at 80.57 | 80.831 | 80.836 | 81.491 |
| Same PNG, 26 s pause before starting selection five | Four thumbnails removed. Five failed. A debugger recorded the caller of the public coordination API. | 5 at 61.14 | 61.396 | 61.435 | 62.185 |

All three XCTest cases ended with the expected image absent at the original timeout (exit 65). Each independent controller observed one load and zero prompts. Each stock or control picker source matched the same 3,149,108 bytes before and after, SHA-256 `47ef7137d4a02fa10c52fbeb77c2a30416c9c1e5de427856d1391f8b6dc04297`. Final matching imported copies numbered seven, nine and four. The named control retained eight original-name copies and one distinct-name copy in nine separate panel directories.

### File lifecycle and attribution

- **Successful return.** The source in Files, temporary inbox entry and panel copy shared the synthetic basename. Their parent directories differed. Successive same-name picks reused the exact inbox URL. Each successful move transferred that entry into a different WebKit upload-panel directory, preserving the inode. No destination directory collided with an earlier panel directory. For stock selections 1–7 the panel copy first appeared at +1.03, +9.69, +18.22, +27.00, +35.56, +44.26 and +52.95 s. For seven, replacement began at +52.270 and the move at +52.926 s.
- **Failure.** On stock eight, deletion followed replacement by about 5 ms. The move started about 0.65 s later. ImageIO reported the inbox file missing, and the logged extension referenced the inbox URL. On successful seven it referenced the new panel directory. The staged Files source and previous panel copies survived. In the timed control, directory samples about 50 ms apart saw the fifth inbox entry appear and disappear before the move. The four earlier panel copies remained.
- **Who requested deletion.** In each new run, the client-side Foundation claim originated in the app process. The daemon independently identified that process as its client and granted the claim. In the timed control a single auto-continuing breakpoint on the public `NSFileCoordinator` writing method, filtered to deletion, captured a UIKitCore `NSURL(UIDocumentPicker) ui_scheduleForCleanup` callback on a dispatch source calling Foundation. This identifies the in-process framework initiating deletion. The daemon arbitrated it. Stock had 17 unique write claims and purpose IDs, naming had 21, and the timed control had 11. Within each failing cycle, replace, delete and move had separate claims and purposes for one exact URL. The inspected events exposed no stable presenter identifier linking the delete to the pick that originally scheduled cleanup.
- **Retained evidence.** Rechecked copies from 21 and the comparative logs retained for 22. In 21 the seven inode-preserving moves were sampled at +1.16, +9.84, +18.50, +27.23, +35.87, +44.81 and +53.25 s. Its captured coordination window covered seven and eight. The eighth deletion began at +61.198 s. Other retained failing windows showed +60.299 s (20) and +61.551 s (05 restored), also about 5 ms after replacement. The passing 06 stock trace showed ten replace/move pairs reusing one inbox URL, with different panel directories. Earlier claim IDs outside 21’s recorded log window are unavailable.

### Interpretation and limits

The observed race is between cleanup at the shared inbox name and transfer of the current selection. The controls rule out a fixed eighth presentation or eighth use of a basename as a necessary trigger. The longer pause brought the same failure forward, and the naming run continued well past 60 s before failing. Because naming also changed picker cadence, its eighth success alone cannot establish a protective effect. The exact rule UIKit uses to schedule cleanup, and which prior selection registered the callback, remain unknown. For implementation review, evaluate ownership of the selected bytes during native handoff. Re-reading the same missing file after deletion failed on stock.

Apple silicon, macOS 26.6.1, Xcode 27.2 (27B52), Python 3.13.3, headless English iPhone 17, Large light, AC and temporary idle-sleep prevention. Built unseeded debug with `dx build --ios` and both mocks with `cargo build --locked`. Used isolated loopback controllers, fresh installs and one focused `WorkloadTests/testAttachments` per condition. Stock used `scripts/run-simulator-measurement.py`. Controls used the same selector via `xcodebuild test` in disposable driver copies. Only the experimental selection or wait changed. The stock stdout debugger detached before the first Open. Named-run stdout redirection timed out during setup, leaving its failure-stage warning unavailable. The timed control used an attached client stack observer, which can affect timing. Reviewed copies with `xcresulttool`, per-Simulator `log show`, app-container metadata and digest checks. Retained original evidence locally. Full regression, physical-device behavior and freeze verification remain open.

## phase-3-89b9fff-24

**Pass for the single-photo Simulator reference.** Tested `89b9fff4ed351269f0476c2d61e453bb1cedbfe3`. Verification completed 2026-12-24 at 22:23 UTC. The original runner and the baseline verifier both exited zero. Verified summary SHA-256 `b887539cf699e0c3ef466f142d9865e53ac8e636feedb1de365a654e7c4747ac`.

### Build and checks

- Apple silicon Mac on AC, macOS 26.6.1, Xcode 27.2 (27B52), Python 3.13.3, Rust 1.98.0 and Dioxus CLI 0.7.10. Used two dedicated English headless iOS 26.5 Simulators, iPhone 17 and iPhone SE (3rd generation).
- From the clean detached revision, cleared developer seed overrides and ran `dx build --ios` for the debug app. Built both loopback mocks and the sessions observer with `cargo build --locked`. Used `xcodebuild build-for-testing` and `test-without-building -enumerate-tests` for GooseUITests and GoosePerformance. Enumerated nine functional methods and six performance methods. Used the approved setup helper for the software keyboard.
- Installed executable SHA-256 `68a0015d7da6b24a41b7850596ea26ab6320a1a16c11b05310fea65caea74c8e`. Fixture `tests/fixtures/performance/v1.json` SHA-256 `c306c226d17b7caee9f1ba8a4032716744c209d49571c84e02cc843ed0d483c1`.
- Ran the documented single-method functional and timing commands with fresh installs and fresh loopback mocks. Ran `python3 -B scripts/simulator-baseline.py verify` over all 54 original capture folders and saved stdout and stderr separately. Stderr was empty. Independently checked the JSON counts, source and executable identity, every result-bundle digest and every exit code. Retained the app, original results, observers, both replay videos and the summary privately on the Mac.

### First outcomes

| Check | Result |
| --- | --- |
| Goose pilot | Passed first with both observers. Recorded 12 lists, three loads, one prompt and one deletion. |
| Single-photo gate | Passed immediately after the pilot on a fresh install with the sole 4,096 × 3,072 PNG. Its 3,149,108 bytes matched before and after selection. One native Files Open produced one named thumbnail and exactly one attachment. The first thumbnail query missed, then it appeared at 165.19 ms. Observer recorded one load and zero prompts. |
| Remaining functional matrix | Restored the 24-byte Files input. All four standalone cases and all 32 combinations of four methods across two screen sizes, two text sizes and two appearances passed. First outcomes retained, including independent mock traffic, attached bytes and cancellation checks where applicable. |
| Performance and controls | 15 ordinary measurements with 78 intervals and two separate controls with 12 intervals. All passed. All 18 reset receipts, including the launch warm-up, were distinct and matched controller evidence. Replay traces showed two distinct loads and zero prompts per trial. Retained reopen added zero loads. |
| Failures, blocks and skips | None in the assigned 54 trials. No trial was replaced or rerun. |

### Observed intervals

Times below are milliseconds unless marked otherwise. Values describe single Simulator trials.

| Scenario | Observations |
| --- | --- |
| Process relaunch | Settings 3,016, connect 1,434, resume 1,157. Excludes the first-install warm-up. |
| Replay | Seeded load and reopen readiness 373 and 379. For histories of 50, 200 and 600, load readiness was 421, 544 and 935. Reopen readiness was 423, 547 and 898. |
| Load-delay control | Relative to seeded, question, completed tool and answer moved −8.72 each. Ready moved +371.15. All four reopen endpoints moved −10.13. In both recordings the question, completed tool and answer appeared together on the first visible chat frame. The send arrow was initially dim and darkened, with the longer transition on the delayed load. On retained reopen the content and dark arrow were already visible together. The recordings cannot resolve finer ordering within a frame. |
| Streaming | Seeded echo 634, first answer 691, completion 1,444, Stop recovery 2,940. Even, burst and slow completion took 2,195, 2,202 and 17,067. The answer-delay control shifted echo −6.25, first answer +454.77, completion +524.78 and Stop recovery −13.89. |
| Recovery | For resume, close and silent loss, ready took 126, 2,124 and 145. Probe took 2,808, 2,815 and 2,852. First observed retry after close was 4.25 ms and after silent loss was 88.21 seconds. Observer recovery requests matched in all three. |
| Picker and Code | The six verified tray inputs returned in order at 56.24, 21.62, 21.50, 68.23, 25.27 and 25.88. Code cold content and ready tied at 382, cached was 394, echo 617, first answer 787, complete 2,111, fresh and ready 2,226, and diff 2,986. |

### Visual evidence and follow-up

Reviewed installed captures from both screen sizes. All 88 recorded geometry checks (11 per configuration) placed the draft field and action button above both Done and the keyboard. At accessibility XXXL the retained light-appearance images show the draft, send or stop control, and file attachment. The filename and some secondary toolbar labels clip in the compact composer, particularly on SE. To inspect, open the Code chat on SE at accessibility XXXL, attach the 24-byte file and focus the multiline draft. Review that layout before drawing a conclusion about label readability.

This request measured one successful photo import. The previously reproduced repeated-import issue remains open. Track it separately and retain the earlier evidence. These measurements establish a Simulator reference for the assigned scenarios. Physical-device performance and frame-level ordering within tied observations remain unmeasured.

## phase-4-db90c49-25

**Pass.** Tested `db90c49871e3e7574dd48f1ade8bb928d5ab5d63` in a clean detached worktree. Completed 2026-12-24 at 23:18 UTC. The iOS SDK check passed. Both installed smoke methods passed on their first execution, with zero failures and zero skips.

| Check | Original outcome |
| --- | --- |
| iOS SDK | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` exited zero against the iPhoneOS 27.2 SDK. |
| Goose with Code unreachable | `IndependentBackendTests/testGooseWithUnreachableCode` passed in 61.812 s. Only the Goose mock listened. Its event log recorded one list, one load and one prompt. XCTest opened the seeded conversation, sent the prompt, observed the answer suffix and end of turn, and counted one transcript copy of the prompt. |
| Code without Goose | `IndependentBackendTests/testCodeWithoutGoose` passed in 42.220 s after a fresh install of the same executable. Only the Code mock listened. XCTest verified the Diff and Pull requests actions, retained the two-line text-only draft across Done and refocus, tapped Send with the keyboard visible and counted one sent caption and one completed reply. |

**Environment and procedure.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0 and Dioxus CLI 0.7.10. Used a dedicated headless English iPhone 17 Simulator on iOS 26.5 (23F77), Large text, light appearance and the software keyboard. Built both synthetic loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins` and the unseeded debug app with `dx build --ios`. Verified installed executable SHA-256 `6f995c742fafc929dc3623973c8d1b2294c8c4963459998945bb841e1f2b80f1` on each install. Ran `xcodebuild test` with the GooseUITests scheme, parallel testing disabled and one exact method per invocation. Checked each original outcome with `xcresulttool get test-results` on a copy. Each bundle contained exactly its assigned method.

**Keyboard evidence.** Both recorded Code snapshots had identical native frames in points, expressed as (x, y, width, height). The app and outer web view were (0, 0, 402, 874), the keyboard (0, 583, 402, 233), Done (341, 486, 40, 38), the input (27, 378, 348, 31) and Send (335, 414, 40, 40). Send ended 32 points above Done.

**Setup failures and reproduction.** Before either smoke method ran, the private keyboard helper project failed to build twice. Copying only its iOS test directory omitted the referenced v1 fixture. After copying that fixture, compiling the older helper against the current throwing Phone initializer exposed a missing `try`. The setup-only copy then used the app’s bundle identifier directly. The helper verified keyboard appearance and dismissal with Done. The original setup failures and smoke evidence remain local. The first post-run result read also encountered a sandbox denial writing Xcode’s report cache. Opening copies with local cache access verified both results without another test execution.

**Scope and follow-up.** No assigned check remains blocked or skipped. This boundary covered SDK compilation and the two installed Simulator paths. Continue the refactor using the existing Phase 3 reference for broader coverage.

## phase-5-68847b5-26

**Pass.** Tested `68847b54b1e38087af563b13ff30aecbefe5c536` in a clean detached worktree. Completed 2026-12-24 at 23:46 UTC. Exactly two assigned XCTest methods executed. Both passed on their first execution, with zero failures and zero skips.

| Installed check | First outcome |
| --- | --- |
| `IndependentBackendTests/testGooseWithUnreachableCode` | Passed in 61.727 s with only the Goose mock listening. The seeded conversation loaded, one prompt was sent, the expected answer suffix appeared, the turn ended and the transcript contained one copy of the prompt. The mock independently recorded one session load and one prompt. |
| `IndependentBackendTests/testCodeWithoutGoose` | Passed in 42.453 s after reinstalling the same executable, with only the Code mock listening. The two-line text-only draft survived Done and refocus. Send remained reachable with the software keyboard visible. XCTest counted one sent caption and one completed reply. |

**Environment and commands.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0 and Dioxus CLI 0.7.10. Built both synthetic loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins` and the unseeded debug Simulator app once with `dx build --ios`. Both installed copies matched executable SHA-256 `a7a2227e10f5242b0d65ac20ce16b5f3ed244847158d7dbac399ac942296da8c`. Used a disposable headless English iPhone 17 on iOS 26.5, Large text and light appearance. The separate setup helper verified the software keyboard and Done before the first clean install.

Ran `xcodebuild test` on the GooseUITests scheme with parallel testing disabled, one exact method per invocation and fresh mock processes. On copies of both result bundles, `xcresulttool get test-results` confirmed one matching test and zero failures or skips per bundle. Both Code geometry attachments recorded a 402 × 874 pt app and web view. Send ended at y=454 pt, Done began at y=486 pt and the keyboard began at y=583 pt. The input field ended at y=409 pt.

**Gaps and follow-up.** No setup gap, blocked step or retry occurred. The verdict covers the two installed Phase 5 paths. The wider release matrix remains scheduled for the release candidate. Raw evidence stays on the Mac.

## phase-6-4601157-27

**Pass.** Tested `4601157b26fa23b86f476111f5bc352888228118` in a clean detached worktree. Completed 2026-12-25 at 03:16 UTC. The locked iOS SDK check passed. Exactly two assigned tests ran, both on their first attempt, with zero failures and zero skips.

| Check | Observed result |
| --- | --- |
| iOS SDK compilation | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` exited zero with the iPhoneOS 27.2 SDK. |
| `IndependentBackendTests/testGooseWithUnreachableCode` | Passed in 62.086 s. With only the Goose mock listening, the seeded chat loaded, the app sent one prompt, the expected reply appeared and the turn completed. XCTest counted one copy of the prompt in the transcript. The mock independently recorded one session load and one prompt. |
| `IndependentBackendTests/testCodeWithoutGoose` | Passed in 42.673 s. After a fresh install with only the Code mock listening, the two-line draft survived Done and refocus. The tester tapped Send with the keyboard visible and verified one sent caption and one completed reply. Both native geometry attachments placed the bottom of Send at y=454 pt, above Done at y=486 pt and the keyboard at y=583 pt. |

**Environment and executable.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0 and Dioxus CLI 0.7.10. Used one disposable headless English iPhone 17 Simulator on iOS 26.5, Large text and light appearance. The setup helper verified software keyboard appearance and dismissal before the measured installs. Built fresh loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`. Cleared developer seed overrides and built the debug Simulator app once with `dx build --ios`. The executable SHA-256 measured on each installed copy was `d4ce43933520cffe247c861e981cf41c04ec4a9941a2c6dc1756700f118d464c`.

Ran `xcodebuild test` separately for each exact method on the GooseUITests scheme with parallel testing disabled. Verified each original outcome using `xcresulttool get test-results` on a copy. Each bundle contained one passing assigned method. The original bundles, logs and install digests remain on the Mac.

**Gaps and follow-up.** No setup failure, blocked step, skip or retry occurred. The smoke verifies independent Goose and Code operation on fresh installs. Recovery after a connection drops remains covered by the broader release-candidate matrix.

## phase-7-0631a63-28

**Pass.** Tested `0631a637cc3c4f2c21117f53e648019aa3efa343` in a clean detached worktree. Completed 2026-12-25 at 05:27 UTC. The locked iOS SDK check passed. Both assigned XCTest methods passed on their first execution. Total: two executed, zero failures and zero skips.

| Check | First outcome |
| --- | --- |
| iOS SDK | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` exited zero with the iPhoneOS 27.2 SDK. |
| `IndependentBackendTests/testGooseWithUnreachableCode` | Passed in 60.803 s with only the Goose mock listening. The app loaded the seeded conversation, sent one prompt, displayed the expected reply suffix and completed the turn. XCTest counted one transcript copy of the prompt. The mock recorded one session load and one prompt. |
| `IndependentBackendTests/testCodeWithoutGoose` | Passed in 42.295 s with only the Code mock listening after a fresh install of the same executable. The two-line draft survived keyboard dismissal and refocus. Send was reachable and enabled with the software keyboard visible. After sending, XCTest counted one sent caption and one completed reply. |

**Build and environment.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0 and Dioxus CLI 0.7.10. Used a disposable headless English iPhone 17 on iOS 26.5, Large text and light appearance. Built the loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`. Cleared development seed overrides and built the debug app once with `dx build --ios`. The Goose install and the subsequent Code install independently matched the built executable’s SHA-256, `6fdb80041b1742d1b0987bec4ee62bdd2632262299f05807168d2ab7f54d0b4c`.

**Evidence.** The setup helper confirmed software keyboard appearance and dismissal before the measured installs. Ran `xcodebuild test` with the GooseUITests scheme, parallel testing disabled and one exact method per invocation. On copies of the original bundles, `xcresulttool get test-results` confirmed one assigned pass in each. Both Code bounds attachments placed the bottom of Send at y=454 pt, above Done at y=486 pt and the keyboard at y=583 pt. Original logs and bundles remain on the Mac.

**Gaps and follow-up.** No setup failure, blocker or retry occurred. These checks cover the independent chat paths. Use the release-candidate matrix for broader screen and protocol coverage.

## phase-8-7bc8d80-29

**Fail.** Tested `7bc8d806ef709c936b4d5ec8c1964e341b7e1daf` in a clean detached worktree. Verification finished on 2026-12-28 at 02:22 UTC. The locked iOS SDK check passed. Both assigned XCTest methods failed on their first and only execution while opening a chat. Two executed, zero passed, two failed, zero skipped.

| Check | First outcome |
| --- | --- |
| iOS SDK | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with iPhoneOS SDK 27.2. |
| `IndependentBackendTests/testGooseWithUnreachableCode` | Failed at 105.005 s. With only Goose listening, XCTest found the “Seeded example chat” title but timed out waiting for its static text to become hittable. The mock recorded one session list, zero session loads and zero prompts. The reply check was never reached. |
| `IndependentBackendTests/testCodeWithoutGoose` | Failed at 72.340 s. With only Code listening, XCTest found “Give the sidebar a search box” but timed out on the same hittability assertion. Draft retention, keyboard-visible Send and reply completion were never reached. No Code keyboard or Send bounds were captured. |

**Environment and reproduction.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0, Dioxus CLI 0.7.10. Use a disposable English iPhone 17 Simulator running iOS 26.5 with Large text, light appearance and software keyboard. The headless setup confirmed keyboard appearance and dismissal. Build the synthetic loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`. Clear development seed overrides and build the debug app once with `dx build --ios`. Both clean installs independently matched the built executable’s SHA-256, `4cb3d77ef88cced1c6f7d2d211b86e80f83a5718d9d039fdab4e4d0cd288e895`.

Follow the [installed test command](device.md#installed-test-command) once per method in table order. Start only the corresponding mock, stop it after the method and reinstall the same app before Code. Each invocation used `xcodebuild test`, the GooseUITests scheme, parallel testing disabled and the exact method filter. Both failures occurred at `tests/ios/Driver/Phone.swift:37` in `reachable`, before tapping the row. Inspection of the two saved result bundles with `xcresulttool get test-results` confirmed one failed method in each. No setup blocker or retry occurred.

**Follow-up.** Both lists now use `ListRow`, which renders a button labelled with the chat title and a separate static title. Inspect the button’s accessibility frame and hit target on iOS alongside the static text selected by the driver. The failed runs establish that the static text was unreachable. Opening the chat through the labelled button and subsequent composer behavior remain unverified. Request another two-method smoke after resolving row targeting.

## phase-8-c22fff1-30

**Pass.** Tested `c22fff1baf3d91e8faf270bf3a9a07adb998c0fc` in a clean detached worktree. Verification finished on 2026-12-28 at 02:50 UTC. The locked iOS SDK check passed. Both original XCTest methods tapped the visible static chat title and passed on their first execution. Two executed, two passed, zero failures and zero skips.

| Check | First outcome |
| --- | --- |
| iOS SDK | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with iPhoneOS SDK 27.2. |
| `IndependentBackendTests/testGooseWithUnreachableCode` | Passed in 61.564 s with only the Goose mock listening. Tapping “Seeded example chat” opened the conversation. The mock recorded one session load and one prompt. The driver confirmed the reply suffix, completed turn and one transcript copy of the prompt. |
| `IndependentBackendTests/testCodeWithoutGoose` | Passed in 42.058 s with only the Code mock listening. Tapping “Give the sidebar a search box” opened the chat. The two-line draft survived keyboard dismissal and refocus. Send was enabled and reachable with the software keyboard visible. The driver counted one sent caption and one completed reply. |

**Code composer bounds.** Both native attachments recorded identical frames in points before dismissal and after refocus. In `(x, y, width, height)` order, Send was `(335, 414, 40, 40)`, Done was `(341, 486, 40, 38)` and the keyboard was `(0, 583, 402, 233)`. Send’s bottom edge was 32 pt above Done.

**Environment and commands.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0 and Dioxus CLI 0.7.10. Used a disposable headless English iPhone 17 on iOS 26.5, Large text, light appearance and software keyboard. Built fresh loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`. Cleared development seed overrides and built one debug app with `dx build --ios`. The built executable and both fresh installs independently matched SHA-256 `3ff4f8debca1665c07cefa44cc9d568dedde490fcd7e3a5cc7d1dc10541a1b95`. The keyboard setup helper confirmed appearance and dismissal before the measured installs. Ran the [installed test command](device.md#installed-test-command) with one exact method per invocation and parallel testing disabled. Verified each method and count with `xcresulttool get test-results` on a copy of its original result bundle.

**Gaps and follow-up.** Neither title-tap failure from [request 29](#phase-8-7bc8d80-29) recurred. No setup blockers or retries occurred. This completes the requested Phase 8 check. The wider native keyboard matrix remains scheduled for release.

## phase-9-a154aaa-31

**Pass.** Tested `a154aaa1298e35273eaf8ad0be0601a2ae3490f0` in a clean detached worktree. Verification finished on 2026-12-29 at 20:56 UTC. The locked iOS SDK compile check passed. Both assigned Simulator methods passed on their first run. Two executed, zero failures, zero skips.

| Check | First outcome |
| --- | --- |
| iOS SDK | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with iPhoneOS SDK 27.2. |
| `IndependentBackendTests/testGooseWithUnreachableCode` | Passed in 61.670 s with only the loopback Goose mock listening. Tapping the visible “Seeded example chat” title opened the conversation. The mock recorded one session load and one prompt. XCTest confirmed the expected reply suffix, completed turn and one transcript copy of the prompt. |
| `IndependentBackendTests/testCodeWithoutGoose` | Passed in 42.161 s with only the loopback Code mock listening. After reinstalling the same executable, tapping “Give the sidebar a search box” opened the chat. The two-line draft survived keyboard dismissal and refocus. Send was enabled and reachable with the keyboard visible. The driver counted one sent caption and one completed reply. |

**Build and environment.** Apple silicon Mac, macOS 26.6.1, Xcode 27.2 (27B52), Rust 1.98.0 and Dioxus CLI 0.7.10. Used a disposable headless English iPhone 17 on iOS 26.5, Large text, light appearance and the software keyboard. Built the synthetic servers with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`. Cleared development seed overrides and built one debug app with `dx build --ios`. Independently hashed each installed executable. The Goose and Code installs both matched the built executable’s SHA-256, `ed0c1512ce8e0e8e7f7f7b609ff98ccf2104f12735db4a485aeb2cde876928a7`.

**Evidence and scope.** The headless keyboard setup passed before the measured installs. Ran the [installed test command](device.md#installed-test-command) once per exact method with parallel testing disabled. On local copies of the original result bundles, `xcresulttool get test-results` confirmed one pass per method. Both Code bounds attachments placed the bottom of Send at y=454 pt, above Done at y=486 pt and the keyboard at y=583 pt. No retries, setup gaps or blockers occurred. The full gallery and measurement runs remain due at release.

## phase-10-a154aaa-32

**Fail on iOS 27.2.** Tested `a154aaa1298e35273eaf8ad0be0601a2ae3490f0` and completed the observation on 2026-12-29 at 22:03 UTC. Installation passed. The first and only disconnected launch exited during UIKit scene initialization, reproducing the [earlier launch failure](platforms.md#mac-verification-2026-12-13). Settings and the seven-destination drawer could not be checked. The original crash report and Simulator log are retained on the Mac.

**Artifact and environment.** Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), iPhoneSimulator SDK 27.2 (24B8118), disposable headless iPhone 17 with iOS 27.2 (24B8117). The retained unseeded debug executable and its installed copy both matched the [signed request 31](#phase-9-a154aaa-31) SHA-256, `ed0c1512ce8e0e8e7f7f7b609ff98ccf2104f12735db4a485aeb2cde876928a7`. Inspection of the packaged Info.plist found neither `UIApplicationSceneManifest` nor a `UISceneDelegateClassName` declaration.

**Reproduction and first failure.** From the exact detached revision, verify the retained artifact digest, boot the dedicated runtime with `xcrun simctl`, install the app, then launch `com.goosemobile.app` once with `simctl launch --console-pty`. Leave both backends disconnected. The app-specific unified log reported that this SDK requires the UIScene life cycle. The matching crash report recorded `EXC_BREAKPOINT (SIGTRAP)`. The first frame was UIKitCore’s `___UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption_block_invoke`. The stack included `-[UIApplication workspace:didCreateScene:withTransitionContext:completion:]` and `-[UIApplicationSceneClientAgent scene:didInitializeWithEvent:completion:]`. The Simulator launch command returned zero, but the app process terminated. There was no retry. The completed iOS 26.5 chat checks were skipped as requested.

**Release-run prerequisites and follow-up.**

- Have the implementation worker publish the intended candidate and identify its exact branch and full SHA in the handoff. The routine monitor fetches only `refactor/mobile`. If a candidate is on a separate branch, identify that exact ref for a scoped fetch. Local Git needs read access to the remote and write access to linked-worktree metadata and the isolated checkout. Verify the candidate tip before detaching at the requested SHA.
- A complete gallery requires a runtime that reaches the UI, Xcode and CoreSimulator access, the gallery interaction driver, isolated Goose and Code mocks on loopback, and writable local space for the original app logs. Capture the full phone state set, including transient states. Pass all candidate logs together to `scripts/capture-gallery.py` in a disposable copy and compare emitted keys against the reference with `scripts/check-phone-gallery.js`. Preserve the full native matrix, pinned browser checks and measurements for the release assignment.
- Standing approval covers transfer of reviewed mock-only fixtures. Verify provenance and SHA-256 digests and inspect both generated files. The Mac needs an accessible login SSH signing agent and GitHub push access to a separate review branch based on the tested revision. Publish only `docs/gallery-states.json` and `docs/style-gallery.html` there, verify the signature, parent and files remotely, and reference that commit in the signed results report. Raw evidence stays local.
- Have the implementation worker address UIScene adoption and publish a corrected candidate for a one-launch 27.2 check before relying on that runtime for release trials. The [26.5 result](#phase-9-a154aaa-31) remains separate.

## phase-10-b675fb7-33

**Pass for disconnected cold launch and return from Home on iOS 27.2.** Verified `b675fb7c168cbeca1bda9580b81d2647f1332df2` at the published tip of `refactor/release-mobile-32`. Verification finished on 2026-12-29 at 22:30 UTC. Both builds opened Settings on their first cold launch and returned to the selected Recipes screen in the same process. Forced scene discard remains untested.

| Build | Installed and built executable SHA-256 | First outcome |
| --- | --- | --- |
| Debug | `41b234127611ed97b3bef7bdec630e40e7917ae73f054e937b4f276e652ffc0f` | Cold launch, empty server fields, all seven drawer buttons and selection of Recipes passed. The first probe stopped at its post-Home state assertion. A continuation confirmed the original process was in the background, restored it and passed the remaining checks. |
| Optimized | `6cffdd7aa8d3e8a1670ac10cccd4259eaebe1a10ea1e5b7c33eef1bf7a4a2f2f` | A fresh installation passed the entire probe on its first run, including the transition to the background, return to Recipes and navigation back to Settings. |

**Build and package.** Used Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Rust and Cargo 1.98.0, and Dioxus CLI 0.7.10. From a clean detached checkout, `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with iPhoneOS SDK 27.2. Built with `dx build --ios --target aarch64-apple-ios-sim` and then `dx build --ios --release --target aarch64-apple-ios-sim --codesign=false`, with all six development seeds unset. The release build used the repository’s size-optimized profile with LTO. Both builds left the checkout clean and the lockfile at its original Git blob `d2cc9fd9acdc33703ae5c643daa0ee396a7c33ea`. The iOS check compiled Tao 0.37.3. The Android dependency remains pinned to Tao 0.34.8 at `10b26c8712033af65c0721461590a57ec9549bbc`.

`plutil` showed that both packaged apps declared `UIApplicationSceneManifest` with `UIApplicationSupportsMultipleScenes` set to false. Tao 0.37.3 registers its scene delegate in the runtime configuration callback. For both executables, `xcrun vtool -show-build` reported the iOS Simulator platform, SDK 27.2 (SDK build 24B8118) and minimum OS 14.0. The optimized executable carried an ad hoc signature with no team identifier.

**Runtime checks and first failure.** Used `simctl install` and scoped `xcodebuild test` probes on one fresh headless iPhone 17 Simulator running iOS 27.2 (24B8117). Both backends stayed disconnected. On both builds the drawer displayed hittable buttons for Chats, Code, Recipes, Skills, Scheduler, Extensions and Settings. Selecting Recipes showed its offline message. After Home and foreground return, the title and message were visible again and the drawer could navigate to Settings. Host-side process observations matched the installed executable and recorded a single app PID per build.

To reproduce the debug probe failure, select Recipes, press Home, wait for SpringBoard to enter the foreground and immediately sample the app state. The assertion requiring a background state at that instant failed. The app process remained alive. The continuation verified the same PID before activating the app and after exercising the restored controls. There was one debug cold launch. The optimized probe waited for the app’s background transition before activating it.

**Gaps and follow-up.** The installed `simctl` exposes no supported command for discarding only this scene while preserving the process. The Home observations establish ordinary background and foreground behavior. The debug bundle is retained locally for the iOS 26.5 release run. Chat, gallery and timing checks were outside this request.

## phase-10-c004dd9-34

**Pass.** Verified `c004dd971046a658debbf78ccb103a6f17ba76fb` at the published tip of `refactor/release-ios-34`. Completed 2026-12-29 at 22:52 UTC. Both builds passed the disconnected launch and Home checks on iOS 27.2. On iOS 26.5 the same debug executable produced all 52 gallery states. The [signed fixture commit](https://github.com/PhillipChaffee/goose-phone-app/commit/e955b366135e03a909d58b50c29b832492091140) is ready for the pinned browser comparison.

**Build and launch.** Used Apple silicon, macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Rust and Cargo 1.98.0, Dioxus CLI 0.7.10 and iOS SDK 27.2 (24B8118). In a clean detached checkout, `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed with objc2 0.6.5. Built with `dx build --ios --target aarch64-apple-ios-sim --codesign=false` and the same command with `--release`. Both were fresh, unseeded Simulator builds with minimum OS 14.0 and the single-scene manifest. The checkout and lockfile stayed clean.

| Build | SHA-256 of built and installed executable | First outcome on iOS 27.2 (24B8117) |
| --- | --- | --- |
| Debug | `594c593f1323c3e4893347297f552cfba81d223745e7b22ea4602c063f7cf583` | Passed cold launch and foreground return in one process. This digest also matched each 26.5 gallery install. |
| Optimized | `8f3f98bfb1fcce6b3f894b8e343ccca992103130c6c5a4b19ec228bfb6cbd448` | Passed cold launch and foreground return in one process. |

On a dedicated headless iPhone 17, `xcodebuild test` ran the request 33 probe that waits for the app to enter the background. Both cold launches showed Settings with empty server fields and seven hittable drawer destinations. Returning from Home restored Recipes and its offline text. The drawer then navigated back to Settings. Host-side process observations recorded one app PID per build.

**Installed gallery.** Used a second headless iPhone 17 on iOS 26.5 (23F77), English, Large text, light appearance and software keyboard. Built the two loopback mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server`. The setup-only keyboard check passed. Recovered the request 15/16 interaction driver from the verification history and supplied its Goose route to the current test initializer in scratch. Used the full test directory, `simctl install`, `simctl launch --console-pty` and `xcodebuild test` with separate fresh installs for Goose and Code.

- Goose produced 45 complete dumps. Chats retained Load more. One mock prompt showed the pending shell command and four permission choices. Tapping Allow once produced the completed, fenced Bash reply. The runnable Daily standup recipe and its schedule notice were captured.
- Code produced 29 complete dumps. The list exposed separate Deny and Approve buttons beside the row-open target. The first chip-row menu capture, opened immediately after Reject, lacked the stopped reply. Reopening the same chat and its menu captured the completed stylesheet read and stopped reply. The first short visit to the swiped list drawer also missed its dump. Holding the drawer open until the DOM settled captured it on the same install.
- The 503 relay refused the single mock creation attempt before forwarding it, then allowed list refresh. The creation notice and populated session hint appeared together. All three New Code captures retained the form and discard labels and used `new-code-chat` and `new-code-chat-field`. The picker showed Select model. Accessibility snapshots and actual touch interactions covered row titles, permission controls, the picker, the hint and the notice.

**Generated files.** Ran `python3 -B scripts/capture-gallery.py <goose-log> <code-log>` once with both complete candidate logs. All 52 JSON bodies matched the last nonempty source dump for their key. All 52 HTML frames matched those bodies. The saved comparison store and `node scripts/check-phone-gallery.js <previous.json> docs/gallery-states.json` confirmed zero missing keys, zero additions, zero desktop states and both content controls. The offline package-name install initially missed the cached Playwright metadata. The first tarball attempt lacked write access to npm’s cache temp directory. With cache access, the same pinned tarballs supplied Playwright 1.62.1 for the local checker with Node 26.8.2 and Python 3.13.3.

Reviewed both generated files, including changed text, accessibility labels, origins, paths and identifiers. The skill path comes from the checked-in synthetic mock. The changing Goose session identifier matched the local mock events. GitHub verified the signature, exact candidate parent, two-file change and file contents on `refactor/phone-gallery-c004dd9-34` at `e955b366135e03a909d58b50c29b832492091140`.

| Published file | SHA-256 |
| --- | --- |
| `docs/gallery-states.json` | `fa3447a00d48188ff0cf419d576eb48a4cd4b5f6825bd8e8cb1baa837c7d2aa5` |
| `docs/style-gallery.html` | `777a618359811f0d00a09edf87a56a9dda059a4f9e8fe2bbc775575ca8b46488` |

**Remaining work.** Run the pinned browser comparison against the signed fixture commit and use the retained debug executable for the separately assigned release matrix. Forced scene discard, physical devices and hardware VoiceOver were unrun. Both disposable Simulators and the local mocks were retired. Original captures and bundles remain on the Mac.


## phase-10-c004dd9-35

**Pass for the assigned release Simulator matrix.** Tested `c004dd971046a658debbf78ccb103a6f17ba76fb`. All 36 trials passed on their first attempt. The serial run and verification took place on 2026-12-29 from 23:03:03 to 23:56:12 UTC. Report completed 2026-12-29 23:58 UTC. Candidate summary SHA-256 `66ea9775be442d87a19e586e9929b50da1e79165a52618dd472ef4dad61d5f04`. The comparison found the same replay ordering on both builds. Accessibility XXXL still clips some labels on compact screens.

### Environment and provenance

The retained unseeded Dioxus debug executable from request 34 matched the installed executable at each completed install. Request 24 used debug as well. The two original disposable Simulators were unavailable. Their replacements matched the reference models, screen sizes, English language and iOS 26.5 (23F77). The iPhone 17 was 402 × 874 points and the third-generation iPhone SE was 375 × 667 points. Private device keys differ between builds.

The Apple silicon Mac ran macOS 26.6.1 (25G76), Xcode 27.2 (27B52), Simulator SDK 27.2 (24B8118), Rust and Cargo 1.98.0, Dioxus CLI 0.7.10 and Python 3.13.3. The build minimum was iOS 14.0. Before the pilot, 125 GiB was available. The headless setup confirmed the software keyboard and selected the 24-byte file once on each Simulator. Host pasteboard sharing was disabled.

| Input | SHA-256 |
| --- | --- |
| Request 24 executable | `68a0015d7da6b24a41b7850596ea26ab6320a1a16c11b05310fea65caea74c8e` |
| Request 35 executable | `594c593f1323c3e4893347297f552cfba81d223745e7b22ea4602c063f7cf583` |
| Fixture manifest | `c306c226d17b7caee9f1ba8a4032716744c209d49571c84e02cc843ed0d483c1` |
| Frozen Goose mock | `9d5c70662cf33b0f558d3c5d1c4b16842f92693fad2077b134be767ec55dcdbd` |
| Frozen Code mock | `ac7c8fcaf5a836365a2960d68180e871eebef10be9b0a084a07777df1cef1354` |
| Frozen native session observer | `b54c7409ded3ff15c5803bec6ca7d513af3f65e695619e4744ffb8d914ee2272` |
| Request 24 reference summary, rechecked | `b887539cf699e0c3ef466f142d9865e53ac8e636feedb1de365a654e7c4747ac` |

The fixture controller, image generator and fixture manifest matched the frozen source at `89b9fff4ed351269f0476c2d61e453bb1cedbfe3`. The stock mock executables and native observer also matched their retained digests. `xcodebuild build-for-testing` and `test-without-building -enumerate-tests` succeeded for GooseUITests and GoosePerformance (nine and six methods). The release wrapper ran one method at a time under `caffeinate -i`, using fresh installs and isolated loopback services.

### Functional first outcomes

| Check | Installed result and independent evidence |
| --- | --- |
| Goose pilot | Passed. The native before/after observer agreed with the method log. Counts were 12 lists, three loads, one prompt and one deletion. Cancel preserved the row. Confirm removed only the selected row. |
| Four standalone cases on 17 Large light | Passed. Drawer refresh recovered and loaded once. Canceling the picker and removing the selected file preserved the draft with zero prompts. Approval resume/restart produced two loads, one prompt, one permission request and zero replies. Goose with unreachable Code loaded once and sent once. |
| Keyboard and follow, eight cells | Passed on both models at Large and accessibility XXXL, in light and dark. Each observed one Goose load, two prompts, one matched cancellation and 25–26 numbered lines before streaming stopped. Each Code observer saw one message fetch and one send, including the exact 24-byte file. |
| Six independent Code cases | Passed text-only, file and unreachable-Goose on 17 Large light and SE XXXL dark. Each had one message fetch and one send. File name, bytes and multiline caption matched. Only the unreachable-Goose cases sent a permission rejection, one each. |

`python3 -B scripts/simulator-baseline.py functional` recorded all 19 original first outcomes. The isolated host check `python3 -B scripts/test-inventory.py one standalone_backends_keep_credentials_separate` also passed with its synthetic endpoints.

Across 53 geometry attachments, the entire draft field and action button cleared both Done and the software keyboard. This includes five checks in each of the eight keyboard/follow configurations. In portrait, Done and the keyboard began at 486 and 583 points on the 17, and 354 and 451 points on the SE. The smallest action-button clearance above Done was 32 points on the 17 and 15 on the SE.

On iPhone 17 at Large, the Chats list displayed distinct titles, snippets and counts. The pilot opened two named rows, canceled a deletion, then confirmed a deletion and reopened the surviving row. The drawer trial exercised all seven destinations. In both appearances the focused draft, software keyboard, Send and Stop were visible. The Code chat showed separate Diff and Pull requests actions.

At accessibility XXXL the row titles and chat headers visibly truncated. On the SE light capture, the permission card had distinct Deny and Approve buttons above the next Code row. The floating New session button wrapped to two lines. With the keyboard visible the filename and secondary controls were clipped in the compact composer. On the 17, the full filename was readable in one capture while the adjacent pull-request label extended beyond the visible strip. To reproduce, open the Code fixture, attach the 24-byte file and focus the draft at accessibility XXXL, then compare both models. XCTest hit tests and independent wire observations cover touch behavior. VoiceOver focus order, spoken labels, hardware keyboard behavior and Web Inspector viewport dimensions remain unverified.

### Timing evidence

Ran `scripts/performance-fixtures.py serve --bin-dir <frozen-debug-binaries> --load-timings <trial-directory>` and `scripts/run-simulator-measurement.py --reset-dir <trial-directory>` with a fresh controller and fresh install for each of 17 single-method trials on 17 Large light. The 18 reset callbacks, including the launch warm-up, matched independent receipts. Each replay recorded two distinct loads, zero prompts and zero additional loads on retained reopen. The three recovery request checks matched. Exactly one Files Open selected the sole 4,096 × 3,072 image (3,149,108 bytes), yielding one named thumbnail. The tray used six separate verified inputs totaling 7,999,999 bytes.

`python3 -B scripts/simulator-baseline.py verify` exited zero over the 36 original directories. The JSON contained 19 functional results, 15 ordinary trials with 78 intervals, and two controls with 12 intervals. The verifier read copies of the result bundles, checked their digests and validated the replay recordings. Independent checks found no shared run IDs, result-bundle digests or callback identities between the original 54 directories and the new 36.

Ran `scripts/compare-performance.py` separately on independently recorded ordinary and delay-control inputs, with one stable set index per trial. The comparator flagged all 78 ordinary pairs and all 12 control pairs as incomparable because their Simulator instance keys differed. Both timing sets used AC power, the same model and OS, debug build mode, process relaunch, fixture, frozen mocks, controller cadence and toolchain. Thermal state was unrecorded. The first metadata extraction selected a non-Xcode dwarfdump that rejected the UUID option. Selecting Xcode’s tool recovered the Mach-O identities from the retained binaries. No trial was repeated.

### Ordinary observations

Read the values in the metric order shown. “Each” means those endpoints had the same recorded value in that trial. Single observations leave any speed change unverified.

| Scenario and phase | Metrics in order | Request 24 (ms) | Request 35 (ms) |
| --- | --- | ---: | ---: |
| process-relaunch · launch-process-relaunch | settings, connect, resume | 3,016.11 / 1,434.16 / 1,157.25 | 3,062.03 / 1,429.63 / 1,163.32 |
| seeded · server-load | question, completed-tool, answer, ready | 373.07 each | 398.68 each |
| seeded · retained-reopen | question, completed-tool, answer, ready | 379.20 each | 385.88 each |
| history-50 · server-load | question, completed-tool, answer, complete, ready | 420.67 each | 419.33 each |
| history-50 · retained-reopen | question, completed-tool, answer, complete, ready | 423.37 each | 423.49 each |
| history-200 · server-load | question, completed-tool, answer, complete, ready | 544.13 each | 576.43 each |
| history-200 · retained-reopen | question, completed-tool, answer, complete, ready | 547.00 each | 576.09 each |
| history-600 · server-load | question, completed-tool, answer, complete, ready | 934.64 each | 1,019.80 each |
| history-600 · retained-reopen | question, completed-tool, answer, complete, ready | 898.13 each | 980.04 each |
| seeded · stream | local-echo, first-answer, completion | 633.95 / 690.75 / 1,444.07 | 638.89 / 700.30 / 1,448.83 |
| seeded · stop | recovery | 2,939.54 | 2,925.68 |
| even · stream | local-echo, first-answer, completion | 617.20 / 617.20 / 2,195.42 | 622.61 / 622.61 / 2,173.57 |
| burst · stream | local-echo, first-answer, completion | 639.83 / 940.36 / 2,201.98 | 628.06 / 940.43 / 2,214.28 |
| slow · stream | local-echo, first-answer, completion | 609.30 / 1,388.31 / 17,067.25 | 623.73 / 1,414.24 / 17,084.84 |
| resume · recovery-resume | ready, probe | 125.55 / 2,808.28 | 135.25 / 2,791.25 |
| close · recovery-close | ready, first-retry, probe | 2,123.60 / 4.25 / 2,815.34 | 2,026.85 / 4.46 / 2,806.66 |
| silent · recovery-silent | ready, first-retry, probe | 145.12 / 88,208.83 / 2,852.07 | 161.38 / 88,187.50 / 2,835.54 |
| image · picker-image | cycle-1 | 165.19 | 21.56 |
| tray · picker-tray | file-1, file-2, file-3, file-4, file-5, file-6 | 56.24 / 21.62 / 21.50 / 68.23 / 25.27 / 25.88 | 22.08 / 26.27 / 24.59 / 23.68 / 27.41 / 31.32 |
| code-diff · code | cold-content, cold-ready, cached, echo, first-answer, complete, fresh, ready, diff | 382.18 / 382.18 / 394.38 / 616.78 / 786.85 / 2,111.44 / 2,226.24 / 2,226.24 / 2,986.15 | 383.04 / 383.04 / 383.71 / 634.93 / 755.07 / 2,068.12 / 2,236.00 / 2,236.00 / 3,095.94 |

### Delay controls

| Scenario and phase | Metrics in order | Request 24 (ms) | Request 35 (ms) |
| --- | --- | ---: | ---: |
| load-delay · server-load | question, completed-tool, answer, ready | 364.35 / 364.35 / 364.35 / 744.22 | 376.64 / 376.64 / 376.64 / 719.01 |
| load-delay · retained-reopen | question, completed-tool, answer, ready | 369.07 each | 381.86 each |
| answer-delay · stream | local-echo, first-answer, completion | 627.70 / 1,145.52 / 1,968.85 | 650.02 / 1,206.10 / 1,954.87 |
| answer-delay · stop | recovery | 2,925.65 | 2,947.79 |

| Delay relative to seeded | Metric(s) | Request 24 shift (ms) | Request 35 shift (ms) |
| --- | --- | ---: | ---: |
| load-delay | server-load.answer, server-load.completed-tool, server-load.question | -8.72 | -22.05 |
| load-delay | server-load.ready | +371.15 | +320.33 |
| load-delay | retained-reopen.answer, retained-reopen.completed-tool, retained-reopen.question, retained-reopen.ready | -10.13 | -4.02 |
| answer-delay | stream.completion | +524.78 | +506.03 |
| answer-delay | stream.first-answer | +454.77 | +505.81 |
| answer-delay | stream.local-echo | -6.25 | +11.12 |
| answer-delay | stop.recovery | -13.89 | +22.10 |

### Visible replay ordering

Reviewed adjacent frames from private copies of all four checksum-verified recordings. The rows give presentation timestamps in milliseconds from the start of each individual recording. For each open, the question, completed tool and full answer first became readable in the same frame. Every initial open showed a dim Send arrow before it darkened. In both delayed loads the full answer was readable while “Loading history…” was still visible. Every retained reopen first showed the content with a dark arrow.

| Build and recording | Initial open, last absent → first readable (ms) | Darkening Send frame (ms) | Retained reopen, last absent → first readable with dark Send (ms) |
| --- | ---: | ---: | ---: |
| 24 seeded | 29,126.7 → 29,146.7 | 29,178.3 | 30,995.0 → 31,013.3 |
| 35 seeded | 31,678.3 → 31,698.3 | 31,728.3 | 33,578.3 → 33,598.3 |
| 24 load delay | 28,230.0 → 28,250.0 | 28,778.3 | 30,446.7 → 30,466.7 |
| 35 load delay | 28,703.3 → 28,725.0 | 29,253.3 | 30,903.3 → 30,923.3 |

The Send transition spans multiple frames. The table identifies a visibly darkening frame. The surrounding frame intervals bound the visible order. The video, XCTest and mock clocks lack a shared timing anchor, and recording adds overhead.

**Gaps and follow-up.** No assigned trial failed, was blocked or was skipped. The seven picker inputs covered one photo selection and six tray files. Repeated photo import remains a separate issue. Review the accessibility XXXL composer and list truncation, particularly on SE. VoiceOver focus and physical-device timing, energy and rendering remain open. The raw captures, videos, controller receipts and original summaries remain local.

## phase-10-576ae0c-37

**Pass for the corrected release Simulator matrix across two execution windows.** Tested `576ae0c996e2527badbacaae19771e01b919287a`. Five original passes and 31 completed continuation checks satisfied the unchanged verifier. The interrupted keyboard attempt remains separately recorded. The original build and installed checks ran on December 30, 2026 from 01:32:43 to 01:49:02 UTC. The continuation ran the matrix from 03:37:59 to 04:24:24 UTC. Report completed 2026-12-30T04:25:11+00:00. Combined summary SHA-256 `9f1db9dc1b1abc4076917ec3def95318a2f20dc57409094e5b27da7a929e59bb`.

### Interruption and recovery

After the original builds, request 36’s release matrix started at 01:42:39 UTC. The pilot and four standalone trials passed. The first iPhone 17 Large/light keyboard-and-follow attempt began at 01:48:24 UTC. Its last event at 01:49:02 UTC occurred 32.30 seconds into XCTest, while entering the opening prompt. The loopback observer saw the session load. The capture contained neither a completed assertion verdict nor a wrapper exit status. Xcode’s result reader exited 64 on a private copy of the unfinalized bundle. The evidence leaves the cause of the interruption unknown.

Before starting the continuation, the worker confirmed the earlier runner and mocks had stopped, checked the published release branch tip against the clean detached checkout, and matched both original iOS 26.5 Simulator instances, their settings, the executable, fixture, observer and both mock binaries. The worker verified the five completed captures against the recovery checkpoint by digest, XCTest outcome, selected method and destination. The original partial keyboard capture and its independent logs remain separate from the set submitted to the verifier.

The separately recorded second attempt of the interrupted keyboard case passed on the same iPhone 17 at Large in light appearance. The observer recorded one load, two prompts, one matching cancellation and 25 numbered stream lines. Code fetched messages once and sent the exact 24-byte attachment once. The five earlier completed trials were carried forward without repetition.

### Build and compatibility

The tested release branch pointed to the requested commit. Relative to the request 34/35 build, `assets/shared.css` was the only changed product file. The Rust views, iOS launch code, fixture, controller and installed test sources matched. The two gallery files matched the signed request 34 pair, so its 52 installed DOM states supplied the gallery evidence.

On Apple silicon with macOS 26.6.1, Xcode 27.2 (27B52), Rust and Cargo 1.98.0, Dioxus 0.7.10 and Python 3.13.3, `cargo check --locked -p goose-mobile --target aarch64-apple-ios` passed. Fresh unseeded `dx build --ios --target aarch64-apple-ios-sim --codesign=false` builds passed in debug and with `--release`. Both arm64 Simulator executables reported SDK 27.2 and minimum OS 14.0. Each installed digest matched its built executable.

| Build | Executable SHA-256 | iOS 27.2 (24B8117) |
| --- | --- | --- |
| Debug | `40a5bf923fcebbda32311a45bc397b718eb5ab5787e25bbe4aac46b263ed8a7c` | Passed cold launch and Home return with one app process. This executable also supplied every 26.5 installation. |
| Optimized | `5ac7efd6e87e938bd9cd9a30b09fd0e7a0ceec779cf628b2d233438d856117f1` | Passed cold launch and Home return with one app process. |

The first private compatibility harness build exited 65 because its copy omitted the fixture resource `v1.json`. It executed zero tests and launched zero app processes. Restoring the checked-in resource to the scratch harness allowed the retained request 34 transition check to execute. Both profiles showed disconnected Settings, empty server fields and seven hittable drawer destinations. Each opened offline Recipes, reached the background, resumed Recipes and navigated back to Settings.

### Installed list correction

On the disposable third-generation iPhone SE at 375 × 667 points, English, accessibility XXXL and light appearance, an independent XCTest probe pressed screen coordinates at the center of each revealed leading tile. These two checks ran outside the measured captures. The fixed action stayed in the same position during each drag. Both primary actions ended at y = 647, leaving 20 points to the screen bottom.

| Target | Installed observation |
| --- | --- |
| Code lower tile | Five drags brought the 40 × 41 point tile for “Give the sidebar a search box” from y = 1,922 to y = 302. Its bottom cleared New session by 190 points. The touch opened that row’s transcript. A separate touch on New session opened the task form. |
| Chats lower tile | Two drags brought the 40 × 41 point “Seeded example chat” tile from y = 1,238 to y = 476. Its bottom cleared New chat by 73 points. The touch opened the seeded transcript with the expected question. New chat separately opened an empty composer. |
| Chats pagination | Four drags revealed the 343 × 69 point Load more control at y = 501. Its bottom cleared New chat by 20 points. Tapping it exposed the next page, including “Nightly dependency audit.” |

The headless captures show the buttons below the scrolling region, separated from the tile and Load more. Long titles still ellipsize. The two-line New session label remained readable. This SE has a Home button. An installed handset with a bottom home indicator was outside this targeted XXXL check.

### Matrix setup

Request 36 created the two headless Simulators after the request 35 instances were retired. Request 37 reused those same two instances. They matched the reference models, iOS 26.5 (23F77), English locale, software keyboard and screen sizes (402 × 874 and 375 × 667 points). Both setup checks opened the exact 24-byte Files fixture. Request 36 recorded 75.5 GiB available at its initial preflight. Each stock test scheme built and enumerated its expected methods (GooseUITests nine, GoosePerformance six). The tests ran serially under an idle-sleep assertion with fresh installs and isolated loopback services.

| Request 24 input, rechecked | SHA-256 |
| --- | --- |
| Frozen reference executable | `68a0015d7da6b24a41b7850596ea26ab6320a1a16c11b05310fea65caea74c8e` |
| Original verified summary | `b887539cf699e0c3ef466f142d9865e53ac8e636feedb1de365a654e7c4747ac` |
| Fixture manifest | `c306c226d17b7caee9f1ba8a4032716744c209d49571c84e02cc843ed0d483c1` |
| Frozen Goose mock | `9d5c70662cf33b0f558d3c5d1c4b16842f92693fad2077b134be767ec55dcdbd` |
| Frozen Code mock | `ac7c8fcaf5a836365a2960d68180e871eebef10be9b0a084a07777df1cef1354` |
| Native before/after observer | `b54c7409ded3ff15c5803bec6ca7d513af3f65e695619e4744ffb8d914ee2272` |

### Functional results and keyboard access

| Installed checks | Outcome and independent observations |
| --- | --- |
| Goose pilot | Passed once. Native before/after observations agreed with 12 lists, three loads, one prompt and one deletion. |
| Four standalone cases | All passed once. Drawer refresh recovered. Picker cancellation and removal preserved the draft with zero prompts. Approval resume/restart had two loads, one prompt, one permission request and zero replies. Goose with unreachable Code loaded once and sent once. |
| Eight keyboard-and-follow configurations | Passed on both models at Large and accessibility XXXL in both appearances. Each independent observer saw one Goose load, two prompts, one matching cancellation and 25–27 numbered stream lines. Code fetched and sent once, with the expected multiline caption and 24-byte file. |
| Six independent Code cases | Text, file and unreachable-Goose each passed on 17 Large/light and SE XXXL/dark. Each fetched and sent once. The file cases matched the original bytes. Only the unreachable-Goose cases sent a permission rejection, one each. |

`scripts/simulator-baseline.py functional` selected one XCTest method per clean installation. Across 53 geometry attachments the full draft field and the action button cleared both the Done toolbar and the software keyboard. Measurements below are portrait screen points.

| Model | Samples | Toolbar top | Keyboard top | Minimum field clearance | Minimum button clearance |
| --- | ---: | ---: | ---: | ---: | ---: |
| iPhone 17 | 27 | 486 | 583 | 77 | 32 |
| iPhone SE | 26 | 354 | 451 | 77 | 15 |

On the Large iPhone 17 and SE, the installed Code transcript showed Diff and Pull requests. On the SE at Large the complete attachment filename was readable. In the SE XXXL light captures, the permission card displayed separate Deny and Approve actions, and New session wrapped onto two lines. The attachment chip exposed only the beginning of its filename, although the observer received the full name and all 24 bytes. Long chat rows and headers also ellipsized. The targeted center-tap and scrolling checks above establish reachability on those two lists. The retained screen and geometry evidence does not establish VoiceOver focus order.

### Timing and comparison checks

The 15 ordinary trials ran before the two delay controls. Each used a fresh installation and a separate loopback controller. The commands were `scripts/performance-fixtures.py serve --bin-dir … --load-timings …` and `scripts/run-simulator-measurement.py --reset-dir …`. Seeded replay and load delay also used `--replay-video`. The wrapper preserved the original result bundle for each trial. All 18 reset receipts, including the launch warm-up, matched the independently observed invocations. The image check selected one photo. The tray check used six distinct verified files.

`scripts/simulator-baseline.py verify` accepted 19 functional captures, 15 ordinary timing captures and two delay controls, rechecking copies of all 36 result bundles. The original request 24 reference summary matched its published digest. Across the 54 reference captures and the 36 release captures the run identifiers, bundle digests and callback identifiers were disjoint. The two sets used the same model and runtime, toolchain, unseeded debug profile, fixture, frozen mocks and loopback cadence.

`scripts/compare-performance.py` compared one observation per interval with the recorded conditions and a stable trial index. All 78 ordinary pairs and all 12 control pairs were incompatible because the reference and release used different disposable Simulator instances. Thermal state was unrecorded. In independent identical-input checks, `--control` produced 78 ordinary and 12 control changes of exactly zero. Ordinary comparison rejected both reused inputs. These data do not establish a speed change.

The independent Goose observer counted two distinct loads and zero prompts in every replay, including the delayed replay. Retained reopen added no load. Seeded stream and answer delay each recorded one load and two prompts. Even, burst and slow each recorded one load and one prompt. Neither launch nor Code-only timing generated a Goose load or prompt. Each picker trial loaded once and sent zero prompts.

All three recovery request checks matched. Resume recorded one load, one prompt and one proxy attempt. Close recorded two loads, one prompt and three proxy attempts, with the first retry at 3.93 ms. Silent recovery recorded two loads, one prompt and two proxy attempts, with the first retry at 88,234.39 ms. The single 4,096 × 3,072 image was 3,149,108 bytes. The six verified tray files totaled 7,999,999 bytes.

Both timing sets ran on AC power and recorded process relaunch.

### Ordinary timing observations

Metrics are listed in the order of the millisecond observations. “Each” indicates an exact tie across the listed endpoints.

| Scenario and phase | Metrics in order | Request 24 (ms) | Requests 36–37 (ms) |
| --- | --- | ---: | ---: |
| process-relaunch · launch-process-relaunch | settings, connect, resume | 3,016.11 / 1,434.16 / 1,157.25 | 3,176.33 / 1,424.35 / 1,164.59 |
| seeded · server-load | question, completed-tool, answer, ready | 373.07 each | 371.71 each |
| seeded · retained-reopen | question, completed-tool, answer, ready | 379.20 each | 375.22 each |
| history-50 · server-load | question, completed-tool, answer, complete, ready | 420.67 each | 408.54 each |
| history-50 · retained-reopen | question, completed-tool, answer, complete, ready | 423.37 each | 411.51 each |
| history-200 · server-load | question, completed-tool, answer, complete, ready | 544.13 each | 579.61 each |
| history-200 · retained-reopen | question, completed-tool, answer, complete, ready | 547.00 each | 575.57 each |
| history-600 · server-load | question, completed-tool, answer, complete, ready | 934.64 each | 1,010.95 each |
| history-600 · retained-reopen | question, completed-tool, answer, complete, ready | 898.13 each | 1,003.50 each |
| seeded · stream | local-echo, first-answer, completion | 633.95 / 690.75 / 1,444.07 | 634.10 / 694.15 / 1,487.10 |
| seeded · stop | recovery | 2,939.54 | 2,892.33 |
| even · stream | local-echo, first-answer, completion | 617.20 / 617.20 / 2,195.42 | 621.67 / 621.67 / 2,192.82 |
| burst · stream | local-echo, first-answer, completion | 639.83 / 940.36 / 2,201.98 | 635.24 / 944.69 / 2,168.02 |
| slow · stream | local-echo, first-answer, completion | 609.30 / 1,388.31 / 17,067.25 | 609.78 / 1,437.98 / 17,076.70 |
| resume · recovery-resume | ready, probe | 125.55 / 2,808.28 | 162.74 / 2,770.60 |
| close · recovery-close | ready, first-retry, probe | 2,123.60 / 4.25 / 2,815.34 | 2,063.02 / 3.93 / 2,755.70 |
| silent · recovery-silent | ready, first-retry, probe | 145.12 / 88,208.83 / 2,852.07 | 141.40 / 88,234.39 / 2,815.46 |
| image · picker-image | cycle-1 | 165.19 | 56.23 |
| tray · picker-tray | file-1, file-2, file-3, file-4, file-5, file-6 | 56.24 / 21.62 / 21.50 / 68.23 / 25.27 / 25.88 | 55.45 / 63.38 / 26.27 / 25.05 / 26.11 / 25.61 |
| code-diff · code | cold-content, cold-ready, cached, echo, first-answer, complete, fresh, ready, diff | 382.18 / 382.18 / 394.38 / 616.78 / 786.85 / 2,111.44 / 2,226.24 / 2,226.24 / 2,986.15 | 374.33 / 374.33 / 377.38 / 627.97 / 963.91 / 2,268.20 / 2,234.28 / 2,234.28 / 2,872.04 |

### Delay controls

| Scenario and phase | Metrics in order | Request 24 (ms) | Requests 36–37 (ms) |
| --- | --- | ---: | ---: |
| load-delay · server-load | question, completed-tool, answer, ready | 364.35 / 364.35 / 364.35 / 744.22 | 369.35 / 369.35 / 369.35 / 751.41 |
| load-delay · retained-reopen | question, completed-tool, answer, ready | 369.07 each | 369.75 each |
| answer-delay · stream | local-echo, first-answer, completion | 627.70 / 1,145.52 / 1,968.85 | 651.00 / 1,181.89 / 1,973.83 |
| answer-delay · stop | recovery | 2,925.65 | 2,906.31 |

| Delay relative to seeded | Metric(s) | Request 24 shift (ms) | Requests 36–37 shift (ms) |
| --- | --- | ---: | ---: |
| load-delay | server-load.answer, server-load.completed-tool, server-load.question | -8.72 | -2.36 |
| load-delay | server-load.ready | +371.15 | +379.69 |
| load-delay | retained-reopen.answer, retained-reopen.completed-tool, retained-reopen.question, retained-reopen.ready | -10.13 | -5.46 |
| answer-delay | stream.completion | +524.78 | +486.73 |
| answer-delay | stream.first-answer | +454.77 | +487.74 |
| answer-delay | stream.local-echo | -6.25 | +16.89 |
| answer-delay | stop.recovery | -13.89 | +13.98 |

### Visible replay ordering

Local review checked copies of all four recordings against their stored SHA-256 digests. Presentation timestamps are milliseconds from the start of each recording. The intervals below run from the last frame without the full set of content to the first frame with it. The Send column reports the first visibly dark arrow with content present. Events sharing a frame remain unordered within that frame. Video, XCTest and the mock observers have independent clocks.

| Build and recording | Initial open (ms) | Question / completed tool / answer (ms) | Send darkens (ms) | Loading indicator at first full content | Retained reopen (ms) | Retained dark Send (ms) |
| --- | ---: | ---: | ---: | --- | ---: | ---: |
| 24 seeded | 29,126.67 → 29,146.67 | 29,146.67 / 29,146.67 / 29,146.67 | 29,178.33 | Absent in sampled frame | 30,995.00 → 31,013.33 | 31,013.33 |
| 24 load delay | 28,230.00 → 28,250.00 | 28,250.00 / 28,250.00 / 28,250.00 | 28,778.33 | Visible | 30,446.67 → 30,466.67 | 30,466.67 |
| 36–37 seeded | 28,846.67 → 28,866.67 | 28,866.67 / 28,866.67 / 28,866.67 | 28,881.67 | Absent in sampled frame | 30,696.67 → 30,716.67 | 30,716.67 |
| 36–37 load delay | 27,933.33 → 27,953.33 | 27,953.33 / 27,953.33 / 27,953.33 | 28,481.67 | Visible | 30,133.33 → 30,151.67 | 30,151.67 |

On both builds the question, completed tool and answer first became readable in the same frame. On initial open, Send was still dim in that frame. During load delay the loading indicator was also visible. On retained reopen Send was already dark when the content appeared.

**Gaps and follow-up.** All 31 assigned continuation checks completed. The first keyboard attempt has no verdict or exit code, and its termination cause is unknown. Every completed trial was preserved without repetition. Long labels and compact accessibility layouts warrant visual follow-up. VoiceOver focus order, hardware behavior, live services and physical-device performance remain unverified. A sandboxed offline text-recognition preflight stopped before producing output. The local macOS Vision pass read the retained frames successfully. Original captures, raw logs, observer evidence, recordings and both summaries remain on the Mac.
