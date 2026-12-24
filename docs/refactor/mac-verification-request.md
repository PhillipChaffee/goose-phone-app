# Phase 5 boundary smoke

Request ID: phase-5-68847b5-26
Commit: 68847b54b1e38087af563b13ff30aecbefe5c536

Use this clean detached revision for the [two-method phase boundary smoke](device.md#phase-boundary-smoke-check).
The installed check covers the advisory phase and the newly approved test policy.
Use a single unseeded debug build, a disposable iPhone 17 Simulator on iOS 26.5,
English, Large text, light appearance and the software keyboard.

1. Run `IndependentBackendTests/testGooseWithUnreachableCode` once. Start only
   the synthetic Goose mock. Verify a single completed conversation turn.
2. Reinstall the same executable. Run `IndependentBackendTests/testCodeWithoutGoose`
   once with only the Code mock. Verify the keyboard interaction, send and reply.

Use only synthetic loopback services. Record the original outcomes and local
setup gaps. Append one signed and sanitized report to
`docs/refactor/mac-verification-results.md` on `refactor/mobile`, containing
the request ID, revision, executable digest, environment and executed counts.
A passing boundary has exactly the two assigned methods, zero failures and zero skips.
Message the cloud thread on completion or blockage if supported.
