export interface Route { name: string; params: string[] }

function parse(): Route {
  const h = (location.hash || '#/home').replace(/^#\/?/, '')
  const [name, ...rest] = h.split('/')
  return { name: name || 'home', params: rest.map((p) => { try { return decodeURIComponent(p) } catch { return p } }) }
}

class Router {
  route = $state<Route>(parse())
  constructor() {
    if (typeof window !== 'undefined') window.addEventListener('hashchange', () => (this.route = parse()))
  }
  go(...parts: (string | number)[]) {
    location.hash = '#/' + parts.map((p) => encodeURIComponent(String(p))).join('/')
  }
  back() { history.back() }
  get name() { return this.route.name }
}
export const router = new Router()

export const nav = {
  home: () => router.go('home'),
  search: () => router.go('search'),
  discover: () => router.go('discover'),
  library: (tab = 'tracks') => router.go('library', tab),
  downloads: () => router.go('downloads'),
  stats: () => router.go('stats'),
  settings: (section = '') => (section ? router.go('settings', section) : router.go('settings')),
  artist: (name: string) => router.go('artist', name),
  album: (artist: string, name: string) => router.go('album', artist, name),
  playlist: (id: number) => router.go('playlist', id),
  now: () => router.go('now'),
}
