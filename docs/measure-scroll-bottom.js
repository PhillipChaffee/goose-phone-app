// Is the scroll-to-bottom button hidden, shown and placed the way it claims?
//
//   node docs/measure-scroll-bottom.js [light|dark|both]
//
// Same problem as docs/measure-pull-to-refresh.js, and the same answer. Whether this
// button is on screen is a class a JS scroll listener puts on <body>
// (src/viewport.rs), so it is never in a captured gallery state: the capture
// runs when the UI settles, and a transcript that has settled is at its
// bottom, which is exactly when the button is not there. A visual property
// nothing can photograph has to be measured instead.
//
// Three halves, and the third is new with #261 — see below.
//
// The first is placement: the button hangs out of a zero-height
// slot above the composer, so that it follows the composer as the draft grows
// it and as the shell tracks the visual viewport with the keyboard up —
// anything anchored to the bottom of the screen ends up behind one or the
// other. Those cases are the compositions in CASES.
//
// The second is when it is there at all, which is the half a static
// composition cannot show, because it is a class that appears and disappears
// as a transcript is read. STEPS drives the real scripts through a real
// scroller: streaming, reading back, the keyboard, a growing draft, a tap.
//
// THE THIRD IS WHAT THE DISC IS ON TOP OF, and until #261 this file did not
// ask it — it asked the opposite. `if (!r.centred)` was an assertion, so the
// one check written for this element was ENFORCING the defect: a disc centred
// on the reading column lands on the middle of the transcript's last line, and
// `docs/audit.js` found it there, on a tool card's output disclosure. Nothing
// here could have seen that, because every composition above puts
// `<p>content</p>` in the scroller — the fixtures had no control for the disc
// to cover, and the walk measured the disc against the composer BELOW it and
// never against the transcript BEHIND it. `overTheLastLine` is that missing
// axis, and it is the audit's own instrument: the same 3x3 grid inset to 15%,
// the same `elementsFromPoint`, asked of the disclosure rather than of the
// whole store.
//
// The markup is built by src/views/mod.rs (`ScrollToBottom`) and restated here
// the way measure-pull-to-refresh.js restates the pull indicator's. Keep the two in step;
// if the button grows a part, add it here. The *scripts* are not restated —
// they are read out of src/viewport.rs and run as they ship, because a copy
// of a script is a copy that can drift while still passing.
const fs = require('fs');
const path = require('path');
const os = require('os');
const { chromium } = require('playwright');

const CSS = fs.readFileSync(path.join(__dirname, '..', 'assets', 'shared.css'), 'utf8');
const VIEWPORT = fs.readFileSync(path.join(__dirname, '..', 'src', 'viewport.rs'), 'utf8');

const die = (why) => {
  console.log(`\n${why}`);
  process.exit(1);
};

// The listener is a raw string; the two scroller scripts are `format!` over
// escaped braces. Both are read back through the escaping Rust applies: a
// backslash swallows the newline and the indent after it, `{{` and `}}` are
// one brace each, and `{id}` is the scroller being addressed. Two markers per
// script rather than one, because the prose around them contains quotes of
// its own and the first `"` after a function's name is usually in a comment.
const script = (item, opens, id) => {
  const at = VIEWPORT.indexOf(item);
  if (at < 0) return die(`${item} is no longer in src/viewport.rs`);
  const from = VIEWPORT.indexOf(opens, at);
  if (from < 0) return die(`${item} no longer builds its script with ${opens}`);
  const open = VIEWPORT.indexOf('"', from);
  const close = VIEWPORT.indexOf('"', open + 1);
  if (open < 0 || close < 0) return die(`could not read the string after ${item}`);
  const out = VIEWPORT.slice(open + 1, close)
    .replace(/\\\n\s*/g, '')
    .replace(/\{\{/g, '{')
    .replace(/\}\}/g, '}')
    .replace(/\{id\}/g, id);
  try {
    new Function(out); // eslint-disable-line no-new-func
  } catch (e) {
    return die(`the script at ${item} does not parse: ${e.message}`);
  }
  return out;
};

const LISTENER = script('const TRANSCRIPT_BOTTOM', '&str = r', '');
const PIN = script('fn pin_script', 'format!(', 'chat-scroll');
const JUMP = script('fn jump_script', 'format!(', 'chat-scroll');
// The slack the listener allows itself, so this measures against the app's
// own idea of "at the bottom" rather than a second one that could differ.
const NEAR = (() => {
  const m = LISTENER.match(/const NEAR = (\d+);/);
  return m ? parseInt(m[1], 10) : die('the listener no longer names a NEAR');
})();

