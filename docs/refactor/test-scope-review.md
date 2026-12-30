# Mobile test scope

## Simulator checks

Run the [Goose and Code smoke checks](device.md#phase-boundary-smoke-check) at milestones. Reserve the [full matrix](performance.md#functional-matrix) for a baseline freeze or release. It covers 19 functional trials, 15 measurements and two timing controls. Run one normal photo selection and check the full image and thumbnail. Repeated imports are outside that check.

## Browser layout commands

- For routine work, run `node --test scripts/tests/mobile-actions.js`. Its four configurations include a standard phone, a small phone at maximum text and the two sizes that previously clipped the repository heading or Deny.
- For a layout change or release, run `MOBILE_LAYOUT_MODE=full node --test scripts/tests/mobile-actions.js`. Five checks cover six viewports, four text sizes and both appearances. The [CI selector](../../scripts/mobile-layout-mode.sh) also chooses full coverage when it cannot compare revisions.
- Run `node docs/audit.js both` to check taps and contrast. Compare composer output with the [known findings](visual-reference.md#completed-pinned-comparisons).

## Release browser decisions

The [picker](../../scripts/tests/attachment-picker.js) uses a single normal selection. Two fault cases use three picks apiece to catch stale image data. The icon test checks every icon the phone uses. The [list audit](visual-reference.md#list-controls-at-large-text) rejects overlap, including on Load more. The [command output test](../../scripts/tests/chat-code-block.js) measures the reply it inserts in all 20 combinations even when the capture already contains a Bash reply.

[Original scope review](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/test-scope-review.md)
