# Goose Mobile refactor results

## Reviewed reference

- Source revision from `git rev-parse HEAD` before the checkpoint was `06415837a9694b4267baf38b2a5d5a2e557c3716`.
- The `work` checkout was dirty. `AGENTS.md` and `CONTEXT.md` had unstaged edits. The two review documents and nine phase plans were untracked. The index was empty of staged changes.
- `git hash-object Cargo.lock` returned `237560d66d60b4b1628dd6f25c3c4aa7f26e4d20`.
- The five workspace packages are `goose-mobile`, `goose-acp-client`, `opencode-client`, `mock-goose-server` and `mock-opencode-server`.

## Checkpoint environment

`rustc -Vv` on Linux x86_64 returned this version:

```text
rustc 1.98.0 (88d9e12ae 2026-08-18)
binary: rustc
commit-hash: 88d9e12ae178fab0fb5cc050a94da85685d449ea
commit-date: 2026-08-18
host: x86_64-unknown-linux-gnu
release: 1.98.0
LLVM version: 22.1.8
```

`cargo -V` returned `cargo 1.98.0 (797e8a9bc 2026-08-05)`. `dx --version` exited 127 because the Dioxus CLI was unavailable in this environment.

## Checks

| Task | IDs | Check | Command | Revision | Environment | Result | Artifacts | Remaining gaps |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Phase 0 Task 1 | F1 | `fresh_checkout_has_the_review` on the starting index | `git ls-files --error-unmatch docs/review-findings.md docs/review-format.md` | `0641583` | Linux x86_64 | **Failed** as expected. Both review documents were untracked. | [Review findings](../review-findings.md), [review format](../review-format.md) | Closed by the documentation checkpoint. |
| Phase 0 Task 1 | F1 | `fresh_checkout_has_the_review` on the staged tree | Run the [tracked-file loop and nine-plan count](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#task-1-preserve-the-reviewed-revision-and-all-planning-files), then `git diff --cached --check`. | Documentation checkpoint index | Linux x86_64 | **Passed**. The index included both guides, both review documents, nine plans and this record. The staged diff passed the whitespace check. | [Project guide](../../AGENTS.md), [vocabulary](../../CONTEXT.md), [implementation plan](../superpowers/plans/2026-12-12-goose-mobile-refactor.md) | Capture the Dioxus CLI version in an environment where it is installed. |
| Phase 0 Task 1 | F1 | Fresh checkout preserves all 13 prepared documents | Local clone, tracked-file loop, nine plans, clean status and `git diff HEAD^ HEAD --check` | `3d5eb9c` | Linux x86_64 | **Passed** | [Plan index](../superpowers/plans/2026-12-12-goose-mobile-refactor.md) | `dx` unavailable |
| Phase 0 Task 3 | F4, F5 | Device checks | [Platform commands](platforms.md) | `0641583` | Linux x86_64 | **Unrun** | [SDK inventory and run instructions](platforms.md) | Requires Xcode and devices, Android SDK and NDK, Dioxus CLI. |
| Phase 0 Task 3 | Supplemental | Desktop Settings render | Launch cached debug binary with temporary storage in Xvfb and observe desktop shell marker | Unknown build | GTK 3.24.49, WebKitGTK 2.52.6 | **Passed** | Binary SHA-256 `da0008d0108380c25e35796717d289a76314abfd5957dde5a2a00a72fb81dc42` | Source provenance and fast build remain unverified. |
| Phase 0 Task 2 | TEST-01 | Original Cargo discovery and passing set | `cargo test --locked --workspace -- --list` and `cargo test --locked --workspace` | `0641583` | Linux x86_64, Rust 1.98.0 | **Passed**. 1,394 cases including one ACP doctest, no skips. Per-package discovery matched. | [Original tests](original-tests.tsv) | The known refused-create race did not occur on this run. |
| Phase 0 Task 2 | F2, F3 | `test_inventory_retains_targets`, `one` with `diff::tests::a_deleted_file_starts_the_old_side_at_one`, a panic case, ACP contract and a missing name | [Discovery checks](../superpowers/plans/2026-12-12-goose-mobile-refactor.md#task-2-capture-and-compare-cargo-discovery) | `2e2c0e4` | Linux x86_64 | **Passed**. Six Python tests after failing fixtures, identical second TSV, three focused passes and expected zero-match rejection. | [Inventory suite](../../scripts/tests/test_inventory.py) | Use plain Cargo output. |
| Phase 1 Task 6 | IOS-01, CORE-03 | Observer event sequence and survivor role and content checks | `cargo test --locked -p mock-goose-server --example ios_sessions` plus [before and after](platforms.md) with disposable ACP client | `23a0c1d` | Linux loopback, synthetic Goose | **Passed**. Both example tests passed. The trials rejected early, no-op and wrong-row deletes and a prefixed prompt. Restored mock passed. | [Observer](../../crates/mock-goose-server/examples/ios_sessions.rs) | Initial trials used 13285. Final role trial used 3285. No iOS process participated. |
| Phase 1 Task 6 | IOS-01, CORE-03 | `testConnectSendReplayAndSwipe` in Xcode, including controls and handler move | [Simulator commands and manual checks](platforms.md) | `23a0c1d` | Requires Xcode and iOS | **Unrun**. Project membership, XML, selector logic and fail-fast shell checks passed on Linux. | [UI case](../../tests/ios/Cases/GooseTests.swift) | Verify accessible Back button, transcript container and rendered roles, swipe hit testing, real runner and mutations. Signed iPhone still required. |
