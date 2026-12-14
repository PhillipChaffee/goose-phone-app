// Exercise the shipped picker with File, Image and canvas in Chromium.
// Run with the same Playwright installation as docs/audit.js.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { test } = require('node:test');
const { chromium } = require('playwright');

function picker() {
  const source = fs.readFileSync(path.join(__dirname, '../../src/attach.rs'), 'utf8');
  const script = source.match(/const PICK_FILES: &str = r#"([\s\S]*?)"#;/)[1];
  return script.replace(/__(\w+)__/g, (_, name) => {
    const number = source.match(new RegExp('const ' + name + ': \\w+ = ([0-9_]+);'))[1];
    return number.replaceAll('_', '');
  });
}

async function mountedPicker(t) {
  const browser = await chromium.launch();
  t.after(() => browser.close());
  const page = await browser.newPage();
  await page.setContent('<button class="attach" value="scope" data-attach="code" data-conversation="notes">Attach</button>');
  await page.addScriptTag({ content: picker() });
  await page.evaluate(() => {
    const input = document.querySelector('input[type=file]');
    input.click = () => {};
    window.pick = files => new Promise(resolve => {
      window.dioxus = { send(raw) {
        const message = JSON.parse(raw);
        if (message.files) resolve(message);
      }};
      const chosen = new DataTransfer();
      for (const file of files) chosen.items.add(file);
      document.querySelector('.attach').click();
      input.files = chosen.files;
      input.dispatchEvent(new Event('change'));
    });
  });
  return page;
}

test('the picker downscales and retries while preserving valid files', { timeout: 30000 }, async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    async function file(name, type, width, height, color) {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      const context = canvas.getContext('2d');
      context.fillStyle = color;
      context.fillRect(0, 0, width, height);
      const blob = await new Promise(resolve => canvas.toBlob(resolve, type));
      return new File([blob], name, { type });
    }

    const filesToPick = [
      await file('photo.jpg', 'image/jpeg', 2560, 1280, 'red'),
      new File(['zip'], 'media.zip', { type: 'application/zip' }),
      await file('screen.png', 'image/png', 1280, 2560, 'blue'),
    ];

    // A real 1280px JPEG rarely exceeds the cap. Force only the screenshot's
    // first encoding over by one byte, leaving the retry and decoding real.
    const encode = HTMLCanvasElement.prototype.toDataURL;
    let forced = 0;
    HTMLCanvasElement.prototype.toDataURL = function (...args) {
      if (this.height === 1280 && this.width === 640) {
        forced++;
        return 'data:image/jpeg;base64,' + btoa('x'.repeat(4_000_001));
      }
      return encode.apply(this, args);
    };

    const { target, conversation, owner, files, rejected } = await window.pick(filesToPick);

    async function inspect(data) {
      const image = new Image();
      image.src = 'data:image/jpeg;base64,' + data;
      await image.decode();
      const context = document.createElement('canvas').getContext('2d');
      context.drawImage(image, 0, 0);
      const [r, g, b] = context.getImageData(0, 0, 1, 1).data;
      // Quantize away JPEG rounding while checking for swapped or blank images.
      const color = [r, g, b].map(channel => Number(channel > 128)).join('');
      return [image.naturalWidth, image.naturalHeight, color];
    }
    const images = await Promise.all(files.map(async ({ name, mime, data, thumb }) => ({
      name, mime, full: await inspect(data), thumb: await inspect(thumb)
    })));
    return { target, conversation, owner, forced, images, rejected };
  });
  assert.deepEqual(result, {
    target: 'code', conversation: 'notes', owner: 'scope', forced: 1,
    images: [
      { name: 'photo.jpg', mime: 'image/jpeg', full: [1280, 640, '100'], thumb: [192, 96, '100'] },
      { name: 'screen.png', mime: 'image/jpeg', full: [400, 800, '001'], thumb: [96, 192, '001'] },
    ],
    rejected: [{ name: 'media.zip', reason: 'unsupported', mime: 'application/zip' }],
  });
});

test('single selections keep the first six files and enforce the byte limits', { timeout: 30000 }, async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const pdf = (name, size) => new File([new Uint8Array(size)], name, { type: 'application/pdf' });
    const small = Array.from({ length: 7 }, (_, i) => pdf(i + '.pdf', 1));
    const counts = [];
    for (const files of [small.slice(0, 6), small]) {
      const pick = await window.pick(files);
      counts.push([pick.files.map(file => file.name), pick.rejected]);
    }
    const { files, rejected } = await window.pick([
      pdf('over.bin', 4_000_001), pdf('a.pdf', 4_000_000), pdf('b.pdf', 4_000_000), pdf('extra.pdf', 1),
    ]);
    return { counts, accepted: files.map(f => [f.name, atob(f.data).length]), rejected };
  });
  const six = ['0.pdf', '1.pdf', '2.pdf', '3.pdf', '4.pdf', '5.pdf'];
  assert.deepEqual(result, {
    counts: [[six, []], [six, [{ name: '6.pdf', reason: 'too-many' }]]],
    accepted: [['a.pdf', 4_000_000], ['b.pdf', 4_000_000]],
    rejected: [
      { name: 'over.bin', reason: 'too-big', bytes: 4_000_001 },
      { name: 'extra.pdf', reason: 'too-heavy' },
    ],
  });
});