const ICON = '<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"'
  + ' stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'
  + '<path d="M12 4v16M5 13l7 7 7-7"></path></svg>';

const ATTACH = '<button class="composer-chip action attach">' + ICON + '</button>';

const CHIP = '<button class="composer-chip action model"><span class="chip-label">'
  + '<span class="chip-model">Claude Opus 5</span>'
  + '<span class="chip-effort">Max</span></span>' + ICON + '</button>';

const MODE = '<button class="composer-chip action mode">' + ICON
  + '<span class="chip-label">Manual approval</span></button>';

// Everything the composer can be carrying at once: the app only shows the
// context readout near the end of the window (`crowding` in
// src/views/chat.rs), so four chips is the fullest row either tab builds.
const CROWDED = ATTACH + CHIP + MODE + '<span class="composer-chip warn">96%</span>';

// .chip-row, not the chips loose in .composer-row. It used to be here because
// the wrap lived one level in and a flat fixture could not produce a two-line
// composer at all; the row is one line now, and the reason to keep it is what
// the level was always for — .chip-row is the send button's SIBLING, which is
// what pins send to the trailing edge (assets/shared.css).
const shell = (c) => `<div class="app">
<header class="topbar"><h1 class="title">Chat</h1></header>
<main class="scroll chat" id="chat-scroll">${c.transcript || '<p>content</p>'}</main>
<div class="scroll-bottom-slot"><button class="scroll-bottom">${ICON}</button></div>
${c.actions ? '<div class="action-row"><button class="action-chip">Diff</button></div>' : ''}
<footer class="composer">
<textarea class="input" rows="1" style="height:${c.draft}px"></textarea>
<div class="composer-row"><div class="chip-row">${c.chips || ATTACH + CHIP}</div>
<button class="send">${ICON}</button></div>
</footer></div>`;

// --vv-height is what src/viewport.rs writes when the keyboard opens, and
// --safe-bottom goes to 0 with it: the home indicator is under the keyboard by
// then, so reserving for it would park the composer on a strip of nothing.
const page = (c, on) => `<!doctype html><html><head><meta charset="utf-8">
<style>${CSS}</style><style>:root{--safe-top:62px;--safe-bottom:${c.keyboard ? '0px' : '34px'};
${c.keyboard ? '--vv-height:520px;' : ''}}</style></head>
<body class="${on ? 'away-from-bottom' : ''}">${shell(c)}</body></html>`;

// The shapes the button has to sit above, on both tabs. The last one used to
// be the composer at its tallest — four chips wrapped onto a second line, 34px
// the button had to move up by — and it proves the opposite now: the chip row
// is one line whatever is in it, so the composer's height no longer depends on
// how many chips it carries and the button must sit at exactly the `top` the
// plain case puts it at. `sameTopAs` is that assertion, and it is what keeps
// this case earning its place instead of silently becoming a second copy of
// the first.
const CASES = [
  { label: 'goose composer', draft: 24, actions: false, keyboard: false },
  { label: 'code action row', draft: 24, actions: true, keyboard: false },
  { label: 'a draft four lines tall', draft: 96, actions: false, keyboard: false },
  { label: 'the keyboard up', draft: 24, actions: false, keyboard: true },
  {
    label: 'a full chip row',
    draft: 24,
    actions: false,
    keyboard: false,
    chips: CROWDED,
    sameTopAs: 'goose composer',
  },
];

// A transcript long enough to read a good way back through.
const TRANSCRIPT = '<div class="msg agent"><p>A paragraph of reply.</p></div>'.repeat(80);

// A completed tool call with its output disclosure, restated from the captured
// `code-chat` the way the button's own markup is restated above. The `summary`
// is the control #261 is about: it expands what a tool printed, its triangle
// and its word are at the leading edge of a full-width row, and it is the last
// thing above the composer often enough for `docs/audit.js` to have caught the
// disc on it in two of twenty-four phone cells.
const TOOL = '<div class="tool status-completed"><div class="tool-head">'
  + `<span class="tool-icon">${ICON}</span>`
  + '<span class="tool-title">git push origin HEAD</span>'
  + '<span class="tool-status">Done</span></div>'
  + '<details class="tool-output"><summary>Output</summary>'
  + '<pre>To github.com: agent/branch pushed</pre></details></div>';

