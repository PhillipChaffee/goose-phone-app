const assert = require('node:assert/strict');
const { test } = require('node:test');
const { launchBrowser, mountPhone } = require('./phone-fixture');

function luminance(color) {
  // The transcript uses opaque sRGB text and fill. Fail on alpha rather than
  // silently measuring an uncomposited colour.
  assert.match(color, /^rgb\(\d+, \d+, \d+\)$/);
  const [r, g, b] = color.match(/\d+/g).map(channel => {
    const s = Number(channel) / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

test('the gap timestamp clears 4.5:1 under system and explicit themes', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  const failures = [];
  for (const theme of ['light', 'dark']) {
    await mountPhone(page, 'chat', { theme });
    await page.locator('#chat-scroll').evaluate(chat => {
      chat.insertAdjacentHTML('beforeend', '<div class="timemark"><span>01:01</span></div>');
    });
    let systemBackground;
    for (const override of [null, theme === 'light' ? 'dark' : 'light']) {
      const cell = `system ${theme}, override ${override ?? 'none'}`;
      const mark = page.locator('.timemark span');
      if (override) await page.evaluate(value => { document.documentElement.dataset.theme = value; }, override);
      assert.ok(await mark.isVisible(), cell);
      const { color, background, fontSize } = await mark.evaluate(span => {
        const { color, fontSize } = getComputedStyle(span);
        let background;
        for (let el = span; el; el = el.parentElement) {
          const style = getComputedStyle(el);
          if (style.opacity !== '1') throw new Error('Unexpected opacity on ' + el.className);
          if (!background && style.backgroundColor !== 'rgba(0, 0, 0, 0)') background = style.backgroundColor;
        }
        return { color, background, fontSize };
      });
      assert.equal(fontSize, '12px', cell);
      if (override) assert.notEqual(background, systemBackground, cell);
      else systemBackground = background;
      const [low, high] = [luminance(color), luminance(background)].sort((a, b) => a - b);
      const ratio = (high + 0.05) / (low + 0.05);
      const result = `${cell} — ${color} on ${background} = ${ratio.toFixed(2)}:1`;
      t.diagnostic(result);
      if (ratio < 4.5) failures.push(result);
    }
  }
  assert.deepEqual(failures, []);
});
