// Compare the same captures under two cascades. Usage from the repository root:
// node scripts/compare-phone-styles.js c6c56d5 [path/to/phone-gallery.json]
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');
const { AT_REST_CSS, FONT_CSS, LAUNCH, STYLESHEETS } = require('../docs/audit');

const root = path.resolve(__dirname, '..');
const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });

// The reference audit links shared.css first and the feature files in
// filename order. Keep its input list independent of the checkout.
function referenceStyles(revision) {
  const features = git('ls-tree', '--name-only', revision, 'assets/features/')
    .split('\n').filter(file => file.endsWith('.css')).sort();
  if (!features.length) throw new Error('Missing reference feature stylesheets');
  return ['assets/shared.css', ...features].map(file => git('show', revision + ':' + file));
}

async function compareFrames(body) {
  const frames = [...document.querySelectorAll('iframe')];
  const documents = frames.map(frame => frame.contentDocument);
  for (const doc of documents) {
    doc.body.innerHTML = body;
    doc.body.getBoundingClientRect();
  }
  await Promise.all(documents.map(doc => doc.fonts.ready));
  const [left, right] = documents.map(doc => [...doc.querySelectorAll('html, body, body *')]);
  if (left.length !== right.length) throw new Error('DOMs differ');
  const samples = [];
  let differences = 0;
  let styles = 0;
  for (const [index, el] of left.entries()) {
    const pseudos = [null, '::before', '::after'];
    if (el.matches('input, textarea')) pseudos.push('::placeholder');
    if (el.matches('summary')) pseudos.push('::-webkit-details-marker');
    if (el.matches('li, summary')) pseudos.push('::marker');
    if (el.matches('html, body') || [el, right[index]].some(node => {
      const cs = node.ownerDocument.defaultView.getComputedStyle(node);
      return /auto|scroll/.test(cs.overflow);
    })) pseudos.push('::-webkit-scrollbar', '::-webkit-scrollbar-track', '::-webkit-scrollbar-thumb');
    for (const pseudo of pseudos) {
      const a = frames[0].contentWindow.getComputedStyle(el, pseudo);
      const b = frames[1].contentWindow.getComputedStyle(right[index], pseudo);
      styles++;
      for (const property of new Set([...a, ...b])) {
        const before = a.getPropertyValue(property);
        const after = b.getPropertyValue(property);
        if (before === after) continue;
        differences++;
        if (samples.length < 5) samples.push({ index, tag: el.localName, pseudo, property, before, after });
      }
    }
  }
  return { elements: left.length, styles, differences, samples };
}

async function main(reference, gallery = path.join(root, 'docs/gallery-states.json')) {
  if (!reference || !/^[a-f0-9]{7,40}$/.test(reference)) throw new Error('Pass a reference commit SHA');
  const revision = git('rev-parse', '--verify', reference + '^{commit}').trim();
  const states = Object.entries(JSON.parse(fs.readFileSync(gallery, 'utf8')));
  const original = JSON.parse(git('show', revision + ':docs/gallery-states.json'));
  const missing = Object.keys(original).filter(key => !key.startsWith('desktop-')
    && !states.some(([name]) => name === key));
  if (!states.length || missing.length) throw new Error('Missing phone states: ' + missing.join(', '));
  for (const [key, body] of states) {
    if (key.startsWith('desktop-') || !body.includes('class="drawer-brand"')) {
      throw new Error('Expected phone capture: ' + key);
    }
  }
  const cascades = [referenceStyles(revision), STYLESHEETS.map(file => fs.readFileSync(file, 'utf8'))];
  const browser = await chromium.launch(LAUNCH);
  const totals = { revision, states: states.length, themes: ['light', 'dark'], width: 402, height: 874,
    elements: 0, styles: 0, differences: 0 };
  try {
    const page = await browser.newPage({ viewport: { width: 804, height: 874 } });
    await page.route('**/*', route => route.abort());
    await page.setContent('<!doctype html><body style="margin:0"></body>');
    // Both frames use identical pinned fonts and disabled animations. The
    // sandbox allows DOM inspection but prevents captured scripts running.
    await page.evaluate(({ cascades, fonts, rest }) => Promise.all(cascades.map(sheets => {
      const frame = document.createElement('iframe');
      frame.width = 402;
      frame.height = 874;
      frame.style.border = 'none';
      frame.sandbox = 'allow-same-origin';
      const loaded = new Promise(resolve => { frame.onload = () => resolve(); });
      frame.srcdoc = '<!doctype html><html lang="en"><head>'
        + [...sheets, rest, fonts].map(css => '<style>' + css + '</style>').join('')
        + '</head><body></body></html>';
      document.body.append(frame);
      return loaded;
    })), { cascades, fonts: FONT_CSS, rest: AT_REST_CSS });
    for (const theme of totals.themes) {
      await page.emulateMedia({ colorScheme: theme });
      for (const [key, body] of states) {
        const diff = await page.evaluate(compareFrames, body);
        for (const field of ['elements', 'styles', 'differences']) totals[field] += diff[field];
        if (diff.differences) console.error(JSON.stringify({ theme, key, ...diff }));
      }
    }
    console.log(JSON.stringify(totals));
    if (totals.differences) process.exitCode = 1;
  } finally {
    await browser.close();
  }
}

main(...process.argv.slice(2)).catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
