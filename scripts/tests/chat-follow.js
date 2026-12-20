const assert = require('node:assert/strict');
const { test } = require('node:test');
const { readFileSync } = require('node:fs');
const { launchBrowser, mountPhone, watchTranscript } = require('./phone-fixture');

const source = readFileSync(require.resolve('../../src/viewport.rs'), 'utf8');
const pin = source.split('fn pin_script')[1].split('format!(')[1].split('"')[1]
  .replace(/\\\n\s*/g, '').replaceAll('{{', '{').replaceAll('}}', '}').replaceAll('{id}', 'chat-scroll');

for (const timing of ['during frame', 'after frame']) for (const readBack of [false, true]) {
  test(`keyboard resize ${timing} with pending pin scroll preserves ${readBack ? 'read-back' : 'follow'}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await mountPhone(page, 'chat', { width: 375, height: 667 });
    const chat = page.locator('#chat-scroll');
    await chat.evaluate(el => el.insertAdjacentHTML('beforeend', '<p>History</p>'.repeat(40)));
    await watchTranscript(page, chat);
    const result = await chat.evaluate(async (el, { pin, readBack, timing }) => {
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
      await frame();
      el.insertAdjacentHTML('beforeend', '<p>New line</p>'.repeat(25));
      new Function(pin)();
      await frame();
      if (timing === 'after frame') await new Promise(resolve => setTimeout(resolve, 0));
      const pinned = el.scrollTop;
      if (readBack) el.scrollTop -= 100;
      document.documentElement.style.setProperty('--vv-height', '365px');
      await frame();
      await frame();
      el.insertAdjacentHTML('beforeend', '<p>Next chunk</p>');
      new Function(pin)();
      await frame();
      await frame();
      return { pinned, top: el.scrollTop, gap: el.scrollHeight - el.clientHeight - el.scrollTop,
        jump: document.body.classList.contains('away-from-bottom') };
    }, { pin, readBack, timing });
    assert.ok(result.pinned > 100);
    if (readBack) assert.equal(result.top, result.pinned - 100);
    else assert.ok(Math.abs(result.gap) <= 1, JSON.stringify(result));
    assert.equal(result.jump, readBack);
  });
}
