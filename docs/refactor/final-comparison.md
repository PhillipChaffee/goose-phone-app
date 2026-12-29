# Pre-release comparison

The mobile app and its tests are pinned to `a154aaa1298e35273eaf8ad0be0601a2ae3490f0`. The comparison starts with the original project at `06415837a9694b4267baf38b2a5d5a2e557c3716` and the frozen mobile build at `89b9fff4ed351269f0476c2d61e453bb1cedbfe3`. A documentation-only closeout can cite observations on this same app revision. Changing the app, tests, mocks or measurement conditions requires identifying the new candidate.

## Evidence and conditions

| Run | Platform and fixture | Result and evidence |
| --- | --- | --- |
| Frozen host | Linux, Rust 1.98.0, synthetic fixtures | 1,522 executed identities in the reduced app. The protected inventory covers 397 of these. [Mobile removal reconciliation](desktop-removal.md#mobile-only-change) · [Immutable manifest](protected.json) |
| Frozen phone | Debug app on iPhone 17 and iPhone SE (3rd generation) Simulators, iOS 26.5, Xcode 27.2, local Goose and Code mocks, fixture v1 | All 37 functional trials, 15 ordinary measurements and two delay controls passed. The sanitized [request 24](mac-verification-results.md#phase-3-89b9fff-24) identifies the executable and fixture. The original bundles and recordings are on the Mac worker. The [frozen manifest](protected.json) pins report and summary hashes. |
| Candidate host | Linux, Rust 1.98.0, frozen data and loopback mocks | The protected verifier passed all 397 Rust cases across 18 targets and matched all 27 protected paths. It inventoried nine functional and six performance XCTest methods. Linux compilation and command-line inventories cannot demonstrate installed iOS behavior. Full workspace execution is reconciled below. [Protected scope](protected.json) |
| Candidate phone | Phase-boundary smoke | Both independent chat methods passed on their first run with the same installed executable on iPhone 17, iOS 26.5. The locked iPhoneOS SDK 27.2 compile check passed. [Signed Mac report](mac-verification-results.md#phase-9-a154aaa-31) |
| Release phone | Full functional and performance comparison | Due at release. Use the reduced 19-trial functional schedule and preserve the original 37-trial baseline. No final Simulator workload export or timing classification exists for this milestone. [Approved schedule](test-scope-review.md) · [Collection procedure](performance.md#fixture-definitions) |
| Private services, physical device and Android UI | Independent scopes | Private live routes were outside this run. The owner waived physical iPhone measurement. Android ARM64 compilation and interactive Android behavior have separate outcomes. The unchanged Android source passed the locked ARM64 target check. No Android emulator interactions were run. |

The baseline validator passed all 26 checks and the Simulator validator passed all nine on the candidate. Independent disposable controls rejected an incomplete capture directory, a stale measured source SHA and two functional runs substituted for measurements. Each stopped before timing comparison. [Baseline checks](../../scripts/tests/test_check_baseline.py) · [Simulator checks](../../scripts/tests/test_simulator_baseline.py)

## Cargo test inventory

Tests are identified by package, target kind, target and full name. The original sorted inventory contains 1,394 identities. Applying the [ordered change ledger](test-moves.tsv) resolved all 769 old-to-new mappings without a missing source or a duplicate destination. The ledger also records one retirement and 332 additions. The [desktop retirement ledger](mobile-retirements.tsv) removes 223 cases and the [mobile addition ledger](mobile-additions.tsv) adds ten. Another ten tests already present at the mobile freeze were outside these ledgers. Their sources are listed below. Together, these steps reconstruct the 1,522 entries in the verified [mobile-only inventory](desktop-removal.md#mobile-only-change). Its sorted TSV SHA-256 is `0413367674e427b2497052369aed7fa7546a418649e83c7353d1edf30dc31adf`.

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

Each row identifies one of the 32 functional, three private-live or six performance cases. All host evidence refers to synthetic tests. Each linked test source uses the same pinned cases at baseline and candidate. The frozen phone observations come from request 24. The candidate milestone has two installed methods, with their scope identified below. Full device, accessibility and timing observations follow their separate verification schedule.

### Shared app behavior

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| CORE-01 · Connection and certificate trust | Host passed | Host passed | Matched and mismatched loopback certificate pins exercise authentication on the expected service. Private endpoint trust is unverified. [matching_pin_allows_authentication_on_both_paths](../../crates/goose-acp-client/tests/trust.rs#L187) · [settings_rejects_an_untrusted_certificate_and_recovers_with_the_matching_fingerprint](../../tests/behavior/goose.rs#L209) |
| CORE-02 · Session selection and deletion | Host passed | Host passed | Opening and confirming deletion select the named chat ID. Independent paging and out-of-order replies exercise selection. [confirmed_delete_targets_only_the_selected_chat](../../tests/behavior/goose.rs#L24) · [paging_appends_in_order_and_resumes_the_selected_session](../../tests/behavior/goose.rs#L76) |
| CORE-03 · Send, stop and recover | Host and Simulator passed | Host passed | Stop reaches the active turn once and a partial history reload issues no duplicate prompt. The full installed reopen journey awaits release. [stop_targets_one_turn_once](../../tests/behavior/goose/replay.rs#L141) · [partial_replay_reloads_without_resending](../../tests/behavior/goose/replay.rs#L75) |
| CORE-04 · Live and replayed transcript | Host and Simulator passed | Host passed | Warm reopening preserves the transcript and avoids another load. Final on-screen replay times await release. [warm_reopen_and_replay_are_distinct](../../tests/behavior/goose/replay.rs#L694) · [testReplayAndWarmOpen](../../tests/ios/Performance/CoreMeasurements.swift#L218) |
| CORE-05 · Permission delivery and recovery | Host and Simulator passed | Host passed | The choice and its request ID reach the parked chat once. Deferred decisions survive interruption. Installed background/resume awaits release. [modal_choices_target_the_parked_request_once](../../tests/behavior/code/permissions.rs#L65) · [unsent_answer_survives_as_an_interruption](../../tests/behavior/cross_feature/permissions.rs#L127) |
| CORE-06 · Files and photos reach their intended chat | Host and Simulator passed | Host passed | Photo/file ownership and limits hold for each backend. Installed ordinary photo import (once) and six-file tray checks await release. [attachments_keep_owner_and_limits](../../tests/behavior/goose.rs#L709) · [attachments_keep_owner_and_limits](../../tests/behavior/code.rs#L45) |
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
| CODE-02 · Wake, saved history and reconnect | Host and Simulator passed | Host passed | A stale history response cannot alter a reopened chat. A failed cache write retains its previous history. Installed cache timing awaits release. [old_history_and_catch_up_cannot_change_reopened_chat](../../tests/behavior/code/streams.rs#L65) · [failed_cache_write_keeps_saved_history_until_a_successful_replacement](../../tests/behavior/code/streams.rs#L96) |
| CODE-03 · Stream and answer the correct Code session | Host passed | Host passed | Permission bodies and streamed replies stay with their Code session. Old stream cleanup cannot end a newer stream. [manager_queries_and_permission_bodies_reach_the_loopback_log](../../tests/behavior/code.rs#L23) · [modal_choices_target_the_parked_request_once](../../tests/behavior/code/permissions.rs#L65) |
| CODE-04 · Diff review and review marks | Host passed | Host passed | Refresh and reopen preserve review marks on the matching patch. A result for a different file is rejected. [diff_review_follows_the_patch_across_refresh_and_reopen](../../tests/behavior/code/diff.rs#L60) · [large_diff_rejects_the_wrong_file](../../tests/behavior/code/diff.rs#L160) |
| CODE-05 · Pull requests and merges | Host passed | Host passed | An eligible pull request carries the selected SHA. Cancel issues no merge. a mock refusal remains visible after a failed reread. [merge_is_offered_only_for_eligible_pulls_and_cancel_never_posts](../../tests/behavior/code/merge.rs#L30) · [positive_merge_with_sha_updates_only_the_selected_pull](../../tests/behavior/code/merge.rs#L132) |

### Phone interactions

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| IOS-01 · Drawer, Back and row gestures | Simulator passed | Release check due | The frozen drawer/refresh and Goose pilot exercised navigation and swiping. The two milestone methods do not repeat the swipe. [testDrawerAndRefresh](../../tests/ios/Cases/MobileTests.swift#L32) · [testConnectSendReplayAndSwipe](../../tests/ios/Cases/GooseTests.swift#L5) |
| IOS-02 · Keyboard and focus | Simulator passed | Release matrix due | The two-line draft survived dismissal and refocus. Send was reachable above the visible keyboard. [Request 31](mac-verification-results.md#phase-9-a154aaa-31) The matched two-device, eight-configuration keyboard/follow matrix awaits release. [testKeyboardAndFollow](../../tests/ios/Cases/MobileTests.swift#L8) |
| IOS-03 · Scroll and follow while streaming | Simulator passed | Release check due | The frozen keyboard/follow and stop scenarios exercised autoscroll. The complete installed scroll/follow workload and frame behavior remain open. [testKeyboardAndFollow](../../tests/ios/Cases/MobileTests.swift#L8) · [testStreamAndStop](../../tests/ios/Performance/CoreMeasurements.swift#L91) |
| IOS-04 · Refresh and error recovery | Host and Simulator passed | Host passed, full gesture due at release | Delayed refresh replies preserve the latest result and spinner. The full installed pull gesture and threshold are due at release. [testDrawerAndRefresh](../../tests/ios/Cases/MobileTests.swift#L32) · [competing_refreshes_keep_the_latest_result_and_spinner](../../tests/behavior/cross_feature/refresh.rs#L199) |
| IOS-05 · Native selection and cancellation | Simulator passed | Release check due | Frozen installed checks cover cancellation, a Code file and one imported image. Candidate native picker and six-file tray checks await release. [testPickerCancellation](../../tests/ios/Cases/MobileTests.swift#L53) · [testCodeWithFileWithoutGoose](../../tests/ios/Cases/MobileTests.swift#L106) |
| IOS-06 · Background/resume during work | Simulator passed | Release check due | Frozen approval/resume behavior used Simulator lifecycle events. Candidate suspension and approval recovery await release. [testResumeDuringApproval](../../tests/ios/Cases/MobileTests.swift#L70) · [testRecovery](../../tests/ios/Performance/WorkloadTests.swift#L117) |
| IOS-07 · Network interruption | Simulator passed | Release check due | The frozen recovery workload uses controlled connection loss. Candidate installed recovery and real device network handoff are unmeasured. [testRecovery](../../tests/ios/Performance/WorkloadTests.swift#L117) |
| IOS-08 · Display and accessibility | Simulator passed | Release and accessibility checks due | The baseline recorded geometry across text sizes. Final full gallery and native accessibility review remain open. Retained compact-label clipping is recorded in request 24. [testKeyboardAndFollow](../../tests/ios/Cases/MobileTests.swift#L8) · [testCodeWithUnreachableGoose](../../tests/ios/Cases/MobileTests.swift#L115) |

### Across screens and backends

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| CROSS-01 · Switch chat while responses are pending | Host passed | Host passed | Delayed first prompts and refusals update only the originating chat after a switch. [delayed_first_prompt_keeps_its_target](../../tests/behavior/code/turns.rs#L145) · [a_background_refusal_recovers_only_in_its_original_chat](../../tests/behavior/goose/replay.rs#L282) |
| CROSS-02 · Switch backend/server with work in flight | Host passed | Host passed | A delayed connect or save cannot replace or modify the newer account. [scheduling_save_reaches_only_b](../../tests/behavior/cross_feature/refresh.rs#L121) · [older_connection_finishing_last_cannot_replace_newer_account](../../tests/behavior/cross_feature/connections.rs#L70) |
| CROSS-03 · Answer a background permission | Host passed | Host passed | A background Deny carries the original request session and is sent once. [a_background_list_answer_uses_the_request_session](../../tests/behavior/code/permissions.rs#L168) · [permission_delivery_retains_unresolved_owner](../../tests/behavior/cross_feature/permissions.rs#L79) |
| CROSS-04 · New chat versus parked draft | Host passed | Host passed | Creating a blank chat clears the correct draft. Parked and seeded drafts retain their intended contents. [blank_chat_clears_only_after_creation](../../tests/behavior/goose.rs#L744) · [recipe_starts_an_editable_draft_and_never_submits_it](../../tests/behavior/cross_feature.rs#L123) |
| CROSS-05 · Disconnect around an unfinished tool | Host passed | Host passed | Recovery retains the prompt and interruption state for an abandoned tool round. A live server restart remains untried. [a_round_abandoned_on_an_ask_keeps_only_the_prompt_and_the_title](../../crates/mock-goose-server/tests/permission_loss.rs#L114) · [partial_replay_reloads_without_resending](../../tests/behavior/goose/replay.rs#L75) |
| CROSS-06 · Delayed lists and selections | Host passed | Host passed | Reversed list responses retain the latest selection and spinner state. [competing_refreshes_keep_the_latest_result_and_spinner](../../tests/behavior/cross_feature/refresh.rs#L199) · [late_branches_cannot_replace_the_selected_repository](../../tests/behavior/code/repositories.rs#L74) |
| CROSS-07 · Independent Goose and Code | Host and Simulator passed | Host and Simulator passed | Host requests use distinct credentials and origins. Goose and Code each completed one prompt with only their own loopback mock running. [Request 31](mac-verification-results.md#phase-9-a154aaa-31) [standalone_backends_keep_credentials_separate](../../tests/behavior/cross_feature/standalone.rs#L12) · [testCodeWithoutGoose](../../tests/ios/Cases/MobileTests.swift#L97) |

### Private service

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| LIVE-01 · Private Goose connect and read | Unrun | Unrun on both revisions | Private Goose authentication, listing and read-only open require an authorized private route. [Private service scope](device.md) |
| LIVE-02 · Private prompt and reopen | Unrun | Unrun on both revisions | No private model prompt was sent. Warm and cold reopen compatibility with its returned history remain unverified. [Private service scope](device.md) |
| LIVE-03 · Private reconnect | Unrun | Unrun on both revisions | Private reconnect and interface changes were outside the test scope. No claim about duplicate live prompts. [Private service scope](device.md) |

### Performance

| Case | Baseline coverage | Candidate result | Evidence and limit |
| --- | --- | --- | --- |
| PERF-01 · Launch and connect | Simulator passed | Release measurement due | Frozen times in ms were 3,016 to Settings, 1,434 to connect and 1,157 to resume. No comparable candidate launch measurement. [testLaunchAndConnect](../../tests/ios/Performance/CoreMeasurements.swift#L5) |
| PERF-02 · Goose replay and warm open | Host and Simulator passed | Release measurement due | Frozen display-readiness times in ms for 50/200/600 items were 421/544/935. The advisory host replay measures decoded history. It cannot supply a phone display interval. [testReplayAndWarmOpen](../../tests/ios/Performance/CoreMeasurements.swift#L218) · [workload_matches_manifest_after_reset](../../crates/mock-goose-server/tests/workload.rs#L127) |
| PERF-03 · Streaming, input and stopping | Simulator passed | Release measurement due | The frozen seeded run recorded 634 ms to echo, 691 ms to first answer and 1,444 ms to completion. No matched candidate streaming or Stop interval. [testStreamAndStop](../../tests/ios/Performance/CoreMeasurements.swift#L91) |
| PERF-04 · Picker and tray | Simulator passed | Release measurement due | The frozen picker and tray check retained six ordered inputs and the single-photo result. No matched candidate picker timing or sustained-memory reading. [testAttachments](../../tests/ios/Performance/WorkloadTests.swift#L77) |
| PERF-05 · Recovery, idle cost and network activity | Simulator passed | Release measurement due | Frozen resume/close/silent-loss ready times were 126/2,124/145 ms. Direct energy, idle cost and interface handoff remain unmeasured. [testRecovery](../../tests/ios/Performance/WorkloadTests.swift#L117) |
| PERF-06 · Code cache, wake, diff and streamed prompt | Simulator passed | Release measurement due | Frozen Code cold content/ready tied at 382 ms, cached open was 394 ms and diff was 2,986 ms. No comparable candidate Code timing set. [testCode](../../tests/ios/Performance/WorkloadTests.swift#L5) |
