# Release window compatibility

Request ID: phase-10-b675fb7-33
Commit: b675fb7c168cbeca1bda9580b81d2647f1332df2

The owner approved the iOS 27.2 fix after [the failed launch](mac-verification-results.md#phase-10-a154aaa-32). Fetch only the published candidate ref `refs/heads/refactor/release-mobile-32` from the same GitHub repository. Verify its tip matches the revision above. Work in a clean detached checkout. The signed report still goes to `refactor/mobile`.

1. Check `cargo check --locked -p goose-mobile --target aarch64-apple-ios` and build one unseeded debug Simulator app with Dioxus CLI 0.7.10. The lock now selects Tao 0.37.3 on iOS and pins the original Tao 0.34.8 source tag for Android. Use normal dependency fetching. Verify a clean checkout and unchanged lockfile. Check the built scene manifest, single-window setting, SDK and deployment version. Tao supplies its delegate at runtime.
2. On a fresh disposable headless iPhone 17 running iOS 27.2, install that app. Verify installed and built executable hashes. Launch once with both servers disconnected. Require visible Settings, all seven drawer destinations and responsive controls. Verify Home and foreground return without a blank screen, unintended navigation or a new process. Use only the disposable Simulator. Record any first failure and relevant sanitized evidence. If a safe Simulator action can discard and restore just the scene in the same process, distinguish it from ordinary backgrounding and record the result. Otherwise mark that case unrun.
3. After a debug pass, check cold launch and returning from Home with an unseeded optimized Simulator build on 27.2. Use only the Simulator target and no signing identity or real device. Keep the debug app for the 26.5 release run. No chat checks, gallery or timings yet.
4. Append one signed sanitized result for this ID and full revision to `docs/refactor/mac-verification-results.md` on `refactor/mobile`. Record tool versions, first outcomes and evidence gaps. If a compile fails, report the first specific diagnostics. Keep logs and app bundles local.
