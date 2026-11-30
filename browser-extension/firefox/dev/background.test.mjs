// Runs src/background.js in a vm with a fake `browser` against the mock server.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import { createMock } from './mock-server.mjs';

const read = (p) => fs.readFileSync(new URL(p, import.meta.url), 'utf8');

async function setup(storage) {
  const server = createMock({ tickMs: 30 });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const port = server.address().port;
  const sent = [];
  const notes = [];
  const fakeEvent = () => ({ addListener() {} });
  const browser = {
    storage: { local: { get: async () => ({ port, ...storage }) } },
    tabs: { query: async () => [{ id: 7 }], sendMessage: async (id, m) => { sent.push(m); } },
    action: { onClicked: fakeEvent(), setBadgeText: async () => {}, setBadgeBackgroundColor: async () => {} },
    notifications: { create: (n) => notes.push(n) },
    runtime: { getURL: (p) => p, onMessage: { addListener(f) { browser._msg = f; } }, onInstalled: fakeEvent(), onStartup: fakeEvent() },
    menus: { onShown: fakeEvent(), onClicked: fakeEvent() },
  };
  const ctx = vm.createContext({ browser, fetch, URL, console, setTimeout, JSON, Promise, Map, Error });
  // fast polling: shrink the 1.5 s interval
  vm.runInContext(read('../src/util.js'), ctx);
  vm.runInContext(read('../src/background.js').replace('sleep(1500)', 'sleep(40)'), ctx);
  return { browser, sent, notes, close: () => server.close() };
}

const ask = (b, m) => b._msg(m);
const V = 'dQw4w9WgXcQ';

test('add flow reaches done and notifies', async () => {
  const t = await setup({ token: 'test-token', notify: true });
  const st = await ask(t.browser, { type: 'add', url: `https://www.youtube.com/watch?v=${V}&list=PLx1` });
  assert.equal(st.phase, 'done');
  const phases = t.sent.map((m) => m.state.phase);
  assert.equal(phases[0], 'adding');
  assert.ok(phases.includes('downloading'));
  assert.equal(t.notes.length, 1);
  assert.equal((await ask(t.browser, { type: 'getState', key: 'v:' + V })).phase, 'done');
  t.close();
});

test('duplicate, review, bad token, offline', async () => {
  let t = await setup({ token: 'test-token' });
  assert.equal((await ask(t.browser, { type: 'add', url: 'https://youtu.be/DUPLICATE0a' })).phase, 'duplicate');
  assert.equal((await ask(t.browser, { type: 'add', url: 'https://youtu.be/REVIEW00000' })).phase, 'review');
  assert.deepEqual((await ask(t.browser, { type: 'playlists' })).map((p) => p.id), [1, 2]);
  assert.equal((await ask(t.browser, { type: 'ping' })).ok, true);
  t.close();

  t = await setup({ token: 'nope' });
  const bad = await ask(t.browser, { type: 'add', url: `https://youtu.be/${V}` });
  assert.equal(bad.error, 'Pair in add-on settings');
  assert.equal((await ask(t.browser, { type: 'ping' })).reason, 'token');
  t.close();

  t = await setup({ token: 'x', port: 1 });
  assert.equal((await ask(t.browser, { type: 'add', url: `https://youtu.be/${V}` })).error, 'Foxtrot not running');
  t.close();
});
