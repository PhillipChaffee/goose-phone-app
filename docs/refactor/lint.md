# Full-lint advisory trial

The [pinned rules](https://github.com/PhillipChaffee/full-lint/tree/8b2d924b2381f85a6477b34df284528cc8d1b5c3) ran on a disposable Linux x86_64 checkout of the Phase 4 app at `db90c49871e3e7574dd48f1ade8bb928d5ab5d63`. The existing CI checks remain authoritative. The trial identified work for Phases 6–9.

## Reproducing the trial

Start with a clean checkout. Wrap the existing workspace lint tables with the exact [managed block markers](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/lib/drift.sh). Add reasoned exception comments to the existing Clippy settings for duplicate transitive versions, Dioxus single-threaded futures, explicit Option matches, crate-private visibility and process exits. Inspect the pinned installer and invoke `bash install.sh rust --ref 8b2d924b2381f85a6477b34df284528cc8d1b5c3 --github` from the disposable checkout. The trial used `FULL_LINT_DIR` pointing at the verified pin.

The installer changed the managed Cargo tables and toolchain and generated the gates launcher and two GitHub workflows inside the clone. All five packages retained workspace lint inheritance. Rust 1.98.0, denied missing docs and denied rustdoc warnings were preserved. The pin added llvm-tools-preview. The local and upstream Clippy identifier lists were identical.

Run `./gates tools`, `./gates list`, `./gates sync --check`, and `./gates --serial`. The trial used the shared host build cache, two Cargo jobs and one Rust test thread. If the Cargo target directory is external, create the checkout's local `target/` for the LCOV output. Link checking was limited to local files and public documentation hosts. Private routes were excluded.

## Results

The serial command exited 1. Its coverage invocation ran the tests but could not write `target/lcov.info` because the checkout's local output directory was missing. After creating it, `cargo llvm-cov report` exported the same recorded data and exited 0 with all three 95% thresholds. The JSON summary independently reported the following.

| Coverage | Covered / measured | Result |
| --- | ---: | ---: |
| Lines | 13,489 / 13,985 | 96.45% |
| Regions | 21,327 / 22,162 | 96.23% |
| Functions | 2,039 / 2,094 | 97.37% |

| Gate | Observed result | Follow-up |
| --- | --- | --- |
| Format, documentation, tests, sync-check | Passed all four. The synced config reported the five documented exceptions. | Preserve these settings during integration. |
| Clippy | Failed on two missing reasons in `crates/mock-goose-server/tests/common/mod.rs` and two doc punctuation diagnostics in the Code mock. This parallel compile stopped at the first failing targets. | Fix scoped reasons and doc text in Phase 9 and rerun all targets. Consult the owner before editing existing tests. |
| Cognitive | 37 functions scored above 15 under Arborist 0.2.1. | Use the feature splits in Phases 6–8 and inspect remaining mocks, tests and diagnostics in Phase 9. |
| File length | Four Rust files exceeded 1,000 effective lines. `src/state.rs` had 2,584, `src/code.rs` 2,085, `src/views/code.rs` 1,671 and `crates/opencode-client/src/lib.rs` 1,281. The original scan reported 19 over the limit. | Follow the feature and protocol splits in Phases 6 and 7. |
| Spelling | 200 diagnostics, including Apple's UDID being flagged as a misspelling of UUID. | Register verified domain terms and fix genuine misspellings in Phase 9. |
| Markdown | 194 issues in 18 files. | Fix formatting in retained guides and distinguish versioned evidence from current instructions. |
| Links | 38 errors across `docs/refactor/results.md` and `docs/review-findings.md`. The checker reported 18 exclusions and three unsupported entries. | Qualify historical paths with their source revision and repair active links. |
| Secret scan, duplication | Passed both. The duplication scan found 251 clones and 3.23% duplicated tokens against a 5% limit. | Preserve history scanning. Use the functional splits to remove meaningful duplication. |
| Advisories, license check | Both OSV gates failed. The snapshot listed 33 known advisories across 20 packages, including six high-severity records. The license scan also reported license expressions outside its allowlist. | Triage reachability and compatible updates. Review licensing before enabling enforcement. |
| Shell lint, shell format | ShellCheck passed. shfmt proposed changes in `scripts/check-server.sh` and the two scripts in `scripts/verify/`. | Apply formatting separately and verify the diagnostic commands. |
| Workflow YAML, workflow lint | Both passed. YAML lint emitted spacing warnings in the secret-scan workflow. | Keep the existing scan and tidy the warnings in Phase 9. |
| Cargo deny advisories | Reported 13 vulnerability errors, five yanked-version errors and one unsoundness error. | Reconcile with the OSV list by package and pinned version. |
| Cargo deny licenses, bans | Eight rejected-license errors. The bans check reported 41 duplicate-version errors and two banned dependencies. | Review the dependency chains before changing versions or proposing exceptions. |
| Unused dependencies | Cargo Shear flagged `base64`, `dioxus-html` and `tokio-rustls` from the app manifest. | Verify test-only, platform and feature consumers first. Preserve any used dependency. |
| Task markers | 37 matches contained `TODOIST`. Separate disposable fixtures confirmed the rule rejects both the real extension key and a standalone task comment. | Correct marker boundaries upstream before changing the shared pin. Preserve the extension key. |

Phase 9 owns the remaining integration decisions. The upstream gate counts all tracked Rust files outside vendor directories. Some findings are in immutable reference files, including the trust test and the iOS sessions fixture. Meeting the limit there requires an explicit policy decision about the frozen source before Phase 9.

## Cognitive complexity above 15

| File at the measured revision | Function | Score |
| --- | --- | ---: |
| `crates/goose-acp-client/examples/goose_smoke.rs:34` | `main` | 17 |
| `crates/goose-acp-client/examples/perm_loss.rs:339` | `side_effect` | 16 |
| `crates/goose-acp-client/tests/trust.rs:26` | `start` | 20 |
| `crates/mock-goose-server/examples/ios_sessions.rs:22` | `verify_replay` | 17 |
| `crates/mock-goose-server/examples/ios_sessions.rs:60` | `sessions` | 20 |
| `crates/mock-goose-server/src/main.rs:370` | `serve_ws` | 18 |
| `crates/mock-opencode-server/src/routes.rs:158` | `chat_server` | 22 |
| `src/attach.rs:1073` | `restore_thumbnails` | 16 |
| `src/citations.rs:140` | `scanned_files` | 23 |
| `src/code.rs:1602` | `pump_events` | 18 |
| `src/code.rs:1810` | `fold_text_part` | 19 |
| `src/code.rs:2386` | `merge_pull` | 22 |
| `src/code/target.rs:286` | `submit` | 16 |
| `src/code/target.rs:398` | `failed` | 20 |
| `src/diff.rs:122` | `parse` | 17 |
| `src/diff.rs:317` | `pair` | 18 |
| `src/icons/tests.rs:16` | `collect_literal_icons` | 32 |
| `src/selfscan.rs:202` | `production_exclusions` | 16 |
| `src/selfscan.rs:651` | `lex` | 42 |
| `src/selfscan/stylesheet.rs:93` | `subject_of` | 17 |
| `src/selfscan/stylesheet.rs:244` | `missing_writers` | 17 |
| `src/serverkit.rs:629` | `session_loop` | 27 |
| `src/state.rs:976` | `dial` | 16 |
| `src/state.rs:1151` | `pump_for` | 39 |
| `src/state.rs:1491` | `apply_update` | 19 |
| `src/state.rs:1683` | `apply_tool_update` | 23 |
| `src/state.rs:3300` | `confirm` | 22 |
| `src/views/chat.rs:699` | `transcript_with_delivery` | 18 |
| `src/views/session_settings.rs:93` | `mode_icon` | 23 |
| `src/views/settings.rs:96` | `SettingsView` | 37 |
| `tests/behavior/cross_feature/standalone.rs:12` | `standalone_backends_keep_credentials_separate` | 28 |
| `tests/support/code.rs:50` | `handle` | 18 |
| `tests/support/goose.rs:84` | `account` | 23 |
| `tests/support/goose.rs:187` | `probe_b` | 17 |
| `tests/support/trust.rs:44` | `respond` | 29 |
| `tools/test-layout/src/main.rs:19` | `possible` | 20 |
| `tools/test-layout/src/main.rs:178` | `use_default_path` | 17 |

## Phase 7 measurements

On `0631a637cc3c4f2c21117f53e648019aa3efa343`, the same pinned rules
covered 301 Rust sources. Files over 1,000 effective lines fell from four
to zero. Functions above the cognitive complexity limit of 15 fell from
37 to 25. The UI work carries forward four shipping functions from this
report, namely `restore_thumbnails` (16), `transcript_with_delivery` (18),
`mode_icon` (23) and `SettingsView` (37). The two remaining shipping state
functions over the limit were `dial` (16) and `confirm` (22). The other
findings are in examples, tests, support or analysis tools. The existing
CI checks remain in place.

## Phase 8 measurements

On `c22fff1baf3d91e8faf270bf3a9a07adb998c0fc`, the pinned checks covered 308 tracked Rust files. None exceeded 1,000 effective lines. Functions above the cognitive complexity limit of 15 fell from 25 to 21. The four UI functions identified in Phase 7 are within the limit. The production state functions still over it are `dial` (16) and `confirm` (22).

## Phase 9 gate readiness

The pinned source checks covered 308 Rust files on `d4d8165`. No file exceeded 1,000 effective lines. Functions above 15 fell from 21 to 19. The connection attempt helper leaves `dial` at 12, and separating option merging leaves `confirm` at 10.

The existing CI remains authoritative. The shared marker rule still flags 37 occurrences of the real Todoist key. Four functions in frozen tests and fixtures score 20, 17, 20 and 28. A separate review of the shared rules is needed to enforce them while keeping both the published reference and the real key.

The pinned mutation command enumerated 2,644 mutations in the app on `0334f59`. Explicit workspace discovery found 4,096 across all five packages. Discovery measures scope only. No application mutation score or hosted 60-minute result is available. The existing mandatory coverage upload, platform builds, test placement, baseline verification and history secret scan remain in force. A fresh full coverage run, the scheduled mutation result and a dedicated replay runner are still needed for the corresponding claims.

## Shared CI follow-up

The owner approved finishing the mobile refactor with the current CI checks required. Adopt the shared rules in a separate change after checking the items below. The mobile milestone can proceed with the existing CI, protected scenarios, Android build and Simulator checks.

| Follow-up | Current evidence | Evidence needed before changing required checks |
| --- | --- | --- |
| Task markers and frozen sources | The pinned rule flags 37 occurrences of the real Todoist key. Four frozen functions also exceed the shared cognitive limit. | Check a reviewed marker rule on both the real key and an actual task comment. Reconcile the frozen sources with the complexity limit and keep the baseline verifier passing. |
| Coverage and hosted parity | Current CI requires 95% workspace line coverage and a successful Coveralls upload. The Phase 5 trial reported 96.45% lines, 96.23% regions and 97.37% functions on its then-current tree. | Measure each dimension on a clean final candidate at 95% or higher. Show a successful upload and retain separate checks for protected tests, test placement, platform compilation, gallery and secret scanning. |
| Mutation scope and duration | At `0334f59`, the pinned command discovered only the app's 2,644 mutations. Explicit workspace selection added 1,452 in the clients and mocks. In the disposable trial a missing WebKitGTK package stopped setup. | Agree on the package scope, then record scored, caught and surviving mutations. Verify at least 85% in 60 minutes on the scheduled runner with GTK, WebKitGTK and libxdo installed. An application score and duration are still unmeasured. |
| Dependency and source policies | Six workspace OSV findings, license and dependency bans, duplicate versions and remaining source findings are documented here. The managed Clippy policy would also require reasons in two existing mock-test attributes. | Review findings against the final dependency graph and policy. Obtain approval for any additional test edits. Run the pinned serial gates from a clean checkout before changing protection. |
| Hosted checks | The current CI runs on pull requests, pushes to main, manual dispatch and published releases. A push to the refactor branch triggers the separate secret scan. | Compare actual hosted results on the cutover candidate and confirm required status names and event coverage before changing branch settings. |

The Phase 9 spelling run on `9c389df` reported 196 matches. Registering Apple's UDID and the Charis font name removed exactly 157. A seeded typo still failed. Three package-scoped Cargo Shear declarations cover attachment encoding, the TLS test peer and serialized Dioxus events. The checker accepted those declarations and rejected an unrelated unused dependency. The existing workflow also passed actionlint and YAML lint after correcting three comment-spacing warnings. [Current CI](../../.github/workflows/ci.yml) · [Secret scan](../../.github/workflows/secret-scan.yml) · [Dependency review](#phase-9-dependency-review)

## Phase 9 dependency review

On December 28 the pinned OSV scanner reported 27 findings in the workspace lockfile and six in the independent layout checker lockfile. The checker took three compatible updates and passed its seven original tests. Its repository scan matched the earlier result. The app took eighteen compatible version updates, including replacements for six withdrawn versions. Cargo still resolves 602 package entries in the workspace and 28 in the checker. [Checker update](https://github.com/PhillipChaffee/goose-phone-app/commit/a0df988) · [Workspace update](https://github.com/PhillipChaffee/goose-phone-app/commit/ed03ace)

The final OSV scan reported zero findings for the checker and six for the workspace. The following groups refer to the selected package and version. Cargo tree selection establishes a dependency path. It does not establish whether a particular app operation exercises an advisory.

| Remaining package | Where it enters the dependency graph | Follow-up |
| --- | --- | --- |
| `tao` 0.34.8 | The Dioxus 0.7.10 mobile renderer selects it on both phones. | The scanner lists 0.37.2 as fixed. Review compatibility with the renderer before changing this line. |
| `fxhash` 0.2.1 and `rand` 0.7.3 | Wry’s Android HTML parser pulls in selectors. Selectors uses `fxhash` and its build-time code generator pulls in this version of `rand`. | Track the parser and generator dependency chains. The scanner lists 0.8.6 for `rand` and no fixed version for `fxhash`. |
| `paste` 1.0.15 | Image format dependencies use the procedural macro while compiling the phone renderer. | Track the upstream macro consumers. The scanner lists no fixed version. |
| `glib` 0.18.5 and `proc-macro-error` 1.0.4 | Both appear in the workspace lockfile. Neither was selected in the inspected phone or Linux host/test graphs. | Retain the all-target findings. OSV lists 0.20.0 for `glib` and no fixed version for `proc-macro-error`. |

The pinned Cargo deny run cleared its advisory and withdrawn-version errors. Its license and bans checks still fail. Eight package versions fall outside its license allowlist. Android selects cssparser, dtoa-short and selectors, and builds cssparser-macros. iOS selects option-ext. Both platforms select two versions of webpki-roots. The eighth package, libfuzzer-sys, is enabled only for fuzzing. The reported licenses include MPL-2.0, CDLA-Permissive-2.0 and an expression requiring NCSA. The two OpenSSL bans appear in the unrestricted graph. The inspected iOS, Android and Linux host/test graphs use other paths. The policy flags 41 names with multiple versions across all targets. The pre-update target review found 14 repeated on iOS and 20 on Android. License and dependency-policy decisions remain open. [Pinned rules](https://github.com/PhillipChaffee/full-lint/blob/8b2d924b2381f85a6477b34df284528cc8d1b5c3/rust/deny.toml)

To reproduce the selection, run `cargo tree --locked -p goose-mobile --edges normal,build --target aarch64-apple-ios`, then repeat for `aarch64-linux-android`. Use `cargo tree --locked --workspace --edges normal,build,dev --target x86_64-unknown-linux-gnu` for the host. Scan the two lockfiles together with `osv-scanner scan source --lockfile Cargo.lock --lockfile tools/test-layout/Cargo.lock`. Advisory feeds and registry withdrawal status can change after the recorded date.

## Release dependency comparison

Compared both lockfiles at `a154aaa` and `c004dd9` with OSV Scanner 2.5.1 against the same offline crates.io snapshot (SHA-256 `fb9ba9a4b6f50bf8ef8e9867597e6163f6716f15bf31558d0d7299dfc6f1a2c3`). The scanner exited 1 for both workspace scans. The layout checker had zero findings. Six distinct advisory groups remain. Counting each package version separately gives six matches before and seven after.

The extra row is a second match for [RUSTSEC-2026-0717](https://rustsec.org/advisories/RUSTSEC-2026-0717.html) on the local `tao 0.34.9+goose` package. The [adapter](../../platform/tao/src/lib.rs) contains no X11 display handling. The iOS dependency graph selects the upstream 0.37.3 implementation. Android keeps 0.34.8, whose advisory concerns opening an X11 display. Neither phone uses X11. The set of advisory IDs stayed the same. The run used the original scanner rules.

## Release coverage

On the isolated layout candidate `6120710`, `cargo llvm-cov --locked --offline --workspace --fail-under-lines 95 --lcov --output-path lcov.info` exited 0. Rust 1.98.0 and cargo-llvm-cov 0.9.0 ran on Linux with one test thread, warnings denied and development debug information disabled. The report covered 19,993 of 20,761 lines (**96.30%**), 95.58% of regions and 96.57% of functions. The LCOV SHA-256 was `edbe65310f5121f20000af4166f8e6dd99754af1682580fa1e53d1202ee2ea8e`. All 1,532 instrumented tests passed. The regular workspace run also compiled the example in [the Goose client](../../crates/goose-acp-client/src/lib.rs#L9), accounting for its 1,533rd result. No coverage data was uploaded. Hosted CI and the Coveralls upload remain separate.
