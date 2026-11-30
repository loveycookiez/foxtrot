const $ = (id) => document.getElementById(id);
const DEFAULTS = { port: 47823, token: '', playlistId: null, showButton: true, notify: true };

async function save() {
  const port = Number($('port').value) || DEFAULTS.port;
  await browser.storage.local.set({
    port,
    token: $('token').value.trim(),
    playlistId: $('playlistId').value ? Number($('playlistId').value) : null,
    showButton: $('showButton').checked,
    notify: $('notify').checked,
  });
  $('saved').textContent = 'Saved.';
}

async function loadPlaylists(selected) {
  const list = await browser.runtime.sendMessage({ type: 'playlists' });
  const sel = $('playlistId');
  sel.replaceChildren(sel.options[0]);
  for (const p of list || []) {
    const o = document.createElement('option');
    o.value = p.id;
    o.textContent = p.name;
    sel.appendChild(o);
  }
  sel.value = selected == null ? '' : String(selected);
}

async function test() {
  const st = $('status');
  await save();
  st.className = '';
  st.textContent = 'Testing…';
  const r = await browser.runtime.sendMessage({ type: 'ping' });
  if (r.ok) {
    st.className = 'ok';
    st.textContent = `Connected ✓ (Foxtrot ${r.version})`;
    loadPlaylists((await browser.storage.local.get('playlistId')).playlistId);
  } else {
    st.className = 'bad';
    st.textContent = r.reason === 'token' ? 'Bad token' : 'Not running';
  }
}

(async () => {
  const s = { ...DEFAULTS, ...(await browser.storage.local.get(Object.keys(DEFAULTS))) };
  $('port').value = s.port;
  $('token').value = s.token;
  $('showButton').checked = s.showButton;
  $('notify').checked = s.notify;
  loadPlaylists(s.playlistId);
  for (const id of ['port', 'token', 'playlistId', 'showButton', 'notify']) $(id).addEventListener('change', save);
  $('test').addEventListener('click', test);
})();
