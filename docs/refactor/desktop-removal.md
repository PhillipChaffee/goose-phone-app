# Desktop removal coverage inventory

[Phase 3, Task 6a](../superpowers/plans/2026-12-12-protected-baselines.md#task-6a-remove-the-desktop-app) changes which tests belong in the signed mobile reference. Keep the original evidence at `381bf0993a6c40fc89e10fc531fe0c721341218e`. The following inventory predates the new Code double-submit test.

## Rust discovery

In a clean checkout of that revision, run `python3 -B scripts/test-inventory.py` on Linux with the pinned toolchain. The sorted TSV has 1,730 rows and SHA-256 `c195101477c2e7fef664bda439b26fab4cd0d92035bcf330c95cd97d58aba8cf`. Each row includes package, target kind, target name and full test name. Compare whole rows when reviewing removals.

| Package | Discovered cases |
| --- | ---: |
| goose-mobile | 1,292 |
| goose-acp-client | 179 |
| opencode-client | 112 |
| mock-goose-server | 119 |
| mock-opencode-server | 28 |

A search for `desktop` in test names finds 188 cases. The 160 under `shell::desktop` cover Home (63), inspector (23), sidebar (26) and other shell behavior (48). Another 18 are behavior cases and ten cover styles, copy, navigation and views. This is a starting list. The search misses sidebar padding, navigation reachability and two tests for values carried from Home to the new Code form. Inspect callers of desktop helpers as well as names. No cases have been removed.

| Contract | Evidence to keep through removal |
| --- | --- |
| Code creation | [Form tests](../../tests/behavior/code/create.rs) cover refusal, retry, uncertain creation, blank reopen and two taps on a successful submission. Require one manager create and one prompt to the newly selected chat with the chosen file, model and agent. |
| Stop after switching chats | [Mobile Stop tests](../../tests/behavior/cross_feature/permissions/stop.rs) exercise a stale Stop, delayed history and a later active permission. Check the cancelled session and the surviving draft before retiring the sidebar variant. |
| Draft and model ownership | Compare [drafts](../../tests/behavior/goose/drafts.rs) and [refusal recovery](../../tests/behavior/goose/replay.rs) with the original Home first-send and model tests. Distinguish a desktop-only action from a shared late reply, timeout or lost attachment. Add any missing phone cases before cutting those handlers. |
| Navigation and rendering | Keep every mobile destination reachable, both backends independently usable, and mobile tool labels, scheduler polling and swipe actions covered. Retire window, column and traffic-light geometry with the desktop shell. |

## Browser and gallery dependencies

The original [gallery](../gallery-states.json) contains 49 phone states and 21 keys starting with `desktop-`. Preserve each phone key and account for new captures individually. Run the browser command in [CI](../../.github/workflows/ci.yml) before and after removal.

- [chat-code-block.js](../../scripts/tests/chat-code-block.js) borrows the fenced Bash reply from `desktop-chat`. Capture the formatted mock reply on the phone before removing the source.
- [mobile-actions.js](../../scripts/tests/mobile-actions.js) borrows the permission dialog from `desktop-chat-confirm`. Capture the dialog with the phone drawer and keyboard states under test.
- [chat-recovery.js](../../scripts/tests/chat-recovery.js) runs both phone and window cases. Retain the phone refusal, keyboard, tray and Jump checks.
- [desktop-code-toast.js](https://github.com/PhillipChaffee/goose-phone-app/blob/f89a91d/scripts/tests/desktop-code-toast.js) checks three window layouts. Verify phone notices leave the composer, Jump and retry controls reachable before retiring those layouts.

Record the final list of retirements against the last pre-removal SHA. Keep intentional deletions separate from renames in the migration ledger. Re-run discovery and the affected checks before choosing a signed candidate.

## Checking the phone captures

Use a disposable checkout with the browser dependencies installed. Save the original gallery outside that checkout. Generate the candidate from complete mock phone logs in one run, without merging or carrying over any states. Preserve the formatted response to an ordinary prompt after approving the mock shell action. Capture the permission dialog before answering as well. A later plain chat can overwrite the answer under the same key.

```sh
git show 6afb6065390a8716429f315bd14ade456b57400c:docs/gallery-states.json > "$RUN_DIR/original.json"
python3 -B scripts/capture-gallery.py "$RUN_DIR/applog.txt"
node scripts/check-phone-gallery.js "$RUN_DIR/original.json" docs/gallery-states.json
```

The checker reports new and missing keys and requires the mock Bash block and all four permission decisions in phone transcripts. The original 49 phone entries alone failed both content checks with no missing keys. The [synthetic controls](../../scripts/tests/phone-gallery.js) reject a missing Code review, missing answer, missing Reject button, desktop prefix and relabeled window. A passing structural check still needs the browser interactions, computed styles, both themes and review of each new state before replacing the gallery.

At `1b085aa` three [phone cases](../../scripts/tests/mobile-actions.js) cover Code creation recovery and workspace notices. The original rules obscured the draft, refreshed sessions or input. All 24 size and theme combinations passed after reserving space for the notice. Blocking pointer events on Refresh sessions, the refreshed list and Jump separately reduced each control to zero of nine hits. Retain the window tests until removal.

## Phase 3 inventory comparison

The starting tree at `6afb6065390a8716429f315bd14ade456b57400c` had 1,732 Rust names. The sorted four-column output of `python3 -B scripts/test-inventory.py` had SHA-256 `e90771f3a1b19ff3551458358b833d03baa70b48d4c3b3bd6a0af01c39067f39`. The app contributed 1,293 and the Goose mock 120. Counts for the other three packages match the original table. The 188 explicit desktop matches are unchanged.

At `12536a6` discovery added exactly three [mobile behavior cases](mobile-behavior-coverage.md). Keep this addition separate from the one-to-one scanner moves in [test-moves.tsv](test-moves.tsv). At `fd60042`, `scripts/check-test-moves.py` matched all 1,735 names against the preceding inventory using only the three new rows. The final TSV SHA-256 was `395c72a3fc0b6b3fe57ceacdfad88f5d755cd6ae9f154117817cb7ba2112c5fa`. Class writer discovery still uses the desktop exclusions until the executable switch. The [target probes](mobile-targets.md) cover the Cargo feature question separately.

The serial CI browser list passed 111 cases on an archive of the starting tree and 115 with the notice and gallery checks. Comparing every TAP subtest name with multiplicity found only the four additions. No window case has been retired.

### Coverage to retain when retiring window tests

| Location | Scope |
| --- | --- |
| `shell::desktop::home` (63) | The board, tiles and dock are window surfaces. Preserve the [mobile form](../../src/views/code/pressing/new_session.rs) repository and branch reset, [picker address](../../src/views/attach/tests.rs), model selection and [creation outcomes](../../tests/behavior/code/create.rs). |
| `shell::desktop::inspector` (23) | Retire inspector layout and summaries. Keep the mobile [review actions](../../src/views/code/pressing/review.rs) and manager-specific review state. |
| `shell::desktop::sidebar` (26) | Retire sidebar selection and layout. Keep phone row actions, independent Stop ownership and drawer navigation. |
| `shell::desktop::tests` (48) | Window chrome, layout and shortcuts are desktop-only. Keep the [navigation registry](../../src/nav/tests.rs) checks for unique destinations, groups, root selection and stack restoration. |
| Shared [shell](../../src/shell/tests.rs) and [transcript](../../src/views/chat/tests/transcript.rs) | Retain phone assertions for the active root, device wording and every tool glyph when separating the window branches. |
| [Scheduler](../../src/views/scheduler/tests/list.rs) and [row controls](../../src/views/chrome/tests.rs) | Keep both phone poll sites and the mounted list epoch assertion. Preserve phone swipe labels, classes and captured markup. |

## Mobile-only change

The comparison starts at `f89a91d`. The subsequent cadence commit `60be329` changed only guidance. Its product and test sources match `fd60042`. Preserve that 1,735-case inventory and its evidence by revision. The [retirement ledger](mobile-retirements.tsv) records 223 names and the reason for each. The [addition ledger](mobile-additions.tsv) lists ten new checks. The final 20 rows for Task 6a in [test moves](test-moves.tsv) are one-to-one replacements. They include the class-writer inventory, new Code attachment ownership, 14 mobile view contracts and four composer or protocol checks. No other package changes test identity.

For an independent comparison, write the old and new inventories to separate files with `python3 -B scripts/test-inventory.py` at each revision. From the repository root with those files in `$RUN_DIR`, use the following commands.

```sh
python3 - "$RUN_DIR" <<'PY'
from pathlib import Path
import sys

run = Path(sys.argv[1])
docs = Path('docs/refactor')
for side, ledger in [('before', 'retirements'), ('after', 'additions')]:
    rows = (run / f'{side}.tsv').read_text().splitlines()
    entries = (docs / f'mobile-{ledger}.tsv').read_text().splitlines()[1:]
    for entry in entries:
        key = '\t'.join(entry.split('\t')[:4])
        assert rows.count(key) == 1, key
        rows.remove(key)
    (run / f'{side}-mapped.tsv').write_text('\n'.join(rows) + '\n')
PY
grep 'Phase 3 Task 6a retain the mobile or protocol assertion' docs/refactor/test-moves.tsv > "$RUN_DIR/moves.tsv"
python3 scripts/check-test-moves.py "$RUN_DIR/before-mapped.tsv" "$RUN_DIR/after-mapped.tsv" "$RUN_DIR/moves.tsv"
```

### Phone capture provenance

[Request 16](mac-verification-results.md#phase-3-bf3621f-16) used the five complete mock logs on the Simulator build at `bf3621f`. [Request 17](mac-verification-results.md#phase-3-bf3621f-17) published only the reviewed pair on a separate branch. The cloud comparison verified both published SHA-256 digests. The store here is byte-identical to that JSON. Rebuild the HTML with `python3 -B scripts/capture-gallery.py --render`. This changes only the surrounding gallery and stylesheet links. All 52 app subtrees come from the signed capture.

The new states cover a Goose shell permission request (`chat-confirm`), inline Code approval (`code-list-ask`) and uncertain creation (`code-new-toast`). The formatted Bash block is in `chat`. The fresh Code chat lacks the optional Diff and Pull requests row. The Jump stress case retains those two chips from the earlier phone capture independently of the store. No window markup is required.

```sh
git show f89a91d:docs/gallery-states.json > "$RUN_DIR/original.json"
node scripts/check-phone-gallery.js "$RUN_DIR/original.json" docs/gallery-states.json
node scripts/compare-phone-styles.js c6c56d5
node docs/audit.js both
```

The computed-style comparison holds the DOM constant, measures the old and new browser stylesheets at 402×874 in both themes and checks pseudo-elements. It cannot establish that a new installed build emits the same DOM. Use the Simulator and Android journeys for that. The original 49 phone states passed separately with 8,752 element visits and 28,438 style records. The original audit passed the six sizes and four text scales with both known ledger entries reproduced.

On the reduced tree, the comparison against `c6c56d5` covered all 52 captured states, 10,722 element visits and 34,770 style records across both themes with zero differences. The 115 earlier browser cases became 110. Only the two window refusal variants and three desktop Code notice cases retired. The phone notices cover the corresponding controls. The chat follow fixture isolates the opening exchange so later messages in the longer capture cannot move the simulated stream away from the tail.

The full `node docs/audit.js both` run passed with 104 states, both themes, six phone sizes from 320×568 to 440×956 and root sizes 16, 17, 23 and 53 px. Twenty states exercised Jump at the bottom and while reading back. Contrast checks at 402×874 and 16 px found no new issues. The known occlusion pair and indicator were reproduced. Both ledgers are unchanged. The nine browser files in CI also passed in one serial run with `node --test --test-concurrency=1` and all 110 cases executed.
