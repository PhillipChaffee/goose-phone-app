# Test scope review

The owner approved the following three reductions on 2026-12-24.

| Suite | Approved coverage | Tradeoff |
| --- | --- | --- |
| [Installed functional matrix](performance.md#functional-matrix) | Run the pilot and four standalone cases once, keyboard and follow on all eight configurations, and three independent Code cases on iPhone 17 Large light and SE Accessibility XXXL dark. This totals 19 functional trials. The 15 ordinary measurements and two delay controls include the original dedicated photo and tray scenarios. | Each future milestone saves 18 installs. A Code-specific issue in one of the six omitted configurations may surface later. The [frozen reference](performance.md#verified-reference-for-the-refactor) still requires all 37 original functional trials. |
| [Browser photo picker](../../scripts/tests/attachment-picker.js) | Select one ordinary large image and require a decoded full image and thumbnail. Each of two faults uses three picks on one page. Compare the fault result with the clean conversion of the current selection and reject stale image or thumbnail bytes. The deadline tests still require one timer across fallback reads. | These three cases now select seven photos. They previously ran ten picks per case plus the missing-thumbnail control. Repeated conversion stress receives less coverage. |
| [Browser mobile actions](../../scripts/tests/mobile-actions.js) | Five checks use four routine cells each. Layout changes and releases use all six viewports, four font sizes and two themes, or 240 checks. | Intermediate sizes and theme combinations receive less routine coverage. |

## Browser layout commands

For routine changes run `node --test scripts/tests/mobile-actions.js`. The four cells cover the standard phone (402 × 874, root 16, light), small phone at maximum text (320 × 568, root 53, dark), and two [recorded failures](visual-reference.md#phase-2a-layout-follow-up) affecting the repository heading (360 × 800, root 53, light) and Deny (320 × 568, root 16, light).

For a release candidate or a layout-affecting change run `MOBILE_LAYOUT_MODE=full node --test scripts/tests/mobile-actions.js`. CI selects full for published releases, manual runs and changes to app source, styles, gallery inputs, layout test tooling or build inputs listed in the [CI selector](../../scripts/mobile-layout-mode.sh). When CI cannot compare revisions it runs full. The [pinned composer comparison](visual-reference.md#completed-pinned-comparisons) remains separate. The original review recorded 23.5 seconds for the three photo cases and about 64 seconds for the five layout checks. Runtime savings have not been measured under matched conditions.

The read-only review covered nine browser modules, 32 Python modules, all 15 iOS methods, workspace and standalone Rust tests, CI, and manual visual and device procedures at `178755e`. It inspected drivers and representative assertions and used retained runs. The six-file tray exercises placement, order and byte limits. The different replay sizes, connection failures and stream speeds also exercise distinct behavior. The reviewer found no basis for a broad Rust or Python reduction. Some Swift source checks in Python depend on helper names. Revisit those checks when the helpers change.

## Icon cleanup decision

The owner approved the icon-test change for Phase 4 on 2026-12-24. Removing
four unused icons will take the table from 41 entries to 37. Replace the
minimum-count assertion with a check that the icons used by the phone render.
Use the shipped Rename row and pencil icon in the ordinary-action example.
Preserve the unknown-icon and destructive-action checks.

## Release browser decisions

On 2026-12-30 the owner approved removing the Load more exception after the [list correction](visual-reference.md#list-controls-at-large-text). A future overlap now fails the audit. The indicator check, nine samples per target and all combinations remain in force.

The owner also approved [measuring the inserted Bash reply](../../scripts/tests/chat-code-block.js). The refreshed chat menu and picker already contain a completed Bash command. The test now keeps the inserted element and measures it directly. Both one-line and three-line checks still run on every combination of the two states, two themes and five viewports with their assigned text sizes. All 20 checks retain the same expected values for scrolling, clipping, line count and transcript width.
