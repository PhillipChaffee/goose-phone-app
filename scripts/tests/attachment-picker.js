// Exercise the shipped picker with File, Image and canvas in Chromium.
// Run with the same Playwright installation as docs/audit.js.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { test } = require('node:test');
const { chromium } = require('playwright');
const { attachments } = require('../../tests/fixtures/performance/v1.json');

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
    HTMLInputElement.prototype.click = function () {
      if (!this.isConnected) throw new Error('picker input detached at click');
      window.pickerInput = this;
    };
    window.openPicker = () => {
      window.pickerInput = null;
      document.querySelector('.attach').click();
      return window.pickerInput;
    };
    window.photo = async color => {
      const canvas = document.createElement('canvas');
      const ctx = canvas.getContext('2d');
      ctx.fillStyle = color;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      const blob = await new Promise(resolve => canvas.toBlob(resolve));
      return new File([blob], 'same.png', { type: 'image/png', lastModified: 1 });
    };
    window.pick = files => new Promise(resolve => {
      window.dioxus = { send(raw) {
        const message = JSON.parse(raw);
        if (message.files) resolve(message);
      }};
      const chosen = new DataTransfer();
      for (const file of files) chosen.items.add(file);
      const input = window.openPicker();
      input.files = chosen.files;
      input.dispatchEvent(new Event('change'));
    });
  });
  return page;
}

test('picking the same file repeatedly releases a fresh input after each read', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const file = new File(['notes'], 'notes.txt');
    const inputs = new Set();
    const reads = [];
    for (let i = 0; i < 10; i++) {
      const { files } = await window.pick([file]);
      inputs.add(window.pickerInput);
      reads.push({ text: files[0].text, connected: window.pickerInput.isConnected });
    }
    return { distinct: inputs.size, reads };
  });
  assert.equal(result.distinct, 10);
  assert.deepEqual(result.reads, Array(10).fill({ text: 'notes', connected: false }));
});

test('canceling a picker releases its input without starting a read', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(() => {
    const messages = [];
    window.dioxus = { send: raw => messages.push(raw) };
    const input = window.openPicker();
    input.dispatchEvent(new Event('cancel'));
    return { connected: input.isConnected, messages };
  });
  assert.deepEqual(result, { connected: false, messages: [] });
});

test('reopening retires a dismissed picker that omitted cancel', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(() => {
    const first = window.openPicker();
    const next = window.openPicker();
    return [first.isConnected, next.isConnected, document.querySelectorAll('input[type=file]').length];
  });
  assert.deepEqual(result, [false, true, 1]);
});

test('a pending read keeps its input and owner while another composer opens the picker', { timeout: 10000 }, async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const file = new File(['notes'], 'notes.txt');
    let resume;
    file.arrayBuffer = () => new Promise(resolve => {
      resume = () => resolve(Blob.prototype.arrayBuffer.call(file));
    });
    const pending = window.pick([file]);
    const first = window.pickerInput;
    const button = document.querySelector('.attach');
    button.value = 'another owner';
    button.dataset.attach = 'goose';
    button.dataset.conversation = 'other';
    const second = window.openPicker();
    second.dispatchEvent(new Event('cancel'));
    const retained = first.isConnected && first.files[0] === file;
    resume();
    const { target, conversation, owner, files } = await pending;
    return { retained, released: !first.isConnected, target, conversation, owner, text: files[0].text };
  });
  assert.deepEqual(result, {
    retained: true, released: true, target: 'code', conversation: 'notes', owner: 'scope', text: 'notes',
  });
});

async function fixturePicker(t, inputs) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'goose-picker-'));
  t.after(() => fs.rmSync(dir, { recursive: true }));
  const generator = path.join(__dirname, '../performance-images.py');
  assert.deepEqual(JSON.parse(execFileSync('python3', [generator, dir])), attachments);
  const paths = inputs.map(({ name, bytes, digest }) => {
    const file = path.join(dir, name);
    const data = fs.readFileSync(file);
    assert.equal(data.length, bytes);
    assert.equal(createHash('sha256').update(data).digest('hex'), digest);
    return file;
  });
  const page = await mountedPicker(t);
  // Keep the source files available across picker requests.
  await page.evaluate(() => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.id = 'fixtures';
    document.body.append(input);
  });
  await page.locator('#fixtures').setInputFiles(paths);
  return page;
}

