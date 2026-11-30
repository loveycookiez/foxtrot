// Mock of the Foxtrot local API with fake download progress.
// Run: node dev/mock-server.mjs [port]   (token: "test-token")
import http from 'node:http';
import { pathToFileURL } from 'node:url';

export const TOKEN = 'test-token';

export function createMock({ tickMs = 400 } = {}) {
  const jobs = new Map();
  let n = 0;
  const playlists = [{ id: 1, name: 'Favorites' }, { id: 2, name: 'Road & Trip' }];

  setInterval(() => {
    for (const j of jobs.values()) {
      if (j.status === 'done' || j.status === 'needsReview') continue;
      j.progress = Math.min(100, j.progress + 25);
      j.status = j.progress >= 100 ? (j.title.includes('review') ? 'needsReview' : 'done')
        : j.progress > 50 ? 'downloading' : 'matching';
    }
  }, tickMs).unref();

  return http.createServer((req, res) => {
    const u = new URL(req.url, 'http://x');
    const send = (code, obj) => {
      res.writeHead(code, { 'content-type': 'application/json' });
      res.end(JSON.stringify(obj));
    };
    const authed = req.headers['x-foxtrot-token'] === TOKEN;
    if (u.pathname === '/api/ping') return send(200, { app: 'foxtrot', version: '0.0-mock', authed });
    if (!authed) return send(401, { error: 'bad token' });
    if (u.pathname === '/api/playlists') return send(200, playlists);
    if (u.pathname === '/api/jobs') {
      const ids = (u.searchParams.get('ids') || '').split(',');
      return send(200, ids.map((id) => jobs.get(id)).filter(Boolean));
    }
    if (u.pathname === '/api/add' && req.method === 'POST') {
      let body = '';
      req.on('data', (c) => (body += c));
      req.on('end', () => {
        const { url } = JSON.parse(body || '{}');
        if (!url) return send(400, { error: 'missing url' });
        if (url.includes('DUPLICATE0')) return send(200, { title: 'Dup', count: 1, jobIds: [], duplicates: 1 });
        const id = 'job' + ++n;
        const title = url.includes('REVIEW00000') ? 'Song to review' : 'Mock Song';
        jobs.set(id, { id, status: 'queued', progress: 0, title, artist: 'Mock', error: null, trackId: null });
        send(200, { title, count: 1, jobIds: [id], duplicates: 0 });
      });
      return;
    }
    send(404, { error: 'not found' });
  });
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const port = Number(process.argv[2]) || 47823;
  createMock().listen(port, '127.0.0.1', () => console.log('mock Foxtrot on', port, 'token', TOKEN));
}
