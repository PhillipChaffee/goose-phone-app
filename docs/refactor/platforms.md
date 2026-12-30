# Phase 0 platform checks

## Original Linux inventory

Reviewed source `06415837a9694b4267baf38b2a5d5a2e557c3716`. The 2026-12-13 runner was Linux 6.18.64 on x86_64 with Rust and Cargo 1.98.0. `rustup target list --installed` returned `x86_64-unknown-linux-gnu` only. The workspace resolves Dioxus 0.7.10. The `dx` command was unavailable, so its installed version could not be recorded. `xcrun` and `xcodebuild` were unavailable. The runner exposed no Android SDK, NDK, `adb`, `emulator` or `sdkmanager`.

| Check | Target and SDK | Command or action | Build or install | Shell observation | Result and gap |
| --- | --- | --- | --- | --- | --- |
| `mobile_build_uses_mobile_shell` before install | Dedicated iOS simulator, Xcode and iOS simulator SDK unavailable | `xcrun simctl get_app_container "$UDID" com.goosemobile.app app` on an empty simulator and again after a desktop-only launch | No simulator queried | None | **Unrun**. Empty-simulator and desktop-only controls are open. |
| iOS compile | `aarch64-apple-ios`, iOS SDK and Rust target unavailable | `cargo check --locked -p goose-mobile --target aarch64-apple-ios` | No check run | None | **Unrun**. Device-target compilation is open. |
| `mobile_build_uses_mobile_shell` after install | Dedicated iOS simulator, Xcode and iOS simulator SDK unavailable | `dx serve --ios`, then `xcrun simctl get_app_container "$UDID" com.goosemobile.app app` | No build or install | Mobile drawer and disconnected Settings unobserved | **Unrun**. Simulator installation and mobile shell proof are open. |
| Signed iPhone | `aarch64-apple-ios`, iOS SDK and signed device unavailable | `dx serve --ios --device` per the [iPhone setup guide](../iphone-setup.md#step-5--install-the-app) | No signing, build or install | Mobile drawer and disconnected Settings unobserved | **Unrun**. Signed-device proof is open. |
| Android compile | `aarch64-linux-android`, SDK, NDK and Rust target unavailable | `cargo check --locked -p goose-mobile --target aarch64-linux-android` | No check run | None | **Unrun**. Android target compilation is open at the reviewed revision. |
| Android emulator journey | Dedicated ARM64 emulator, SDK, NDK and emulator unavailable | `dx serve --android` with the loopback mock described below | No build or install | Mobile drawer, connect, open and send unobserved | **Unrun**. Android installation and the mock-backed journey are open at the reviewed revision. |
| Development desktop | `x86_64-unknown-linux-gnu`, GTK 3.24.49 and WebKitGTK 2.52.6 | `dx serve --desktop --profile fast` | No Dioxus build or launch | None for the requested launch | **Unrun**. Dioxus CLI and fast-profile launch remain open. |
| Cached desktop smoke | `x86_64-unknown-linux-gnu`, GTK 3.24.49 and WebKitGTK 2.52.6 | Launch `target/debug/goose-mobile` under Xvfb and check the complete desktop DOM marker | Existing debug executable, build revision unverified | One `desktop-settings` DOM marker contained `shell-chrome` | **Passed**. This is a separate desktop runtime smoke. The cached executable leaves the reviewed-source build and both mobile shells unverified. |

## Mac verification, 2026-12-13

The table above records the earlier Linux run. The Mac used macOS 26.6.1 (25G76), arm64, Xcode 27.2 (27B52), iPhoneOS and iPhoneSimulator SDK 27.2 (24B8118), Rust 1.98.0 (88d9e12ae), Cargo 1.98.0 (797e8a9bc) and Dioxus CLI 0.7.10 (57d6794). The Cargo-installed dx was selected explicitly because the default dx invoked Deno. Both iOS Rust targets were present in the pinned toolchain.

Use separate worktrees for the original app at `06415837a9694b4267baf38b2a5d5a2e557c3716` (lock blob `237560d66d60b4b1628dd6f25c3c4aa7f26e4d20`) and the harness based on `0bbc20d23af68f88a6d927541ac42cc1c070f795`. Set an absolute scratch directory outside Git as `ROOT`. Keep the UDID in the shell. In the app worktree run

```bash
export PATH="$HOME/.cargo/bin:$PATH"
unset GOOSE_DEV_SERVER_URL GOOSE_DEV_SECRET_KEY GOOSE_DEV_WORKING_DIR
unset GOOSE_DEV_CODE_URL GOOSE_DEV_CODE_PASSWORD GOOSE_DEV_FINGERPRINT
xcode-select -p
xcodebuild -version
xcrun simctl list runtimes
rustup target list --installed
rustc -V
cargo -V
dx --version
UDID=$(xcrun simctl create Goose-Pilot com.apple.CoreSimulator.SimDeviceType.iPhone-17 com.apple.CoreSimulator.SimRuntime.iOS-26-5)
xcrun simctl boot "$UDID"
xcrun simctl bootstatus "$UDID"
xcrun simctl get_app_container "$UDID" com.goosemobile.app app
cargo check --locked -p goose-mobile --target aarch64-apple-ios
dx serve --desktop --profile fast --interactive false
```

Check the container again after the desktop launch. Both absence checks returned 2. The device-target compilation check passed and the fast desktop emitted `desktop-settings`. The Simulator build used explicit installation because another Simulator was already booted. This avoids ambiguous launch targeting and hot reload.

```bash
export CARGO_TARGET_DIR="$ROOT/ios-target"
dx build --ios
cp -R "$CARGO_TARGET_DIR/dx/goose-mobile/debug/ios/GooseMobile.app" "$ROOT/original.app"
APP_BUNDLE="$ROOT/original.app"
xcrun simctl install "$UDID" "$APP_BUNDLE"
xcrun simctl get_app_container "$UDID" com.goosemobile.app app
xcrun simctl launch --console-pty "$UDID" com.goosemobile.app > "$ROOT/phone.log" 2>&1
```

- **iOS 26.5 (23F77), iPhone 17, passed.** The installed bundle returned a container. The Settings form showed empty URL, key and working directory fields, Save & Connect and no Disconnect. Opening the hamburger revealed the seven-destination drawer with Settings selected. Screenshots and the `settings` and `settings-drawer` console records agreed.
- **iOS 27.2 (24B8117), iPhone 17, failed.** With runtime `com.apple.CoreSimulator.SimRuntime.iOS-27-2` the same binary installed but exited before rendering. UIKit reported that this SDK requires the UIScene life cycle. The crash frame was `_UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption` (SIGTRAP). Preserve this as a product compatibility issue for owner review. No lifecycle or packaging workaround was applied.
- **Signed iPhone 26.5, unrun.** Device discovery found an existing installation under the production identifier. No replacement, data reset, signing or connection was attempted. A separately provisioned test bundle and corresponding local UI runner target are needed to keep the installation isolated. The phone also needs an authenticated private route to the synthetic mock for the connected journey.

## Repeating the open checks

Run from a checkout of the reviewed source with its existing `Cargo.lock`. Record the Xcode, simulator and device SDK versions and build versions, Android SDK API level and NDK revision, `dx --version` and the Rust toolchain. Use a dedicated simulator or emulator and omit device identifiers, signing material, local paths and raw logs from Git. [Phase 0 platform checklist](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#task-3-prove-the-mobile-build-and-record-platform-checks)

1. For a single-Simulator interactive repeat, use `xcrun simctl list devices available` to select an empty dedicated simulator and set `UDID` locally. Check the app container before installation and after `dx serve --desktop --profile fast`. It should be absent both times. Run the locked iOS check, launch `dx serve --ios` on the simulator, and check the container again. Require the installed container, the mobile drawer and Settings showing the disconnected state. Repeat the shell observation on the signed iPhone.
2. On the Android runner, run the locked check with the NDK configured and `aarch64-linux-android` installed. Start `cargo run --locked -p mock-goose-server -- 3285` in its own terminal. With a single dedicated ARM64 emulator attached, run `adb reverse tcp:3285 tcp:3285`, then `dx serve --android`. Open the mobile drawer and Settings, use `http://127.0.0.1:3285` with the mock's synthetic `mock-secret`, connect, open **Seeded example chat** and send `notool` once. Record the resulting reply. The [Dioxus configuration](../../Dioxus.toml) sets Android's minimum SDK to 24.
3. The Mac fast-profile result is recorded above. The original Linux runner lacked dx.

## Installed iOS pilot (IOS-01, CORE-03)

**Passed on Simulator 26.5. Signed iPhone unrun.** The original Xcode project and shared scheme compiled without configuration changes. The Swift case stayed unchanged. The driver needed corrections based on the running app's accessibility hierarchy. Accessibility Inspector opened but its target list was inaccessible to automation. The inspection used XCUITest `app.debugDescription`, interaction failures and screenshots. A separate check in the Inspector GUI remains open.

| Observation in the installed WebView | Driver behavior |
| --- | --- |
| Bulk typing dropped a character in the URL. The keyboard covered Working directory while the secret field kept focus. Return left the keyboard up. | Type one character at a time and verify the value or masked length. Dismiss with Done when the keyboard appears. Scroll Settings if Save & Connect is offscreen. |
| Settings and the composer expose placeholders. Row titles, message text and the confirmation heading are static text. Send changes to Stop during the turn. | Use the placeholder and exact label queries. Through `f87059e` the banner contained one unnamed Back button in chat. Use the [named button check](#named-chat-back-control) for builds with the accessibility fix. |
| WebKit omits the `chat-scroll` DOM identifier. The unique main landmark contains the transcript. The banner can also say `notool`. | Require the composer and exactly one main landmark. Count static text only within it. The strikethrough splits the final paragraph into three nodes. The last has the expected suffix. |
| After a swipe, one Delete inside main is hittable. With the sheet up, WebKit reports both that tray and the sheet action as hittable. | Require a unique hittable Delete inside main for the tray. For confirmation require the heading, Cancel and a unique hittable Delete among direct document buttons beside Cancel. No positional selection. |

**Manual replay check passed.** After the final real load, a separate inspection of the still-running app scrolled the transcript and captured top, middle and bottom. “What files are in my project?” and `notool` each appeared once as right-aligned dark user bubbles. The assistant's last paragraph, ending “else you'd like me to look at?”, appeared once below the table outside the tool card. The toolbar title was excluded. The independent ACP role check also passed.

### Installed trial results

Each trial ran exactly one `GooseTests/testConnectSendReplayAndSwipe`, with zero skips. All six before checks read seven distinct sessions across three pages. The runner used the same Swift driver and case throughout. Both observer unit tests passed with `cargo test --locked -p mock-goose-server --example ios_sessions`.

| Installed app | Mock behavior | Xcode result | Delete request | Independent after result |
| --- | --- | --- | --- | --- |
| Reference | Unmodified | Pass | Certificate | Pass |
| Reference | Acknowledge without removal | Expected failure | Certificate | Wrong remaining session set |
| Reference | Remove the survivor | Expected failure | Certificate | Seed load failed with RPC -32002 |
| Wrong request ID | Unmodified | Expected failure | Seed | Seed load failed with RPC -32002 |
| Extracted handler | Unmodified | Pass | Certificate | Pass |
| Restored reference | Unmodified | Pass | Certificate | Pass |

The three negative runs failed at `GooseTests.swift:41` because the certificate row reappeared after confirmation and refresh. Xcode exited 65 and the after observer exited 1 each time. The two missing-seed failures occur before the observer compares the event log. Comparing event 14 against `before.json` distinguished the faulty server from the faulty app.

The successful 17-event traces contained three observer lists, one connection list, seed load and prompt, list, certificate load, list, two search/clear pairs, one delete, one more search/clear pair and a real seed reload. The completed empty searches used 9 before swiping and 7 after Cancel. Both chats survived cancellation. Each after check matched exactly the six expected sessions and replayed the seed question, prompt and final agent paragraph in order. The negative traces ended after event 16 at the row assertion. Raw data, screenshots and result bundles stay outside Git.

### Reproduce the trials

Use a fresh absolute `RUN_DIR` outside Git, one full mock process per trial, no other clients, no development seeds and Code unset. Use a separate shell in the harness worktree with its own target directory. The UI target also passed `xcodebuild build-for-testing -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests -destination "platform=iOS Simulator,id=$UDID" -derivedDataPath "$ROOT/DerivedData"`.

```bash
unset CARGO_TARGET_DIR MOCK_FIXTURES MOCK_SECRET MOCK_PILOT_LOG
cargo build --locked -p mock-goose-server --bin mock-goose-server --example ios_sessions
cargo test --locked -p mock-goose-server --example ios_sessions
cp target/debug/mock-goose-server "$ROOT/clean-server"
cp target/debug/examples/ios_sessions "$ROOT/observer"
```

Start `MOCK_PILOT_LOG="$RUN_DIR/events.jsonl" "$SERVER" 3285` in a separate terminal. Use `SERVER="$ROOT/clean-server"` for the reference. The server exits on stdin EOF. In the background runs we used `mkfifo "$RUN_DIR/stdin"` and redirected stdin with `<> "$RUN_DIR/stdin"`. Check for the new process's listening message on loopback before connecting. Stop that process after each trial.

Run the following in the harness worktree. Uninstall only the test app on the dedicated disposable Simulator between trials. Skip uninstall on an empty device. Capture both statuses even when testing a deliberate failure.

```bash
(
  set -eu
  : "${UDID:?}" "${APP_BUNDLE:?}" "${ROOT:?}" "${RUN_DIR:?}"
  xcrun simctl uninstall "$UDID" com.goosemobile.app
  xcrun simctl install "$UDID" "$APP_BUNDLE"
  "$ROOT/observer" before "$RUN_DIR"
  ui=0
  xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
    -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
    -only-testing:GooseUITests/GooseTests/testConnectSendReplayAndSwipe \
    -derivedDataPath "$ROOT/DerivedData" -resultBundlePath "$RUN_DIR/Pilot.xcresult" || ui=$?
  cp "$RUN_DIR/events.jsonl" "$RUN_DIR/pilot.jsonl"
  after=0
  "$ROOT/observer" after "$RUN_DIR" || after=$?
  printf 'UI=%s after=%s\n' "$ui" "$after"
  xcrun xcresulttool get test-results summary --path "$RUN_DIR/Pilot.xcresult"
  test "$ui" = 0 && test "$after" = 0
)
```

For each mock variant use a separate worktree at `0bbc20d`. Change only the `session/delete` arm of `crates/mock-goose-server/src/features/core.rs`. Return success without removal, or remove the row titled **Seeded example chat** and return success. Build with `cargo build --offline --locked -p mock-goose-server --bin mock-goose-server` and copy the resulting binary as `SERVER`. Use separate target directories or force recompilation when switching worktrees. A shared cache initially reused a binary. Touching `crates/mock-goose-server/src/main.rs` and rebuilding produced distinct executable hashes before testing.

For each app variant use a separate worktree at `0641583` and change only `src/views/sessions.rs`. For the wrong request, send the ID looked up by the seeded chat title instead of the selected ID. For the harmless move, extract the unchanged async body into `delete_confirmed_session(ctx, session_id)` and pass its future to `spawn_forever`. Run `touch src/main.rs` and `dx build --ios` with the app build environment above and save each bundle separately. The final run uses the original saved bundle and clean server. Keep raw results local.

Require exactly one named test pass and both observers to succeed. Repeat on disposable mock copies that acknowledge deletion without removal and that remove the seeded survivor instead. Both must fail. Restore the reference and repeat with clean data. Keep raw results local. For a signed device, configure the local test runner's `PILOT_MOCK_URL` with an authenticated private route to the same isolated mock. Use only the synthetic secret. Keep signing and routing details outside the shared scheme.

Linux ACP-only controls used a disposable observer on loopback port 13285 while 3285 was occupied. The clean sequence passed, an early delete failed, both broken mocks failed and the restored mock passed. The Mac results above cover Swift compilation, installation and gestures separately.

## Phase 2A on Mac, 2026-12-16

Tested `66861b7289fceeb01eacce85cf612c021c2d9a42` in a clean linked checkout. Both app targets and the mocks came from this revision (Cargo.lock blob `60beecce849770b20cc0187c04f41c14a29d4954`). The Phase 1 trials above used a different app.

| Environment | Recorded value |
| --- | --- |
| Host | Apple silicon arm64, macOS 26.6.1 (25G76), Xcode 27.2 (27B52) |
| SDKs | iPhoneOS and iPhoneSimulator 27.2 (24B8118), macOS 27.2 (26B118) |
| Tools | Rust 1.98.0 (88d9e12ae), Cargo 1.98.0 (797e8a9bc), Cargo-installed Dioxus 0.7.10 (57d6794). Put Cargo first on PATH to avoid the Deno dx. |
| Dedicated Simulators | iPhone 17 on iOS 26.5 (23F77) and 27.2 (24B8117) |

### Build and pilot

Follow the [Mac procedure](#mac-verification-2026-12-13) with one source checkout and cleared development seeds. Use a fresh target directory for the Simulator build. Keep raw logs, device identifiers and screenshots outside Git.

- **Pass, compile.** `cargo check --locked -p goose-mobile --target aarch64-apple-ios` exited 0. Two unfulfilled dead_code expectations at `src/nav.rs:265` and `:401` warned. `dx build --ios` produced the arm64 Simulator bundle.
- **Pass, desktop.** `dx build --desktop --profile fast` and direct launch of the bundled executable with fresh HOME and CFFIXED_USER_HOME emitted `desktop-settings` with `shell-chrome`. The empty 26.5 Simulator returned 2 from the container lookup before installation, including after desktop launch.
- **Pass, 26.5.** Install explicitly by UDID. Container lookup succeeded. Disconnected Settings showed the connection form, with the seven destinations in the drawer. The first boot took just over five minutes including migration.
- **Fail, 27.2, pre-existing.** Install the same bundle, launch with `simctl launch --console-pty` and inspect the Simulator log for process `goose-mobile`. Launch returned a PID but went back to Home without a DOM record. UIKit logged `_UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption` and required the UIScene life cycle for this SDK. No workaround applied.
- **Pass, installed pilot after Simulator setup.** Repeat [the clean trial](#reproduce-the-trials) with Code blank. Both observer unit tests and build-for-testing passed. On a new Simulator the slide-to-type tutorial covered the keyboard. The first run failed at Phone.swift:57 with UI 65 and after 1 before authentication. Dismiss Continue and Done, reinstall on the disposable Simulator and use a new full mock, run directory and result bundle. The unchanged `GooseTests/testConnectSendReplayAndSwipe` passed in 46.426 s. xcresult reported 1 total, 1 passed, 0 failed, 0 skipped. Before, UI and after all exited 0. Seven sessions over three pages became exactly six. The 17 events included one seed prompt, a certificate load, no delete on Cancel, just the certificate ID deleted at event 14 and a real seed reload last. The original question, prompt and final reply each appeared once. No new negative variants were needed for the OS tutorial.

### Additional installed checks on 26.5

These were directed inspections with screenshots, WebView accessibility snapshots, action logs and mock observations, separate from the counted pilot. Start the same unseeded app with `simctl launch --console-pty`. Attach with `XCUIApplication.activate()` from a temporary copy of the Xcode project. Use field placeholders and labels, character-wise input and Done. Some exploratory taps used observed screen positions. The auxiliary driver needed reattachment after a missing Reconnect button and a keyboard focus failure. Its execution status is not the acceptance criterion. Check the resulting UI and traffic. Build both mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`. Start each binary with the indicated port as its argument. Use independent full loopback mocks, synthetic credentials, `/home/demo` and a separate MOCK_PILOT_LOG per Goose server.

| Exercise | Installed observation |
| --- | --- |
| Goose alone, first send and navigation | **Pass for targeting.** With Code blank and Goose on port 13285, send `slow notool` in the seed. Stop appeared while chunks 1–5 were visible. Open the certificate chat and type a distinct draft during streaming. Only the seed received that prompt. Background and activate retained the certificate draft. On the seed, scroll up and Jump to the latest reached chunk 40. New chat opened blank and its first prompt went once to its own ID. Stop returned to Send after six chunks. Reopening showed the stopped history. This log does not count cancellation frames. |
| Existing chat drafts | **Fail.** Type `retain123` in the stopped chat, dismiss the keyboard, go Back and reopen the same row. The text remains. Go Back, open the seed, return to the list and reopen the stopped chat. The composer is empty. Also lost the certificate draft after visiting the seed. No accidental send. [switch_chat_draft](https://github.com/PhillipChaffee/goose-phone-app/blob/66861b7289fceeb01eacce85cf612c021c2d9a42/src/state.rs#L2153) saves only entries already in draft_sessions and otherwise defaults to empty. Reproduce with two existing chats. Prepared unsent sessions have a different lifetime. |
| Recipe and Skill | **Pass.** Open code-review, Use this skill, edit the invocation. Run Daily standup from Recipes and edit the prepared prompt. Each accepted added text, neither sent a prompt. Opened the repeat picker and saved a mock schedule. Inspected scheduler swipe and Kill confirmations, cancelled both. No real jobs or extensions changed. |
| Permission interruption and account choice | **Pass for notice isolation.** Send ordinary text in the stopped chat, observe the permission sheet, terminate without answering and relaunch with data intact. Settings retained account 1 and URL with blank secret. Re-enter the key and open the same row. A notice replaced the live decision. No new prompt or sign of an automatic grant. Select New account on the same server and reconnect. Account 2 saw the server history without the notice. After visiting another server, explicitly select account 1 and reconnect. Its notice returned. The observer logs session traffic only. The no-grant wire assertion and expired listener checks remain in the mounted suite. |
| Recovery copy | **Mismatch with the default mock.** The notice says the user's message is above and the reply was discarded. The interrupted text was absent from the reloaded transcript. The full mock parks unanswered turns by default. Repeat with the default mock and compare [the disconnect modes](../../crates/mock-goose-server/src/main.rs#L18) before drawing conclusions about a live server. |
| Failed replacement and server switch | **Pass for the observed path.** A bad synthetic key on a new selection showed authentication failure and removed Disconnect. Valid credentials restored service. Changing the URL to port 13288 cleared the secret and hid the old account choices. Returning offered both saved accounts. Equal session IDs reloaded from the new mock. |
| Partial history | **Pass.** In a disposable mock export, return RPC error -32603 immediately after the first update of the first session/load only. The installed seed showed the incomplete-history notice. Reopen it. Two loads for the same ID, the original question once and the full assistant response, no prompt. |
| Refused prompt | **Pass.** On that mock return -32603 for a prompt containing `refuse`. Send it with one text file. One prompt with two blocks reached the seed. Message refused and Restore unsent message appeared. Restore put the text and one removable file in the composer. No automatic retry. |
| Late model reply | **Pass for this switch.** Delay dispatch of session/set_config_option by 14 seconds in a separate mock task. Choose Claude Opus 5 in the seed, dismiss the sheet, open the certificate chat. Its Claude Sonnet 5 Off control was unchanged before and after the logged release. |
| Keyboard, pickers and display | **Pass for sampled interactions.** The software keyboard opened and Done dismissed it. The composer and Send remained visible. Photo Library added a synthetic PNG. Files added a 28-byte text file from On My iPhone. Removed each individually. Cancelling Files kept the visible draft and sent nothing. Bulk automation dropped one character as in Phase 1. Use character-wise entry for exact values. See [visual checks](visual-reference.md#phase-2a-mac-comparison). |
| Code alone and review marks | **Pass.** Reinstall on the dedicated Simulator. Leave Goose blank and connect only to the Code mock on 14399. Open the waiting chat and Reject. Inspect the separate session, repository and pull request sheets, cancelling deletion and merge. In Give the sidebar a search box, open Diff and Mark all. Account 1 showed 2 of 2. Select New account on the same URL, re-enter the password and reopen the same diff. Account 2 showed 0 of 2. Selecting account 1 restored 2 of 2. Terminate and launch, re-enter the password for the restored selection and verify 2 of 2 again. Changing to the independent manager on 14400 cleared the password and showed 0 of 2. |

**What the installed runs do not prove.** The identical Code fixtures cannot distinguish two different cached histories. Reused IDs with divergent cached data, stale permission callbacks, holding a Stop across a later turn, delayed creation, concurrent first sends, unacknowledged delivery and picker completion after a switch remain mounted or protocol tests. The Mac workspace rerun exercised the same cases as the Linux checks, including 175 behavior tests. Only the installed cases above count as native observations. Full real-device accessibility, multiline entry, network switching, all attachment limits, permission replacement races and real background suspension were not verified here.

### Intermittent Mac assertion

`cargo check --locked -p goose-acp-client --examples` passed. The first `cargo test --locked --workspace` stopped at [stop.rs:40](../../tests/behavior/cross_feature/permissions/stop.rs#L40). The unchanged workspace rerun passed 1,615 with zero failures or ignores. Preserve both results.

```bash
for i in {1..20}; do
  cargo test --locked -p goose-mobile --bin goose-mobile -- --exact \
    behavior::cross_feature::permissions::stop::completed_stop_cannot_cancel_a_later_turn_in_the_same_chat
done
```

**Flaky, 4 failures in 20.** The stale Stop checks passed. After the later turn ended, the test expected a cancelled response to permission 9 and immediately saw an empty list. In a disposable export, save the original `app.stop_traffic()` before the final assertion. If empty, call `app.round_trip()` once and log the next observation, still asserting on the first. Forty Cargo repeats passed. In 250 direct repeats of the resulting test binary, all 14 initially empty reads had exactly the expected cancellation at the second observation. This points to test timing. [Journey::reply](../../tests/support/replies.rs#L103) waits for a queued reply and one round trip. That does not establish when the mounted completion handler's outbound cancellation reached the mock. Review a bounded wait for receipt while preserving the exact count and earlier negative assertions. No production or tracked test changes were made.

### Signed device and live services

| Check | Status and next evidence |
| --- | --- |
| Signed iPhone | **Unrun.** Unlike the previous Mac check, `xcrun devicectl list devices` exposed only simulated devices. No signing, installation or data change on the physical phone. Preserve the existing production bundle. Repeat in a separately provisioned development install with a matching runner and private access to the fixtures. Include camera, access denial, hardware keyboard and scrolling behavior, VoiceOver focus and activation, accessibility sizes, background suspension, process death and Wi-Fi to cellular recovery. |
| LIVE-01 | **Unrun.** No dedicated private endpoint, test credentials, working directory or known test chat supplied to this environment. Authenticate and initialize ACP, list and open the known chat without sending. |
| LIVE-02 | **Unrun.** No isolated live conversation with confirmed model budget. On that route send one short tool-free prompt, observe the stream, terminate, reopen and verify a single complete exchange from history. |
| LIVE-03 | **Unrun.** Requires the LIVE-02 exchange. Background or disconnect and reopen on the same server. Verify recovery without resubmission. |

No private traffic or model usage. Server version, model and network measurements are unavailable. Android and the separate Accessibility Inspector GUI check remain open.

### Phase 2A follow-up from Linux

The Mac results above describe `66861b7`. The corrective work starts from the documentation commit `b0a6021`. The following checks use synthetic inputs and loopback mocks only.

**Stop timing.** The original assertion passed 100 direct repeats here. Delaying the mounted completion handler after queueing the prompt reply made the first observation empty in three of three trials. Even a same-socket round trip could finish while the handler was still waiting to run. This explains how all 14 early Mac reads could recover on a second observation without making a second read a reliable fix.

The [test](../../tests/behavior/cross_feature/permissions/stop.rs) now reserves the mock response before completion, pumps the mounted app until receipt with the existing five-second bound, then sends a round trip to check traffic queued behind the reply. It still checks both earlier empty observations and the complete ordered traffic, including exactly one cancellation for numeric request 9 and no session cancellation. The revised case passed 100 direct repeats. Temporary controls failed for a missing response, string ID `"9"`, a duplicate response and an extra session cancellation. The last two were queued after receipt. No production Stop behavior changed.

**Permission replay.** Build `mock-goose-server` and the ACP examples separately. In each of two isolated full mocks, run `perm_loss <url> <mock-secret> ask`, wait for `PARKED`, terminate just that example, then run `perm_loss <url> <mock-secret> inspect <session-id>` on the same server. With default park behavior, history loaded without replaying the prompt. With `MOCK_DIE_ON_CLOSE=abort`, history replayed one user message. Neither replay established the tool outcome. The mounted [notice checks](../../tests/behavior/cross_feature/permissions/notice.rs) cover both transcripts and unknown delivery during a write. Dismissal sends nothing.

### Repeat on the corrected Mac build

1. Use a clean build, a fresh output directory and a dedicated iOS 26.5 Simulator. Repeat the [installed pilot](#reproduce-the-trials) unchanged, requiring one pass, zero skips and both independent observers. Run the workspace and the [20 exact repeats](#intermittent-mac-assertion) again. Build and launch the development desktop shell.
2. Follow the [additional installed checks](#additional-installed-checks-on-265). Type character by character. In two **existing** chats, put `retain123` and `a.txt` in A and `draft B` and `b.txt` in B. Alternate twice through the list and edit both. Each chat must show just its own text and file with no prompt sent. Check file-only input, clearing, sending once and returning to an empty composer. Repeat with a refused message and an independent draft. Restore must keep each caption with its files.
3. Interrupt an unanswered mock permission in both modes above. On relaunch, compare the list and transcript to actual replay. Require an accurate local interruption notice, a separate uncertain-delivery message for an interrupted write when reproducible, and no grant or resend on Dismiss. Repeat [the visual checks](visual-reference.md#phase-2a-layout-follow-up) in both shells.
4. Keep the known iOS 27.2 UIScene issue separate for owner review. Preserve the existing physical installation. Record [signed-device and LIVE-01 through LIVE-03 results](#signed-device-and-live-services) individually when available. Android, Accessibility Inspector and the digest-pinned visual comparison are still open.

### Phase 2A installed rerun at f87059e

[Mac report for phase-2a-f87059e-01](mac-verification-results.md#phase-2a-f87059e-01) · Tested `f87059e7c4838986aec54e6376d6811da4c6f48e` on iOS 26.5. All 1,630 workspace tests passed on the first run and the exact Stop check passed 20/20. Both mocks built. The ACP examples and two observer tests passed. The iPhone compilation target passed with the existing lint warnings. The development desktop shell launched. The unchanged installed pilot passed once with zero skips and both observers. Only the certificate chat was deleted.

The separate installed checks reproduced neither lost drafts nor misdirected attachments. Refusal, Restore and a single successful send preserved the other chat. Default park and abort replay differed as expected. Neither notice predicted the tool outcome, and dismissal sent no answer. Interrupted write coverage remains mounted only. See the report for the limits of the Code cache comparison and other directed checks. The [fresh gallery findings](visual-reference.md#phase-2a-fenced-code-and-session-settings) held sign-off.

### Named chat Back control

The [chat header](../../src/views/chat.rs) now names the icon button **Back to Chats**. The [mounted regression](../../tests/behavior/goose/navigation.rs) found the button but failed to find the name before the fix. Tapping it by name must return to the original list. The [Swift driver](../../tests/ios/Driver/Phone.swift) now requires exactly one banner button with that exact name, taps it and waits for Search messages. The case, gesture sequence and two independent observers are unchanged. A blank label must no longer match.

Repeat the [clean trial](#reproduce-the-trials) on a fresh iOS 26.5 Simulator with the driver from the tested revision. Verify both returns to Chats. In a separate disposable driver copy substitute a nonexistent name and confirm failure at the unique-button assertion. Keep this negative control separate from the counted pass. Do not change the shared scheme, weaken a selector or retry a failed trial as a clean pass. Check the [scroll and label interactions](visual-reference.md#phase-2a-fenced-code-and-session-settings) against the installed app as well.

Signed-device keyboard, touch, VoiceOver and background checks, LIVE-01, LIVE-02, LIVE-03, Android, Accessibility Inspector and digest-pinned Linux verification remain open. The iOS 27.2 UIScene launch issue stays separate for owner review.

### Phase 2A installed rerun at a6c9dc7

[Report e69a583](mac-verification-results.md#phase-2a-a6c9dc7-02) covers a fresh iOS 26.5 Simulator and the development desktop. All 1,632 workspace tests passed on the first run, including 189 behavior cases. The ACP examples, both observer tests and iOS compilation passed with the existing two lint warnings on the iOS target. The desktop shell built and launched.

The first pilot stopped at Phone.swift line 57 when the slide-to-type tutorial prevented keyboard dismissal. Before, UI and after returned 0, 65 and 1. The separate wrong-name trial found zero matching buttons at line 129. Reinstalling with the original driver passed one test with no skips and both observers across 17 events. Both named returns to Chats worked.

**Before counting the next pilot**, use a separate setup launch on the disposable Simulator to handle the first-use keyboard tutorial when present. Confirm Done dismisses the keyboard, then reinstall the same unseeded bundle with a new mock, output path and result bundle for the [clean trial](#reproduce-the-trials). Preserve any first failure and any retry separately. Keep the original driver and assertions.

The command scrolled about 12 points horizontally while a vertical drag moved the transcript about 105 points. Goose and Code displayed full settings values at maximum text size. The small-screen Goose search selected Beta with one request. The Code effort heading shortened, but its values remained readable. The three stock Code models did not exercise search. Keep that limitation separate from the [two audit findings](visual-reference.md#timestamp-contrast-and-code-output).

### Phase 2A installed rerun at 08e0d8c

[Report 3fc3e0c](mac-verification-results.md#phase-2a-08e0d8c-03) verified the target on iOS 26.5. Separate keyboard setup followed by a clean reinstall yielded one first-attempt pilot pass with zero skips and all three statuses zero across 17 events. The isolated wrong-name trial failed the unique-button check as intended. The iOS build retained two lint warnings. The development desktop launched. Both observer tests, the ACP examples and the full workspace passed.

The [fresh comparison](visual-reference.md#timestamp-contrast-and-code-output) cleared the Phase 2A hold. The [Code keyboard case](visual-reference.md#code-keyboard-case-for-ios-02) reproduced separately. Keep [signed-device and private service checks](#signed-device-and-live-services) open. No change to the iOS 27.2 UIScene owner review.

## Phase 2B installed keyboard rerun at c64c557

[Mac report phase-2b-c64c557-01](mac-verification-results.md#phase-2b-c64c557-01) used iOS 26.5 and Xcode 27.2. The iPhone 17 pilot passed on the first counted run with both observers and zero skips. Across iPhone 17 and SE, 24 keyboard cases at normal and maximum text passed with one prompt per Send. On SE at maximum text, scrolling to the file moved Send out of view. Check this and Jump beside actions on hardware. All 1,632 workspace tests passed, the iOS target and Simulator built with two unfulfilled dead_code expectations in src/nav.rs, and the development desktop launched. Expanded visual review remains open. No signed device, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver or digest-pinned Linux evidence was added. Leave iOS 27.2 UIScene compatibility for separate owner review.

## Phase 2B native suite at a34d313

[Mac report phase-2b-a34d313-02](mac-verification-results.md#phase-2b-a34d313-02) put sign-off on hold. Xcode 27.2 rejected two XCTest wait labels. None of the nine checked-in selections ran. The workspace passed 1,665 tests including 208 behavior cases. Both shells built and the development desktop launched. The standalone selector was absent on that revision. Commit `87a8388` subsequently added it and the exact Linux selector passed.

In a disposable copy with only the labels fixed, the pilot passed with both observers and zero skips. Two of eight independent cases passed on SE, covering approval recovery and Goose with unreachable Code. Further diagnostics observed 24/24 Code sends, 8/8 isolated Stops, picker cancellation and removal, one permission request across two loads and no reply. Full streaming failed in all eight combinations. Require a clean positive and a forced-follow failure on the same setup. Repeat the refresh sequence through the second successful pull. Retain native bounds separately from unavailable Web Inspector viewport measurements.

Both synthetic creation forms retained selection after 503 and accepted one rapid submission. Switching preserved history. Confirmed deletion targeted one workspace per action on the phone list and both menus. Desktop has no corresponding list control. Preserve the [hardware and private gaps](#signed-device-and-live-services) and separate iOS 27.2 UIScene review.

## Phase 2B native suite at 1b7bb8a

[Third report](mac-verification-results.md#phase-2b-1b7bb8a-03) confirms all nine methods compiled and the pilot passed with 17 events. The standalone credential test passed. All seven drawer headings, refresh recovery, approval restart, Goose with unavailable Code and 16 independent text-only Code sends passed their checks. The drawer method then failed on a clipped Rename frame. Files lost a live query index. A snapshot diagnostic passed eight file sends. SE Large showed Jump before read-back in both themes. The other six combinations reached Stop but missed keyboard-up Jump. Only a diagnostic copy passed the full positive and rejected forced follow on the same setup.

On the development desktop, a delayed send stayed on its original route, two review marks survived reconnect and the refused create retained the draft. The retry produced one workspace and one prompt. Preserve the hardware, private service and iOS 27.2 gaps. No modified diagnostic counts toward suite sign-off.

### Linux follow-up for the third native trial

At `9881dd0` the driver takes one Files snapshot per poll, checks both clipped swipe targets on the correct row and uses an exposed transcript drag with a visible numbered anchor. The pilot and fixtures are unchanged. Native verification remains open.

The [resize regression](../../scripts/tests/chat-follow.js) reproduced a 354 px gap after a pending automatic scroll and a second ordering that pulled a reader back to the latest line. Both event orders now preserve follow and read-back through another chunk. A disposable forced-follow variant failed both reader checks. This establishes a browser race. Confirm the SE symptom independently. All 1,713 workspace tests including 252 behavior cases, strict Clippy, formatting, placement, 68 browser tests, scroll measurements and the [gallery comparisons](visual-reference.md#desktop-code-creation-notices) passed. No gallery or allowance changes were used to resolve the findings.

## Phase 2B native suite at 2777262

[Mac trial 04](mac-verification-results.md#phase-2b-2777262-04) cleared the drawer and Files failures. Approval recovery passed again. Each of the 24 independent Code sends reached the intended session once. Both 17 Large tests reached Stop but missed the last line after keyboard-up Jump. Five trials lost follow before the first gesture. SE Accessibility XXXL light failed on an invalid activation point for a visible label. The disposable forced-follow build failed during read-back. Require a clean full positive on the same setup.

Separate instrumented trials recorded a 34 px gap after Jump, a 78 px gap after Send and a 588 px gap at maximum text. A side rail sat left of the SE transcript with the keyboard open. No stock Web Inspector trace was available. The Linux regression models the retained intermediate offset during keyboard dismissal. It checks both late content and a deliberate scroll away from the bottom. Verify the original Send from history without a compensating Jump. Keep signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and digest-pinned Linux open. Leave iOS 27.2 UIScene compatibility for owner review.

At `fbbe335`, Linux passed 1,713 tests including 252 behavior cases, strict Clippy, formatting, test placement, all 75 browser tests, scroll measurements and the original two-theme audit. Before the fix the three modeled offsets left the latest line below the transcript. A later layout change after resize also left a 34 px gap. All ten follow cases pass, and bypassing the read-back guard in a disposable copy still fails both forced-follow controls. Swift syntax and recorded geometry were checked separately. Xcode and installed behavior require a new Mac trial.

## Phase 2B native suite at f0fbbd4

[Mac trial 05](mac-verification-results.md#phase-2b-f0fbbd4-05) tested `f0fbbd42e23e5109a875bfc07025cc0cc2a38df0`. All 24 standalone Code trials passed. The combined streaming method failed on all eight configurations. Traces show loss of follow within 17–43 ms of Send, a persistent 34 px gap after keyboard dismissal, and post-Stop drags leaving only 35 px of separation on SE. The forced-follow control failed on the first history drag as intended. Repeat from history through the retained draft and file upload. Signed iPhone, LIVE-01 through LIVE-03, Android, Accessibility Inspector, VoiceOver and pinned Linux remain open. iOS 27.2 UIScene needs separate owner review.

At `a197eb3` the browser reproduced the 34 px Jump gap with follow still enabled and a 167 px Send gap with follow disabled. The transient 4 px contraction is a model inferred from the SE geometry. The underlying native event order is unconfirmed. Both 100 px read-back controls passed before the fix. At `0c79ca3` all 15 follow checks passed, including a 49 px final distance that must remain in read-back. The nine-suite run passed 79 cases before adding that boundary case. The scroll measurement passed. All 1,713 Rust cases including 252 behavior tests passed with unchanged discovery, formatting, strict Clippy and placement. The post-Stop Swift drag now measures paragraph movement. See the next entry for the native result.

## Phase 2B native suite at 0c79ca3

[Trial 06](mac-verification-results.md#phase-2b-0c79ca3-06) failed on iOS 26.5. All 1,713 Mac workspace tests, both builds, the unchanged pilot with both observers and all 24 standalone Code trials passed. The combined streaming method passed on all four iPhone 17 configurations. The matched forced-follow control failed on the first history drag as intended.

Repeat only `MobileTests/testKeyboardAndFollow` on SE Large and Accessibility XXXL during debugging. Large showed a hittable Jump despite zero opacity and a visible latest line. With maximum text the two pans from (302, 30) left the paragraph unmoved in the 151 pt transcript beside the rail. Keep the >48 pt threshold, keyboard checks, retained draft and exact Code send. Full sign-off remains open.

### SE diagnostics after trial 06

The role query for Jump still found a button after refocus at 375 × 667 with the keyboard viewport at 339 px in both themes. Hiding Jump at the end of its fade removed it from the role query. Scrolling back restored it. All 67 related browser tests and both scroll measurement themes passed.

At maximum text size the earlier pan started 10 pt below the transcript top. The revised keyboard-up gesture starts in the center column one third down the inset transcript. In the 151 pt sample this moves the origin from (302, 30) to approximately (239, 74). A Chromium touch diagnostic moved content from both origins and failed to move it from the rail. The original WebKit failure remains unexplained. Require actual displacement above 48 pt and the original end-to-end assertions on Simulator.

## Phase 2B SE and replay at 639d2d4

[Trial 07](mac-verification-results.md#phase-2b-639d2d4-07) passed both Large themes and Accessibility XXXL dark. In light mode at maximum size, Line 11 started at y=764 outside the visible y=136–447 after Done. A separate diagnostic passed, including a 260 pt keyboard-up drag. The matched Large light forced-follow control failed at the first history drag as expected. The previous Jump and drag failures did not recur in completed paths. No full sign-off run was attempted.

Xcode enumerated nine functional cases and one performance case. The 17 Large light Simulator replay passed with one additional seed load, no load on reopen and no prompts. Removing seed_m1 failed on the missing answer despite visible question, tool and ready state. Restoration passed. Tied accessibility samples leave visible render order unverified. Signed measurements remain open.

## Phase 2B SE trace at 3c370fe

[Trial 08](mac-verification-results.md#phase-2b-3c370fe-08) isolated the failure on the iOS 26.5 SE, Accessibility XXXL light. The unchanged first pass completed both Jumps, Stop at Line 26, the retained draft and one exact Code upload. The instrumented run failed before a history drag. After Done the transcript widened and the resize callback settled at 3154/3653/499 (top, scroll height, client height). The stored pin still referred to 4141/151. Line 8 added 95 px before scroll delivery. With no reader movement, the listener disabled follow and the Jump slot increased the gap to 147 px. The matched forced-follow control caught the first history drag. Each run recorded one load and two prompts, zero skips. The instrumented sample establishes event order only. The later fix in `172a087` still needs native verification.

## Phase 2B SE follow at d34da19

[Trial 09](mac-verification-results.md#phase-2b-d34da19-09) passed the first clean attempt on SE Accessibility XXXL light and three instrumented repetitions. In the second probe, Line 8 arrived after the width change from 273 to 375 points and before scroll. Follow stayed active across the 95 point gap and the transcript advanced to show Line 8. Both Goose observers agreed on one load and two prompts per positive. Code received the exact caption and 24 bytes once per positive. Forced follow removed Jump during the deliberate pan and failed correctly. The full installed matrix, pilot, gallery and desktop were outside the request.

## Phase 2B installed gate at 0b203fb, 2026-12-20

**Passed on iOS 26.5 Simulator.** [Trial 13](mac-verification-results.md#phase-2b-0b203fb-13) passed the separate pilot with both observers and all 36 independent first attempts with zero retries or skips. The Mac switched to battery during case 18. After a pause, the user approved continuing on battery. The team renewed the sleep assertion and rechecked both fixtures before case 19. Neither window recorded sleep.

Four standalone cases covered drawer and refresh, picker cancellation, approval recovery and Goose with unreachable Code. The other 32 covered iPhone 17 and SE (third generation), Large and Accessibility XXXL, light and dark. All eight streaming cases preserved read-back, used both Jumps and retained the draft. Each Stop produced one matching cancellation and no later chunks. Each Code case sent once and all 16 uploads matched the 24-byte fixture. The separate forced-follow control failed as expected on SE Accessibility XXXL light.

[Trial 12](mac-verification-results.md#phase-2b-0b203fb-12) at the same revision passed the pilot and 27/36 first attempts. Nine timeouts during Mac sleep and wake cycles passed on retry and remain first-attempt failures. The iOS target check, Simulator build, fast desktop launch and 1,726 workspace tests passed. Xcode discovered nine functional and six performance methods. No Phase 3 measurements were taken.

At the original checkpoint, signed iPhone, LIVE-01 through LIVE-03, Android, VoiceOver, Accessibility Inspector and the pinned Linux run remained open. Later checks are recorded below and in the [visual comparison](visual-reference.md#completed-pinned-comparisons).

## iOS 27.2 release check

The [first launch on iOS 27.2](mac-verification-results.md#phase-10-a154aaa-32) **failed** before Settings opened. Both releases of iOS used the same executable from `a154aaa`. That rules out a different build as the reason for the different results. UIKit stopped the app because it lacked the required scene lifecycle. The owner approved fixing this for release while retaining Android’s existing window code.

The release candidate uses a single iOS scene. The app’s window library supplies its delegate at runtime. The app keeps the same window when the user goes Home. If iOS discards it and later requests a new one in the same process, the app creates a fresh view. The checks on candidate `b675fb7` keep that case separate from returning to a live window. Full measurements still use iOS 26.5 to match the original reference.

**Passed on `b675fb7`.** [Request 33](mac-verification-results.md#phase-10-b675fb7-33) installed debug and optimized builds. Both opened disconnected Settings and returned to Recipes in the original process. The debug probe sampled the app state immediately after the Home screen appeared. Its assertion failed. The worker verified the original app was in the background, resumed it and exercised the remaining controls. The optimized probe waited for the app’s own transition and passed in one run. The Simulator cannot separately force a scene discard without ending the process.

The [upstream objc2 fix](https://github.com/madsmtm/objc2/pull/862) addresses a separate object lifetime risk in optimized Apple builds. The release revision `c004dd9` updates only the version and checksum in the lockfile. After normalizing the two checkout roots, `cargo tree --locked --workspace --target TARGET -e normal,build,dev,features --prefix depth` produced identical Linux and Android ARM64 output. On the iOS device and Simulator targets, the only difference was objc2 0.6.4 to 0.6.5. Both new executables were checked independently.

**Release builds passed.** [Request 34](mac-verification-results.md#phase-10-c004dd9-34) checked the locked iPhoneOS SDK build and both fresh iOS 27.2 Simulator installations at `c004dd9`. Debug and optimized builds opened disconnected Settings, exposed all seven destinations, opened Recipes, went Home, restored Recipes in the same process and navigated back to Settings. The Mac verified each installed executable against its build. This covers ordinary background and foreground transitions. A forced scene discard with the process still alive remains unverified.

**Corrected layout passed.** [Requests 36 and 37](mac-verification-results.md#phase-10-576ae0c-37) verified the locked SDK check and new debug and optimized builds from `576ae0c` on iOS 27.2. Each cold launch opened Settings, all seven destinations were hittable and Recipes survived Home and return in the same process. A scratch harness initially omitted its fixture and stopped before any test or app launch. Restoring the checked-in resource let both checks run. The same debug executable supplied the iOS 26.5 [release matrix](performance.md#release-simulator-comparison) and [installed touch checks](visual-reference.md#list-controls-at-large-text).

[The app entry point](../../src/main.rs) selects the [single-scene launch code](../../src/ios.rs) only on iOS. Dioxus 0.7 asks for Tao 0.34 on both phones. The [local adapter](../../platform/tao/Cargo.toml) selects Tao 0.37.3 with scene support on iOS. Android keeps the original 0.34.8 source revision and 0.1.4 JNI macro for Wry’s existing activity callbacks. Revisit the adapter when the upstream renderer supports both target interfaces directly.

## Android release check

The [initial Android packages](mobile-targets.md#android-release-verification) used the same app source and stylesheet as [the corrected iOS candidate](https://github.com/PhillipChaffee/goose-phone-app/commit/576ae0c996e2527badbacaae19771e01b919287a). The locked ARM64 target check passed. Both ARM64 packages use the same optimized native library. Only the debug package is signed. The unsigned release APK is for inspection and still needs distribution signing. These API 34 builds have 4 KiB native alignment. Compatibility with 16 KiB devices and store acceptance remain unverified.

The [emulator work](mobile-targets.md#emulator-build-and-startup) uses a separate x86_64 debug APK and an Android 14 software emulator. Keep ARM64 build evidence distinct from interactive behavior.

The initial install of `6120710` succeeded, then [startup failed](mobile-targets.md#android-startup-failure) before Settings. No chat or connection ran. The [storage correction](mobile-targets.md#android-storage-correction) at `eb088ee` passed both `cargo check --locked -p goose-mobile --target aarch64-linux-android` and `cargo clippy --locked -p goose-mobile --target aarch64-linux-android -- -D warnings`. Both commands used the offline cache.

The corrected build passed [ARM64 packaging](mobile-targets.md#corrected-android-packages) and installation on the x86_64 guest. The emulator created the app’s private directory. The [WebView comparison](mobile-targets.md#android-webview-diagnosis) reproduced the next failure in Android’s built-in browser tester. The same tester failed on inline text after changing the WebView version, graphics backend and emulated CPU. The cause of the renderer crash is unknown. No Goose request reached the mock. The [Android chat check](mobile-targets.md#android-chat-check) remains blocked.
