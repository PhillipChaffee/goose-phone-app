const assert = require('node:assert/strict');
const { test } = require('node:test');
const gallery = require('../../docs/gallery-states.json');
const { launchBrowser, mountPhone } = require('./phone-fixture');

// The mock server's formatted reply is captured only in the desktop gallery.
async function mountReply(page) {
  await page.evaluate(async html => {
    const desktop = new DOMParser().parseFromString(html, 'text/html');
    const pre = desktop.querySelector('.md pre code.language-bash').parentElement;
    document.querySelector('.bubble.assistant .md').replaceChildren(pre);
    pre.getBoundingClientRect();
    await document.fonts.ready;
  }, gallery['desktop-chat']);
}

async function measure(page, extraLines = '') {
  return page.locator('.md pre').evaluate((pre, extraLines) => {
    const code = pre.querySelector('code');
    if (extraLines) code.textContent += extraLines;
    pre.scrollLeft = 0;
    const start = code.getBoundingClientRect();
    const box = pre.getBoundingClientRect();
    const style = getComputedStyle(pre);
    pre.scrollLeft = pre.scrollWidth;
    return {
      axes: [style.overflowX, style.overflowY],
      spill: [document.documentElement, document.querySelector('.app'), document.querySelector('#chat-scroll')]
        .some(el => el.scrollWidth > el.clientWidth),
      startVisible: start.left >= box.left,
      beyondViewport: start.right > innerWidth,
      moved: pre.scrollLeft > 0,
      endVisible: code.getBoundingClientRect().right <= box.right && box.right <= innerWidth,
      clipped: pre.scrollHeight > pre.clientHeight || start.top < box.top || start.bottom > box.bottom,
      lines: new Set([...code.getClientRects()].map(rect => rect.top)).size,
    };
  }, extraLines);
}

test('long Bash lines scroll horizontally inside the reply while the transcript owns vertical scrolling', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  for (const state of ['chat-menu', 'chat-picker']) {
    for (const theme of ['light', 'dark']) {
      for (const [width, height, root] of [[320, 568, 23], [320, 568, 53], [360, 800, 53], [375, 667, 53], [440, 956, 16]]) {
        await mountPhone(page, state, { width, height, root, theme });
        await mountReply(page);
        const cell = [state, theme, width, root].join(' ');
        const expected = {
          axes: ['auto', 'hidden'], spill: false, startVisible: true,
          beyondViewport: root !== 16, moved: root !== 16, endVisible: true,
          clipped: false, lines: 1,
        };
        assert.deepEqual(await measure(page), expected, cell);
        assert.deepEqual(await measure(page, 'pwd\nls\n'), { ...expected, lines: 3 }, cell);
      }
    }
  }
});
