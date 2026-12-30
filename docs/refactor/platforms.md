# Platform checks

## iOS 27.2 release check

The old window setup stopped before Settings on iOS 27.2. The [iOS launcher](../../src/ios.rs) now uses one scene. The [Tao adapter](../../platform/tao/Cargo.toml) selects scene support on iOS and leaves Android on its existing version.

The locked iPhoneOS SDK check passed for `576ae0c`. Both debug and optimized builds opened Settings, exposed all seven destinations and returned to Recipes in the same process after Home. The same debug executable completed the [iOS 26.5 release checks](mac-verification-results.md#phase-10-576ae0c-37). These checks used Simulators and isolated mocks.

## Reproduce the trials

On a Mac with Xcode and the pinned Rust toolchain, install the target with `rustup target add aarch64-apple-ios`. Run `cargo check --locked -p goose-mobile --target aarch64-apple-ios` and `dx build --ios`. Use a clean revision and unseeded build.

Use [fresh mocks and the installed command](device.md#installed-test-command) for the [two smoke cases](device.md#phase-boundary-smoke-check). At release use the [full procedure](performance.md#simulator-reference). The [original pilot instructions](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/platforms.md#reproduce-the-trials) include the original event logs, observer and control setup.

## Android release check

See [mobile builds](mobile-targets.md) for the packages and the [remaining chat check](mobile-targets.md#android-chat-check). The emulator reached private storage creation. Its WebView crashed before the app could display Settings.

## Mac verification, 2026-12-13

The [original Mac record](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/platforms.md#mac-verification-2026-12-13) preserves the early toolchain, platform builds and pilot checks cited in the signed evidence. Use the current commands above for new runs.
