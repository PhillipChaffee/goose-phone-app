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

The [Android emulator journey](platforms.md) remains unrun. The runner has no emulator or KVM device. No installation, signed measurement or baseline change.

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
alignment checks passed. Android runtime remains unrun on this worker.
