// Synthetic states missing from the captured gallery. Run with node --test.
const assert = require('node:assert/strict');
const { test } = require('node:test');
const fs = require('node:fs');
const path = require('node:path');
const { launchBrowser, mountPhone, hitCount, showNotice } = require('./phone-fixture');
const gallery = require('../../docs/gallery-states.json');
const { FONT_CSS, STYLESHEETS, AT_REST_CSS } = require('../../docs/audit');

const small = { width: 320, height: 568, root: 53 };
const common = { width: 402, height: 874, root: 16 };

function icon(path) {
  return `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="${path}"></path></svg>`;
}

// ChatCompose and RestoreUnsentMessage in views/chat.rs, AttachTray and
// attachment_list in views/attach.rs. A refusal previews files before Restore.
async function refused(page, { toast = false, long = false } = {}) {
  const name = long ? 'Quarterly-notes-for-the-architecture-review-and-retrospective.txt' : 'notes.txt';
  const file = `<span class="attach-icon">${icon('M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7zM14 3v4h4M9 13h6M9 17h4')}</span>`;
  const meta = `<span class="attach-name">${name}</span><span class="attach-size">28 B</span>`;
  const chip = `<div class="attach-chip" role="listitem">${file}<span class="attach-meta">${meta}</span>
    <button class="attach-remove" title="Remove ${name}" aria-label="Remove ${name}">${icon('M6 6l12 12M18 6 6 18')}</button></div>`;
  const count = long ? 6 : 1;
  const reason = long ? 'The file could not be read in the current session. Review the attachment and try again.' : 'refused';
  await page.evaluate(({ composer, message }) => {
    document.querySelector('#chat-scroll').insertAdjacentHTML('beforeend', message);
    document.querySelector('footer.composer').insertAdjacentHTML('afterbegin', composer);
  }, {
    composer: `<button class="btn">Restore unsent message</button>
      <div class="attach-tray" role="list" aria-label="Attachments">${chip.repeat(count)}</div>`,
    message: `<div class="bubble user"><div class="attach-list">${`<span class="attach-file">${file}${meta}</span>`.repeat(count)}</div>
      <div class="bubble-text">refuse this file</div></div><p class="error-box warn">Message refused.</p>`,
  });
  if (toast) await showNotice(page, `Prompt failed: ${reason} — its attachments are back in the composer`);
}

// SessionSettingsSheet drills into Model inside the same sheet.
async function openModels(page) {
  const models = ['Claude Opus 5', 'Claude Sonnet 5', 'GPT-5.2', 'Qwen3 Coder 480B'];
  const rows = models.map((model, i) => `<button class="choice${i === 1 ? ' selected' : ''}">
    <span class="choice-main"><span class="choice-name">${model}</span></span>
    ${i === 1 ? icon('m5 13 4 4 10-10') : ''}</button>`);
  await page.locator('.composer').evaluate((footer, rows) => {
    footer.insertAdjacentHTML('afterend', `<div class="modal-backdrop"><div class="modal sheet">
      <div class="sheet-head"><button class="icon-btn back" title="Back"></button><h2>Model</h2></div>
      <div class="choice-list">${rows}</div></div></div>`);
    document.querySelector('.sheet-head .back').append(document.querySelector('.topbar .back svg').cloneNode(true));
  }, rows.join(''));
}

async function interrupted(page) {
  await page.evaluate(code => {
    const source = new DOMParser().parseFromString(code, 'text/html');
    const card = source.querySelector('.tool.status-completed').outerHTML;
    const chat = document.querySelector('#chat-scroll');
    chat.insertAdjacentHTML('beforeend', `<details class="tool-run"><summary>Used 2 tools</summary>${card}${card}</details>
      <div class="error-box warn"><div class="lost-ask">Review project files was waiting on your answer when the connection dropped. Review the chat before trying again.
        <button class="btn small secondary">Dismiss</button></div></div>`);
  }, gallery['code-chat']);
}

// scrollIntoView can move even an overflow:hidden ancestor. Check real
// scrollports too, and reject any movement of the pinned app itself.
async function scrollEnds(container) {
  const positions = await container.evaluate(el => {
    const style = getComputedStyle(el);
    el.scrollTop = el.scrollHeight;
    const end = el.scrollTop;
    el.scrollTop = 0;
    return { overflow: style.overflowY, start: el.scrollTop, end, range: el.scrollHeight - el.clientHeight };
  });
  assert.match(positions.overflow, /^(auto|scroll)$/);
  assert.equal(positions.start, 0);
  assert.ok(positions.end > 0 && Math.abs(positions.end - positions.range) < 1, String(container));
}

async function fits(page) {
  const metrics = await page.locator('.app').evaluate(app => [app.scrollHeight, app.clientHeight, app.scrollTop]);
  assert.deepEqual(metrics, [page.viewportSize().height, page.viewportSize().height, 0], 'app height and offset');
}

async function reachable(control) {
  await control.evaluate(el => el.scrollIntoView({ block: 'center', inline: 'center' }));
  assert.equal(await hitCount(control), 9, `${control} must receive all nine taps after scrolling`);
}

