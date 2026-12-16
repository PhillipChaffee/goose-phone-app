// The reference gallery lacks the Goose permission dialog and Code list panel.
// Reuse its shells and the mock servers' synthetic rows without replacing it.
const assert = require('node:assert/strict');
const { test } = require('node:test');
const gallery = require('../../docs/gallery-states.json');
const { launchBrowser, mountPhone, hitCount } = require('./phone-fixture');

const sizes = [[320, 568], [360, 800], [375, 667], [390, 844], [402, 874], [440, 956]];

function phoneTest(name, state, mount, check) {
  test(name, async t => {
    const browser = await launchBrowser();
    t.after(() => browser.close());
    const page = await browser.newPage();
    for (const theme of ['light', 'dark']) {
      await mountPhone(page, state, { theme });
      await mount(page);
      for (const [width, height] of sizes) {
        await page.setViewportSize({ width, height });
        for (const root of [16, 17, 23, 53]) {
          await page.evaluate(async root => {
            document.documentElement.style.fontSize = root + 'px';
            for (const el of document.querySelectorAll('.modal, main.scroll')) el.scrollTop = 0;
            await document.fonts.ready;
          }, root);
          await check(page, root, `${width}×${height} root ${root} ${theme}`);
        }
      }
    }
  });
}

async function permission(page) {
  // PermissionModal is shared. Only the backdrop belongs in the phone shell.
  await page.evaluate(html => {
    const desktop = new DOMParser().parseFromString(html, 'text/html');
    const app = document.querySelector('.app');
    app.insertBefore(desktop.querySelector('.modal-backdrop'), app.querySelector('#toast-status'));
  }, gallery['desktop-chat-confirm']);
}

