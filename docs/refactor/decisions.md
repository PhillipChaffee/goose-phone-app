# Product decisions and compatibility

Preserve these public interfaces, stored data and product behaviors unless their contracts are explicitly revised. External Rust consumers may depend on them. The desktop app was removed and the reference uses Simulators.

| Finding | Contract and evidence | Consequence of removal and alternative |
| --- | --- | --- |
| DEAD-02 | [BranchRef.is_default](../../crates/opencode-client/src/lib.rs) decodes each branch’s `default` as a boolean. The [mock manager](../../crates/mock-opencode-server/src/wire.rs) sends it. No app reader was found. | Dropping the field breaks public construction and access. A malformed flag could become an ignored extra field. Preserve decoding, including the missing-field default. Consider a versioned API change separately. |
| DEAD-02 | [RepoBranches.default_branch](../../crates/opencode-client/src/types.rs) supplies `default_name()` to [the Code picker](../../src/code/catalogue.rs). An empty string gives no default. A truncated page can omit the default branch. | Deriving the default from visible rows loses that answer. Keep the top-level name independent of row flags. |
| CLEAN-15 | [CodeClient.wake_chat](../../crates/opencode-client/src/lib.rs) has [route tests](../../crates/opencode-client/tests/routes.rs) and a [mock round trip](../../crates/mock-opencode-server/tests/the_client_can_read_what_the_mock_writes.rs). Ordinary chat traffic can also wake the container. | Removing explicit wake changes what callers can do before sending a request. Retain the method. Consider deprecation only after checking consumers. |
| CLEAN-15 | [CodeClient.stop_chat](../../crates/opencode-client/src/lib.rs) explicitly stops a container. The same route and mock tests cover it. | Removing it loses a lifecycle operation. Stopping a turn has different effects. Keep both roles distinct. |
| CLEAN-16 | [recipes_encode](../../crates/goose-acp-client/src/goose/recipes.rs) produces a sharing link in the [recipes round trip](../../crates/mock-goose-server/tests/recipes_over_the_wire.rs). | Removing it drops public sharing support. Retain the encoder even without a sharing button. |
| CLEAN-16 | [extensions_available](../../crates/goose-acp-client/src/goose/extensions.rs) exposes server discovery beyond the curated catalog. [Transport tests](../../crates/goose-acp-client/tests/integration/transport.rs) cover availability and errors. | Restricting discovery to a curated list would hide server choices. Keep the API and presentation decisions separate. |
| CLEAN-17 | [ToolCallUpdate.locations](../../crates/goose-acp-client/src/types/mod.rs) preserves an optional array of raw file and range metadata. No mobile renderer reads it. | Removal loses metadata and could admit malformed non-array values. Preserve the field and its optional type. |
| CLEAN-17 | [InitializeInfo.raw](../../crates/goose-acp-client/src/types/mod.rs) retains the full initialization response alongside parsed agent name and version. | Removing it loses unknown server fields for callers. Keep it available without logging its contents. |
| CLEAN-18 | [DiffLine.old_no](../../src/diff.rs) participates in the diff data model. [Parser and paired-diff tests](../../src/diff/tests.rs) check old and new numbers, including zero for an absent side. | Removing the field changes equality and loses deletion coordinates. Keep both sides even when a view shows one. |
| CLEAN-19 | [Push notifications](../push-notifications.md) is a proposal. Delivery, connection ownership and privacy questions remain open. | Deleting it loses the design rationale. Keep the proposal separate from shipped behavior. Implementation requires its own approval. |

Preserve existing server and account boundaries where identity is uncertain. Keep private state isolated and retain existing wire and storage names. Leave user-visible wording and localization decisions separate from symbol cleanup. The [project vocabulary](../../CONTEXT.md) governs internal terms. Record future owner choices against individual rows before changing a contract.

## Optional post-refactor reviews

These reviews remain optional and need a separate decision from the owner.

| Review | Question it would answer | Existing evidence and limits |
| --- | --- | --- |
| Security and privacy | How do certificate trust, credential storage, WebView access and permissions behave under the production configuration? | The refactor exercises synthetic certificates and isolated loopback services. Private verification is unrun. [Private Goose compatibility](live.md) |
| Data integrity and persistence | Can interrupted writes or a migration lose a draft or expose cached content to a different server? | Existing mobile cases check recovery of text and files in a specific chat. A storage review would cover persisted data across interruptions and migrations. [Mobile behavior coverage](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/mobile-behavior-coverage.md) |
| Mobile UX and accessibility | Can a VoiceOver user navigate every destination and operate its controls at large text sizes? | The browser and Simulator checks cover layout and specific interactions. The device matrix still lists the full VoiceOver pass as unrun. [Device matrix](device.md#device-matrix) |
| Release readiness | Do signing, installed permissions and production configuration match the intended release? | All 36 release checks passed on `576ae0c` across two execution windows with a debug Simulator build and local mocks. Distribution signing, live routes and production configuration were outside that check. [Release comparison](performance.md#release-simulator-comparison) |
