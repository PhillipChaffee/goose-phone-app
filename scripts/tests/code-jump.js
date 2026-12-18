const assert = require('node:assert/strict');
const { test } = require('node:test');
const { launchBrowser, mountPhone, hitCount } = require('./phone-fixture');

// The mock chip-row session has one completed read and no diff or pull requests.
function showChipRowSession() {
  const chat = document.querySelector('#code-chat-scroll');
  const user = chat.querySelector('.bubble.user');
  const assistant = chat.querySelector('.bubble.assistant');
  const tool = chat.querySelector('.tool.status-completed');
  const reply = chat.lastElementChild;
  user.querySelector('.bubble-text').textContent =
    "Tighten the composer's chip row so the model name stops being cut at 360pt.";
  assistant.querySelector('p').textContent = "Reading the composer's stylesheet first.";
  tool.querySelector('.tool-title').textContent = 'assets/shared.css';
  tool.querySelector('pre').textContent = '3140 lines';
  reply.querySelector('p').innerHTML = 'The chip row is a flex line with no <code>min-width: 0</code>, '
    + 'so the model name cannot shrink below its content and the whole row overflows instead. '
    + 'I want to push the branch and let CI measure it.';
  chat.replaceChildren(user, assistant, tool, reply);
  document.querySelector('.action-row').remove();
}

// Exercise the same scroll listener and 48px threshold as the app.
const viewport = require('node:fs').readFileSync(require.resolve('../../src/viewport.rs'), 'utf8');
const listener = viewport.match(/const TRANSCRIPT_BOTTOM: &str = r"([^"]+)";/)[1];

async function readBack(page, chat) {
  await chat.evaluate(el => {
    window.__transcript = el;
  });
  await page.addScriptTag({ content: listener });
  await page.waitForFunction(() => window.__atBottom === true);
  const pinned = await chat.evaluate(el => new Promise(resolve => {
    el.addEventListener('scroll', () => resolve(window.__atBottom), { once: true });
    el.scrollTop = el.scrollHeight - el.clientHeight - 48;
  }));
  assert.equal(pinned, true);
  await chat.evaluate(el => { el.scrollTop -= 1; });
  await page.waitForFunction(() => window.__atBottom === false);
  await chat.evaluate(el => { el.scrollTop = 0; });
}

for (const theme of ['light', 'dark']) {
  test(`Code Output and Jump receive taps while reading back in ${theme}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage({ hasTouch: true });
    const chat = page.locator('#code-chat-scroll');
    const output = chat.locator('summary');
    const jump = page.locator('.scroll-bottom');
    const send = page.locator('.send');
    for (const actions of [false, true]) {
      await mountPhone(page, 'code-chat', { width: 320, height: 568, root: 23, theme });
      if (!actions) await page.evaluate(showChipRowSession);
      const sendBox = await send.boundingBox();
      await readBack(page, chat);
      assert.deepEqual(await send.boundingBox(), sendBox);
      const transcript = await chat.boundingBox();
      assert.ok(transcript.y + transcript.height <= (await jump.boundingBox()).y);
      assert.equal(await hitCount(jump), 9);
      await output.evaluate(el => el.scrollIntoView({ block: 'end' }));
      assert.ok(await chat.evaluate(el => el.scrollTop > 0 && el.scrollHeight - el.scrollTop - el.clientHeight > 48));
      assert.equal(await hitCount(output), 9);
      const box = await output.boundingBox();
      await page.touchscreen.tap(box.x + box.width * 0.85, box.y + box.height / 2);
      assert.equal(await chat.locator('details').evaluate(el => el.open), true);
      await chat.evaluate(el => { el.scrollTop = el.scrollHeight; });
      await page.waitForFunction(() => window.__atBottom);
      assert.equal(await hitCount(jump), 0);
      assert.equal(await hitCount(send), 9);
    }
  });
}

test('Code Jump stays reachable at large text and above the keyboard', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  for (const actions of [false, true]) {
    for (const [root, height] of [[53, 568], [23, 280], [53, 280]]) {
      await mountPhone(page, 'code-chat', { width: 320, height: 568, root });
      if (!actions) await page.evaluate(showChipRowSession);
      await page.evaluate(height => {
        document.documentElement.style.setProperty('--vv-height', height + 'px');
        document.body.classList.add('away-from-bottom');
      }, height);
      const jump = page.locator('.scroll-bottom');
      assert.equal(await hitCount(jump), 9);
      const disc = await jump.boundingBox();
      const next = await page.locator(actions ? '.action-row' : '.composer').boundingBox();
      assert.ok(disc.y + disc.height <= next.y || next.x + next.width <= disc.x);
      if (height === 280) {
        assert.equal((await page.locator('.scroll-bottom-slot').boundingBox()).height, 0);
      }
    }
  }
});
