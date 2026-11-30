// Content script: injects the "Add to Foxtrot" button. It never calls the
// Foxtrot API itself (page-origin requests are rejected); it messages the background.
(() => {
  const { parseYouTubeUrl, stateKey } = FoxtrotUtil;
  const BTN_ID = 'foxtrot-add-btn';
  const isMusic = location.hostname === 'music.youtube.com';
  let enabled = true;
  let timer = null;

  const css = `
    #${BTN_ID}{display:inline-flex;align-items:center;gap:6px;height:36px;padding:0 14px;margin-left:8px;
      border:0;border-radius:18px;cursor:pointer;font:500 14px/36px Roboto,Arial,sans-serif;white-space:nowrap;
      background:var(--yt-spec-badge-chip-background,rgba(0,0,0,.05));color:var(--yt-spec-text-primary,#0f0f0f)}
    #${BTN_ID}:hover{background:var(--yt-spec-mono-tonal-hover,rgba(0,0,0,.1))}
    html[dark] #${BTN_ID}, ytmusic-app #${BTN_ID}{background:var(--yt-spec-badge-chip-background,rgba(255,255,255,.1));color:var(--yt-spec-text-primary,#fff)}
    html[dark] #${BTN_ID}:hover, ytmusic-app #${BTN_ID}:hover{background:var(--yt-spec-mono-tonal-hover,rgba(255,255,255,.2))}
    #${BTN_ID}[disabled]{cursor:default;opacity:.85}
    #${BTN_ID}.fx-ok{color:#2e9e4f}
    #${BTN_ID}.fx-warn{color:#e0a000}
    #${BTN_ID}.fx-err{color:#d1303a}
    #${BTN_ID} svg{width:18px;height:18px;flex:none}
    ytmusic-player-bar #${BTN_ID}{height:32px;line-height:32px;margin:0 4px;padding:0 10px;font-size:13px}
  `;

  function addStyle() {
    if (document.getElementById('foxtrot-style')) return;
    const st = document.createElement('style');
    st.id = 'foxtrot-style';
    st.textContent = css;
    document.documentElement.appendChild(st);
  }

  function foxIcon() {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    const path = document.createElementNS(ns, 'path');
    path.setAttribute('d', 'M2 3l6 3.5h8L22 3l-1 9c0 5-4 9-9 9s-9-4-9-9z');
    path.setAttribute('fill', '#F2561C');
    const nose = document.createElementNS(ns, 'path');
    nose.setAttribute('d', 'M9 15h6l-3 3z');
    nose.setAttribute('fill', '#2E1710');
    svg.append(path, nose);
    return svg;
  }

  function labelFor(st) {
    if (!st) return { text: 'Add to Foxtrot', cls: '' };
    switch (st.phase) {
      case 'adding': return { text: 'Adding…', cls: '', busy: true };
      case 'downloading': return { text: st.progress ? `Downloading ${st.progress}%` : 'Downloading…', cls: '', busy: true };
      case 'done': return { text: '✓ In Foxtrot', cls: 'fx-ok', busy: true };
      case 'duplicate': return { text: 'Already in library', cls: 'fx-ok', busy: true };
      case 'review': return { text: 'Needs review in Foxtrot', cls: 'fx-warn', busy: true };
      default: return { text: st.error || 'Error', cls: 'fx-err' };
    }
  }

  function render(btn, st) {
    const { text, cls, busy } = labelFor(st);
    btn.className = cls;
    btn.toggleAttribute('disabled', !!busy);
    btn.title = st?.title ? `${st.title}` : 'Add this song to Foxtrot';
    btn.replaceChildren(foxIcon(), document.createTextNode(text));
  }

  function currentKey() { return stateKey(location.href); }
  function currentItem() {
    const p = parseYouTubeUrl(location.href);
    return p && p.videoId ? p : null; // button only for single videos
  }

  function findHost() {
    const sels = isMusic
      ? ['ytmusic-player-bar .middle-controls-buttons', 'ytmusic-player-bar .right-controls', 'ytmusic-player-bar']
      : ['ytd-watch-metadata #top-level-buttons-computed', '#actions-inner #top-level-buttons-computed',
         'ytd-watch-metadata #actions', '#actions'];
    for (const s of sels) {
      const el = document.querySelector(s);
      if (el && el.offsetParent !== null) return el;
    }
    return null;
  }

  async function ensure() {
    const existing = document.getElementById(BTN_ID);
    if (!enabled || !currentItem()) { existing?.remove(); return; }
    const host = findHost();
    if (!host) return;
    addStyle();
    let btn = existing;
    if (!btn) {
      btn = document.createElement('button');
      btn.id = BTN_ID;
      btn.type = 'button';
      btn.addEventListener('click', onClick);
      render(btn, null);
    }
    if (btn.parentElement !== host) host.appendChild(btn);
    const key = currentKey();
    if (btn.dataset.key !== key) {
      btn.dataset.key = key;
      render(btn, null);
      const st = await browser.runtime.sendMessage({ type: 'getState', key }).catch(() => null);
      if (btn.dataset.key === key) render(btn, st);
    }
  }

  function onClick(e) {
    e.preventDefault();
    e.stopPropagation();
    const btn = e.currentTarget;
    render(btn, { phase: 'adding' });
    browser.runtime.sendMessage({ type: 'add', url: location.href }).catch(() =>
      render(btn, { phase: 'error', error: 'Foxtrot not running' }));
  }

  browser.runtime.onMessage.addListener((msg) => {
    if (msg.type !== 'state') return;
    const btn = document.getElementById(BTN_ID);
    if (btn && btn.dataset.key === msg.key) render(btn, msg.state);
  });

  function schedule() {
    clearTimeout(timer);
    timer = setTimeout(ensure, 150);
  }

  browser.storage.local.get('showButton').then((r) => {
    enabled = r.showButton !== false;
    ensure();
  });
  browser.storage.onChanged.addListener((ch) => {
    if (ch.showButton) { enabled = ch.showButton.newValue !== false; schedule(); }
  });

  window.addEventListener('yt-navigate-finish', schedule);
  new MutationObserver(schedule).observe(document.body, { childList: true, subtree: true });
})();
