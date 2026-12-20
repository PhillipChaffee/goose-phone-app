# Phase 3 focused image and Review verification

Request ID: phase-3-41df1b9-04
Commit: 41df1b9574385300fdb76ab0854b07b9cfa34cb8

Please message the originating cloud chat **Continue Goose mobile refactor** when done or blocked with this ID, full SHA, verdict and report link. Append one sanitized final report to docs/refactor/mac-verification-results.md on refactor/mobile. Publish only the report. Do not repeat active or completed work.

[Previous hold](mac-verification-results.md#phase-3-870b018-03) found a Decode failure and multiple matching WebViews. Only the installed iOS picker and XCTest hierarchy can verify these fixes. No new tray, recovery, workspace, unrelated or full runs. No private traffic, signed devices, spending, persistent changes or baseline edits.

Read this request before checking out the target. Verify ancestry and clean detached SHA. Use one stock debug build and reuse unchanged mocks where possible. Keep the same disposable iPhone 17 Simulator on iOS 26.5, Large light, software keyboard, temporary idle sleep assertion and fresh unseeded install and loopback invocation per case. Run each affected stock method once with the [wrapper](performance.md#record-one-simulator-calibration-run), exact SHA, app, Simulator and new output. Preserve gestures, first outcomes, timeouts, video, activities, independent controller counts and events. Use only disposable copies for manual xcresulttool reads. Keep raw output local.

1. WorkloadTests/testAttachments with TEST_RUNNER_GOOSE_PERF_PICKER=image. Verify the sole staged large.png before selection and after any failure. Require ten selections and removals, named thumbnails, one load and zero prompts. Record dismissal, first-query hits and failure cycle. If available capture debug stdout from launch and report only the fixed stage after "Attachment image failed at ". FileRead or ReadTimeout distinguishes the explicit fallback read from image decoding. If stock passes, check the missing-thumbnail control and restored stock in isolation.
2. WorkloadTests/testCode without overrides. Verify cold, streamed, read-only cached and delayed fresh states, keyboard dismissal and composer. Require one Review heading in an application snapshot with all 100 ordered filenames, totals, zero reviewed and exact target boundaries in its WebView. On failure retain the heading count or snapshot error, relevant element types and sanitized name, total and boundary diagnostics. Use retained activities before any rerun. If stock passes, check the wrong-last-filename control and restored stock in isolation.

Require controls to fail specifically for their intended reason. Skip conditional controls if stock fails. Recheck original bundle digests and distinguish native, observer and extraction outcomes. Include environment, timestamp and zone, commands, counts, gaps and verdict. Signed performance, LIVE, Android, accessibility and pinned checks remain open. Keep iOS 27.2 UIScene separate for owner review.
