# Goose Mobile verification

## Current status

The refactor removed the desktop interface. Goose and Code now keep their connections, drafts, cached history and permission decisions separate. Both phone screens share controls for composing, scrolling and reviewing replies.

| Area | What was verified |
| --- | --- |
| iOS startup | On iOS 27.2 the debug and optimized builds of `576ae0c` opened Settings and returned to Recipes after Home. See [window lifecycle](platforms.md#ios-272-release-check). |
| iOS behavior | On iOS 26.5 the same revision passed 19 functional trials, 15 ordinary measurements and two controls. Five results from request 36 were retained and request 37 finished the remaining 31. One interrupted keyboard check was repeated with approval. [Signed report](mac-verification-results.md#phase-10-576ae0c-37) |
| Lists and attachments | At large text sizes the new-chat controls no longer cover a list row or Load more. The picker check attaches one photo. [Visual checks](visual-reference.md#list-controls-at-large-text) |
| Android | The ARM64 build and packaging passed on `eb088ee`. The emulator created private storage, then WebView crashed before Settings. Android’s own browser tester reproduced that failure with plain text. [Diagnosis and next check](mobile-targets.md#android-webview-diagnosis) |
| Host and browser | The refactor passed 1,533 Rust tests, 377 Python tests and 116 browser tests. The [release comparison](final-comparison.md) maps each behavior to its tests and the revision that ran them. |

## Remaining checks

- Run the [Android chat and restart check](mobile-targets.md#android-chat-check) with working WebView support.
- At the largest text sizes, some secondary labels and filenames can clip. The [composer comparison](visual-reference.md#completed-pinned-comparisons) found 84 existing `Min` clips. VoiceOver and distribution signing were outside these tests.
- The Simulator instances changed between runs, so the [timings](performance-audit.md) cannot establish a speed change. Physical iPhone measurements were waived. [Private services](live.md) were outside the mock runs.
- Keep the current required checks. [Shared CI rules](lint.md#shared-ci-follow-up) and evidence for the scheduled replay on the dedicated runner remain separate work.

## Account identity

Each backend has its own [local accounts](../../CONTEXT.md#connection-and-trust). Reconnecting to a saved server resumes its selected account. Choose **Use a different account** before connecting as someone else at the same address, including after rebuilding a server. An address alone cannot establish identity.

Changing the server clears its secret. Replacing a live credential or reconnecting after clearing the connection selects a new local account unless you choose a saved one. Unassigned records stay hidden and intact. If account storage cannot be read, the app warns and can continue in memory. [Storage guide](../where-state-lives.md)

## Evidence

The [baseline manifest](protected.json) pins the reference and original [signed report](mac-verification-results.md). Keep their Git ancestry intact when merging. The [phase log](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/results.md) preserves the original measurements, decisions, test inventories and trial history.
