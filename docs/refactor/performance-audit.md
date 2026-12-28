# Performance audit before release

The [frozen iOS 26.5 Simulator run](mac-verification-results.md#phase-3-89b9fff-24) identifies intervals to measure again at release. The phase-boundary smoke tests check that both chats work. They do not collect these intervals. Each number below is one observation from the reference build. The refactor’s effect on these timings remains unmeasured.

| Case | Original observation | What to compare on the release build |
| --- | --- | --- |
| PERF-01 · Launch and connect | Settings appeared in 3,016 ms after relaunch. Connecting took 1,434 ms. | Match launch mode, mock and device. Exclude the first-install warm-up. |
| PERF-02 · Replay | Goose readiness for 50, 200 and 600 items took 421, 544 and 935 ms. | Compare on-screen readiness at each size as well as returning to an already open chat. The Linux client replay stops earlier, when decoding finishes. |
| PERF-03 · Streaming | Seeded first answer took 691 ms. The injected answer delay moved it by 455 ms. | Keep the model cadence fixed. Compare local echo, first answer, completed reply and Stop recovery separately. |
| PERF-04 · Attachments | Each of six ordered tray selections completed in 21–69 ms. One full-size PNG reached the correct thumbnail and bytes. | Repeat the single-photo functional check and the ordered tray scenario. Preserve failed selections in the result. |
| PERF-05 · Recovery | First observed retry came after 4.25 ms for an explicit close and 88.21 seconds for silent loss. | Compare the two failure modes independently. Check observer traffic before attributing a delay to the UI. |
| PERF-06 · Code | Cold content and readiness appeared at 382 ms. The first answer took 787 ms and the completed reply 2,111 ms. | Check cached and cold paths, completed content and diff opening under the same fixture. |

The Phase 9 release-mode client correctly decoded every 50-, 200- and 600-item history in two sets on the cloud host. Those checks establish client correctness. The dedicated runner and matched release Simulator comparison still need evidence. [Replay procedure](performance.md)

A disposable exercise of the real comparison code excluded both launch and memory deltas when the OS differed. With matching conditions it reported a 20 ms faster launch alongside 1,000,000 additional bytes of sustained memory. Reusing the exact same rows gave zero deltas in control mode and raised an error in ordinary mode. These inputs were synthetic. They establish how to interpret the eventual release report.

There is no measured post-refactor phone slowdown to rank. The earliest point to select an optimization is after the full Simulator comparison shows a reproducible user-visible delay. Physical-only measurements remain waived.