test('the v1 large image requires a decodable thumbnail', { timeout: 30000 }, async t => {
  const page = await fixturePicker(t, [attachments.image]);
  async function checkImage(omitThumbnail) {
    const result = await page.evaluate(async omit => {
      const encode = HTMLCanvasElement.prototype.toDataURL;
      HTMLCanvasElement.prototype.toDataURL = function (...args) {
        if (omit && this.width === 192) return 'data:,';
        return encode.apply(this, args);
      };
      try {
        const { files, rejected } = await window.pick(document.querySelector('#fixtures').files);
        async function dimensions(data) {
          if (!data) return null;
          const image = new Image();
          image.src = 'data:image/jpeg;base64,' + data;
          await image.decode();
          return [image.naturalWidth, image.naturalHeight];
        }
        return { rejected, images: await Promise.all(files.map(async ({ name, mime, data, thumb }) => ({
          name, mime, full: await dimensions(data), thumbnail: await dimensions(thumb),
        }))) };
      } finally {
        HTMLCanvasElement.prototype.toDataURL = encode;
      }
    }, omitThumbnail);
    assert.deepEqual(result.rejected, []);
    assert.equal(result.images.length, 1);
    const { thumbnail, ...image } = result.images[0];
    assert.deepEqual(image, { name: attachments.image.name, mime: 'image/jpeg', full: [1280, 960] });
    assert.ok(thumbnail, 'missing large image thumbnail');
    assert.deepEqual(thumbnail, [192, 144]);
  }
  await assert.rejects(checkImage(true), { code: 'ERR_ASSERTION', message: 'missing large image thumbnail' });
  await checkImage(false);
});

// The first selection has the same picker metadata but different image bytes.
// Compare the fault result with a clean conversion of the selected fixture.
async function threePhotoPicks(page) {
  return page.evaluate(async () => {
    const large = document.querySelector('#fixtures').files[0];
    const red = new File([await photo('red')], large.name, { type: large.type, lastModified: large.lastModified });
    const results = [];
    for (const [index, file] of [red, large, large].entries()) {
      window.fault = index === 1;
      window.expired = false;
      const pending = pick([file]);
      window.expired = true;
      const { files, rejected } = await pending;
      if (rejected.length || files.length !== 1 || !files[0].data || !files[0].thumb) {
        throw new Error('missing selected photo or thumbnail on pick ' + (index + 1));
      }
      results.push(files[0]);
    }
    const [prior, fault, clean] = results;
    return prior.data !== clean.data && prior.thumb !== clean.thumb
      && fault.data === clean.data && fault.thumb === clean.thumb;
  });
}

test('bounded bytes survive deferred file access expiring on the second pick', { timeout: 30000 }, async t => {
  const page = await fixturePicker(t, [attachments.image]);
  await page.evaluate(() => {
    window.snapshots = [];
    const create = URL.createObjectURL;
    URL.createObjectURL = source => create(window.fault && source instanceof File ? new Blob(['invalid']) : source);
    for (const method of ['readAsArrayBuffer', 'readAsDataURL']) {
      const read = FileReader.prototype[method];
      FileReader.prototype[method] = function (source) {
        if (source instanceof File) {
          if (window.fault && window.expired) throw new DOMException('expired', 'NotReadableError');
          window.snapshots.push([method, window.expired]);
        }
        return read.call(this, source);
      };
    }
  });
  assert.ok(await threePhotoPicks(page), 'current full image and thumbnail bytes');
  assert.deepEqual(await page.evaluate(() => window.snapshots), Array(3).fill(['readAsArrayBuffer', false]));
});

test('direct file URL remains available when a bounded read fails', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const png = await new Promise(resolve => document.createElement('canvas').toBlob(resolve));
    let attempts = 0;
    FileReader.prototype.readAsArrayBuffer = () => { attempts++; throw new Error('private'); };
    const { files } = await window.pick([new File([png], 'photo.png', { type: 'image/png' })]);
    return { attempts, thumb: Boolean(files[0]?.thumb) };
  });
  assert.deepEqual(result, { attempts: 1, thumb: true });
});

test('a failed memory decode still permits the original file URL', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const png = await new Promise(resolve => document.createElement('canvas').toBlob(resolve));
    const create = URL.createObjectURL;
    const sources = [];
    URL.createObjectURL = source => {
      sources.push(source instanceof File);
      return create(source instanceof File ? source : new Blob(['invalid']));
    };
    FileReader.prototype.readAsDataURL = () => { throw new Error('private'); };
    const { files } = await window.pick([new File([png], 'photo.png', { type: 'image/png' })]);
    return { sources, thumb: Boolean(files[0]?.thumb) };
  });
  assert.deepEqual(result, { sources: [false, true], thumb: true });
});

