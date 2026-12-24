const assert = require('node:assert/strict');
const { test } = require('node:test');
const { launchBrowser, mountPhone, watchTranscript, hitCount } = require('./phone-fixture');

// The phone capture at c6c56d5 (docs/gallery-states.json, code-chat)
// includes both action chips. Omit only the transient Dioxus node IDs.
const actionRow = `<div class="action-row">
  <button class="action-chip" title="Review the session's changes"><svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 5v10M7 10h10M7 19h10"></path></svg>Diff<span class="stat add">+10</span><span class="stat del">−7</span></button>
  <button class="action-chip" title="Pull requests from this branch"><svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 9v12M18 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM18 15V9a3 3 0 0 0-3-3h-4m0 0 3-3m-3 3 3 3"></path></svg>Pull requests<span class="stat count">5</span></button>
</div>`;

// The menu capture contains the completed read and the stop reply.
// Dismiss the menu before measuring the underlying transcript.
async function mountChipRowSession(page, options, withActions) {
  await mountPhone(page, 'code-chat-menu', options);
  await page.locator('.modal-backdrop').evaluate(overlay => overlay.remove());
  if (withActions) {
    await page.locator('.composer').evaluate((composer, row) => {
      composer.insertAdjacentHTML('beforebegin', row);
    }, actionRow);
  }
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
    await mountChipRowSession(page, { width: 360, height: 800, root: 16, theme }, true);
    await page.evaluate(() => {
      const chat = document.querySelector('#code-chat-scroll');
      const prompt = chat.querySelector('.user').cloneNode(true);
      prompt.querySelector('.bubble-text').textContent = 'pnlc\ngo';
      const tool = chat.querySelector('.tool').cloneNode(true);
      tool.querySelector('.tool-title').textContent = 'src/views/code/pressing.rs';
      tool.querySelector('pre').textContent = '1793 lines';
      chat.querySelector('.tool-output').open = true;
      chat.append(prompt);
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
      await mountChipRowSession(page, { width: 320, height: 568, root: 23, theme }, actions);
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
      await mountChipRowSession(page, { width: 320, height: 568, root }, actions);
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
  await mountChipRowSession(page, { width: 320, height: 568, root: 53 }, true);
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
      await mountChipRowSession(page, { width, height, root: 53 }, actions);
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

test('touch scrolling reveals Remove and Send for a large-text Code attachment', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({ hasTouch: true });
  const session = await page.context().newCDPSession(page);

  async function drag(x, y, dx, dy) {
    const scroller = page.locator(dx ? '.attach-tray' : '.composer');
    await scroller.evaluate(el => {
      el.removeAttribute('data-settled');
      el.addEventListener('scrollend', () => el.dataset.settled = 'true', { once: true });
    });
    for (let step = 0; step <= 8; step++) {
      await session.send('Input.dispatchTouchEvent', {
        type: step ? 'touchMove' : 'touchStart',
        touchPoints: [{ x: x + dx * step / 8, y: y + dy * step / 8 }],
      });
    }
    // Hold the last position before lifting the finger to avoid a fling.
    await page.waitForTimeout(150);
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.locator('[data-settled="true"]').and(scroller).waitFor({ timeout: 5000 });
  }

  for (const [width, height, visible, safe] of [[375, 667, 332, 20], [402, 874, 481, 62]]) {
    for (const theme of ['light', 'dark']) {
      await mountChipRowSession(page, { width, height, root: 53, theme }, true);
      await page.evaluate(addPendingFile, 24);
      await page.evaluate(({ safe, visible }) => {
        const style = document.documentElement.style;
        style.setProperty('--safe-top', safe + 'px');
        style.setProperty('--vv-height', visible + 'px');
        document.querySelector('.attach-name').textContent = 'mobile-fixture.txt';
        const button = document.querySelector('.attach-remove');
        button.setAttribute('aria-label', 'Remove mobile-fixture.txt');
        button.addEventListener('click', () => button.closest('.attach-tray').remove());
      }, { safe, visible });
      const remove = page.getByRole('button', { name: 'Remove mobile-fixture.txt' });
      const tray = page.locator('.attach-tray');
      const send = page.locator('.send');
      assert.equal(await hitCount(send), 9);
      const bounds = await tray.boundingBox();
      const y = Math.min(visible - 16, bounds.y + bounds.height / 2);
      assert.ok(y > bounds.y && y > safe);
      // At maximum text the tray may scroll horizontally and the
      // short composer may also need its own vertical gesture.
      if (await tray.evaluate(el => el.scrollWidth > el.clientWidth)) {
        await drag(bounds.x + bounds.width - 8, y, 16 - bounds.width, 0);
      }

      if (bounds.y + bounds.height > visible) {
        await drag(bounds.x + 20, y, 0, -60);
      }
      const box = await remove.boundingBox();
      assert.equal(await hitCount(remove), 9);
      assert.ok(box.y >= safe && box.y + box.height <= visible);
      await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
      await tray.waitFor({ state: 'detached', timeout: 5000 });
      if (await hitCount(send) < 9) {
        const composer = await page.locator('.composer').boundingBox();
        await drag(composer.x + 20, composer.y + 18, 0, composer.height - 32);
        await page.waitForFunction(() => !document.querySelector('.composer').scrollTop,
          null, { timeout: 5000 });
      }
      assert.equal(await hitCount(send), 9);
    }
  }
});
