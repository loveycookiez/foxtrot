import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const U = createRequire(import.meta.url)('../src/util.js');

const V = 'dQw4w9WgXcQ';

test('parse watch / youtu.be / shorts / music / live', () => {
  assert.deepEqual(U.parseYouTubeUrl(`https://www.youtube.com/watch?v=${V}&t=10`), { music: false, videoId: V, listId: null });
  assert.equal(U.parseYouTubeUrl(`https://youtu.be/${V}?si=abc`).videoId, V);
  assert.equal(U.parseYouTubeUrl(`https://www.youtube.com/shorts/${V}`).videoId, V);
  assert.equal(U.parseYouTubeUrl(`https://www.youtube.com/live/${V}`).videoId, V);
  const m = U.parseYouTubeUrl(`https://music.youtube.com/watch?v=${V}&list=PLabc123`);
  assert.deepEqual(m, { music: true, videoId: V, listId: 'PLabc123' });
});

test('rejects non-YouTube and junk', () => {
  assert.equal(U.parseYouTubeUrl('https://example.com/watch?v=' + V), null);
  assert.equal(U.parseYouTubeUrl('https://evilyoutube.com/watch?v=' + V), null);
  assert.equal(U.parseYouTubeUrl('not a url'), null);
  assert.equal(U.parseYouTubeUrl('https://www.youtube.com/'), null);
  assert.equal(U.parseYouTubeUrl('https://www.youtube.com/watch?v=short'), null);
  assert.equal(U.parseYouTubeUrl('javascript:alert(1)'), null);
});

test('buildAddRequest strips list for single video, keeps for whole playlist', () => {
  const u = `https://www.youtube.com/watch?v=${V}&list=PLabc123&index=3`;
  assert.deepEqual(U.buildAddRequest(u), { url: `https://www.youtube.com/watch?v=${V}`, playlistId: null, wholePlaylist: false });
  assert.deepEqual(U.buildAddRequest(u, { wholePlaylist: true, playlistId: 4 }),
    { url: 'https://www.youtube.com/playlist?list=PLabc123', playlistId: 4, wholePlaylist: true });
  assert.equal(U.buildAddRequest('https://www.youtube.com/playlist?list=PLabc123').wholePlaylist, true);
  assert.equal(U.buildAddRequest('https://music.youtube.com/playlist?list=OLAK5uy_x').url, 'https://music.youtube.com/playlist?list=OLAK5uy_x');
});

test('mix lists (RD) are not treated as playlists', () => {
  const u = `https://www.youtube.com/watch?v=${V}&list=RDabcdef`;
  assert.equal(U.buildAddRequest(u, { wholePlaylist: true }).wholePlaylist, false);
  assert.equal(U.buildAddRequest('https://www.youtube.com/playlist?list=RDabcdef'), null);
});

test('stateKey', () => {
  assert.equal(U.stateKey(`https://youtu.be/${V}`), 'v:' + V);
  assert.equal(U.stateKey('https://www.youtube.com/playlist?list=PLx1'), 'l:PLx1');
});

test('summarizeJobs', () => {
  const j = (status, progress = 0, extra = {}) => ({ status, progress, title: 'T', ...extra });
  assert.deepEqual(U.summarizeJobs([j('downloading', 42)]), { phase: 'downloading', progress: 42 });
  assert.equal(U.summarizeJobs([j('done', 100)]).phase, 'done');
  assert.equal(U.summarizeJobs([j('needsReview')]).phase, 'review');
  assert.equal(U.summarizeJobs([j('failed', 0, { error: 'boom' })]).error, 'boom');
  assert.equal(U.summarizeJobs([j('skipped')]).phase, 'duplicate');
  assert.equal(U.summarizeJobs([j('done', 100), j('downloading', 50)]).progress, 75);
});
