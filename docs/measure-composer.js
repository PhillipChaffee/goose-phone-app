const fs = require('fs');
const path = require('path');
const os = require('os');
const { chromium } = require('playwright');

const CSS = fs.readFileSync(path.join(__dirname, '..', 'assets', 'shared.css'), 'utf8');
const ARGS = process.argv.slice(2);
const WIDTHS = ARGS.filter((a) => !a.startsWith('--')).length
  ? ARGS.filter((a) => !a.startsWith('--')).map((w) => parseInt(w, 10))
  : [320, 360, 375, 390, 393, 402];

const ROOTS = ARGS.filter((a) => a.startsWith('--root=')).length
  ? ARGS.filter((a) => a.startsWith('--root=')).map((a) => parseInt(a.slice(7), 10))
  : [16, 17, 23, 53];

const TIER_CAP = (root) => (40 / 16) * root;

const REAL_PHONE = 375;
const effective = (width, root) => (width * 16) / root;

const NAME_FLOOR = (root) => (30 / 16) * root;

const icon = '<svg class="icon" viewBox="0 0 24 24"></svg>';
const attach = '<button class="composer-chip action attach" data-attach="code">'
  + `${icon}</button>`;
const settings = (label, effort) =>
  '<button class="composer-chip action"><span class="chip-label">'
  + `<span class="chip-model">${label}</span>`
  + (effort ? `<span class="chip-effort">${effort}</span>` : '')
  + `</span>${icon}</button>`;

const mode = (label) =>
  `<button class="composer-chip action mode">${icon}<span class="chip-label">${label}</span></button>`;

const named = (kind, name) =>
  `<button class="composer-chip action ${kind}">${icon}`
  + `<span class="chip-label"><span class="chip-name">${name}</span></span></button>`;

const sendRow = (inner) =>
  `<div class="composer-row"><div class="chip-row">${inner}</div>`
  + `<button class="send">${icon}</button></div>`;

const ROWS = {
  code: { build: (l, e) => sendRow(attach + settings(l, e) + mode('Accept-edits')) },
  goose: { build: (l, e) => sendRow(attach + settings(l, e) + mode('Manual approval')) },
  'goose on auto': { build: (l, e) => sendRow(attach + settings(l, e) + mode('Auto')) },
  'goose near the limit': {
    crowded: true,
    build: (l, e) => sendRow(attach + settings(l, e) + mode('Manual approval')
      + '<span class="composer-chip warn">96%</span>'),
  },
  'new session': {
    bare: true,
    field: false,
    context: true,
    build: (l, e, ctx) =>
      `<div class="composer-row"><div class="chip-row">`
      + `${named('repo', ctx[0])}${named('branch', ctx[1])}</div></div>`
      + sendRow(attach + settings(l, e) + mode('Accept-edits')),
  },
};

const CONTEXT = [
  ['personal-ai-setup', 'main'],
  ['base-image-with-debugger', 'claude/github-issues-mr-lep2wr-issue-10'],
];

const FILES = [
  'Screenshot 2026-08-24 at 09.41.17 — build failure on the tailnet box.png',
  'IMG_0042.jpg',
  'notes.md',
];

const trayChip = (name) =>
  '<div class="attach-chip" role="listitem">'
  + '<span class="attach-icon"></span>'
  + `<span class="attach-meta"><span class="attach-name">${name}</span>`
  + '<span class="attach-size">1.2 MB</span></span>'
  + `<button class="attach-remove">${icon}</button></div>`;

const tray = (names) =>
  `<div class="attach-tray" role="list">${names.map(trayChip).join('')}</div>`;

const TRAYS = [[], [FILES[0]], FILES];

const page = (row, label, effort, names, context, root) => {
  const spec = ROWS[row];
  const hasField = spec.field !== false;
  return `<!doctype html><html><head><meta charset="utf-8">
<style>${CSS}</style>
<style>html{font-size:${root}px}</style></head><body><div class="app">
${hasField ? '' : '<main class="new-code-chat"><textarea class="new-code-chat-field"></textarea></main>'}
<footer class="composer${spec.bare ? ' bare' : ''}">
${names && names.length ? tray(names) : ''}
${hasField ? '<textarea class="input" rows="1" placeholder="Message the code agent…"></textarea>' : ''}
${spec.build(label, effort, context)}
</footer></div></body></html>`;
};

const LABELS = [
  'Default',
  'Claude Sonnet 4.5',
  'Qwen3 Coder 480B A35B Instruct',
  'anthropic/claude-sonnet-4-5-20250929',
];

