const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { test } = require('node:test');
const { FONT_CSS, STYLESHEETS, AT_REST_CSS } = require('../../docs/audit');
const states = require('../../docs/gallery-states.json');
const { launchBrowser, showNotice, hitCount } = require('./phone-fixture');

const desktop = path.resolve(__dirname, '../../assets/desktop');
const sheets = [
  ...STYLESHEETS,
  ...fs.readdirSync(desktop).filter(file => file.endsWith('.css')).sort().map(file => path.join(desktop, file)),
  path.resolve(desktop, '../platform/macos.css'),
];

for (const [state, message, input] of [
  ['desktop-code-new', 'Creation uncertain. Refresh the session list before trying again.', '.compose-field'],
  ['desktop-code-list', 'Creation uncertain. Check the session list before starting another session.', '.home-dock .input'],
  ['desktop-code-chat', 'Preparing workspace for goose-phone-app…', '.input'],
]) {
  const chat = state === 'desktop-code-chat';
  test(`${state} notice clears the traffic lights, sidebar and input${chat ? ' and Jump' : ''}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await page.setContent(`<!doctype html><html lang="en"><body>${states[state]}</body></html>`);
    for (const sheet of sheets) await page.addStyleTag({ path: sheet });
    await page.addStyleTag({ content: AT_REST_CSS });
    await page.addStyleTag({ content: FONT_CSS });
    await showNotice(page, message);
    if (state === 'desktop-code-list') {
      // Desktop creates in place. Match home.rs after a failed create and
      // successful list refresh, when the draft keeps the dock expanded.
      await page.locator('.home-dock .home-compose').evaluate(composer => {
        composer.dataset.open = 'true';
        const field = composer.querySelector('.input');
        field.rows = 4;
        field.value = 'Rotate the certificate';
        composer.querySelector('.home-chip.mono')?.remove();
        composer.querySelector('.home-chips').insertAdjacentHTML('beforeend', `
          <button class="home-chip picker" title="Model" aria-label="Model">Sonnet</button>
          <button class="home-chip picker" title="Mode" aria-label="Mode">Build</button>
          <button class="home-chip picker attach" data-attach="code" data-conversation="new"
            title="Attach an image or a file" aria-label="Attach an image or a file">+</button>`);
      });
    }
    if (chat) {
      await page.evaluate(() => {
        // A newly created workspace has no diff or pull requests.
        document.querySelector('.action-row')?.remove();
        document.body.classList.add('away-from-bottom');
      });
    }
    await page.evaluate(() => document.fonts.ready);

    const failures = [];
    for (const [width, height] of [[480, 560], [704, 760], [972, 800], [1440, 860]]) {
      await page.setViewportSize({ width, height });
      for (const [nav, insp] of [['closed', 'open'], ['closed', 'closed'], ['open', 'open']]) {
        const overlaps = await page.evaluate(({ nav, insp, input, chat }) => {
          Object.assign(document.querySelector('.shell').dataset, { nav, insp });
          const rect = selector => document.querySelector(selector).getBoundingClientRect();
          const overlaps = (a, b) => a.left < b.right && a.right > b.left
            && a.top < b.bottom && a.bottom > b.top;
          const toast = rect('.toast');
          const issues = [];
          const status = document.querySelector('#toast-status');
          if (overlaps(status.getBoundingClientRect(), rect('.traffic-slot'))) issues.push('traffic lights');
          if (status.scrollHeight > status.clientHeight) issues.push('status overflow');
          const scrim = document.querySelector('.nav-scrim');
          if (getComputedStyle(scrim).visibility === 'visible' && scrim.getClientRects().length) {
            if (rect('.nav-scrim').height < innerHeight) issues.push('partial sidebar scrim');
            if (rect('.navpane').bottom > toast.top) issues.push('sidebar');
          }
          if (!toast.width || !toast.height || toast.bottom > innerHeight) issues.push('notice clipped');
          if (overlaps(toast, rect(input))) issues.push(input);
          if (chat && overlaps(toast, rect('.scroll-bottom'))) issues.push('Jump');
          return issues;
        }, { nav, insp, input, chat });
        if (overlaps.length) failures.push({ width, nav, insp, overlaps });
        if (nav === 'closed') {
          const targets = ['.toast', input];
          if (chat) targets.push('.scroll-bottom');
          for (const target of targets) {
            const hits = await hitCount(page.locator(target));
            if (hits !== 9) failures.push({ width, nav, insp, target, hits });
          }
        }
      }
    }
    assert.deepEqual(failures, []);
  });
}
