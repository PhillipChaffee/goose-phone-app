# Mobile builds

Use the pinned Rust toolchain and Dioxus CLI 0.7.10. On a Mac, follow the [iOS checks](platforms.md). On Linux the refactor used JDK 21, Android SDK and Build Tools 34, NDK r27d and Gradle 9.1.0. Set `ANDROID_NDK_HOME` to the NDK directory.

```sh
rustup target add aarch64-linux-android
export PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"
export CC_aarch64_linux_android=aarch64-linux-android24-clang
export AR_aarch64_linux_android=llvm-ar
cargo check --locked -p goose-mobile --target aarch64-linux-android
dx --frozen build --android --target aarch64-linux-android --release
```

## Dioxus CLI probes

Keep the empty `desktop` feature in [Cargo.toml](../../Cargo.toml). Dioxus 0.7.10 uses it to discover the default target. Removing the feature prevented an untargeted `dx check` from detecting the target triple. Host builds run tests and mocks without a desktop interface. [Original CLI probes](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/mobile-targets.md#dioxus-cli-probes)

## Android release verification

### Android storage correction

On a fresh install without a home directory, the app initially stopped before Settings. [Android startup](../../src/android.rs) now reuses a previous application directory when present. Otherwise it uses the Activity’s `getNoBackupFilesDir()` so new account files stay outside system backups. On `eb088ee` the ARM64 check and Clippy passed. The emulator created `no_backup/goose-mobile` without setting a home directory.

### Corrected Android packages

The optimized debug-signed build and unsigned release APK contained the same ARM64 library. The release package declared minimum API 24 and target API 34. Its library used 4 KiB alignment. Distribution signing, store acceptance and 16 KiB compatibility remain unverified. [Package details and checksums](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/mobile-targets.md#corrected-android-packages)

### Android WebView diagnosis

The Android 14 software emulator stopped after loading WebView. Android’s own browser tester reproduced the renderer crash with a local text page and with inline text that used no network. Both WebView 113 and 124 failed. The mock received no requests. The failure can occur independently of Goose on this emulator. The underlying cause is still unknown. [Control runs](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/mobile-targets.md#android-webview-diagnosis)

### Android chat check

Use a disposable emulator with a working WebView. This check is still open.

1. Confirm that Android’s own WebView can display a local text page. Use a debug build of the app with the matching architecture and a fresh install.
2. Start the [local Goose mock](../../README.md#try-both-backends-with-local-mocks). Open Settings through the drawer and use the mock address, synthetic secret and working directory. Leave Code disconnected.
3. Connect, open the seeded chat, send one short prompt and check for one prompt at the mock and a completed reply on screen.
4. Close and reopen the app. Confirm the saved address and working directory appear and the credential remains empty.
