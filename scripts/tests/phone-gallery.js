const assert = require('node:assert/strict');
const { test } = require('node:test');
const { launchBrowser } = require('./phone-fixture');
const { inspectPhoneGallery } = require('../check-phone-gallery');

test('phone captures preserve every key and supply the formatted answer and permission actions', async t => {
  const browser = await launchBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  const original = { chat: '', 'code-diff': '', 'desktop-chat': '' };
  const check = states => page.evaluate(inspectPhoneGallery, { original, states });
  const reply = '<div class="bubble assistant"><div class="md"><pre><code class="language-bash">'
    + 'uname -a  # the command I ran\n</code></pre></div></div>';
  const ask = '<div class="modal-backdrop"><div class="modal"><h2>Permission request</h2>'
    + '<div class="modal-actions"><button>Always allow</button><button>Allow once</button>'
    + '<button>Reject</button><button>Always reject</button></div></div></div>';
  const transcript = (body, modal = '') => `<div class="app"><main id="chat-scroll">${body}</main>${modal}</div>`;
  const complete = { 'code-diff': '<div class="app"></div>', chat: transcript(reply), 'chat-confirm': transcript('', ask) };
  const result = await check(complete);
  assert.deepEqual(result.added, ['chat-confirm']);
  assert.deepEqual(result.missing, []);
  assert.ok(result.reply && result.permission);
  const partial = { ...complete };
  delete partial['code-diff'];
  assert.deepEqual((await check(partial)).missing, ['code-diff']);
  assert.equal((await check({ ...complete, chat: transcript('') })).reply, false);
  assert.equal((await check({ ...complete, 'chat-confirm': complete['chat-confirm'].replace('Reject', '') })).permission, false);
  await assert.rejects(check({ ...complete, chat: '<div class="app"><div class="shell"></div></div>' }), /chat/);
  await assert.rejects(check({ ...complete, 'desktop-chat': transcript(reply) }), /desktop-chat/);
});
