# Repeatable mobile workload checks

## Simulator reference

The owner chose a [Simulator baseline](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#simulator-baseline-decision) for the refactor. Run this complete procedure once before the baseline freeze and once on the release candidate. Use the [two-method smoke](device.md#phase-boundary-smoke-check) at other boundaries. All physical-device procedures later in this document are deferred. They establish no prerequisites for the Simulator run.

Use a clean detached checkout, one unseeded debug Simulator app, the same build of both loopback mocks and a new private work directory outside Git. Set `REVISION` to the requested full SHA, `APP_BUNDLE` to the retained .app, and `LARGE` and `SE` to the two local Simulator UUIDs. Use the disposable English iPhone 17 and SE third generation on iOS 26.5. Record the model, OS, tools, profile, fixture and app hashes. Set `CAPTURES` to an empty directory. Keep only one subdirectory per original trial there. Keep all other files, controller directories, optional diagnostics, manual checks and summaries elsewhere. Inspect copies of raw xcresults only.

### Verified reference for the refactor

The [signed Mac report](mac-verification-results.md#phase-3-89b9fff-24) records
all 54 first attempts on `89b9fff4ed351269f0476c2d61e453bb1cedbfe3`.
The retained summary SHA-256 is
`b887539cf699e0c3ef466f142d9865e53ac8e636feedb1de365a654e7c4747ac`.
Use this iOS 26.5 Simulator reference for the final comparison. Its 37 functional
runs passed. Fifteen ordinary measurements contributed 78 intervals. Two delay
controls contributed 12 separate intervals. To reproduce the stored summary, use
the clean source checkout at that full SHA, its verifier, and all 54 original
capture directories. Compare the exported summary checksum with the one above.

The single photo produced one named thumbnail after 165.19 ms. The answer
delay moved the first answer by +454.77 ms and the local echo by −6.25 ms.
The load delay moved readiness by +371.15 ms. The videos show replayed content
while Send is dim. Events within one video frame have unresolved ordering.
The report contains the launch mode, other timings, mock observations, build
identities and visual findings. Physical-device measurements remain unrun.

### Release Simulator comparison

The [December 30 release report](mac-verification-results.md#phase-10-576ae0c-37) covers `576ae0c996e2527badbacaae19771e01b919287a` with the corrected lists. The original five passes were reverified by digest, method, outcome and Simulator. One keyboard check stopped without a verdict. The owner approved one separate second attempt of that case and the other 30 unstarted checks. The same executable, Simulators, fixture, observer and mocks were used in both windows. The verifier accepted 19 functional runs, 15 ordinary measurements and two delay controls. Combined summary SHA-256 `9f1db9dc1b1abc4076917ec3def95318a2f20dc57409094e5b27da7a929e59bb`.

The worker rechecked the frozen summary and found no shared run IDs, result bundles or callback IDs across its 54 captures and the 36 release captures. The 18 reset receipts matched observed invocations, including the launch warm-up. Keep the interrupted attempt and the [earlier release report](mac-verification-results.md#phase-10-c004dd9-35) separate. The earlier run on `c004dd971046a658debbf78ccb103a6f17ba76fb` passed 36 first attempts on December 29 with summary SHA-256 `66ea9775be442d87a19e586e9929b50da1e79165a52618dd472ef4dad61d5f04`.

On the corrected build, one named photo produced a thumbnail in 56.23 ms. The deliberate load delay moved readiness by +379.69 ms. The answer delay moved the first answer by +487.74 ms. Across the reference and corrected builds, all four recordings showed the question, completed tool and answer together before Send darkened on initial open. With the load delay, the loading indicator was still visible. On retained reopen, Send was already dark when the content appeared. Events within one frame remain unordered.

The [reference](mac-verification-results.md#phase-3-89b9fff-24) and [release run](mac-verification-results.md#phase-10-576ae0c-37) used the same iOS 26.5 models, fixtures, mock binaries, toolchain and debug settings. The two original disposable Simulators were gone. Their replacements had different instance identities. The comparator marked all 78 ordinary pairs and all 12 control pairs incomparable. Each interval has one observation per build and thermal state was unrecorded. These results show what worked and how long it took in each run. They establish no speed change. See the [six scenarios](performance-audit.md) for individual observations.

### Functional matrix

Follow the [installed setup and observers](device.md#simulator-trials). Run serially, pilot first. Install clean and start fresh mocks for each method. In place of the direct xcodebuild invocation use this command after installation. Set `TRIAL` to a unique short name.

```sh
python3 -B scripts/simulator-baseline.py functional \
  --revision "$REVISION" --app "$APP_BUNDLE" --simulator "$UDID" \
  --case "$CASE" --configuration "$CELL" --out "$CAPTURES/$TRIAL"
```

- On `17-large-light` run the separate Goose pilot with both observers. Then run the four standalone methods for drawer, picker cancellation, resume during approval and Goose with unreachable Code.
- Run keyboard and follow on all eight combinations of `17` or `se`, `large` or `axxxl`, and `light` or `dark`. Join the labels with hyphens, for example `se-axxxl-dark`. Confirm the actual text setting, appearance and screen before each group. The wrapper checks the destination and the recorded configuration. The operator checks what is displayed.
- Run Code without Goose, Code with a file without Goose and Code with unreachable Goose on `17-large-light` and `se-axxxl-dark`. These six checks bring the functional total to 19.
- Preserve first outcomes including observer checks, with no retries, skips or replacements. A failure blocks freezing. Keep the original evidence and investigate independently.

When rechecking an image failure at freeze, run the pilot first, then the image trial immediately. Restore mobile-fixture.txt in Files before the rest of the functional cases. Stage the six tray inputs separately for the later tray trial. Count the original image result once. A failure stops this candidate. Keep the entire preceding attempt separate.

### Timings and controls

On iPhone 17 Large light, follow [the single-method procedure](#record-one-simulator-calibration-run) for each row below. Reinstall the same clean app, use a new loopback controller with `--load-timings` and pass its directory with `--reset-dir` on every run. Set `--out "$CAPTURES/$TRIAL"`. Unset unused scenario overrides. Keep replay video for the two indicated cases. Stage and verify the respective picker inputs before their trials.

| Method | Test runner variable | Separate trial values |
| --- | --- | --- |
| CoreMeasurements/testLaunchAndConnect | None | Seeded, retain the actual launch mode |
| CoreMeasurements/testReplayAndWarmOpen | TEST_RUNNER_GOOSE_PERF_SCENARIO | seeded with video, history-50, history-200, history-600, load-delay with video |
| CoreMeasurements/testStreamAndStop | TEST_RUNNER_GOOSE_PERF_SCENARIO | seeded, even, burst, slow, answer-delay |
| WorkloadTests/testRecovery | TEST_RUNNER_GOOSE_PERF_RECOVERY | resume, close, silent |
| WorkloadTests/testAttachments | TEST_RUNNER_GOOSE_PERF_PICKER | image, tray |
| WorkloadTests/testCode | None | code-diff |

Review the two delay controls separately against their seeded runs. Keep the observed answer, echo, replay and readiness shifts and any ambiguity in visible ordering. Reopen the retained results from the same clean revision. Redirect to a new file outside the captures directory. At `bbadbd3` the exporter discards xcresulttool progress on stdout. Require a successful exit and valid JSON before recording a checksum. A file created by shell redirection alone proves nothing.

```sh
python3 -B scripts/simulator-baseline.py verify --revision "$REVISION" \
  --app "$APP_BUNDLE" --large "$LARGE" --se "$SE" --captures "$CAPTURES" \
  > "$SUMMARY" && shasum -a 256 "$SUMMARY"
```

Expect 36 capture directories for a new milestone, with 19 functional results, 15 ordinary measurements with 78 intervals and two controls with 12 intervals. The verifier reopens each xcresult on a copy, checks both XCTest views and compares the extracted measurements to the saved records. It checks order, identities, distinct callbacks, fixture and executable hashes, and the two replay recordings. Keep the summary and all raw evidence on the Mac. Publish the checksum, full source revision, sanitized observations, environment and independent verdicts. Single observations support a descriptive comparison only. Do not infer timing distributions, energy use, physical rendering or phone memory.

## Advisory Linux client replay

**Dedicated hardware and scheduled publication are Unrun.** At `ab79b73`,
the release client and both release mocks ran in an isolated Linux network
namespace with only loopback. Two independent bundles had 66 rows each.
For each of the 50-, 200- and 600-item histories, each bundle had two
warmups and 20 timed passes. All 132 invocations passed. The comparator
reported matched conditions, medians, ranges, repeat variation and changes
for all three histories.

The cloud test used a placeholder image digest and recorded the unavailable
power profile. Its timings are suitable only for checking the measurement
pipeline. An offline publication check wrote a first reference and read a
compatible prior ZIP using synthetic GitHub history. A stable performance
reference still requires a provisioned Linux x86_64 runner and downloadable
artifacts from a successful trusted workflow run.

The [benchmark](../../crates/mock-goose-server/examples/replay_bench.rs)
measures `load_to_decoded_history` in milliseconds for 50, 200 and 600 items.
Each invocation resets the [loopback controller](#loopback-fixture-controller),
connects to the Goose mock on port 3285 and finds the synthetic session.
Timing starts immediately before `session/load` and ends once both the reply
and final expected update have arrived through the public client. Order,
byte count, digest and request checks follow. Keep this profile separate
from signed iOS display measurements. Never supply private sessions.

### Release replay check

On `c004dd9`, both optimized mocks and the release client ran together in a private Linux network namespace with only loopback. Two fresh sets of 66 records passed. Each history size had two warmups and 20 measured loads per set. There were no failures, timeouts, reused run IDs or reused invocation IDs.

| Items | First median, ms | Second median, ms |
| --- | --- | --- |
| 50 | 47.31 | 51.56 |
| 200 | 70.52 | 74.17 |
| 600 | 108.89 | 103.64 |

The comparator accepted the two independent runs. In control mode, comparing the second set to itself returned three zero deltas. It rejected the same overlapping samples outside control mode and two different samples in control mode. This checks the measurement path on one build, with a shared cloud CPU, unavailable power profile and placeholder runner digest. It cannot establish a change in phone display performance. The subsequent layout proposal changed only the shared stylesheet and gallery, leaving these client and mock sources unchanged.

### Check two independent bundles

Use a clean committed checkout on the same dedicated host with Python 3.11+,
the pinned Rust toolchain and a readable power profile or CPU governor.
Provision `REPLAY_RUNNER_IMAGE` with the actual image SHA-256. Keep all four
loopback ports free. Run these commands from the repository root in Bash.

```bash
set -euo pipefail
export RUN_DIR="$(mktemp -d)"
export GITHUB_ENV="$RUN_DIR/conditions"
python3 scripts/replay-advisory.py environment
while IFS='=' read -r key value; do export "$key=$value"; done < "$GITHUB_ENV"
python3 -B -m unittest discover -s scripts/tests -p test_replay_report.py -v
cargo test --locked -p mock-goose-server --test workload
cargo build --locked --release -p mock-goose-server -p mock-opencode-server --bins
cargo build --locked --release -p mock-goose-server --example replay_bench
```

In another terminal at the same revision, start the controller and wait
for its ready message. If startup fails, stop here.

```bash
python3 scripts/performance-fixtures.py serve \
  --manifest tests/fixtures/performance/v1.json --bin-dir target/release
```

In the original shell, capture both bundles with the same executable.
Stop the controller with Ctrl-C after measurement.

```bash
PREVIOUS="$RUN_DIR/previous.jsonl"
for output in "$PREVIOUS" "$RUN_DIR/current.jsonl"; do
  target/release/examples/replay_bench --controller http://127.0.0.1:4385 \
    --revision "$(git rev-parse HEAD)" --output "$output"
done
python3 scripts/compare-performance.py --profile client-replay \
  "$PREVIOUS" "$RUN_DIR/current.jsonl" | tee "$RUN_DIR/comparison.json"
```

Check the JSON even after a successful command. Require `comparable`, zero
failures and 20 measured samples per side at each size. Each 66-row bundle
has two independent sets with one warmup and ten timed observations per size.
Inspect the medians, ranges, difference between set medians, and signed
absolute and percentage changes. Classification uses the reference repeat
variation. Latency is advisory. Failures, including failed warmups, count
separately and block publication as a successful reference. Retain failed
bundles for diagnosis. Missing intervals, overlapping identities or changed
runner conditions make a comparison invalid.

### Trusted history

The [workflow](../../.github/workflows/replay-benchmark.yml) targets one
`goose-replay` job at a time on the default branch, Mondays at 05:17 UTC
and by manual dispatch. Restrict the dedicated runner to the trusted
workflow. The runner needs GitHub CLI for read-only history access.
The helper records a hashed machine key, image digest, CPU, OS, power
settings and Rust version. It searches successful compatible runs of the
same workflow, using the first valid bundle as a reference when no compatible
history exists. A history permission error leaves the result incomparable.
Artifacts retain sanitized JSONL and the report for 90 days, keyed by commit,
fixture, machine, build, run and attempt.

## Loopback fixture controller

Run from the repository root on an isolated development machine. Use Python 3.11 or later and the checked-in lockfile.

```sh
cargo build --locked -p mock-goose-server -p mock-opencode-server
cargo test --locked -p mock-goose-server --test workload
cargo test --locked -p mock-opencode-server --test workload
python3 -m unittest discover -s scripts/tests -p test_performance_fixtures.py
python3 scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json
```

For optimized mocks build with `--release` and pass `--bin-dir target/release` to the controller. Keep build mode constant within each comparison. The controller binds 127.0.0.1 on port 4385. A reset launches fresh mock children on 3285 and 4399 and the Goose recovery proxy on 4386. Stop the controller with Ctrl-C. Leave any unrelated process on a busy port alone.

The controller rejects duplicate manifest keys and checks the generated v1 field types and values. The staged picker check applies the same rules to the version and attachment metadata. Keep counts and byte lengths as JSON integers.

Send JSON POST requests with Content-Type application/json. For each reset use a new UUID, even for discarded warm-ups. The controller checks reuse by UUID value across scenarios. Keep the original spelling for receipts, counts and transport requests. Reject a response unless version, invocation, scenario, readiness, counts, byte length and digest match [the manifest](../../tests/fixtures/performance/v1.json). A retained same-chat reopen stays within the current invocation.

```sh
id=$(python3 -c 'import uuid; print(uuid.uuid4())')
curl -fsS --json "{\"version\":1,\"scenario\":\"recovery\",\"invocation\":\"$id\"}" http://127.0.0.1:4385/reset
curl -fsS --json "{\"invocation\":\"$id\",\"action\":\"silent\"}" http://127.0.0.1:4385/transport
curl -fsS --json "{\"invocation\":\"$id\",\"action\":\"restore\"}" http://127.0.0.1:4385/transport
```

Recovery uses the proxy throughout. `silent` stalls forwarding in both directions. `close` drops connections. `restore` resumes forwarding to the same Goose process. Neither operation restarts the service. Reset before switching scenarios. The unauthenticated controller is only for local synthetic traffic.

### Recovery observations

Use the seeded recovery workload only. Its traffic fits below the 16 MiB read pause threshold. Larger arbitrary streams can hide a disconnect behind backpressure. Connect a single Simulator through 4386 and keep observers on the control port. Poll `POST /counts` with the current invocation. Record `proxy_attempts` before loss and after recovery. This counts TCP connections to the proxy, including refused retries during `close`. Each `silent` or `close` starts a new monotonic timer. `first_retry_ms` stays null until the proxy sees another connection during that loss. Restore freezes the reading, including null. A reset clears both observations. Keep health probes off 4386 or they will count as retries.

Use the first retry as an externally observed upper bound on detection. Allow over 90 seconds for silent keepalive expiry. An upstream disconnect during silence must stay hidden until restore or explicit close. Time restore to usable chat separately. For a disconnected open chat require one additional session load, no unsolicited prompt and a complete replay. Healthy resume can reuse the existing connection. In every case verify a fresh probe turn with one new prompt and a completed answer. Cached text and enabled Send alone can survive an outage. These are controller observations and acceptance criteria. Installed recovery, energy and wakeups still need native verification.

## Simulator results from trial 09

[Mac trial 09](mac-verification-results.md#phase-2b-d34da19-09) enumerated nine functional and three performance methods on iOS 26.5. All 13 invocation receipts matched the fixture. The launch measurement excluded the first-install warm-up. A missing chat row and changed first paragraph failed independently before clean restoration. The 500 ms answer delay moved first answer by +449 ms and local echo by −15 ms. In the separate load diagnostic the question, tool and answer tied at +361 ms, the server queued acknowledgement at +662 ms and readiness appeared at +749 ms. Retained reopen added zero loads. These samples establish Simulator calibration only. Rendering order, exact display onset, scrolling hitches and physical-device performance remain unresolved.

## Offline workload controls

- Run `node --test scripts/tests/attachment-picker.js`. Select the pinned large image once. The preview check rejects a missing thumbnail and requires a decoded 192 × 144 image. Each fault case selects three photos, changes bytes on the second selection, then compares the recovered image and thumbnail bytes with a clean third pick. A separate deadline check requires a single shared timeout. A separate browser check verifies source, object URL and canvas cleanup after decode failure, render failure and success. These controls cannot establish why the eighth selection failed on iOS. The six text files retain their order and all 7,999,999 bytes.
- Run `python3 -B -m unittest discover -s scripts/tests -p test_performance_fixtures.py -k recovery`. For explicit close or silence in the recovery workload, check `recovery_requests_match` on `/counts` after the fresh probe. Require one load before loss, a retry during loss, no additional load or prompt before restore, then one reload and one prompt for that same session. Stale totals, swapped sessions, a missing session and duplicate prompts fail. The controller returns no session IDs. A separate loopback ACP check passed through close, failed retry, restore, reload and prompt. Still check the visible answer separately. For healthy resume the same field allows one initial load with an optional second load, followed by exactly one prompt in the original session.
- Run `python3 scripts/test-inventory.py one large_diff_rejects_the_wrong_file`. With 100 mounted files and 2,000 additions, opening file 99 satisfied a filename-only check for file 100. Require the target name and its first and last added lines. The wrong file now fails that check and the intended file passes.

These controls prepare the inputs for the installed workloads. Native measurements and negative controls remain open.

## Standalone functional fixtures

Use [fresh mocks for one method](device.md#fresh-mocks-for-one-method) between standalone Simulator tests. The controller and functional helper share mock startup and shutdown. Only a performance reset supplies a workload profile and requires its acknowledgement. Keep one mock process per required service throughout a method, including any interruption and replay. Stop the helper before starting the performance controller.

Run `python3 -B -m unittest discover -s scripts/tests -p 'test_*fixtures.py'` after building the debug mocks. These offline checks cover the nine case mappings, fresh Code history, unavailable peers, isolated observer ports and shutdown. Installed execution remains a separate Mac check.

## Picker inputs

Set `PICKER_DIR=$(mktemp -d)` and run `python3 scripts/performance-images.py "$PICKER_DIR"`. The generator writes each file exclusively. Compare its JSON with `attachments` in [v1.json](../../tests/fixtures/performance/v1.json) using `python3 -B -m unittest discover -s scripts/tests -p test_performance_images.py`. The controller checks that metadata at startup. The manifest digest binds these inputs to capture records.

Use the 4,096 × 3,072 PNG alone for decode measurements. In a separate empty tray add the six text files in numerical order. Their combined SHA-256 covers concatenated bytes in that order. At 7,999,999 bytes the tray is one byte below the total limit. Its largest file is one byte below the per-file limit. These checks establish reproducible inputs only. Native picker, thumbnail and memory measurements remain unrun.

## Fixture definitions

The v1 `simulator_intervals` inventory maps each ordinary XCTest method and scenario to the exact metric names and units accepted from its attachments. It lists 81 durations in seconds across sixteen possible outcomes. First install and process relaunch are alternative retained launch outcomes. The delay controls use the seeded interval names and remain separate from ordinary results. The inventory supplies no timing resolution or signed-device comparison thresholds.

Adding the inventory changes the complete manifest digest. Recheck older captures in their original checkout with that revision’s scripts and v1 bytes. Never substitute a new digest into a retained record.

The v1 digest covers ordered UTF-8 payload bytes without extra separators. The generator in [performance-fixtures.py](../../scripts/performance-fixtures.py) checks the manifest at startup. Before reporting readiness the controller compares both mock acknowledgements with the original reset request, including JSON types. A missing or mismatched acknowledgement stops both mocks. Duplicate keys invalidate control requests, acknowledgements and observer events, so an ambiguous event cannot count as zero prompts. Protocol tests verify the payload separately.

- `seeded`, `recovery`, `answer-delay` and `load-delay` hash the seeded user text, tool title and last answer. The delay controls add 500 ms before the answer or before successful load acknowledgement, respectively.
- `history-50`, `history-200` and `history-600` count each completed tool card once between user Markdown and a fenced answer.
- `even` and `burst` hash the same 40 answer chunks. The first schedules one every 40 ms and the second schedules ten every 400 ms. Both use periodic deadlines. If the mock misses a period, it delays the next batch to avoid sending several batches together. `slow` retains 40 original slow chunks at 400 ms each.
- `code-diff` hashes the added contents in filename order across 100 files of 20 lines each.

The defaults failed the larger history and patch expectations with three visible items and two files respectively. Reusing mutated children retained a sent prompt. A stale binary with only a listening banner also incorrectly reported readiness. Negative timing controls detected changed thinking cadence and blocked concurrent requests. Keep these checks separate from app measurements. No signed reference, performance verdict or optimization follows from producer tests alone.

## Physical observation units

The v1 `phone_observations` inventory defines additional fields for future approved device measurements. No measurements, signed metric resolutions or comparison thresholds are implied. Keep the fixture from the tested revision for each retained bundle. The new inventory changes the manifest digest while leaving workload bytes and Simulator intervals unchanged.

- Separate OS launch seconds for first install and process relaunch from time to usable Settings.
- During seeded Stop, record scroll duration, total hitch time, hitch count and worst stall. Compute hitch seconds per second only for positive duration with a working scrolling trace. Record the longest visible draft update pause separately.
- Keep app and WebContent [memory readings](#attachment-calibration-on-the-simulator) in bytes for each process before picking, at peak and after ten removals. Record each settling interval in seconds.
- Count requests, reconnects and duplicate actions separately for resume, close and silent loss. Duplicate actions are functional failures. For idle and streaming windows match duration, brightness, route and power conditions. Keep wakeups, requests and reconnects as counts. Accept joules only from a source measuring energy in that unit.

For a calibrated scenario containing phone fields, the offline collector and retained capture verifier require the complete phone group in its declared units, including warm-ups. Use JSON integers for counts and byte readings. Each process peak must cover both its initial and settled footprint. Hitch time and worst stall must fit within a positive scrolling duration. A positive hitch count requires positive hitch time and vice versa. A positive duplicate-action count fails the recovery invocation and enters the local failure log. Pair positive, equal idle and streaming durations by iteration within each set. These arithmetic checks cannot establish trace quality, brightness or route identity.

Mark missing traces or unsupported readings unavailable with a reason. Never turn them into zero or infer device measurements from Simulator data. The collector still requires an independently calibrated `metrics` array.

## Replay calibration on the Simulator

This is Phase 3 Task 5's first check. No timed reference is approved yet. Start the loopback controller above on the Mac. Use a disposable iOS 26.5 Simulator with the software keyboard primed, tutorial dismissed and a fresh unseeded app install. Restore the same initial state for each independent run.

```sh
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance \
  -destination "platform=iOS Simulator,id=$UDID" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/CoreMeasurements/testReplayAndWarmOpen
```

Check that the functional scheme selects only the nine existing methods. Trial 09 verified the three CoreMeasurements methods. With WorkloadTests added, expect six Simulator performance methods including testRecovery, testAttachments and testCode. [Trial 12](mac-verification-results.md#phase-2b-0b203fb-12) confirmed both method counts and scheme isolation. The test connects to Goose, opens the certificate chat and returns to Chats. From the seeded row tap it records the first observed question, completed tool, full answer and enabled Send. It reopens the same chat without resetting either service. The sample times use monotonic seconds. Accessibility observations can tie and still require comparison with visible rendering.

The controller accepts `POST /counts` with the current invocation UUID and returns the invocation, total session loads and total prompts from that invocation's mock event log. Both readings for each interval are outside the measured tap and rendering work. Require one additional load on opening the seed, zero on reopening it, and zero prompts throughout. Preserve the receipt and both JSON interval attachments from the result bundle.

In a separate disposable build remove only the agent answer with message ID `seed_m1` from the Goose seed conversation, retaining the title, snippet, question and completed tool. Build both mocks in a separate target directory. Restart the controller pointing `--bin-dir` to those binaries. The same method must fail for missing answer evidence after the question appears. A setup or connection error does not count. Restore stock binaries and repeat from a clean install. Never replace the checked-in baseline with a diagnostic run.

### Launch calibration on the Simulator

Use the same loopback controller and a separate fresh, unseeded 17 Large light installation. Run only `-only-testing:GooseUITests/CoreMeasurements/testLaunchAndConnect`. A terminated process retains saved settings, so reinstall before switching methods. Verify every XCTest measurement callback resets the seeded mocks with a fresh UUID before launch. A timeout while waiting for the receipt is a setup failure.

Keep the launch metric and the clock interval through usable Settings. Check blank fields outside timing. Match each JSON attachment to its reset receipt. Distinguish first-install and process-relaunch recordings. Exclude any warm-up attachments from comparisons. The retained attachment includes seconds for Settings, Save & Connect to the hittable seeded row, and activation to that row after Home. Check the unique seed and certificate rows. For the negative control rename only the seeded title in a disposable mock. Require the populated list to appear and the expected row check to fail. Restore stock mocks and repeat cleanly. Do not count a setup or connection failure as a successful negative control.

### Stream and Stop calibration on the Simulator

Use the same seeded controller and a fresh unseeded install per method and scenario, including the controls. Prime the software keyboard as in [device.md](device.md). Run the following once for each row of the table with a new result path. Set `METHOD` and `SCENARIO` from that row.

| METHOD | SCENARIO | Observation |
| --- | --- | --- |
| testStreamAndStop | seeded | Ordinary local echo, answer, completion and Stop recovery |
| testStreamAndStop | answer-delay | First answer shifts by about 500 ms without a corresponding local echo shift |
| testReplayAndWarmOpen | seeded | Ordinary server load and retained reopen |
| testReplayAndWarmOpen | load-delay | Successful load acknowledgement delayed by 500 ms after replay was enqueued |

```sh
TEST_RUNNER_GOOSE_PERF_SCENARIO="${SCENARIO:?}" xcodebuild test \
  -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance \
  -destination "platform=iOS Simulator,id=${UDID:?}" -parallel-testing-enabled NO \
  "-only-testing:GooseUITests/CoreMeasurements/${METHOD:?}" \
  -resultBundlePath "$(mktemp -d)/Calibration.xcresult"
```

Check the receipt for the requested scenario, fresh invocation and exact delay fields. If Xcode fails to forward the variable as `GOOSE_PERF_SCENARIO`, record a setup failure. Never use a second seeded capture as the delayed trial. Run the mock timing control separately with `cargo test --locked -p mock-goose-server --test workload only_the_selected_reply_is_delayed -- --exact`.

For streaming, require one session load and prompt totals of zero, one and two. The first turn uses `notool`. Measure from Send through the exact user echo, the first assistant paragraph and the final answer suffix with Send enabled. Exclude thinking text. The second prompt uses `slow notool paragraphs` under the same scenario. Confirm the reading anchor holds, Jump restores follow and Stop recovers a usable Send with the two-line draft intact before Line 40. Keep the reset receipt and the stream and Stop attachments. For a disposable negative control change only the first assistant paragraph and require the missing first-answer check to fail even if the final suffix appears. Restore the stock mock.

For optional queue timing evidence, start the controller with a fresh local output directory outside the checkout. Use the same setting for stock and delayed runs.

```sh
LOAD_TIMINGS="$(mktemp -d)/loads"
python3 scripts/performance-fixtures.py serve --manifest tests/fixtures/performance/v1.json \
  --load-timings "$LOAD_TIMINGS"
```

With this option each startup attempt uses local files `load-N.jsonl` and `requests-N.jsonl`. After both mocks confirm the profile and the proxy starts, the controller saves the reset response in `reset-N.json` before replying. A failed startup can leave empty logs or gaps in receipt numbering. Reject incomplete files. A receipt alone cannot prove that XCTest received the response. The independent request log includes errors. The timing log covers only successful loads whose acknowledgement entered the outgoing queue. Within one mock process all four timestamps use nanoseconds from the same monotonic origin. `dispatch_ns` precedes dispatch and `dispatch_complete_ns` follows replay dispatch including response configuration. `ack_send_start_ns` and `ack_queued_ns` bracket the queue send. Neither measures socket delivery.

For the initial delayed replay, use the following conservative check on the same uninterrupted Simulator attempt.

1. Match the reset receipt, timing rows and exactly one count-to-tap XCTest activity by invocation. Confirm exactly one certificate load followed by one target load in the paired request log, zero prompts and successful timings for both synthetic session IDs. Check that XCTest observed one prior load and two afterward, with no additional load on reopen.
2. Read the `Replay` count-to-tap seconds from the retained XCTest activity. Add the tap-relative `server-load.answer` seconds. This bounds the time from just before the independent count request through the first accessibility snapshot containing the full answer. The mock logs a request before dispatch. Since the target was absent at that count, its dispatch began after the count timer started.
3. Compute `(ack_send_start_ns - dispatch_ns) / 1e9` for the target alone. Only if the XCTest duration plus documented timing uncertainty is strictly smaller than this mock duration can the accessibility observation be placed before enqueue. Require comparable clock rates and account for precision, drift and any interruption. Otherwise report ordering as unresolved. Never subtract absolute timestamps across processes or reuse a prior attempt's delay.

Keep the video review separate. This bound cannot establish visible text, tap causality or socket delivery. Older traces without the pre-send sample cannot supply the bound.

For the app-side ordering control, run this loopback test in isolation so another load cannot replace the debug watch.

```sh
cargo test --locked -p goose-mobile --bin goose-mobile \
  state::tests::sessions::replay_folds_the_transcript_before_session_load_completes \
  -- --exact --nocapture
```

The test server withholds the reply until the transcript contains the pushed answer and the chat still reports loading. After acknowledgement, the same single answer must remain and replay must be complete. The artificial wait makes this an ordering control only.

Debug builds print elapsed milliseconds from one monotonic load start. For a fresh open, read `@@TIME@@session/load.` lines. For reconnect, use `@@TIME@@session/load.reload.`. Compare the values within one isolated load. `first-frame` and `first-fold` bracket the first matching update in the app state handler. Metadata can trigger this pair. `rpc-return` marks the load future returning to the caller, including error returns. `resolve` follows the replay drain. Logging an update during the drain can add time to the resolve measurement. An empty replay can leave the watch armed. Keep independent transcript, success and visual evidence. These timestamps cannot identify socket arrival or WebKit presentation. No session IDs or message content enter the timing lines.

For delayed replay, compare the session load and acknowledgement with observed display on the same timeline. Report first text, completed answer and readiness separately. A tied snapshot or a server-side delay alone cannot establish rendering order. Keep hitches unmeasured unless an actual scrolling trace contains samples.

### Recheck a delayed replay without another Simulator run

Use the original delayed capture directory, the independently retained SHA-256 of `capture.json`, the original controller directory and the XCTest activities JSON exported from a disposable copy of that result. The Mac needs Xcode for extraction. The checker reads the evidence without launching XCTest or installing an app.

```sh
python3 -B scripts/check-replay.py --out "$OUT" --simulator "$UDID" \
  --capture-digest "$CAPTURE_SHA256" --activities "$ACTIVITIES_JSON" \
  --reset-dir "$LOAD_TIMINGS"
```

The command rechecks the capture and extracts the initial answer interval from the original bundle via a temporary copy. It requires a single matching reset, two distinct successful loads in request order, no prompt, a delayed acknowledgement for each load and one matching count-to-tap activity. For the trial 13 revision (`1b5bdd1`) the reset receipt lives in XCTest alone. That revision requires exactly one pair of controller logs when the independent receipt is absent. Check the certificate and target identities and the count observations against the original test. The mock generates session IDs at runtime.

The default verdict is `unresolved`. Only supply `--uncertainty-ns` after documenting an upper bound on clock drift and precision for an uninterrupted attempt. The command rounds the observed duration up to whole nanoseconds. It reports `before-enqueue` only when that duration plus the allowance is strictly below the target pre-send duration. Equality remains unresolved. Keep the video review and the clock justification alongside the result. Missing or mismatched records fail validation.

### Larger replay and completed stream workloads

Use the same wrapper, one fresh install and invocation per mode. Set `TEST_RUNNER_GOOSE_PERF_SCENARIO` to the exact name. Keep the seeded and delay trials separate.

- For `CoreMeasurements/testReplayAndWarmOpen`, use `history-50`, `history-200` or `history-600`. Open the certificate chat before the timed target. Confirm one more server load for the target, zero more on retained reopen and zero prompts throughout. Each phase records the first question, first completed tool, final answer, complete ordered history and independent Send readiness. The last answers are 48, 198 and 600 respectively. The first two histories also require the trailing question and completed tool. Missing, repeated or reordered markers invalidate completion.
- For `CoreMeasurements/testStreamAndStop`, use `even`, `burst` or `slow`. These are single completed turns with one load and one prompt. Require one echo, the first answer and all 40 ordered chunks with enabled Send. The even and burst cases use identical answer bytes. The slow answer takes 16 seconds to emit, so these completed profiles have a 30-second observation window. The seeded and answer-delay modes still require a separate interrupted turn, draft retention, follow, Jump and Stop before Line 40.

[Stream calibration](mac-verification-results.md#phase-3-7509807-08) exposed all markers even when the viewport returned to the opening text. After timing completion, require the bottom edge of the final text frame inside the exposed transcript and no hittable Jump, both before and after checking echo and controller counts. Continuous text can span several screens. Check video for clipping or a transient reset that settled accessibility frames might miss. Keep any unexplained reset on hold without tapping Jump to correct it.

Confirm receipt, scenario, independent counts and exported seconds. Compare the visible transcript with accessibility observations. Ties cannot establish exact presentation order. Negative controls should preserve the receipt and final marker while changing a middle item. Verify that no successful measurement is accepted.

### Recovery calibration on the Simulator

[The first calibration](mac-verification-results.md#phase-3-f9b6847-01) passed all three recovery modes and a restored positive in XCTest. The wrapper rejected all four exports. The [focused follow-up](mac-verification-results.md#phase-3-70d0f1a-02) parsed all four retained exports and confirmed controller timings. These remain diagnostics from the original runs.

For a new calibration, use the loopback controller with a fresh unseeded iOS 26.5 Simulator install for each mode. Stop ordinary mocks first. Enumerate both schemes unfiltered. Run the command separately with `MODE=resume`, `MODE=close` and `MODE=silent`.

```sh
TEST_RUNNER_GOOSE_PERF_RECOVERY="${MODE:?}" xcodebuild test \
  -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance \
  -destination "platform=iOS Simulator,id=${UDID:?}" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/WorkloadTests/testRecovery \
  -resultBundlePath "$(mktemp -d)/Recovery.xcresult"
```

Require the requested mode in the timing attachment. The default is close. A missing environment override must never substitute close for another mode. The test configures the proxy on 4386, opens the seeded chat and verifies its ordered replay. Resume uses Home and activation. For close and silent, wait for a new TCP attempt before restoring. Allow 120 seconds for the silent retry. Record the initial and final proxy attempts, loads and prompts from the XCTest activity. Keep a single fresh prompt and completed answer in the original session.

Pass the receipt and timing attachment pairs to `parse_recovery_attachments(attachments, invocation, manifest, mode=mode)`. The independent durations are seconds. For loss, `first-retry` measures the controller interval from interruption to the first new proxy connection. It is absent on healthy resume. `ready` includes the restore request or foreground activation, polling and the first observed complete seeded transcript with enabled Send. `probe` starts at Send after typing and ends at the completed answer and enabled composer. Count readiness only if the probe and backend checks pass. A completed request alone does not establish the exact rendering time.

For the stale recovery control use a disposable controller copy that omits only the post-restore load from the reported counts while still forwarding the response. Keep initial setup, the retry and the visible transcript intact. Require failure at the fresh replay check and no successful timing attachment. Restore stock and repeat from a fresh install. Never use these Simulator intervals for physical energy, wakeup or signed baseline claims.

### Attachment calibration on the Simulator

[The first calibration](mac-verification-results.md#phase-3-f9b6847-01) stopped at ambiguous Files labels in both modes. An exploratory driver completed the tray, but two image attempts failed on the eighth read. The [focused follow-up](mac-verification-results.md#phase-3-70d0f1a-02) passed tray natively, but Xcode indexing invalidated the capture. Image failed again on selection eight after cleanup. [The diagnostic run](mac-verification-results.md#phase-3-870b018-03) isolated the failure to the image load and confirmed all six tray intervals on a disposable copy. The [fresh tray run](mac-verification-results.md#phase-3-41b37e2-07) passed native checks and extraction. All six first queries hit, leaving exact onset unresolved.

For originals up to 4,000,000 bytes, including the 3,149,108-byte fixture, the picker starts a FileReader snapshot before requesting an image URL. It decodes a memory-backed Blob and can retry a failed decode as a data URL from the same bytes. If reading or decoding fails it can still use the original file URL. At `b648703` if the bounded read reports NotReadable or FileRead and the URL also fails, try reading the same selection once as a data URL. Never substitute an earlier selection, even with identical file metadata. At `2fad85a` a NotFoundError followed by a failed original URL gets one read of the same File after 250 ms. That wait shares the original deadline and the input stays mounted. A second missing result rejects the selection. The extra read does not run on denial, abort, exception or timeout. All attempts share the original 15-second deadline. Larger originals retain the direct decode and downscale path. Each selection keeps its own input through completion. Debug stdout distinguishes ReadAbort and ReadThrow from reader errors. ReadMissing, NotReadable and ReadDenied correspond to NotFoundError, NotReadableError and SecurityError. FileRead covers other reader errors. ReadTimeout identifies expiry while reading and DecodeTimeout identifies expiry while loading an image. After a failed original read and failed direct load the reader stage takes precedence. From `65a2a8e` a failed final data URL attempt also logs its own fixed error stage. Timeout still takes precedence when the shared deadline expires. Decode for this fixture means the snapshot read succeeded but decoding still failed. Use the same stdout capture and debugger exposure for both stock installations. The historical diagnostic trials used ten selections and removals. The current Simulator image case uses one selection.

[Request 19](mac-verification-results.md#phase-3-3803aab-19) failed on Open eight with a visible read rejection. The fixture digest still matched. The precise reader or decode stage is unknown. A separate Chromium test reproduced a transient reader error followed by an unusable file URL. Recovery now returns the selected file’s expected image and thumbnail even with a previously chosen file of the same name. A second control checks timeout and abort on the last read. Confirm this candidate on the Simulator before drawing a conclusion about the original failure.

[Request 20](mac-verification-results.md#phase-3-b648703-20) captured ReadMissing on Open eight with the source digest unchanged. Upstream WebKit [moves imported documents into temporary directories](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/ios/forms/WKFileUploadPanel.mm) and [can report NotFoundError for a missing blob or failed size lookup](https://github.com/WebKit/WebKit/blob/main/Source/WebCore/platform/network/BlobResourceHandleBase.cpp). Check the selected copy separately from the staged input. The Simulator version of this code and exact cause remain unconfirmed. The 250 ms delay is a recovery attempt on that error path only. Do not insert waits into the measurement or substitute a cached image.

[Request 21](mac-verification-results.md#phase-3-2fad85a-21) again returned ReadMissing. The app container retained seven matching imported copies after eight Opens. No eighth copy persisted across 250 ms observations. A delayed read cannot recreate an import which never reached the app. Do not use a prior selection as a fallback.

[The offline comparison](mac-verification-results.md#phase-3-ac67347-22) checked seven stock captures. All three successful eighth Opens occurred 63.20–63.74 seconds after the first, compared with 60.04–61.30 seconds in four failures. Where coordination logs were available, Files requested replacement then a move for successful imports. In three failing eighth imports it also requested deletion before the move. Two logs linked the deletion and move to the same inbox URL. This is consistent with a race at handoff. It does not identify the deleting process or establish an expiry time. Keep these original failures separate from any future comparison.

WebKit [documented UIKit cleanup after 60 seconds](https://github.com/WebKit/WebKit/commit/f875ce196d7387203274d8a1bd4acf9374e57508) and moved the upload bytes into WebKit-owned storage to keep them available. This suggests a specific race if a later import reuses an earlier inbox URL. Compare the first replacement at that URL to the deletion request, and place that deletion relative to the eighth replacement and move. A later successful Open can occur after the earlier cleanup. The seven retained timings measure taps and cannot determine that ordering on their own. Request 23 checks the coordination evidence and filename reuse.

Start the loopback controller and use a fresh unseeded iOS 26.5 Simulator install per mode. Generate the [picker inputs](#picker-inputs) once. Place only large.png in one empty directory and only tray-1.txt through tray-6.txt in another. Verify each staged directory by path on the Mac before selecting its files. Keep it separate from the functional mobile-fixture.txt folder.

```sh
python3 scripts/performance-images.py --verify image "$IMAGE_DIR"
python3 scripts/performance-images.py --verify tray "$TRAY_DIR"
```

Set the Files starting folder to the verified set on the disposable Simulator. Avoid Recents, hidden extras and duplicate names. Confirm the transferred bytes independently, using the verifier on the Simulator folder where available. XCTest can check names and controls but cannot read the selected bytes. Record any missing byte verification as a gap.

Run once with `MODE=image` and once with `MODE=tray`. Require the selected mode in the exported filenames. The default is image.

```sh
TEST_RUNNER_GOOSE_PERF_PICKER="${MODE:?}" xcodebuild test \
  -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance \
  -destination "platform=iOS Simulator,id=${UDID:?}" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/WorkloadTests/testAttachments \
  -resultBundlePath "$(mktemp -d)/Picker.xcresult"
```

For the owner-approved Simulator reference, attach the verified photo once. Require its named thumbnail and exactly one attachment in the tray. The tray run adds the six files individually in numerical order and removes them from the front. Require exact order after each change, one session load and zero prompts. In a separate disposable image build suppress only the thumbnail in the picker result. Verify that the Remove control appears but the named image check fails. Restore the original build and repeat.

Pass the seeded receipt, input JSON and timing JSON to `parse_picker_attachments(attachments, invocation, manifest, mode=mode)`. Keep every cycle or file separately. Input JSON identifies the intended fixture. Select the single matching Files cell, ignoring repeated labels on its children. Timing starts at observed disappearance of both Cancel and Open and ends at the first accessibility query finding the named image or text file's Remove button. The XCTest activity flags a hit on the first query. Treat those samples as unresolved for display onset. These intervals exclude browsing and can miss work during dismissal. They cannot establish image decode duration or actual paint time.

Keep memory measurements separate. For a future approved device run, record the app and WebContent process footprints with Instruments before the first pick, through all ten cycles and at a consistent idle interval after the last removal. Preserve the peak, settled reading, idle interval and trace per process. Never substitute the XCTest runner's memory for app memory. No physical-device measurements have been collected.

### Code calibration

Use the loopback controller with both mocks built from the same revision as the driver. Start with a fresh unseeded iOS 26.5 Simulator install. The controller resets the servers only. An existing app cache would invalidate the cold measurement.

```sh
xcodebuild test -project tests/ios/GooseUITests.xcodeproj -scheme GoosePerformance \
  -destination "platform=iOS Simulator,id=${UDID:?}" -parallel-testing-enabled NO \
  -only-testing:GooseUITests/WorkloadTests/testCode \
  -resultBundlePath "$(mktemp -d)/Code.xcresult"
```

Pass the original code-diff receipt and code-seconds JSON attachment pairs to `parse_code_attachments(attachments, invocation, manifest)`. Check the native verdict and compare accessibility observations with visible rendering. Times are monotonic seconds with four separate origins.

| Start | Observations |
| --- | --- |
| First sidebar chat tap | Seed answer and enabled Send, recorded as cold-content and cold-ready |
| Send slow notool | One prompt echo, first answer prefix and complete answer with enabled Send |
| Second sidebar chat tap | Read-only cached turn, fresh marker and enabled Send, recorded as cached, fresh and ready |
| Diff tap | All 100 ordered filenames, +2000 −0, zero reviewed, and exact first and last added lines under fixture-100.txt |

Only the second history read for this code-diff session waits two seconds and adds “History refreshed.” The completed streamed turn must survive reconciliation. The manifest digest covers patch contents. The injected wait is for distinguishing cache and server observations. Keep these timings separate from normal service latency. Missing the cached state fails calibration even if the refreshed result looks correct.

In a disposable mock build change only the last filename to fixture-101.txt while retaining the totals and patch lines. Require failure at the diff check after history and stream pass. Restore the original binaries and rerun on a fresh install. [The first calibration](mac-verification-results.md#phase-3-f9b6847-01) reached Review but failed the same snapshot check on stock, the wrong filename and restored stock. The control can establish coverage only after stock passes. The [focused follow-up](mac-verification-results.md#phase-3-70d0f1a-02) obtained no Review snapshot after 26 WebView lookups. [The diagnostic run](mac-verification-results.md#phase-3-870b018-03) identified XCTest error 10006 from multiple matching WebViews. The driver now takes one application snapshot per poll, requires a single Review heading and checks only its nearest WebView, excluding nested WebViews. Keep all 100 names, totals and both exact boundary lines in the same snapshot.

### Offline attachment checks

Run these from the repository root with Python 3.11 or later.

```sh
python3 -B -m unittest discover -s scripts/tests -p test_ios_schemes.py
python3 -B -m unittest discover -s scripts/tests -p 'test_*attachments.py'
```

The scheme checks resolve the UI test target and its source and resource phases. They check complementary performance class filters in the two shared schemes. On Mac, enumerate both schemes without a method selector before relying on the selected replay case. A filtered run alone cannot establish isolation.

For launch, use `parse_launch_attachments(attachments, invocations, manifest)` with the UUIDs in reset callback order, including warm-ups. For an independent record, use a fresh [timing directory](#replay-calibration-on-the-simulator) per method. Read `reset-N.json` in numeric attempt order, including callbacks with empty logs. Match each flat response's version, exact invocation spelling and scenario to the XCTest request and its counts, byte length, delays and digest to the attached workload and manifest. Require readiness and account for every callback. Pass the original attachment pairs without deduplicating them. Only the final callback supplies retained seconds, identified as first-install or process-relaunch.

For each replay method, pass the three logical XCTest attachment names paired with their raw JSON bytes to `parse_replay_attachments(attachments, invocation, manifest)` in [measure-ios.py](../../scripts/measure-ios.py). Use the exact UUID spelling from the controller and the decoded v1 fixture manifest. Keep duplicate entries in the input so the parser can reject them. It checks the requested receipt and returns seconds grouped by `server-load` and `retained-reopen`. Question, completed tool and answer may tie. Readiness is independent. Validate the XCTest verdict, independent counts and visible rendering separately. Use `parse_stream_attachments` with the same arguments for stream and Stop seconds. Both parsers default to seeded. Pass `scenario="answer-delay"` for delayed streaming and `scenario="load-delay"` for delayed replay. Native extraction and calibration remain open.

### Record one Simulator calibration run

Use a clean detached checkout at the requested revision. Build and install the matching Simulator app as in [the pilot procedure](platforms.md), keeping the original app outside the checkout. Use a fresh, unseeded install and the loopback controller described above. For a single method, the following wrapper can replace its direct xcodebuild command. Pass through the same TEST_RUNNER environment variables for the chosen mode. Keep control builds separate.

```sh
OUT="$(mktemp -d)/capture"
python3 -B scripts/run-simulator-measurement.py \
  --revision "$(git rev-parse HEAD)" --app "${APP_BUNDLE:?}" \
  --simulator "${UDID:?}" --case WorkloadTests/testCode --out "$OUT"
```

For the next required replay sign-off, retain successful attempts independently of Xcode attachment retention. Use the disposable iPhone 17 on iOS 26.5 with Large text, light appearance and software keyboard. Use a fresh unseeded installation and output directory for each of `seeded` and `load-delay`. Run the following once per scenario in place of the direct XCTest command.

```sh
OUT="$(mktemp -d)/capture"
TEST_RUNNER_GOOSE_PERF_SCENARIO="${SCENARIO:?}" python3 -B scripts/run-simulator-measurement.py \
  --revision "$(git rev-parse HEAD)" --app "${APP_BUNDLE:?}" \
  --simulator "${UDID:?}" --case CoreMeasurements/testReplayAndWarmOpen \
  --replay-video --out "$OUT"
```

This opt-in records the entire Simulator display around Xcode. Use only synthetic data. Keep replay.mp4 and the independent capture.json checksum locally. Verify playback and coverage of both opens even on a successful run. A digest checks file integrity only. If recording fails, preserve the first result and flag the gap without retrying. Report recording overhead as a possible influence on timing.

Locate the two Seeded example chat transitions after the certificate chat. Match them in order to the XCTest tap activities and independent load counts. Review adjacent frames using their presentation timestamps. For each open, report the last absent and first readable frames for question, completed tool and full answer, plus the loading and ready composer states. A readable answer alongside visible loading establishes coexistence. Record occlusion, dropped frames and ambiguous transitions as unresolved. Keep the video timeline separate from XCTest uptime and mock enqueue times unless a shared timestamp anchor and uncertainty are available for that attempt. Recorder launch time cannot serve as that anchor.

For automatic reset verification, start a dedicated controller with `--load-timings "$LOAD_TIMINGS"` before each focused run. Add `--reset-dir "$LOAD_TIMINGS"` to the wrapper command. The directory must exist and be empty before XCTest starts. The wrapper reads reset receipts in numeric attempt order and retains them in capture.json for offline rechecks. Every controller response must match the corresponding XCTest workload and invocation, including discarded launch callbacks. A mismatch blocks the measurement. Earlier captures without this option still require independent manual verification.

The wrapper checks the installed executable against the supplied build, then checks the install and Git revision again after Xcode exits. It accepts only an explicit Simulator UUID. Keep the entire output local. The run.json file records the hashed Simulator identifier, method, source revision, executable and result digests, run UUID, command start and end times and exit code. The timestamps include Xcode build overhead. For individual intervals use the measurement in run.json. It contains the retained invocation UUID, scenario and phase-qualified timings in seconds. The fixture digest identifies the exact v1 bytes. A failed Xcode command retains the requested scenario and records a null measurement when a result bundle is available.

A nonzero exit remains a failure even when a bundle is retained. On a zero exit the wrapper verifies a temporary copy against the full capture digest and reads both xcresulttool views and attachments from that copy. Xcode 27.2 can create database.sqlite3 on the first query. Only a new regular index in the temporary copy is moved aside before rechecking both hashes. An existing index remains part of the digest. Any change to the retained bundle invalidates the result. It requires one pass for the requested method and Simulator within the command window, with no skips, failures or repetitions. Any test counts reported by the sole device configuration must agree with the summary as exact integers. A rejected result leaves the bundle for diagnosis. Use a new output directory for any rerun.

The wrapper exports attachments into a temporary directory and validates the JSON for the selected method before rechecking the bundle digest. It preserves duplicate logical names so the parsers can reject them. Compare the requested picker, recovery or delay mode to the retained scenario. A successful launch retains only the last callback after checking every warm-up.

[Xcode 27.2 calibration](mac-verification-results.md#phase-3-f9b6847-01) confirmed the device ID, epoch timestamps, counts and method identifiers. The exporter appends `_0_<uuid>` before the JSON extension and can list newer attachments first. The reader strips only that exact suffix. For multiple launch receipts it requires distinct positive numeric manifest timestamps to determine callback order. [Retained launch exports](mac-verification-results.md#phase-3-68145fd-11) confirmed this order against XCTest activities. The warm-up timing attachment appeared after both receipts, so match it by invocation. Never infer order from the manifest array alone.

On a zero Xcode exit the wrapper writes local `capture.json` before extraction with null measurement. Keep its SHA-256 separately. It is diagnostic evidence only. After a parser fix, use `recheck_capture(out, udid, fixture, expected_digest)` from the wrapper with the original output directory, Simulator UUID, fixture bytes and retained capture checksum. This reads the two views and attachments again, checks the original time window and bundle digest, and returns a result in memory without rebuilding, running XCTest or replacing the first result. Retain the original rejection alongside any later analysis. Earlier bundles lacking this file can support parser diagnostics only. For manual diagnosis use a disposable copy. Querying the retained bundle directly can alter it.

```sh
scratch=$(mktemp -d) || exit 1
cp -R "$OUT/result.xcresult" "$scratch/result.xcresult" || exit 1
xcrun xcresulttool get test-results summary --path "$scratch/result.xcresult"
xcrun xcresulttool get test-results tests --path "$scratch/result.xcresult"
xcrun xcresulttool export attachments --path "$scratch/result.xcresult" --output-path "$scratch/attachments"
```

Verify invocation receipts, negative controls and visible behavior independently. The wrapper cannot establish which source produced the supplied app or provide a signed reference.

### Convert exported Simulator attachments

To replay an ordinary Simulator performance bundle on Mac, use `read_simulator_bundle(bundle, record, udid, fixture, cases, rows, used_callbacks)` in [measure-ios.py](../../scripts/measure-ios.py). Supply the independently verified capture record, original fixture bytes, expected method list and one independent result row per method. Each row adds `invocation` from the reset observer to the five result fields below. For launch, supply all reset IDs in order. The reader checks the destination, scheme, command result, fixture and bundle digests, time window, XCTest reports and attachments on a disposable copy. A focused record must agree with the requested method and mode. Keep injected delay controls on the focused path.

With retained exports and independently checked verdicts, pass `rows`, the grouped attachments, the decoded fixture and the shared callback set to `simulator_cases`. Results follow row order. Only a complete pass reserves callback IDs, including discarded warm-ups. These helpers do not establish the source of an installed app or supply a signed reference. The existing capture command still runs one selected method.

For a retained multi-method performance export, call `exported_attachment_groups(folder, cases)` with the independent list of expected methods. If only the bundle is available on Mac, `export_attachment_groups(copy, cases)` exports all methods once from a disposable bundle copy and removes its temporary files. Both functions return logical names and raw bytes grouped by method. Require exactly one group with JSON evidence per method. Reject reused export paths across the entire manifest. Keep duplicate logical names for the interval parser and order launch receipts by timestamp within their own group. The multi-method layout has synthetic coverage only.

For each successful method, call `simulator_case(row, attachments, invocation, manifest, used_callbacks)` in [measure-ios.py](../../scripts/measure-ios.py). Supply only the case, scenario, iteration, warmup flag and status from the independent test result. Use the logical name and raw byte pairs from `exported_attachments`, including duplicates. Share a set of callback UUIDs across all bundles, separate from the set used by `check_cases`. A failed or skipped test must still fail the run. Retain its diagnostics separately.

| Case | Scenario | Invocation |
| --- | --- | --- |
| CoreMeasurements/testLaunchAndConnect | first-install or process-relaunch | Ordered reset UUIDs including discarded callbacks |
| CoreMeasurements/testReplayAndWarmOpen | seeded, history-50, history-200 or history-600 | One reset UUID |
| CoreMeasurements/testStreamAndStop | seeded, even, burst or slow | One reset UUID |
| WorkloadTests/testRecovery | close, silent or resume | One reset UUID |
| WorkloadTests/testAttachments | image or tray | One reset UUID |
| WorkloadTests/testCode | code-diff | One reset UUID |

The resulting case uses the retained invocation and seconds (`s`) named by phase and event, such as `server-load.ready` and `retained-reopen.ready`. Only a complete invocation can supply iteration zero. A discarded launch callback carries Settings alone. Keep injected delay controls in the dedicated parsers.

Run `python3 -B -m unittest discover -s scripts/tests -p test_ios_intervals.py` and repeat with `test_simulator_case.py`. These checks use synthetic exports. Native extraction, timing resolution and registration of calibrated metrics in v1 remain open. The injected runner still supplies synthetic summaries.

## Compare sanitized intervals

The comparator can be checked independently of iOS using synthetic records.

```sh
python3 -m unittest discover -s scripts/tests -p test_compare_performance.py
python3 scripts/compare-performance.py --manifest "$METRICS" "$REFERENCE" "$CANDIDATE"
python3 scripts/compare-performance.py --manifest "$METRICS" --control "$REFERENCE" "$REFERENCE"
```

Each input is JSONL with one row per interval. See [the synthetic rows](../../scripts/tests/test_compare_performance.py) for field names. Use one run UUID per set and one invocation UUID per case, scenario and iteration within a set. Changing the warm-up flag cannot create a second invocation for the same iteration. Every interval in that invocation shares its UUID, build configuration, scheme, device, OS, toolchain, mock revision, fixture digest and fixture size. Units and observation methods can differ across metrics. Duplicate JSON keys invalidate a sample, even if the final value would pass. Preserve warm-ups and failures in the input. Record a missing timing as a failed row with a null value and a reason. Use `timeout` for a timeout. Do not publish local paths, hardware identifiers or private routes.

A metrics manifest contains a `metrics` array. Each entry declares `case`, `scenario`, `metric`, `unit`, `direction` (`lower` or `higher`) and numeric `resolution` in that unit. The two-path command will use the v1 fixture manifest's metrics once calibrated. Until then, omitting `--manifest` only compares the groups present in the inputs. It cannot detect a group absent from both files and cannot classify changes. Do not use that preliminary mode for baseline acceptance.

For a signed comparison, use the complete calibrated v1 file. The controller, collector and comparison command check the generated workloads, picker metadata and both observation inventories. Include all non-launch scenarios, including the two power windows. Register all four fields for each retained launch mode (111 total definitions for one mode, 115 for both). Select at least one mode and keep warm-ups separate. A partial mode, changed unit, missing scenario or extra field fails validation. The comparison command checks each input row against the exact file length and SHA-256. Editing even a resolution requires a new fixture digest and matching captures.

A standalone file containing only `metrics` is for isolated comparison tests. It has no v1 workload identity. Run `python3 -B -m unittest discover -s scripts/tests -p test_measure_ios.py -k CalibratedManifestTests` and `python3 -B -m unittest discover -s scripts/tests -p test_compare_performance.py` for synthetic controls. These tests leave the checked-in v1 bytes and all device resolutions unchanged.

Direct JSONL comparisons use the same [phone observation checks](#physical-observation-units) as offline collection. A positive duplicate-action count invalidates the recovery invocation. Pair idle and streaming windows by set, warm-up flag and iteration within each input. Require the same device, OS, build mode, route, power state and reported screen brightness for both windows, including warm-up pairs. A failed window excludes both from their metric summaries and counts both as failed observations. Only the original timeout counts as a timeout. All successful measured pairs across the two inputs must use the same duration because energy and wakeups are totals. Keep reported brightness fixed across all successful measured pairs in both inputs. Independently confirm actual screen brightness and trace quality.

With complete seeded Stop phone observations, the report includes `scroll_hitch_ratio` separately from the calibrated groups. For each successful measured invocation, divide hitch seconds by scrolling seconds from the same gesture before taking the median. For example, one second of hitches during two seconds of scrolling and one during ten seconds yield a median of 0.30 s/s. The diagnostic checks both inputs’ measurement conditions and stays unclassified even with repeated sets. Verify the trace independently. Simulator-only input has no such result.

The comparator checks matching iteration slots and rejects overlapping IDs except for an identical control. An incorrect outcome invalidates every interval for that invocation. Failure counts are per metric and should not be added across metrics. Only intervals explicitly marked `timeout` count as timeouts. Other intervals in a failed invocation remain excluded regardless of input order. Successful measured rows determine the median and range. A zero reference median has no percentage change. Incompatible conditions suppress deltas. Read `reference_unit` and `candidate_unit` separately when the shared unit is null. If a side mixes devices, cache states, units or other comparison conditions, it retains counts and any shared unit but has no pooled median, range or variation. A consistent side retains its own statistics. For synthetic classification the advisory band is the spread of reference set medians plus the metric resolution. The comparator uses the decimal representation of each parsed reading to calculate medians and compare against the inclusive boundary without adding a rounding tolerance. Without repeated reference sets or a metric definition the result remains unclassified. The collector must separately enforce the prescribed warm-ups and two sets of ten. No timing summary overrides a functional failure.

## Device driver and capture preparation

The [device mock routes](device.md#device-mock-routes) isolate private test origins from the shared schemes. The driver now exposes the same nine functional and six performance methods in device source. Keep XCTest verdicts, individual mock reset receipts and separate Instruments observations for each approved trial. No device release binary, networking, test result or timing resolution follows from compiling the driver. The command-line tool currently supports `--check-app` only. The signed collection command in Task 7 remains a target for Task 6.

## Capture validation before native calibration

Run `python3 -m unittest discover -s scripts/tests -p test_measure_ios.py` for the synthetic runner checks. On the Mac, check the retained release app and adjacent build record from a clean checkout before installation.

```sh
python3 -B scripts/measure-ios.py --check-app --revision "$MEASURED_SHA" --app "$APP_BUNDLE"
```

The preflight checks the revision, executable and fixture hashes, bundle identifier and iPhoneOS platform. It asks codesign to verify the signature against the Apple anchor and app identifier. Keep diagnostics local. It performs no installation and produces no samples. Provisioning for the selected phone and the declared release and signing modes still require independent verification. The Task 7 collection command remains unavailable. Collection uses an injected runner and repeats the preflight before installation.

The runner installs the retained app once, checks its installed hash around each scheme and writes each result to a new bundle. The collector reads the summary from that bundle, verifies its digest before and after extraction, and checks the run, destination, start time and expected cases. The functional run must pass before either performance set. Each synthetic performance set requires one warm-up and ten measured iterations per case. Failed or incomplete captures keep their output directory for diagnosis. Use a new directory on the next attempt.

For each bundle, `read_summary(copy)` must include the decoded xcresulttool reports under `xctest_summary` and `xctest_tests`. The shared `read_xctest_views(copy)` reads both from the disposable copy. Keep raw reports local. XCTest start and finish times must fall in order within the recorded run window. Collection and retained verification require one matching destination and configuration, exact pass counts and one explicit pass per expected GooseUITests method in any order. Substitutions, nested cases, retries, failures and skips invalidate the bundle. Count each method once even when it reports multiple scenarios or iterations. The collector checks those invocation rows separately. Older synthetic captures missing either report cannot establish coverage.

The injected runner must return the integer command exit code from both `install` and `run`. Only zero succeeds. A failed installation stops before the first scheme even if the same binary is already installed. A failed scheme can leave a bundle for diagnosis. The collector validates case failures before checking the command exit so it can retain failure rows, but never writes a passing sidecar after a command failure. Rechecking requires explicit integer zeros for `install_exit_code` and `exit_code` on each sidecar. Older synthetic captures without those fields cannot establish success.

The injected runner reports the revision of the running Goose and Code mocks with `mock_revision()`. Verify both services against the same pinned mock build. The first reference uses the app revision. To compare another app build under identical conditions, retain those mocks and record their original revision separately from the candidate app SHA. The collector checks the reported revision before installation and on both sides of each run. Changes invalidate the capture. A native implementation must establish this identity from the actual running services independently of the app build record.

The full six-method collector requires the calibrated v1 fixture whose bytes match the build. Keep the uncalibrated v1 for mock and Simulator work. Standalone metric lists are useful for isolated tests but lack workload identity.

### Joining device observations

For each performance set, the summary reader returns `cases` and `phone_observations` as separate lists. Keep the original evidence local. Capture and retained replay use the same validation.

- Register a unique invocation per case, scenario and repetition including warm-ups. A passed case supplies its XCTest `intervals` using the ordinary `simulator_intervals` field names and units. The idle and stream power windows have empty XCTest interval lists.
- For each successful invocation with physical fields, supply one independent observation record with `run`, `case`, `scenario`, `iteration`, `warmup`, `invocation` and `intervals`. Register only the physical fields for that scenario in this record. The two lists may have different orders. A wrong run, missing or repeated ID, changed warm-up flag or unpaired observation invalidates the capture. Keep functional bundles free of performance records.
- Each interval contains only `metric`, `unit` and a finite nonnegative numeric `value`. The collector checks both sources separately before combining them. A fabricated zero cannot replace a missing trace. Use the failure procedure below on the independent observation record.
- Run `python3 -B -m unittest discover -s scripts/tests -p test_measure_ios.py` for the synthetic capture, replay, export and negative controls. These checks cannot establish whether a device trace or observation method is valid.

Each sidecar records the release bundle ID, build mode, signing mode, Xcode and Rust versions alongside the source revision, binary hash, mock revision and fixture digest. Recheck all nine fields against the independent build record. Capture, replay and comparison require lowercase hexadecimal identifiers with 40 characters for each Git revision and 64 for each SHA-256 digest of the app executable and fixture. Duplicate JSON keys invalidate build records, fixture manifests and sidecars. The three sidecars are local evidence. They include the destination identifier and must stay out of published data. Native result parsing, app reset between iterations, actual interval extraction and sanitization still require the calibrated XCTest runner. No measured baseline exists.

### Failed capture diagnostics

When the injected runner returns a matching bundle with a failed, timed-out or skipped case, `collect` writes a local `<label>.failures.jsonl` and raises an error. Each line identifies one affected invocation, its case, scenario, iteration, warm-up status, expected metrics and units, scheme, run, source revision and bundle digest. A failed case with the explicit reason `timeout` counts once as a timeout. Raw messages, device identifiers and partial timings stay in the local bundle. An interrupted set can report the failures observed before interruption. Missing cases are never synthesized.

For missing physical observations, supply a nonempty `unavailable` object on that invocation’s phone observation record. Map each affected metric declared for that scenario to `missing-trace` or `unsupported`. Omit those metrics from `intervals` entirely, including any placeholder zero. If XCTest passed, supply all remaining readings. The collector records the incomplete invocation as failed even when XCTest passed. Explicit timeouts and skips keep their original status. The failure log retains the validated reason codes without raw details or partial readings.

The failed set gets no passing sidecar. A functional failure blocks the first performance set. A failure in either set blocks reference export. Contradictory passes carrying a failure, untrusted bundle identities and malformed case inventories fail validation. These diagnostic files are separate from comparator input.

## Local comparison export

The offline `export_samples` function in `scripts/measure-ios.py` checks the functional bundle and both performance sets through `verify_capture` before creating `samples.jsonl` beside the bundles in the capture directory. It uses the verified bundle digest as a trace reference, hashes the destination identifier and takes fixture size and digest from the same bytes. The exported sets keep iteration zero as a warm-up and retain the run and invocation UUIDs. A failed capture stays local for diagnosis and cannot become a passing reference.

Before writing or revalidating an export, compare the combined sets to themselves. Every metric must have zero absolute change. An incomparable group has no delta and blocks export even when the comparison command succeeds. A zero median can still have an undefined percentage. Different durations confined to discarded warm-ups are allowed when idle and stream durations match within each pair. Keep the original bundles for diagnosis if this check fails.

Supply the device model, OS version and a symbols reference along with observations keyed by performance invocation UUID. Each observation needs cadence, route class, cache, power and thermal state plus a `methods` mapping from every measured metric to its observation method. For idle and streaming energy windows, also supply `brightness` per invocation as the normalized iOS screen setting from 0 to 1 inclusive. For example, record 50% as `0.5`. The exporter copies the number to every interval in the window. Missing brightness blocks export. Never substitute a default for an unavailable observation. Use sanitized labels. For the route use a class such as `loopback`, `direct` or `relay`. Begin with a letter and use ASCII letters, numbers, spaces, underscores or hyphens. Supply a symbols label instead of a local path. Export and verification reject the destination identifier, URL schemes with `://` and numeric port suffixes in text fields. Review every label before sharing. A private machine name can look like an ordinary label. The caller is responsible for matching these external observations to the actual conditions. The exporter rejects unknown or missing invocations, mismatched metric names and reused output paths. See `test_export_keeps_sets_warmups_and_invocation_identity` for a synthetic round trip through the comparator. This path has no native result reader yet.

## Rechecking retained evidence

Run the synthetic controls from the repository root. From a clean checkout, generate a local review candidate outside Git with the following command.

```sh
python3 -B scripts/check-baseline.py inventory --run-rust > "$RUN_DIR/candidate.json"
```

The candidate lists the source revision, proposed protected paths, full Cargo test identities per target, and expected methods per shared scheme. With `--run-rust`, each selected target runs against the discovered names, including the entire app behavior namespace. Omitting the flag only checks discovery and reports `rust_executed: false`. The source and scheme checks flag missing target membership, conditional suites or overlapping class selection. Confirm actual methods in the native result bundles before review. Keep the ordinary workspace run for doctests and private units. Never copy the candidate to `protected.json` or treat discovery as signed evidence.

```sh
python3 -B -m unittest discover -s scripts/tests -p 'test_*baseline*.py'
python3 -B -m unittest discover -s scripts/tests -p test_measure_ios.py
```

- `scripts/check-baseline.py` compares literal paths against an available full base commit, including committed, staged, working tree and untracked changes. Its passing-name check compares one target at a time. The CLI deliberately fails until the measured revision and manifest have been reviewed.
- `scripts/baseline-rust.py` runs one locked Cargo package and target per invocation. Supply an exact name list for selected cases or a namespace prefix such as `behavior::` and the complete list under it. A successful exit with zero protected matches, a skipped case, an extra attempt or incomplete output fails verification.
- `verify_capture` in `scripts/measure-ios.py` takes the retained directory, independent build record, device, fixture path, expected scheme names and a summary reader. It checks one functional bundle and two separate performance sets from one installation. Each bundle must match its sidecar and satisfy the full case and interval requirements independently. Reused runs or invocations fail.
- Use `verify_samples` to recheck an existing export without writing files. Supply the same independent inputs as for export and the SHA-256 hex digest retained separately at export time as `expected_digest`. Keep the original observation records and case order. After checking the digest, the verifier reconstructs the exact JSON lines from the three bundles and observations. Even reordering rows fails. A checksum taken from the file under review cannot establish its original identity.

Both collection and retained verification pass the summary reader a temporary copy with the original bundle name. The reader must return the summary before the temporary directory closes. As in the Simulator wrapper, only a newly generated database.sqlite3 on that copy is excluded from the final comparison. Replacing a pre-existing index, modifying other files or changing the retained result invalidates the read. Allow temporary space for one bundle at a time.

The summary reader uses synthetic data in these tests. Checking a real xcresult still requires native extraction and comparison against the reviewed signed reference. No manifest, protected revision or CI gate has been activated.
