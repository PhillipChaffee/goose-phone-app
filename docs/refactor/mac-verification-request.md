# Phase 3 offline picker timing comparison

Request ID: phase-3-ac67347-22
Commit: ac6734700ec7fa43b738240d109144c414e67a5e

This revision identifies the published evidence to review. No app candidate or new native run. Verify ancestry and use only already retained synthetic test artifacts for this project. Do not build, install, launch a Simulator, run tests or alter the original bundles. Keep raw logs and identifiers local. No private services, devices, spending or settings changes.

Request 20's first and eighth Opens were 60.04 s apart. In request 21 they were 60.94 s apart. Seven good imported copies remained on the last failure. Test whether elapsed time helps distinguish the failure from successful eighth Opens. It could be a coincidence given the similar gesture cadence.

1. From the prior reports identify retained stock image captures for Phase 3 trials 05, 06, 19, 20 and 21. Prioritize the two passing stock trials in 06 and any earlier successes. Exclude intentional controls. Verify provenance, check available original digests and inspect disposable copies only. Record unavailable artifacts. Do not reconstruct missing data.
2. Where available, use the same XCTest activity type and clock across cycles to list seconds at first, seventh, eighth and ninth Open and the eighth minus first difference. Include the first Attach or Files presentation time if available. Distinguish tap start, confirmation, picker dismissal and reading indicator. Compare passes and failures without combining runs or inferring onset from first-query hits.
3. If already recorded, check whether a move or cleanup at the failing handoff is visible from prior app-container metadata or retained logs. Include any evidence against a timing explanation. No fresh diagnostic trials.

Append one normally signed sanitized report to docs/refactor/mac-verification-results.md on refactor/mobile. Include this review ID and full revision, UTC time, source trial identities, coverage, comparison, limitations and verdict. Do not claim a new test result. No other tracked changes. Message **Continue Goose mobile refactor** if available when done or blocked.
