const fs = require('fs');
const { compileFunction } = require('node:vm');
const path = require('path');
const os = require('os');
const { chromium } = require('playwright');

const CSS = fs.readFileSync(path.join(__dirname, '..', 'assets', 'shared.css'), 'utf8');
const VIEWPORT = fs.readFileSync(path.join(__dirname, '..', 'src', 'viewport.rs'), 'utf8');

const die = (why) => {
  console.log(`\n${why}`);
  process.exit(1);
};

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
    compileFunction(out);
  } catch (e) {
    return die(`the script at ${item} does not parse: ${e.message}`);
  }
  return out;
};

const LISTENER = script('const TRANSCRIPT_BOTTOM', '&str = r', '');
const PIN = script('fn pin_script', 'format!(', 'chat-scroll');
const JUMP = script('fn jump_script', 'format!(', 'chat-scroll');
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

const CROWDED = ATTACH + CHIP + MODE + '<span class="composer-chip warn">96%</span>';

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

const page = (c, on) => `<!doctype html><html><head><meta charset="utf-8">
<style>${CSS}</style><style>:root{--safe-top:62px;--safe-bottom:${c.keyboard ? '0px' : '34px'};
${c.keyboard ? '--vv-height:520px;' : ''}}</style></head>
<body class="${on ? 'away-from-bottom' : ''}">${shell(c)}</body></html>`;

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

const TRANSCRIPT = '<div class="msg agent"><p>A paragraph of reply.</p></div>'.repeat(80);

const TOOL = '<div class="tool status-completed"><div class="tool-head">'
  + `<span class="tool-icon">${ICON}</span>`
  + '<span class="tool-title">git push origin HEAD</span>'
  + '<span class="tool-status">Done</span></div>'
  + '<details class="tool-output"><summary>Output</summary>'
  + '<pre>To github.com: agent/branch pushed</pre></details></div>';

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
    const tops = new Map();
    for (const c of CASES) {
      for (const on of [false, true]) {
        const file = path.join(os.tmpdir(), `sb-${theme}-${c.label.replace(/ /g, '_')}-${on}.html`);
        fs.writeFileSync(file, page(c, on));
        await p.goto(`file://${file}`, { waitUntil: 'load' });
        const r = await p.evaluate(() => {
          const el = document.querySelector('.scroll-bottom');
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
        if (r.width < 44 || r.height < 44) problems.push(`${r.width}x${r.height}, under 44pt`);
        if (r.inset !== Math.round(r.edge)) {
          problems.push(`${r.inset}px from the trailing edge, not --edge (${r.edge})`);
        }
        if (r.gap < 0) problems.push(`overlaps what is below it by ${-r.gap}px`);
        if (r.gap > 24) problems.push(`${r.gap}px above the composer — adrift`);
        if (r.top < 0 || r.bottom > r.shellBottom) {
          problems.push(`outside the shell (${r.top}..${r.bottom} of ${r.shellBottom})`);
        }
        tops.set(`${c.label}|${on}`, r.top);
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
