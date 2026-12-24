const assert = require('node:assert/strict');
const { test } = require('node:test');
const { readFileSync } = require('node:fs');
const { launchBrowser, mountPhone, watchTranscript } = require('./phone-fixture');

const source = readFileSync(require.resolve('../../src/viewport.rs'), 'utf8');
function script(name) {
  return source.split(`fn ${name}_script`)[1].split('format!(')[1].split('"')[1]
    .replace(/\\\n\s*/g, '').replaceAll('{{', '{').replaceAll('}}', '}').replaceAll('{id}', 'chat-scroll');
}

const pin = script('pin');
const jump = script('jump');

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

for (const [gap, readBack, delayed = false] of [[34, false], [78, false], [588, false], [78, true], [34, false, true], [34, true, true]]) {
  test(`${readBack ? 'Read-back holds' : 'Jump follows'} through keyboard dismissal and ${gap}px of late layout${delayed ? " after resize" : ""}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await mountPhone(page, 'chat', { width: 402, height: 874 });
    const chat = page.locator('#chat-scroll');
    await chat.evaluate(el => {
      document.documentElement.style.setProperty('--vv-height', '471px');
      el.insertAdjacentHTML('beforeend', '<p>History</p>'.repeat(60));
    });
    await watchTranscript(page, chat);
    await chat.evaluate(el => { el.scrollTop -= 500; });
    await page.waitForFunction(() => window.__atBottom === false);
    const result = await chat.evaluate(async (el, { jump, gap, readBack, delayed }) => {
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
      new Function(jump)();
      await frame();
      const before = el.scrollTop;
      document.documentElement.style.removeProperty('--vv-height');
      const clamped = el.scrollTop;
      // Commit the intermediate offset observed in WebKit across the two layouts.
      el.scrollTop = clamped - 1;
      el.scrollTop = clamped - (readBack ? 100 : 0);
      if (delayed) await frame();
      const chunk = document.createElement('div');
      chunk.style.cssText = `height:${gap}px;flex:none`;
      el.append(chunk);
      const distance = () => el.scrollHeight - el.clientHeight - el.scrollTop;
      const initialGap = distance();
      await frame();
      await frame();
      await frame();
      return { before, clamped, initialGap, top: el.scrollTop, gap: distance(), jump: document.body.classList.contains('away-from-bottom') };
    }, { jump, gap, readBack, delayed });
    assert.ok(result.clamped < result.before);
    if (readBack) assert.ok(result.initialGap >= gap + 100, JSON.stringify(result));
    else assert.equal(result.initialGap, gap, JSON.stringify(result));
    if (readBack) assert.equal(result.top, result.clamped - 100);
    else assert.ok(Math.abs(result.gap) <= 1, JSON.stringify(result));
    assert.equal(result.jump, readBack);
  });
}

for (const [action, drag] of [['Jump', 0], ['Jump', 15], ['Jump', 100], ['Send', 0], ['Send', 100]]) {
  const readBack = drag > 0;
  const change = action === 'Jump' ? '34px safe inset restoration' : 'growth before the queued scroll';
  test(`${action} from history preserves ${readBack ? `${drag}px read-back` : 'follow'} through ${change}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await mountPhone(page, 'chat', action === 'Jump'
      ? { width: 402, height: 874 } : { width: 375, height: 667 });
    const chat = page.locator('#chat-scroll');
    await chat.evaluate((el, action) => {
      const style = document.documentElement.style;
      style.setProperty('--vv-height', action === 'Jump' ? '471px' : '339px');
      style.setProperty('--safe-bottom', '0px');
      el.insertAdjacentHTML('beforeend', '<p>History</p>'.repeat(60) + '<div style="height:4px;flex:none"></div>');
    }, action);
    await watchTranscript(page, chat);
    await chat.evaluate(el => { el.scrollTop = 0; });
    await page.waitForFunction(() => window.__atBottom === false);
    const result = await chat.evaluate(async (el, { action, jump, pin, drag }) => {
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
      const distance = () => el.scrollHeight - el.clientHeight - el.scrollTop;
      // A successful Send uses the same scroll_to_bottom script as Jump.
      new Function(jump)();
      const pinned = el.scrollTop;
      if (action === 'Jump') await frame();
      const style = document.documentElement.style;
      if (action === 'Jump') style.removeProperty('--vv-height');
      // Model the SE's 4px clamp before the 87px net growth at Send.
      else el.lastElementChild.style.height = '0px';
      const clamped = el.scrollTop;
      // Commit the intermediate offset before Chromium can undo the clamp.
      el.scrollTop = clamped - 1;
      el.scrollTop = clamped - drag;
      if (action === 'Jump') style.setProperty('--safe-bottom', '34px');
      else el.lastElementChild.style.height = '91px';
      const initialGap = distance();
      await frame();
      await frame();
      if (action === 'Send') {
        el.insertAdjacentHTML('beforeend', '<p>Next chunk</p>');
        new Function(pin)();
      }
      await frame();
      await frame();
      return { pinned, clamped, initialGap, top: el.scrollTop, gap: distance(),
        follow: window.__atBottom, jump: document.body.classList.contains('away-from-bottom') };
    }, { action, jump, pin, drag });
    assert.ok(result.clamped < result.pinned, JSON.stringify(result));
    assert.equal(result.initialGap, (action === 'Jump' ? 34 : 91) + drag, JSON.stringify(result));
    if (readBack) assert.equal(result.top, result.clamped - drag);
    else assert.ok(Math.abs(result.gap) <= 1, JSON.stringify(result));
    assert.equal(result.follow, !readBack);
    assert.equal(result.jump, readBack);
  });
}

