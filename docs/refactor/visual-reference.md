# Phone layout checks

The [gallery](../style-gallery.html) contains 52 mock screens. Each frame uses the stylesheets in app order. Browser checks cover touch targets, layout and contrast. Use the [installed checks](device.md) for the keyboard and safe areas.

## Installed release captures

The [signed capture report](mac-verification-results.md#phase-10-c004dd9-34) records 45 Goose dumps and 29 Code dumps on iOS 26.5. The final complete dump for each screen produced the [52 saved states](../gallery-states.json). The [original two-file capture](https://github.com/PhillipChaffee/goose-phone-app/commit/e955b366135e03a909d58b50c29b832492091140) preserves the exact HTML and JSON reviewed at that time.

To regenerate the HTML from the saved data, run `python3 -B scripts/capture-gallery.py --render`. For a fresh capture, supply complete mock logs together. Review the results for private information before publishing. [Capture procedure](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/visual-reference.md#fresh-ios-capture)

## Completed pinned comparisons

The reference used Ubuntu 24.04, Node 22.23.3, Playwright 1.62.1 and Chromium 151.0.7922.34 with the [recorded fonts and settings](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/visual-reference.md#pinned-linux-environment). Run `node docs/audit.js both` and `node docs/measure-composer.js`. The audit covers six phone sizes, four text sizes and both appearances. It checks nine points per target. The contrast check retains its thinking-indicator exception.

The original `0641583` and layout build `6120710` had identical composer results. At large text sizes 84 `Min` labels clipped in 15,552 layouts. The composer command exited 1 for both versions. Check for changes in affected labels, dimensions and positions. The [reference logs and overflow control](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/visual-reference.md#release-composer-checks) describe the comparison.

## List controls at large text

The new-chat buttons have space below the list. The audit rejects a button covering a row or Load more. On iPhone SE at accessibility XXXL, taps opened the intended Code and Goose chats. Load more cleared New chat by 20 points and opened the next page. Secondary titles and filenames could still truncate. The observer received the full filename and all 24 bytes. [Installed results](mac-verification-results.md#phase-10-576ae0c-37)

## Command output in chat

The menu and picker captures already contain a completed Bash reply. The [scrolling test](../../scripts/tests/chat-code-block.js) measures the reply it inserts independently in both appearances and five size and font combinations per screen. [Detailed measurements](https://github.com/PhillipChaffee/goose-phone-app/blob/4888dd8fcfdb0322a1d155cb4162d2bdd31712d5/docs/refactor/visual-reference.md#command-output-in-chat)
