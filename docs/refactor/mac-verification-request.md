# Phase 4 cleanup milestone

Request ID: phase-4-db90c49-25
Commit: db90c49871e3e7574dd48f1ade8bb928d5ab5d63

Use a clean detached checkout of this revision. Check the iOS SDK target with
`cargo check --locked -p goose-mobile --target aarch64-apple-ios`. Use the SDK
only. Then follow the [phase boundary smoke procedure](device.md#phase-boundary-smoke-check)
with a disposable iPhone 17 Simulator, English, iOS 26.5, Large text, light
appearance, and software keyboard. Use synthetic loopback mocks.

1. Run `IndependentBackendTests/testGooseWithUnreachableCode` once with only
   the Goose mock. Verify one completed answer in the seeded conversation.
2. Reinstall the same build and run `IndependentBackendTests/testCodeWithoutGoose`
   once with only the Code mock. Verify the text-only send and keyboard controls.

Append one signed, sanitized report to `docs/refactor/mac-verification-results.md`
on `refactor/mobile`. Include the request ID, tested commit, SDK result,
environment, original outcomes and any gaps. Preserve the first failure for
diagnosis. A passing smoke has two executed methods and zero failures or skips.
Message the cloud thread when complete or blocked if the local task supports it.
