# Visual reference at `0641583`

Source revision `06415837a9694b4267baf38b2a5d5a2e557c3716`. This record accompanies the [visual checks in the review findings](../review-findings.md#when-refactoring-can-start).

## Measurement environment

| Input | Observed value |
| --- | --- |
| Runner | Debian GNU/Linux 13.7 (trixie), Linux x86_64 |
| Image digest | Unavailable on the provisioned runner. `docker image ls --digests` returned no local image. A digest-pinned rerun remains Blocked. |
| Node and Playwright | Node `24.22.3` and Playwright `1.66.0` from the existing environment. The proposed Node 22 and Playwright `1.62.1` were unavailable locally. |
| Browser | Chromium Headless Shell `156.0.8078.79`, from the `chromium_headless_shell-1259` cache entry. Playwright metadata for revision `1259` lists `160.0.8195.19`. Use the runtime version and executable SHA-256 to distinguish these builds. |
| Browser executable SHA-256 | `b1e32173f639e0eee91aae2fef4c370c623e3a26a7c9ba68a20349657ff41933` |
| Locale and device scale | Linux `LANG=C.UTF-8` and `LC_ALL=C.UTF-8`. Browser `navigator.language` was `en-US` and `devicePixelRatio` was `1`. |
| Composer fallback | Chromium CDP reported Liberation Sans for the model name, effort tier, and mode label. Debian `fonts-liberation` was `1:2.1.5-3`. |
| Other installed fallback families | Fontconfig `2.15.0-2.3`, DejaVu `2.37-8`, Noto Core and Mono `20201225-2`, Noto CJK `1:20240730+repack1-1` and Noto Color Emoji `2.051-0+deb13u1`. |
| `fc-list` sorted manifest SHA-256 | `88a92fd20872e304bc4ccfdd1549563c9a5e995ebbbd2e35bbe7aa352adcde1a` |
| Sorted font file hash manifest SHA-256 | `7ccddf878b8aac514a375f1ae0771e53f5489e79e9ccb3d5c6d08f521114dd9d` for 557 unique files. |

The gallery audit supplies bundled font stand-ins where the platform faces are unavailable. The composer sweep loads `assets/shared.css` directly and uses the installed fallback for the app’s system stack. Their font environments affect different comparisons. [Font notes](../fonts/README.md)

| Bundled font | SHA-256 |
| --- | --- |
| `inter-latin-standard-normal.woff2` | `2c295d99e26dcf357d4d01bcf270fd6924b600c9a13dd8c363ef114f4c6976fa` |
| `jetbrains-mono-latin-wght-normal.woff2` | `18be452724bfdc236c074ca94a249a7f41a86752c7d04ab258ce9ed5651f6a7e` |
| `literata-latin-standard-normal.woff2` | `29de894c768689feef6ab4ef274a9a16d19bfc5b0c3cbfcdac80ef220816210c` |
| `noto-sans-math-marks.woff2` | `88601da0cf3262c1cff28df0459bdf606f7e7e535b8970e3bd46faf3bbe98122` |
| `noto-sans-symbols2-keys.woff2` | `df10042bb34dfcc527ac7b2ad063d07da690bd53f0a20b5facb10f5dcc1b51a3` |

## Checked-in gallery

The state store contains 49 phone keys and 21 desktop keys. The SHA-256 for `gallery-states.json` is `6c3a7b9025a30f8da4cae6782747eb4347d3a667260aa62324d81469e47523a6`. The SHA-256 for `style-gallery.html` is `8ca57725b40e2f20df2a81348632e388de652e416200ee89209a05fbeb12554e`. [State store](../gallery-states.json) [Gallery](../style-gallery.html)

### Phone

- `chat`
- `chat-menu`
- `chat-picker`
- `chat-sheet`
- `chats`
- `chats-confirm-swiped`
- `chats-drawer`
- `chats-drawer-swiped`
- `chats-rename-swiped`
- `chats-swiped`
- `code-chat`
- `code-chat-confirm`
- `code-chat-menu`
- `code-chat-picker`
- `code-chat-sheet`
- `code-diff`
- `code-list`
- `code-list-confirm-swiped`
- `code-list-drawer`
- `code-list-drawer-swiped`
- `code-list-swiped`
- `code-new`
- `code-new-picker`
- `code-pulls`
- `code-pulls-confirm`
- `extensions`
- `extensions-detail`
- `extensions-drawer`
- `extensions-sheet`
- `extensions-swiped`
- `recipes-detail`
- `recipes-detail-choices`
- `recipes-detail-sheet`
- `recipes-detail-toast`
- `recipes-list`
- `recipes-list-drawer`
- `recipes-list-drawer-swiped`
- `recipes-list-swiped`
- `scheduler`
- `scheduler-confirm-swiped`
- `scheduler-detail`
- `scheduler-detail-confirm`
- `scheduler-drawer`
- `scheduler-swiped`
- `settings`
- `settings-drawer`
- `skill`
- `skills`
- `skills-drawer`

### Desktop

- `desktop-chat`
- `desktop-chat-confirm`
- `desktop-chat-menu`
- `desktop-chats`
- `desktop-chats-confirm`
- `desktop-code-chat`
- `desktop-code-chat-confirm`
- `desktop-code-diff`
- `desktop-code-list`
- `desktop-code-list-picker`
- `desktop-code-new`
- `desktop-code-pulls`
- `desktop-extensions`
- `desktop-extensions-detail`
- `desktop-recipes-detail`
- `desktop-recipes-list`
- `desktop-scheduler`
- `desktop-scheduler-detail`
- `desktop-settings`
- `desktop-skill`
- `desktop-skills`

### Fresh synthetic capture

Rust and Cargo `1.98.0` built the Linux desktop debug binary from the archived `06415837a9694b4267baf38b2a5d5a2e557c3716` source. The command was `cargo build --offline --locked -vv -p goose-mobile --bin goose-mobile`. Updating the disposable `src/main.rs` timestamp forced compilation of the root executable while reusing the warm dependency cache. The build log and depfile identify that archive. The built file and running executable both hashed to `8a0a7bc5ffd1b852bbd54fa3d06ecfa1bbe7376bc5ee3ded7d0cb6189751b179`. The two loopback mocks were also built from the locked archive and supplied synthetic fixtures in Xvfb with fresh XDG state. Evidence `desktop-build.log`, `desktop-binary.sha256`, `running-desktop.sha256`, and `mock-build.log`.

The source-built desktop emitted all 21 checked-in desktop keys and three additional states (`desktop-code-chat-menu`, `desktop-code-list-compose`, and `desktop-code-list-picker-compose`). In the resting Code home, click Repository to open the picker with an expanded composer. That emits `desktop-code-list-picker-compose` with `data-open="true"`. Press Escape to dismiss the picker and collapse the composer while focus remains on Repository, then press Space. That emits the checked-in `desktop-code-list-picker` with `data-open="false"`. The checked-in markup had the same picker overlay and omitted the composer’s `data-open` attribute. This sequence reproduced the picker key absent during the earlier cached-binary pass. Evidence `desktop-key-comparison.log`, `desktop-code-picker.png`, and `desktop-code-picker-keyboard.png`.

`python3 scripts/capture-gallery.py --only desktop- <desktop-log>` regenerated a scoped gallery in a separate archive and carried all 49 phone entries over byte-for-byte. The Linux run could only reuse the phone gallery. The Mac capture below supplies a separate fresh phone key comparison. A combined pinned rerun remains open. [Capture procedure](../design.md#how-to-check-your-work)

### Fresh iOS capture

On 2026-12-13 a separate iPhone 17 Simulator on iOS 26.5 (23F77) ran the [unseeded reference bundle](platforms.md#mac-verification-2026-12-13) at `0641583`. The full synthetic mocks came from `0bbc20d`. This gallery run used both services, independently of the Goose-only pilot. The local gallery runner attached with `activate()` so the original process kept writing the DOM stream.

From the harness worktree, build and start the two mocks in separate terminals. Run the capture from the scratch parent of the temporary runner checkout (`gallery`) and the reference export (`fresh`). The commands below record the temporary test name. To repeat without that local driver, follow the [manual capture procedure](../design.md#how-to-check-your-work) and visit the phone states above. Allow the DOM emitter to settle after each change.

```bash
cargo build --locked --offline -p mock-goose-server -p mock-opencode-server
target/debug/mock-goose-server 13285
target/debug/mock-opencode-server 14399

xcrun simctl install "$UDID" "$APP_BUNDLE"
xcrun simctl launch --console-pty "$UDID" com.goosemobile.app > phone.log 2> phone.err
# Separate terminal in the same scratch directory
xcodebuild build-for-testing -project gallery/tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/Gallery/testCollect -derivedDataPath "$PWD/dd" -disableAutomaticPackageResolution
xcodebuild test-without-building -project gallery/tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/Gallery/testCollect -derivedDataPath "$PWD/dd" -disableAutomaticPackageResolution
python3 fresh/scripts/capture-gallery.py "$PWD/phone.log"
```

The temporary driver passed once. All 59 DOM records were complete. The generator produced 50 distinct phone states, including all 49 checked-in phone keys and one extra, `code-list-ask`. The extra state showed the pending synthetic permission before Deny. The generated JSON matched the last complete record for each key. Its SHA-256 was `b24d25087fa0057404158c38ffbcd7375c51b1027ab660809be724c6a8f5adef`. The tracked gallery stayed unchanged. This verifies state coverage only. The earlier composer findings and pinned browser gap still stand.

## Gallery verification

`node docs/audit.js both` passed twice from the unchanged source archive. Both exits were `0` and the logs were identical. Each run checked 98 phone and 42 desktop states after adding stressed variants to the 70 checked-in states. The audit ran both themes and reported zero new geometry and contrast findings. Its existing ledgers recorded two occlusion pairs and two indicators. Evidence `audit-1.log` and `audit-2.log`.

Chromium loaded every `.app` frame in the generated HTML. It mounted 49 at 402×874 and 21 at 1440×860. Evidence `gallery-html.log`.

## Send overflow control

In a disposable archive, add `transform: translateX(64px)` to `.send` only for Code, `Default`, no effort tier, no attachments, root 16 px and a 402 pt viewport. The unchanged case places Send at `375/402` px. Both focused runs of `node docs/measure-composer.js 320 402 --root=16` exited `1` with exactly one finding. The forced case measured `439/402` px, or 37 px beyond the viewport. Evidence `send-control.diff`, `control-1.log#L661`, and `control-2.log#L661`.

The same temporary mutation also added exactly one Send finding when run alongside the red 360 pt, 23 px cases using `node docs/measure-composer.js 360 402 --root=16 --root=23`. That run exited `1` with the original 42 observations and the overflow at the 402 pt cell. Evidence `control-with-red.log#L1319` and `control-comparison.log`.

## Composer findings

The sweep covers 320, 360, 375, 390, 393 and 402 pt at roots 16, 17, 23 and 53 px. Each cell has 648 compositions spanning Code, Goose, Goose Auto, Goose near the context limit, and the new-session composer. The two new-session contexts use a short and a long repository/branch pair. The reported model measurement is the chip’s client width. A model width greater than zero is a precondition for the tier-ellipsis assertion. [Composer sweep](../measure-composer.js)

The full batched stock-font diagnostic reported 84 findings, matching the historical count. They report the `Min` effort tier at root 23 px and widths 360, 375, 390 and 393 pt. The count by width is 42, 18, 12 and 12 respectively. The historical review recorded only the total. This ledger identifies each current observation by width, root, composition, model, number of attached files, context, control and measurement.

The long Code model sample (`Qwen3 Coder 480B A35B Instruct` with `Min`, no attachments, root 23 px) demonstrates two outcomes. At 375, 390 and 393 pt, Liberation Sans gave the tier 28 px of client width and 32 px of scroll width. With Inter, both integer widths measured 29 px, and the model kept 12, 27 and 30 px of width respectively. This clears the measured overflow, so the assertion passes with the model still present. The crops still show `M…`. The tier box measures 28.96875 px against 29 px of text, a fractional deficit that the integer width comparison misses. At 360 pt, Inter still drew an ellipsis with a 26 px client width and 29 px scroll width. The model’s client width fell from 8 px to zero, which suppressed the tier-ellipsis assertion. The stock Code case measured 28 / 32 px there and also drew an ellipsis. The visible clipping remains open in both cases. Evidence `font-fractional-geometry.log` and the `readable-composer-*-code-min*.png` crops with the synthetic scrim hidden.

The complete stock-font and Inter diagnostics each visited all 15,552 cases and ran the width comparisons. The stock-font diagnostic exited `1` with 84 findings. The Inter diagnostic exited `0` with zero findings. The batched diagnostic reused each viewport page and inserted each synthetic composition into it before applying the original measurements. The unchanged sweep opens a fresh file per composition. Evidence `matrix-stock.log` and `matrix-Inter.log`.

### Unchanged composer reruns

Both standard runs of `node docs/measure-composer.js` completed all 15,552 compositions and the cross-width comparisons. Both exited `1` with 84 findings and produced byte-identical logs. Every measured case matched the batched stock diagnostic. The sweep remains **Failed** on this environment. Evidence `composer-1.log`, `composer-2.log`, and `final-comparison.log`.

| Width (pt) | Root (px) | Composition | Model label | Files | Context | Control | Observed (px) | Cause | Disposition | Evidence |
| ---: | ---: | --- | --- | ---: | --- | --- | --- | --- | --- | --- |
| 360 | 23 | Code | Default | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L3957` |
| 360 | 23 | Code | Default | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L3958` |
| 360 | 23 | Code | Default | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L3959` |
| 360 | 23 | Code | Claude Sonnet 4.5 | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L3984` |
| 360 | 23 | Code | Claude Sonnet 4.5 | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L3985` |
| 360 | 23 | Code | Claude Sonnet 4.5 | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L3986` |
| 360 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4011` |
| 360 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4012` |
| 360 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4013` |
| 360 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4038` |
| 360 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4039` |
| 360 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4040` |
| 360 | 23 | Goose | Default | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4067` |
| 360 | 23 | Goose | Default | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4068` |
| 360 | 23 | Goose | Default | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4069` |
| 360 | 23 | Goose | Claude Sonnet 4.5 | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4094` |
| 360 | 23 | Goose | Claude Sonnet 4.5 | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4095` |
| 360 | 23 | Goose | Claude Sonnet 4.5 | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4096` |
| 360 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4121` |
| 360 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4122` |
| 360 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4123` |
| 360 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4148` |
| 360 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4149` |
| 360 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 8 | Font-sensitive clipping | Existing red | `composer-1.log#L4150` |
| 360 | 23 | Goose Auto | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 39 | Font-sensitive clipping | Existing red | `composer-1.log#L4231` |
| 360 | 23 | Goose Auto | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 39 | Font-sensitive clipping | Existing red | `composer-1.log#L4232` |
| 360 | 23 | Goose Auto | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 39 | Font-sensitive clipping | Existing red | `composer-1.log#L4233` |
| 360 | 23 | Goose Auto | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 39 | Font-sensitive clipping | Existing red | `composer-1.log#L4258` |
| 360 | 23 | Goose Auto | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 39 | Font-sensitive clipping | Existing red | `composer-1.log#L4259` |
| 360 | 23 | Goose Auto | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 39 | Font-sensitive clipping | Existing red | `composer-1.log#L4260` |
| 360 | 23 | New session | Qwen3 Coder 480B A35B Instruct | 0 | short | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4511` |
| 360 | 23 | New session | Qwen3 Coder 480B A35B Instruct | 0 | long | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4512` |
| 360 | 23 | New session | Qwen3 Coder 480B A35B Instruct | 1 | short | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4513` |
| 360 | 23 | New session | Qwen3 Coder 480B A35B Instruct | 1 | long | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4514` |
| 360 | 23 | New session | Qwen3 Coder 480B A35B Instruct | 3 | short | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4515` |
| 360 | 23 | New session | Qwen3 Coder 480B A35B Instruct | 3 | long | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4516` |
| 360 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 0 | short | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4565` |
| 360 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 0 | long | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4566` |
| 360 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 1 | short | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4567` |
| 360 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 1 | long | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4568` |
| 360 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 3 | short | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4569` |
| 360 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 3 | long | `Min` effort tier | Tier 27.8, name 30 | Font-sensitive clipping | Existing red | `composer-1.log#L4570` |
| 375 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6643` |
| 375 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6644` |
| 375 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6645` |
| 375 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6670` |
| 375 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6671` |
| 375 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6672` |
| 375 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6753` |
| 375 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6754` |
| 375 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6755` |
| 375 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6780` |
| 375 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6781` |
| 375 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 23 | Font-sensitive clipping | Existing red | `composer-1.log#L6782` |
| 375 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 0 | short | `Min` effort tier | Tier 27.8, name 45 | Font-sensitive clipping | Existing red | `composer-1.log#L7197` |
| 375 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 0 | long | `Min` effort tier | Tier 27.8, name 45 | Font-sensitive clipping | Existing red | `composer-1.log#L7198` |
| 375 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 1 | short | `Min` effort tier | Tier 27.8, name 45 | Font-sensitive clipping | Existing red | `composer-1.log#L7199` |
| 375 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 1 | long | `Min` effort tier | Tier 27.8, name 45 | Font-sensitive clipping | Existing red | `composer-1.log#L7200` |
| 375 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 3 | short | `Min` effort tier | Tier 27.8, name 45 | Font-sensitive clipping | Existing red | `composer-1.log#L7201` |
| 375 | 23 | New session | anthropic/claude-sonnet-4-5-20250929 | 3 | long | `Min` effort tier | Tier 27.8, name 45 | Font-sensitive clipping | Existing red | `composer-1.log#L7202` |
| 390 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9275` |
| 390 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9276` |
| 390 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9277` |
| 390 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9302` |
| 390 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9303` |
| 390 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9304` |
| 390 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9385` |
| 390 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9386` |
| 390 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9387` |
| 390 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9412` |
| 390 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9413` |
| 390 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 38 | Font-sensitive clipping | Existing red | `composer-1.log#L9414` |
| 393 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L11907` |
| 393 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L11908` |
| 393 | 23 | Code | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L11909` |
| 393 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L11934` |
| 393 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L11935` |
| 393 | 23 | Code | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L11936` |
| 393 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 0 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L12017` |
| 393 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 1 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L12018` |
| 393 | 23 | Goose | Qwen3 Coder 480B A35B Instruct | 3 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L12019` |
| 393 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 0 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L12044` |
| 393 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 1 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L12045` |
| 393 | 23 | Goose | anthropic/claude-sonnet-4-5-20250929 | 3 | — | `Min` effort tier | Tier 27.8, name 41 | Font-sensitive clipping | Existing red | `composer-1.log#L12046` |

### Repeat the comparison

For a rerun of the measured environment, set `VISUAL_NODE_MODULES` to the existing `node_modules` containing Playwright `1.66.0` and `VISUAL_BROWSER_CACHE` to its provisioned browser cache. Select Node `24.22.3` on `PATH`. For the proposed digest-pinned qualification, select Node 22 and create a separate dependency directory with `VISUAL_TOOLS=$(mktemp -d)`. Install `playwright@1.62.1` there with `npm install --prefix "$VISUAL_TOOLS" --no-save --package-lock=false playwright@1.62.1` and download Chromium with `PLAYWRIGHT_BROWSERS_PATH="$VISUAL_BROWSER_CACHE" "$VISUAL_TOOLS/node_modules/.bin/playwright" install chromium`. Set `VISUAL_NODE_MODULES` to that directory’s `node_modules` and record the new runtime and image digest as a separate reference. The qualification still requires a runner with those versions and a recorded image digest.

Run the following from the repository root. Keep the raw outputs and exit statuses outside Git.

```bash
VISUAL_OUTPUT=$(mktemp -d)
VISUAL_SOURCE="$VISUAL_OUTPUT/source"
mkdir "$VISUAL_SOURCE"
git archive 06415837a9694b4267baf38b2a5d5a2e557c3716 | tar -x -C "$VISUAL_SOURCE"
export NODE_PATH="$VISUAL_NODE_MODULES"
export PLAYWRIGHT_BROWSERS_PATH="$VISUAL_BROWSER_CACHE"
cd "$VISUAL_SOURCE"

DEBUG=pw:browser node > "$VISUAL_OUTPUT/browser.log" 2>&1 <<'JS'
const { chromium } = require('playwright');
(async () => {
  console.log(process.version, require.resolve('playwright'), require('playwright/package.json').version);
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    console.log(browser.version(), await page.evaluate(() => ({
      language: navigator.language, scale: devicePixelRatio,
    })));
  } finally {
    await browser.close();
  }
})();
JS
browser_path=$(sed -n 's/.*<launching> \([^ ]*\).*/\1/p' "$VISUAL_OUTPUT/browser.log" | head -n 1)
sha256sum "$browser_path" > "$VISUAL_OUTPUT/browser.sha256"
sha256sum docs/fonts/*.woff2 > "$VISUAL_OUTPUT/bundled-fonts.sha256"
fc-list | LC_ALL=C sort | sha256sum > "$VISUAL_OUTPUT/host-font-list.sha256"
fc-list -f '%{file}\n' | LC_ALL=C sort -u | xargs -d '\n' sha256sum > "$VISUAL_OUTPUT/host-font-files.sha256"
locale > "$VISUAL_OUTPUT/locale.log"

capture() {
  local check=$1 status=0
  shift
  "$@" > "$VISUAL_OUTPUT/$check.log" 2>&1 || status=$?
  printf '%s\n' "$status" > "$VISUAL_OUTPUT/$check.status"
}
capture audit node docs/audit.js both
capture composer node docs/measure-composer.js
```

For the font diagnostic, run the same sweep against a disposable copy. Append the bundled variable Inter Latin face to the CSS consumed by the composer and override `--font-sans` alone. Keep the original source archive available for the stock comparison. The full diagnostic reused each viewport page, while the following command uses the unchanged sweep’s navigation and assertions. At 360 pt and root 23 px, the focused stock check exited `1` with 42 findings and the Inter check exited `0`. These statuses leave the visible clipping described above open. Evidence `font-reference-stock.log`, `font-reference-inter.log`, and `browser-probe.log`.

```bash
capture font-reference-stock node docs/measure-composer.js 360 --root=23
cp -a "$VISUAL_SOURCE" "$VISUAL_OUTPUT/inter"
cd "$VISUAL_OUTPUT/inter"
inter=$(base64 -w 0 docs/fonts/inter-latin-standard-normal.woff2)
printf '\n@font-face{font-family:InterProbe;src:url(data:font/woff2;base64,%s);font-weight:100 900} :root{--font-sans:InterProbe, sans-serif}\n' "$inter" >> assets/shared.css
capture font-reference-inter node docs/measure-composer.js 360 --root=23
```

Require a green gallery audit. Compare composer observations by width, root, composition, model label, file count, context and control. Review every new, worsened or unexplained measurement even when the total is unchanged. Keep the reference result red until the findings are resolved and the corrected reference has been reviewed. Repeat the synthetic app capture using both shells after markup changes and compare the full key sets before regenerating the tracked gallery. [Refactor acceptance criteria](../review-findings.md#when-refactoring-can-start)
