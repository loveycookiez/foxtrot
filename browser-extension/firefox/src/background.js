// Background event page: all calls to the Foxtrot local API happen here.
const { buildAddRequest, stateKey, summarizeJobs, parseYouTubeUrl, isRealPlaylist } = FoxtrotUtil;
const DEFAULTS = { port: 47823, token: '', playlistId: null, showButton: true, notify: true };
const YT_URLS = ['https://www.youtube.com/*', 'https://music.youtube.com/*'];
const states = new Map(); // key -> UI state, remembered while the page is alive

async function settings() {
  return { ...DEFAULTS, ...(await browser.storage.local.get(Object.keys(DEFAULTS))) };
}

class ApiError extends Error {
  constructor(message, status) { super(message); this.status = status; }
}

async function api(path, { method = 'GET', body } = {}) {
  const s = await settings();
  const headers = {};
  if (s.token) headers['X-Foxtrot-Token'] = String(s.token).trim();
  if (body) headers['Content-Type'] = 'application/json';
  let res;
  try {
    res = await fetch(`http://127.0.0.1:${s.port}${path}`, {
      method, headers, body: body ? JSON.stringify(body) : undefined,
    });
  } catch {
    throw new ApiError('Foxtrot not running', 0);
  }
  const data = await res.json().catch(() => ({}));
  if (res.status === 401) throw new ApiError('Pair in add-on settings', 401);
  if (!res.ok) throw new ApiError(data.error || `Error ${res.status}`, res.status);
  return data;
}

// ---- state broadcast ------------------------------------------------------
async function setState(key, state, tabId) {
  states.set(key, state);
  try {
    const tabs = await browser.tabs.query({ url: YT_URLS });
    for (const t of tabs) browser.tabs.sendMessage(t.id, { type: 'state', key, state }).catch(() => {});
  } catch { /* ignore */ }
  if (tabId != null) badge(tabId, state);
}

function badge(tabId, st) {
  const map = {
    adding: ['...', '#888888'],
    downloading: [st.progress ? st.progress + '%' : '...', '#F2561C'],
    done: ['✓', '#2e9e4f'],
    duplicate: ['✓', '#2e9e4f'],
    review: ['!', '#e0a000'],
    error: ['!', '#d1303a'],
  };
  const [text, color] = map[st.phase] || ['', '#888888'];
  browser.action.setBadgeText({ tabId, text }).catch(() => {});
  browser.action.setBadgeBackgroundColor({ tabId, color }).catch(() => {});
  if (!['adding', 'downloading'].includes(st.phase)) {
    setTimeout(() => browser.action.setBadgeText({ tabId, text: '' }).catch(() => {}), 6000);
  }
}

// ---- add flow -------------------------------------------------------------
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function addUrl(url, { wholePlaylist = false, playlistId, tabId } = {}) {
  const key = stateKey(url);
  const s = await settings();
  const req = buildAddRequest(url, { wholePlaylist, playlistId: playlistId ?? s.playlistId });
  if (!key || !req) {
    const st = { phase: 'error', error: 'Not a YouTube video' };
    if (tabId != null) badge(tabId, st);
    return st;
  }
  const cur = states.get(key);
  if (cur && ['adding', 'downloading'].includes(cur.phase)) return cur; // already running
  await setState(key, { phase: 'adding' }, tabId);
  try {
    const res = await api('/api/add', { method: 'POST', body: req });
    const ids = res.jobIds || [];
    if (!ids.length) {
      const st = { phase: res.duplicates > 0 ? 'duplicate' : 'done', title: res.title };
      await setState(key, st, tabId);
      return st;
    }
    await setState(key, { phase: 'downloading', progress: 0, title: res.title }, tabId);
    return await poll(key, ids, res.title, tabId);
  } catch (e) {
    const st = { phase: 'error', error: e.message };
    await setState(key, st, tabId);
    return st;
  }
}

async function poll(key, ids, title, tabId) {
  for (let i = 0; i < 1200; i++) { // about 30 minutes max
    await sleep(1500);
    let st;
    try {
      st = summarizeJobs(await api('/api/jobs?ids=' + ids.join(',')));
    } catch (e) {
      st = { phase: 'error', error: e.message };
    }
    st.title = st.title || title;
    await setState(key, st, tabId);
    if (st.phase !== 'downloading') {
      if (st.phase === 'done' && (await settings()).notify) {
        browser.notifications.create({
          type: 'basic', iconUrl: browser.runtime.getURL('icons/icon-96.png'),
          title: 'Added to Foxtrot', message: st.title || 'Download finished',
        });
      }
      return st;
    }
  }
  return states.get(key);
}

// ---- toolbar button: one click adds the current tab ----------------------
browser.action.onClicked.addListener((tab) => addUrl(tab.url || '', { tabId: tab.id }));

// ---- messages from content script / options page -------------------------
browser.runtime.onMessage.addListener((msg, sender) => {
  if (!sender || sender.id !== browser.runtime.id || !msg || typeof msg !== 'object') return;
  switch (msg.type) {
    case 'add': return addUrl(msg.url);
    case 'getState': return Promise.resolve(states.get(msg.key) || null);
    case 'ping': return api('/api/ping').then(
      (r) => (r.authed ? { ok: true, version: r.version } : { ok: false, reason: 'token' }),
      (e) => ({ ok: false, reason: e.status === 401 ? 'token' : 'offline' }));
    case 'playlists': return api('/api/playlists').catch(() => []);
  }
});

// ---- context menus --------------------------------------------------------
const PATTERNS = ['https://www.youtube.com/*', 'https://music.youtube.com/*', 'https://youtu.be/*'];
let playlists = [];

async function buildMenus() {
  await browser.menus.removeAll();
  const mk = (o) => browser.menus.create({
    contexts: ['link', 'page'], targetUrlPatterns: PATTERNS, documentUrlPatterns: PATTERNS, ...o,
  });
  mk({ id: 'add', title: 'Add to Foxtrot' });
  mk({ id: 'whole', title: 'Add whole playlist to Foxtrot', visible: false });
  mk({ id: 'pl', title: 'Add to Foxtrot playlist' });
  if (!playlists.length) mk({ id: 'pl-none', parentId: 'pl', title: '(no playlists)', enabled: false });
  for (const p of playlists) mk({ id: 'pl-' + p.id, parentId: 'pl', title: p.name.replace(/&/g, '&&') });
}

async function showWhole(info) {
  const p = parseYouTubeUrl(info.linkUrl || info.pageUrl || '');
  await browser.menus.update('whole', { visible: !!(p && isRealPlaylist(p.listId)) });
  browser.menus.refresh();
}

browser.menus.onShown.addListener(async (info) => {
  await showWhole(info);
  try { // refresh the playlist submenu each time the menu opens
    const fresh = await api('/api/playlists');
    if (JSON.stringify(fresh) !== JSON.stringify(playlists)) {
      playlists = fresh;
      await buildMenus();
      await showWhole(info);
    }
  } catch { /* app not running: keep the old list */ }
});

browser.menus.onClicked.addListener((info, tab) => {
  const url = info.linkUrl || info.pageUrl || tab?.url || '';
  const id = String(info.menuItemId);
  if (id === 'add') addUrl(url, { tabId: tab?.id });
  else if (id === 'whole') addUrl(url, { wholePlaylist: true, tabId: tab?.id });
  else if (id.startsWith('pl-')) addUrl(url, { playlistId: Number(id.slice(3)), tabId: tab?.id });
});

browser.runtime.onInstalled.addListener(buildMenus);
browser.runtime.onStartup.addListener(buildMenus);