// What a reader does, and what happens to them. `pinned` is "still at the
// bottom", `away` is "not, and told so", `held` is "left exactly where they
// put themselves". Every step is also checked against the one rule the whole
// thing exists for: the button is on screen precisely when the transcript is
// not at its bottom.
//
// The two keyboard steps and the draft step are the ones that had no answer.
// They change the transcript's height rather than its scroll offset, which
// moves the bottom of the conversation away from a reader who has not
// scrolled at all — and fires no scroll event to say so.
const STEPS = [
  { label: 'at the bottom of a long transcript', pinned: true },
  { label: 'a streamed part lands', action: 'grow', pinned: true },
  { label: 'the reader scrolls up', action: 'up', away: true },
  { label: 'a part lands while they read back', action: 'grow', away: true, held: true },
  { label: 'the keyboard opens while they read', action: 'keyboard', away: true, held: true },
  { label: 'the keyboard closes', action: 'nokeyboard', away: true },
  { label: 'the reader returns to the bottom', action: 'down', pinned: true },
  { label: 'the keyboard opens under them', action: 'keyboard', pinned: true },
  { label: 'the draft grows to four lines', action: 'draft', pinned: true },
  { label: 'the keyboard closes again', action: 'nokeyboard', pinned: true },
  { label: 'the reader scrolls up again', action: 'up', away: true },
  { label: 'and taps the button', action: 'tap', pinned: true },
];

// A ResizeObserver delivers before the next paint and a scroll event lands
// after the scroll that caused it; two frames and a tick clears both.
const settle = (p) => p.evaluate(() => new Promise((done) => {
  requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 32)));
}));

const readScrollState = (page) => page.evaluate(() => {
  const el = document.getElementById('chat-scroll');
  return {
    distance: Math.round(el.scrollHeight - el.scrollTop - el.clientHeight),
    top: Math.round(el.scrollTop),
    height: Math.round(el.clientHeight),
    shown: document.body.classList.contains('away-from-bottom'),
  };
});

const performScrollAction = async (page, action) => {
  switch (action) {
    // Content arrives and the view pins, which is what src/views/chat.rs does
    // on every change to the transcript.
    case 'grow':
      await page.evaluate((part) => {
        document.getElementById('chat-scroll').insertAdjacentHTML('beforeend', part);
      }, '<div class="msg agent"><p>Another paragraph.</p></div>');
      await page.evaluate(PIN);
      break;
    case 'up':
      await page.evaluate(() => { document.getElementById('chat-scroll').scrollTop -= 500; });
      break;
    case 'down':
      await page.evaluate(() => {
        const el = document.getElementById('chat-scroll');
        el.scrollTop = el.scrollHeight;
      });
      break;
    // What src/viewport.rs writes onto the root when the visual viewport
    // shrinks. The shell follows it, and the transcript is what gives.
    case 'keyboard':
      await page.evaluate(() => {
        document.documentElement.style.setProperty('--vv-height', '520px');
      });
      break;
    case 'nokeyboard':
      await page.evaluate(() => {
        document.documentElement.style.removeProperty('--vv-height');
      });
      break;
    case 'draft':
      await page.evaluate(() => { document.querySelector('.input').style.height = '96px'; });
      break;
    case 'tap':
      await page.evaluate(JUMP);
      break;
    default:
      break;
  }
  await settle(page);
};

const readingBack = async (browser) => {
  const p = await browser.newPage({ viewport: { width: 402, height: 874 } });
  const file = path.join(os.tmpdir(), 'sb-reading-back.html');
  fs.writeFileSync(file, page({ draft: 24, transcript: TRANSCRIPT }, false));
  await p.goto(`file://${file}`, { waitUntil: 'load' });
  await p.evaluate(LISTENER);
  await p.evaluate(PIN);
  await settle(p);

  let bad = 0;
  let before = await readScrollState(p);
  console.log('\n  reading back');
  for (const step of STEPS) {
    await performScrollAction(p, step.action);
    const now = await readScrollState(p);
    const problems = [];
    if (now.shown !== now.distance > NEAR) {
      problems.push(now.shown
        ? 'the button is on screen at the bottom of the transcript'
        : `the button is hidden ${now.distance}px above the bottom`);
    }
    if (step.pinned && now.distance > NEAR) {
      problems.push(`${now.distance}px of transcript is below the fold`);
    }
    if (step.away && now.distance <= NEAR) problems.push('the reader was taken to the bottom');
    if (step.held && now.top !== before.top) {
      problems.push(`the reader was moved ${now.top - before.top}px`);
    }
    if (problems.length) bad += problems.length;
    console.log(
      `    ${problems.length ? 'FAIL' : 'ok  '} ${step.label.padEnd(34)}`
      + ` distance=${now.distance} scroller=${now.height} button=${now.shown ? 'shown' : 'hidden'}`
      + (problems.length ? `  <- ${problems.join('; ')}` : ''),
    );
    before = now;
  }
  await p.close();
  return bad;
};

