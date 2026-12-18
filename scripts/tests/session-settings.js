const assert = require('node:assert/strict');
const { test } = require('node:test');
const { launchBrowser, mountPhone, hitCount } = require('./phone-fixture');

// A choice can be taller than the sheet. Its first and last lines must both
// be reachable by scrolling the sheet, including the distinguishing suffix.
async function readable(label, scrollport, cell) {
  const name = await label.textContent();
  const result = await label.evaluate((el, selector) => {
    const port = el.closest(selector);
    const range = document.createRange();
    range.selectNodeContents(el);
    const lines = [...range.getClientRects()];
    const box = el.getBoundingClientRect();
    const row = el.closest('button, .setting-row');
    const start = port.scrollTop;
    if (port.scrollHeight > port.clientHeight && !['auto', 'scroll'].includes(getComputedStyle(port).overflowY)) {
      throw new Error(selector + ' cannot scroll');
    }
    function reachable(line) {
      const bounds = port.getBoundingClientRect();
      const y = line.top + line.height / 2;
      port.scrollTop = start + y - bounds.top - bounds.height / 2;
      const hit = document.elementFromPoint(line.left + line.width / 2, y + start - port.scrollTop);
      return row.contains(hit);
    }
    return {
      width: el.clientWidth,
      needed: el.scrollWidth,
      fits: lines.every(line => line.left >= box.left - 1 && line.right <= box.right + 1
        && line.top >= box.top - 1 && line.bottom <= box.bottom + 1),
      reachable: [lines[0], lines.at(-1)].every(reachable),
    };
  }, scrollport);
  assert.ok(result.fits && result.reachable, `${cell} ${name} ${JSON.stringify(result)}`);
}

async function modelPicker(sheet, names, searchable) {
  await sheet.evaluate((sheet, { names, searchable }) => {
    const rows = names.map((name, i) => `<button class="choice${i ? '' : ' selected'}">
      <span class="choice-main"><span class="choice-name">${name}</span></span>
      ${i ? '' : '<svg class="icon" aria-hidden="true"></svg>'}</button>`);
    sheet.innerHTML = `<div class="sheet-head"><button class="icon-btn back" title="Back"></button>
      <h2>Model</h2></div><div class="choice-list">${rows.join('')}</div>
      ${searchable ? '<div class="sheet-search"><svg class="icon" aria-hidden="true"></svg><input class="field" placeholder="Search"></div>' : ''}`;
    sheet.querySelector('.back').append(document.querySelector('.topbar .back svg').cloneNode(true));
  }, { names, searchable });
}

for (const state of ['chat-sheet', 'code-chat-sheet']) {
  test(`${state} keeps one chip line and reveals full settings and choices at large type`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    for (const theme of ['light', 'dark']) {
      for (const [width, height] of [[320, 568], [360, 800], [402, 874]]) {
        const cell = `${state} ${width} ${theme}`;
        await mountPhone(page, state, { width, height, root: 53, theme });
        const sheet = page.locator('.modal.sheet');
        // The reference capture predates the SessionSettingsSheet marker.
        await sheet.evaluate(el => { el.dataset.sessionSettings = 'true'; });
        const chip = page.locator('.composer-chip.model');
        const model = await chip.locator('.chip-model').textContent();
        const effort = await chip.locator('.chip-effort').allTextContents();
        const chipName = [model, ...effort].join(' ');
        assert.equal(await page.getByRole('button', { name: chipName, exact: true }).count(), 1, cell);
        assert.equal(await page.locator('.chip-row').evaluate(el => getComputedStyle(el).flexWrap), 'nowrap', cell);
        assert.equal(await chip.locator('.chip-model').evaluate(el => getComputedStyle(el).whiteSpace), 'nowrap', cell);
        for (const name of ['Model', 'Thinking effort']) {
          const row = sheet.locator('.setting-row').filter({ has: page.getByText(name, { exact: true }) });
          const value = row.locator('.setting-value');
          if (name === 'Model') assert.equal(await value.textContent(), model, cell);
          if (await row.evaluate(el => el.matches('button'))) {
            assert.ok((await row.ariaSnapshot()).includes(await value.textContent()), cell);
          }
          await readable(value, '.sheet', cell);
          await value.evaluate(el => { el.textContent = 'ExtraLongUnbrokenSettingValue'; });
          await readable(value, '.sheet', cell);
        }

        for (const searchable of [false, true]) {
          const names = Array.from({ length: searchable ? 9 : 2 }, (_, i) => `LongUnbrokenModelFamily${i}`);
          await modelPicker(sheet, names, searchable);
          for (const name of names) {
            const button = sheet.getByRole('button', { name, exact: true });
            await readable(button.locator('.choice-name'), searchable ? '.choice-list' : '.sheet', cell);
          }
          const back = sheet.getByRole('button', { name: 'Back' });
          await sheet.evaluate(el => { el.scrollTop = 0; });
          assert.equal(await hitCount(back), 9, cell);
          if (searchable) assert.equal(await hitCount(sheet.locator('input')), 9, cell);
          assert.equal(await sheet.evaluate(el => el.scrollWidth - el.clientWidth), 0, cell);
        }
      }
    }
  });
}
