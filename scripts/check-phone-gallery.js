// Inspect a fresh, unmerged phone capture before replacing the shared gallery.
const fs = require('node:fs');
const { launchBrowser } = require('./tests/phone-fixture');

function inspectPhoneGallery({ original, states }) {
  const keys = Object.keys(original).filter(key => !key.startsWith('desktop-'));
  const missing = keys.filter(key => !Object.hasOwn(states, key)).sort();
  const added = Object.keys(states).filter(key => !keys.includes(key)).sort();
  let reply = false;
  let permission = false;
  for (const [key, html] of Object.entries(states)) {
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const app = doc.querySelector('body > .app:only-child');
    if (key.startsWith('desktop-') || !app || app.querySelector('.shell')) {
      throw new Error(`Expected phone markup for ${key}`);
    }
    if (!/^chat(?:-|$)/.test(key) || !app.querySelector('#chat-scroll')) continue;
    const code = app.querySelector('#chat-scroll .bubble.assistant .md pre code.language-bash');
    if (code?.textContent.trim() === 'uname -a  # the command I ran') reply = true;
    const modal = app.querySelector('.modal-backdrop .modal');
    if (modal?.querySelector('h2')?.textContent.trim() !== 'Permission request') continue;
    const choices = [...modal.querySelectorAll('.modal-actions button')].map(b => b.textContent.trim());
    const expected = ['Always allow', 'Allow once', 'Reject', 'Always reject'];
    if (expected.every(label => choices.includes(label))) permission = true;
  }
  return { added, missing, reply, permission };
}

async function main(previous, capture) {
  if (!previous || !capture) throw new Error('Usage: node scripts/check-phone-gallery.js ORIGINAL.json PHONE.json');
  const read = file => JSON.parse(fs.readFileSync(file, 'utf8'));
  const original = read(previous);
  const states = read(capture);
  if (Object.keys(original).filter(key => !key.startsWith('desktop-')).length < 49) {
    throw new Error('Incomplete original phone inventory');
  }
  const browser = await launchBrowser();
  try {
    const page = await browser.newPage();
    const report = await page.evaluate(inspectPhoneGallery, { original, states });
    console.log(JSON.stringify(report, null, 2));
    if (report.missing.length || !report.reply || !report.permission) process.exitCode = 1;
  } finally {
    await browser.close();
  }
}

module.exports = { inspectPhoneGallery };
if (require.main === module) main(...process.argv.slice(2)).catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
