const assert = require('node:assert/strict');
const { test } = require('node:test');
const gallery = require('../../docs/gallery-states.json');
const { launchBrowser, mountPhone, hitCount, showNotice } = require('./phone-fixture');

const mode = process.env.MOBILE_LAYOUT_MODE ?? 'routine';
assert.ok(['full', 'routine'].includes(mode), 'MOBILE_LAYOUT_MODE must be full or routine');
const sizes = [[320, 568], [360, 800], [375, 667], [390, 844], [402, 874], [440, 956]];
const full = sizes.flatMap(([width, height]) => [16, 17, 23, 53].map(root => [width, height, root]));
const routine = {
  light: [[402, 874, 16], [360, 800, 53], [320, 568, 16]],
  dark: [[320, 568, 53]],
};

function phoneTest(name, state, mount, check) {
  test(name, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    let checked = 0;
    for (const theme of ['light', 'dark']) {
      await mountPhone(page, state, { theme });
      if (mount) await mount(page);
      for (const [width, height, root] of mode === 'full' ? full : routine[theme]) {
        await page.setViewportSize({ width, height });
        await page.evaluate(async root => {
          document.documentElement.style.fontSize = root + 'px';
          for (const el of document.querySelectorAll('.modal, main.scroll')) el.scrollTop = 0;
          await document.fonts.ready;
        }, root);
        await check(page, root, `${width}×${height} root ${root} ${theme}`);
        checked++;
      }
    }
    t.diagnostic(`${mode} layout: ${checked} cells checked`);
  });
}

async function permission(page) {
  // Only the cross-screen focus case needs to place the captured dialog over a recipe.
  await page.evaluate(html => {
    const capture = new DOMParser().parseFromString(html, 'text/html');
    const app = document.querySelector('.app');
    app.insertBefore(capture.querySelector('.modal-backdrop'), app.querySelector('#toast-status'));
  }, gallery['chat-confirm']);
}

async function repositories(page) {
  await page.evaluate(() => {
    document.querySelector('.picker h2').textContent = 'Repositories (3)';
    document.querySelector('.modal-session').textContent = "from the brain's allowlist";
    const choices = document.querySelectorAll('.choice');
    if (choices.length !== 3) throw new Error('Expected three picker options');
    choices[0].classList.add('selected');
    const check = document.querySelector('.back svg').cloneNode(true);
    check.innerHTML = '<path d="m5 13 4 4 10-10"></path>';
    choices[0].append(check);
    ['goose-phone-app', 'personal-ai-setup', 'notes-public'].forEach((name, i) => {
      choices[i].querySelector('.choice-name').textContent = name;
    });
    choices[2].querySelector('.choice-main').insertAdjacentHTML('beforeend',
      '<span class="choice-note">public throwaway</span>');
  });
}

async function checkSheet(page, root, cell) {
  const heading = page.locator('.modal h2');
  const metrics = await heading.evaluate(el => ({
    size: parseFloat(getComputedStyle(el).fontSize),
    spill: el.scrollWidth - el.clientWidth,
    clipped: el.scrollHeight - el.clientHeight,
  }));
  assert.ok(metrics.size >= root * 1.125, cell);
  assert.ok(metrics.spill <= 1 && metrics.clipped <= 1, `${cell} heading ${JSON.stringify(metrics)}`);
  assert.equal(await hitCount(heading), 9, `${cell} heading`);
  const actions = await page.locator('.modal button, .modal summary').all();
  assert.ok(actions.length >= 3, cell);
  for (const action of actions) {
    await action.evaluate(el => el.scrollIntoView({ block: 'center' }));
    assert.equal(await hitCount(action), 9, `${cell} ${await action.textContent()}`);
  }
}

phoneTest('Goose permission heading and decisions fit the sheet', 'chat-confirm', async page => {
  assert.deepEqual(await page.locator('.modal-actions button').allTextContents(),
    ['Always allow', 'Allow once', 'Reject', 'Always reject']);
}, checkSheet);
phoneTest('Code repository heading and choices fit the sheet', 'code-new-picker', repositories, checkSheet);

// A parameterized recipe cannot run on the phone. Exercise the same detail
// layout without the action or the space reserved for it.
async function withoutRun(page) {
  await page.evaluate(() => {
    document.querySelector('.fab').remove();
    document.querySelector('main.scroll').classList.remove('has-fab');
  });
}