test('a failed memory URL on the second pick still delivers the selected bytes', { timeout: 30000 }, async t => {
  const page = await fixturePicker(t, [attachments.image]);
  await page.evaluate(() => {
    const create = URL.createObjectURL;
    const read = FileReader.prototype.readAsDataURL;
    window.urls = [];
    window.fallbacks = [];
    URL.createObjectURL = source => {
      window.urls.push([window.fault, source instanceof File]);
      return create(window.fault ? new Blob(['invalid']) : source);
    };
    FileReader.prototype.readAsDataURL = function (source) {
      window.fallbacks.push([window.fault, source instanceof File]);
      return read.call(this, source);
    };
  });
  assert.ok(await threePhotoPicks(page), 'current full image and thumbnail bytes');
  const { urls, fallbacks } = await page.evaluate(() => ({ urls: window.urls, fallbacks: window.fallbacks }));
  assert.deepEqual(urls, [[false, false], [true, false], [false, false]]);
  assert.deepEqual(fallbacks, [[true, false]]);
});

test('a transient read and URL failure can still deliver the current selection', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const first = await photo('red'), next = await photo('blue');
    const before = (await pick([first])).files[0];
    const expected = (await pick([next])).files[0];
    const create = URL.createObjectURL;
    let reason = 'NotReadableError', reads = 0, failed = 0;
    FileReader.prototype.readAsArrayBuffer = function () {
      Object.defineProperty(this, 'error', { value: new DOMException('private', reason) });
      queueMicrotask(() => this.dispatchEvent(new Event('error')));
    };
    URL.createObjectURL = source => {
      if (!(source instanceof File)) return create(source);
      failed++;
      return create(new Blob(['inaccessible']));
    };
    const read = FileReader.prototype.readAsDataURL;
    FileReader.prototype.readAsDataURL = function (source) {
      reads++;
      return read.call(this, source);
    };
    const recovered = (await pick([next])).files[0];
    reason = 'SecurityError';
    const denied = await pick([next]);
    return {
      different: before.data !== expected.data,
      current: recovered?.data === expected.data && recovered?.thumb === expected.thumb,
      reads, failed, denied: denied.rejected.map(item => item.stage),
      released: !document.querySelector('input[type=file]'),
    };
  });
  assert.deepEqual(result, {
    different: true, current: true, reads: 1, failed: 2, denied: ['read-denied'], released: true,
  });
});

test('the last bounded image read shares the original deadline', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    let deadline, aborted = 0, timers = 0, attempts = 0;
    const schedule = window.setTimeout;
    window.setTimeout = (fn, ms) => {
      if (ms === 15000) { timers++; deadline = fn; }
      return schedule(fn, ms);
    };
    FileReader.prototype.readAsArrayBuffer = function () {
      this.dispatchEvent(new Event('error'));
    };
    FileReader.prototype.readAsDataURL = () => { attempts++; deadline(); };
    FileReader.prototype.abort = () => { aborted++; };
    const { rejected } = await pick([new File(['broken'], 'test.png', { type: 'image/png' })]);
    return { stage: rejected[0].stage, timers, aborted, attempts };
  });
  assert.deepEqual(result, { stage: 'read-timeout', timers: 1, aborted: 1, attempts: 1 });
});

test('reader failures expose only fixed stages', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const file = new File(['broken'], 'image.png', { type: 'image/png' });
    const stages = [];
    for (const name of ['NotFoundError', 'NotReadableError', 'SecurityError', 'private', 'abort']) {
      FileReader.prototype.readAsArrayBuffer = function () {
        Object.defineProperty(this, 'error', { value: new DOMException('private', name) });
        this.dispatchEvent(new Event(name === 'abort' ? 'abort' : 'error'));
      };
      stages.push((await window.pick([file])).rejected[0].stage);
    }
    return stages;
  });
  assert.deepEqual(result, ['read-missing', 'not-readable', 'read-denied', 'file-read', 'read-abort']);
});

