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

module.exports = { launchBrowser, mountPhone, hitCount };