async function checkActions(page, root, cell) {
  const scroller = page.locator('main.scroll');
  const clipped = await page.evaluate(root => {
    const app = document.querySelector('.app');
    if (app.scrollHeight > app.clientHeight + 1) return 'app';
    for (const el of app.querySelectorAll('.fab, .toast, .session-ask-actions button, button.setting-row')) {
      const rem = el.matches('.fab, .setting-row') ? 0.875 : 0.75;
      if (parseFloat(getComputedStyle(el).fontSize) < root * rem ||
          el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1) {
        return el.textContent;
      }
    }
  }, root);
  assert.equal(clipped, undefined, `${cell} clipped or reduced text: ${clipped}`);
  const actions = await scroller.locator('.session-ask-actions button, button.setting-row').all();
  assert.equal(actions.length, await page.locator('.session-list').count() ? 2 : 1, cell);
  const fab = page.locator('.fab');
  assert.equal(await hitCount(fab), 9, `${cell} floating action`);
  for (const toast of await page.locator('.toast').all()) {
    assert.equal(await hitCount(toast), 9, `${cell} toast`);
  }

  for (const action of actions) {
    const label = await action.textContent();
    for (const position of ['rest', 'center', 'end']) {
      const visible = await action.evaluate((el, position) => {
        const main = el.closest('main');
        if (position === 'rest') main.scrollTop = 0;
        else el.scrollIntoView({ block: position });
        const box = el.getBoundingClientRect();
        return box.top >= document.querySelector('.topbar').getBoundingClientRect().bottom
          && box.bottom <= main.getBoundingClientRect().bottom + 1;
      }, position);
      if (position === 'rest' && !visible) continue;
      assert.ok(visible, `${cell} ${position} cannot reach ${label}`);
      assert.equal(await hitCount(action), 9, `${cell} ${position} ${label}`);
    }
  }
}

phoneTest('New session leaves Deny and Approve reachable', 'code-list-ask', async page => {
  assert.deepEqual(await page.locator('.session-ask-actions button').allTextContents(), ['Deny', 'Approve']);
}, checkActions);
phoneTest('Run leaves Schedule reachable', 'recipes-detail', null, checkActions);
phoneTest('the saved schedule toast leaves Run and Schedule reachable', 'recipes-detail-toast',
  async page => {
    assert.equal(await page.locator('.toast').textContent(),
      await page.locator('button.setting-row .setting-value').textContent());
  }, checkActions);

test('a long recipe error scrolls while Schedule remains available with or without Run', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  for (const runnable of [true, false]) {
    await mountPhone(page, 'recipes-detail', { width: 320, height: 568, root: 53 });
    if (!runnable) await withoutRun(page);
    await showNotice(page, 'Schedule not saved: The connection to the server was interrupted.');
    if (runnable) assert.equal(await hitCount(page.locator('.fab')), 9, 'Run');
    else assert.equal(await page.locator('.fab').count(), 0);
    assert.equal(await hitCount(page.locator('.toast')), 9, 'recipe error');
    await readErrorWithKeyboard(page);
    const row = page.locator('button.setting-row');
    await row.evaluate(el => el.scrollIntoView({ block: 'center' }));
    assert.equal(await hitCount(row), 9, 'Schedule');
  }
});

// The Rust mount checks the status and focus attributes and the actual timer.
// In Chromium, require the same element to be reachable via sequential focus.
async function readErrorWithKeyboard(page) {
  const toast = page.locator('.toast');
  assert.ok(await toast.evaluate(el => el.scrollHeight > el.clientHeight && el.scrollTop === 0));
  await page.keyboard.press('Shift+Tab');
  assert.ok(await toast.evaluate(el => document.activeElement === el), 'Tab reaches the message');
  await page.keyboard.press('End');
  await page.waitForFunction(() => {
    const el = document.activeElement;
    return el.matches('.toast') && el.scrollTop + el.clientHeight >= el.scrollHeight - 1;
  });
  await page.keyboard.press('Tab');
  assert.ok(await toast.evaluate(el => document.activeElement !== el), 'Tab leaves the message');
}

test('a recipe without Run leaves Back and the full failure message reachable', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  await mountPhone(page, 'recipes-detail-toast', { width: 320, height: 568, root: 53 });
  await withoutRun(page);
  assert.equal(await page.locator('.fab').count(), 0);
  await showNotice(page, 'Schedule not saved: Scheduler: Scheduled recipe execution is not enabled');
  assert.equal(await page.locator('#toast-status + .toast').count(), 1, 'status precedes the captured notice');
  assert.equal(await hitCount(page.locator('.back')), 9, 'Back');
  assert.equal(await hitCount(page.locator('.toast')), 9, 'recipe error');
  await readErrorWithKeyboard(page);
});

// A status in the DOM can still be missing from the platform accessibility
// tree. Inspect the exposed node, its live property and the actual message.
async function assertAnnouncement(page, message) {
  const session = await page.context().newCDPSession(page);
  const { nodes } = await session.send('Accessibility.getFullAXTree');
  await session.detach();
  const live = nodes.filter(node => !node.ignored && node.role.value === 'status');
  assert.equal(live.length, 1, 'one accessible status');
  assert.ok(live[0].properties.some(p => p.name === 'live' && p.value.value === 'polite'));
  const copies = nodes.filter(node => !node.ignored &&
    node.role.value === 'StaticText' && node.name.value === message);
  assert.equal(copies.length, 1, message);
  assert.equal(copies[0].parentId, live[0].nodeId, 'the message belongs to the live status');
}

