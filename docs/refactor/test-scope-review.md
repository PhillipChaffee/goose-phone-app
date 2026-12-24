# Test scope review

The owner approved one photo attachment for the installed Simulator test. The following are proposals for the owner's review. Each describes the coverage affected by the choice.

| Where | What runs today | Possible change and tradeoff |
| --- | --- | --- |
| [Installed Code keyboard](../../tests/ios/Cases/MobileTests.swift) and [matrix](../../scripts/simulator-baseline.py) | Three Code scenarios each run on eight display configurations. A separate test covers keyboard interaction across all eight configurations. | Run each Code scenario on a standard phone and a small phone at maximum text size. That saves 18 fresh installs per full baseline, reducing 37 functional runs to 19. An interaction specific to one of the omitted configurations could escape those Code scenarios. |
| [Browser photo picker](../../scripts/tests/attachment-picker.js) | Three tests each convert ten photos. One checks thumbnails. Two introduce faults on selection eight. They took 23.5 seconds together in a retained run. | Use one ordinary success and three picks per injected fault to verify success, failure handling and recovery. This gives up repeated browser conversion coverage. Retain the checks for bytes from the current selection and the shared deadline. |
| [Mobile layout](../../scripts/tests/mobile-actions.js) | Five checks span six viewports, four font sizes and two themes, totaling 240 configurations. Their recorded runtime was about 64 seconds. | Use the standard phone, small phone at maximum font size and known failing widths on routine changes. Keep the full matrix at release and for layout changes. Intermediate widths and themes would receive less routine coverage. |

The [composer comparison](visual-reference.md#completed-pinned-comparisons) ran 15,552 layouts three times to calibrate a pinned browser. It is outside routine CI. The recorded timings above describe entire tests. The potential time savings have not been measured.

The read-only review covered nine browser modules, 32 Python modules, all 15 iOS methods, workspace and standalone Rust tests, CI, and manual visual and device procedures at `178755e`. It inspected drivers and representative assertions and used retained runs. The six-file tray exercises placement, order and byte limits. The different replay sizes, connection failures and stream speeds also exercise distinct behavior. The reviewer found no basis for a broad Rust or Python reduction. Some Swift source checks in Python depend on helper names. Revisit those checks when the helpers change.

## Icon cleanup decision

The owner approved the icon-test change for Phase 4 on 2026-12-24. Removing
four unused icons will take the table from 41 entries to 37. Replace the
minimum-count assertion with a check that the icons used by the phone render.
Use the shipped Rename row and pencil icon in the ordinary-action example.
Preserve the unknown-icon and destructive-action checks. The three reductions
listed above still require an owner decision.
