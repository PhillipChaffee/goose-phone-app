# Installed phone checks

## Phase boundary smoke check

Follow the [milestone policy](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#simulator-milestones). Use one clean revision, one unseeded debug build and a disposable English iPhone 17 Simulator on iOS 26.5, Large text, light appearance, software keyboard. No Photos or Files setup, video, performance collection, negative-control build, full pilot or configuration sweep for this check.

| CASE | Only mock to start | Pass condition |
| --- | --- | --- |
| `IndependentBackendTests/testGooseWithUnreachableCode` | G | Code is unavailable. Goose opens the seeded chat, sends one `notool` prompt and finishes the answer with one transcript copy. |
| `IndependentBackendTests/testCodeWithoutGoose` | C | Code connects independently and sends a single text-only message with keyboard and action controls available. |

Use [fresh mocks](#fresh-mocks-for-one-method) and the [installed test command](#installed-test-command) below once per row. Stop the other backend and reinstall the same build between methods. Record the SHA, environment, two results and first failure in one report. Require two executed cases with no failures or skips. Keep any blocked result explicit. The full setup and additional observations below apply at baseline freeze and release.

## Simulator trials

Use the [functional matrix](performance.md#functional-matrix) for installed
milestones. It assigns the pilot and four standalone methods to iPhone 17 Large
light, keyboard and follow to eight configurations, and each of the three
Code keyboard methods to iPhone 17 Large light and SE Accessibility XXXL dark.

Use a dedicated English Simulator and an unseeded build of `com.goosemobile.app`.
Enable the software keyboard, finish the slide-to-type tutorial in a setup
launch and check Done. Disable host pasteboard sharing on the disposable
Simulator. The driver pastes synthetic multiline text because Return submits.
In On My iPhone, put just one `mobile-fixture.txt` in the picker’s starting
folder. Its 24 UTF-8 bytes are `Mobile keyboard fixture!` without a newline.
Check Files access during setup. Preserve any failed trial and its retry
separately. An inaccessible picker, missing keyboard or empty suite is a gap.

Build both mocks with `cargo build --locked -p mock-goose-server -p mock-opencode-server --bins`.
Start fresh processes per method in separate terminals with stdin open.
Use default full fixtures and synthetic credentials, with all mock overrides
unset except those shown. Set `RUN_DIR` to a fresh private absolute directory
outside Git per trial. Start each required mock once. Stop them after that trial.
Leave unused ports unbound. The mock event file records Goose methods and
synthetic session IDs only. Restrict console output and xcresults to the test host.

```bash
# G
MOCK_PILOT_LOG="$RUN_DIR/events.jsonl" target/debug/mock-goose-server 3285
# G-refresh
MOCK_FAIL_SESSION_REFRESH_ONCE=1 MOCK_PILOT_LOG="$RUN_DIR/events.jsonl" target/debug/mock-goose-server 3285
# G-abort
MOCK_DIE_ON_CLOSE=abort MOCK_PILOT_LOG="$RUN_DIR/events.jsonl" target/debug/mock-goose-server 3285
# C
target/debug/mock-opencode-server 4399
```

| CASE | Mocks | Observable result |
| --- | --- | --- |
| MobileTests/testKeyboardAndFollow | G and C | Goose completes a turn before Code is configured. During a second turn the draft survives Done, Jump, refocus and Stop. Jump works with the keyboard up after Stop. Code sends one caption with a file in sidebar search with both actions. |
| MobileTests/testDrawerAndRefresh | G-refresh | One failed refresh retains page two. Two subsequent pulls each restore page one. All seven headings match. Both rows survive swipe cancellation and Back. |
| MobileTests/testPickerCancellation | G | Cancelling Files leaves both lines. Selecting the sample adds one removable file. Removing it preserves both lines. Zero prompts. |
| MobileTests/testResumeDuringApproval | G-abort | One request remains after Home and activation. After termination, reconnect and replay show the original prompt once, a loss notice and no live permission. |
| IndependentBackendTests/testCodeWithoutGoose | C | Code alone sends one text-only caption in sidebar search with both actions. |
| IndependentBackendTests/testCodeWithFileWithoutGoose | C | Code alone sends one caption with the file in sidebar search with both actions. |
| IndependentBackendTests/testCodeWithUnreachableGoose | C | Goose connection fails. Deny the synthetic Code permission and send in the chip-row chat without actions. |
| IndependentBackendTests/testGooseWithUnreachableCode | G | Code reports a failure in Settings. Goose receives one prompt and completes its answer. |

### Fresh mocks for one method

The optional helper below starts the mocks in the table for one `CASE`. It also supports `GooseTests/testConnectSendReplayAndSwipe` with Goose alone. Stop the performance controller and any ordinary mocks first. Set `RUN_DIR` to a **new** path outside Git. The helper creates it under an existing parent, rejects reuse, clears inherited `MOCK_*` options and checks that unused service ports are free at startup.

```bash
python3 scripts/performance-fixtures.py functional --case "$CASE" --run-dir "$RUN_DIR"
```

Wait for the JSON line naming the case and listening ports. Keep this terminal open through all app launches and observer checks in the method. For a relay, pass `--goose-port 0` or `--code-port 0` for each observed service in the case. Point its independent relay at the reported loopback port and bind the app-facing relay on 3285 for Goose or 4399 for Code. Keep absent services unbound. The helper does not start observers, install the app or validate results. Keep the [pilot before and after checks](platforms.md#reproduce-the-trials) separate. Finish the observers and press Ctrl-C in the helper terminal before starting the next case.

### Installed test command

Run one method per clean install and fresh mock. The [Code stream](../../crates/mock-opencode-server/src/turn.rs)
uses the same message and part IDs for every reply. A second send in the
same session updates the previous reply in place. The file and text-only
checks therefore run separately. The scheme includes the pilot, so scope
the invocation explicitly. Only the restart test keeps its installation
across launches. On the dedicated Simulator remove the previous test
installation before the next method. Skip uninstall on an empty Simulator.

```bash
: "${UDID:?}" "${APP_BUNDLE:?}" "${CASE:?}" "${RUN_DIR:?}"
xcrun simctl install "$UDID" "$APP_BUNDLE"
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  "-only-testing:GooseUITests/$CASE" -resultBundlePath "$RUN_DIR/Phone.xcresult"
```

Require one executed case with zero failures and skips per row. Record commit,
OS, model, theme, text size, screen, keyboard, toolbar and control frames in
points. The driver attaches native bounds. Record `visualViewport.width` and
`visualViewport.height` separately in Web Inspector during editing and after
Done. In a disposable build force follow during read-back and require the
streaming test to fail when a subsequent chunk moves the reader or hides Jump.
Discard that build before counting a clean run.

The timed Goose prompt is exactly `slow notool paragraphs`. Expect 40 numbered paragraphs at 800 ms intervals unless stopped. Check that WebKit exposes separate static texts starting at Line 1. During read-back verify that Line 1 and a visible numbered paragraph stay fixed while the next line arrives. After Jump verify that the newest line settles inside the transcript and Stop prevents Line 40. If accessibility groups the lines, record the actual labels and bounds before diagnosing the app. The original `slow notool` fixture still produces one continuous paragraph.

Count `session/prompt` per session and check the restart has another
`session/load`. For Code, compare request counts and exact attachment bytes
on the mock host. Compare permission response counts before and after resume,
termination and Dismiss. The Goose pilot log omits permission replies and
Code traffic, so keep these checks open without independent mock observations.
Run `python3 scripts/test-inventory.py one standalone_backends_keep_credentials_separate`
for endpoint and authentication assertions. Retain counts and match results
only, with no credentials, raw requests or headers in the report.

## Device mock routes

The Swift driver checks the mock origins needed by each method before launching the app. Simulator runs always use loopback and ignore device configuration. On an authorized, separately provisioned test phone, use only authenticated private routes to the same isolated synthetic services. Keep the listeners on Mac loopback. Keep address values, signing details, raw XCTest output and recordings on the test host. Never point the suite at a live service or the production installation.

| Test runner environment | Mac loopback destination |
| --- | --- |
| `PILOT_MOCK_URL` | Goose on 3285 |
| `PILOT_CODE_URL` | Code manager on 4399 |
| `PILOT_CONTROLLER_URL` | Workload controller on 4385 |
| `PILOT_RECOVERY_URL` | Recovery proxy on 4386 |

Use a distinct HTTPS DNS origin per service, with an optional port and no credentials, paths, query or fragment. Set the values locally with the `TEST_RUNNER_` prefix when invoking xcodebuild. The driver checks syntax and rejects redirects from the controller. Independently verify network isolation, authorization, WebSocket forwarding and correct destinations before use. For the unavailable-peer controls, leave that service down behind its dedicated test route. A Code-only case requires no Goose origin. The controller is required only for performance methods.

Run the offline route checks on a Swift host with the following commands. No Xcode destination, service or credentials are required.

```sh
swiftc -warnings-as-errors tests/ios/Driver/MockRoutes.swift scripts/tests/mock-routes.swift -o "$RUN_DIR/mock-routes"
"$RUN_DIR/mock-routes"
```

## Device matrix

For the manual observations below, use a small SE and a large Simulator, light and dark, Large and Accessibility
XXXL. Repeat on a separately provisioned development iPhone with a private
route to disposable fixtures. Preserve the production install. See [device mock routes](#device-mock-routes) for the XCTest cases.
Keep manual hardware checks for observations unavailable to XCTest.
Record a result per combination and per picker, permission and transport.

| ID | Setup and action | Required observation | Result |
| --- | --- | --- | --- |
| IOS-01 | Open all seven drawer entries. Back out of a chat. Cancel a short swipe and cancel Delete on the certificate row. | Correct heading and list, no accidental open or deletion. Check the unnamed menu button separately with VoiceOver. | Simulator and iPhone unrun |
| IOS-02 | Edit two lines, dismiss and refocus. Repeat Code sidebar search with and without the file and chip row without actions. Scroll inside the constrained composer. | Draft survives. Input, removal, Send or Stop and latest line remain reachable. One prompt per intentional send with exactly the selected bytes. | Simulator and iPhone unrun |
| IOS-03 | In overflowing Goose and Code history, scroll up during output, wait for more text, tap Jump and continue editing. | Stable reading position until Jump, newest line visible afterwards and following resumes. Check Jump and Output independently at maximum size. | Simulator and iPhone unrun |
| IOS-04 | Load page two, return to the top and pull with G-refresh. Repeat after failure and success. | Error leaves rows usable. Successful refresh replaces the list. Inspect spinner disappearance each time because its SVG is hidden from accessibility. | Simulator and iPhone unrun |
| IOS-05 | With a draft, select, remove and cancel separately in Photos, Camera and Files. Deny access where prompted and repeat. | Only the chosen item appears. Cancellation and denial preserve the draft and send nothing. | Photos, Camera, Files and denial unrun. Camera requires iPhone |
| IOS-06 | Background and resume, then force quit during approval and separately during a turn. Relaunch and reconnect. | Correct server history, interrupted work identified, one original prompt, no repeated decision. Dismiss grants nothing. | Simulator and iPhone unrun |
| IOS-07 | During a turn disconnect networking, restore it, switch Wi-Fi to cellular and separately interrupt a route without closing the socket. | Detect stale connection, restore the correct chat and draft, reconcile replay without duplicate messages. | Loss and stale connection unrun. Cellular unrun on iPhone |
| IOS-08 | Repeat both themes and sizes with VoiceOver. Traverse drawer, Back, composer, Thinking, Jump and permission controls. | Readable labels, meaningful focus order and independent activation without obstruction. | Simulator and iPhone unrun |
| CROSS-07 | Complete Goose and Code independently with the peer blank and then unreachable. Repeat together. | A peer failure leaves the working chat usable. Only the intended endpoint receives each credential. | Installed runs unrun |
