# Goose Mobile review findings

The test plan comes first. Each review below records the revision, evidence and how to verify proposed changes.

## Tests to establish before refactoring

Based on `0641583` · Proposed work before refactoring · [Test layout](#where-tests-live) · [Refactoring sequence](#refactoring-sequence-and-full-lint) · [Code quality](#code-quality) · [Performance test plan](#performance-test-plan)

**The goal is zero edits to the behavior tests during a pure refactor.** Before moving code, run the same phone journeys against the original app and record what the user sees and what the server receives. Repeat them unchanged after each move. Add cases for risks identified by later reviews. Passing tests protect the behaviors we cover. They cannot rule out every regression.

### Agreed scope and priorities

- **Goose is primary for now.** Test the full Goose experience with no Code server configured. Code is secondary and remains in scope, including standalone use. Revisit the ordering if product priorities change.
- **iOS comes first.** Run the installed app in Simulator on the Mac and repeat device-dependent cases on an iPhone. Retain Android compatibility checks. Desktop remains in development with regression checks for shared changes.
- **The project owner decides what to simplify or remove.** Reviews may flag candidates and explain trade-offs. Keep each feature and its tests in scope until the owner explicitly decides otherwise.
- **Use both mocks and a real private Goose server.** Run repeatable tests against isolated mocks. Use the [real-server checks](#real-goose-server-checks) to verify compatibility with the deployed server and private network.

[Core](#core-functionality) · [Goose](#goose-features) · [Code](#code-features) · [Mobile](#mobile-behavior) · [Cross-feature](#cross-feature-behavior) · [XCUITest](#live-ios-tests-on-the-mac-with-xcuitest) · [Refactoring criteria](#when-refactoring-can-start)

### Functional test inventory

These are agreed test targets. Each ID tracks planned coverage and may require several tests. As tests are added, link the automated tests or manual steps to their IDs and record the revision, platform, result and any open finding.

For every applicable case, check all five scenarios.

| Scenario | What to verify |
| --- | --- |
| Success | The user sees the intended result and the server receives the right action and data. |
| Failure | Invalid input, a refusal or an unavailable service produces a clear error. The UI never claims success. |
| Interruption | Drop the connection, background the app or terminate it while work is pending. Check what completed and what remains uncertain. |
| Recovery | Retry, reconnect or reopen. The app reconciles with the server without duplicating messages, approvals or other actions. |
| Isolation | Repeat with another chat, server or account. Its drafts, data, credentials, permissions and progress stay separate. |

#### Core functionality

Run shared cases on Goose first, then on Code wherever supported.

| ID | Area | Expected behavior |
| --- | --- | --- |
| CORE-01 | Connection | Configure the server URL, working directory, credentials and optional certificate pin. Exercise both Test connection and Save & Connect with valid settings. Reject invalid credentials and mismatched pins, report unavailable servers and recover after reconnecting. A wrong pin must block credential transmission on both paths. |
| CORE-02 | Sessions | Create, list, page through, search, resume, rename and delete chats. The latest search wins. Cancelled or refused deletes leave the list unchanged. A confirmed delete removes only the selected chat after the server agrees. |
| CORE-03 | Messaging | Send once, follow the streamed response and stop the active turn. A failed send leaves the message recoverable. Retrying must not duplicate a turn. |
| CORE-04 | Transcript | Compare live output with replayed history. Markdown, code blocks, tables, lists, collapsible reasoning, tool status and output retain their order and meaning. Failed tools stay visible. |
| CORE-05 | Permissions | Exercise Allow once, Always allow and Reject where offered. Only the intended request receives the selected decision, once. Recover interrupted requests without treating a [lost approval](permission-durability.md#what-happens-on-disconnect) as granted or silently replaying it. |
| CORE-06 | Attachments | Send photos, screenshots and files. Verify content and destination on both servers. Test image resizing, unsupported formats and values at and above the [file count and size limits](../src/attach.rs#L37). Name rejected files and keep valid items intact. |
| CORE-07 | Session settings | Change provider, model, thinking effort and mode where offered. Verify the next turn uses the chosen settings. Refused changes leave the effective selection clear. |
| CORE-08 | Persistence | Restart and upgrade using sanitized [older saved data](where-state-lives.md#what-survives-a-restart). Restore non-secret settings, cached Code history and interrupted approval records. Neither server credential should appear in local storage. |

#### Goose features

| ID | Area | Expected behavior |
| --- | --- | --- |
| GOOSE-01 | Recipes | Browse and inspect a recipe, including scan warnings. Run it with its intended draft, set or remove a schedule and delete a test recipe. A refusal leaves the saved recipe intact. |
| GOOSE-02 | Skills | Browse and inspect a skill, then start a conversation. The chosen skill appears in an editable draft for the new chat without sending anything automatically. |
| GOOSE-03 | Scheduler | Create a schedule, edit frequency, pause, resume, run now, stop a run and inspect history. Check the selected job’s state and run history after refresh. |
| GOOSE-04 | Extensions | Browse, configure, enable and disable an extension. Missing or rejected credentials produce an actionable error without exposing secrets. The refreshed state matches the server. |

#### Code features

| ID | Area | Expected behavior |
| --- | --- | --- |
| CODE-01 | Sessions | Select an allowed repository, base branch, model and agent. Verify creation uses those choices. Test cancelled, confirmed and refused deletions. Only the selected chat may be removed. |
| CODE-02 | Agent lifecycle | Start a session, let it sleep, reopen it and reconnect. Show its cached conversation while it wakes, then reconcile with server history without duplicates. |
| CODE-03 | Execution | Check HTTP requests, streamed events, tool calls and cancellation. Answer a pending permission from the list or chat. A list action must not open the row or affect another agent. |
| CODE-04 | Diff review | Inspect changed files, expand hunks and hidden lines, mark files reviewed, refresh and reopen. The displayed diff agrees with the agent’s changes and review marks belong to the right files. |
| CODE-05 | Pull requests | Check listing, state, checks and merge eligibility. Against a mock, cancel, confirm or fail a merge. Only an eligible, confirmed request can merge. If the server refuses the merge, show the error and keep the pull request open. |

#### Mobile behavior

Use [XCUITest on the Mac](#live-ios-tests-on-the-mac-with-xcuitest) for repeatable interactions. Use a physical iPhone for the camera, cellular handoff and real background behavior. Record any steps that still need manual verification.

| ID | Area | Expected behavior |
| --- | --- | --- |
| IOS-01 | Navigation | Open every [drawer destination](../src/nav.rs#L576), use Back and swipe a row. The correct screen or tray opens. Cancelling a swipe or tapping a row action never opens or deletes the wrong chat. |
| IOS-02 | Keyboard | Show and dismiss the keyboard, type multiline text and switch focus. The draft, latest message and Send or Stop control remain reachable. |
| IOS-03 | Scrolling | Follow streaming output at the bottom. Scroll up to read history without being pulled back. Jump to latest returns to the newest message and resumes following it. |
| IOS-04 | Pull to refresh | Pull to refresh a list. Show current data after success, keep the list usable after failure and clear the refresh indicator in either case. |
| IOS-05 | Native pickers | Use Photos, Camera and Files. Selection adds the intended attachment. Cancellation or denied access sends nothing and preserves the draft. |
| IOS-06 | App lifecycle | Background, resume, force-quit and relaunch during a turn or approval. Reconcile with server history and show interrupted work without sending a second prompt or decision. |
| IOS-07 | Network changes | Switch between Wi-Fi and cellular, go offline and reconnect. Detect a stale connection, recover the correct session and avoid duplicate messages. |
| IOS-08 | Display and accessibility | Check light and dark modes, small and large screens and accessibility text sizes. Essential labels and actions stay readable, reachable and identifiable with VoiceOver. |

#### Cross-feature behavior

| ID | Scenario | Expected behavior |
| --- | --- | --- |
| CROSS-01 | Switch chats during streaming | Start a turn in A and open B. Output, tools and completion belong to A. B’s draft and progress stay intact. Repeat with a delayed first Code prompt (ORG-01). |
| CROSS-02 | Switch servers with requests pending | Change from server A to B before A replies. B’s lists, selections and capabilities reflect B alone. Repeat with scheduling disabled on A (ORG-03). |
| CROSS-03 | Approval for a background chat | While viewing B, receive a request for A. Identify which chat needs a decision. Answer once for A without acting on B. |
| CROSS-04 | New chat with an unsent draft | Start a blank chat from a composer containing unsent text and files. The new chat starts empty. Preserve intentional Recipe and Skill drafts and restore the original draft on failure (ORG-02). |
| CROSS-05 | Disconnect during a tool call | Reconnect and compare with the server’s account of the turn. Show an interrupted or unknown outcome when evidence is missing. Never rerun the tool automatically. |
| CROSS-06 | Delayed or out-of-order replies | Deliver older search, list and detail responses last. The most recent selection and results remain visible. |
| CROSS-07 | Independent backends | Complete a Goose chat with Code unconfigured, then a Code session with Goose unconfigured. Repeat with the other server unavailable. A failure on one side must not block the other or send its credentials to the wrong endpoint. |

### What the current suite can tell us

- **One test survived a move and caught a wrong request.** In a temporary Linux checkout, a test connected through Settings and deleted the only chat. It checked for zero requests before confirmation, one delete for the correct ID afterward and an empty list. The same test and driver passed before and after moving the handler to another module. Deliberately sending a different ID still emptied the list, but the request assertion failed. Restoring the ID made the test pass again. This trial used shared Dioxus views and a local ACP server. It was not added to the suite.
- **One existing test is intermittent.** A workspace run failed at the [second refusal](../src/state.rs#L6668). It also failed once in 20 isolated runs. A repeat workspace run passed all 1,394 tests. The wait accepts any toast, including the previous validation error. Split the two refusals into fresh cases and wait for the specific server error. Assert that the draft returns and no prompt goes out. Resolve this before setting the baseline.
- **The phone shell still needs a live test.** [CI](../.github/workflows/ci.yml#L51) runs Rust tests, a [95% workspace line coverage check](../.github/workflows/ci.yml#L158), a [saved gallery audit](../.github/workflows/ci.yml#L105) and an [iOS compile check](../.github/workflows/ci.yml#L196). None drives an installed phone app. [Shell selection](../src/shell/mod.rs#L35) happens at compile time, so narrowing a Mac window still exercises the desktop shell.

### What stays fixed

For each [behavior test](https://abseil.io/resources/swe-book/html/ch12.html#strive_for_unchanging_tests), fix the starting data, user actions, visible result and external effects. Preserve its name so CI can tell if a case disappears. Exclude private fields, helper calls, component trees, source paths and whole HTML snapshots. Existing tests that import private code may still need maintenance. Keep them outside the fixed suite.

| Boundary | How to test it |
| --- | --- |
| Shared Chats and Code flows | Put scenarios in `tests/behavior/mod.rs` and load them from [main.rs](../src/main.rs#L78) with `#[cfg(test)]` and `#[path = "../tests/behavior/mod.rs"]`. The app is a [binary crate](https://github.com/rust-lang/book/blob/main/src/ch11-03-test-organization.md). This lets a small driver reuse [Mounted](../src/views/sessions.rs#L523) without publishing app internals. Scenarios use actions like “open chat A” and “send” and observe rendered content and server traffic. Keep all Dioxus and navigation imports in the driver. |
| Public clients and servers | Extend the existing [ACP contract tests](../crates/goose-acp-client/tests/contract.rs), [OpenCode routes](../crates/opencode-client/tests/routes.rs) and [socket tests](../crates/mock-opencode-server/tests/the_client_can_read_what_the_mock_writes.rs). Use real clients against disposable servers. Assert IDs, payloads, stream results and required ordering. Allow unrelated reads to change. Cross-check the [mock](../crates/mock-goose-server/tests/common/mod.rs) against a pinned local goose using the [connection and list smoke test](../crates/goose-acp-client/examples/smoke.rs) without a prompt to catch [drift](https://abseil.io/resources/swe-book/html/ch13.html#the_fidelity_of_fakes). |
| Installed phone app | Use XCUITest on the Mac to drive the iOS build first. Reuse the core journeys for Android compatibility checks. Device tests cover gestures, the keyboard, system pickers and process restarts that the shared harness cannot reproduce. |

Prepare the test driver for [Dioxus](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/core/src/virtual_dom.rs) **before** freezing the suite. The trial used [positional Settings controls](../src/views/settings.rs#L430). Replace them with unique [role and name or label queries](https://github.com/testing-library/testing-library-docs/blob/main/docs/queries/about.mdx) scoped to the relevant row or dialog. Fail on ambiguous matches. Use a stable test ID only where the driver supports it. Keep adapter changes separate and verify them against the original app first.

### Where tests live

**Agreed rule for the refactor.** Give tests their own files in every package. Apply the layout to new tests when test work starts. Move existing tests in separate, mechanical changes during baseline preparation. This migration is pending.

Keep test bodies, test fixtures, fakes and test-only helpers out of files that ship. A production file can declare a test module. Keep required public Rust documentation. Put executable examples we maintain as tests in dedicated files and include them from the docs if they also teach a public API. Preserve doctest discovery.

At `0641583` the source inventory found 1,393 Rust `#[test]` and `#[tokio::test]` declarations. **1,238 share 55 files with production code** (968 app, 134 ACP client, 80 Goose mock and 56 OpenCode client). Another 36 are in dedicated test or support modules and 119 in package integration suites. These are source declarations, excluding doctests. A Linux `cargo test --locked --offline --workspace -- --list` run listed 1,394 tests including one ACP doctest. This was an inventory, separate from executing the suite.

#### Layout for new and existing tests

| Responsibility | Location and wiring |
| --- | --- |
| Unit tests needing private access | Keep `#[cfg(test)]` followed by `mod tests;` in the owning module. For `src/diff.rs` use `src/diff/tests.rs`. For `src/shell/desktop/mod.rs` use `src/shell/desktop/tests.rs`. For a crate root use that crate’s `src/tests.rs`. Import the tested items from `super`. |
| Large unit suites | Replace `tests.rs` with `tests/mod.rs` and children by behavior, such as `src/views/code/tests/creation.rs`, `review.rs` and `permissions.rs`. Use one entry point per module. Keep each file, including test files, within the [size limit](#adopting-full-lint). Preserve existing sibling paths such as [`mod pressing`](../src/views/code.rs#L5936) with `mod pressing;` and `src/views/code/pressing.rs` during a mechanical move. |
| App journeys and iOS | Use `tests/behavior/mod.rs` with `goose.rs`, `code.rs` and `cross_feature.rs`, loaded by the [binary test target](#what-stays-fixed). Keep native tests in `tests/ios/`. Keep selectors, drivers and isolated setup outside the scenarios. |
| Public protocols and mock servers | Keep integration targets at `crates/<package>/tests/<suite>.rs`. Put subcases in `tests/<suite>/`, reusable helpers in `tests/common/mod.rs` and data in `tests/fixtures/`. The [ACP contract suite](../crates/goose-acp-client/tests/contract.rs#L43) demonstrates explicit child wiring. Avoid creating a separate Cargo test binary for each helper. |
| Shared support and source checks | Keep [testkit](../src/testkit.rs), [serverkit](../src/serverkit.rs) and [press](../src/views/press.rs) behind test-only declarations. Split their own tests into children where they mix with helpers. Keep [source checks](#test-helpers-and-source-checks) separate from protected behavioral assertions. |

#### Moving tests without losing coverage

1. **TEST-01 · Inventory before moving.** Capture `cargo test --locked --workspace -- --list` by package, target and full name, including doctests. Run the original cases. Start with [diff](../src/diff.rs#L484). In an isolated Linux `rustc --test` trial, the original module and a copy using `src/diff/tests.rs` each passed the same 20 named tests. This trial exercised the diff module alone.
2. **TEST-02 · Prepare readers and helpers.** Follow ORG-04 through ORG-07. Update [source extraction](../src/selfscan.rs#L87), [wording](../src/voice.rs#L179), [classes](../src/inherit.rs#L806) and [refresh coverage](../src/viewport.rs#L537) so separate test files cannot satisfy production checks. Prove a class present only in tests is ignored and a nested production view is scanned. Rebase `include_str!`, `include_bytes!` and `#[path]` relative to their new files. A source-reading test must still read its production subject.
3. **TEST-03 · Extract one module at a time.** Preserve module names, visibility, attributes, fixtures and assertions. Move helpers used by siblings before moving their callers. Keep private access through child modules. Compare the compiled list and results after each move. Split large suites and record intentional path changes before the [freeze](#when-refactoring-can-start). After freezing, never edit protected cases to accommodate a move.
4. **TEST-04 · Enforce the convention.** Add a project check alongside [full-lint](#adopting-full-lint) for the separate-file rule. Detect inline test functions and inline test modules in production Rust files, including async tests. Use syntax and module context so fixtures, code strings and external `mod tests;` declarations pass. Test the check with one of each. During migration track the remaining mixed files by path, forbid new ones and finish with zero. Check new non-Rust tests and scripts for the same separation during review.

**Separate tooling issue.** The inventory run warned that two Cargo examples named `smoke` write the same output filename. Address this outside the test moves. Consider distinct example targets such as `goose_smoke` and `code_smoke`, with corresponding updates to the documented commands and scripts.

### Live iOS tests on the Mac with XCUITest

The Xcode project and command below are proposed. The Linux trial did not run Xcode or inspect the phone’s accessibility tree.

1. **Prove one journey first.** On the Mac, start the [Goose mock](../crates/mock-goose-server/src/main.rs#L122) with `cargo run -p mock-goose-server 3285`. Leave Code unconfigured for the first run. For Code cases, start the [Code mock](../crates/mock-opencode-server/src/main.rs#L78) with `cargo run -p mock-opencode-server 4399`. Use synthetic credentials. Try `dx serve --ios` on a dedicated [simulator](iphone-setup.md#L170). For repeatable comparisons, install each built Simulator bundle with [`xcrun simctl install`](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/build/builder.rs#L1049) on the same simulator without hot reload.
2. **Drive the installed app.** Add a small Swift UI test project under `tests/ios/` with a shared scheme and its own runner. Create [Apple’s application proxy](https://developer.apple.com/documentation/xcuiautomation/xcuiapplication) for the [Dioxus bundle](../Dioxus.toml#L8) with `XCUIApplication(bundleIdentifier: "com.goosemobile.app")`. Use `launch()` for a fresh process and `activate()` to return to a running app. A relaunch retains saved data. Reset app and mock data between independent scenarios and keep them for restart tests. See [bundle targeting in Maestro](https://github.com/mobile-dev-inc/Maestro/blob/3f258a45c0c45ce0b7b9846127e3019e0148ae19/maestro-ios-xctest-runner/maestro-driver-iosUITests/Routes/Handlers/LaunchAppHandler.swift) and [WebView queries in Firefox iOS](https://github.com/mozilla-mobile/firefox-ios/blob/35c65ff069450635b24bf693c7eadf9f27233b52/focus-ios/focus-ios-tests/XCUITest/BrowsingTest.swift).
3. **Check accessibility before expanding.** Inspect the running WebView with Accessibility Inspector. Enter the server details, tap Save & Connect and wait for two known chats. Swipe one row, cancel deletion and check both remain. Repeat, confirm and refresh. Verify the other chat survives both on screen and over a second client connection. If a control is missing, fix its accessible label or field association first. Keep inaccessible steps in a manual checklist until they can run without screen coordinates or fixed sleeps.
4. **Run before and after each batch.** Use the same Simulator runtime, locale, text size and fixtures. Save the Xcode result bundle with failure screenshots and sanitized mock logs. With the app installed, set `UDID` to the simulator ID and `RUN_DIR` to a fresh output directory.

```sh
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GooseUITests \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  -resultBundlePath "$RUN_DIR/Goose.xcresult"
```

Before accepting changes to the shell, composer or connection lifecycle, repeat on a [signed iPhone](iphone-setup.md#L113) with the keyboard, attachment picker, large text and background/resume. Both mocks bind to Mac loopback. Use a private route to isolated fixtures on a physical phone, where `127.0.0.1` points to the phone itself. Keep production credentials and chats out of these runs. Run Android compatibility checks separately.

### Real Goose server checks

Run this small suite separately from the deterministic tests, first when establishing the baseline and again after changes to connection, messaging or recovery. Use the installed iOS app on the private network with test credentials and a dedicated working directory. Leave Code unconfigured.

| ID | Exercise | Pass condition |
| --- | --- | --- |
| LIVE-01 | Connect to the private Goose server over the normal private route, authenticate, initialize ACP and list sessions. | The app can find and open a known test chat without sending a prompt. Compare with the [client smoke example](https://github.com/PhillipChaffee/goose-phone-app/blob/06415837a9694b4267baf38b2a5d5a2e557c3716/crates/goose-acp-client/examples/smoke.rs#L53) if diagnosis is needed. |
| LIVE-02 | In a fresh test chat, send one short text-only prompt that requires no tools. Observe the stream, close the chat and reopen it. | The completed exchange appears once in that chat and survives replay. Check message ownership and completeness without requiring identical model wording across runs. |
| LIVE-03 | Background the app or change networks, reconnect and reopen that test chat. | The app reconnects to the same server, recovers the conversation and sends no duplicate prompt. |

Run the prompt case only with an isolated test session where model usage is intended. Keep deliberate failures, destructive actions, persistent permission changes and merges on mocks. Record the app revision, iOS and server versions, case IDs and results. Omit secrets, private chat content and raw client logs. Mark a real-server case as unrun when the endpoint is unavailable.

### First cases to lock down

Start with the iOS Goose connection and chat journey (CORE-01 to CORE-03 and CROSS-07). The [current probe](../crates/goose-acp-client/src/probe.rs#L37) skips certificate validation when a pin is set. Address that separately before freezing the pin mismatch case.

Turn the three [organization defects](#reproduced-defects) into permanent tests of the intended behavior.

| Case | Required outcome |
| --- | --- |
| New goose chat · ORG-02 | Ordinary creation opens empty. Recipe and Skill drafts survive. An explicit first message sends once. Refusal restores the draft and sends nothing. |
| Switch servers · ORG-03 | A refuses scheduling. B accepts a save. Deliver a late A response and check that B’s editor still works and only B received the save. |
| First Code prompt · ORG-01 | Hold A’s session reply, open B, then release A. Only A receives the text, files, model and agent once. A failure leaves B’s draft and progress unchanged. |

#### Regression cases from the follow-up reviews

Treat these as additions to the [functional inventory](#functional-test-inventory). The [temporary diagnostics](#evidence-for-the-three-behavior-reviews) observed the failures. Write permanent tests of the desired outcomes in the planned layout before refactoring each affected path. Use only mocks for inconsistent replies, permission failures and destructive actions.

| Case | Required outcome |
| --- | --- |
| Goose connection · CORE-01, CROSS-02, IOS-07 | Switch between servers with the same session ID. Only B’s history and actions appear on B. Reject an invalid replacement without silently reusing A. A late disconnect cannot clear B’s work. Check [STATE-01 to STATE-03](#goose-connection-and-session-ownership) and [TYPE-01](#identities-trust-and-decisions). |
| Goose turns and feature lists · CORE-03, CORE-07, CROSS-06 | Delay a model change, interrupt replay after one chunk and issue overlapping list requests. Preserve the intended destination, show incomplete history and let only the applicable response update the screen. Include desktop first send separately. See [STATE-04 to STATE-06](#goose-connection-and-session-ownership) and [ERR-06 to ERR-09](#loading-decoding-and-recovery). |
| Permission durability · CORE-05, CORE-08, CROSS-03, CROSS-05 | Test a missing client, repeated tool call IDs in separate sessions, a missing aggregate field and a rejected reply during streaming. An unrelated or undecodable event never erases an actionable request. Verify restart and acknowledgement without a second decision. See [ERR-01 to ERR-03](#permission-requests-and-actions-with-side-effects) and [TYPE-03 and TYPE-04](#identities-trust-and-decisions). |
| Code ownership · CODE-01 to CODE-04, CROSS-01 | Switch while sending and stopping, then reopen A. The client uses one matching chat/session pair. Check scoped caches, one creation per submission, missing session IDs and stream delimiters. See [STATE-07 to STATE-10](#code-chat-and-opencode-session-ownership) and [TYPE-06 and TYPE-07](#data-contracts-and-application-state). |
| Uncertain writes · CORE-03, CORE-06, CODE-05 | Simulate a refused send, a lost reply and an ambiguous merge. Preserve unsent content in the right chat. Show success only on confirmation and never repeat a write automatically. See [ERR-04 and ERR-05](#permission-requests-and-actions-with-side-effects). |

### When refactoring can start

1. **Separate bugs from intended behavior.** Capture a reviewed example of each working flow. For a defect, write the desired assertion, demonstrate the failure and fix it separately. Defer the affected refactor if the defect remains open. Never preserve a known bug as the expected result.
2. **Make timing reproducible.** Give each test fresh [storage](../src/testkit.rs#L341) and its own mock data. For races, have the server signal receipt, hold the reply while the user switches screens, then release it. Wait for the specific UI result or recorded event with a deadline. Use [Tokio’s paused clock](https://github.com/tokio-rs/website/blob/master/content/tokio/topics/testing.md) with `test-util` for timer-only tests. Compare meaningful fields, normalizing only incidental values such as ephemeral ports.
3. **Prove the tests can fail.** In a disposable copy move a handler, then deliberately change a destination ID, duplicate a send or drop a permission decision. The unchanged tests should pass the move and catch each relevant fault. Use [mutation testing](https://github.com/sourcefrog/cargo-mutants/blob/main/README.md) selectively where coverage leaves doubt.
4. **Freeze a passing commit.** Run `cargo test --locked --workspace` repeatedly, together and with race cases isolated. After adding the proposed module, run `cargo test --locked -p goose-mobile --bin goose-mobile behavior::` and the iOS suite. Record the commit, tool versions, dependencies, fixtures, test names and results. Set `BASE` to that reviewed commit in CI. Compare protected files with `git diff --exit-code "$BASE" HEAD -- tests/behavior/ tests/ios/` and match passing names to the recorded list. Include the protected client cases and fixtures in both checks. Fail on zero matches, skips, changed expectations or unexplained retries.
5. **Run the same checks for each small change.** Retain the existing CI checks. For markup changes, [recapture the running app](../scripts/capture-gallery.py) before `node docs/audit.js both`. Pin the browser and fonts for [visual comparisons](https://github.com/microsoft/playwright/blob/main/docs/src/test-snapshots-js.md). The Linux [composer sweep](measure-composer.js) already reported 84 problems including font-dependent truncation. Triage those before using it as a pass criterion. Review differences before updating any reference. For an intentional behavior change, record the project owner’s decision and establish a new baseline separately.

## Refactoring sequence and full-lint

[Implementation plan](superpowers/plans/2026-12-12-goose-mobile-refactor.md) · Start with the phase sequence and task index. Each task points back to the finding and test IDs here. See the [execution record](refactor/results.md) for completed checks, failed controls and outstanding device evidence.

**Adopt [full-lint](https://github.com/PhillipChaffee/full-lint) for Rust. Measure early and make it required near the end.** The owner selected the tool. The order below is proposed. The reviewed upstream revision is [`8b2d924`](https://github.com/PhillipChaffee/full-lint/tree/8b2d924b2381f85a6477b34df284528cc8d1b5c3). Of the upstream checks, this review ran the line counter, Arborist and the task-marker search. Installation, full enforcement and CI changes remain planned.

| Phase | Work and exit condition |
| --- | --- |
| 1 · Review and baseline | Finish the code quality reviews. Retire the [obsolete documents](#obsolete-files-and-references) after preserving live constraints. Inventory tests and follow [the test layout](#where-tests-live). Prepare the driver, add [regression cases](#first-cases-to-lock-down) and fix confirmed defects separately. Compare results before and after moving existing tests. Record a passing [behavior baseline](#when-refactoring-can-start) and a [repeatable performance baseline](#keeping-the-performance-suite-repeatable) before cutting or restructuring code. |
| 2 · Reduce scope | Remove [unused code](#unused-code-and-declarations) and [unnecessary commentary](#comments-and-source-checks) in small, verified batches. Preserve the public doc lints. Resolve any owner decisions independently. |
| 3 · Measure and restructure | Trial the pinned installer in an isolated checkout. Record every failure by gate and file. Use the size, complexity and duplication results to prioritize [module splits](#module-boundaries-and-reuse) and the reviews below. Run focused gates after each batch alongside current CI. Keep dependency upgrades, formatting and behavior fixes separate. |
| 4 · Enforce | Land the reviewed configuration once a clean checkout passes the full suite. Exercise scheduled mutation testing separately. Make the new checks required after parity is demonstrated. Retire redundant CI steps only when their replacement is proven. |
| 5 · Performance | After cleanup and refactoring, rerun the unchanged suite and compare it with the original baseline. Then begin the [initial performance audit and iterative optimization](#performance-audit-and-optimization). |

### Adopting full-lint

**LINT-01 · Measured starting point.** The [pinned file counter](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/rust/effective-lines-gate.sh) reported 19 of 95 Rust files over 1,000 effective lines at `0641583`. Whole-line comments and blanks are excluded. [Arborist flagged 31 functions](#complexity-and-readability) above 15.

| Files over the limit | Effective lines at `0641583` | Next step after cleanup |
| --- | --- | --- |
| Likely to need production splits | `src/views/code.rs` 5,887 · `src/state.rs` 4,908 · `src/shell/desktop/home.rs` 3,263 · `src/code.rs` 2,536 · `crates/opencode-client/src/lib.rs` 1,947 | Plan for [ORG-09 to ORG-11](#state-and-feature-modules), [ORG-16](#shared-views-and-client-boundaries) and [CX-06](#complexity-and-readability). Separate responsibilities after the regression cases pass. |
| Other app modules under `src/` | `scheduler.rs` 1,772 · `recipes.rs` 1,539 · `attach.rs` 1,058 · `nav.rs` 1,003 | Extract tests by behavior and recount before deciding on further production splits. |
| Other views under `src/views/` | `chat.rs` 3,313 · `extensions.rs` 1,785 · `scheduler.rs` 1,662 · `recipes.rs` 1,464 · `sessions.rs` 1,041 | Separate test support from scenarios. Recount the new suites too. |
| Other desktop files under `src/shell/desktop/` | `mod.rs` 2,162 · `sidebar.rs` 1,173 · `inspector.rs` 1,024 | Preserve desktop coverage and recheck both source and test modules. |
| ACP client under `crates/goose-acp-client/` | [`tests/integration.rs`](../crates/goose-acp-client/tests/integration.rs) 1,155 · `src/client.rs` 1,026 | The integration suite is already test-only. Split it into child modules by scenario. Extract the client’s inline tests independently. |

A separate syntax scan excluding test code, comments and blanks estimates over 1,000 production lines in each of the first five files. These estimates guide sequencing. Rerun the pinned counter on every resulting file before declaring it compliant.

**LINT-02 · Reconcile settings before running the installer.** Read the [adoption instructions](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/rust/README.md#L47) and [exact block markers](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/lib/drift.sh#L13). Wrap the existing [workspace lint tables](../Cargo.toml#L35) first. Sync refuses duplicate tables and can discard unmarked additions. Compare all five packages’ workspace opt-ins.

- Both pins use Rust 1.98.0. The managed [toolchain](../rust-toolchain.toml) gains `llvm-tools-preview`. Retain `missing_docs` and rustdoc denial. The upstream table adds `allow_attributes_without_reason` and `doc_paragraphs_missing_punctuation` warnings.
- Review the local Clippy keys `multiple_crate_versions`, `future_not_send`, `option_if_let_else`, `redundant_pub_crate` and `exit`. Keep justified extra keys with a trailing `# exception: <reason>` and prefer scoped exceptions where possible. Check [clippy.toml](../clippy.toml) against the upstream defaults since a local file replaces the bundled file. Preserve the existing Dioxus and protocol constraints.

**LINT-03 · Trial on Linux x86_64.** Use a disposable checkout with Git, curl, rustup, Node/npm, Python 3 and [the app’s Linux packages](../.github/workflows/ci.yml#L33). After the preparation above, fetch and inspect the [installer](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/install.sh) at the same SHA passed to `--ref`. The following commands are proposed. Review the diff and untracked files before accepting them.

```sh
pin=8b2d924b2381f85a6477b34df284528cc8d1b5c3
installer=$(mktemp)
curl -fsSL "https://raw.githubusercontent.com/PhillipChaffee/full-lint/$pin/install.sh" -o "$installer"
cat "$installer"
bash "$installer" rust --ref "$pin" --github
git status --short
git diff -- Cargo.toml rust-toolchain.toml
./gates tools
./gates list
./gates sync-check file-length cognitive
./gates --serial
```

**LINT-04 · Address integration blockers.** The [Rust gate definitions](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/rust/gates.sh#L63) require cognitive complexity ≤15, 95% each for lines, regions and functions, plus formatting, Clippy, docs, tests and hygiene. Current [coverage CI](../.github/workflows/ci.yml#L156) enforces lines alone. Measure the other two before estimating test work. Check duplication, licenses, dependency policy, links, spelling, secrets, shell and workflows. The pinned `todo-policy` grep matched 37 lines in four files, all containing `TODOIST`, including the [real extension key](../src/extensions.rs#L309). Seek an upstream token-boundary fix and verify a genuine task marker still fails. Preserve `TODOIST_API_KEY` on the wire. Re-review and repin all consumers together when changing versions.

**LINT-05 · CI handoff.** Inspect `gates`, `.github/workflows/full-lint.yml` and `.github/workflows/full-lint-mutation.yml` for matching full SHAs. Pass `apt-packages: "libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev"` to [the reusable Rust workflow](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/.github/workflows/rust.yml). The [nightly workflow](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/.github/workflows/rust-mutation.yml) has no package input. Verify dependencies and its 60-minute budget on a runner. If needed, use a local scheduled job with those packages and `./gates tools mutation` then `./gates mutation`. Verify the 85% mutation floor. Preserve the iOS compile check, Android compatibility, visual audit, frozen behavior cases, Coveralls upload and [history secret scan](../.github/workflows/secret-scan.yml). Keep Mac instructions usable for Xcode and local Cargo checks. Record each gate result, pin and runner before switching required checks.

## Code quality

[Organization](#organization) · [Naming](#naming) · [Dead Code](#dead-code) · [Cleanup](#cleanup)

[Complexity and readability](#complexity-and-readability) · [State management and concurrency](#state-management-and-concurrency) · [Error handling and recovery](#error-handling-and-recovery) · [Type safety and API design](#type-safety-and-api-design)

**Start with the [regression cases](#regression-cases-from-the-follow-up-reviews).** The highest priority for the phone is keeping Goose history, permissions and outgoing messages bound to the right server and session. Cover those paths before restructuring state. Use the same destination checks for Code, then confirm merge outcomes and test recovery from incomplete responses. Keep each behavior fix separate from file moves and lint changes.

### Organization

Reviewed at `0641583` · [Agreed priorities](#agreed-scope-and-priorities) · [Defects](#reproduced-defects) · [Structural proposals](#module-boundaries-and-reuse) · [File layout](#proposed-file-layout) · [Sequence](#refactoring-order) · [Definition of done](#definition-of-done-for-organization)

#### Objectives and scope

**Make it easy to tell which code owns a change and which chat or server an action affects.** A user can start work in one chat and open another before the server responds. The original operation still belongs to the first chat. Each of the three defects below involves state that outlives the chat or server it belongs to.

This review covers folder and file structure, state ownership, boundaries between features, reuse of UI components and test helpers, and the two client libraries. Start inside the application. A developer should be able to change a feature’s state, actions and tests without editing unrelated features.

**Review status** · Three open defects (ORG-01 through ORG-03) and thirteen structural proposals (ORG-04 through ORG-16). The most urgent risk is sending a Code prompt to the wrong chat. Goose remains the first user journey to test.

#### Decisions and open questions

- **Agreed product scope.** Goose is primary and must work with Code unconfigured. Code remains supported independently. Prioritize iOS, retain Android compatibility and keep the desktop implementation in development. The project owner decides whether to simplify or remove any feature.
- **Agreed testing approach.** Finish the code quality reviews first. Establish behavior tests before refactoring and run them unchanged through structural changes. Use isolated mocks, the installed iOS app on the Mac and a small set of [private Goose server checks](#real-goose-server-checks). The [test plan](#tests-to-establish-before-refactoring) describes proposed tooling and what still needs verification.
- **Still open.** Which module splits and shared components should we adopt after the other reviews? What should the final files be called? The design principles, layout and sequence below are recommendations. No specific restructuring has been approved.

#### Design principles

1. **Capture the destination when work starts.** Carry the connection, chat and session identity through asynchronous calls. Check whether the result still belongs on the visible screen before updating it. Navigating away must never redirect an accepted task.
2. **Give each feature responsibility for its state.** The feature knows which selections, drafts and capabilities to keep on return and which to reset on a server change. The app root owns [work that must survive navigation](../src/state.rs#L4). A screen can own temporary interactions such as a [search delay](../src/views/chrome.rs#L354).
3. **Share behavior where the rules match.** Reuse presentation and input handling. Goose replays ACP sessions while Code resolves a per-chat session and consumes a stream of events. A single generic agent interface would obscure those differences in readiness, recovery and cancellation.
4. **Split by responsibility.** Move code that changes together. Keep small, cohesive modules intact. Preserve existing imports through re-exports while moving implementations so each change can be reviewed independently.

#### Existing strengths to preserve

- The [five workspace packages](../Cargo.toml#L1) separate the app, two UI-independent clients and two mock servers. The [Goose ACP client](../crates/goose-acp-client/src/lib.rs#L29) demonstrates how to keep public imports stable while organizing internals.
- The [phone shell](../src/shell/mobile.rs#L25) owns gestures and the drawer. The [desktop shell](../src/shell/desktop/mod.rs) owns its columns. Both use the same [destination registry](../src/nav.rs#L576).
- Both backends use the same [pending attachment type](../src/attach.rs#L149) and a [shared transcript renderer](../src/views/chat.rs#L703). Each converts files to its own protocol through [Goose content blocks](../src/attach.rs#L762) or [Code prompt parts](../src/attach.rs#L786).

#### Reproduced defects

Three temporary tests reproduced these problems in a separate copy of `0641583` on Linux. They used the Dioxus harness and local mock servers. Those tests are outside the repository. The reproductions did not exercise a Mac, physical phone or live model. The acceptance criteria include additional cases for the permanent suite.

##### ORG-01 · P1 · The first Code prompt can go to the wrong chat

**Status** · Open

[New session](../src/views/code.rs#L1176) calls [`new_code_chat`](../src/code.rs#L2379), which opens chat A, [waits one second](../src/code.rs#L2432) and [reads the selected chat](../src/code.rs#L1628) to send. Opening B during that delay put the prompt in B’s mock history and left A’s empty. The reproduction used text only. Files follow the same path.

**Recommended fix.** Keep A’s ID, task, files, model and agent together. The sender also reads the [session](../src/code.rs#L1687) and [model and agent](../src/code.rs#L1712) from the visible chat. Passing just the chat ID would leave those values exposed to a second switch. Resolve or create A’s session explicitly, then send to that pair of IDs. Remove the timer. [`attach_chat`](../src/code.rs#L1091) can return early when the user switches chats. Use the [generation counter](../src/code.rs#L1009) to guard updates to the visible chat while allowing the original send to finish.

**Acceptance criteria** (CODE-01, CODE-03, CROSS-01). Hold A’s session reply, open B and release A after more than one second of simulated time. Check both histories and the recorded request. A receives one prompt with the selected files, model and agent. B receives none. Repeat with a failure for A and verify B’s draft, attachments and running indicator stay unchanged.

##### ORG-02 · P2 · New goose chats inherit unsent text

**Status** · Open

[Opening another session](../src/state.rs#L1873) clears the previous draft. [Creating a session](../src/state.rs#L2059) clears attachments but leaves the draft. The mock returned a new session ID while the composer still contained the previous chat’s text. Nothing was sent automatically.

**Recommended fix.** Pass the intended starting content into session creation. Distinguish a blank chat, an editable draft and an explicit first send. Commit the new chat’s state only after creation succeeds. Clearing every draft would also erase intentional prefills.

**Acceptance criteria** (CORE-02, CORE-03, GOOSE-01, GOOSE-02, CROSS-04). Check the composer, session ID and server requests for each entry point.

| Entry point | Expected result |
| --- | --- |
| New chat while another chat contains unsent text and files | A fresh session opens with an empty composer and attachment tray. No prompt goes out. |
| [Reopen the same chat](../src/state.rs#L4453) without changing sessions | The existing draft survives. |
| [Run a recipe](../src/recipes.rs#L243) with a prompt or [without one](../src/recipes.rs#L1785) | The recipe’s session opens with its exact prompt or an empty draft. Neither sends automatically. |
| [Use a Skill](../src/skills.rs#L153) [with an open chat](../src/skills.rs#L493) or [without one](../src/skills.rs#L523) | Reuse the open session if present. Otherwise create exactly one, as in GOOSE-02. Leave the invocation editable in both cases. |
| [Send from desktop Home](../src/shell/desktop/home.rs#L2150) | Request the selected model before sending the first message once. If the model is refused, [report the error and still send once](../src/state.rs#L6584). |
| Session creation is refused | Keep the original session and recover the draft. Send no prompt. |

##### ORG-03 · P2 · A server change can leave recipe scheduling disabled

**Status** · Open

[Connection setup](../src/state.rs#L991) clears four feature lists. A [scheduling refusal](../src/recipes.rs#L196) from server A leaves a separate flag set. Server B accepted the same request through its client, yet the flag still [disabled the editor](../src/views/recipes.rs#L353).

**Recommended fix.** Let each feature reset its own server-specific state when a new connection takes over. Start with the [Recipes list, open recipe, scan result and scheduling flag](../src/recipes.rs#L58). Ignore old replies using the [session list’s generation check](../src/state.rs#L1625) as a model. A reconnect can replace a connection even when the URL stays the same.

**Acceptance criteria** (GOOSE-01, GOOSE-03, CROSS-02, CROSS-06). After A refuses scheduling, switch to B. Release a delayed response from A. B’s editor still opens and only B receives the new save. Separately, reconnect to the same server during a list request. Deliver the old reply while the refresh is pending and again in a separate run after it finishes. The old reply can neither clear the new loading indicator nor replace the refreshed list.

#### Module boundaries and reuse

These findings come from source inspection. Each **Proposed** item identifies a change to evaluate and a way to check it. The three **Open** defects above need separate fixes. A structural change should preserve the behavior established by those fixes.

##### Test helpers and source checks

| Finding and status | Evidence and recommendation | Acceptance criteria |
| --- | --- | --- |
| **ORG-04** · Test setup · Proposed | [Recipes](../src/recipes.rs#L1222), [Scheduler](../src/scheduler.rs#L1264) and [serverkit](../src/serverkit.rs#L72) each build the full app context. [Chat](../src/views/chat.rs#L3386) and [Recipes](../src/recipes.rs#L1209) borrow Scheduler’s test server. Move the in-memory builder and scripted ACP server into `serverkit`. | The three test harnesses use one builder. No other feature imports `scheduler::tests`. Request logs, delayed replies, refusals and disconnects still work. Storage tests continue to exercise persistence separately. |
| **ORG-05** · Interaction tests · Proposed | Five functions for finding live elements match across [press](../src/views/press.rs#L263), [Chat](../src/views/chat.rs#L3458) and [Code](../src/views/code.rs#L6027) after ignoring comments and whitespace. Keep one traversal in `views::press`. | Chat and Code tests share the traversal. Each keeps its own fixtures and assertions. Typing, Enter and button presses still reach the intended control after a redraw. |
| **ORG-06** · Pull to refresh · P3 · Proposed | The [pull-to-refresh check](../src/viewport.rs#L537) reads only the top level of `src/views`. Moving Code hides three of nine declarations. Six still pass the minimum of four. Scan nested Rust files before moving views. | At the reviewed revision, find all nine declarations, including `code`, `diff` and `pulls` after a move. A nested fixture with an unhandled refresh name must fail the check. |
| **ORG-07** · Source scans · Proposed | The [class scan](../src/inherit.rs#L121) lists source files, the [wording scan](../src/voice.rs#L689) checks module declarations for exemptions and the [Code heading test](../src/views/code.rs#L2518) reads one file. Update path lists and check each heading in its destination module. Preserve the [wording scan’s exclusions](../src/voice.rs#L117). | Compare the classes, strings and headings examined before and after a pure move. Retain coverage of nested files. In a disposable copy, dropping a required heading still fails the test. |

##### State and feature modules

| Finding and status | Evidence and recommendation | Acceptance criteria |
| --- | --- | --- |
| **ORG-08** · Feature state · Proposed | [`AppCtx`](../src/state.rs#L402) has 54 fields, including 50 direct signals. Code and its new-session flow account for 27 fields. Give Chats and Code their own contexts following [Skills](../src/skills.rs#L41) and [Scheduler](../src/scheduler.rs#L82). Keep individual Dioxus signals so the composer can subscribe to its own draft. | Each feature owns its drafts, selections and pending operations. App wiring composes the contexts. Typing alone does not redraw the transcript. Switching chats and using either backend alone pass CROSS-01, CROSS-04 and CROSS-07. |
| **ORG-09** · Goose modules · Proposed | [Connection management](../src/state.rs#L893), [shared list loading](../src/state.rs#L309), [Goose transcript updates](../src/state.rs#L1367), [sessions](../src/state.rs#L1652) and [permissions](../src/state.rs#L2275) share one file. Separate app wiring and connection management from Chats. | Navigating away leaves the connection and reconnect loop working. Replay produces one copy of each entry. Decisions reach the intended permission request once (CORE-04, CORE-05, CROSS-03, CROSS-05). |
| **ORG-10** · Code workflows · Proposed | [Code](../src/code.rs#L473) combines model and agent selection, session handling, [events](../src/code.rs#L1245), [cache writes](../src/code.rs#L2556), [diffs](../src/code.rs#L1836) and [pull requests](../src/code.rs#L2022). Separate these workflows from one another and from screen rendering. | Cached history reconciles with the stream once. Model and agent choices survive session resolution. Review marks and pull requests belong to the right chat (CODE-01 through CODE-05). |
| **ORG-11** · Code screens · Proposed | [Five Code screens](../src/nav.rs#L546) share [one view file](../src/views/code.rs#L45). Give each screen a module and re-export the existing entry points while callers migrate. | Both shells reach the list, new session, chat, diff and pull requests through the same registry. Back navigation, headings and refresh still work (IOS-01, IOS-04, ORG-06, ORG-07). |

##### Shared views and client boundaries

| Finding and status | Evidence and recommendation | Acceptance criteria |
| --- | --- | --- |
| **ORG-12** · Navigation and rows · Proposed | [Code](../src/views/code.rs#L75) duplicates the menu and badge. Its [session row](../src/views/code.rs#L245) uses a separate [delete tray](../src/views/mod.rs#L72). Pass the active backend’s connection state to [`ConnBadge`](../src/views/mod.rs#L40), use [`TopBar`](../src/views/chrome.rs#L35) and put approvals inside [`ListRow`](../src/views/chrome.rs#L234). | With only one server connected, each badge shows its own status. Row taps open the right chat. Approve and Delete never open it. Verify swipe on iOS and row actions on desktop (CODE-01, CODE-03, IOS-01, CROSS-07). |
| **ORG-13** · Chat composer · Proposed | [Chat](../src/views/chat.rs#L294) and [Code](../src/views/code.rs#L1728) duplicate input, attachment checks, keyboard handling, scrolling and Send/Stop controls. Share those interactions. Keep readiness, model controls and send/stop callbacks with each backend. | Test Enter, Shift+Enter, a photo alone, a send that cannot start and Stop in both chat composers. Check draft recovery, keyboard position and scroll behavior on iOS (CORE-03, CORE-06, IOS-02, IOS-03, IOS-05). |
| **ORG-14** · Transcript · Proposed | [Code imports the renderer from Chat](../src/views/code.rs#L32). Move the existing renderer into a shared view. Each backend still converts its own events to transcript items. | Neither chat screen imports the other’s renderer. Live and replayed text, tool results and attachments retain their order and meaning on both backends (CORE-04, CORE-06, CODE-02). |
| **ORG-15** · Schedule editor · P3 · Proposed | [Scheduler](../src/scheduler.rs#L313) strips “Never” from the first row built by Recipes. The [Recipes sheet](../src/views/recipes.rs#L459) calls back into Scheduler. Move the sheet and rows together and let the existing `allow_never` option control row construction. Keep [cron parsing](../src/cron.rs) shared and saving feature-specific. | Recipes can remove a schedule. Editing an existing job never offers “Never”, even if rows change order. Cancel sends nothing. Save calls only the owning feature once (GOOSE-01, GOOSE-03). |
| **ORG-16** · OpenCode client · Proposed | The [OpenCode client](../crates/opencode-client/src/lib.rs#L5) implements manager routes and per-chat routes alongside [event decoding](../crates/opencode-client/src/lib.rs#L1267) and protocol types. Split those internals when the APIs next change. Keep authentication and HTTP setup together. | Existing public imports compile unchanged. The [route tests](../crates/opencode-client/tests/routes.rs) and [stream tests](../crates/mock-opencode-server/tests/the_client_can_read_what_the_mock_writes.rs#L889) still verify the same requests and events. |

#### Proposed file layout

Tests account for more than half of the two largest files. The counts include comments and blank lines and describe the reviewed revision. Use the responsibilities in ORG-08 through ORG-16 to decide what moves.

| Current file | Total lines | Lines before the main test module | Lines from that module onward |
| --- | ---: | ---: | ---: |
| [`src/views/code.rs`](../src/views/code.rs#L2432) | 7,755 | 2,431 | 5,324 |
| [`src/state.rs`](../src/state.rs#L2452) | 7,242 | 2,451 | 4,791 |
| [`src/views/chat.rs`](../src/views/chat.rs#L1486) | 4,629 | 1,485 | 3,144 |
| [`src/code.rs`](../src/code.rs#L2777) | 3,907 | 2,776 | 1,131 |
| [`crates/opencode-client/src/lib.rs`](../crates/opencode-client/src/lib.rs#L2173) | 3,216 | 2,172 | 1,044 |

This example maps each proposed boundary to a location. It shows only the relevant parts of the workspace. Omitted features and tests stay in scope.

```text
src/
  app.rs
  main.rs
  nav.rs
  state/                    # ORG-08, ORG-09
    mod.rs                  # App wiring and feature contexts
    connection.rs           # Connection lifecycle and reconnects
    remote.rs               # Shared list loading and errors
  chats/                    # ORG-09
    mod.rs                  # Goose Chats context and entry points
    sessions.rs             # List, create, open and send
    transcript.rs           # Apply ACP updates to chat state
    permissions.rs          # Pending and interrupted requests
  code/                     # ORG-10
    mod.rs                  # Code context and entry points
    catalogue.rs            # Repository, model and agent choices
    session.rs              # Chat lifecycle and session resolution
    events.rs               # Stream events and load history
    cache.rs                # Persist and restore Code state
    review.rs               # Diffs and pull requests
  serverkit.rs              # ORG-04
  views/
    press.rs                # ORG-05
    chrome.rs               # ORG-12
    composer.rs             # ORG-13
    transcript.rs           # ORG-14, render items for both backends
    schedule_editor.rs      # ORG-15
    code/                   # ORG-11
      mod.rs                # Re-export screen entry points
      list.rs
      new.rs
      chat.rs
      diff.rs
      pulls.rs
  shell/
    mobile.rs
    desktop/
crates/opencode-client/src/ # ORG-16
  lib.rs                    # Public exports and shared HTTP client
  manager.rs
  chat.rs
  events.rs
  types.rs
```

#### Refactoring order

1. **Finish the code quality reviews and establish the first tests.** Follow the [Goose-first test plan](#first-cases-to-lock-down). Cover ORG-01 through ORG-03 and the [follow-up cases](#regression-cases-from-the-follow-up-reviews). Demonstrate each failure, fix it separately and verify the intended outcome. Defer any refactor that depends on an unresolved defect.
2. **Prepare the test infrastructure.** Follow the [separate-file rule](#where-tests-live), consolidate helpers (ORG-04, ORG-05) and address the [intermittent session test](#what-the-current-suite-can-tell-us) before freezing the suite. Prepare the source checks (ORG-06, ORG-07) before moving views. Keep these implementation-sensitive checks separate from the fixed behavior tests.
3. **Record a passing baseline** using the [refactoring criteria](#when-refactoring-can-start). Keep the behavior scenarios, expected requests and results fixed. Record any device or real-server case that could not run.
4. **Move one responsibility at a time.** Introduce the feature contexts (ORG-08). Separate Goose connection and chat logic (ORG-09), then Code session handling and the five screens (ORG-10, ORG-11). Review file moves separately from changes in behavior.
5. **Share the repeated UI** (ORG-12 through ORG-15). Check both shells after each change. For markup changes, [recapture the gallery](../scripts/capture-gallery.py) from the running app before running `node docs/audit.js both`.
6. **Schedule the OpenCode client split** (ORG-16) alongside the next relevant API work or during [full-lint preparation](#refactoring-sequence-and-full-lint) if it remains over the file limit. Keep the split separate from behavior changes.

#### Definition of done for organization

For each selected finding, keep its ID and update its status here. Mark it **Verified** when its acceptance criteria pass. Record the revision, test names or case IDs, platforms and results beside it. If a required check cannot run, record the gap and leave the item open. If a proposal is deferred or declined, record the decision and reason.

- **For a defect**, show the new test failing on the affected revision and passing with the isolated fix. Check what the user sees, which server receives the request and what it contains.
- **For a refactor**, name the module that now owns the responsibility and confirm each caller uses it. Run `cargo test --locked --workspace` and the same [protected behavior tests](#what-stays-fixed) as the baseline. Account for every case and confirm that source scans still cover moved files.
- **For a shared UI change**, include the relevant [iOS checks](#live-ios-tests-on-the-mac-with-xcuitest), desktop regression results and Android compatibility checks. Record any intentional behavior change and the owner’s decision separately before updating expectations.

### Naming

Reviewed at `0641583` · [Goose Mobile vocabulary and naming](../CONTEXT.md)

**Prioritize names that change what a reader thinks is safe to do.** A Code chat owns a workspace and may contain an OpenCode session. A configured fingerprint and a verified connection are different facts. In both places, a familiar word currently hides the distinction.

**Review status** · Five priority findings (NAME-01 through NAME-05), one glossary correction and 18 follow-up proposals (NAME-06 through NAME-23). The glossary and agent instructions are updated. Changes to application names, UI wording and paths remain proposals. No feature or public interface has changed.

#### Coverage and method

The audit covered all 189 tracked paths at the reviewed revision. A Tree-sitter inventory of all 95 Rust files found 3,242 function and method definitions, 207 structs, 77 enums, 974 named fields and 5,973 `let` declarations, including tests. The review compared names across definitions, callers, Dioxus components, CSS classes, labels, protocol mappings, storage keys and tests. The counts describe parsed source before macro expansion. Names inside macros and string-based selectors were checked separately by source search.

The review also covered 21 stylesheets, five JavaScript files, three Python files, five shell scripts, package and folder names, workflows and documentation. Generated gallery contents, vendored fixtures and binary assets were treated as consumers or external formats. The findings group repeated patterns. They are not a line-by-line certification of every local variable.

**Keep** Rust’s existing casing conventions, Dioxus component names like `SkillDetailView`, [feature-qualified contexts](../src/state.rs#L683) such as `skills::Ctx`, and the matching feature and view filenames. The same short name under a clear module qualifier can make related features easier to navigate.

#### Names that can lead to a wrong action

##### NAME-01 · P1 · A configured fingerprint reads as a verified pin

[Test connection](../src/views/settings.rs#L97) passes a boolean called `pinned`. The [probe](../crates/goose-acp-client/src/probe.rs#L28) never receives the fingerprint. A true value [disables certificate validation](../crates/goose-acp-client/src/probe.rs#L38) before the probe sends the secret. [Save & Connect](../src/state.rs#L883) passes the actual fingerprint. A reader could reasonably expect the two paths to provide the same protection.

Use `expected_fingerprint` for the configured value and reserve `fingerprint_verified` for a successful check. If the current flag must be described in isolation, its effect is `skip_certificate_validation`. Renaming it cannot fix the trust gap. Track the behavior fix separately under CORE-01. Verify with an isolated TLS server that neither path sends credentials on a mismatch.

##### NAME-02 · P2 · “Delete session” removes a Code chat and its workspace

The [list confirmation](../src/views/code.rs#L174) and [chat menu](../src/views/code.rs#L1683) say “session”. The body warns about the workspace. Both call [`delete_chat(&chat_id, true)`](../src/code.rs#L2447), where [`true` requests a purge](../crates/opencode-client/src/lib.rs#L1606). The manager’s chat ID and the OpenCode session ID are [separate fields](../src/code.rs#L159). Even closing an unsent draft is called [“Discard this session”](../src/views/code.rs#L1062).

Use “New Code chat” for the creation action, “Delete chat and workspace?” for the destructive confirmation and “Discard draft” for dismissing unsent text. Make the application action explicit with `delete_code_chat_and_workspace`. Retain the warning about unpushed work. The [list](../src/views/code.rs#L45) and [creation view](../src/views/code.rs#L969) would be clearer as `CodeChatListView` and `NewCodeChatView`. Exercise both entry points with CODE-01 against a mock. Verify that cancelling or discarding sends no delete and confirming targets only the selected chat.

##### NAME-03 · P2 · “Running” describes both a container and a turn

[`ChatMeta::is_running()`](../crates/opencode-client/src/lib.rs#L216) stays true for an idle container. [`CodeChatState.running`](../src/code.rs#L175) describes agent work. The list’s [`running_chat`](../src/views/code.rs#L65) is just the selected chat ID, even when the turn is idle. Confusing [stopping a container](../crates/opencode-client/src/lib.rs#L1589) with [aborting a turn](../crates/opencode-client/src/lib.rs#L1946) would interrupt the wrong operation.

Prefer `is_container_running`, `turn_in_progress` and `selected_chat_id` at these three boundaries. Preserve the wire status `running`. Under CODE-02 and CODE-03, compare asleep, awake but idle, and actively streaming states. Stop should cancel only the active turn.

##### NAME-04 · P2 · The permission queue and the journal sound interchangeable

[`permission`](../src/state.rs#L431) holds a queue. [`lost_asks`](../src/state.rs#L445) also contains [open and acknowledged records](../src/ask_journal.rs#L105). A developer filtering on the field name alone could report every pending request as lost. A reply uses a live request ID. The journal matches a tool call ID.

Use `goose_pending_permissions` for the queue and `permission_journal` for the stored records. Reserve `lost` for the filtered state and `approval` for an affirmative decision. Preserve the storage key `lost_asks`. Under CORE-05 and CORE-08, verify an open request, a lost request and a dismissed notice across restart.

##### NAME-05 · P2 · A button action looks like a Dioxus hook

[`skills::use_ctx`](../src/skills.rs#L53) initializes reactive state. [`skills::use_skill`](../src/skills.rs#L153) is a [click handler](../src/views/skills.rs#L219) that writes a draft and navigates. Moving it into render alongside hooks would run a user action without a tap. [`recipes::run`](../src/recipes.rs#L243) also prepares a draft, while Scheduler’s [Run now](../src/scheduler.rs#L739) requests immediate execution.

Use `prepare_skill_draft`, `start_chat_from_recipe` and `run_now` for those distinct effects. For GOOSE-02, specify the precondition for a new chat. The existing tests cover both [a chat already open](../src/skills.rs#L493) and [no chat open](../src/skills.rs#L523). Neither selection should send a prompt automatically.

#### Terminology to standardize

| Concept | What a reader encounters | Recommended use |
| --- | --- | --- |
| Architecture | The earlier glossary described the keeper as the phone’s only connection. [The app](../src/state.rs#L925) initiates ACP itself. | **Corrected in the glossary.** Call the app the ACP client and the remote process the Goose server. Keep [keeper terms](../CONTEXT.md#the-keeper-and-its-notifications) in the notification design. |
| **NAME-06** · Server and navigation | [Settings](../src/views/settings.rs#L190) says “Code server”. Five [error sites](../src/code.rs#L1633) say “Code plane”. The [launcher](../scripts/serve-real.sh#L53) calls the host `BRAIN`. | Use “Code server” in connection errors. Pair [`establish`](../src/state.rs#L893) and [`code_connect`](../src/code.rs#L473) as `connect_goose` and `connect_code`. Reserve plane for desktop grouping, host for the machine and manager for the service. Preserve `BRAIN_HOST` as an existing configuration input. |
| **NAME-07** · Chats and Settings | [`Tab::Home`](../src/state.rs#L38) covers both [Chats](../src/nav.rs#L496) and [Settings](../src/nav.rs#L758). [`Screen::Sessions`](../src/state.rs#L25) means the Goose chat list. | Use the destination label in copy. Describe Home as the shared navigation stack. Renaming Home to Chats alone would mislabel Settings. Prefer `ChatList` and `ChatDetail` for screen variants when reorganizing. |
| **NAME-08** · Model and agent | [`picked`](../src/code.rs#L214) covers [both model and effort](../src/code.rs#L995). `agent_picked` is independent. | Use `model_or_effort_selected_by_user` and `agent_selected_by_user`. Keep the UI’s Mode label and the OpenCode request’s `agent` distinct. Test both on reconnect. |
| **NAME-09** · File review | [`is_seen`](../src/code.rs#L284), `seen` and `reviewed()` refer to explicit review marks. The last returns a count. | Use `is_reviewed`, `reviewed_fingerprint` and `reviewed_file_count`. Opening a file does not mark it reviewed. Preserve the [serialized `diff_seen` key](../src/code.rs#L446). |

#### Identifier and API audit

These are targeted P3 improvements for the next change in each area. The proposed names describe the existing behavior.

| Area | Evidence | Preferred names and reason |
| --- | --- | --- |
| **NAME-10** · Goose session creation | [`new_session`](../src/state.rs#L1936), `new_session_with`, [`new_session_sending`](../src/state.rs#L1993) and `create_session` hide what is passed or sent. | Distinguish `start_chat`, `start_chat_with_metadata` and `start_chat_and_send_prompt`. Keep the internal creator private. Use “blank” only once ORG-02 is fixed. Preserve [ACP method names](../crates/goose-acp-client/src/client/session.rs#L73). |
| **NAME-11** · Feature state and hooks | [Three features use `use_ctx()`](../src/state.rs#L851) and Recipes uses `use_recipes()`. [`Remote<T>.sticky`](../src/state.rs#L315) holds an error message on screen until retry. | Use `recipes::use_ctx()`, `RemoteList<T>` and `inline_error`. Keep `unsupported` separate from a retryable error. |
| **NAME-12** · Server capabilities | [`scheduler_off`](../src/recipes.rs#L72) records [an unsupported response](../src/recipes.rs#L196). False can mean the server has never been asked. | Prefer `scheduling_unsupported`. Avoid inverting it into `scheduling_enabled`. Recheck the server-switch case in ORG-03 independently of the rename. |
| **NAME-13** · Stale responses | [`sessions_epoch`](../src/state.rs#L424), [`code_epoch`, `code_poll`, `code_stream`](../src/state.rs#L576) mix counters and identity. [`Fetch::land`](../src/state.rs#L1625) conditionally updates the list. | Use `session_list_generation`, `code_chat_generation`, `code_poll_generation`, `streaming_chat_id` and `SessionListRequest::apply_if_current`. Keep wall-clock times such as [`updated`](../src/code.rs#L2731) explicit about seconds. |
| **NAME-14** · Types and parameters | [`NewWhere`](../src/code.rs#L93) stores a repository and base ref. [`NewSessionSpec`](../src/code.rs#L2359) describes the inputs for creating a Code chat. [`sid`](../src/code.rs#L1688) travels alongside `chat_id`. | Prefer `RepoSelection { repo, base_branch }`, `NewCodeChatSpec` and `session_id`. Keep `branch` for the working branch. The selection and creation request have different lifetimes. |
| **NAME-15** · Effects and booleans | [`load_code_diff`](../src/code.rs#L1836) navigates. [`refresh_diff_counts`](../src/code.rs#L1890) [replaces all diff files](../src/code.rs#L1938). `loud` controls toasts when the request cannot start. | Prefer `open_code_diff`, `refresh_code_diff` and `show_start_errors`. Interpret a true result as `request_started`, never `diff_loaded`. |
| **NAME-16** · Public API | The OpenCode client’s [`mergeable`](../crates/opencode-client/src/lib.rs#L472) is a nullable server value. [`is_mergeable()`](../crates/opencode-client/src/lib.rs#L538) also considers open state, draft status and check results. | Call the policy `can_offer_merge` in app code. Keep the server field and existing public method compatible. Pending checks do not guarantee a successful merge. |
| **NAME-17** · Mock variables | The [mock merge handler](../crates/mock-opencode-server/src/routes.rs#L112) combines `id`, `n`, `c` and `p` in nested closures. The [Goose mock](../crates/mock-goose-server/src/turn.rs#L118) uses `req_id` and `sid` in one permission frame. | Use `chat_id`, `pull_number`, `chat`, `pull_request`, `request_id` and `session_id` where confusion could change the target. Keep short, unambiguous loop variables. |

#### Files, folders, CSS, tooling and tests

| Area | Finding and recommendation |
| --- | --- |
| **NAME-18** · Files and folders | Keep the five package names, `crates/`, the paired `src/views/` feature files and the platform split under `src/shell/`. Within the [proposed layout](#proposed-file-layout), use `src/chats/` for Goose chat behavior and reserve `src/code/` for Code. Keep OpenCode-specific transport under `crates/opencode-client/`. For the proposed `src/code/session.rs`, prefer `chat_lifecycle.rs` if it owns the manager chat lifecycle as well as OpenCode session resolution. Use `session.rs` if it owns only the latter. |
| **NAME-19** · Module discoverability | [`voice.rs`](../src/voice.rs#L1) checks platform-specific copy, [`inherit.rs`](../src/inherit.rs#L1) checks desktop CSS coverage and [`external.rs`](../src/external.rs#L1) opens web links. Prefer `platform_copy.rs`, `desktop_style_coverage.rs` and `external_links.rs`. Update module declarations, scan inventories and source citations together. |
| **NAME-20** · Shared CSS | [`.compose`](../assets/shared.css#L1302) styles the [new Code chat form](../src/views/code.rs#L1082). [`.composer`](../assets/shared.css#L2430) styles the message composer. Prefer `.new-code-chat` and `.new-code-chat-field` for the form. Keep `.composer` for the shared control. |
| **NAME-21** · Desktop classes and fields | In [`Tree`](../src/shell/desktop/home.rs#L622), `num` is a diff summary and `say` is a permission title rendered as [`.tree-say.q`](../assets/desktop/97-home-code.css#L415). Prefer `diffstat`, `permission_title` and `.tree-permission-title`. [`Sched.what` and `more`](../src/shell/desktop/home.rs#L768) mean `schedule_summary` and `other_active_job_count`. |
| **NAME-22** · Scripts | [`measure-ptr.js`](measure-pull-to-refresh.js#L1) checks pull-to-refresh. Prefer `measure-pull-to-refresh.js`. [`look(p)` and `act(p, what)`](measure-scroll-bottom.js#L205) become `readScrollState(page)` and `performScrollAction(page, action)`. Keep the existing [Python capture script](../scripts/capture-gallery.py) and [shell server check](../scripts/check-server.sh) as examples of purpose-led filenames. |
| **NAME-23** · Test names | The inventory found 26 functions containing `says_so`. Name the actual outcome when that phrase hides it. For example, [the no-session diff test](../src/code.rs#L3879) checks `missing_session_marks_diff_loaded_and_empty`. [The mock test about the fleet](../crates/mock-opencode-server/tests/the_client_can_read_what_the_mock_writes.rs#L465) checks that pull request statistics are complete or absent. Prefer a file named `client_round_trip.rs` over a sentence as the test target. |

#### Applying the findings

1. Use [CONTEXT.md](../CONTEXT.md) for new names. Resolve the trust and deletion vocabulary first. Keep the trust fix, copy changes and structural renames in separate changes.
2. Before freezing the [test inventory](#functional-test-inventory), map existing test names to case IDs and complete any agreed test renames. Keep those IDs and assertions fixed during the refactor.
3. For each approved rename, search both spellings in source, tests, fixtures and scripts. Check serialized samples, public imports and previous storage. Run formatting, Clippy and the locked workspace suite. For class or copy changes, recapture and audit the gallery and verify accessible names in the iOS build. Preserve [stylesheet ordering](../AGENTS.md#L202) and [refresh keys](../src/viewport.rs#L409).

### Dead Code

Reviewed at `0641583` · [Cleanup](#cleanup) · [Verification](#verifying-deletions-and-cleanup)

**These removals preserve the current product.** The owner wants the old `docs/agents/` workflow retired. The remaining items are proposed. All items are pending. Track each ID separately. [DEAD-02](#public-interfaces-and-feature-decisions) needs a compatibility decision and stays out of the deletion list.

The scan covered 189 tracked files and the two review drafts. It compared production callers, tests, examples, scripts, CSS and the 49 phone and 21 desktop states in the [gallery](gallery-states.json). In a temporary Linux checkout, `cargo check --locked --offline --workspace --all-targets` passed. Additional compiler checks enabled `dead_code` and `unused_crate_dependencies` on the app, both clients and both mocks. No native iOS, Android or live-server run was part of this scan.

#### Unused code and declarations

Recheck each name on the revision being changed. For example, run `rg -n -w new_task src crates` and distinguish initializers, reads and writes. A new caller or a dynamically constructed name can invalidate a finding. Establish the [behavior baseline](#when-refactoring-can-start) before changing application code.

**DEAD-01 · Remove the empty Code draft transfer.** [Desktop Home](../src/shell/desktop/home.rs#L2159) creates the Code chat directly. Only [one test](../src/views/code.rs#L3729) puts text into `AppCtx.new_task`. The phone reads and clears an empty string each time the form opens.

1. Before freezing the suite, cover the real actions. Open **New session**, type a task, submit it, then open **New session** again. The new field is blank. Check that a desktop Home submission also sends once. Cover the delayed first prompt in [ORG-01](#reproduced-defects) separately (CODE-01, CODE-03, CROSS-01).
2. Replace the [seed and clear block](../src/views/code.rs#L994) with `let mut task = use_signal(String::new);`. Remove [the field](../src/state.rs#L665) and its four initializers in [state](../src/state.rs#L848), [serverkit](../src/serverkit.rs#L121), [Recipes](../src/recipes.rs#L1271) and [Scheduler](../src/scheduler.rs#L1313).
3. Retire `the_new_screen_opens_with_the_task_the_home_screen_carried` once the behavior is covered. Remove references to `new_task` in the [selection code](../src/code.rs#L81), views and Home. Keep `new_where`, `new_attachments` and `code_draft`. Verify the selected repository, base branch, model, agent and files reach the intended chat, and a chat draft never seeds a new chat.

| ID | Remove | Evidence and completion check |
| --- | --- | --- |
| **DEAD-03** | The `refresh`, `home`, `cloud` and `archive` arms of [`path_for`](../src/icons.rs#L65). | No production icon caller or matching gallery path was found. Switch the generic row fixtures at [line 421](../src/views/chrome.rs#L421) and [line 575](../src/views/chrome.rs#L575) to the existing `RowFace::plain("Rename", "pencil")` example. Preserve ordinary versus destructive styling. Removing four of 43 icons trips the [`> 40` assertion](../src/icons.rs#L219). Replace that count with checks that requested names resolve, including dynamic mode and tool icons. Keep path validity and unknown-name tests. Check IOS-01 and IOS-08. |
| **DEAD-04a** | In `assets/shared.css`, remove [`.session-snippet`](../assets/shared.css#L441) at lines 441 and 1778, [`.glass`](../assets/shared.css#L498) at 498, 593 and 612, and [`.list-actions`](../assets/shared.css#L1125) plus `.list-actions > :last-child:nth-child(odd)` at 1131. | None appeared in application markup or the captured states. Remove only the unused selector from each shared rule. Keep the other selectors and their declarations. [Tool status classes](../src/views/chat.rs#L973) are generated dynamically and remain in use. Compare both themes and shells. |
| **DEAD-04b** | Remove all light and dark declarations of [`--bg-disabled` and `--text-disabled`](../assets/shared.css#L79) and the desktop tokens [`--lh-2xl`](../assets/desktop/00-tokens.css#L518) and [`--shell-gap`](../assets/desktop/00-tokens.css#L677). | The scan found no consumers. Check CSS `var()` references, inline styles and JavaScript property access again. Verify disabled controls, desktop spacing and typography in both themes. |
| **DEAD-05a** | Remove only the app’s [regular `futures-util` dependency](../Cargo.toml#L109). | The compiler flagged it as unused in the binary. Keep the [development dependency with `sink`](../Cargo.toml#L165) for socket tests. Build the app and run its tests. |
| **DEAD-05b** | Remove [three duplicate development dependencies](../crates/goose-acp-client/Cargo.toml#L24) from `goose-acp-client`. | Regular dependencies already provide `tokio-tungstenite` with `handshake`, `futures-util` with `sink` and `serde_json`. Keep the regular entries and the test-only `tokio` feature `full`. Run `cargo test --locked -p goose-acp-client` independently to catch missing features masked by the workspace. |
| **DEAD-06** | Remove the empty [`ADDRESSING_A_PHONE` list](../src/voice.rs#L152), its `covers` helper and [duplicate, exception and stale-entry checks](../src/voice.rs#L616). | An empty list exempts nothing. Assert directly that `sightings` is empty and report file, line and offending text. Keep the scan, its platform exclusions and its coverage checks. An unconditional phone-only phrase in shared UI must still fail while a mobile-only branch passes. |

#### Obsolete files and references

The [current library guidance](design.md#goose-and-code-libraries), [permission guide](permission-durability.md) and [storage table](where-state-lives.md#what-survives-a-restart) carry the maintained contracts. The historical [corrected comparison](https://github.com/PhillipChaffee/goose-phone-app/blob/06415837a9694b4267baf38b2a5d5a2e557c3716/docs/corrected-findings.md) includes the version-specific findings and open questions.

These seven files total 2,247 lines at the reviewed revision. Retrieve historical evidence with `git show 0641583:docs/<filename>` after removal. Keep active decisions in the maintained guide for the subject.

| ID | Delete | Before closing the item |
| --- | --- | --- |
| **DEAD-07** | All of `docs/agents/` — `domain.md`, `issue-tracker.md` and `triage-labels.md`. | Remove the associated [original Agent skills section](https://github.com/PhillipChaffee/goose-phone-app/blob/06415837a9694b4267baf38b2a5d5a2e557c3716/AGENTS.md#L250), including the obsolete ADR instructions. Move the instruction to read [CONTEXT.md](../CONTEXT.md) into the main guide. Confirm no active instructions link to the removed files. The [Goose Skills feature](../src/views/skills.rs) and server skill directories are unrelated. |
| **DEAD-08** | `docs/code-plane-library.md`, `docs/shared-artifacts.md` and `docs/corrected-findings.md` together. | The first two report that 13 of 16 negative claims were refuted. The third corrects them against specific server versions. Read sections 4–6 and 8 of `corrected-findings.md` for unique permission, security or compatibility constraints that still affect the app. Preserve verified constraints in the relevant contract tests or maintained docs and record unresolved risks here. Remove the historical reference in `src/citations.rs`. |
| **DEAD-09** | `docs/desktop-roadmap.md`. | Preserve any current build or platform constraint in [the design guide](design.md) or [AGENTS.md](../AGENTS.md). Remove its references in `docs/permission-durability.md` and `src/citations.rs`. Retain the desktop implementation, build and regression checks. Label the shell **in development** in the public docs. |

**Keep the platform code.** On Linux the compiler flagged `Group::ALL`, `Group::header` and `Destination.group`. The [phone drawer](../src/shell/mobile.rs#L59) and [group renderer](../src/shell/mod.rs#L274) use all three. Keep the [empty `desktop` Cargo feature](../Cargo.toml#L191) for Dioxus platform detection. The target OS selects the actual shell.

### Cleanup

Reviewed at `0641583` · Proposed · [Agreed priorities](#agreed-scope-and-priorities) · [Dead Code](#dead-code)

**Preserve the behavior, remove the maintenance burden.** Use this section when part of a file still matters, a caller must move first, or a product decision is open. Start with the shared rules below and [verify each batch](#verifying-deletions-and-cleanup).

#### Comments and source checks

The scan counted 38,589 comment-only lines in 118,398 lines of source and configuration (33%). Rust accounted for 26,382, including 20,843 documentation lines. CSS accounted for 8,599 and JavaScript for 2,753. Python, shell, TOML and YAML accounted for the remaining 855. The [stylesheets embedded for iOS](../src/css.rs#L25) contained 128,275 bytes of comments in 182,367 bytes of CSS source. These figures describe the starting point. Use readability and unchanged behavior to judge the result.

| ID | Work to do | What to preserve or prove |
| --- | --- | --- |
| **CLEAN-01** | Replace the long [agent comment policy](../AGENTS.md#L79) with a default of clear names, small functions and no explanatory prose for obvious code. Remove issue and PR histories, `REPRODUCED` narratives, benchmark diaries, branch coordination, repeated signatures, banners and commented-out implementations. Use the [naming guide](../CONTEXT.md) when a name is unclear. | Keep short explanations only for non-obvious protocol, safety or platform constraints. Preserve licensing, shebangs, tool directives and lint attributes with their reasons. Make code changes needed for clarity separately from comment removal. |
| **CLEAN-02** | Before mass removal, replace the [requirement for more than 600 citations](../src/citations.rs#L389) with a fixture that accepts a valid path and catches a broken one. Prune `ANOTHER_REPO` and `DELIBERATELY_GONE` as the corresponding comments go, including the two references to the old `assets/desktop.css`. | If meaningful path citations remain, retain the resolution check. If the scan no longer serves a purpose, retire `src/citations.rs` with [its test module declaration](../src/main.rs#L27), [the wording scan exclusion](../src/voice.rs#L118) and the reference in `docs/approval-modes.md`. Preserve the independent wording, CSS and source checks in [ORG-06 and ORG-07](#test-helpers-and-source-checks). |
| **CLEAN-03** | [`missing_docs` and rustdoc lints](../Cargo.toml#L37) currently deny missing public documentation and broken links. Trim private commentary first. Keep required public docs concise. The [selected full-lint baseline](#adopting-full-lint) requires these settings. Retain them in the managed block and update the agent guide. | Preserve real wire semantics, defaults, errors, panics and [compiled examples](../crates/goose-acp-client/src/lib.rs#L9). A successful compile alone would miss a deleted doctest. Compare the doctest inventory and build the docs with warnings denied. |
| **CLEAN-04** | Work in small batches across Rust, CSS, JavaScript, scripts, manifests and workflows. Start with [shared CSS](../assets/shared.css), desktop styles, [the audit](audit.js), [state](../src/state.rs), [Code views](../src/views/code.rs), [desktop shell](../src/shell/desktop/mod.rs) and [Home](../src/shell/desktop/home.rs). Use syntax-aware edits. | Preserve token boundaries, URLs, raw strings, embedded JavaScript, test fixtures and strings that look like comments. Check that [scroll measurement](measure-scroll-bottom.js#L83) still extracts `TRANSCRIPT_BOTTOM`, `pin_script` and `jump_script` from [viewport](../src/viewport.rs). Recheck the other measurement scripts and both shells. |

#### Documentation to shorten or consolidate

| ID | Document | Keep and check |
| --- | --- | --- |
| **CLEAN-05** | [README](../README.md) and [project page](index.html) | Lead with iOS and a private Goose server. Explain optional Code setup and Android compatibility. Give desktop a brief **in development** note. Fix the [three-item drawer description](../README.md#L44) against [all seven destinations](../src/nav.rs#L576). Remove image attachments and chat renaming from [future work](../README.md#L268). Both already ship. Add `mock-opencode-server` to the tree and correct the [coverage description](../README.md#L249) and command to match [workspace CI](../.github/workflows/ci.yml#L156). Check links and setup against the [iPhone walkthrough](iphone-setup.md). |
| **CLEAN-06** | [AGENTS.md](../AGENTS.md) and [design guide](design.md) | Keep current build, test and capture instructions in the agent guide. Keep mobile design rules, accessibility, Dynamic Type, cascade order, platform exceptions and visual checks in the design guide. Cut duplicated architecture explanations, old measurements and desktop investigations. Link the single vocabulary in [CONTEXT.md](../CONTEXT.md). Search for obsolete `CLAUDE.md` references in code, scripts and docs. Remove them or point to the actual current rule. |
| **CLEAN-07** | [Permission durability](permission-durability.md) and `docs/approval-modes.md` | Merge the mode-selection contract into the permission guide before retiring the standalone trace. Update references in [Chat](../src/views/chat.rs#L429) and [state](../src/state.rs#L2415). Keep the server-confirmed setting, refusals, loss and recovery behavior, verified reproduction steps, server version and open questions. Cut completed staging plans and corrections. Verify CORE-05, CORE-07, IOS-06 and CROSS-05. Acknowledging a loss grants no permission. |
| **CLEAN-08** | [Where state lives](where-state-lives.md) | Replace the investigation narrative, machine paths and historical file sizes with a table of ownership, write timing, recovery and loss. Cover [`settings`, `code_cache`, `inspector_open` and `lost_asks`](../src/state.rs#L761), server history and memory-only drafts and credentials. Check restart and upgrade behavior with sanitized fixtures (CORE-08). Retain unresolved observations as questions until independently verified. |

#### Shared implementations and development tools

Migrate callers before removing copies. The scan identified 31 groups of matching Rust functions, mostly in test infrastructure, after ignoring comments and whitespace. Similar code can belong to separate features. Only share a helper when its inputs, outputs and failure behavior match.

| ID | Candidate | Migration and check |
| --- | --- | --- |
| **CLEAN-09** | Test setup and interactions | Follow [ORG-04 and ORG-05](#test-helpers-and-source-checks) before freezing the suite. Use one `AppCtx` test builder in `serverkit` and one element traversal in `views::press`. Share matching `new`, `serve` and `session_loop` logic from [Skills](../src/views/skills.rs#L940) and [Extensions](../src/views/extensions.rs#L2081). Keep feature fixtures, request assertions, failure injection and live-control checks after redraw. |
| **CLEAN-10a** | Mock request validation | Put [Recipes](../crates/mock-goose-server/src/features/recipes.rs#L116) and [Scheduler](../crates/mock-goose-server/src/features/scheduler.rs#L166) `required_str` in their shared mock module. Missing or non-string fields must still return `-32602` and name the field. |
| **CLEAN-10b** | Code diff statistics | Consider one helper behind [`ChatStat::diffstat`](../crates/opencode-client/src/lib.rs#L291) and [`PullRequest::diffstat`](../crates/opencode-client/src/lib.rs#L554). Preserve both public methods, the distinction between missing and zero counts, and truncation handling. |
| **CLEAN-11** | [ACP round-trip assertion](../crates/goose-acp-client/src/lib.rs#L88) and `key_diff` | This public helper serves unit and [integration tests](../crates/goose-acp-client/tests/integration.rs#L22). Check downstream imports before moving it to shared test support. A library-only `#[cfg(test)]` would hide it from integration tests. Keep exact JSON round trips and diagnostics for missing, misspelled or extra keys. |
| **CLEAN-12** | [Real-server launcher](../scripts/serve-real.sh) and [saved settings reader](../scripts/read-saved-settings.py) | Trim machine-specific history and make deployment assumptions configurable. Keep Keychain handling, certificate pinning, distinct endpoints, saved-setting precedence and fresh-start behavior. Check both saved and fresh launches on a Mac without logging secrets. Keep the reader while the launcher uses it. |
| **CLEAN-13a** | [Permission loss](../scripts/verify/permission-loss-experiment.sh), [side effects](../scripts/verify/side-effect-experiment.sh) and [`perm_loss.rs`](../crates/goose-acp-client/examples/perm_loss.rs) | Retire a probe only after equivalent coverage exists. Demonstrate interrupted-request reporting and absence of duplicate side effects in isolated tests. Follow the [real-server limits](#real-goose-server-checks). Keep deliberate failures on mocks. |
| **CLEAN-13b** | [Code SSE diagnostic](../crates/opencode-client/examples/sse_probe.rs) | Compare event order, reconnect behavior and timing with the [stream tests](../crates/mock-opencode-server/tests/the_client_can_read_what_the_mock_writes.rs#L889). Keep the probe if it provides distinct diagnostics. |
| **CLEAN-14** | Visual testing assets under `docs/` | Keep [the audit](audit.js), [composer](measure-composer.js), [pull-to-refresh](measure-pull-to-refresh.js) and [scroll](measure-scroll-bottom.js) measurements, [fonts and licenses](fonts/README.md), gallery JSON and [generated HTML](style-gallery.html). If moved to a testing directory, update CI, relative imports, CSS paths, [capture script](../scripts/capture-gallery.py), Git attributes, Rust source checks and public links together. Regenerate from both running shells and compare state keys. |

#### Public interfaces and feature decisions

**Hold these items for the owner.** Record the decision and rationale beside each ID. A missing application caller does not establish that a public API or diagnostic can disappear. Until a decision is recorded, keep the capability and its coverage.

| ID | Candidate and evidence | Check before acting |
| --- | --- | --- |
| **DEAD-02** | [`BranchRef.is_default`](../crates/opencode-client/src/lib.rs#L160) has no repository reader. The picker uses [`RepoBranches::default_name`](../src/code.rs#L947). | Check external Rust consumers and whether rejecting a malformed row flag is required. If compatible, remove only the field and its Serde rename. Keep the server’s `default` keys in fixtures and the top-level `default_branch`. Verify [route decoding](../crates/opencode-client/tests/routes.rs#L461) and CODE-01 with no default, a named default and a truncated list. |
| **CLEAN-15** | [`CodeClient::wake_chat` and `stop_chat`](../crates/opencode-client/src/lib.rs#L1572) have route and mock tests. Normal chat requests already wake the container. | Decide whether explicit container control remains supported. Preserve automatic wake, reconnect and cancellation of a turn (CODE-02 and CODE-03). Stopping a turn and stopping a container are separate actions. |
| **CLEAN-16** | Goose [`recipes_encode`](../crates/goose-acp-client/src/goose/recipes.rs#L536) supports sharing. [`extensions_available`](../crates/goose-acp-client/src/goose/extensions.rs#L561) supports discovery beyond the curated catalog. Both have test callers. | Decide separately whether to retain each API. Keep recipe execution, catalog configuration, mock behavior and contract coverage for supported routes (GOOSE-01 and GOOSE-04). |
| **CLEAN-17** | [`ToolCallUpdate.locations`](../crates/goose-acp-client/src/types/mod.rs#L232) and [`InitializeInfo.raw`](../crates/goose-acp-client/src/types/mod.rs#L568) expose metadata without a current app reader. | Check downstream callers and diagnostic needs. If narrowed, decode representative full responses with extra fields and verify initialization, tool display and replay (CORE-01 and CORE-04). |
| **CLEAN-18** | [`DiffLine.old_no`](../src/diff.rs#L49) is calculated for every line. Direct readers are tests. | Decide whether old-side numbering is part of the diff contract. Preserve patch parsing, equality semantics where relevant, [`new_no` for collapsed lines](../src/diff.rs#L419) and review marks. Check additions, deletions, multiple hunks and expansion (CODE-04). |
| **CLEAN-19** | [Push notifications](push-notifications.md) describes an unimplemented proposal. | If still planned, retain a short proposal with privacy, connection ownership and open feasibility questions. If retired, remove the proposal and update [keeper terminology](../CONTEXT.md#the-keeper-and-its-notifications), permission documentation and citation references. The current app connects directly to Goose over ACP. |

#### Verifying deletions and cleanup

1. **Start with the agreed scope.** Preserve Goose with Code unconfigured, independent Code use, both mocks, contract and TLS fixtures, [server checks](../scripts/check-server.sh) and the desktop shell. Prepare implementation-specific checks and shared test helpers before [freezing behavior tests](#what-stays-fixed). Follow the [refactoring order](#refactoring-order) for dependent work.
2. **Check references before and after each batch.** Search identifiers, file paths and strings in source, tests, manifests, scripts, workflows, templates and docs. Preserve historical findings by ID. When source lines move, recheck links here and in `CONTEXT.md` against the named symbol or pin historical evidence to `0641583`. There were 179 line-number links in this review before these sections were added.
3. **Run the relevant checks.** For code and configuration changes use the [CI commands](../.github/workflows/ci.yml#L44) below from the repository root. Compare the protected case list and results with the baseline. Retain the [95% workspace line coverage requirement](../.github/workflows/ci.yml#L158) and Android compatibility checks.

   ```sh
   cargo fmt --all -- --check
   cargo check --locked --workspace --all-targets
   cargo clippy --locked --workspace --all-targets -- -D warnings
   cargo test --locked --workspace
   RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps
   ```

4. **Check the affected surfaces.** For CSS or icon changes run `node docs/audit.js both` against the same captures and compare the results. Recapture when rendered markup changes. Check IOS-01 and IOS-08 in the [installed app](#live-ios-tests-on-the-mac-with-xcuitest) and exercise the affected desktop screens. On the Mac run `cargo check --locked -p goose-mobile --target aarch64-apple-ios`. Use [LIVE-01 through LIVE-03](#real-goose-server-checks) for connection, messaging or recovery changes.
5. **Record the result here.** Mark an item **Verified** only after its checks pass. Record revision, commands or case IDs, platform, outcomes and any remaining gap. Leave unrun cases explicit. Keep owner-approved behavior changes separate from the refactor.

### Complexity and readability

**CX-01 · Measured at `0641583`.** Start with the Goose event loop and Code chat lifecycle. Both combine deciding *which* chat an event belongs to with deciding *what* to change. A smaller function can still make the wrong decision. Capture the [state transitions](#state-management-and-concurrency) before splitting either path.

The [full-lint Rust check](#adopting-full-lint) uses Arborist 0.2.1 with `--threshold 15 --exceeds-only --languages rust`. Across 95 Rust files, **31 functions in 20 files scored above 15**. The table accounts for all 31. Numbers are cognitive complexity scores. Each change is proposed. A score alone says nothing about correctness.

| Finding | Functions and scores | Suggested split and behavior to check |
| --- | --- | --- |
| **CX-02** · Goose | [`pump` 31](../src/state.rs#L1061), [`apply_tool_update` 23](../src/state.rs#L1534) | Check connection ownership before dispatch. Separate usage, permission, cancellation and disconnect handling. For tools, find the latest matching call, apply optional fields and append output separately. Preserve structured content, newline order and raw fallback only when output is empty. Replay mixed tool updates and both disconnect causes (CORE-04, CORE-05). |
| **CX-03** · Code | [`attach_chat` 20](../src/code.rs#L1091), [`pump_events` 23](../src/code.rs#L1258), [`fold_text_part` 19](../src/code.rs#L1473) | Isolate session selection, history reconciliation and stream ownership. Make merging a full snapshot with prior deltas independently testable. Replay a duplicate, a late snapshot and an interrupted stream. Preserve explicit model and agent choices, one copy of each part and the correct running state (CODE-02, CODE-03). |
| **CX-04** · Conversation | [`render_transcript` 20](../src/views/chat.rs#L703), [`restore_thumbnails` 16](../src/attach.rs#L931), [`mode_icon` 23](../src/views/session_settings.rs#L93) | Separate grouping from markup. Collapse only runs of at least two completed tools. Keep pending and failed tools visible, speaker labels, marks and stable keys intact. Restore only missing thumbnails by identity. Use ordered mode rules, testing mixed case, overlapping matches such as `plan-chat` and the unknown fallback (CORE-04, CORE-06, CORE-07). |
| **CX-05** · Diff | [`parse` 17](../src/diff.rs#L122), [`pair` 18](../src/diff.rs#L317) | Separate hunk boundaries from line emission and table construction from traversal. Keep deletion first on ties, both line numbers and hidden-line expansion. Run all 20 diff cases and CODE-04. |
| **CX-06** · Desktop in development | [`code_board` 21](../src/shell/desktop/home.rs#L659), [`compose_chips` 17](../src/shell/desktop/home.rs#L1211), [`HomeCompose` 22](../src/shell/desktop/home.rs#L2035), [`Inspector` 19](../src/shell/desktop/inspector.rs#L532), [`band_after` 17](../src/shell/desktop/mod.rs#L731) | Separate grouping and sorting, chip choices, submission, inspector selection and connected counts from the view. Keep both backends, shortcut behavior, draft restoration and disconnected states. Compare existing captures and press tests. |
| **CX-07** · Test interactions | `walk_template_node` scored 17 in [Chat](../src/views/chat.rs#L3474), [Code](../src/views/code.rs#L6043) and [press](../src/views/press.rs#L279) | Do ORG-05 once. Separate traversal from matching while preserving each caller’s event and text selection. Prove nested and dynamic elements still receive exactly one press. |
| **CX-08** · Source checks | [`literals` 29](../src/voice.rs#L289), [`scanned_files` 23](../src/citations.rs#L149), [`comment_lines` 22](../src/citations.rs#L196), [`rendered_classes` 16](../src/inherit.rs#L338) and [desktop copy 16](../src/shell/desktop/mod.rs#L2362), [`subject_of` 17](../src/inherit.rs#L546), [`the_scan_reads_every_file_that_writes_a_class` 20](../src/inherit.rs#L806) | Apply [CLEAN-02](#comments-and-source-checks) first. For retained checks, share production-file discovery and class extraction. Separate lexing from policy. Use fixtures with escaped literals, comments, nested modules, selector lists and test-only decoys. A real violation must still identify its file and line. |
| **CX-09** · Mocks and ACP checks | [`serve_ws` 19](../crates/mock-goose-server/src/main.rs#L252), [`pump_events` 16](../crates/mock-opencode-server/src/main.rs#L192), [`chat_server` 18](../crates/mock-opencode-server/src/routes.rs#L157), [`handle_ws` 17](../crates/goose-acp-client/tests/integration.rs#L196), [`side_effect` 16](../crates/goose-acp-client/examples/perm_loss.rs#L339), [`main` 17](https://github.com/PhillipChaffee/goose-phone-app/blob/06415837a9694b4267baf38b2a5d5a2e557c3716/crates/goose-acp-client/examples/smoke.rs#L31) | Split routing from per-request handling, and scenario setup from observations. Keep an independent protocol oracle in the integration suite. Compare frame order, IDs, cancellation, mock fixtures and exit status. Compile live examples and use isolated fixtures for checks. |

**CX-10 · Readability beyond the score.** [SettingsView](../src/views/settings.rs#L33), [CodeChatView](../src/views/code.rs#L1453) and [desktop Home](../src/shell/desktop/home.rs#L1455) contain substantial markup and event logic inside `rsx!` and do not appear above. Extract form validation, submission and decisions about visible controls first. Keep Dioxus hooks unconditional, with state owned by the same mounted component until focus, keyboard, scrolling and Back tests pass (IOS-01 to IOS-03).

The Rust gate also leaves out [visual checks](audit.js#L1445) and [capture assembly](../scripts/capture-gallery.py#L287). Group geometry checks by the layout rule they enforce. Keep helpers available inside the browser’s `page.evaluate` context. Separate parsing, scope validation and merging in the capture script. A fixed log must produce the same state keys and findings. A mistyped `--only` prefix must fail before changing the store.

**Exit check.** After cleanup and [test separation](#where-tests-live), rerun `./gates file-length cognitive` on production, tests, mocks and examples. Compare the function list, behavior tests and [affected surfaces](#verifying-deletions-and-cleanup). Each helper should own a decision a reader can name. Keep simple branches together where splitting them would hide their order.

### State management and concurrency

**A session ID can be reused by another server. A chat can change while work is in flight.** Both affected real application logic in controlled tests at `0641583`. Prioritize server isolation and prompt destinations before changing the shared state or moving handlers. Keep the useful [latest-request check for Goose lists](../src/state.rs#L1632) and [Code chat generation](../src/code.rs#L1009).

#### Evidence for the three behavior reviews

The state, recovery and API reviews traced the Rust app, both clients and their mock contracts. **21 temporary diagnostic cases produced the reported results in four consecutive Linux runs** using the [mounted Dioxus harness](../src/state.rs#L2856), [scripted ACP server](../src/state.rs#L5004), loopback HTTP replies and synthetic events. They checked the behavior described in the evidence column, including failures. The proposed fixes remain open. The temporary cases stayed outside this project.

- **Reproduced** means a local observation with the stated inputs. **Injected** means the test supplied a specific state or interleaving directly. It establishes what the handler does under that condition. **Inspection** means a risk found by reading the code. Frequency on a device and live server behavior are unverified.
- To recreate a race, hold the named reply until the request is recorded, switch targets and wait for the new state before releasing the reply. For a switch before dispatch, change the active chat in the same Dioxus action before the spawned task runs. Record method, destination, count and the final state of both chats. Use fake data and [separate test files](#where-tests-live).
- P1 findings concern trust, misdirected requests, lost permission records or false confirmation of an irreversible action. P2 findings cover recovery and state consistency. Establish the relevant [regression checks](#first-cases-to-lock-down) before relying on a refactor of that path.

#### Goose connection and session ownership

| Finding | Evidence and impact | Proposed change and acceptance check |
| --- | --- | --- |
| **STATE-01 · P1** · Reproduced | Connect to A, populate `chat_1`, connect to B and open B’s `chat_1` from its list. **Zero** `session/load` calls reached B and A’s transcript remained visible. [The fast path](../src/state.rs#L1842) compares only the ID. [Connecting](../src/state.rs#L929) resets four lists. | Associate the transcript, replay, draft, attachments, running turns and permission state with a server/account and session. On a scope change, isolate A before rendering B. B must load its history once with no A content. Preserve [same-server reopen](../src/state.rs#L4515) and [reconnect replay](../src/state.rs#L5367) (CROSS-02, IOS-07). |
| **STATE-02 · P1** · Reproduced | While connected, enter an invalid Goose fingerprint and call [`establish`](../src/state.rs#L898), or use an empty Code URL and call [`code_connect`](../src/code.rs#L473). Each reported failure. Refresh still sent a list request to the old server. [Settings](../src/views/settings.rs#L51) saves both configurations on Test and Connect. [Code startup](../src/views/code.rs#L53) skips reconnect with a client present. | Separate draft settings, the test target and the active connection. Commit a successful replacement atomically. On failure, explicitly identify any retained connection or block operations. Never silently route a B action to A. Test invalid settings, refused authentication, out-of-order connects and changing Code alone. Cover [NAME-01](#names-that-can-lead-to-a-wrong-action) separately (CORE-01, CROSS-07). |
| **STATE-03 · P1** · Injected | Seed a live turn, a pending request and its journal entry on the replacement connection. Deliver the old socket’s local disconnect. [`pump`](../src/state.rs#L1143) retained the new client and badge but cleared all three. The [existing test](../src/state.rs#L4180) checks the connection. | Give each connection attempt and event pump an identity. Retire only the old connection’s work. Reject stale updates, pending completions and disconnects before they touch current state. Repeat with local and transport closes. Preserve B’s prompt, queue and journal and reconcile A exactly once (CORE-05, CROSS-05). |
| **STATE-04 · P1** · Reproduced | The [desktop Goose composer](../src/shell/desktop/home.rs#L2150) creates `s_new`. Hold its [model selection](../src/state.rs#L2092), open `second` and release it. The sole `session/prompt` carried the first text to `second`. [`send_prompt`](../src/state.rs#L2136) reads the current session. This entry point is desktop-specific. | Bind the initial send to the client and ID returned by creation. If that target is unusable, preserve the unsent text for its owner. Check success and refusal while B stays open. B must receive zero prompts and no draft or model changes. Keep the existing model-refusal behavior on the intended session (CORE-03, CROSS-01). |
| **STATE-05 · P2** · Reproduced | Hold A’s [`session/set_config_option` reply](../src/state.rs#L2418). Load B with model `sonnet`, then release A. Its `mode=chat` replaced B’s model options. A [separate test](../src/state.rs#L3899) explicitly accepts a background agent push. | Distinguish replies to a session action from [agent notifications](../src/state.rs#L1412). Confirm the scope of each option with Goose. Apply the newest applicable answer, retain legitimate agent-wide updates and test two choices on the same chat in reverse order (CORE-07, CROSS-06). |
| **STATE-06 · P2** · Injected | Start a [Skills load](../src/skills.rs#L113) against A. [Reset the lists](../src/state.rs#L991), settle B successfully, then release A’s unsupported error. [`load_remote`](../src/state.rs#L381) marked B unsupported. [Recipes](../src/recipes.rs#L98), [Scheduler](../src/scheduler.rs#L489) and [Extensions](../src/extensions.rs#L449) share this path. | Check server generation and latest request on success, error and loading completion. Include [poll writes](../src/scheduler.rs#L514) and side effects such as the partial Skills warning. Repeat with a late success, error and overlapping pull to refresh. Only B may change the list or capability. Cover ORG-03’s independent scheduling flag too (GOOSE-01 to GOOSE-04, IOS-04, CROSS-02). |

#### Code chat and OpenCode session ownership

| Finding | Evidence and impact | Proposed change and acceptance check |
| --- | --- | --- |
| **STATE-07 · P1** · Injected | Send in chat `one` with session `sid1`, switch active state to `two` with `sid2` before dispatch. The HTTP mock received `POST /chat/one/session/sid2/prompt_async`. A 400 cleared B’s running flag. Separately, a successful [stop for A](../src/code.rs#L1749) cleared B’s running flag. [Send](../src/code.rs#L1628) captures the chat ID early and [reads the session and settings later](../src/code.rs#L1687). | Capture one immutable target, model, effort, agent and payload before spawning. Bind session creation, errors, stop and cache writes to the originating turn. Assert the entire route and body and that B stays running. Repeat with A lacking a session and with A reopened. Cover [ORG-01](#reproduced-defects) separately for a delayed first send (CODE-03, CROSS-01). |
| **STATE-08 · P1** · Inspection | [Cache reads](../src/code.rs#L1029) and [writes](../src/code.rs#L2736) use only the manager chat ID. An identically named chat under a second manager could show another account’s cached text, OpenCode session or reviewed files before refresh. | Partition by a non-secret server/account identity. Isolate old unscoped cache entries until ownership is known. Include chat lists, models, repositories, pending requests, polls and pull requests when switching. Relaunch against two managers with the same chat ID. Check offline and waking states and verify normal same-account restore (CORE-08, CODE-02, CROSS-02). |
| **STATE-09 · P2** · Inspection | [History success](../src/code.rs#L1191) checks the generation. An error still returns `true`, allowing [attach](../src/code.rs#L1160) to clear loading and continue. [Stream setup and cleanup](../src/code.rs#L1245) identify only the chat. [Diff refresh](../src/code.rs#L1925) checks the chat after awaiting, leaving same-chat races. | Recheck ownership after each wait, including failure and cleanup. A retired stream cannot clear its successor. Exercise A → B → A with failed history, delayed permission catch-up, old stream exit and reversed diff replies. Keep the newest loading indicator, stream, diff and marks (CODE-02 to CODE-04, CROSS-06). |
| **STATE-10 · P2** · Injected | Two consecutive [create actions](../src/code.rs#L2379) produced two `POST /api/chats` requests. The mock refused both. The [Start button](../src/views/code.rs#L1167) uses [field readiness](../src/views/code.rs#L1038). Device tap timing and duplicate workspace creation remain unverified. | Claim submission synchronously, disable repeat submission while pending and release on definite failure. Preserve fields and files. Hold creation, tap twice and assert one request. Refuse it, then explicitly retry and assert exactly one more request (CODE-01). |

**Implementation boundary.** A stable non-secret server/account identity scopes stored data. A connection generation identifies the live transport. A request or turn ID distinguishes overlapping work, including a return to the same screen. Check each where it matters. Closing a screen alone should never cancel or retarget work belonging to a background chat.

### Error handling and recovery

**Keep failed, unknown and confirmed outcomes distinct.** In particular, losing the connection after a send cannot prove that the server ignored it. The reviews at `0641583` followed requests from the initiating control through the client to visible state, retry, replay and persistence. See [evidence and limits](#evidence-for-the-three-behavior-reviews). The following findings are open. All remedies are proposed.

#### Permission requests and actions with side effects

| Finding | Evidence and impact | Proposed change and acceptance check |
| --- | --- | --- |
| **ERR-01 · P1** · Injected | Add a Goose request through the event pump, remove the client and [answer it](../src/state.rs#L2275). The request and open journal record disappeared although no response could be sent. [`respond_permission`](../crates/goose-acp-client/src/client/session.rs#L266) also discards a closed-channel error. [Turn cleanup](../src/state.rs#L2240) resolves pending records on the same assumption. | Surface a known enqueue or write failure. Keep a still-actionable request or record the interruption when its connection is gone. Distinguish local queueing, writing to the socket and remote outcome. Exercise no client, a closed sender, disconnect during write, server cancellation and normal answer. Never replay an approval. Acknowledging a lost request only dismisses the notice (CORE-05, CROSS-03, CROSS-05). |
| **ERR-02 · P1** · Reproduced | Seed a pending Code request outside the active stream. Return HTTP 200 with `{"version":1}` from `/api/permissions`. [Struct defaults](../crates/opencode-client/src/lib.rs#L678) yielded an empty list despite the [object check](../crates/opencode-client/src/lib.rs#L1513). [Reconciliation](../src/code.rs#L591) removed the request. | Require a `permissions` array and usable routing IDs before treating absence as authoritative. Preserve the prior queue for missing, malformed or unreachable data. Accept extra fields and an omitted optional `unreachable`. Extend the [decoder cases](../crates/opencode-client/src/lib.rs#L3170) with a missing key, malformed entry and explicit empty list. Only a valid authoritative empty result clears the reachable chat (CODE-03). |
| **ERR-03 · P2** · Injected | Set the active Code stream to A, answer a request and return HTTP 409. [The optimistic removal](../src/code.rs#L1769) was followed by a toast and removal of the suppression key. Two identical aggregate replies still listed the request. [The first poll skipped A](../src/code.rs#L610). The second restored it only after detaching. | On failure, reconcile with that active session or surface an unresolved decision until the stream confirms its status. Do not revive expired requests or automatically send a second decision. Cover rejection, ambiguous disconnect, expiry and a concurrent answer elsewhere. Preserve [stale-response suppression](../src/code.rs#L3712) and avoid waking unrelated chats (CORE-05, CODE-03). |
| **ERR-04 · P1** · Reproduced | A mock merge response of HTTP 200 with `{"merged":false}`, no SHA and no updated pull produced **Merged #42**. The handler also schedules a refresh. [Decode](../crates/opencode-client/src/lib.rs#L1700) allows default values. [The UI](../src/code.rs#L2219) treats any `Ok` as success. This tests an inconsistent response. Normal refusals should be non-2xx. | Require positive confirmation under the [merge contract](../crates/opencode-client/src/lib.rs#L565). For a missing or contradictory result, show an unconfirmed outcome and reread the same chat and pull request. Verify any returned pull number before replacing a row. Test confirmed success, false, malformed, 409, 422 and lost response. One confirmation must issue at most one POST (CODE-05, mock only). |
| **ERR-05 · P2** · Inspection | [Goose](../src/views/chat.rs#L324) and [Code](../src/views/code.rs#L1754) clear the composer after local acceptance. Both add optimistic text. On [Goose failure](../src/state.rs#L2197) or [Code failure](../src/code.rs#L1673) a transient error and [attachment recovery](../src/attach.rs#L1009) can leave a normal-looking message with no durable delivery status. | Track the send against its originating chat. Keep text recoverable after the toast expires. Preserve newer drafts, file limits and the rule against returning files to another chat. On an uncertain outcome reconcile history before offering a deliberate retry. Test refusal, disconnect after receipt, a full tray and navigation during failure. Verify visible status and exactly one accepted turn (CORE-03, CORE-06, IOS-06). |

#### Loading, decoding and recovery

| Finding | Evidence and impact | Proposed change and acceptance check |
| --- | --- | --- |
| **ERR-06 · P2** · Injected | Hold Goose `session/load`, inject a message chunk and return an RPC error. Reopening the same chat left the partial transcript in place with one load total. [The failure path](../src/state.rs#L1920) ends loading and [the reuse check](../src/state.rs#L1845) accepts any nonempty transcript. | Track replay completeness separately. Mark partial history visibly, retry on reopen or explicit refresh and reconcile without duplicating the first chunk. Preserve photos, unsent text and the [no-refetch path for complete chats](../src/state.rs#L4515). Test empty, partial and completed replays (CORE-02, CORE-04, IOS-07). |
| **ERR-07 · P2** · Reproduced | HTTP 200 with invalid JSON yielded `Ok(null)` for Code health and successful empty lists for chats and message history. Permission decoding rejected it. A legitimate 204 abort succeeded. [`json_of`](../crates/opencode-client/src/lib.rs#L1384), [chats](../crates/opencode-client/src/lib.rs#L1459) and [messages](../crates/opencode-client/src/lib.rs#L1876) allow this fallback. It can [report connected](../src/code.rs#L484) or [replace cached history](../src/code.rs#L1199). | Distinguish endpoints allowing no content from endpoints requiring data. Reject invalid envelopes before replacing trusted lists or cache. Keep valid empty responses, documented per-entry tolerance and 204 actions. This revises a documented fallback. Update the public contract and route cases together after confirming compatibility (CORE-01, CODE-02). |
| **ERR-08 · P2** · Reproduced | A Goose `session/prompt` result of `{}` came back as `end_turn`. [RPC completion](../crates/goose-acp-client/src/client.rs#L514) can also substitute null for a missing result. [Prompt decoding](../crates/goose-acp-client/src/client/session.rs#L184) supplies the normal success reason. | Verify supported Goose versions before tightening the contract. Distinguish a missing reason from an unfamiliar reason string. Surface uncertainty and preserve the transcript. Test missing, wrong type, explicit cancellation, refusal, token limit and a future string. Avoid repeating a possibly completed prompt (CORE-03, CROSS-05). |
| **ERR-09 · P2** · Inspection | [`set_config_option`](../crates/goose-acp-client/src/client/session.rs#L203) documents timeout but calls [the unbounded request path](../crates/goose-acp-client/src/client.rs#L235). A server can [continue answering pings](../crates/goose-acp-client/src/client.rs#L324) while withholding this response. An initial message can wait behind the model change. | Bound the configuration operation and reconcile the effective model on timeout. A timed-out request may still apply. Keep long-running prompts separate. Withhold just this reply, then deliver it late. The UI must recover and retain the original message and target without duplicate sends (CORE-07, STATE-04). |
| **ERR-10 · P2** · Inspection | [Code repositories](../src/code.rs#L527) discard fetch errors and [branches](../src/code.rs#L953) can look empty on failure. [Goose feature lists](../src/state.rs#L357) already distinguish unsupported, initial failure and refresh with prior data. | Reuse the distinction at the screen level. Keep known values scoped to the same server and repository. Show retry on a failed initial request, clear spinners and distinguish a genuinely empty repository list. Quiet background refresh can retain last-known data (CODE-01, IOS-04). |
| **ERR-11 · P2** · Inspection | [Extension setup](../src/extensions.rs#L539) writes secrets in sequence before configuration and [startup verification](../src/extensions.rs#L580). The UI distinguishes a configured extension that would not start. Earlier writes may already have succeeded if a later step fails. | Preserve staged feedback. Validate key/value pairing before the first write, identify the failed stage without logging values, reread state and make retry safe. Simulate failure at the second secret, configuration, verification and startup. Never declare connected early or delete an existing credential on an uncertain result (GOOSE-04). |
| **ERR-12 · P2** · Inspection | The [Code cache worker](../src/code.rs#L2659) survives a caught write panic and then marks the work finished. [Draining the queue](../src/code.rs#L2703) only proves it is idle. | Keep cache writes best effort. Distinguish a failed write in diagnostics without including chat content or credentials. Force a failing write followed by a successful write and relaunch. The worker must continue, the last readable cache must be handled safely and the independent permission journal must still reconcile (CORE-08, IOS-06). |

**Recovery rule.** Re-read state when a write may already have happened. Never infer permission, retry a merge, resend a message or create another workspace merely because the response was lost. Preserve useful degraded states such as [partial Skills results](../src/skills.rs#L118) and the [current model when the provider catalog fails](../crates/goose-acp-client/src/goose/providers.rs#L285).

### Type safety and API design

**Make invalid destinations and unintended actions hard to express.** At `0641583` the same Rust types can represent unrelated IDs, several booleans select consequential behavior and some required wire values can silently become defaults. Start at the point a request is built or data is accepted. Keep internal vocabulary aligned with [CONTEXT.md](../CONTEXT.md) and preserve public imports and serialized spellings. See [test conditions](#evidence-for-the-three-behavior-reviews).

#### Identities, trust and decisions

| Finding | Evidence and risk | Proposed boundary and contract test |
| --- | --- | --- |
| **TYPE-01 · P1** · Inspection | [Settings](../src/views/settings.rs#L97) reduces a parsed fingerprint to a boolean, losing the bytes and conflating a parse error with absence. [`probe`](../crates/goose-acp-client/src/probe.rs#L28) cannot compare certificates from that input. This is [NAME-01](#names-that-can-lead-to-a-wrong-action) at the API boundary. | Give Test connection and Connect the same validated trust configuration. Carry the [actual fingerprint](../crates/goose-acp-client/src/tls.rs#L27) when supplied. Reject invalid input before connecting. With a throwaway certificate, check default trust, matching and mismatched fingerprints on both paths. A mismatch must transmit no credential (CORE-01). |
| **TYPE-02 · P1** · Inspection and STATE-07 | [`prompt_async`](../crates/opencode-client/src/lib.rs#L1913) and [`reply_permission`](../crates/opencode-client/src/lib.rs#L2022) take multiple adjacent strings. Chat, session and permission IDs can be swapped or drawn from different snapshots. | Use distinct internal types for a Goose session ID, Code chat ID, OpenCode session ID and permission ID. Construct a Code destination from one chat snapshot. Supply it to send, stop, review and permission commands. Type distinctions catch swapped arguments. A runtime ownership check still has to catch a valid ID from another chat. Assert exact routes and request counts (STATE-07, CODE-03). |
| **TYPE-03 · P1** · Injected | Deliver requests 1 and 2 to different Goose sessions with the same tool call ID `repeat`. [Recording](../src/ask_journal.rs#L172) kept one entry. [Cancelling request 1](../src/state.rs#L1099) left one pending request and **zero** journal entries. Collision frequency depends on how servers allocate IDs. | Route live replies by connection and [ACP request ID](../crates/goose-acp-client/src/types/mod.rs#L541), preserving string versus number. Scope journal identity by server/account, session and tool call. Apply the same key to note, resolve, acknowledge and lookup. Migrate older `lost_asks` records conservatively. Cancel one, restart, acknowledge the other and assert no automatic decision (CORE-05, CORE-08). |
| **TYPE-04 · P1** · Inspection | [Incoming permission parsing](../crates/goose-acp-client/src/client.rs#L550) can substitute a blank session ID, [default tool call](../crates/goose-acp-client/src/types/mod.rs#L210) or empty options. Such a request could enter a queue that assumes usable identities and choices. | Validate mandatory fields at the transport boundary. Handle invalid requests explicitly under the supported ACP contract without granting anything or stranding a caller. Keep unfamiliar option IDs opaque. Exercise missing fields, unknown extensions and valid string and numeric request IDs. Preserve [unknown session updates](../crates/goose-acp-client/src/types/mod.rs#L514). |
| **TYPE-05 · P2** · Inspection | [`delete_chat(&chat_id, true)`](../src/code.rs#L2447) hides [workspace deletion](../crates/opencode-client/src/lib.rs#L1606). [Code permission answers](../src/code.rs#L1759) accept arbitrary text. | Name both workspace outcomes explicitly in the app. Model the three outbound decisions and translate to `once`, `always` and `reject` at the edge. Preserve today’s confirmed behavior pending the owner’s [NAME-02 decision](#names-that-can-lead-to-a-wrong-action). Verify cancellation sends nothing, the purge query is exact and no unknown choice maps to consent (CODE-01, CODE-03). |

#### Data contracts and application state

| Finding | Evidence and risk | Proposed boundary and contract test |
| --- | --- | --- |
| **TYPE-06 · P1** · Reproduced | With a Code chat and no OpenCode session, return `{}` from session creation. [`SessionMeta`](../crates/opencode-client/src/lib.rs#L857) defaults its ID. [Creation](../crates/opencode-client/src/lib.rs#L1852) accepted it and [send](../src/code.rs#L1690) stored an empty ID and issued `POST /chat/one/session//prompt_async`. | Require a nonempty ID before storing or using a created session. Reject a missing or blank ID on any route that would become a target. Reconcile the session list before retrying creation. Keep the draft recoverable, send no invalid request and accept unknown optional metadata (CODE-01, CODE-03). |
| **TYPE-07 · P2** · Reproduced | Send the same `session.idle` event with LF and CRLF blank lines and close each mock stream. The first yielded `SessionIdle`. The second yielded only `Disconnected`. [Framing](../crates/opencode-client/src/lib.rs#L2138) searches for two LF bytes and [drains a fixed separator length](../crates/opencode-client/src/lib.rs#L2098). | Parse [SSE line endings](https://html.spec.whatwg.org/multipage/server-sent-events.html#parsing-an-event-stream) and consume the actual separator length. Extend [stream fixtures](../crates/opencode-client/tests/routes.rs#L260) with LF, CRLF, lone CR, split delimiters, multiple frames and comment heartbeats. Require the same ordered events exactly once before disconnect (CODE-03). |
| **TYPE-08 · P2** · Reproduced | [`rfc3339_to_epoch`](../src/state.rs#L2343) treats `2026-10-01T02:00:00+02:00` and `2026-10-01T00:00:00Z` as 7,200 seconds apart and accepts `2026-02-31Txx:xx:xxZ`. The implementation assumes UTC. [Schedule durations](../src/scheduler.rs#L248) and [recipe ages](../src/views/recipes.rs#L122) depend on it. | Distinguish a calendar date from an instant. Validate date and time fields, support offsets or explicitly reject unsupported input. Preserve [bare dates](../src/state.rs#L7229), fractional seconds and documented compatibility cases. Check leap days, offsets, invalid fields and missing timestamps (GOOSE-01, GOOSE-03). |
| **TYPE-09 · P2** · Inspection | [Goose creation](../src/state.rs#L2012) takes raw metadata, an optional composer signal and an optional model. [Blank chat](../src/views/sessions.rs#L163), [Recipe](../src/recipes.rs#L243), [Skill](../src/skills.rs#L153) and desktop first send encode their intent in separate mutations. | Represent blank start, intentional draft and initial send explicitly. Keep metadata attached to its owner and translate at the ACP boundary. A Skill can also target an already open chat. Preserve that case, never auto-send a prepared draft and restore the right text on refusal (ORG-02, STATE-04, CROSS-04). |
| **TYPE-10 · P2** · Inspection | [`Remote<T>`](../src/state.rs#L309) permits loading, unsupported and an error message independently. [Diff state](../src/code.rs#L224) has separate loading, loaded and error fields. The [Goose transcript](../src/state.rs#L262) lacks a replay result (ERR-06). | Define allowed transitions per feature. Represent initial, ready, refreshing with prior data, unsupported, failed and incomplete where applicable. Keep the last good data separate from request status. Test initial failure, refresh failure, new server, empty success and retry. Use [`AskState`](../src/ask_journal.rs#L104) as an example of explicit alternatives. |
| **TYPE-11 · P2** · Inspection | [An OpenCode session model](../crates/opencode-client/src/lib.rs#L910) checks both halves of a model reference. [Prompt construction](../crates/opencode-client/src/lib.rs#L2117) splits an arbitrary string. A missing slash silently omits the selection and empty halves can reach the body. | Parse a model reference once. Preserve a provider and the remaining model ID, including any further slash. Distinguish no override from invalid input. Keep effort mapped to `variant` and agent separate. Test absent, malformed, nested and valid references against the exact request body (CORE-07, CODE-03). |

**Compatibility checks.** Introduce typed internals behind the current client APIs where possible. Review any public contract change independently. Compile all consumers and examples, run [ACP contracts](../crates/goose-acp-client/tests/contract.rs) and [Code routes](../crates/opencode-client/tests/routes.rs), and round-trip old settings, `lost_asks` and `code_cache` fixtures. Keep [credentials excluded from serialization](../src/state.rs#L85). Confirm the spelling of `sessionId` in ACP and `sessionID` in OpenCode and allow unknown additive fields. Record decisions about server compatibility and product behavior before freezing the affected cases.

## Performance

### Performance test plan

**Plan at `0641583` · Implementation pending.** Build a permanent performance suite alongside the functional tests, starting with [three Goose journeys on iOS](#first-performance-runs). Run both suites after a change to check whether behavior stayed correct and what got faster or slower. No device baseline, regression thresholds or required performance checks exist yet.

> **Owner’s timing preference.** Establish repeatable measurements before cutting and refactoring. Save the **initial performance audit and subsequent optimization (hill climbing) until after that work is complete**. Much of the implementation will change. The early runs preserve a point of comparison, and the later audit focuses on the code that remains.

#### Keeping the performance suite repeatable

- **Before cleanup**, version the scenarios, mock replies, transcript contents and sizes, interaction sequence, reset steps and measurement boundaries with the tests. Save the [baseline measurements](#deciding-whether-performance-regressed) against the exact Git commit.
- **During refactoring**, rerun affected cases unchanged on the same device, OS and build configuration. Record regressions and check for functional failures. If a workload or environment changes materially, version it and establish a separate baseline. Retain the original history.
- **After cleanup and refactoring**, run the complete suite on the finished revision. Compare it with the original baseline, then use that revision as the starting point for the [first audit and optimization cycle](#performance-audit-and-optimization).

#### What we can measure today

- **The existing timers stop inside Rust.** [Connection](../src/state.rs#L924), [session listing](../src/state.rs#L1679), [opening](../src/state.rs#L1913) and [reloading](../src/state.rs#L1347) have debug timings. `session/load.first-frame` means the first matching update reached [`apply_update`](../src/state.rs#L1367), even if it contains only metadata. [The watch](../src/timing.rs#L99) can outlive an empty replay or be replaced by a second load. A resolved RPC, readable text and [Send becoming enabled](../src/views/chat.rs#L51) are different observations. Record their order.
- **The build changes the measurement.** [`fast`](../Cargo.toml#L270) retains debug assertions. That includes [the timing module](../src/main.rs#L84) and [screen markup capture](../src/app.rs#L31). The [release profile](../Cargo.toml#L195) optimizes for size and strips symbols. Use an optimized, development-signed iPhone build for comparisons, without hot reload or an attached debugger. For stack traces, keep matching symbols in a separate profiling build with equivalent optimization. Confirm any improvement on the uninstrumented build.
- **The workload already matters.** The [composer experiment](../src/views/chat.rs#L251) used 50, 200 and 600 transcript items and a mounted Rust view. Reuse those sizes. Its historical best-case times exclude the iOS keyboard, WebKit layout and screen presentation. The [saved gallery](audit.js) and [scroll checks](measure-scroll-bottom.js) remain useful for visual correctness.

#### Options and tradeoffs

| Method | Best use | Cost and limitations |
| --- | --- | --- |
| Manual iPhone run with [Instruments](https://developer.apple.com/documentation/xcode/improving-your-app-s-performance) · Start here for diagnosis | Look for a main-thread stall in Time Profiler, late frames in Animation Hitches, or retained memory in Allocations and Leaks. Capture one trace per question. | Low setup once signed. Manual gestures vary and profiling affects the workload. Keep trace runs separate from ordinary timed runs. |
| [XCUITest](#live-ios-tests-on-the-mac-with-xcuitest) with [XCTest metrics](https://developer.apple.com/documentation/xctest/xctmetric) · First automation | Repeat a journey and keep results in `.xcresult`. Use `XCTApplicationLaunchMetric` for launch and `XCTClockMetric` for a defined action. Target the app explicitly with `XCTCPUMetric(application:)` and `XCTMemoryMetric(application:)`. | Requires the proposed Swift project and accessible WebView controls. Automation includes synchronization and query time. A matching accessibility element is a proxy for readiness. [Simulator](https://developer.apple.com/documentation/xcode/testing-a-release-build) uses Mac resources. Compare release numbers on the same physical iPhone. |
| [Signposts](https://developer.apple.com/documentation/os/recording-performance-data) and [Web Inspector](https://webkit.org/web-inspector/timelines-tab/) · When the UI lags | Correlate Rust work with [script, layout and paint](https://github.com/WebKit/WebKit/blob/main/Source/WebInspectorUI/UserInterface/Views/RenderingFrameTimelineView.js). Use [`XCTOSSignpostMetric`](https://developer.apple.com/documentation/xctest/xctossignpostmetric) for a stable interval once it exists. | Custom signposts need an iOS bridge and matching begin/end events. WebKit [renders in a separate process](https://github.com/WebKit/WebKit/blob/main/Introduction.md#L38-L44). Inspect the app and web content separately. Verify [Wry’s inspection setting](https://github.com/tauri-apps/wry/blob/2bfe45f48a166f4c172a460de23f925ec9e534b1/src/wkwebview/mod.rs#L493) on a diagnostic build. |
| Rust benchmarks with [Criterion](https://github.com/bheisler/criterion.rs/blob/master/book/src/user_guide/benchmarking_with_inputs.md) · After profiling | Compare the same inputs for [Markdown rendering](../src/markdown.rs#L6), event decoding, [diff parsing](../src/diff.rs#L122) or [Code history](../src/code.rs#L1336). Save [named baselines](https://github.com/bheisler/criterion.rs/blob/master/book/src/user_guide/command_line_options.md) on a stable host. | Fast to repeat and useful for attributing CPU cost. Excludes WebKit and real interaction. Start with existing client APIs or a private test driver for the binary. Keep private app internals private. |
| [Real private Goose](#real-goose-server-checks) · Separate comparison | Observe the actual private route, authentication, replay ordering, provider startup and reconnection on the phone. | Most realistic, least repeatable. Server load, model variation, network and provider costs can dominate. Use an isolated test chat, no tools and a small number of runs. Keep these results out of automatic regression checks. |
| [Xcode Organizer and MetricKit](https://developer.apple.com/documentation/metrickit) · Later | Check launch, hangs, memory and energy across real usage and devices if distribution warrants it. | Limited value for one tester. Metric reports are aggregated over time. Collecting them in-app adds integration and privacy decisions. Defer until there is a concrete question. |

#### First performance runs

**Pilot goal.** Run PERF-01 to PERF-03 manually to confirm that each starting state can be restored and each timing boundary observed. Automate these journeys and measure normal variation before recording the baseline.

1. **Prove the setup on the Mac.** Start `cargo run --locked -p mock-goose-server -- 3285` with the [default fixtures](../crates/mock-goose-server/src/main.rs#L8). Use `dx serve --ios` and the iOS Simulator. In Settings use `http://127.0.0.1:3285`, `mock-secret` and `/home/demo`. Leave Code unconfigured. Confirm that [the seeded chat](../crates/mock-goose-server/src/state.rs#L367), a message inside it, Send and Stop can be observed through Accessibility Inspector. Start manually if any step cannot be automated.
2. **Repeat on a phone.** Follow the [iPhone installation guide](iphone-setup.md#L145) for `dx serve --ios --device --release`. Relaunch the installed app independently. The mock [listens on Mac loopback](../crates/mock-goose-server/src/main.rs#L122). Use a private authenticated route to those isolated fixtures, such as tailnet-only proxying on the Mac, and enter its address on the phone. Use the same route throughout a comparison. Keep fixture settings separate from the real server.
3. **Automate only the repeatable actions.** Use the proposed [Mac UI harness](#live-ios-tests-on-the-mac-with-xcuitest) with separate files under `tests/ios/Performance/`. Reuse its interaction driver. Reset the mock history or start an equivalent fresh chat before each send so earlier runs cannot lengthen the transcript. Keep setup, fixture reset and final assertions outside timed intervals. Use explicit readiness conditions and deadlines. Configure a [performance test plan](https://developer.apple.com/documentation/xcode/writing-and-running-performance-tests) without the debugger, coverage or sanitizers. Verify the installed Rust bundle’s build separately from the Xcode runner’s build. Add the selected journeys before the [test freeze](#when-refactoring-can-start). Store measurements outside the protected test files.

| Case | Action and timing boundaries | What must remain true |
| --- | --- | --- |
| **PERF-01 · Launch and connect** · CORE-01, CORE-02 | Launch a terminated app. Separate the OS launch metric from time to [usable Settings](../src/state.rs#L800). From Save & Connect measure to a populated list with the seeded chat ready to open. Record foreground resume separately. | The expected list appears once. Exclude typing configuration, installation and compilation. Label first install, process relaunch and resume separately. |
| **PERF-02 · Open a Goose chat** · CORE-04, IOS-02 | Open **Seeded example chat** from a different chat. Record tap to first readable transcript content, expected last answer and enabled Send independently. Repeat after returning to the list and reopening the same chat. | Verify the user message, completed tool and final answer in order. Separate a [retained same-chat reopen](../src/state.rs#L1842) from an actual [server load](../crates/mock-goose-server/src/features/core.rs#L78). For repeatable loads alternate between two distinct populated chats and label the target. |
| **PERF-03 · Stream and interact** · CORE-03, IOS-02, IOS-03 | Submit `notool`. Measure tap to local message, first visible assistant text and completed response separately. On a second run use `slow notool`, type a draft, scroll up in a scrollable history, jump to latest and tap Stop. Record scroll hitch time, pauses in text updates and time to regain control. | Exclude the typing indicator and thinking text from first-answer timing. Preserve typed text, scroll position while reading older content and a single response. Verify Stop reaches the intended turn. Keep completed and cancelled runs separate. |

**Next workloads.** The existing mock [generates 40 slow answer chunks](../crates/mock-goose-server/src/turn.rs#L265) with [400 ms steps](../crates/mock-goose-server/src/turn.rs#L401). This gives a tester time to press Stop. To exercise rendering under load, add versioned synthetic histories of 50, 200 and 600 items with Markdown, tool cards and code. Replay a fixed number of identical bytes in evenly spaced chunks and in bursts. Record counts, sizes and cadence. Keep the same fixtures across revisions. Add these cases once the pilot works.

| Case | Workload and measurements | Control |
| --- | --- | --- |
| **PERF-04 · Attachments and memory** · CORE-06, IOS-05 | Repeatedly pick and remove the same large photo, then a set near the [tray limits](../src/attach.rs#L37). Track selection return to thumbnail, peak memory and settled memory after ten cycles. | Keep image dimensions and bytes fixed. Separate user picker time from [image conversion](../src/attach.rs#L290). Investigate continuing growth with Allocations and Web Inspector. |
| **PERF-05 · Network recovery and idle cost** · IOS-06, IOS-07 | Compare background/resume, explicit transport close and a silent connection. Measure loss detection separately from recovery to usable chat after connectivity returns. Compare idle and streaming energy use over equal windows. | Hold screen brightness and network conditions steady. Record reconnects, requests and wakeups. Keep [keepalive time](../crates/goose-acp-client/src/client.rs#L312) separate from [retry and replay](../src/state.rs#L1299). Check for duplicated messages or decisions. |
| **PERF-06 · Code** · CODE-02 to CODE-04 | Start with the [Code mock](../crates/mock-opencode-server/src/main.rs#L78). Compare no cache, [cached transcript](../src/code.rs#L1029), [reconciled history](../src/code.rs#L1182), active streaming and a large diff. | Record first cached content, fresh content and readiness separately. A real sleeping container adds a separate startup delay. Keep Goose results independent. |

#### Deciding whether performance regressed

1. **Test the measurement first.** Add a known 500 ms mock delay before the first answer in a disposable run. It should appear in first-answer time while local message feedback stays close to baseline. Delay only the load reply after the replay messages. Check whether Send readiness changes independently of readable text. If the instrumentation cannot separate these, resolve that before interpreting results.
2. **Identify where time went.** For one request, mark tap, local feedback, request dispatch, first relevant incoming message, state update and visible result. Use monotonic durations and per-operation IDs without chat identifiers. Keep server-side durations separate from the phone clock. A mock-to-real difference also includes server work and model generation. Avoid attributing that difference entirely to the network.
3. **Check the visual endpoint.** Verify the accessibility proxy against a short visual observation on the phone with synthetic content. A DOM change or animation callback alone cannot prove pixels were displayed. For scrolling try [`scrollingAndDecelerationMetric`](https://developer.apple.com/documentation/xctest/xctossignpostmetric/scrollinganddecelerationmetric) and confirm the transcript gesture produces a sample. Use Animation Hitches if it does not. Track hitch time per second of scrolling and the worst stall. [Apple’s responsiveness guidance](https://developer.apple.com/documentation/xcode/improving-app-responsiveness) flags about 100 ms for noticeable discrete input delay. A frame at 60 Hz is 16.7 ms and at 120 Hz it is 8.3 ms. These guide local investigation. Model response time needs separate expectations.
4. **Measure normal variation.** Start with two sets of ten measured repetitions on one unchanged optimized build per core mock case. [XCTest discards its first invocation](https://developer.apple.com/documentation/xctest/xctmeasureoptions/iterationcount). Reset fixtures and app state for each invocation, including warm-up. Record first-run behavior separately. Keep device, OS, thermal state, power mode, route and fixture fixed. For a change, alternate baseline and candidate builds in small batches. Report the median, range, sample count, timeouts and failures. Keep raw durations. Ten samples do not justify a precise p95.
5. **Keep correctness first.** Check [expected behavior](#functional-test-inventory) on every run. Report wrong chats, partial history, missing messages and duplicate sends as failures. Exclude those times from successful latency comparisons and show the failure count. Record any regression that persists in a second comparison for the [post-refactor audit](#performance-audit-and-optimization).
6. **Capture a baseline before restructuring.** Once the [behavior baseline](#when-refactoring-can-start) is sound, retain the reference samples for each workload. Repeat affected cases after each relevant change. Run [LIVE-01 to LIVE-03](#real-goose-server-checks) separately. Record the server version, provider, model, synthetic prompt label, network and whether the server was already active. Compare like runs on the same private route. Leave desktop in development and keep Android compatibility checks.

**Result record.** Save case ID, revision, app build and symbols, device, OS, Xcode and Rust versions, mock revision or real server/model, network route, fixture size, cache state, observation method, measured interval and units, samples, summary, failures and trace location. Share only sanitized results. [Debug screen dumps](../src/domdump.rs#L71), test screenshots, traces and server logs may contain private content. Keep raw captures local and use synthetic credentials and chats for instrumented runs.

#### Performance audit and optimization

1. **Audit the refactored app.** Rank the remaining delays by how often users encounter them and how much they affect the experience. Start with Goose on iPhone. Reproduce the highest-impact issue and use [the appropriate profiler](#options-and-tradeoffs) to identify the cause.
2. **Make one change at a time.** Record the hypothesis, target metric and comparison commit. Rerun the same workload and the functional suite. Check other performance cases for tradeoffs such as faster replay at the cost of higher memory use.
3. **Remeasure and repeat.** Confirm the effect exceeds normal variation in a second comparison. Keep improvements that preserve behavior and have acceptable tradeoffs. Record the decision, use the last accepted revision for the next comparison and retain the original and post-refactor baselines.

#### Performance history and automation

Keep sanitized results by Git commit, case, fixture version, device and build configuration. Generate a comparison report showing the baseline and candidate measurements, absolute and percentage changes, run variation, failures and whether each metric improved, regressed or stayed within normal variation. Label incompatible runs as incomparable.

Start with advisory reports. Run repeatable benchmarks in CI on stable hardware and keep the signed iPhone suite available on demand from the Mac. Introduce per-case regression thresholds only after repeated runs establish normal variation and a meaningful user impact. Track private Goose results separately so server or model latency cannot fail a client performance check.

## Post-refactor test audit

**Pending until all cleanup and refactoring are complete.** Run a full audit of the unit, integration, end-to-end and performance suites. Compare coverage with the [functional inventory](#functional-test-inventory) and [performance plan](#performance-test-plan), starting with Goose on iOS. Flag gaps, flaky or redundant tests, weak assertions, unrealistic mocks and dependencies on implementation details. Record what to keep, strengthen, add or retire and why. Keep the [pre-refactor baselines](#when-refactoring-can-start) in place throughout the refactor.

## Optional post-refactor reviews

After all cleanup and refactoring are complete, the project owner can decide which of these reviews to pursue. All four are optional.

- **Security and privacy** — Authentication, certificate validation, credential storage, sensitive logs, WebView security and tool permissions.
- **Data integrity and persistence** — Local storage, migrations, cache consistency, interrupted writes and isolation between servers.
- **Mobile UX and accessibility** — Navigation, gestures, keyboard behavior, loading states, screen sizes, text scaling and VoiceOver.
- **Release readiness** — Build settings, dependencies, signing, debug artifacts, installation, permissions and production configuration.
