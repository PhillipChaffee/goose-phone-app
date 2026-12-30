# Visual reference at `0641583`

Source revision `06415837a9694b4267baf38b2a5d5a2e557c3716`. This record accompanies the [visual checks in the review findings](../review-findings.md#when-refactoring-can-start).

## Pinned Linux environment

On 2026-12-24 the clean Linux comparison used the amd64 platform manifest of Playwright v1.62.1 Noble. The SHA-256 values below identify the downloaded inputs and the actual browser. The earlier Debian record remains separate.

| Input | Observed value |
| --- | --- |
| Ubuntu 24.04 image | `mcr.microsoft.com/playwright@sha256:c091b21d9fae78c76e85cd4356431e9b018402f172a214fc7d7a5e9a7e29d8ac` |
| Node Linux x64 archive | `node-v22.23.3-linux-x64.tar.xz` with SHA-256 `df450af89261115ef9f9e3830c3eeb2cc9213b63c720b1af623cb5dcbe2e02de` |
| Browser | Playwright 1.62.1, Chromium 151.0.7922.34, headless shell 1234, executable SHA-256 `e11fc9ce65c96313476f7ee9844b6fb6a9220fb048693cfe9eee00acf4170a9f` |
| Environment | C.UTF-8, navigator en-US, device scale 1, no browser network |
| Fontconfig | 2.15.0-1.1ubuntu2, sorted fc-list SHA-256 `25521a442b49645463c3e837845b51df7df8d8657292fb961afc2e9ba00b164e` |
| Font files | 48 unique files, sorted file hash manifest SHA-256 `771a7df8dcafcbfbc65a04383b6f69ed10cfc6bca063bbf900058ccaa6517c5e` |
| Fonts | Liberation 1:2.1.5-3, FreeFont 20211204+svn4273-2, IPA Gothic 00303-21ubuntu1, Noto Color Emoji 2.047-0ubuntu0.24.04.1, TLWG Loma 1:0.7.3-1, Unifont 1:15.1.01-1build1, WenQuanYi Zen Hei 0.9.45-8 |

Chromium CDP `CSS.getPlatformFontsForNode` identified Liberation Sans for Default, Max and Accept-edits at 320 pt and root 16 px in both versions. Fontconfig's generic system match was WenQuanYi Zen Hei. Use the rendered glyph evidence for those labels. The four retained bundled mobile faces matched the [original file hashes](#measurement-environment). Only the desktop key symbols font was retired.

### Reproduce the pinned run

Use a disposable directory outside Git. Set `NODE_ARCHIVE` to the official Node archive above and verify its digest before unpacking. The container already includes the browser. Run from the Git root in Bash.

```bash
set -euo pipefail
d=$(mktemp -d)
image=mcr.microsoft.com/playwright@sha256:c091b21d9fae78c76e85cd4356431e9b018402f172a214fc7d7a5e9a7e29d8ac
mkdir "$d"/{old,new,node}
git archive 06415837a9694b4267baf38b2a5d5a2e557c3716 | tar -x -C "$d/old"
git archive 0d85a99bdd39b017b959024c985849d20063c74c | tar -x -C "$d/new"
echo "df450af89261115ef9f9e3830c3eeb2cc9213b63c720b1af623cb5dcbe2e02de  ${NODE_ARCHIVE:?}" | sha256sum -c -
tar -xJf "$NODE_ARCHIVE" --strip-components=1 -C "$d/node"
npm install --prefix "$d" --ignore-scripts --no-save --package-lock=false --no-audit --no-fund playwright@1.62.1
run_visual() {
  local source=$1 label=$2 status=0
  shift 2
  docker run --rm --init --network none --shm-size=1g --platform linux/amd64 \
    --mount "type=bind,src=$d,dst=/evidence,readonly" -w "/evidence/$source" \
    -e NODE_PATH=/evidence/node_modules -e LANG=C.UTF-8 -e LC_ALL=C.UTF-8 \
    "$image" /evidence/node/bin/node "$@" > "$d/$label.log" 2>&1 || status=$?
  printf '%s\n' "$status" > "$d/$label.status"
}
run_visual new keys scripts/check-phone-gallery.js ../old/docs/gallery-states.json docs/gallery-states.json
run_visual new keys2 scripts/check-phone-gallery.js ../old/docs/gallery-states.json docs/gallery-states.json
for pass in old old2 new; do
  run_visual "${pass%2}" "$pass-audit" docs/audit.js both
  run_visual "${pass%2}" "$pass-composer" docs/measure-composer.js
done
```

Retain every log and exit status. Compare the two original passes byte for byte and inspect any changes against the mobile build. Use the [Send overflow control](#send-overflow-control) on a disposable copy only. For font manifests use the [original commands](#repeat-the-comparison) inside the pinned image.

### Mobile comparison

The [Mac capture](desktop-removal.md#phone-capture-provenance) in the mobile archive retained all 49 original keys and added chat-confirm, code-list-ask and code-new-toast. The Bash reply and permission dialog both passed. The mobile audit exited 0 with 104 states across two themes, six sizes and four roots. One known occlusion and one known indicator remained. No new geometry or contrast finding. The app, styles, browser scripts and galleries match the freeze candidate `3803aab`.

The pinned unmodified 402 pt, root 16 px sweep exited 0. The [disposable Send control](#send-overflow-control) exited 1 with exactly one new finding at `439/402`, 37 px past the viewport. The logs are `old-fault.log` and `control-fault.log`.

### Completed pinned comparisons

Both original runs used revision `06415837a9694b4267baf38b2a5d5a2e557c3716` and the mobile archive used `0d85a99bdd39b017b959024c985849d20063c74c`. The second reference run used the same unchanged files. Keep the logs outside Git. The table lists the raw exit codes.

| Runs | Status | SHA-256 of each complete log |
| --- | --- | --- |
| Original gallery twice, 98 phone and 42 desktop states | 0, 0 | `6ce841b150893c7d6dd2598088ce3e55969a405f673ad6c20cf75a1b8b6091eb` |
| Mobile gallery | 0 | `194ae340d999b56f7e89d805d42dcb57b680f4ff3e9b305083a9a9744d9de651` |
| Phone keys and content twice | 0, 0 | `d835d29596d15528115cde4cb0c2ee38f2930cac839fbcdbd0a315a17bea6eae` |
| Original composer twice and mobile composer once | 1, 1, 1 | `a901e5d0861e30fb3932711b063bff5ca4b5d6b67acce44d4e894617cb5d3347` |

**Composer remains red.** The three complete logs were byte-identical across 15,552 layouts each. All 84 positions, width and root pairs, model labels and measured tier and name widths matched the [original ledger](#unchanged-composer-reruns). The Min tier clips at root 23 px in 42 cases at 360 pt, 18 at 375 pt, 12 at 390 pt and 12 at 393 pt. No new or worsened observations. Keep the clipping open for separate layout review. The original gallery retained two known occlusions and two known indicators. The mobile audit retained one of each.

### Phase 8 shared controls

On the corrected row revision `c22fff1`, the pinned gallery audit again
matched the original output byte for byte. The stored states predate the
correction. Linux WebKit and [Simulator request 30](mac-verification-results.md#phase-8-c22fff1-30)
separately verified that taps reach the visible chat titles. The composer
generator embeds the shared stylesheet. The only changed rules require
a list class absent from all 648 distinct bodies in the 15,552 generated
documents and from the 12 mounted composer pairs. The earlier full sweep
remains the measurement, including 84 open Min-label clipping findings.

The gallery, scripts, styles and fonts matched `0334f59`. The rerun used the
[pinned Linux environment](#measurement-environment) in an isolated, offline
namespace. Both complete logs matched the mobile logs above byte for byte.

- `node docs/measure-composer.js` exited 1. All 15,552 layouts ran. The same
  84 Min labels clipped at root 23 px, with 42, 18, 12 and 12 findings at
  360, 375, 390 and 393 pt respectively. The issue remains open.
- `node docs/audit.js both` exited 0 with the complete source tree. The first
  setup lacked `src/nav.rs` and stopped during preflight. The audit covered
  104 stored phone states in two themes, six sizes and four roots, including
  20 Jump states at the bottom and while reading earlier messages. Contrast
  ran at 402 × 874 and root 16 px. One known occlusion and one known indicator
  remained. The gallery predates the changes to 28 list states.

A separate comparison used HTML captured from the mounted Goose and Code
chats before and after sharing the composer. Each backend covered empty input,
loading, a multiline draft, an active turn, a parked follow-up and a photo
without text. After correcting the Send and Stop callbacks, a fresh process
reproduced all 12 original documents byte for byte. The mounted test also
confirmed that each textarea retained its identity.

Chromium 156.0.8078.79 rendered those views at 320, 360, 375, 390, 393 and
402 pt wide, height 874, roots 16, 17, 23 and 53 px, in both themes.
All 576 pairs matched in composer markup, element bounds, scroll dimensions,
display, font size and colors across 10,656 boxes per version. Every Send
and Stop center hit its target. The revised row selectors matched no element
in these documents.

In 96 dark-theme trials, Playwright typed into the focused textarea while
reading 240 px above the bottom. Focus, typed text and that offset survived
three simulated stream appends. After Jump and one more append the bottom gap
was always zero. These trials exercised the viewport scripts on captured HTML.
The mounted tests exercised the Rust callbacks separately. Keep the installed
gallery recapture, keyboard focus, scrolling and accessibility checks for
[release](device.md).

## Measurement environment

| Input | Observed value |
| --- | --- |
| Runner | Debian GNU/Linux 13.7 (trixie), Linux x86_64 |
| Image digest | Unavailable on the provisioned runner. `docker image ls --digests` returned no local image. See the later [pinned run](#pinned-linux-environment). |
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

`python3 scripts/capture-gallery.py --only desktop- <desktop-log>` regenerated a scoped gallery in a separate archive and carried all 49 phone entries over byte-for-byte. The Linux run could only reuse the phone gallery. The Mac capture below supplies a separate fresh phone key comparison. See the [pinned mobile comparison](#mobile-comparison) for the later mobile-only build. [Capture procedure](../design.md#how-to-check-your-work)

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

The temporary driver passed once. All 59 DOM records were complete. The generator produced 50 distinct phone states, including all 49 checked-in phone keys and one extra, `code-list-ask`. The extra state showed the pending synthetic permission before Deny. The generated JSON matched the last complete record for each key. Its SHA-256 was `b24d25087fa0057404158c38ffbcd7375c51b1027ab660809be724c6a8f5adef`. The tracked gallery stayed unchanged. This verifies state coverage only. This initial run predates the pinned browser comparison.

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

For a rerun of the measured environment, set `VISUAL_NODE_MODULES` to the existing `node_modules` containing Playwright `1.66.0` and `VISUAL_BROWSER_CACHE` to its provisioned browser cache. Select Node `24.22.3` on `PATH`. For the later Node 22 environment use the [pinned run](#reproduce-the-pinned-run).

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

Require a green gallery audit. Compare composer observations by width, root, composition, model label, file count, context and control. Review every new, worsened or unexplained measurement even when the total is unchanged. Keep the reference result red until the findings are resolved and the corrected reference has been reviewed. Repeat the synthetic app capture on both mobile backends after markup changes and compare the full key sets before regenerating the tracked gallery. [Refactor acceptance criteria](../review-findings.md#when-refactoring-can-start)

## Phase 2A Mac comparison

**2026-12-16, `66861b7289fceeb01eacce85cf612c021c2d9a42`.** See [installed results](platforms.md#phase-2a-on-mac-2026-12-16) for the builds. The tracked JSON and HTML retain the [original hashes](#checked-in-gallery). The assets and audit scripts have no diff against `0641583`.

### Capture and repeat

1. Use the [fresh iOS procedure](#fresh-ios-capture) on the current unseeded bundle. In a temporary XCUITest copy attach to the console-launched process with activate, save each log across restarts and allow at least 1.5 seconds after the last DOM change. Drive all seven destinations with full mocks. Include the drawer both before and after row swipes, rename and confirmation sheets, Daily standup schedule choices and save toast, running job confirmation and Developer swipe. Capture chat permission, interrupted permission recovery, a refused file and model choices as in the [installed scenarios](platforms.md#additional-installed-checks-on-265). On a fresh Code-only install capture the pending ask before Reject, open the repository picker, review a diff and cancel the merge confirmation.
2. The unmodified fast Mac bundle emitted desktop-settings. The temporary Mac XCUITest runner exposed the app menu without the window controls. For the other states use an isolated source export with the same fast profile and loopback seeds. A temporary click sequence in the debug DOM hook used DOM input events, button clicks and Escape with a settling interval between screens. Connect, visit each library list and detail, open the seed and More, submit a mock prompt and Reject. In a separate pass go Back before the permission arrives. In Code open Repository, inspect the seeded ask, Reject, then open Give the sidebar a search box, Diff, Pull requests and New session. These are running WebView captures with test instrumentation. They do not verify native Mac pointer or keyboard behavior.
3. In a fresh `git archive` export run `python3 scripts/capture-gallery.py <desktop logs> <phone logs>` in one invocation, with neither merge nor carry-over. Compare the key set and each value to the last complete nonempty record for that key. Run `node docs/audit.js both` twice on the result. Keep the original checkout for the separate checked-in audit and `node docs/measure-composer.js`.
4. Use Node 22.23.3, Playwright 1.62.1 installed outside the repo, Chromium 151.0.7922.34 (headless shell 1234, SHA-256 `7687bff7cb2db075f250e6d5848bbc8838cac3802ac3952a899c574f8eccab45`), en-US, scale 1 on macOS. This host cannot establish the digest-pinned Linux comparison.

**Pass for capture coverage.** All 49 original phone keys and 21 desktop keys were present. The 76 values matched the last records from 158 complete dumps. Additional keys were `chat-choices`, `chat-confirm`, `chat-toast`, `chats-ask`, `code-list-ask` and `desktop-code-chat-menu`. The last two also appeared in previous fresh runs. The new scratch JSON hashed to `23513cd06966c9f410395da7665cbc5d4457ad50bb963cf540f288f2a9c856e9`. Chromium mounted all 70 original and 76 fresh frames, the latter 54 at 402×874 and 22 at 1440×860.

### Audit outcomes

- **Checked-in gallery passed.** Both themes, 98 phone and 42 desktop states including stress cases. The two known occlusion pairs and two known indicators remain recorded.
- **Mac composer sweep passed.** All 15,552 cases ran across six widths and four roots. The [84 Linux Min findings](#composer-findings) remain open. The stock font environments differ.
- **Fresh gallery failed twice with identical logs.** Each exit was 1 with 418 observations across 108 phone and 44 desktop states, including stress variants. There were 386 occlusions, 16 vertical clipping observations and 16 heading spills. All were on the phone grid. No contrast failures were reported at the audited 402×874 and 1440×860 root 16 cells. Counts include repeated sizes, scroll positions and themes.

| Captured state | Observations | Reproduction and interpretation |
| --- | ---: | --- |
| chat-toast | 348 | Refuse a caption plus file. At 402×874 root 16 the toast covers all nine sampled points of Remove. The Simulator screenshot also shows the toast over the tray. Restore and removal worked after it cleared. The new recovery controls need clearance. |
| chat-choices | 8 | Open Model while recovery and the file are present. At 320×568 root 53 the app scroll height is 648 for 568 available. |
| chat-confirm | 8 | Trigger a Goose permission. The heading spills by 12 px at 320×568 root 53. This state is absent from the checked-in gallery. |
| chat | 4 | With the interruption notice and tool summary, scroll away from the bottom at 320×568 root 53. Jump to latest overlaps the summary. |
| code-list-ask | 12 | With a pending mock ask the floating New session control overlaps a decision button, including at 320×568 root 16. Phase 1 captured this key outside the checked-in store. |
| code-new-picker | 8 | Repositories (3) spills by 49 and 9 px at widths 320 and 360, root 53. The stored picker showed Select model. |
| recipes-detail and recipes-detail-toast | 10 and 20 | At 320×568 root 16 the floating Run action or toast overlaps the Schedule row. This run used Daily standup. The reference used the longer research recipe and a different toast. |

A separate scratch audit added eight earlier records under temporary sample suffixes to preserve repeated keys, after a sample-only input lacked full shell coverage. It exited 1 with 454 observations. It reproduced the 648/568 clipping even with the model sheet closed in the refused-file state. Two-account Settings, the photo tray and the restored composer added no findings. The new findings above require review. Changed content and previously absent states limit attribution to a particular commit.

**Simulator inspection.** In light mode and again with `simctl ui "$UDID" content_size accessibility-large` and dark appearance, the form scrolled, and the focused composer and Send stayed above the keyboard. At the larger size the account controls stacked in one column and the model and effort labels both ellipsized, though the accessibility tree retained Claude Sonnet 5 Off. The unnamed chat Back control noted in Phase 1 remains. VoiceOver traversal and smaller physical screens are unrun.

### Phase 2A layout follow-up

The 418 observations in the [Mac audit](#audit-outcomes) repeat across themes, sizes and scroll positions. They cover eight phone states. The scratch JSON from the Mac is not in Git. Linux tests reconstruct the affected controls from the shared views, the checked-in gallery and synthetic mock data. They use the audit’s styles, fonts and nine-point hit test. Keep the fresh native comparison open.

| Original state | Mac count | Reproduction and regression check |
| --- | ---: | --- |
| chat-toast | 348 | At 402×874 root 16, Remove received 0/9 taps. The notice now occupies its own row. Require 9/9 with the notice visible. Scroll long errors, the tray and the composer independently. Check Restore, Remove and Send. |
| chat-choices | 8 | At 320×568 root 53, a refused file and Restore produced 648 px of content in 568 px. Check the outer height with Model open and closed, plus the sheet actions and the composer after closing. |
| chat | 4 | Place a tool disclosure at the lower edge while reading back. Jump previously intercepted a sample. Check all nine points on both controls, Dismiss and the final line after returning to the bottom. |
| chat-confirm | 8 | The permission heading spilled by 12 px at 320 root 53. Check wrapping without lowering the type scale. |
| code-new-picker | 8 | Repositories (3) spilled by 49 and 9 px at 320 and 360 root 53. Check the heading and picker actions. |
| code-list-ask | 12 | At 320 root 16, Deny received 7/9 taps. Reserve space for New session while a decision is pending. Check both decisions. |
| recipes-detail | 10 | Schedule received 8/9 taps in Daily standup. Keep Run and Schedule reachable together. |
| recipes-detail-toast | 20 | After save, Schedule received 7/9 taps. Give the notice separate space. A recipe without Run also reproduced 6/9 taps on Back at large text. Require all nine on Back and keyboard scrolling through a long error. |

Run `MOBILE_LAYOUT_MODE=full node --test scripts/tests/chat-recovery.js scripts/tests/mobile-actions.js` and `node docs/measure-scroll-bottom.js both`. CI runs both browser files with the picker tests. The [chat cases](../../scripts/tests/chat-recovery.js) simulate the keyboard reducing the visual viewport to 280 px, with a top inset up to 62 px. In the shortest layout, header controls and Jump use a leading column to keep a full transcript line visible. The [action cases](../../scripts/tests/mobile-actions.js) include six phone sizes, four root sizes and both themes. Both sets of browser fixtures use the [same status markup](../../scripts/tests/phone-fixture.js) as the [mounted test](../../src/app/tests.rs). Check actual keyboard transitions, narrow transcript wrapping, long model labels and VoiceOver on device.

**Linux comparison.** In a disposable export, add eight reconstructed states and five samples from mounted shared views under distinct keys alongside the original 70. The pre-change probe of those additional samples produced 730 observations (682 occlusions, 24 vertical clips and 24 heading spills). The overlapping samples differ from the Mac input, so these counts cannot be compared directly to 418. The full scratch run with the layout corrections reported no new findings and exited 1 because it no longer saw `div.toast >> button.icon-btn.back`. The no-Run recipe still rendered. Removing only that obsolete exception made the original two-theme audit pass with one known occlusion pair and two known indicators. The remaining pair concerns Load more on Chats.

**Additional status check.** A separate probe limited the run to those 13 extra samples and their stress variants, applying the final notice markup and interruption text. It printed no geometry or contrast observations. It exited 1 because those samples alone never exercise the three allowances from the original gallery. The full gallery remains the gate for those allowances. The browser fixture at `1b2754f` also checks the sibling order for a captured notice. The visible message now leaves the Tab order behind a modal or drawer. Chromium still exposes one polite status containing the message. The timeout pauses while the message has keyboard focus and restarts on blur. Native announcement timing is unverified.

**Composer diagnostic.** The [batched Linux comparison](#composer-findings) measured all 15,552 labeled cases before and after the layout changes. Both logs were byte-identical. Both exited 1 with the same 84 Min findings. This diagnostic reuses a browser page per width and root. Repeat the stock script on the Mac and in the pinned environment.

**Rerun at `f87059e`.** The [Mac report](mac-verification-results.md#visual-checks) records [the capture procedure](#capture-and-repeat) on the corrected installed app and the development desktop. Keep each repeated sample separately in scratch storage, compare the original keys, check all eight affected states and run both themes twice. Record the digest-pinned comparison separately. Neither the checked-in captures nor their reference hashes changed.

### Phase 2A fenced code and Session settings

The Mac captured 55 phone and 22 desktop states, including every original key. The earlier 418 observations across eight states did not recur. Both fresh audits reported 64 horizontal overflow observations on the Bash line, with 128 on each augmented run including repeated states. The document, app and transcript stayed within the viewport. In both themes the checked-in gallery passed. The Mac stock composer sweep passed 15,552 cases.

**Fenced code.** Send `notool` with a text attachment in the seed. Open More and the mode picker separately. Inspect `chat-menu` and `chat-picker` at width 320 with root 23 and widths 320, 360 and 375 with root 53. The command extends past the screen inside an auto-height code block. Both axes computed to auto, which the audit cannot distinguish from unintended page spill. The [Markdown rule](../../assets/shared.css) now declares the horizontal scroll axis explicitly and lets the block grow with all its lines. The audit and allowances are unchanged.

In an isolated Linux export insert the [mock command](../../crates/mock-goose-server/src/turn.rs) as a Bash fence in the assistant Markdown of both captured states. The two-state probe including long text and both Jump positions reproduced all 64 findings before the fix and zero afterward. Both limited runs exited 1 because these two states omit the three known ledger entries. Only the full gallery checks those entries. The [browser regression](../../scripts/tests/chat-code-block.js) checks both ends, multiline height, no page spill and a fitting 440 root 16 control. A separate Chromium touch simulation at 320 root 53 moved the code block 94 px, bringing its right edge from 386 to 292. A vertical swipe over the command moved the transcript from 633 to 767 and left the code block at horizontal offset 94 and vertical offset zero.

**Session settings.** The [design](../design.md) allows the single-line chip to truncate and relies on the sheet for the full value. At 320 root 53 the sheet gave 212 px to a 289 px Goose model and a 340 px Code model. Wrapping alone left searchable choices compressed to 48 px with text outside the button. Scope wrapping and intrinsic choice height to Session settings. The [browser tests](../../scripts/tests/session-settings.js) use the original sheets with the new marker and representative short and searchable choice lists. Check both themes at 320, 360 and 402 root 53, including the first and last lines of names with a shared prefix. The [mounted test](../../tests/behavior/cross_feature/session_settings.rs) verifies the marker in both views, the full names and the single opaque ID sent on selection.

**Installed rerun required.** Check the two shell captures and repeated samples using [the same procedure](#capture-and-repeat). Keep the Bash reply in both affected states. With sheets dismissed, swipe the code horizontally until the end is visible, then vertically over it to move the transcript. Check that the app itself stays put horizontally and all lines remain readable. Open Session settings on Goose and Code at accessibility size. Read the model and effort, distinguish similar choices, and verify Back and search remain reachable where present. Record Simulator and physical-device evidence separately. Preserve both original capture hashes and the independent pinned comparison.

**Linux composer comparison at `d0c897f`.** The batched diagnostic used the same styles as the reviewed build, with only comment differences. The full 15,552-case output was byte-identical to the earlier Linux log. It still exited 1 with the same 84 font-sensitive Min failures. The two full Linux gallery audits are separate checks.

**Full audits.** The unmodified `node docs/audit.js both` passed against the original gallery with 98 phone and 42 desktop variants. A disposable export retained those keys and added the two fenced-command states plus Goose and Code settings sheets with the new markup. The same audit returned 0 on 106 phone and 42 desktop variants. Both runs reported no new geometry or contrast issues with one known occlusion pair and two known indicators. The supplemental shell wrapper returned 1 after printing the Node status and clean report. An empty `set -e; exit 0` command reproduced that wrapper status. Both original capture hashes match. The supplemental input is synthetic and was followed by the [installed rerun](mac-verification-results.md#phase-2a-a6c9dc7-02).

### Timestamp contrast and Code Output

The [Mac comparison at a6c9dc7](mac-verification-results.md#capture-and-browser-checks) collected 148 complete dumps. The 80 final keys included every original key. Two audits each of the 80-key and 91-key variants returned 16 contrast observations per run. The set of 125 distinct captures and four additional SE samples returned the same 16 plus eight intercepted taps in each run. The original reference was clean. Neither regression required a baseline change.

- **Goose.** Wait at least 600 seconds between turns in the seed, then trigger a tool permission. Preserve the timestamp in `chat-confirm`. Check the 12 px span inside `.timemark` at 402 × 874 root 16 under system and explicit themes, with and without the backdrop. The text needs 4.5:1. The measured ratios were 2.20:1 in light mode and 2.87:1 in dark mode.
- **Code.** Reject the pending request in “Tighten the composer's chip row”. Retain both the resulting chat and the reopened chat before visiting another row. At 320 × 568 root 23 scroll to the top so Jump appears. A tap near (260, 432) opened Jump instead of Output. Test the summary after bringing it fully into view and verify that every sampled point hits Output. Check Jump separately, with and without Diff and Pull requests.
- **Linux reproduction.** In a disposable export insert the gap marker between messages in the captured Goose chat. Rebuild the Code transcript from the [mock seed](../../crates/mock-opencode-server/src/state.rs) using the captured user, assistant and completed tool elements. Remove the action row because this seed has no diff or pull requests. The reconstructed chat had 321 px of travel. The two-state probe returned 16 contrast findings and four occlusions on one Code sample across both themes and text variants. The limited input also missed the three unrelated reference allowances. Keep the full two-shell audit as the gate.

**Linux fixes at `d30e8b3`.** [Timestamp tests](../../scripts/tests/chat-timestamp.js) measured 5.02:1 in light mode and 7.75:1 in dark mode with both theme paths. The span uses the secondary text color and stays at 12 px. [Code tests](../../scripts/tests/code-jump.js) exercise the app listener at 48 and 49 px from the bottom. Jump has a 52 px row while reading back. In short viewports it sits beside the actions or composer. A pending attachment raises the height threshold for that placement.

At 320 × 568 root 23 a short scroll fully revealed Output. All nine samples reached the summary in each theme and a touch opened it. Jump also received nine hits and disappeared on return to the bottom. Send kept its position. A first draft clipped Send with actions and a pending file at root 53 and a 20 px top inset. The added test now confirms that the transcript and Send keep their bounds and both buttons receive all nine hits.

The unchanged audit passed on the original 98 phone and 42 desktop variants and a disposable copy with both reproductions (102 phone and 42 desktop variants). The one known occlusion pair and two known indicators remain. The 15,552-case batched composer log was byte-identical to the prior Linux diagnostic, including 84 Min failures and exit 1. Repeat the stock sweep on Mac and the fresh capture checks on both running shells.

**[Mac rerun at 08e0d8c](mac-verification-results.md#phase-2a-08e0d8c-03).** Real gap timestamps measured 5.02:1 and 7.75:1. Output opened by touch before and after scrolling, with and without actions. The captured post-rejection and reopened chats both reached 9/9 hits for Output and Jump. The listener switched at 49 px. All 15,552 stock composer cases passed. The 79-key fresh set and 123-key expanded set each passed twice with identical output within each pair. All original keys remained and none of the 418 layout, 64 Bash, 16 timestamp or eight Output observations recurred. No baseline or allowance changes.

### Code keyboard case for IOS-02

A separate Chromium probe on the original and proposed sheets used `code-chat` at 320 × 568 with `--vv-height` set to 280 or 320 px. At root 53 and height 280, Send received zero of nine hits both before and after the Jump change. With the action row it started at y=353, without the row at y=286. At height 320 it still missed with the row present. At root 23 it received nine of nine in all four configurations. These are synthetic keyboard sizes. [Phase 2B Task 8](../superpowers/plans/2026-12-12-code-and-mobile.md#task-8-exercise-native-controls-and-independent-services) owns installed reproduction and correction. Do not infer physical keyboard behavior from the standalone Jump check.

**[Installed failure at 08e0d8c](mac-verification-results.md#ios-02-keyboard-constraint).** In the sidebar search Code chat with Diff and Pull requests, attach a 24-byte text file, focus the composer and enter a caption at maximum text size. The keyboard toolbar began at y=481 while Send occupied y=495–536. Without a file Send occupied y=414–455. Dismissing the keyboard restored the action. Verify the file and caption can be sent once while the keyboard remains open.

**Browser correction at c64c557.** Short Code views place navigation beside the transcript and Send beside a vertically scrollable draft. Scroll within the composer to reach the chips and attachments. [The regression](../../scripts/tests/code-jump.js) uses 320 × 280 and 320 × 320 with and without actions, plus 320 × 280 and 402 × 481 with a file and actions. It checks controls, unchanged text size, transcript space, preserved draft and keyboard dismissal. The insets are simulated. Check native touch, software keyboard and Send bounds on iOS.

## Thinking at the transcript boundary

**Phase 2B sign-off.** [Trial 12](mac-verification-results.md#phase-2b-0b203fb-12) on `0b203fb` passed all 81 fresh keys twice, including the 70 original keys. Both expanded audits of 123 keys exited 1 with the same eight findings on Thinking samples 15 and 16 at 360×800 in both themes and text variants. Each retained 6/9 fractional hits before scrolling and 9/9 after scrolling. All 24 touchscreen taps opened Thinking without unrelated actions. No thresholds or baselines changed.

**Owner-approved nonblocking follow-up.** The eight fractional hits reproduced with the older `08e0d8c` stylesheet. All 24 touchscreen taps opened Thinking and scrolling restored 9/9 hits. Keep the raw audit failures and repeat the comparison at sign-off. Reopen as blocking for changed geometry that worsens reachability, additional findings or any missed action. The historical holds below record the earlier trials.

[Mac report phase-2b-c64c557-01](mac-verification-results.md#phase-2b-c64c557-01) passed the original gallery, both fresh audits, all 60 browser tests and 15,552 composer measurements. Both expanded audits of 179 entries flagged the same eight samples. Reject the chip-row permission, reopen, send two lines (`pnlc` and `go`) and retain the two tool-reply states with Diff and zero pull requests. Read from the top at 360 × 800, root 16, in both themes with ordinary and long text. Thinking returned 6/9 hits beside the action row and 9/9 once fully scrolled into view. The older `08e0d8c` stylesheet reproduced the finding. Preserve the expanded samples and check actual taps as well as hit geometry before closing this observation.

The [touch regression](../../scripts/tests/code-jump.js) reproduced 6/9 before scrolling in both themes. The summary spanned y=634.125–654.125. The transcript ended exactly where the action row began at 652. At y=651.125 Chromium returned the action row for each of three fractional probes, but Playwright touchscreen taps at all three positions opened Thinking. Once scrolled fully into view it received 9/9 hits. A temporary 8 px overlap failed the test in both themes. Touch targeting and fractional DOM hit testing can differ. This evidence does not close the expanded audit. Repeat on the retained Mac states with the original audit, including long text, before sign-off. No CSS, allowances or reference images changed.

[Mac repeat at a34d313](mac-verification-results.md#phase-2b-a34d313-02) passed 62 browser tests, 15,552 composer cases, the original gallery and both fresh audits (56 phone and 24 desktop keys). Both expanded runs (93 phone and 41 desktop keys) retained eight identical 6/9 findings at y=651.125. All 24 corresponding touchscreen taps opened Thinking without another action. Once scrolled, Jump and Thinking each reached 9/9 and all eight additional taps worked. Keep the fractional findings open for review. No baseline or threshold changed.

## Desktop Code creation notices

[Third Mac run](mac-verification-results.md#phase-2b-1b7bb8a-03) passed all 70 original keys twice. The uncertain-create and preparing-workspace states added 468 window-control, 576 input and 36 Jump findings across configurations. Recheck both at 480 × 560 with navigation closed and inspector open, then run the complete audit twice. Keep the eight expanded Thinking findings separate. Touch still passed 24/24. Preserve originals and audit thresholds.

Linux reproduced 1,168 findings using two synthetic additions to a disposable gallery with the previous styles. The simulated composer also exposed Repo and Branch. The revised desktop rules passed the unchanged two-theme audit on the extended gallery (98 phone and 46 desktop states including stress variants). The original gallery passed separately. The narrow desktop regression now checks the live region, sidebar, input, notice and Jump. This does not replace a fresh Mac capture.

[Mac trial 04](mac-verification-results.md#phase-2b-2777262-04) cleared the preparing-workspace notice and all original keys. Both fresh runs reported 192 input overlaps on `desktop-code-list-toast-compose`. Expanded runs added the eight earlier Thinking probes, with all 24 actual taps still working. The failed-create path retains a four-row draft in the Code home dock. At 480 × 560 with navigation closed and inspector open the input received 8/9 hits. A reconstructed dock reproduced overlap in all 12 focused configurations. Verify both the expanded dock and the separate new-session form on the next capture.

At `c49540b` the desktop toast also reserves space below the home dock. The reconstructed list, full-pane form and chat passed all 36 focused configurations, including 9/9 hits with navigation closed. No gallery or threshold changed. Repeat on the actual failed-create DOM before closing the finding.

[Mac trial 05](mac-verification-results.md#phase-2b-f0fbbd4-05) cleared the desktop creation notices in the fresh captures. All 70 original and 82 fresh keys passed. The 131-key expanded audit repeated eight Thinking findings across two runs, with six of nine hits before scrolling, nine afterward and 24/24 successful touchscreen taps. Keep both samples and the original threshold pending resolution.

[Trial 06](mac-verification-results.md#phase-2b-0c79ca3-06) passed 80 browser cases, 15,552 composer measurements, all 70 original keys and 81 fresh keys. The 139-key expanded audit failed twice only on the eight known Thinking samples. All 24 taps opened Thinking, with 9/9 hits after scrolling. This matches the documented follow-up.

## Large-text Code attachments

[Simulator request 19](mac-verification-results.md#phase-3-3803aab-19) showed partially clipped labels. The [Chromium touch test](../../scripts/tests/code-jump.js) uses a synthetic 24-byte mobile-fixture.txt, a 53 px root and both themes. With 481 px visible at 402 px wide, a horizontal swipe exposed Remove. With 332 px visible at 375 px wide, the same swipe left only six of nine probes on the button. Scrolling the composer vertically brought the whole button into view. In all four configurations Remove received nine of nine hits, a tap dismissed the fixture and Send was reachable again with nine of nine hits. Disabling horizontal scrolling on the tray broke the test.

This checks gesture reachability in a captured layout with simulated keyboard insets and a test click handler. Confirm native controls separately at the freeze milestone. The label observation remains open.

## New Code form at release

The three installed captures `code-new`, `code-new-picker` and `code-new-toast` share the new-session form. The mounted test and the browser notice tests identify its task field through the form label or prompt. The two internal CSS classes can therefore change independently of those tests. The [release candidate change](https://github.com/PhillipChaffee/goose-phone-app/commit/d3359061a42a3f5535512976ce327f245d587e7a) updates the Rust form, stylesheet and composer measurement together.

### Installed release captures

The owner authorized publication of only the two reviewed, mock-only files on a separate branch. These results describe the installed release candidate before the list spacing change. The [integration candidate](https://github.com/PhillipChaffee/goose-phone-app/commit/576ae0c996e2527badbacaae19771e01b919287a) pairs the form selectors with both unchanged files.

The [signed Mac report](mac-verification-results.md#phase-10-c004dd9-34) ties the [two-file capture commit](https://github.com/PhillipChaffee/goose-phone-app/commit/e955b366135e03a909d58b50c29b832492091140) to the debug executable built from `c004dd9`. On iOS 26.5, 45 Goose dumps and 29 Code dumps produced 52 keys. The Mac checked each body against the final complete dump for its key. Both file hashes matched the report. In a separate checkout, `python3 -B scripts/capture-gallery.py --render` regenerated identical HTML.

Two checks against the previous 52-key store agreed. No keys were added or removed. The four permission choices and completed Bash reply passed. The HTML loaded all 52 frames at 402 × 874 in each theme with the six stylesheets in application order. Every earlier accessible label was retained. Across 28 screens, all 98 list rows had the visible title and its keyboard button inside the same tap target, with separate controls for Deny and Approve. The three New Code states used the new selectors and kept their form and discard labels. The model sheet offered three choices. The uncertain-creation notice retained its list of sessions.

Seven pairs share identical markup, including the Chats and Code list swipe states. [The capture code](../../src/domdump.rs) uses the live scroll offset to name the state. Serializing the markup omits the offset. Use the installed gesture checks for swipe behavior. The pull-to-refresh and scroll-bottom diagnostics matched the earlier logs byte for byte.

### List controls at large text

The refreshed gallery exposed a problem that the older markup could not show. The Phase 8 row made the leading tile a keyboard button. The primary action still floated over the scrolling list. At 360 × 800 with 53 px root text, the New session button filled the area from x=16 to 344 and y=670 to 780. The second Code tile occupied x=29 to 69 and y=724 to 764. All nine sample taps in the tile went to New session. Extensions had the same overlap. The first full audit recorded 12 findings across normal, swiped and long-label states in both themes. At 402 × 874 with a long title, New chat also covered part of Load more, a previously recorded exception.

The corrected stylesheet at `6120710` reserves space for the primary action below each scrolling list, as it already did for permission decisions. At 360 × 800 the list ended at y=662. New session stayed at y=670. After scrolling, the tile received the tap. Chromium 151 and WebKit 26.5 on Linux each checked 480 layouts and 2,304 controls across six sizes, four text scales, both themes, original and long labels. It included the Skills list as a control without a floating button. No visible tile was behind the primary action and every checked button received all nine sample taps after centering. The unchanged audit then failed only because it still required the old Load more overlap to reproduce.

A separate touch check exercised Code, Extensions and Load more in Chromium and WebKit. It included a compact screen with a 20 px top inset and a taller screen with 62 px above and 34 px below. The previous layout let the floating action intercept all seven sampled presses that fell inside the scroll area before scrolling. With the correction, the list stops 8 px above the action. Each formerly obscured target is below the initial scrolling viewport. Scrolling it into view and pressing it, then pressing the primary action, reached the intended controls in all 12 combinations. The button retained 20 px of clearance above the bottom inset. These measurements use the installed markup and simulated insets in Linux browsers. They establish which element received the event. Installed navigation is checked separately.

The owner approved the list fix and removal of the sole `button.fab >> button.btn.secondary.grow` exception. The indicator list and all measurement rules stayed unchanged. On the corrected candidate [`576ae0c`](https://github.com/PhillipChaffee/goose-phone-app/commit/576ae0c996e2527badbacaae19771e01b919287a), `node docs/audit.js both` exited 0 with no remaining overlap exceptions. It measured 104 screen variants across six phone sizes, four text sizes and both appearances. Twenty variants also covered the scrolled position. The contrast checks passed at 402 × 874 with 16 px root text through the system setting and explicit theme override, subject to the existing thinking-indicator exception.

In disposable pages the unchanged geometry check ran first with the corrected stylesheet, then with the two previous selectors and finally with the correction restored. The old selectors alone produced one missed sample out of nine on Load more and nine out of nine on the Code and Extensions tiles. The check reported zero issues before and after that reversal.

**Installed on iOS 26.5.** The [signed check](mac-verification-results.md#phase-10-576ae0c-37) used a third-generation iPhone SE Simulator at 375 × 667 points with accessibility XXXL in light mode. After scrolling, a center tap on each lower tile opened its own transcript. The Code tile cleared New session by 190 points. The Chats tile cleared New chat by 73 points. Each primary button stayed fixed during scrolling and opened the expected form or empty composer. Load more cleared New chat by 20 points and a tap revealed the next page. This SE has a Home button. The specific XXXL list probe did not check a phone with a home indicator.

Across the eight keyboard configurations on iPhone 17 and SE, the field cleared Done by at least 77 points in all 53 observations. The minimum action clearance was 32 points on iPhone 17 and 15 on SE. New session wrapped legibly on SE at XXXL. Titles and the filename could still truncate. The Code observer received the full name and all 24 bytes. VoiceOver focus order remains unverified.

### Command output in chat

The independent browser tests initially passed 115 of 116 cases. The older chat menu and picker each had one assistant reply without a Bash block. Each fresh state already contained the completed command. The scrolling test inserted the same command in the first reply and its document-wide lookup found two blocks. A separate inspection of the unmodified captures in Chromium and WebKit found one original block in each. In both browsers it scrolled horizontally in the 16 large-text combinations, fit in the four normal-text combinations and kept the transcript within the viewport.

The owner approved measuring the Bash block the test inserts. [The updated test](../../scripts/tests/chat-code-block.js) returns that node from the page and measures it directly before and after adding two lines. The existing captured reply stays in place. The two states, two appearances, five size and font combinations and all assertions are unchanged. The focused test passed all 20 combinations. In a disposable copy of the dark chat menu at 360 × 800 with 53 px root text, both replies were present. Disabling horizontal scrolling on only the inserted block changed its measured overflow from auto to hidden. Restoring it recovered all original measurements.

The [browser test revision](https://github.com/PhillipChaffee/goose-phone-app/commit/4a0ccce07b4a4e8eb6fb4327d4c462d34a281ea9) differs from the native candidate only in that test. All nine browser modules passed in full mode with 116 passes, zero failures, zero skips and all five 48-cell layout checks. The test process returned 0. The surrounding shell reported 1 after explicitly exiting, which also reproduced with `set -e; exit 0` alone. The saved process status, result counts and raw output digest were rechecked separately.

### Release composer checks

The original `0641583` passed `node docs/audit.js both` twice in the [pinned environment](#pinned-linux-environment) with identical output (SHA-256 `6ce841b150893c7d6dd2598088ce3e55969a405f673ad6c20cf75a1b8b6091eb`). Both full `node docs/measure-composer.js` runs exited 1. They reproduced the [84 previously recorded Min-label failures](#completed-pinned-comparisons) in 15,552 layouts. Both raw logs had SHA-256 `a901e5d0861e30fb3932711b063bff5ca4b5d6b67acce44d4e894617cb5d3347`. The candidate’s 402 px, root 16 px subset passed. The [disposable overflow control](#send-overflow-control) failed with exactly one new Send finding at 439/402, 37 px outside the viewport.

The full run on `6120710` also exited 1. The output matched both original logs byte for byte, including every label, dimension, position and failure. All 84 Min findings remain open. No additional finding appeared in this measurement. The refreshed gallery and its separate list and chat checks have their own results above.
