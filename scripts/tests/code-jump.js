const assert = require('node:assert/strict');
const { test } = require('node:test');
const { launchBrowser, mountPhone, watchTranscript, hitCount } = require('./phone-fixture');

// The mock chip-row session has one completed read and no diff or pull requests.
function showChipRowSession(withActions = false) {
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
  if (!withActions) document.querySelector('.action-row').remove();
}

async function readBack(page, chat) {
  await watchTranscript(page, chat);
  await chat.evaluate(el => {
    el.addEventListener('scroll', () => {
      window.__pinnedAtThreshold = window.__atBottom;
    }, { once: true });
    el.scrollTop = el.scrollHeight - el.clientHeight - 48;
  });
  await page.waitForFunction(() => window.__pinnedAtThreshold !== undefined);
  assert.equal(await page.evaluate(() => window.__pinnedAtThreshold), true);
  await chat.evaluate(el => { el.scrollTop -= 1; });
  await page.waitForFunction(() => window.__atBottom === false);
  await chat.evaluate(el => { el.scrollTop = 0; });
}

for (const theme of ['light', 'dark']) {
  test(`Code Thinking opens at the transcript edge and after scrolling in ${theme}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage({ hasTouch: true });
    await mountPhone(page, 'code-chat', { width: 360, height: 800, root: 16, theme });
    await page.evaluate(showChipRowSession, true);
    await page.evaluate(() => {
      const chat = document.querySelector('#code-chat-scroll');
      const stopped = chat.querySelector('.assistant').cloneNode(true);
      stopped.querySelector('p').textContent = 'Stopped — I will leave the branch unpushed.';
      const prompt = chat.querySelector('.user').cloneNode(true);
      prompt.querySelector('.bubble-text').textContent = 'pnlc\ngo';
      const tool = chat.querySelector('.tool').cloneNode(true);
      tool.querySelector('.tool-title').textContent = 'src/shell/desktop/home.rs';
      tool.querySelector('pre').textContent = '1793 lines';
      chat.querySelector('.tool-output').open = true;
      chat.append(stopped, prompt);
      chat.insertAdjacentHTML('beforeend', `<details class="thought"><summary>Thinking</summary>
        <div class="md"><p>Reading the tree before I touch anything.</p></div></details>`);
      chat.append(tool);
      document.querySelector('.stat.count').textContent = '0';
    });

    const chat = page.locator('#code-chat-scroll');
    const thought = chat.locator('.thought');
    const summary = thought.locator('summary');
    const box = await summary.boundingBox();
    const transcript = await chat.boundingBox();
    const edge = transcript.y + transcript.height;
    const hits = await hitCount(summary);
    const misses = await summary.evaluate((el, box) => {
      const points = [];
      for (const fy of [0.15, 0.5, 0.85]) {
        for (const fx of [0.15, 0.5, 0.85]) {
          const x = box.x + box.width * fx;
          const y = box.y + box.height * fy;
          const target = document.elementFromPoint(x, y);
          if (el.contains(target)) continue;
          const blocker = target ? [target.localName, ...target.classList].join('.') : 'none';
          points.push({ x, y, blocker });
        }
      }
      return points;
    }, box);
    t.diagnostic(`Thinking before scrolling in ${theme} received ${hits}/9 hits, transcript edge y=${edge}, `
      + `misses ${JSON.stringify(misses)}`);
    assert.ok(edge <= (await page.locator('.action-row').boundingBox()).y);
    // The audit's bottom samples straddle the last pixel of the scroller.
    // A touch there must still open Thinking even with Output expanded.
    const y = box.y + box.height * 0.85;
    assert.ok(y < edge && edge < box.y + box.height);
    for (const fraction of [0.15, 0.5, 0.85]) {
      await page.touchscreen.tap(box.x + box.width * fraction, y);
      assert.equal(await thought.evaluate(el => el.open), true);
      await thought.evaluate(el => { el.open = false; });
    }

    await readBack(page, chat);
    await summary.evaluate(el => el.scrollIntoView({ block: 'end' }));
    assert.equal(await hitCount(summary), 9);
    assert.equal(await hitCount(page.locator('.scroll-bottom')), 9);
    await summary.tap();
    assert.equal(await thought.evaluate(el => el.open), true);
  });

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
      const slot = await page.locator('.scroll-bottom-slot').boundingBox();
      assert.equal(slot.height, height === 280 ? 0 : 52);
    }
  }
});

function addPendingFile(bytes = 28) {
  document.querySelector('.composer').insertAdjacentHTML('afterbegin', `
    <div class="attach-tray" role="list" aria-label="Attachments">
      <div class="attach-chip" role="listitem">
        <span class="attach-icon"></span>
        <span class="attach-meta"><span class="attach-name">notes.txt</span><span class="attach-size">${bytes} B</span></span>
        <button class="attach-remove" aria-label="Remove notes.txt"></button>
      </div>
    </div>`);
}

test('Code Jump preserves Send and transcript space with actions and a pending file', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  await mountPhone(page, 'code-chat', { width: 320, height: 568, root: 53 });
  await page.evaluate(() => {
    document.documentElement.style.setProperty('--safe-top', '20px');
  });
  await page.evaluate(addPendingFile);
  const chat = page.locator('#code-chat-scroll');
  const send = page.locator('.send');
  const sendBox = await send.boundingBox();
  const transcript = await chat.boundingBox();
  assert.equal(await hitCount(send), 9);
  await readBack(page, chat);
  assert.deepEqual(await send.boundingBox(), sendBox);
  assert.deepEqual(await chat.boundingBox(), transcript);
  assert.equal(await hitCount(send), 9);
  assert.equal(await hitCount(page.locator('.scroll-bottom')), 9);
});

test('Code keeps the draft and Send above the keyboard at maximum text size', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  for (const [width, height, visible, safe, actions, file] of [
    [320, 568, 280, 0, false, false],
    [320, 568, 280, 0, true, false],
    [320, 568, 320, 0, false, false],
    [320, 568, 320, 0, true, false],
    [320, 568, 280, 20, true, true],
    [402, 874, 481, 62, true, true],
  ]) {
    await t.test(`${width} × ${visible}, inset ${safe}, actions ${actions}, file ${file}`, async () => {
      await mountPhone(page, 'code-chat', { width, height, root: 53 });
      if (!actions) await page.evaluate(showChipRowSession);
      if (file) await page.evaluate(addPendingFile, 24);
      const chat = page.locator('#code-chat-scroll');
      const input = page.locator('.input');
      const font = await input.evaluate(el => getComputedStyle(el).fontSize);
      await input.fill('First line\nCaption');
      await page.evaluate(({ visible, safe }) => {
        const style = document.documentElement.style;
        style.setProperty('--vv-height', visible + 'px');
        style.setProperty('--safe-top', safe + 'px');
      }, { visible, safe });
      await readBack(page, chat);
      for (const selector of ['.send', '.input', '.scroll-bottom', '.back', '.topbar-actions button']) {
        const controls = await page.locator(selector).all();
        assert.ok(controls.length, selector);
        for (const control of controls) {
          const box = await control.boundingBox();
          assert.equal(await hitCount(control), 9, `${selector} at y=${box.y}`);
          assert.ok(box.y >= safe && box.y + box.height <= visible, selector);
        }
      }
      assert.equal(await input.evaluate(el => getComputedStyle(el).fontSize), font);
      const transcript = await chat.boundingBox();
      assert.ok(transcript.height >= Math.floor(53 * 1.65), JSON.stringify(transcript));
      const controls = await page.locator('.composer-chip, .action-chip, .attach-remove').all();
      assert.equal(controls.length, 3 + (actions ? 2 : 0) + (file ? 1 : 0));
      for (const control of controls) {
        await control.evaluate(el => el.scrollIntoView({ block: 'nearest', inline: 'center' }));
        await control.click({ trial: true, timeout: 1000 });
      }
      assert.equal(await page.locator('.app').evaluate(el => el.scrollTop), 0);
      await chat.evaluate(el => { el.scrollTop = el.scrollHeight; });
      await page.waitForFunction(() => window.__atBottom);
      await page.evaluate(() => document.documentElement.style.removeProperty('--vv-height'));
      assert.equal(await input.inputValue(), 'First line\nCaption');
      assert.equal(await hitCount(page.locator('.send')), 9);
    });
  }
});
