# Phase 0 platform checks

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

## Repeating the open checks

Run from a checkout of the reviewed source with its existing `Cargo.lock`. Record the Xcode, simulator and device SDK versions and build versions, Android SDK API level and NDK revision, `dx --version` and the Rust toolchain. Use a dedicated simulator or emulator and omit device identifiers, signing material, local paths and raw logs from Git. [Phase 0 platform checklist](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#task-3-prove-the-mobile-build-and-record-platform-checks)

1. On the Mac, use `xcrun simctl list devices available` to select an empty dedicated simulator and set `UDID` locally. Check the app container before installation and after `dx serve --desktop --profile fast`. It should be absent both times. Run the locked iOS check, launch `dx serve --ios` on the simulator, and check the container again. Require the installed container, the mobile drawer and Settings showing the disconnected state. Repeat the shell observation on the signed iPhone.
2. On the Android runner, run the locked check with the NDK configured and `aarch64-linux-android` installed. Start `cargo run --locked -p mock-goose-server -- 3285` in its own terminal. With a single dedicated ARM64 emulator attached, run `adb reverse tcp:3285 tcp:3285`, then `dx serve --android`. Open the mobile drawer and Settings, use `http://127.0.0.1:3285` with the mock's synthetic `mock-secret`, connect, open **Seeded example chat** and send `notool` once. Record the resulting reply. The [Dioxus configuration](../../Dioxus.toml) sets Android's minimum SDK to 24.
3. On a desktop runner with `dx` installed, run the fast-profile command and record the rendered desktop shell separately.

## Installed iOS pilot (IOS-01, CORE-03)

**Unrun on Simulator and signed iPhone.** The Linux runner has no Xcode, Simulator, Accessibility Inspector or device SDK. The UI target and shared scheme need a Mac build and one named test result. Verify the WebView exposes the chat main element with identifier `chat-scroll` and static message descendants, the input placeholders, static row titles, the Send title, the final Markdown suffix and the confirmation heading. In particular, the chat back chevron has an aria-hidden icon and no title. The driver requires a unique unnamed button. Check that only the exposed Delete is hittable. Record any inaccessible control as a gap and fix its label separately before repeating the pilot.

**Rendered message roles need a manual check.** After reopening the survivor, verify that “What files are in my project?” and `notool` each appear once as user messages. Check that the paragraph ending “else you'd like me to look at?” appears once in the new assistant reply, outside tool cards. Record the result separately. The reference app distinguishes bubble roles with CSS classes and provides no corresponding accessibility label. XCUITest checks visible text within the transcript. The after observer independently loads the seeded session and checks the user and agent chunks in memory. ACP roles cannot establish how the app styled or classified those bubbles on screen.

Use a clean dedicated Simulator, a reference mobile build without development seeds, Code unset, and a fresh absolute `RUN_DIR` outside Git. In a separate terminal with the same directory, start a fresh full mock for each trial with `MOCK_PILOT_LOG="$RUN_DIR/events.jsonl" cargo run --locked -p mock-goose-server -- 3285`. Keep other clients off this server. The observer requires three initial pages, one connect list, one list per return to Chats, and two requests per explicit refresh. A refresh searches for a single absent digit, waits for the matching empty result, clears it and waits for **Load more** to return. The pre-swipe and post-cancel results use different digits.

```bash
(
  : "${UDID:?Set the dedicated Simulator UDID}" \
    "${APP_BUNDLE:?Set the reference .app path}" \
    "${RUN_DIR:?Set a fresh absolute run directory}"
  [[ -d "$APP_BUNDLE" && "$RUN_DIR" == /* && -d "$RUN_DIR" ]] &&
  xcrun simctl install "$UDID" "$APP_BUNDLE" &&
  cargo run --locked -p mock-goose-server --example ios_sessions -- before "$RUN_DIR" &&
  xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
    -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
    -only-testing:GooseUITests/GooseTests/testConnectSendReplayAndSwipe \
    -resultBundlePath "$RUN_DIR/Pilot.xcresult" &&
  cargo run --locked -p mock-goose-server --example ios_sessions -- after "$RUN_DIR"
)
```

Require exactly one named test pass and both observers to succeed. Repeat on disposable mock copies that acknowledge deletion without removal and that remove the seeded survivor instead. Both must fail. Restore the reference and repeat with clean data. Keep raw results local. For a signed device, configure the local test runner's `PILOT_MOCK_URL` with an authenticated private route to the same isolated mock. Use only the synthetic secret. Keep signing and routing details outside the shared scheme.

Linux ACP-only controls used a disposable observer on loopback port 13285 while 3285 was occupied. The clean sequence passed, an early delete failed, both broken mocks failed and the restored mock passed. These checks leave the installed app, gestures and Swift compilation **Unrun**.