async function repositories(page) {
  await page.evaluate(() => {
    document.querySelector('.picker h2').textContent = 'Repositories (3)';
    document.querySelector('.modal-session').textContent = "from the brain's allowlist";
    document.querySelector('.picker .hint').remove();
    const choices = document.querySelectorAll('.choice');
    choices[3].remove();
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

phoneTest('Goose permission heading and decisions fit the sheet', 'chat', permission, checkSheet);
phoneTest('Code repository heading and choices fit the sheet', 'code-new-picker', repositories, checkSheet);

async function pendingCodePermission(page) {
  await page.evaluate(() => {
    // The manager orders by last activity. The pending pull precedes the ask.
    const row = document.querySelector('.session-item');
    const waiting = row.cloneNode(true);
    row.querySelector('.session-title').textContent = 'Document the code-agent ports';
    row.querySelector('.session-meta').innerHTML = `
      <span class="chip"><span class="dot on"></span>idle</span>
      <span class="chip"><span class="dot busy"></span>checks running</span>
      <span>personal-ai-setup</span><span>agent/personal-ai-setup-3c7e01</span><span>#126 draft</span>`;
    waiting.querySelector('.session-tile').classList.add('attention');
    waiting.querySelector('.session-title').textContent = "Tighten the composer's chip row";
    waiting.querySelector('.session-age').textContent = '4m';
    waiting.querySelector('.session-meta').innerHTML = `
      <span class="chip"><span class="dot wait"></span>waiting on you</span>
      <span>goose-phone-app</span><span>agent/goose-phone-app-9f2c1a</span>`;
    waiting.querySelector('.session-main').insertAdjacentHTML('beforeend', `
      <div class="session-ask">
        <p class="session-ask-title">Approve or deny Run git push</p>
        <div class="session-ask-actions">
          <button class="btn small danger-outline">Deny</button>
          <button class="btn small primary">Approve</button>
        </div>
      </div>`);
    row.after(waiting);
    // Following rows keep the decision scrollable past the centre.
    for (const [title, age, repo, suffix, pull, checks] of [
      ['Give the sidebar a search box', '2h', 'goose-phone-app', '7b13de', '#118 open', 'passing'],
      ['Add a --no-color flag', '4h', 'goose-phone-app', '7d2440', '#121 open', 'failing'],
      ['Fix the broken anchor links', '1d', 'notes-public', '2d6ba0', '#109 merged', null],
    ]) {
      const next = row.cloneNode(true);
      next.querySelector('.session-title').textContent = title;
      next.querySelector('.session-age').textContent = age;
      next.querySelector('.session-meta').innerHTML = `
        <span class="chip"><span class="dot off"></span>asleep</span>
        ${checks ? `<span class="chip"><span class="dot ${checks === 'passing' ? 'on' : 'err'}"></span>checks ${checks}</span>` : ''}
        <span>${repo}</span><span>agent/${repo}-${suffix}</span><span>${pull}</span>`;
      row.parentElement.append(next);
    }
  });
}

async function showNotice(page, message) {
  await page.evaluate(text => {
    const app = document.querySelector('.app');
    let status = app.querySelector('#toast-status');
    if (!status) {
      status = document.createElement('div');
      status.id = 'toast-status';
      status.setAttribute('role', 'status');
      app.append(status);
    }
    const toast = app.querySelector('.toast') || document.createElement('div');
    status.textContent = text ?? toast.textContent;
    toast.className = 'toast';
    toast.tabIndex = 0;
    toast.setAttribute('aria-describedby', status.id);
    const copy = document.createElement('span');
    copy.setAttribute('aria-hidden', 'true');
    copy.textContent = status.textContent;
    toast.replaceChildren(copy);
    if (!toast.isConnected) app.append(toast);
  }, message);
}

async function dailyStandup(page, saved) {
  await page.evaluate(saved => {
    document.querySelector('.topbar .title').outerHTML = `
      <div class="titlegroup"><h1 class="title ellipsis">Daily standup</h1>
      <span class="subtitle ellipsis">/standup</span></div>`;
    const main = document.querySelector('main');
    main.classList.add('has-fab');
    main.querySelector('.error-box').remove();
    const prose = main.querySelectorAll('.recipe-prose');
    prose[0].firstElementChild.textContent = "Summarises yesterday's commits and the reviews waiting on me.";
    prose[1].remove();
    prose[2].firstElementChild.textContent = 'Summarise what landed on main since yesterday morning, then list the pull requests waiting on me.';
    const facts = main.querySelectorAll('.fact');
    function fact(row, name, value, note) {
      row.querySelector('.setting-name').textContent = name;
      row.querySelector('.setting-value').textContent = value;
      row.querySelector('.setting-note').textContent = note;
    }
    fact(facts[0], 'Model', 'claude-sonnet-4-5', 'anthropic · pinned by the recipe, not by the session.');
    fact(facts[1], 'Max turns', '12', 'The run stops itself after this many agent turns.');
    const schedule = saved ? 'Runs every day at 8:30 AM' : 'Runs every weekday at 8:30 AM';
    main.querySelector('button.setting-row .setting-value').textContent = schedule;
    const play = main.querySelector('button.setting-row svg').cloneNode(true);
    play.innerHTML = '<path d="M8 5.5v13l11-6.5z"></path>';
    main.insertAdjacentHTML('afterend', `<button class="fab">${play.outerHTML}Run</button>`);
  }, saved);
  if (saved) await showNotice(page, 'Runs every day at 8:30 AM');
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

phoneTest('New session leaves Deny and Approve reachable', 'code-list', pendingCodePermission, checkActions);
phoneTest('Run leaves Schedule reachable', 'recipes-detail', page => dailyStandup(page, false), checkActions);
phoneTest('the saved schedule toast leaves Run and Schedule reachable', 'recipes-detail',
  page => dailyStandup(page, true), checkActions);

test('a long recipe error scrolls while Schedule remains available with or without Run', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  for (const runnable of [true, false]) {
    await mountPhone(page, 'recipes-detail', { width: 320, height: 568, root: 53 });
    if (runnable) await dailyStandup(page, false);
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
  assert.equal(await page.locator('.fab').count(), 0);
  await showNotice(page);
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
  await mountPhone(page, 'recipes-detail');
  await dailyStandup(page, true);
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
