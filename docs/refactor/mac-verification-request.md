# Phase 8 boundary smoke

Request ID: phase-8-7bc8d80-29
Commit: 7bc8d806ef709c936b4d5ec8c1964e341b7e1daf

Use this detached revision for the [two-method boundary smoke](device.md#phase-boundary-smoke-check). This candidate shares transcript rendering, schedule controls, list rows and the message composer. Record the existing keyboard and Send bounds from the Code smoke as evidence for the shared composer. Run the locked iOS SDK compile check. Build an unseeded debug Simulator executable once and use a disposable English iPhone 17 on iOS 26.5, Large text, light appearance and the software keyboard.

1. Start only the synthetic Goose mock. Run `IndependentBackendTests/testGooseWithUnreachableCode` once and verify the conversation loads, sends one prompt and completes the reply.
2. Reinstall the same executable and start only the synthetic Code mock. Run `IndependentBackendTests/testCodeWithoutGoose` once and verify draft retention, keyboard-visible Send and the completed reply.

Use loopback services. Record the first outcomes, any setup gaps and the executable digest on both installs. Append a signed, sanitized report to `docs/refactor/mac-verification-results.md` on `refactor/mobile` with the request ID, exact revision, SDK result, environment and test counts. A passing smoke has the two assigned methods, zero failures and zero skips. Notify the cloud thread of completion or blockage if supported.