// ── what the disc is on top of ──────────────────────────────────────────
//
// #261, and the axis this file did not have. A tool card's output disclosure
// is put where the disc is and swept through its band, and at each stop the
// question is the audit's: of the disclosure's nine sample points, how many
// does the disc answer for instead of the control?
//
// SWEPT RATHER THAN PLACED, because "the last visible line is a control" is a
// fact about how far a reader happens to have scrolled, and the disc's band is
// only 52px tall. Five stops carry the summary up through that band, so the
// walk covers every way the two boxes can meet rather than the one the store
// happened to catch.
//
// SWEPT WITH A SPACER AND NOT WITH `scrollTop`, which is the one thing in here
// that had to be found by running it. A transcript at its bottom is at its
// bottom: the disclosure's resting position is the LOWEST it can be, so three
// of five stops clamped to the same frame and the sweep silently measured one
// placement three times. A block of adjustable height after the tool card
// moves the card instead, and the scroller stays pinned to its end — which is
// also the geometry the defect actually occurs in.
//
// THE DISCLOSURE IS SHUT, as it is in the captured `code-chat`: no `open`, so
// the `<pre>` is not laid out and the `summary` IS the card's last row. That
// is why this is the control the audit found the disc on rather than the
// output under it.
//
// TWO WIDTHS, and the narrower is the one that matters. At 375pt the reading
// column IS the screen — `--measure` is 40rem and never binds — so the disc
// cannot leave the row at all; what the trailing edge buys is WHICH 44px of it
// the disc is on. The disclosure's triangle and the word `Output` are at the
// leading edge, and the audit's outermost sample point is at 85% of the row,
// which clears the disc's left edge by 8px there and by 12 at 402. That 8px is
// the whole margin this fix has at the narrowest screen this app ships to, and
// it is printed rather than merely asserted for that reason.
const overTheLastLine = async (browser) => {
  let bad = 0;
  console.log('\n  over the last line');
  for (const width of [375, 402]) {
    const p = await browser.newPage({ viewport: { width, height: 874 } });
    const file = path.join(os.tmpdir(), `sb-last-line-${width}.html`);
    fs.writeFileSync(file, page({
      draft: 24,
      transcript: `${TRANSCRIPT}${TOOL}<div id="after"></div>`,
    }, true));
    await p.goto(`file://${file}`, { waitUntil: 'load' });
    await settle(p);
    for (const [i, lift] of [0, 12, 24, 36, 48].entries()) {
      const r = await p.evaluate((px) => {
        const el = document.getElementById('chat-scroll');
        document.getElementById('after').style.height = `${px}px`;
        el.scrollTop = el.scrollHeight;
        const s = document.querySelector('.tool-output > summary');
        const box = s.getBoundingClientRect();
        const disc = document.querySelector('.scroll-bottom');
        const d = disc.getBoundingClientRect();
        let points = 0;
        for (const fy of [0.15, 0.5, 0.85]) {
          for (const fx of [0.15, 0.5, 0.85]) {
            const stack = document.elementsFromPoint(box.left + box.width * fx,
              box.top + box.height * fy);
            const at = stack.indexOf(s);
            if ((at < 0 ? stack : stack.slice(0, at)).includes(disc)) points += 1;
          }
        }
        return {
          points,
          // How much of the row the disc is on, and how far the outermost
          // sample point is from it. The first barely moves with the fix; the
          // second is the fix.
          overlap: Math.round(Math.max(0, Math.min(box.right, d.right) - Math.max(box.left, d.left))),
          clearance: Math.round(d.left - (box.left + box.width * 0.85)),
          summary: `${Math.round(box.left)},${Math.round(box.top)} ${Math.round(box.width)}x${Math.round(box.height)}`,
          disc: `${Math.round(d.left)},${Math.round(d.top)} ${Math.round(d.width)}x${Math.round(d.height)}`,
        };
      }, lift);
      if (r.points) bad += 1;
      console.log(
        `    ${r.points ? 'FAIL' : 'ok  '} ${`${width}pt, lifted ${lift}px`.padEnd(34)}`
        + ` disc=${r.disc} summary=${r.summary} overlap=${r.overlap}`
        + ` clearance=${r.clearance}`
        + (r.points ? `  <- the disc answers ${r.points} of the disclosure's 9 points` : ''),
      );
    }
    await p.close();
  }
  return bad;
};

