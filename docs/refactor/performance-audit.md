# Release performance audit

The [reference](mac-verification-results.md#phase-3-89b9fff-24) and [release run](mac-verification-results.md#phase-10-576ae0c-37) used the same iOS 26.5 models, fixtures, mock binaries, toolchain and debug settings. The two original disposable Simulators were gone. Their replacements had different instance identities. The comparator marked all 78 ordinary pairs and all 12 control pairs incomparable. Each interval has one observation per build and thermal state was unrecorded. These results show what worked and how long it took in each run. They establish no speed change.

Times below are milliseconds, rounded separately for each endpoint. The [signed measurements](mac-verification-results.md#phase-10-576ae0c-37) preserve the 90 raw interval pairs, launch conditions, independent receipts and video bounds.

| Case | Frozen mobile build · `89b9fff` | Release build · `576ae0c` |
| --- | --- | --- |
| PERF-01 · Launch and connect | Settings 3,016, connect 1,434, resume 1,157 | Settings 3,176, connect 1,424, resume 1,165 |
| PERF-02 · Goose history | Ready at 50 / 200 / 600 items in 421 / 544 / 935 | Ready in 409 / 580 / 1,011. Retained reopen issued no extra load. |
| PERF-03 · Streaming | Seeded echo 634, first answer 691, finish 1,444, Stop recovery 2,940 | Seeded echo 634, first answer 694, finish 1,487, Stop recovery 2,892 |
| PERF-04 · Attachments | One thumbnail in 165.19, six files in 21.50–68.23 each | One thumbnail in 56.23, six files in 25.05–63.38 each |
| PERF-05 · Recovery | First retry after close 4.25, after silent loss 88,208.83 | First retry after close 3.93, after silent loss 88,234.39 |
| PERF-06 · Code | Cold ready 382, cached open 394, first answer 787, finish 2,111, diff 2,986 | Cold ready 374, cached open 377, first answer 964, finish 2,268, diff 2,872 |

Both builds reacted to the two injected delays and showed replay content before Send darkened. The silent-loss interval measures the wait for an observable retry in the mock scenario. It cannot locate a delay in the user interface. The [separate Linux replay](performance.md#release-replay-check) decoded all 132 histories in two sets. This is a client check on a shared machine. The dedicated runner remains unverified.

A disposable exercise of the real comparison code excluded both launch and memory deltas when the OS differed. With matching conditions it reported a 20 ms faster launch alongside 1,000,000 additional bytes of sustained memory. Reusing the exact same rows gave zero deltas in control mode and raised an error in ordinary mode. These inputs were synthetic. They check how the comparator handles mismatched conditions, independent costs and reused inputs.

**Decision.** No reproducible regression could be ranked or attributed. Keep the [original reference and experiment record](experiments.md). Further profiling needs a repeatable symptom under matched conditions. Physical-only observations remain waived.