test('a permission sheet keeps keyboard focus off the recipe notice underneath', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  await mountPhone(page, 'recipes-detail-toast');
  const toast = page.locator('.toast');
  await permission(page);
  await showNotice(page, 'Schedule not saved');
  await assertAnnouncement(page, 'Schedule not saved');
  await page.getByRole('button', { name: 'Always reject' }).focus();
  await page.keyboard.press('Tab');
  assert.ok(await toast.evaluate(el => document.activeElement !== el), 'Tab skips the covered notice');

  await page.locator('.modal-backdrop').evaluate(el => el.remove());
  await assertAnnouncement(page, 'Schedule not saved');
  await toast.focus();
  assert.ok(await toast.evaluate(el => document.activeElement === el), 'the notice is reachable after close');
  await toast.evaluate(el => {
    el.addEventListener('focusout', () => { el.dataset.blurred = 'true'; }, { once: true });
  });
  await permission(page);
  // The production dismissal timer depends on focusout when a modal arrives mid-read.
  await page.locator('.toast[data-blurred="true"]').waitFor({ state: 'attached', timeout: 5000 });
  assert.ok(await toast.evaluate(el => document.activeElement !== el), 'opening a sheet releases focus');
});

test('Tab from the last drawer item skips a notice behind the drawer', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  await mountPhone(page, 'chats-drawer');
  await showNotice(page, 'Rename failed');
  await assertAnnouncement(page, 'Rename failed');
  await page.locator('.drawer.open').getByRole('button', { name: 'Settings' }).focus();
  await page.keyboard.press('Tab');
  assert.ok(await page.locator('.toast').evaluate(el => document.activeElement !== el));
});

// Both uncertain creation outcomes keep the draft on the new session form.
// The list replaces Refresh sessions only after the manager responds.
for (const [stage, message, controls] of [
  ['refresh', 'Creation uncertain. Refresh the session list before trying again.',
    ['main[aria-label="New code session"] textarea', '.composer .btn']],
  ['listed', 'Creation uncertain. Check the session list before starting another session.',
    ['main[aria-label="New code session"] textarea', '.composer .hint', '.send']],
  ['workspace', 'Preparing workspace for goose-phone-app…',
    ['.input', '.scroll-bottom', '.send']],
]) {
  test(`Code ${stage} notice leaves the draft and controls reachable`, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    const state = stage === 'workspace' ? 'code-chat' : 'code-new-toast';
    const cases = ['light', 'dark'].flatMap(theme => stage === 'listed'
      ? [{ theme, empty: false }, { theme, empty: true }] : [{ theme, empty: false }]);
    for (const { theme, empty } of cases) {
      await mountPhone(page, state, { theme });
      await page.evaluate(stage => {
        if (stage === 'workspace') {
          document.body.classList.add('away-from-bottom');
          return;
        }
        // DOM captures omit the current textarea value.
        document.querySelector('main[aria-label="New code session"] textarea').value = 'Rotate the certificate';
        if (stage === 'refresh') {
          document.querySelector('.send').disabled = true;
          document.querySelector('.composer .hint').outerHTML =
            '<button class="btn secondary">Refresh sessions</button>';
        }
      }, stage);
      if (stage === 'listed') {
        assert.equal(await page.locator('.toast').textContent(), message);
        const list = page.locator('.composer .hint');
        assert.ok(await list.locator('strong').count() > 0);
        if (empty) await list.evaluate(el => {
          el.querySelectorAll('div').forEach(row => row.remove());
          el.insertAdjacentHTML('beforeend', '<p>No sessions found.</p>');
        });
      } else {
        await showNotice(page, message);
      }
      for (const [width, height, root] of [[402, 874, 17], [360, 800, 16], [320, 568, 23], [320, 568, 53]]) {
        await page.setViewportSize({ width, height });
        await page.evaluate(root => { document.documentElement.style.fontSize = root + 'px'; }, root);
        const cell = `${width}×${height} root ${root} ${theme}${empty ? " empty" : ""}`;
        const toast = page.locator('.toast');
        const box = await toast.boundingBox();
        assert.ok(box.y >= 0 && box.y + box.height <= height, `${cell} clipped notice`);
        assert.equal(await hitCount(toast), 9, `${cell} notice`);
        assert.ok(await page.locator('#toast-status').evaluate(el => el.scrollHeight <= el.clientHeight),
          `${cell} status overflow`);
        assert.ok(await toast.evaluate(el => {
          el.scrollTop = el.scrollHeight;
          const readable = el.scrollWidth <= el.clientWidth && el.scrollTop + el.clientHeight >= el.scrollHeight - 1;
          el.scrollTop = 0;
          return readable;
        }), `${cell} notice text is clipped`);
        for (const selector of controls) {
          const control = page.locator(selector);
          assert.equal(await hitCount(control), 9, `${cell} ${selector}`);
          const target = await control.boundingBox();
          assert.ok(box.y + box.height <= target.y || target.y + target.height <= box.y
            || box.x + box.width <= target.x || target.x + target.width <= box.x,
            `${cell} notice overlaps ${selector}`);
        }
      }
    }
  });
}
