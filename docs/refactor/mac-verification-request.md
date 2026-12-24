# Single-photo Simulator baseline

Request ID: phase-3-89b9fff-24
Commit: 89b9fff4ed351269f0476c2d61e453bb1cedbfe3

The owner selected one real photo attachment for the Simulator reference. Use this clean detached revision, its v1 fixture and its unseeded app. Run the full freeze milestone with fresh synthetic loopback mocks. Use the existing [reference procedure](performance.md#simulator-reference). Keep all other scenarios, settings, independent observers, first outcomes, evidence and thresholds as specified.

1. Run the Goose pilot with both observers. On the same build, run the image method on a fresh install with the sole verified large.png. Select it once and require its named thumbnail and exactly one attachment. Record its one return interval. Use normal picker gestures.
2. If both pass, restore mobile-fixture.txt, run the remaining 36 functional cases, 14 ordinary timing scenarios and both delay controls on fresh installs. Use the six verified files for the tray case. Check the installed large-text visuals during the relevant journeys. Keep both replay recordings.
3. Verify the complete 54 original folders with simulator-baseline.py verify, saving stdout and stderr separately. Require exit zero, valid JSON, 37 functional results, 15 ordinary measurements with 78 intervals, and two controls with 12 intervals. Verify original hashes, observers, timing and visual evidence, then publish the verified summary SHA-256. Stop on the first failure. Retain raw evidence locally.

Append one normally signed sanitized report to docs/refactor/mac-verification-results.md on refactor/mobile. Include the ID, tested revision, environment, first outcomes, measurements and gaps. Message Continue Goose mobile refactor when complete or blocked if available. Use only disposable Simulators and synthetic local services.