test('image read errors and timeouts remain distinct and bounded', async t => {
  const page = await mountedPicker(t);
  const stages = await page.evaluate(async () => {
    const file = new File(['broken'], 'image.png', { type: 'image/png' });
    const pick = async input => (await window.pick([input])).rejected[0].stage;
    let reads = 0;
    FileReader.prototype.readAsArrayBuffer = () => { reads++; throw new Error('private'); };
    const failed = await pick(file);
    const large = await pick(new File([new Uint8Array(4000001)], file.name, { type: file.type }));
    let expire, aborted = false;
    const schedule = window.setTimeout;
    window.setTimeout = (fn, ms) => {
      if (ms === 15000) expire = fn;
      return schedule(fn, ms);
    };
    FileReader.prototype.readAsArrayBuffer = () => { reads++; expire(); };
    FileReader.prototype.abort = () => { aborted = true; };
    return { failed, large, timeout: await pick(file), aborted, reads };
  });
  assert.deepEqual(stages, {
    failed: 'read-throw', large: 'decode', timeout: 'read-timeout', aborted: true, reads: 2,
  });
});

test('unreadable images identify the failing operation without exception text', async t => {
  const page = await mountedPicker(t);
  const failures = await page.evaluate(async () => {
    const png = await new Promise(resolve => document.createElement('canvas').toBlob(resolve));
    const file = new File([png], 'image.png', { type: 'image/png' });
    const fail = () => { throw new Error('private path'); };
    const rejected = [];
    async function exercise(object, key, replacement) {
      const original = object[key];
      object[key] = replacement;
      rejected.push((await window.pick([file])).rejected);
      object[key] = original;
    }
    await exercise(URL, 'createObjectURL', fail);
    rejected.push((await window.pick([new File(['invalid'], file.name, { type: file.type })])).rejected);
    const schedule = window.setTimeout;
    await exercise(window, 'setTimeout', (callback, ms) => {
      if (ms === 15000) return queueMicrotask(callback);
      return schedule(callback, ms);
    });
    const create = URL.createObjectURL;
    let expire;
    window.setTimeout = (callback, ms) => {
      if (ms === 15000) expire = callback;
      return schedule(callback, ms);
    };
    await exercise(URL, 'createObjectURL', source => {
      expire();
      return create(source);
    });
    window.setTimeout = schedule;
    const canvas = HTMLCanvasElement.prototype;
    await exercise(canvas, 'getContext', () => null);
    await exercise(CanvasRenderingContext2D.prototype, 'drawImage', fail);
    await exercise(canvas, 'toDataURL', fail);
    await exercise(canvas, 'toDataURL', () => 'data:,');
    return rejected;
  });
  const stages = ['file-access', 'decode', 'read-timeout', 'decode-timeout', 'context', 'draw', 'encode', 'encode'];
  assert.deepEqual(failures, stages.map(stage => [{ name: 'image.png', reason: 'unreadable', stage }]));
});

test('each image pick releases its source and canvases even on failure', async t => {
  const page = await mountedPicker(t);
  const results = await page.evaluate(async () => {
    const canvas = document.createElement('canvas');
    const png = await new Promise(resolve => canvas.toBlob(resolve));
    const source = new File([png], 'source.png', { type: 'image/png' });
    const broken = new File(['invalid'], source.name, { type: source.type });
    const images = [], canvases = [], created = [], revoked = [];
    const NativeImage = Image;
    window.Image = class extends NativeImage {
      constructor() {
        super();
        images.push(this);
      }
    };
    const create = URL.createObjectURL, revoke = URL.revokeObjectURL;
    URL.createObjectURL = file => {
      const url = create(file);
      created.push(url);
      return url;
    };
    URL.revokeObjectURL = url => {
      revoked.push(url);
      revoke(url);
    };
    const context = HTMLCanvasElement.prototype.getContext;
    let failRender = false;
    HTMLCanvasElement.prototype.getContext = function (...args) {
      canvases.push(this);
      return failRender ? null : context.apply(this, args);
    };
    const results = [];
    for (const step of ['decode', 'render', 'success']) {
      failRender = step === 'render';
      const { files, rejected } = await window.pick([step === 'decode' ? broken : source]);
      results.push({
        files: files.length,
        failures: rejected.map(r => r.reason),
        released: images.length === results.length + 1 &&
          images.every(img => !img.hasAttribute('src') && !img.onload && !img.onerror) &&
          created.length === images.length + 1 && revoked.length === created.length &&
          created.every((url, i) => revoked[i] === url) &&
          canvases.every(c => !c.width && !c.height),
        renders: canvases.length,
      });
    }
    return results;
  });
  assert.deepEqual(results, [
    { files: 0, failures: ['unreadable'], released: true, renders: 0 },
    { files: 0, failures: ['unreadable'], released: true, renders: 1 },
    { files: 1, failures: [], released: true, renders: 3 },
  ]);
});

