# Phase 9 boundary smoke

Request ID: phase-9-a154aaa-31
Commit: a154aaa1298e35273eaf8ad0be0601a2ae3490f0

Run the [two-method boundary smoke](device.md#phase-boundary-smoke-check) on this detached revision. Run the locked iOS SDK compilation check. Build the unseeded debug Simulator app once. Use a disposable English iPhone 17 on iOS 26.5, Large text, light appearance and the software keyboard.

1. Start only the loopback Goose mock. Run `IndependentBackendTests/testGooseWithUnreachableCode` once. Tap the visible chat title, send one prompt and verify the completed reply.
2. Reinstall the same executable and start only the loopback Code mock. Run `IndependentBackendTests/testCodeWithoutGoose` once. Verify the retained draft, keyboard-visible Send and completed reply.

Record both executable digests, first outcomes, failures, skips and setup gaps. Publish a signed, sanitized report in `docs/refactor/mac-verification-results.md` on `refactor/mobile` with the request ID, full tested SHA, SDK result and test counts. Notify the cloud thread on completion or blockage if supported. The full gallery and measurement runs are due at release.
