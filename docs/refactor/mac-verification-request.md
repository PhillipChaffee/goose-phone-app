# Phase 6 boundary smoke

Request ID: phase-6-4601157-27
Commit: 4601157b26fa23b86f476111f5bc352888228118

Use the clean detached revision above for the [two-method boundary smoke](device.md#phase-boundary-smoke-check). This candidate separates Goose and Code state and moves connection and reconnect handling. Run the locked iOS SDK compile check and build the unseeded debug Simulator executable once. Use a disposable English iPhone 17 on iOS 26.5, Large text, light appearance and the software keyboard.

1. With only the synthetic Goose mock listening, run `IndependentBackendTests/testGooseWithUnreachableCode` once. Verify the conversation loads, sends one prompt and completes the reply.
2. Reinstall the same executable, start only the synthetic Code mock and run `IndependentBackendTests/testCodeWithoutGoose` once. Verify draft retention, keyboard-visible Send and the completed reply.

Use loopback services. Record first outcomes, any setup gaps and the executable digest on both installs. Append one signed, sanitized report to `docs/refactor/mac-verification-results.md` on `refactor/mobile` with the exact request, revision, SDK result, environment and test counts. A passing smoke has exactly the two assigned methods, zero failures and zero skips. Notify the cloud thread of completion or blockage if supported.
