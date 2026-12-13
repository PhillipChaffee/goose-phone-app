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
| Settings and the composer expose placeholders. Row titles, message text and the confirmation heading are static text. Send changes to Stop during the turn. | Use the placeholder and exact label queries. The banner contains one unnamed Back button in chat. The chevron itself has no accessible name. |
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
