# Mobile target detection and build checks

[Phase 3, Task 6a](../superpowers/plans/2026-12-12-protected-baselines.md#task-6a-remove-the-desktop-app) requires checking both phone builds before changing Cargo's empty `desktop` feature. The original probes cover CLI selection. The [mobile-only debug APK](#arm64-debug-apk) also passed packaging checks. The [mobile-only iOS build](mac-verification-results.md#phase-3-3803aab-19) passed compilation and all 37 functional journeys. Its eighth image selection failed. Keep the discovery marker unchanged while verifying the corrected candidate.

## Dioxus CLI probes

The probes ran on 2026-12-23 UTC with Dioxus CLI 0.7.10 (`57d6794`) and Rust 1.98.0 on x86_64 Linux. Each copy started from `git archive 6afb6065390a8716429f315bd14ade456b57400c`. Keep the unconditional Dioxus dependency with empty features and the phone dependency with `mobile` enabled. Use the original lockfile with a populated Cargo cache.

```sh
dx --frozen print client-args --ios --target aarch64-apple-ios
dx --frozen --verbose print client-args --android --target aarch64-linux-android --style args
dx --frozen check
```

| Disposable Cargo.toml variant | iOS command features | Android target log features | Untargeted check |
| --- | --- | --- | --- |
| Original | `desktop dioxus/mobile` | `desktop dioxus/mobile` | Reached source checks, failed with 85 findings |
| Remove the root `[features]` table | `dioxus/mobile` | `dioxus/mobile` | Could not automatically detect target triple |
| Also remove the host Dioxus dependency enabling `desktop` | `dioxus/mobile` | `dioxus/mobile` | Could not automatically detect target triple |

All three iOS commands exited 0 and printed the requested device triple. All three Android probes logged the requested triple and Android bundle, then exited 1 with OS error 2. A file trace on the third variant showed a missing Android session directory. In Dioxus CLI 0.7.10, `src/build/request.rs` creates the linker files in `prebuild` and canonicalizes their paths in `cargo_build_env_vars`. The `print` command calls the latter without the former. No complete Android command was printed.

On the third variant, omitting `--target` while retaining the platform flags selected `x86_64-apple-ios` and `x86_64-linux-android` with just `dioxus/mobile`. The same Android print failure followed.

The empty feature affects untargeted discovery. Use explicit phone commands when testing a candidate without it. Keep the marker until the actual builds confirm selection. The host Rust tests and mocks need their own checks after the dependency change.

## Android SDK and build evidence

The initial SDK provided API 35. The original CLI log selected `aarch64-linux-android28-clang` despite `[android].min_sdk = 24` in [Dioxus.toml](../../Dioxus.toml). A fourth disposable copy moved the setting to `android_min_sdk_version = 24` under `[application]`. That probe logged API 24 and `aarch64-linux-android24-clang` before the same print failure. Check the generated manifest and linked binary on an Android build before claiming API 24 compatibility.

For the independent Cargo check, install the Rust `aarch64-linux-android` target and use the Linux NDK r27d toolchain (27.3.13750724, Clang 18.0.4). The downloaded archive matched the Google SDK repository checksum. Use a fresh target directory and the original source.

```sh
export PATH="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"
export CC_aarch64_linux_android=aarch64-linux-android24-clang
export AR_aarch64_linux_android=llvm-ar
CARGO_BUILD_JOBS=2 cargo check --locked -p goose-mobile --target aarch64-linux-android
```

The locked check passed on the original source and again without the marker and host renderer in a disposable copy. Both emitted two unfulfilled lint expectations in `src/nav.rs`. Settings used the desktop plane lookup and the root action for Code after a successful Code-only account change. With Settings opening the Code destination directly and the stale root-action expectation removed, the same check passed without warnings on the updated source. At that checkpoint the shipping marker and host dependency were unchanged.

At this checkpoint the runner lacked an emulator and KVM. No app was installed and no signed measurement or baseline changed. See the later [release verification](#android-release-verification).

## Renderer-free host

The mobile dependency is target-specific. Host tests enable serialized HTML events directly through the Dioxus HTML development dependency. Removing the host renderer initially exposed nine unresolved import sites for synthetic mouse, keyboard, focus and form events. No host UI implementation is needed for event dispatch. The Linux normal and development dependency tree contains no Dioxus desktop renderer, Wry, Tao or GTK. The mobile renderer still uses the underlying Dioxus WebView implementation on phone targets.

The empty marker remains for Dioxus CLI 0.7.10. With the reduced source, the frozen iOS client argument probe selected `aarch64-apple-ios` and `desktop dioxus/mobile`. The locked ARM64 Android check passed with the NDK compiler listed above. Neither command verifies installation or emulator interaction. The Linux environment has no KVM device.

The reduced host build exited 1 from `cargo run --locked -p goose-mobile` and printed both phone build commands. There was no window. The Rust test entry point separately passed 1,083 app cases. The locked all-target check and strict Clippy covered both mocks and both clients.

## ARM64 debug APK

The original configuration passed `minSdk = 24` to Gradle while the Android ELF note on the linked `libmain.so` reported API 28 (little-endian `1c 00 00 00`). Dioxus CLI 0.7.10 uses `application.android_min_sdk_version` for native compilation and linking and `android.min_sdk` for Gradle. Keep both at 24. The unmodified wrapper initially could not fetch its distribution from the cloud runner. Staging the checksum-verified Gradle 9.1.0 distribution in its cache resolved the download failure.

On Linux with OpenJDK 21, SDK Platform 34, Build Tools 34.0.0 and NDK r27d, the frozen build completed all 533 Rust steps and assembled the debug APK. For a repeat, point `ANDROID_HOME` at the SDK and `ANDROID_NDK_HOME` at the NDK. Set `APK` to `app/build/outputs/apk/debug/app-debug.apk` under the output directory printed by Dioxus.

```sh
dx --frozen build --android --target aarch64-linux-android
tools="$ANDROID_HOME/build-tools/34.0.0"
"$tools/aapt" dump badging "$APK"
"$tools/apksigner" verify --verbose "$APK"
"$tools/zipalign" -c 4 "$APK"
unzip -p "$APK" lib/arm64-v8a/libmain.so > "$RUN_DIR/packed-main.so"
readelf -n "$RUN_DIR/packed-main.so"
```

The APK declared `com.goosemobile.app`, ARM64, minimum 24 and target 34. The packaged library reported API 24 (`18 00 00 00`) in `.note.android.ident`. Debug signature verification (v2) and four-byte alignment passed. This does not establish runtime behavior on API 24. No Android install or emulator journey was possible here.

### Corrected attachment candidate

On 2026-12-24 UTC, a fresh source archive of `b6487036b41ed351756cb1f106d763b85e294bc5` passed the frozen build with an empty target directory and the same SDK and NDK versions. All 533 Rust build steps completed. The ARM64 debug APK SHA-256 was `1cfc1ad33e44c98b71b9274caa5209c5dba90007d2196a96c69391e719a9a0cb`. The packaged `libmain.so` contained the new data URL picker helper. Its Android note still reported API 24. The manifest retained minimum 24 and target 34. The v2 debug signature and four-byte alignment passed. Neither an emulator nor KVM was available to exercise the picker.

### Frozen Simulator source

A clean checkout of `89b9fff4ed351269f0476c2d61e453bb1cedbfe3` passed the
frozen ARM64 debug build on Linux with an empty Android target directory.
All 533 Rust build steps and Gradle packaging succeeded. The APK SHA-256
was `3e15f4833711259285ff8aa52b30d0d3e77df35cba749f1b715923f0badf9bb3`.
Its manifest declared minimum API 24, target 34 and ARM64. The packaged
library's ELF note declared API 24. The v2 debug signature and four-byte
alignment checks passed. This build was not run on Android.

## Android release verification

The Linux host used Rust 1.98.0, Dioxus CLI 0.7.10, JDK 21.0.13, Android SDK 34 with Build Tools 34.0.0, NDK r27d and Gradle 9.1.0. The [iOS scene change](platforms.md#ios-272-release-check) preserves Android’s version of Tao. The owner authorized Google’s SDK downloads and disposable emulator work with mocks. No personal signing identity, Play account or physical device was used.

At `b675fb7`, `dx --frozen build --android --target aarch64-linux-android` completed the ARM64 debug build. The 38,497,892-byte APK had SHA-256 `48f06ef669708b502a6ec5da96bf41797d6f0abcbe9db32945106ba03aefe7cf`. The manifest declared `com.goosemobile.app`, minimum API 24, target 34 and ARM64. The only native library was `lib/arm64-v8a/libmain.so`. Its Android ELF note declared API 24. The v2 debug signature and four-byte ZIP alignment passed. ELF load segments used 4 KiB alignment. This evidence does not certify a 16 KiB device or Play submission.

At `6120710`, the isolated source with the list correction before the Android storage fix, `cargo check --locked -p goose-mobile --target aarch64-linux-android` passed. The source included the later Apple-only lockfile update.

The same source passed all 534 Rust compilation steps and packaging with `dx --frozen build --android --target aarch64-linux-android --release`. Rust used size optimization, link-time optimization and one code generation unit. With no distribution signing configuration the CLI produced an optimized app inside a debug-signed package. Its 10,141,952 bytes had SHA-256 `b4ee47d589e11f54fabc60f269b8038e6b6d6cac0575f88118c6e0d7e5c4d994`. The manifest, native API note, v2 signature and ZIP alignment checks passed. The embedded ARM64 library contained the exact corrected stylesheet and neither known mock password.

### Packaging before the Android startup fix

From the generated Android project, `./gradlew --offline --no-daemon --max-workers=1 --console=plain assembleRelease` stopped at `lintVitalAnalyzeRelease`. The cache lacked `com.android.tools.lint:lint-gradle:31.7.0`. Repeating the same command with the configured public repositories available and without `--offline` completed lint, R8 and release packaging. The build reported dependency keep-rule warnings and Gradle deprecations. The lint tasks remained enabled.

The unsigned, non-debuggable release APK contained 5,750,705 bytes. Its SHA-256 was `920c74631cc34e443b531efce905dc9ac9dc83b1b79acd4340b77cfda3c88de8`. The archive, launcher, native API 24 and four-byte ZIP alignment checks passed. The signing check confirmed the absence of a signature. Both ARM64 packages contained the identical `libmain.so` with SHA-256 `00f09d83a43055857a6004479c7e7833a3cc9f76a93c43176f101c3b621ca22c`.

### Emulator build and startup

The Linux machine had no KVM acceleration. Disposable API 27 ARM64 emulator attempts stopped before Goose could be installed. The early guests restarted or stalled while starting Android services, including repeated audio service failures. The replacement Android 14 API 34 x86_64 image booted in software with stock WebView 113.0.5672.136. Android reported slow system services before the launcher became usable. These startup delays preceded app installation.

The matching `dx --frozen build --android --target x86_64-linux-android` build passed all 535 compile steps. Its 40,038,313-byte debug APK had SHA-256 `9020987d140dcbb40f0e9f0d82af8ec5cdb412da85bc584db3c653692bf3d05f`. It passed the v2 debug signature, native API 24 and ZIP alignment checks. All three packages built from `6120710` embed the same stylesheet as the [installed release candidate](https://github.com/PhillipChaffee/goose-phone-app/commit/576ae0c996e2527badbacaae19771e01b919287a). The product inputs match that revision byte for byte.

### Android startup failure

The first install of `6120710` succeeded. Android started the process, then the launch command timed out after 11,744 guest milliseconds while a system dialog was visible. Once that dialog cleared, the app still showed a blank screen. Android reported the Activity as displayed. There were no Goose requests.

The application log recorded a separate failure before the first render. The [original entry point](https://github.com/PhillipChaffee/goose-phone-app/blob/576ae0c996e2527badbacaae19771e01b919287a/src/main.rs#L92) called `dioxus_sdk_storage::set_dir!()`. In version 0.7.0 this calls `set_dir_name`, which unwraps the result of `directories::BaseDirs::new()` at `client_storage/fs.rs:22`. The launched process had neither `HOME` nor `XDG_DATA_HOME`. The Android implementation of `dirs-sys` 0.3.7 has no fallback for an absent home. The lookup returned `None` and the Rust entry thread panicked. The [original startup code](https://github.com/PhillipChaffee/goose-phone-app/blob/06415837a9694b4267baf38b2a5d5a2e557c3716/src/main.rs#L98-L103) described Android private storage but made the same call. The original and candidate lockfiles have identical entries for `dioxus-sdk-storage` 0.7.0, `directories` 4.0.1 and `dirs-sys` 0.3.7. This failure path predates the refactor. No original APK was launched to establish its behavior on other Android setups.

An app-private scratch file passed write, rename, read-back and removal on the same guest. The cache code also used `BaseDirs` independently for metadata and atomic replacement. Changing only the entry point would have left that path unresolved.

### Android storage correction

[The Android change](https://github.com/PhillipChaffee/goose-phone-app/commit/eb088eedca2a5d74294327b45f594fe3e78c6ed7) reuses an existing application directory when a previous installation provided a home. Otherwise [Android startup](../../src/android.rs) asks the Activity for `getNoBackupFilesDir()` using Wry's existing safe callback. The first APK allowed Android system backups. Fresh account files belong outside them. The SDK and [cache writer](../../src/state/ownership.rs) now use the same process-wide directory. There is no new permission, dependency, storage key or file format. Failure to initialize storage shows an explanation before mounting the app.

The locked ARM64 target check and strict target Clippy passed. The new module is Android-only. The iOS initialization and cache logic are unchanged after accounting for the target conditions. The platform adapter, Apple launch code, Cargo manifest and lockfile, Dioxus configuration, assets, gallery, native tests and both mocks match [the list correction](https://github.com/PhillipChaffee/goose-phone-app/commit/576ae0c996e2527badbacaae19771e01b919287a). Keep the exact tested revisions separate.

### Corrected Android packages

All three APKs came from the app at [`eb088ee`](https://github.com/PhillipChaffee/goose-phone-app/commit/eb088eedca2a5d74294327b45f594fe3e78c6ed7). The ARM64 release build used `dx --frozen build --android --target aarch64-linux-android --release`. The generated Gradle project completed `assembleRelease` offline with lint and R8 enabled. The x86_64 debug update used the same source and an incremental package. Its ZIP retained unused space around the replaced library. None of these package sizes measures runtime memory.

| Build | Signing | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| ARM64 optimized | Debug key | 10,150,052 | `7de8e9208c6dcfc2f6b73b60d5f2f23978a61b2c3521dbfe5eb42991a90780bb` |
| ARM64 release | Unsigned | 5,759,705 | `47fe21c4f5f9bc20cd7a8c76e79f0f98ff61aae6a536a499773217f67641fd39` |
| x86_64 emulator | Debug key | 73,692,129 | `ab12dfb11444661e6a40b8149f2fb40b7f74cddde62191b602c80277ea29b934` |

Both ARM64 packages contain identical native code. The SHA-256 of `libmain.so` is `b50d19f80d187af89f3a7ebf3339d372ad0ad3db0a5d94cedc936aa9c974e471`. The APKs have valid ZIP entries, the expected architecture, the corrected stylesheet and the private storage lookup. No native library contained either known mock password. The release APK targets API 34 with minimum API 24. Its ELF load segments use 4 KiB alignment. Distribution signing, store acceptance and 16 KiB device compatibility remain unverified.

### Android WebView diagnosis

On the original Android 14 emulator the update installed and cold launch reported success. The app created `no_backup/goose-mobile` without setting a home folder. The earlier storage panic did not recur. After Android loaded WebView 113.0.5672.136, its renderer stopped with `SIGTRAP`. Chromium then terminated the parent app. No Settings controls or mock requests appeared.

The built-in WebView Browser Tester fetched a local text page without JavaScript or external content. Its renderer stopped at exactly the same instruction in the same WebView library as Goose. Both parent processes then reported an unhandled renderer crash. This failure reproduced independently of Goose. A normal package manager update to WebView 124.0.6367.219 from Google's AOSP API 35 image passed matching signer and architecture checks. That version also stopped with a renderer trap on the same text page. Both controls used software CPU emulation and SwiftShader graphics. The evidence does not identify the underlying cause.

A second graphics configuration used ANGLE over SwiftShader. The first boot failed during package activation. With a slower guest clock, Android completed startup and ran both controls. WebView 124 stopped at the same instruction on the local page and on inline HTML containing only text. The inline page used no server or network. Neither control loaded Goose.

The final control changed only the emulated CPU model to `max`. The stock browser tester opened, its page stayed blank and the renderer stopped at the same WebView 124 instruction (`libwebviewchromium.so` offset `0x17971cc`). Chromium then terminated the tester. No Goose process or HTTP service was involved in this inline check. The Goose mock recorded zero events throughout the Android trials. This shows that the renderer can fail independently of Goose on this emulator. It does not identify the underlying fault or predict behavior on another Android device.

### Android chat check

**Blocked on this runner.** The Android build and private directory creation passed. No chat interaction or restart result is available. Use a disposable emulator with a working WebView for the remaining steps. Hardware acceleration would avoid this runner’s unsupported CPU emulation mode.

1. Confirm that Android’s own WebView can display a local text page. Use a debug build of the app with the matching architecture and a fresh install.
2. Start the [local Goose mock](../../README.md#try-both-backends-with-local-mocks). Open Settings through the drawer and use the mock address, synthetic secret and working directory. Leave Code disconnected.
3. Connect, open the seeded chat, send one short prompt and check for one prompt at the mock and a completed reply on screen.
4. Close and reopen the app. Confirm the saved address and working directory appear and the credential remains empty.
