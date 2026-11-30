// Pure helpers shared by the background script, content script and tests.
(function (root) {
  const ID_RE = /^[\w-]{11}$/;

  // Returns { music, videoId, listId } or null when the URL is not a YouTube URL.
  function parseYouTubeUrl(input) {
    let u;
    try { u = new URL(input); } catch { return null; }
    if (!/^https?:$/.test(u.protocol)) return null;
    const host = u.hostname.toLowerCase();
    const music = host === 'music.youtube.com';
    const isYt = host === 'youtube.com' || host.endsWith('.youtube.com');
    const isShort = host === 'youtu.be';
    if (!isYt && !isShort) return null;

    let videoId = null;
    const seg = u.pathname.split('/').filter(Boolean);
    if (isShort) videoId = seg[0];
    else if (u.pathname === '/watch') videoId = u.searchParams.get('v');
    else if (['shorts', 'live', 'embed', 'v'].includes(seg[0])) videoId = seg[1];
    if (!videoId || !ID_RE.test(videoId)) videoId = null;

    const list = u.searchParams.get('list');
    const listId = list && /^[\w-]{2,}$/.test(list) ? list : null;
    if (!videoId && !listId) return null;
    return { music, videoId, listId };
  }

  // Auto-generated mixes (RD...) and uploads (UL...) are not real playlists.
  const isRealPlaylist = (listId) => !!listId && !/^(RD|UL)/.test(listId);

  // Builds the body for POST /api/add, or null if the URL has nothing to add.
  function buildAddRequest(input, { wholePlaylist = false, playlistId = null } = {}) {
    const p = parseYouTubeUrl(input);
    if (!p) return null;
    const origin = p.music ? 'https://music.youtube.com' : 'https://www.youtube.com';
    const wantList = isRealPlaylist(p.listId) && (wholePlaylist || !p.videoId);
    if (!wantList && !p.videoId) return null;
    const url = wantList
      ? `${origin}/playlist?list=${p.listId}`
      : `${origin}/watch?v=${p.videoId}`;
    return { url, playlistId: playlistId ?? null, wholePlaylist: wantList };
  }

  // Key used to remember per-item state ("v:ID" or "l:ID").
  function stateKey(input) {
    const p = parseYouTubeUrl(input);
    if (!p) return null;
    return p.videoId ? 'v:' + p.videoId : 'l:' + p.listId;
  }

  // Collapse a list of /api/jobs rows into one UI state.
  // phase: downloading | done | review | error | duplicate
  function summarizeJobs(jobs) {
    if (!jobs.length) return { phase: 'downloading', progress: 0 };
    const finished = ['done', 'failed', 'cancelled', 'skipped', 'needsReview'];
    const progress = Math.round(
      jobs.reduce((s, j) => s + (j.status === 'done' ? 100 : Number(j.progress) || 0), 0) / jobs.length);
    if (jobs.some((j) => !finished.includes(j.status))) return { phase: 'downloading', progress };
    if (jobs.some((j) => j.status === 'needsReview')) return { phase: 'review', progress };
    const failed = jobs.find((j) => j.status === 'failed');
    if (failed && !jobs.some((j) => j.status === 'done')) {
      return { phase: 'error', error: failed.error || 'Download failed', progress };
    }
    if (jobs.every((j) => ['skipped', 'cancelled'].includes(j.status))) return { phase: 'duplicate', progress };
    return { phase: 'done', progress: 100, title: jobs[0].title };
  }

  const api = { parseYouTubeUrl, isRealPlaylist, buildAddRequest, stateKey, summarizeJobs };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.FoxtrotUtil = api;
})(typeof globalThis !== 'undefined' ? globalThis : this);
