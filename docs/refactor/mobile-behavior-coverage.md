# Mobile coverage for desktop behavior cases

At `6afb606`, 18 mounted cases use desktop entry points. All names below are relative to `behavior::` in the `goose-mobile` binary. These are retirements for [Task 6a](desktop-removal.md). There are no one-to-one renames. The last original versions are available at `f89a91d`.

## Shared behavior

| Original test | Mobile evidence |
| --- | --- |
| `code::desktop_home_sends_first_code_prompt_once` | [New session](../../tests/behavior/code/create.rs) checks double submission, exactly one create, the complete list of prompt routes and the chosen file, model and agent. Refusal and uncertain creation have separate retry tests. |
| `cross_feature::permissions::stop::desktop_stop_cannot_follow_a_sidebar_switch` | [Stop](../../tests/behavior/cross_feature/permissions/stop.rs) retains a stale handler across A → B, delivers A’s history late, checks zero stale traffic, then checks ordered permission replies, one cancel for B and B’s surviving draft. |
| `goose::drafts::confirming_the_desktop_first_prompt_keeps_a_parked_follow_up` | [Drafts](../../tests/behavior/goose/drafts.rs) sends from a new chat, types a follow-up with a file, switches away during delivery and recovers both when the server lists the chat. |
| `goose::desktop::an_unlisted_first_prompt_can_be_recovered_when_load_fails`, `goose::desktop::refused_first_prompt_recovers_only_on_its_own_session` | [Drafts](../../tests/behavior/goose/drafts.rs) refuses a first prompt in the background, fails the local draft’s history load and restores the text and file without touching the other chat. [Replay](../../tests/behavior/goose/replay.rs) checks the explicit retry and disappearance of the local row. |
| `goose::desktop::first_model::a_new_chat_retires_unconfirmed_settings_from_the_previous_chat` | [Configuration](../../tests/behavior/cross_feature/configuration.rs) holds a timed-out model write and the recovery read across New chat. It checks the new model and mode after both late replies and submits exactly once to the new session. |

## Home orchestration

These cases live under `goose::desktop::`. Home submits text and a model before a Goose session exists. On mobile the user opens a blank chat or prepares a recipe or skill draft, then chooses settings and taps Send. Keep these distinctions when evaluating the shared coverage.

| Original tests | Desktop action and surviving phone checks |
| --- | --- |
| `first_send_keeps_the_created_session`, `delayed_create_keeps_the_second_chat_open`, `refused_desktop_create_protects_new_input_and_recovers_the_original` | Home automatically sends a saved prompt after creation. [First prompt](../../tests/behavior/goose.rs) checks the new session ID. [Prepared drafts](../../tests/behavior/cross_feature.rs) cover delayed creation, refusal and protection of newer text and files. |
| `interrupted_model_selection_recovers_the_unsent_message`, `model_selection_reserves_the_first_turn_even_after_reopening`, `deleting_the_reserved_chat_retires_its_late_model_reply` | Only Home reserves a turn while setting a model. [Drafts](../../tests/behavior/goose/drafts.rs) cover login scope and successful deletion. [Prepared drafts](../../tests/behavior/cross_feature.rs) cover deletion and session ID reuse. |
| `first_model::opening_another_chat_during_model_selection_keeps_its_settings`, `first_model::opening_another_chat_during_creation_keeps_its_settings`, `first_model::a_newer_model_choice_survives_the_first_reply_without_losing_the_prompt`, `first_model::a_retired_first_reply_only_filters_its_matching_notification` | Home gates automatic submission on a model reply. [Configuration](../../tests/behavior/cross_feature/configuration.rs) checks reordered responses, navigation, matching notifications and independent later changes. |
| `first_model::first_model_timeout_confirms_the_saved_model_and_returns_one_unsent_message`, `first_model::a_background_timeout_leaves_one_recoverable_message_only_in_its_own_chat` | A Home timeout returns the reserved prompt. On the phone, configuration timeout checks require one read, preserved input and zero automatic prompts. Draft and replay tests independently cover background recovery. |

## Mutation checks

A disposable source copy with the three additional tests exercised these independent faults in one binary. Both focused test commands exited 101. Each failure occurred at the expected observation.

| Fault | Observation |
| --- | --- |
| Omit files from the initial Code prompt | Both double submission and refusal followed by retry received no filename where they expected `a.txt`. |
| Remove the Stop target check | The handler captured in A answered B’s permission and cancelled B before the current Stop was tapped. |
| Delete a parked draft when its first turn succeeds | Reopening returned empty text instead of `next`. |
| Drop the refused prompt’s recovery entry | The unlisted chat had no Restore unsent message action after its history load failed. |
| Leave configuration requests active across New chat | The new session still showed Model change unconfirmed. |

On Linux, Rust 1.98.0, the unmodified handlers passed all 36 cases below, including the six that rejected the mutations. These are mounted tests with loopback traffic. Installed mobile checks remain separate.

```sh
cargo test --locked -p goose-mobile --bin goose-mobile -- \
  behavior::goose::drafts behavior::cross_feature::configuration \
  behavior::cross_feature::permissions::stop \
  behavior::code::double_submitting_a_new_code_chat \
  behavior::code::create_claims_submission_once
```
