const { chromium } = require('playwright');
const { FONT_CSS, STYLESHEETS, LAUNCH, AT_REST_CSS } = require('../../docs/audit');
const states = require('../../docs/gallery-states.json');

function launchBrowser() {
  return chromium.launch(LAUNCH);
}

async function mountPhone(page, state, { width = 402, height = 874, root = 16, theme = 'light' } = {}) {
  if (!Object.hasOwn(states, state) || state.startsWith('desktop-')) {
    throw new Error(`Unknown phone gallery state: ${state}`);
  }

  await page.setViewportSize({ width, height });
  await page.emulateMedia({ colorScheme: theme, reducedMotion: 'no-preference' });
  await page.goto('about:blank');
  await page.setContent(`<!doctype html><html lang="en" style="font-size:${root}px"><head>`
    + `<meta charset="utf-8"></head><body>${states[state]}</body></html>`);

  for (const path of STYLESHEETS) await page.addStyleTag({ path });
  await page.addStyleTag({ content: AT_REST_CSS });
  // The audit font tokens must come last to override the app's font stacks.
  await page.addStyleTag({ content: FONT_CSS });
  await page.evaluate(() => document.fonts.ready);
}

async function watchTranscript(page, chat) {
  const source = require('node:fs').readFileSync(require.resolve('../../src/viewport.rs'), 'utf8');
  const listener = source.match(/const TRANSCRIPT_BOTTOM: &str = r"([\s\S]*?)";/)[1];
  await chat.evaluate(el => { window.__transcript = el; });
  await page.addScriptTag({ content: listener });
  await page.waitForFunction(() => window.__atBottom === true);
}

async function hitCount(locator) {
  if (!await locator.isVisible()) return 0;

  return locator.evaluate((element) => {
    if (!element.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return 0;
    const rect = element.getBoundingClientRect();
    const fractions = [0.15, 0.5, 0.85];
    let count = 0;
    for (const fy of fractions) {
      for (const fx of fractions) {
        const x = rect.left + rect.width * fx;
        const y = rect.top + rect.height * fy;
        if (element.contains(document.elementFromPoint(x, y))) count += 1;
      }
    }
    return count;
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
      app.insertBefore(status, app.querySelector('.toast'));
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

async function showModelChoices(sheet, names, selected) {
  await sheet.evaluate((sheet, { names, selected }) => {
    const rows = names.map((_, i) => `<button class="choice${i === selected ? ' selected' : ''}">
      <span class="choice-main"><span class="choice-name"></span></span>
      ${i === selected ? '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="m5 13 4 4 10-10"></path></svg>' : ''}</button>`);
    sheet.innerHTML = `<div class="sheet-head"><button class="icon-btn back" title="Back"></button>
      <h2>Model</h2></div><div class="choice-list">${rows.join('')}</div>
      ${names.length > 8 ? '<div class="sheet-search"><svg class="icon" aria-hidden="true"></svg><input class="field" placeholder="Search"></div>' : ''}`;
    sheet.querySelectorAll('.choice-name').forEach((el, i) => { el.textContent = names[i]; });
    sheet.querySelector('.back').append(document.querySelector('.topbar .back svg').cloneNode(true));
  }, { names, selected });
}

module.exports = { launchBrowser, mountPhone, watchTranscript, hitCount, showNotice, showModelChoices };