const EFFORTS = [
  { tier: '' },
  { tier: 'Max' },
  { tier: 'Min' },
  { tier: 'Low' },
  { tier: 'Med' },
  { tier: 'High' },
  { tier: 'Xhigh' },
  { tier: 'None' },
  { tier: 'Ultrathink', capped: true },
];

(async () => {
  const browser = await chromium.launch();
  let bad = 0;
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'composer-'));
  let nth = 0;
  const namesByWidth = new Map();
  for (const WIDTH of WIDTHS) {
  for (const ROOT of ROOTS) {
  const p = await browser.newPage({ viewport: { width: WIDTH, height: 874 } });
  for (const row of Object.keys(ROWS)) {
    console.log(`\n  ${row} composer @ ${WIDTH}pt, root ${ROOT}px`);
    for (const label of LABELS) {
      for (const { tier, capped } of EFFORTS) {
       for (const names of TRAYS) {
        for (const context of (ROWS[row].context ? CONTEXT : [null])) {
        nth += 1;
        const file = path.join(tmp, `composer-${row.replace(/\s+/g, '-')}-${WIDTH}-${ROOT}-${nth}.html`);
        fs.writeFileSync(file, page(row, label, tier, names, context, ROOT));
        await p.goto(`file://${file}`, { waitUntil: 'load' });
        const r = await p.evaluate(() => {
          const rowEl = document.querySelector('.composer-row');
          const chipRows = [...document.querySelectorAll('.chip-row')];
          const boxes = chipRows.length ? chipRows : [rowEl];
          const send = document.querySelector('.send');
          const chips = [...document.querySelectorAll('.composer-chip')];

          const lines = Math.max(...boxes.map((b) => {
            const mine = chips.filter((c) => b.contains(c));
            const centres = [];
            for (const c of mine) {
              const box = c.getBoundingClientRect();
              const mid = (box.top + box.bottom) / 2;
              if (!centres.some((y) => Math.abs(y - mid) <= 4)) centres.push(mid);
            }
            return centres.length || 1;
          }));

          const spill = Math.max(0, ...chips.map((c) => {
            const right = c.getBoundingClientRect().right;
            const kids = [...c.children];
            if (kids.length) {
              return Math.round(Math.max(...kids.map((k) => k.getBoundingClientRect().right)) - right);
            }
            const range = document.createRange();
            range.selectNodeContents(c);
            return Math.round(range.getBoundingClientRect().right - right);
          }));

          const tierEl = document.querySelector('.chip-effort');
          const model = document.querySelector('.chip-model');
          const clip = model && model.parentElement;
          const box = tierEl && tierEl.getBoundingClientRect();
          const clipBox = clip && clip.getBoundingClientRect();
          const mine = send.closest('.composer-row');
          const sendChips = chips
            .filter((c) => mine.contains(c))
            .map((c) => c.getBoundingClientRect());
          const blockTop = Math.min(...sendChips.map((b) => b.top));
          const blockBottom = Math.max(...sendChips.map((b) => b.bottom));
          const sendBox = send.getBoundingClientRect();
          const modeLabel = document.querySelector('.composer-chip.mode .chip-label');
          return {
            overflow: Math.round(Math.max(...boxes.map((b) => b.scrollWidth - b.clientWidth))),
            spill,
            lines,
            lost: tierEl ? box.width < 1 : false,
            tierHardCut: tierEl
              ? box.width > 0.5 && box.right > clipBox.right + 0.5
              : false,
            tierWidth: tierEl ? Math.round(box.width * 10) / 10 : 0,
            tierCut: tierEl ? tierEl.scrollWidth > tierEl.clientWidth + 1 : false,
            nameWidth: model ? model.clientWidth : null,
            nameCut: model ? model.scrollWidth > model.clientWidth + 1 : false,
            hardClip: [...document.querySelectorAll('.chip-model, .chip-name')]
              .filter((el) => el.getBoundingClientRect().right
                > el.parentElement.getBoundingClientRect().right + 0.5)
              .map((el) => el.className),
            sendOffCentre: Math.abs((sendBox.top + sendBox.bottom) / 2
              - (blockTop + blockBottom) / 2) > 1,
            modeHardClip: modeLabel
              ? modeLabel.scrollWidth > modeLabel.clientWidth + 1
                && getComputedStyle(modeLabel).textOverflow !== 'ellipsis'
              : false,
            modeCutWithRoom: modeLabel
              ? modeLabel.scrollWidth > modeLabel.clientWidth + 1
                && [...document.querySelectorAll('.chip-row')].some((box) => {
                  const mine = chips.filter((c) => box.contains(c));
                  if (!mine.some((c) => c.classList.contains('mode'))) return false;
                  const gap = parseFloat(getComputedStyle(box).columnGap) || 0;
                  const used = mine.reduce((sum, c) => sum + c.getBoundingClientRect().width, 0)
                    + gap * Math.max(0, mine.length - 1);
                  return box.clientWidth - used > 1;
                })
              : false,
            sendRight: Math.round(sendBox.right),
            composerWidth: Math.round(document.querySelector('.composer').getBoundingClientRect().width),
            vw: document.documentElement.clientWidth,
          };
        });
        const problems = [];
        if (r.lines !== 1) problems.push(`the chips take ${r.lines} lines`);
        if (r.sendRight > r.vw) {
          problems.push(`send is ${r.sendRight - r.vw}px off the right edge`);
        }
        const designedDownTo = ROWS[row].crowded ? 360 : 320;
        const mayScroll = effective(WIDTH, ROOT) < designedDownTo;
        if (r.overflow > 0 && !mayScroll) {
          problems.push(`the chip block overflows by ${r.overflow}px`);
        }
        if (r.sendOffCentre) problems.push('the send button is not centred on the chip block');
        if (r.modeHardClip) problems.push('the mode label is clipped with no ellipsis');
        if (r.modeCutWithRoom) {
          problems.push('the mode label is cut while the chip block still has room');
        }
        if (r.hardClip.length) {
          problems.push(`cut by its parent, with no ellipsis: ${r.hardClip.join(', ')}`);
        }
        if (r.composerWidth > r.vw) {
          problems.push(`the composer is ${r.composerWidth - r.vw}px wider than the screen`);
        }
        if (r.spill > 0) problems.push(`text spills ${r.spill}px past its pill`);
        if (r.tierHardCut) problems.push('the tier is cut by the label, with no ellipsis');
        if (r.lost && r.nameWidth > 0) problems.push('the effort tier was clipped away');
        if (r.tierWidth > TIER_CAP(ROOT)) {
          problems.push(`the tier takes ${r.tierWidth}px,`
            + ` over the ${Math.round(TIER_CAP(ROOT))}px it is allowed`);
        }
        if (r.tierCut && !capped && r.nameWidth > 0) problems.push('the tier is ellipsised');
        if (effective(WIDTH, ROOT) >= REAL_PHONE && !ROWS[row].crowded && r.nameWidth !== null
            && r.nameWidth < NAME_FLOOR(ROOT)) {
          problems.push(`the name is down to ${r.nameWidth}px, which identifies nothing`);
        }
        if (problems.length) bad += problems.length;
        const ctxKey = context ? ` | ${context[0]}@${context[1]}` : '';
        const key = `${row} | ${label}${tier ? ` + ${tier}` : ''} | tray ${names.length}`
          + `${ctxKey} | root ${ROOT}`;
        if (!namesByWidth.has(key)) namesByWidth.set(key, []);
        namesByWidth.get(key).push([WIDTH, r.nameWidth]);
        console.log(
          `    ${problems.length ? 'FAIL' : 'ok  '} ${`${label}${tier ? ` + ${tier}` : ''}`.padEnd(50)}`
          + ` lines=${r.lines}  overflow=${r.overflow}  spill=${r.spill}`
          + `  name=${r.nameWidth}${r.nameCut ? '…' : ''}  tier=${r.tierWidth}`
          + `  send.right=${r.sendRight}/${r.vw}`
          + (problems.length ? `  <- ${problems.join('; ')}` : ''),
        );
        }
       }
      }
    }
  }
  await p.close();
  }
  }
  await browser.close();
  fs.rmSync(tmp, { recursive: true, force: true });

  if (WIDTHS.length > 1) {
    for (const [key, seen] of namesByWidth) {
      const ordered = [...seen].sort((a, b) => a[0] - b[0]);
      for (let i = 1; i < ordered.length; i += 1) {
        const [wNarrow, nNarrow] = ordered[i - 1];
        const [wWide, nWide] = ordered[i];
        if (nNarrow === null || nWide === null) continue;
        if (nWide < nNarrow - 0.5) {
          bad += 1;
          console.log(
            `\n  FAIL ${key}: the name is ${nWide}px at ${wWide}pt`
            + ` but ${nNarrow}px at ${wNarrow}pt — a wider phone shows less of it`,
          );
        }
      }
    }
  }

  if (bad) {
    console.log(`\n${bad} composer problem${bad > 1 ? 's' : ''}.`);
    process.exit(1);
  }
  console.log(
    `\nClean at ${WIDTHS.join('/')}pt x root ${ROOTS.join('/')}px: every chip block is one`
    + ' line, send stays on screen and centred on its own row, nothing spills a pill, a cut'
    + ' name and a cut mode both say they were cut, no mode label is cut while the row still'
    + ' has room, and the name never shrinks as the phone grows.',
  );
})();