async function readBack(page) {
  const source = fs.readFileSync(path.join(__dirname, '../../src/viewport.rs'), 'utf8');
  const listener = source.match(/const TRANSCRIPT_BOTTOM: &str = r"([\s\S]*?)";/)[1];
  await page.evaluate(() => {
    const chat = document.querySelector('#chat-scroll');
    chat.insertAdjacentHTML('afterbegin', chat.querySelector('.assistant').outerHTML.repeat(24));
    window.__transcript = chat;
  });
  await page.addScriptTag({ content: listener });
  await page.evaluate(() => { window.__transcript.scrollTop = window.__transcript.scrollHeight; });
  await page.waitForFunction(() => window.__atBottom === true);
  await page.evaluate(() => { window.__transcript.scrollTop = 0; });
  await page.waitForSelector('body.away-from-bottom');
}

// A scrollTop at the bottom tells us nothing about how much of the last
// line made it past the scrim. Measure its painted text and hit-test it.
async function pinnedLine(page) {
  await page.evaluate(() => { window.__transcript.scrollTop = window.__transcript.scrollHeight; });
  await page.waitForFunction(() => window.__atBottom === true);
  const line = await page.locator('#chat-scroll > .error-box:last-child').evaluate(message => {
    const app = document.querySelector('.app');
    const chat = message.parentElement.getBoundingClientRect();
    const scrim = parseFloat(getComputedStyle(app, '::before').height);
    const range = document.createRange();
    range.selectNodeContents(message);
    const last = Array.from(range.getClientRects()).at(-1);
    const hit = document.elementFromPoint(last.x + last.width / 2, last.y + last.height / 2);
    return {
      top: last.top, bottom: last.bottom,
      visibleTop: Math.max(chat.top, app.getBoundingClientRect().top + scrim),
      visibleBottom: chat.bottom, hit: message.contains(hit),
    };
  });
  assert.ok(line.hit && line.top >= line.visibleTop - 1 && line.bottom <= line.visibleBottom + 1,
    `last line must clear the scrim and stay in the transcript: ${JSON.stringify(line)}`);
}

