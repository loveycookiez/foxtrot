// Run with: node --test scripts/release.test.mjs
import assert from 'node:assert/strict';
import test from 'node:test';
import { mergeLatest } from './release-lib.mjs';

const win = { signature: 'sig-win', url: 'https://example.invalid/Foxtrot_0.3.0_x64-setup.exe' };
const lin = { signature: 'sig-lin', url: 'https://example.invalid/Foxtrot_0.3.0_amd64.AppImage' };
const args = (platform, entry) => ({ version: '0.3.0', notes: 'n', pubDate: '2026-12-02T00:00:00Z', platform, entry });

test('first platform of a release', () => {
  const out = mergeLatest(null, args('windows-x86_64', win));
  assert.deepEqual(out, { version: '0.3.0', notes: 'n', pub_date: '2026-12-02T00:00:00Z', platforms: { 'windows-x86_64': win } });
});

test('second platform keeps the first one and its date', () => {
  const first = mergeLatest(null, { ...args('windows-x86_64', win), pubDate: '2026-12-01T00:00:00Z' });
  const out = mergeLatest(first, args('linux-x86_64', lin));
  assert.deepEqual(out.platforms, { 'windows-x86_64': win, 'linux-x86_64': lin });
  assert.equal(out.pub_date, '2026-12-01T00:00:00Z');
});

test('rebuilding a platform replaces only its own entry', () => {
  const both = { version: '0.3.0', notes: 'old', platforms: { 'windows-x86_64': win, 'linux-x86_64': lin } };
  const lin2 = { ...lin, signature: 'sig-lin-2' };
  const out = mergeLatest(both, args('linux-x86_64', lin2));
  assert.deepEqual(out.platforms, { 'windows-x86_64': win, 'linux-x86_64': lin2 });
  assert.equal(out.notes, 'n');
});

test('a latest.json of another version is never merged', () => {
  const old = { version: '0.2.0', platforms: { 'windows-x86_64': win } };
  assert.throws(() => mergeLatest(old, args('linux-x86_64', lin)), /0\.2\.0, not 0\.3\.0/);
});