test('the v1 near-limit tray retains every text file in order', { timeout: 30000 }, async t => {
  const { tray } = attachments;
  const page = await fixturePicker(t, tray.files);
  const result = await page.evaluate(async () => {
    const inputs = document.querySelector('#fixtures').files;
    const { files, rejected } = await window.pick(inputs);
    // The v1 text files are ASCII, so each character is exactly one input byte.
    const accepted = await Promise.all(files.map(async ({ name, mime, data, text }, index) => {
      const original = await inputs[index].text();
      const decoded = atob(data);
      return { name, mime, bytes: decoded.length, intact: decoded === original && text === original };
    }));
    return { accepted, rejected };
  });
  assert.deepEqual(result.rejected, []);
  assert.deepEqual(result.accepted, tray.files.map(({ name, bytes }) => ({
    name, mime: 'text/plain', bytes, intact: true,
  })));
  assert.equal(result.accepted.reduce((sum, file) => sum + file.bytes, 0), tray.bytes);
});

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

test('a missing picker copy can recover only from this selection while its input is live', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const earlier = await photo('red'), selected = await photo('blue');
    const expected = (await pick([selected])).files[0];
    const prior = (await pick([earlier])).files[0];
    const missing = reader => {
      Object.defineProperty(reader, 'error', { value: new DOMException('private', 'NotFoundError') });
      reader.dispatchEvent(new Event('error'));
    };
    const create = URL.createObjectURL;
    const read = FileReader.prototype.readAsDataURL;
    let available = false, restored = false;
    const attempts = [];
    FileReader.prototype.readAsArrayBuffer = function () { missing(this); };
    URL.createObjectURL = () => {
      if (!restored) setTimeout(() => { restored = available = true; }, 40);
      return create(new Blob(['unavailable']));
    };
    FileReader.prototype.readAsDataURL = function (source) {
      attempts.push([source === selected, window.pickerInput.isConnected, available]);
      if (available) return read.call(this, source);
      missing(this);
    };
    const recovered = (await pick([selected])).files[0];
    available = false;
    const lost = await pick([selected]);
    return {
      changed: prior.data !== expected.data,
      correct: recovered?.data === expected.data && recovered?.thumb === expected.thumb,
      attempts, files: lost.files, rejected: lost.rejected,
      released: !document.querySelector('input[type=file]'),
    };
  });
  assert.deepEqual(result, {
    changed: true, correct: true, attempts: [[true, true, true], [true, true, false]],
    files: [], rejected: [{
      name: 'same.png', reason: 'unreadable', stage: 'read-missing', retry: 'read-missing',
    }],
    released: true,
  });
});

test('a missing picker copy cannot start another read after the deadline', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const schedule = window.setTimeout;
    let expire, attempts = 0;
    window.setTimeout = (fn, ms) => {
      if (ms === 15000) expire = fn;
      return schedule(fn, ms);
    };
    FileReader.prototype.readAsArrayBuffer = function () {
      Object.defineProperty(this, 'error', { value: new DOMException('private', 'NotFoundError') });
      this.dispatchEvent(new Event('error'));
    };
    FileReader.prototype.readAsDataURL = () => { attempts++; };
    URL.createObjectURL = () => { schedule(expire, 25); throw new Error('unavailable'); };
    const { rejected } = await pick([new File(['broken'], 'missing.png', { type: 'image/png' })]);
    return { attempts, stage: rejected[0].stage, released: !window.pickerInput.isConnected };
  });
  assert.deepEqual(result, { attempts: 0, stage: 'read-timeout', released: true });
});

test('the image rejection distinguishes an absent selection from failure on the final read', async t => {
  const page = await mountedPicker(t);
  const result = await page.evaluate(async () => {
    const fail = (reader, name) => {
      Object.defineProperty(reader, 'error', { value: new DOMException('private', name) });
      reader.dispatchEvent(new Event('error'));
    };
    FileReader.prototype.readAsArrayBuffer = function () { fail(this, 'NotFoundError'); };
    FileReader.prototype.readAsDataURL = function () { fail(this, 'SecurityError'); };
    URL.createObjectURL = () => { throw new Error('private'); };
    const { rejected } = await pick([new File(['missing'], 'photo.png', { type: 'image/png' })]);
    return rejected;
  });
  assert.deepEqual(result, [{
    name: 'photo.png', reason: 'unreadable', stage: 'read-missing', retry: 'read-denied',
  }]);
});