for (const theme of ['light', 'dark']) {
  test(`chat recovery in ${theme}`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    await t.test('desktop refusal leaves the tray and composer unobstructed', async () => {
      await page.setViewportSize({ width: 480, height: 560 });
      await page.emulateMedia({ colorScheme: theme });
      await page.setContent(`<!doctype html><body>${gallery['desktop-chat']}</body>`);
      await page.locator('.shell').evaluate(el => { el.dataset.nav = 'closed'; });
      const desktop = path.join(__dirname, '../../assets/desktop');
      const sheets = fs.readdirSync(desktop).filter(file => file.endsWith('.css')).sort();
      for (const file of STYLESHEETS) await page.addStyleTag({ path: file });
      for (const file of sheets) await page.addStyleTag({ path: path.join(desktop, file) });
      await page.addStyleTag({ path: path.join(desktop, '../platform/macos.css') });
      await page.addStyleTag({ content: AT_REST_CSS + FONT_CSS });
      await refused(page, { toast: true });
      await page.evaluate(() => document.fonts.ready);
      const toast = await page.locator('.toast').boundingBox();
      const composer = await page.locator('.composer').boundingBox();
      assert.ok(toast.y >= composer.y + composer.height || toast.y + toast.height <= composer.y);
      for (const selector of ['.toast', '.composer > .btn', '.input', '.send']) {
        assert.equal(await hitCount(page.locator(selector)), 9, selector);
      }
      // The bottom-right sample can land outside the circular remove button.
      assert.ok(await hitCount(page.locator('.attach-remove')) >= 8);
      await fits(page);
    });

    for (const [height, safe, toast] of [
      [280, 62, true], [320, 20, true], [320, 20, false], [320, 62, true], [450, 62, false],
    ]) {
      await t.test(`keyboard at ${height}px with ${safe}px safe top and toast ${toast}`, async () => {
        await mountPhone(page, 'chat', { ...small, theme });
        await refused(page, { toast, long: true });
        await page.evaluate(({ height, safe }) => {
          const style = document.documentElement.style;
          style.setProperty('--vv-height', `${height}px`);
          style.setProperty('--vv-top', '32px');
          style.setProperty('--safe-top', `${safe}px`);
        }, { height, safe });
        await readBack(page);
        const input = page.locator('.input');
        await input.focus();
        const pinned = () => page.locator('.app').evaluate(app =>
          [app.getBoundingClientRect().top, app.clientHeight, app.scrollHeight, app.scrollTop]);
        assert.deepEqual(await pinned(), [32, height, height, 0]);
        const actions = await page.locator('.topbar-actions').boundingBox();
        const jump = await page.locator('.scroll-bottom').boundingBox();
        assert.ok(actions.y + actions.height <= jump.y,
          `header actions end at ${actions.y + actions.height} but Jump starts at ${jump.y}`);
        assert.ok(await input.evaluate(el => el === document.activeElement));
        assert.equal(await hitCount(input), 9);
        assert.equal(await hitCount(page.locator('.scroll-bottom')), 9);
        const heading = await page.locator('.topbar .title').boundingBox();
        assert.ok(heading.height >= small.root, 'the title keeps its line');
        for (const button of await page.locator('.topbar button').all()) {
          assert.equal(await hitCount(button), 9);
        }
        if (toast) {
          await scrollEnds(page.locator('.toast'));
          assert.equal(await hitCount(page.locator('.toast')), 9);
        }
        await scrollEnds(page.locator('.composer'));
        await page.locator('.composer').evaluate(el => { el.scrollTop = el.scrollHeight; });
        assert.equal(await hitCount(page.locator('.send')), 9);
        assert.deepEqual(await pinned(), [32, height, height, 0]);
        await pinnedLine(page);
        assert.deepEqual(await pinned(), [32, height, height, 0]);
      });
    }

    for (const size of [common, small]) {
      const mount = () => mountPhone(page, 'chat', { ...size, theme });
      await t.test(`Remove is clear of the toast at ${size.width}`, async () => {
        await mount();
        await refused(page, { toast: true });
        const message = page.locator('.toast');
        const status = page.getByRole('status').filter({ hasText: 'Prompt failed' });
        assert.equal(await status.count(), 1, 'one live announcement for the refusal');
        const id = await status.getAttribute('id');
        assert.ok(id, 'the visible notice must reference its live status');
        assert.equal(await message.getAttribute('aria-describedby'), id);
        assert.equal(await message.textContent(), await status.textContent());
        if (size === common) assert.equal(await hitCount(page.locator('.attach-remove')), 9);
        await fits(page);
        await reachable(page.locator('.attach-remove'));
        await reachable(page.locator('.composer > .btn'));
        await reachable(page.locator('.input'));
        await reachable(page.locator('.send'));
        await fits(page);
      });

      await t.test(`a full tray and long error leave both ends reachable at ${size.width}`, async () => {
        await mount();
        await refused(page, { toast: true, long: true });
        const scales = await page.evaluate(() => {
          const chat = document.querySelector('#chat-scroll');
          chat.insertAdjacentHTML('afterbegin', chat.querySelector('.assistant').outerHTML.repeat(24));
          document.body.classList.add('away-from-bottom');
          return ['.composer > .btn', '.input', '.toast'].map(selector =>
            parseFloat(getComputedStyle(document.querySelector(selector)).fontSize));
        });
        assert.deepEqual(scales, [0.75 * size.root, 0.875 * size.root, 0.75 * size.root]);
        await scrollEnds(page.locator('#chat-scroll'));
        if (size === small) {
          await scrollEnds(page.locator('.composer'));
          await scrollEnds(page.locator('.toast'));
        }
        const chat = await page.locator('#chat-scroll').boundingBox();
        const header = await page.locator('.topbar').boundingBox();
        assert.ok(chat.y + chat.height >= header.y + header.height + size.root, 'space to read the transcript');
        assert.equal(await hitCount(page.locator('.toast')), 9);
        assert.equal(await hitCount(page.locator('.scroll-bottom')), 9);
        await reachable(page.locator('.composer > .btn'));
        await reachable(page.locator('.attach-remove').last());
        await reachable(page.locator('.attach-remove').first());
        await reachable(page.locator('.input'));
        await reachable(page.locator('.model'));
        await reachable(page.locator('.send'));
        await fits(page);
      });

      for (const picker of [false, true]) {
        await t.test(`refused prompt at ${size.width}, Model sheet ${picker ? 'open' : 'closed'}`, async () => {
          await mount();
          await refused(page);
          if (picker) await openModels(page);
          await fits(page);
          if (picker) {
            await reachable(page.locator('.sheet-head .back'));
            await reachable(page.locator('.choice').last());
            await page.locator('.modal-backdrop').evaluate(el => el.remove());
          }
          await reachable(page.locator('.composer > .btn'));
          await reachable(page.locator('.send'));
          await fits(page);
        });
      }

      await t.test(`Jump clears the tool summary at ${size.width}`, async () => {
        await mount();
        await interrupted(page);
        await page.evaluate(() => {
          const chat = document.querySelector('#chat-scroll');
          chat.insertAdjacentHTML('afterbegin', chat.querySelector('.assistant').outerHTML.repeat(24));
          document.body.classList.add('away-from-bottom');
          const summary = chat.querySelector('.tool-run > summary').getBoundingClientRect();
          chat.scrollTop = summary.bottom - chat.getBoundingClientRect().bottom;
        });
        assert.equal(await hitCount(page.locator('.scroll-bottom')), 9);
        assert.equal(await hitCount(page.locator('.tool-run > summary')), 9);
        await page.evaluate(() => {
          document.body.classList.remove('away-from-bottom');
          const chat = document.querySelector('#chat-scroll');
          chat.scrollTop = chat.scrollHeight;
        });
        assert.equal(await hitCount(page.locator('.lost-ask .btn')), 9);
        await fits(page);
      });
    }
  });
}