for (const theme of ['light', 'dark']) {
  test(`Jump leaves the accessibility tree when the composer regains focus in ${theme}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await mountPhone(page, 'chat', { width: 375, height: 667, root: 17, theme });
    const chat = page.locator('#chat-scroll');
    const button = page.getByRole('button', { name: 'Jump to the latest' });
    await chat.evaluate(el => el.insertAdjacentHTML('beforeend', '<p>History</p>'.repeat(40)));
    await watchTranscript(page, chat);
    const composer = page.locator('.composer textarea');
    await composer.focus();
    await composer.blur();
    await chat.evaluate(el => { el.scrollTop = 0; });
    await page.waitForFunction(() => window.__atBottom === false);
    assert.equal(await button.count(), 1);
    await page.evaluate(jump);
    await composer.focus();
    await page.evaluate(() => document.documentElement.style.setProperty('--vv-height', '339px'));
    await page.waitForFunction(() => window.__atBottom && document.querySelector('#chat-scroll').clientHeight < 339);
    await button.waitFor({ state: 'detached', timeout: 2000 });
    assert.equal(await button.count(), 0);
    await chat.evaluate(el => { el.scrollTop -= 100; });
    await page.waitForFunction(() => window.__atBottom === false);
    assert.equal(await button.count(), 1);
  });
}

const sync = source.match(/const SYNC: &str = r"([\s\S]*?)";/)[1];

// These scenarios stream into the opening reply. Later turns below that
// reply would exercise browser scroll anchoring above an existing answer.
async function openingExchange(page) {
  const chat = page.locator('#chat-scroll');
  await chat.evaluate(el => {
    const reply = el.querySelector('.bubble.assistant');
    while (reply.nextElementSibling) reply.nextElementSibling.remove();
  });
  assert.equal(await chat.locator('.md').count(), 1);
  return chat;
}

for (const [reading, before, after, afterResize = false] of [
  ['following', false, false],
  ['reading history before Done', true, false],
  ['reading history after Done', false, 100],
  ['starting a short drag after Done', false, 15],
  ['following with a paragraph after resize', false, 0, true],
  ['reading back 15px with a paragraph after resize', false, 15, true],
  ['reading back 100px with a paragraph after resize', false, 100, true],
]) {
  test('SE at maximum text reflows from the side rail while ' + reading, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await mountPhone(page, 'chat', { width: 375, height: 667, root: 53 });
    const chat = await openingExchange(page);
    await chat.evaluate(el => {
      document.documentElement.style.setProperty('--safe-top', '20px');
      Object.defineProperty(window.visualViewport, 'height', { value: 339, configurable: true });
      el.querySelector('.md').innerHTML = '<p>History of Goose chats</p>'.repeat(10)
        + Array.from({ length: 10 }, (_, i) => '<p>Line ' + (i + 1) + '</p>').join('');
    });
    await page.addScriptTag({ content: sync });
    await watchTranscript(page, chat);
    const result = await chat.evaluate(async (el, { before, after, afterResize, pin }) => {
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
      await frame();
      new Function(pin)();
      await frame();
      await frame();
      const width = el.clientWidth;
      const pinned = el.scrollTop;
      // History wraps onto fewer lines, so only an offset far from the bottom survives the clamp.
      if (before) el.scrollTop = 100;
      await frame();
      delete window.visualViewport.height;
      window.visualViewport.dispatchEvent(new Event('resize'));
      await frame();
      // The app's observer runs first. A second observer lets a paragraph arrive
      // after resize settles but before the browser delivers the clamp's scroll.
      let gapAtScroll;
      const distance = () => el.scrollHeight - el.clientHeight - el.scrollTop;
      if (afterResize) {
        window.addEventListener('scroll', event => {
          if (event.target === el) gapAtScroll ??= distance();
        }, true);
        await new Promise(resolve => {
          const observer = new ResizeObserver(() => {
            observer.disconnect();
            resolve();
          });
          observer.observe(el);
        });
      }
      const settledGap = distance();
      const clamped = el.scrollTop;
      if (after) el.scrollTop -= after;
      const md = el.querySelector('.md');
      md.insertAdjacentHTML('beforeend', '<p>Line 11</p>');
      new Function(pin)();
      await frame();
      await frame();
      return { width, pinned, clamped, settledGap, gapAtScroll, newWidth: el.clientWidth, top: el.scrollTop,
        gap: distance(), follow: window.__atBottom,
        jump: document.body.classList.contains('away-from-bottom') };
    }, { before, after, afterResize, pin });
    assert.equal(result.width, 273);
    assert.equal(result.newWidth, 375);
    assert.ok(result.clamped < result.pinned, JSON.stringify(result));
    if (afterResize) {
      assert.ok(Math.abs(result.settledGap) <= 1, JSON.stringify(result));
      assert.ok(result.gapAtScroll - after > 48, JSON.stringify(result));
    }
    if (!before && !after) assert.ok(Math.abs(result.gap) <= 1, JSON.stringify(result));
    else assert.equal(result.top, before ? 100 : result.clamped - after, JSON.stringify(result));
    assert.equal(result.follow, !before && !after);
    assert.equal(result.jump, Boolean(before || after));
  });
}

for (const scenario of ['burst', 'slow']) for (const mode of ['follow', 'read-back', 'layout clamp', 'scroll to top']) {
  const readBack = mode === 'read-back' || mode === 'scroll to top';
  test(`${scenario} completion (${mode}) keeps ${readBack ? 'the reading position and Jump' : 'the final text visible without Jump'} when Send returns`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await mountPhone(page, 'chat', { width: 375, height: 667, root: 17 });
    const chat = await openingExchange(page);
    // A short opening exchange emits no scroll event. The first pin establishes follow.
    await page.evaluate(pin);
    await watchTranscript(page, chat);
    const result = await chat.evaluate(async (el, { pin, scenario, mode }) => {
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
      const pinTranscript = new Function(pin);
      const md = el.querySelector('.assistant .md');
      const send = document.querySelector('.composer .send');
      const stop = send.cloneNode(true);
      stop.classList.add('stop');
      stop.title = 'Stop';
      send.replaceWith(stop);
      el.insertAdjacentHTML('beforeend', '<div class="typing">' + '<span class="dot-anim"></span>'.repeat(3) + '</div>');
      // Match the mock's paragraph batches and single wrapping answer in one bubble.
      const burst = scenario === 'burst';
      const chunks = Array.from({ length: 40 }, (_, i) => burst
        ? `<p>Line ${i + 1}</p>\n` : `chunk ${i + 1} of a very long streaming answer… `);
      const batch = burst ? 10 : 1;
      let readingTop;
      for (let count = batch; count <= chunks.length; count += batch) {
        const answer = chunks.slice(0, count).join('');
        if (count === 40) {
          if (mode === 'layout clamp') {
            // A tap in an earlier frame did not move the reader away.
            el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
            await frame();
          }
          document.querySelector('.topbar .title').textContent = 'Generated chat title';
          if (mode === 'layout clamp') {
            // Model the offset seen in trial 09 with a transiently short transcript.
            md.replaceChildren();
            readingTop = el.scrollTop;
            if (readingTop !== 0) throw Error('fixture did not clamp');
          } else if (mode === 'scroll to top') {
            // Pending reader input in the same task, before scroll delivery.
            el.dispatchEvent(new WheelEvent('wheel', { deltaY: -2000, bubbles: true }));
            el.scrollTop = readingTop = 0;
          }
        }
        md.innerHTML = burst ? answer : `<p>${answer.trimEnd()}</p>`;
        if (count === chunks.length) {
          el.querySelector('.typing').remove();
          stop.replaceWith(send);
        }
        pinTranscript();
        await frame();
        await frame();
        if (mode === 'read-back' && count === 30) {
          readingTop = el.scrollTop - 100;
          el.scrollTop = readingTop;
          await frame();
        }
      }
      await frame();
      // The slow answer's paragraph spans several screens. Measure its last glyph.
      const text = md.lastElementChild.lastChild;
      const range = document.createRange();
      range.setStart(text, text.length - 1);
      range.setEnd(text, text.length);
      const last = range.getBoundingClientRect();
      const box = el.getBoundingClientRect();
      return { readingTop, top: el.scrollTop, visible: last.height > 0 && last.top >= box.top && last.bottom <= box.bottom,
        follow: window.__atBottom, jump: document.body.classList.contains('away-from-bottom') };
    }, { pin, scenario, mode });
    if (mode !== 'scroll to top') assert.ok(result.top > 0, JSON.stringify(result));
    if (readBack) assert.equal(result.top, result.readingTop);
    assert.equal(result.visible, !readBack, JSON.stringify(result));
    assert.equal(result.follow, !readBack);
    assert.equal(result.jump, readBack);
    assert.equal(await page.getByRole('button', { name: 'Jump to the latest' }).count(), Number(readBack));
  });
}
