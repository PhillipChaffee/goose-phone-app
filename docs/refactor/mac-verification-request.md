# Release compatibility on iOS 27.2

Request ID: phase-10-a154aaa-32
Commit: a154aaa1298e35273eaf8ad0be0601a2ae3490f0

Check the [earlier iOS 27.2 launch failure](platforms.md#mac-verification-2026-12-13) on the signed-off app before the release trials. Use a disposable headless iPhone 17 Simulator on iOS 27.2. Reuse the retained unseeded request 31 app if its executable digest matches the signed report. Otherwise use a fresh unseeded debug Simulator build from this clean detached revision. Leave the app disconnected.

1. Record the Xcode, SDK and runtime versions, built executable digest and the presence or absence of the scene manifest and scene delegate in the packaged Info.plist.
2. Install and launch once. Verify that Settings and the seven-destination drawer render. If launch fails, record the first sanitized exception and relevant frames. Preserve the original evidence. Skip the already completed 26.5 chat checks.
3. Report any local permission or tooling requirements for a subsequent full release run, especially checking out a published candidate branch, collecting all gallery states and transferring the two sanitized gallery files for review. Keep this request to the compatibility observation and report only.

Append the normally signed, sanitized report to `docs/refactor/mac-verification-results.md` on `refactor/mobile`. Include this request ID and exact tested revision. Use only the disposable Simulator. Keep raw artifacts local.
