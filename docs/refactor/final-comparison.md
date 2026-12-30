# Mobile release comparison

The starting project was `06415837a9694b4267baf38b2a5d5a2e557c3716`. The frozen mobile reference is `89b9fff4ed351269f0476c2d61e453bb1cedbfe3`. The Phase 10 milestone used `a154aaa1298e35273eaf8ad0be0601a2ae3490f0`. The [first release run](mac-verification-results.md#phase-10-c004dd9-35) tested `c004dd9` after the iOS startup repair. The [signed comparison](mac-verification-results.md#phase-10-576ae0c-37) below uses [`576ae0c996e2527badbacaae19771e01b919287a`](https://github.com/PhillipChaffee/goose-phone-app/commit/576ae0c996e2527badbacaae19771e01b919287a) with the [corrected lists](visual-reference.md#list-controls-at-large-text). The subsequent browser test and Android startup changes left the iOS behavior and installed checks unchanged.

## Evidence and conditions

| Run | Platform and fixture | Result and evidence |
| --- | --- | --- |
| Frozen host | Linux, Rust 1.98.0, synthetic fixtures | 1,522 executed identities in the reduced app. The protected inventory covers 397 of these. [Mobile removal reconciliation](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/desktop-removal.md#mobile-only-change) · [Immutable manifest](protected.json) |
| Frozen phone | Debug app on iPhone 17 and iPhone SE (3rd generation) Simulators, iOS 26.5, Xcode 27.2, local Goose and Code mocks, fixture v1 | All 37 functional trials, 15 ordinary measurements and two delay controls passed. The sanitized [request 24](mac-verification-results.md#phase-3-89b9fff-24) identifies the executable and fixture. The original bundles and recordings are on the Mac worker. The [frozen manifest](protected.json) pins report and summary hashes. |
| Candidate host | Linux, Rust 1.98.0, frozen data and loopback mocks | The protected verifier passed all 397 Rust cases across 18 targets and matched all 27 protected paths. It inventoried nine functional and six performance XCTest methods. Linux compilation and command-line inventories cannot demonstrate installed iOS behavior. Full workspace execution is reconciled below. [Protected scope](protected.json) |
| Candidate phone | Phase-boundary smoke | Both independent chat methods passed on their first run with the same installed executable on iPhone 17, iOS 26.5. The locked iPhoneOS SDK 27.2 compile check passed. [Signed Mac report](mac-verification-results.md#phase-9-a154aaa-31) |
| Release phone | iPhone 17 and SE (3rd generation), iOS 26.5, local fixtures | All 19 functional trials, 15 ordinary measurements and two delay controls passed. Request 36 supplied five passes. Request 37 completed the 31 unfinished checks with the same inputs. The first keyboard attempt had no verdict. Only that case received a second attempt, with the owner’s approval. [Signed report and exact intervals](mac-verification-results.md#phase-10-576ae0c-37) · [Verified summary](performance.md#release-simulator-comparison) |
| Private services, physical device and Android UI | Independent scopes | The owner waived physical iPhone measurement. No private service was used. The [Android correction](mobile-targets.md#android-storage-correction) passed the locked ARM64 check, Clippy and packaging. On the x86_64 emulator, Goose created its private directory, then WebView crashed before Settings. The [independent comparison](mobile-targets.md#android-webview-diagnosis) reproduced the renderer failure without Goose. Android chat and saved settings after restart remain unverified. |

The baseline validator passed all 26 checks and the Simulator validator passed all nine on the candidate. Independent disposable controls rejected an incomplete capture directory, a stale measured source SHA and two functional runs substituted for measurements. Each stopped before timing comparison. [Baseline checks](../../scripts/tests/test_check_baseline.py) · [Simulator checks](../../scripts/tests/test_simulator_baseline.py)

The [Android-only revision](https://github.com/PhillipChaffee/goose-phone-app/commit/eb088eedca2a5d74294327b45f594fe3e78c6ed7) also passed all 1,533 Rust tests, the matched inventory, all 397 protected cases and 377 Python tests. The iOS statements, both mocks and installed test sources are unchanged from the [corrected layout](visual-reference.md#list-controls-at-large-text). Installed observations below refer to their respective builds.

## Cargo test inventory

Tests are identified by package, target kind, target and full name. The [original sorted inventory](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/original-tests.tsv) contains 1,394 identities. Applying the [ordered change ledger](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/test-moves.tsv) resolved all 769 old-to-new mappings without a missing source or a duplicate destination. The ledger also records one retirement and 332 additions. The [desktop retirement ledger](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/mobile-retirements.tsv) removes 223 cases and the [mobile addition ledger](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/mobile-additions.tsv) adds ten. Another ten tests already present at the mobile freeze were outside these ledgers. Their sources are listed below. Together, these steps reconstruct the 1,522 entries in the verified [mobile-only inventory](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/desktop-removal.md#mobile-only-change). Its sorted TSV SHA-256 is `0413367674e427b2497052369aed7fa7546a418649e83c7353d1edf30dc31adf`.

| Source change | Identities added before the mobile freeze |
| --- | --- |
| `870b018` | `image_failure_stage_is_bounded_and_kept_out_of_the_toast` |
| `d39700a`, `10fdbef` | `double_submitting_a_new_code_chat_sends_one_initial_prompt`, `large_diff_rejects_the_wrong_file` |
| `12536a6` | `a_new_chat_retires_the_previous_model_timeout_before_its_first_send`, `a_refused_first_prompt_survives_a_failed_load_of_its_unlisted_chat`, `confirming_a_new_chats_first_prompt_keeps_the_parked_follow_up` |
| `0b203fb`, `9824ff4` | `finishing_the_previous_turn_preserves_the_current_stop_target`, `stop_between_paragraphs_survives_until_the_next_pause`, `stop_interrupts_the_pending_measured_batch` |
| `762dde6` | `only_the_second_review_history_read_waits_and_adds_a_message` |

The last 1,532 named workspace passes before the candidate differed from the mobile freeze by ten additions and two one-for-one identity changes. The owner-approved `every_rendered_icon_resolves` replaced `every_arm_in_the_table_resolves_to_a_path`. The OpenCode test `frame_tests::retains_only_unfinished_frame` moved under `events`.

| Scope | Added since the 1,522-test mobile baseline |
| --- | --- |
| State and chat clients | `draft_only_redraws_the_composer`, `structured_output_precedes_raw_fallback`, `late_snapshot_does_not_double_count_deltas`, `diff_counts_require_both_halves` |
| Rendering | `alignment_preserves_delete_first`, `adjacent_completed_tools_only`, `never_is_explicit_policy`, `approving_a_row_does_not_open_it`, `composer_preserves_input_and_focus` |
| Mock validation | `required_string_names_the_missing_field` |
| Phase 9 | `app::tests::new_names_preserve_rendered_states` checks the installed form, picker and notice labels against the mounted screen. The existing `external::tests::only_web_addresses_are_handed_out` moved under `external_links`. |

On the candidate, all 1,533 workspace tests passed with zero failures or ignored tests. Matching the full executed tuples to the expected changes found no unexplained additions or losses. Independent listings from the compiled test binaries, plus Cargo's one passing compile-only doctest, reproduced the same sorted TSV. Its SHA-256 is `15f29e3504da85b806832167ac38718f5d98ffb723caddece77a9d96a6f5958a`.

| Package | Mobile baseline | Candidate |
| --- | ---: | ---: |
| goose-mobile | 1,083 | 1,092 |
| goose-acp-client | 179 | 179 |
| opencode-client | 112 | 113 |
| mock-goose-server | 120 | 121 |
| mock-opencode-server | 28 | 28 |

The cloud workspace retained the full run in `phase9-final/rust.log`, the independent compiled listing in `phase10-candidate-listed.log`, and the final sorted names in `phase10-candidate-inventory.tsv`, all under `/workspace/mobile-checks`. The protected verifier's sanitized result is in `phase9-final/frozen.log`. These generated files are local evidence. The pin, checksums and commands here allow another checkout to repeat the comparison.

To reproduce the inventory on a clean candidate, run `python3 -B scripts/test-inventory.py`, retain its sorted TSV and compare the package, kind, target and name columns. For an independent execution check, retain the complete output of `cargo test --locked --workspace -- --test-threads=1` and compare the passing names within each target. Cargo appends ` - should panic` and ` - compile` to certain execution lines. Remove those display suffixes before matching a name to the compiled list.

## Case-by-case outcomes

The 32 functional, three private-service and six performance cases below retain their original IDs and source links. Host checks used synthetic inputs. Installed results refer to requests 24 and 36–37 except where a different request is identified. All intervals below are in milliseconds unless otherwise specified.

The [reference](mac-verification-results.md#phase-3-89b9fff-24) and [release run](mac-verification-results.md#phase-10-576ae0c-37) used the same iOS 26.5 models, fixtures, mock binaries, toolchain and debug settings. The two original disposable Simulators were gone. Their replacements had different instance identities. The comparator marked all 78 ordinary pairs and all 12 control pairs incomparable. Each interval has one observation per build and thermal state was unrecorded. These results show what worked and how long it took in each run. They establish no speed change.

### Shared app behavior

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| CORE-01 · Connection and certificate trust | Host passed | Host passed | Matched and mismatched loopback certificate pins exercise authentication on the expected service. Private endpoint trust is unverified. [matching_pin_allows_authentication_on_both_paths](../../crates/goose-acp-client/tests/trust.rs#L187) · [settings_rejects_an_untrusted_certificate_and_recovers_with_the_matching_fingerprint](../../tests/behavior/goose.rs#L209) |
| CORE-02 · Session selection and deletion | Host passed | Host and Simulator passed | The installed pilot opened two named chats, kept the row after Cancel and removed only the selected row after confirmation. Host checks cover out-of-order paging. [confirmed_delete_targets_only_the_selected_chat](../../tests/behavior/goose.rs#L24) · [paging_appends_in_order_and_resumes_the_selected_session](../../tests/behavior/goose.rs#L76) |
| CORE-03 · Send, stop and recover | Host and Simulator passed | Host and Simulator passed | Host checks target the active turn once. Each of eight installed runs observed two prompts, one matching cancellation and 25–27 lines before stopping. Reopening retained history issued no extra load. [stop_targets_one_turn_once](../../tests/behavior/goose/replay.rs#L141) · [partial_replay_reloads_without_resending](../../tests/behavior/goose/replay.rs#L75) |
| CORE-04 · Live and replayed transcript | Host and Simulator passed | Host and Simulator passed | The replay recordings show the question, completed tool and answer in the same frame. Retained reopen showed the transcript with Send ready. [warm_reopen_and_replay_are_distinct](../../tests/behavior/goose/replay.rs#L694) · [testReplayAndWarmOpen](../../tests/ios/Performance/CoreMeasurements.swift#L218) |
| CORE-05 · Permission delivery and recovery | Host and Simulator passed | Host and Simulator passed | The host delivered the original choice and request ID once. Installed resume and restart produced two loads, one prompt, one permission request and zero unintended replies. [modal_choices_target_the_parked_request_once](../../tests/behavior/code/permissions.rs#L65) · [unsent_answer_survives_as_an_interruption](../../tests/behavior/cross_feature/permissions.rs#L127) |
| CORE-06 · Files and photos reach their intended chat | Host and Simulator passed | Host and Simulator passed | The installed app imported one image and six ordered files. The Code observer matched the attachment name, exact bytes and multiline caption. Repeated image import remains a separate issue. [attachments_keep_owner_and_limits](../../tests/behavior/goose.rs#L709) · [attachments_keep_owner_and_limits](../../tests/behavior/code.rs#L45) |
| CORE-07 · Session provider, model, mode and effort | Host passed | Host passed | Settings recover the selected model after timeout. An in-flight Code prompt retains the options chosen at dispatch. [config_timeout_recovers_a_providers_selected_model_before_the_next_turn](../../tests/behavior/cross_feature/configuration.rs#L177) · [existing_session_keeps_the_choices_at_dispatch](../../tests/behavior/code/turns.rs#L182) |
| CORE-08 · Restore persisted data without crossing accounts | Host passed | Host passed | Unknown cached history stays unassigned and byte-preserved. Account-scoped interruptions survive a remount. Device eviction is unmeasured. [unknown_code_cache_stays_unassigned_and_intact](../../tests/behavior/cross_feature/storage.rs#L74) · [goose_reconnect_after_relaunch_recovers_and_dismisses_interrupted_permission](../../tests/behavior/cross_feature/storage.rs#L94) |

### Goose features

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| GOOSE-01 · Recipes | Host passed | Host passed | Recipe runs and schedule operations target the chosen recipe over a synthetic socket. No paid tool execution. [recipe_and_schedule_actions_are_scoped](../../tests/behavior/goose/actions.rs#L6) · [recipes_round_trip_over_a_real_socket](../../crates/mock-goose-server/tests/recipes_over_the_wire.rs#L33) |
| GOOSE-02 · Skills | Host passed | Host passed | An inspected skill opens one editable draft at the expected working directory. The mock records zero prompts and scheduler runs. [inspected_skill_opens_a_draft_without_running_a_job](../../tests/behavior/goose/actions.rs#L24) |
| GOOSE-03 · Scheduler | Host passed | Host passed | Editing, running, stopping and history retain the chosen schedule. A delayed save reaches the selected connection. [recipe_and_schedule_actions_are_scoped](../../tests/behavior/goose/actions.rs#L6) · [scheduling_save_reaches_only_b](../../tests/behavior/cross_feature/refresh.rs#L121) |
| GOOSE-04 · Extensions | Host passed | Host passed | Extension actions target the synthetic service. A credential retry changes the edited field only. [the_whole_extensions_flow_works_over_the_wire](../../crates/mock-goose-server/tests/extensions_over_the_wire.rs#L25) · [extension_retry_only_replaces_an_edited_credential_after_startup_failure](../../tests/behavior/goose.rs#L491) |

### Code features

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| CODE-01 · Create or delete the selected workspace | Host passed | Host passed | Duplicate taps claim one creation. A refused deletion preserves both chats. Destructive action coverage uses mocks. [create_claims_submission_once](../../tests/behavior/code/create.rs#L39) · [refused_list_or_menu_deletion_keeps_both_chats](../../tests/behavior/code/deletion.rs#L62) |
| CODE-02 · Wake, saved history and reconnect | Host and Simulator passed | Host and Simulator passed | The host kept prior history on failed cache write. Code opened cold and cached chats on the Simulator, fetched fresh content and sent the prompt. [old_history_and_catch_up_cannot_change_reopened_chat](../../tests/behavior/code/streams.rs#L65) · [failed_cache_write_keeps_saved_history_until_a_successful_replacement](../../tests/behavior/code/streams.rs#L96) |
| CODE-03 · Stream and answer the correct Code session | Host passed | Host passed | Permission bodies and streamed replies stay with their Code session. Old stream cleanup cannot end a newer stream. [manager_queries_and_permission_bodies_reach_the_loopback_log](../../tests/behavior/code.rs#L23) · [modal_choices_target_the_parked_request_once](../../tests/behavior/code/permissions.rs#L65) |
| CODE-04 · Diff review and review marks | Host passed | Host passed | Refresh and reopen preserve review marks on the matching patch. A result for a different file is rejected. [diff_review_follows_the_patch_across_refresh_and_reopen](../../tests/behavior/code/diff.rs#L60) · [large_diff_rejects_the_wrong_file](../../tests/behavior/code/diff.rs#L160) |
| CODE-05 · Pull requests and merges | Host passed | Host passed | An eligible pull request carries the selected SHA. Cancel issues no merge. A mock refusal remains visible after a failed reread. [merge_is_offered_only_for_eligible_pulls_and_cancel_never_posts](../../tests/behavior/code/merge.rs#L30) · [positive_merge_with_sha_updates_only_the_selected_pull](../../tests/behavior/code/merge.rs#L132) |

### Phone interactions

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| IOS-01 · Drawer, Back and row gestures | Simulator passed | Simulator passed | The drawer exposed all seven destinations. The installed pilot swiped, canceled, confirmed deletion and reopened the surviving chat. At XXXL on SE, lower Code and Chats rows opened the selected transcripts, and Load more exposed the next page. [testDrawerAndRefresh](../../tests/ios/Cases/MobileTests.swift#L32) · [testConnectSendReplayAndSwipe](../../tests/ios/Cases/GooseTests.swift#L5) |
| IOS-02 · Keyboard and focus | Simulator passed | Simulator passed | All 53 observations cleared the keyboard and Done. Above Done, the field cleared at least 77 points on both models and the action cleared 32 points on iPhone 17 and 15 on SE. [Eight configurations](mac-verification-results.md#phase-10-576ae0c-37) · [testKeyboardAndFollow](../../tests/ios/Cases/MobileTests.swift#L8) |
| IOS-03 · Scroll and follow while streaming | Simulator passed | Simulator passed | Both text sizes and appearances passed on both models. The installed follow and Stop checks matched the observer. Physical frame timing is unmeasured. [testKeyboardAndFollow](../../tests/ios/Cases/MobileTests.swift#L8) · [testStreamAndStop](../../tests/ios/Performance/CoreMeasurements.swift#L91) |
| IOS-04 · Refresh and error recovery | Host and Simulator passed | Host and Simulator passed | The installed drawer and refresh recovered with one load. Host checks retained the latest response and spinner when refresh replies arrived out of order. [testDrawerAndRefresh](../../tests/ios/Cases/MobileTests.swift#L32) · [competing_refreshes_keep_the_latest_result_and_spinner](../../tests/behavior/cross_feature/refresh.rs#L199) |
| IOS-05 · Native selection and cancellation | Simulator passed | Simulator passed | Cancel and removal preserved the draft without sending. The photo and tray used seven separate picker inputs. Code sent the exact 24-byte file. [testPickerCancellation](../../tests/ios/Cases/MobileTests.swift#L53) · [testCodeWithFileWithoutGoose](../../tests/ios/Cases/MobileTests.swift#L106) |
| IOS-06 · Background/resume during work | Simulator passed | Simulator passed | Approval survived resume and restart without an extra reply. Debug and optimized builds also returned to Recipes in the original process on iOS 27.2. [Compatibility check](mac-verification-results.md#phase-10-576ae0c-37) [testResumeDuringApproval](../../tests/ios/Cases/MobileTests.swift#L70) · [testRecovery](../../tests/ios/Performance/WorkloadTests.swift#L117) |
| IOS-07 · Network interruption | Simulator passed | Simulator passed | All three recovery probes matched independent request counts. Physical network handoff remains unmeasured. [testRecovery](../../tests/ios/Performance/WorkloadTests.swift#L117) |
| IOS-08 · Display and accessibility | Simulator passed | Touch passed, labels clipped | Send and Stop remained visible in all keyboard configurations. At accessibility XXXL on SE, New session wrapped to two readable lines and both permission choices were visible. Long titles and the attachment filename still truncated. VoiceOver focus and speech remain unverified. [testKeyboardAndFollow](../../tests/ios/Cases/MobileTests.swift#L8) · [testCodeWithUnreachableGoose](../../tests/ios/Cases/MobileTests.swift#L115) |

### Across screens and backends

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| CROSS-01 · Switch chat while responses are pending | Host passed | Host passed | Delayed first prompts and refusals update only the originating chat after a switch. [delayed_first_prompt_keeps_its_target](../../tests/behavior/code/turns.rs#L145) · [a_background_refusal_recovers_only_in_its_original_chat](../../tests/behavior/goose/replay.rs#L282) |
| CROSS-02 · Switch backend/server with work in flight | Host passed | Host passed | A delayed connect or save cannot replace or modify the newer account. [scheduling_save_reaches_only_b](../../tests/behavior/cross_feature/refresh.rs#L121) · [older_connection_finishing_last_cannot_replace_newer_account](../../tests/behavior/cross_feature/connections.rs#L70) |
| CROSS-03 · Answer a background permission | Host passed | Host passed | A background Deny carries the original request session and is sent once. [a_background_list_answer_uses_the_request_session](../../tests/behavior/code/permissions.rs#L168) · [permission_delivery_retains_unresolved_owner](../../tests/behavior/cross_feature/permissions.rs#L79) |
| CROSS-04 · New chat versus parked draft | Host passed | Host passed | Creating a blank chat clears the correct draft. Parked and seeded drafts retain their intended contents. [blank_chat_clears_only_after_creation](../../tests/behavior/goose.rs#L744) · [recipe_starts_an_editable_draft_and_never_submits_it](../../tests/behavior/cross_feature.rs#L123) |
| CROSS-05 · Disconnect around an unfinished tool | Host passed | Host passed | Recovery retains the prompt and interruption state for an abandoned tool round. A live server restart remains untried. [a_round_abandoned_on_an_ask_keeps_only_the_prompt_and_the_title](../../crates/mock-goose-server/tests/permission_loss.rs#L114) · [partial_replay_reloads_without_resending](../../tests/behavior/goose/replay.rs#L75) |
| CROSS-06 · Delayed lists and selections | Host passed | Host passed | Reversed list responses retain the latest selection and spinner state. [competing_refreshes_keep_the_latest_result_and_spinner](../../tests/behavior/cross_feature/refresh.rs#L199) · [late_branches_cannot_replace_the_selected_repository](../../tests/behavior/code/repositories.rs#L74) |
| CROSS-07 · Independent Goose and Code | Host and Simulator passed | Host and Simulator passed | Goose sent with Code unreachable. Six Code cases covered text, file and unavailable Goose on two screen configurations. Host requests used distinct credentials and origins. [Release run](mac-verification-results.md#phase-10-576ae0c-37) · [standalone_backends_keep_credentials_separate](../../tests/behavior/cross_feature/standalone.rs#L12) · [testCodeWithoutGoose](../../tests/ios/Cases/MobileTests.swift#L97) |

### Private service

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| LIVE-01 · Private Goose connect and read | Unrun | Unrun on both revisions | Private Goose authentication, listing and read-only open require an authorized private route. [Private service scope](device.md) |
| LIVE-02 · Private prompt and reopen | Unrun | Unrun on both revisions | No private model prompt was sent. Warm and cold reopen compatibility with its returned history remain unverified. [Private service scope](device.md) |
| LIVE-03 · Private reconnect | Unrun | Unrun on both revisions | Private reconnect and interface changes were outside the test scope. No claim about duplicate live prompts. [Private service scope](device.md) |

### Performance

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| PERF-01 · Launch and connect | Simulator passed | Measured, incomparable | The candidate took 3,176 to Settings, 1,424 to connect and 1,165 to resume. The launch warm-up is excluded. [testLaunchAndConnect](../../tests/ios/Performance/CoreMeasurements.swift#L5) |
| PERF-02 · Goose replay and warm open | Host and Simulator passed | Measured, incomparable | For 50, 200 and 600 items, the candidate took 409, 580 and 1,011 to readiness. The Linux replay measures decoding separately. [testReplayAndWarmOpen](../../tests/ios/Performance/CoreMeasurements.swift#L218) · [workload_matches_manifest_after_reset](../../crates/mock-goose-server/tests/workload.rs#L127) |
| PERF-03 · Streaming, input and stopping | Simulator passed | Measured, incomparable | The candidate recorded 634 to echo, 694 to first answer, 1,487 to completion and 2,892 to Stop recovery in the seeded run. [testStreamAndStop](../../tests/ios/Performance/CoreMeasurements.swift#L91) |
| PERF-04 · Picker and tray | Simulator passed | Measured, incomparable | The single image produced a thumbnail in 56.23. The six tray inputs took 25.05–63.38 each. Sustained memory was unmeasured. [testAttachments](../../tests/ios/Performance/WorkloadTests.swift#L77) |
| PERF-05 · Recovery, idle cost and network activity | Simulator passed | Measured, incomparable | Ready times were 163 on resume, 2,063 after close and 141 after silent loss. Idle energy and real interface handoff are unmeasured. [testRecovery](../../tests/ios/Performance/WorkloadTests.swift#L117) |
| PERF-06 · Code cache, wake, diff and streamed prompt | Simulator passed | Measured, incomparable | Cold content and readiness tied at 374. Cached open took 377 and opening the diff took 2,872. [testCode](../../tests/ios/Performance/WorkloadTests.swift#L5) |
