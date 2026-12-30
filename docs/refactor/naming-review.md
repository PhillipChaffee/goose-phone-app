# Mobile naming review

The original review identified 23 names. This table records what became of each one. Product terms live in the [vocabulary](../../CONTEXT.md). Original source examples are in the [review findings](../review-findings.md#naming).

| Finding | Current use and compatibility |
| --- | --- |
| NAME-01 | The fingerprint-aware Goose probe takes `expected_fingerprint`. The public Boolean probe remains callable and rejects a pinned request without fingerprint bytes before connecting. |
| NAME-02 | The Code list, creation view and workspace deletion function use chat terminology. The existing creation, discard and delete controls still say “session”. Changing those accessible labels is a product copy decision. |
| NAME-03 | App code distinguishes container status, a turn in progress and the selected chat ID. The public OpenCode client retains `ChatMeta::is_running` and the server retains its status values. |
| NAME-04 | Goose pending permissions and the permission journal have separate names. Existing stored records use `lost_asks`. |
| NAME-05 | `prepare_skill_draft`, `start_chat_from_recipe` and the scheduler’s `run_now` describe three different actions. |
| NAME-06 | `connect_goose` and `connect_code` identify the connection actions. Five disconnected Code actions now tell the user “Code server not connected”. Three explanatory comments still use “Code plane”. |
| NAME-07 | Home owns both Chats and Settings. The internal Goose route variants remain `Screen::Sessions` and `Screen::Chat`. The drawer and accessible destination names identify the screens. |
| NAME-08 | The model/effort choice and the agent choice have separate user-selection flags. The UI says Mode and the OpenCode request sends `agent`. |
| NAME-09 | `is_reviewed`, `reviewed_fingerprint` and `reviewed_file_count` describe file review. Stored state still uses `diff_seen`. |
| NAME-10 | `start_chat` and `start_chat_with_metadata` dispatch to a private creator. `send_prompt` owns prompt delivery. The ACP wire method remains `session/new`. |
| NAME-11 | Feature modules own their `use_ctx` hooks. `RemoteList` distinguishes an inline error from an unsupported capability. |
| NAME-12 | Recipes records the server’s explicit unsupported response in `scheduling_unsupported`. |
| NAME-13 | `SessionListRequest::apply_if_current` checks the list generation. A Code stream carries a `StreamKey` with its generation and chat ownership. |
| NAME-14 | `NewCodeChatSpec` carries the repository and base branch for creation. The new-chat form holds the current repository and branch in signals. |
| NAME-15 | `open_code_diff` navigates and `refresh_code_diff` refreshes. `show_start_errors` controls reporting when a request cannot start. |
| NAME-16 | `can_offer_merge` uses the public client policy `is_mergeable`. The wire field is still `mergeable`. |
| NAME-17 | The mock merge handler distinguishes the chat and pull number. The Goose permission frame distinguishes the request ID and session ID. Some single-session helpers still use `sid`. |
| NAME-18 | Goose chat behavior lives in `src/chats/`. Code behavior lives in `src/code/`, including `chat_lifecycle.rs`. Each client owns its transport. |
| NAME-19 | `src/external_links.rs` opens web links. Its private test moved with the module and retains the same inputs and assertions. The mobile tree has no desktop copy or style-coverage module. |
| NAME-20 | On the installed release candidate `c004dd9` the New Code form uses `new-code-chat` and `new-code-chat-field`. All three [installed form captures](visual-reference.md#installed-release-captures) have these selectors and retain their accessible labels. The message composer remains separate. |
| NAME-21 | The desktop-only tree, CSS classes and schedule fields left with the desktop app. |
| NAME-22 | The design guide uses `measure-pull-to-refresh.js`. The scroll diagnostic uses `readScrollState` and `performScrollAction`. Historical plan examples retain the original names. |
| NAME-23 | The earlier test-name migration removed the `says_so` suffix. The original inventory and the protected mock test filename retain their historical names. |