(async () => {
  const themes = (process.argv[2] || 'both') === 'both' ? ['light', 'dark'] : [process.argv[2]];
  const browser = await chromium.launch();
  let bad = 0;
  for (const theme of themes) {
    const p = await browser.newPage({ viewport: { width: 402, height: 874 } });
    await p.emulateMedia({ colorScheme: theme });
    console.log(`\n  ${theme}`);
    // label -> the button's top, so a case can be held to another's.
    const tops = new Map();
    for (const c of CASES) {
      for (const on of [false, true]) {
        const file = path.join(os.tmpdir(), `sb-${theme}-${c.label.replace(/ /g, '_')}-${on}.html`);
        fs.writeFileSync(file, page(c, on));
        await p.goto(`file://${file}`, { waitUntil: 'load' });
        const r = await p.evaluate(() => {
          const el = document.querySelector('.scroll-bottom');
          // Whatever the slot hangs above: the action row where there is one,
          // the composer where there is not.
          const next = document.querySelector('.action-row') || document.querySelector('.composer');
          const cs = getComputedStyle(el);
          const box = el.getBoundingClientRect();
          const below = next.getBoundingClientRect();
          return {
            opacity: parseFloat(cs.opacity),
            taps: cs.pointerEvents !== 'none',
            width: Math.round(box.width),
            height: Math.round(box.height),
            top: Math.round(box.top),
            bottom: Math.round(box.bottom),
            gap: Math.round(below.top - box.bottom),
            // #261: the trailing edge, at `--edge`, where `.fab` already
            // parks for the same reason. Read off the token rather than
            // written as 16, so this follows the sheet.
            inset: Math.round(el.offsetParent.getBoundingClientRect().right - box.right),
            edge: parseFloat(getComputedStyle(document.documentElement)
              .getPropertyValue('--edge')),
            shellBottom: Math.round(document.querySelector('.app').getBoundingClientRect().bottom),
          };
        });
        const shown = r.opacity > 0.01;
        const problems = [];
        if (shown !== on) {
          problems.push(shown ? 'visible without the class' : 'invisible with the class');
        }
        if (r.taps !== on) {
          problems.push(on ? 'not tappable' : 'tappable while hidden');
        }
        // The HIG's 44pt. A round button with no label has nothing else to aim at.
        if (r.width < 44 || r.height < 44) problems.push(`${r.width}x${r.height}, under 44pt`);
        // WAS `not horizontally centred`, and that assertion was the defect —
        // see #261 at the top of this file. The centre of the column is the
        // one place a 44px opaque disc must not be, because the column is
        // where the transcript's last line is.
        if (r.inset !== Math.round(r.edge)) {
          problems.push(`${r.inset}px from the trailing edge, not --edge (${r.edge})`);
        }
        // Above what follows it, and close enough to read as belonging to it.
        if (r.gap < 0) problems.push(`overlaps what is below it by ${-r.gap}px`);
        if (r.gap > 24) problems.push(`${r.gap}px above the composer — adrift`);
        if (r.top < 0 || r.bottom > r.shellBottom) {
          problems.push(`outside the shell (${r.top}..${r.bottom} of ${r.shellBottom})`);
        }
        tops.set(`${c.label}|${on}`, r.top);
        // The composer's height must not depend on how many chips are in it.
        if (c.sameTopAs) {
          const want = tops.get(`${c.sameTopAs}|${on}`);
          if (want !== undefined && want !== r.top) {
            problems.push(`${Math.abs(r.top - want)}px off the plain composer`
              + ` — the chip row grew a line`);
          }
        }
        if (problems.length) bad += problems.length;
        console.log(
          `    ${problems.length ? 'FAIL' : 'ok  '} ${`${c.label}, ${on ? 'shown' : 'at rest'}`.padEnd(34)}`
          + ` opacity=${r.opacity} top=${r.top} bottom=${r.bottom} gap=${r.gap}`
          + (problems.length ? `  <- ${problems.join('; ')}` : ''),
        );
      }
    }
    await p.close();
  }
  bad += await readingBack(browser);
  bad += await overTheLastLine(browser);
  await browser.close();
  if (bad) {
    console.log(`\n${bad} problem${bad > 1 ? 's' : ''} with the scroll-to-bottom button.`);
    process.exit(1);
  }
  console.log('\nClean: hidden at the bottom, reachable above the composer everywhere'
    + ' else, it notices the keyboard, and it is not on the last line\'s control.');
})();
