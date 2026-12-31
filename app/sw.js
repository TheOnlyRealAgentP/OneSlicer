// 1. GitHub Pages cannot send the two headers that a browser wants before it gives a page threads: they are added here.
// 2. What the page has needed once is kept, so it works without a network. The files of one version and the icons lie in folders named
//    after their contents and never change, so they are taken from here first; only the start page is looked up anew.
// Other pages may live at the same address (user.github.io): only what carries this name is touched.
const V = '4d74879198a9', MINE = 'oneslicer-web-', NAME = MINE + V;
const kept = async key => { for (const n of await caches.keys()) if (n.startsWith(MINE)) { const r = await (await caches.open(n)).match(key); if (r) return r; } };
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil(self.clients.claim()));
const isolated = r => {
  if (!r || r.status === 0 || r.type === 'opaque') return r;
  const h = new Headers(r.headers);
  h.set('Cross-Origin-Opener-Policy', 'same-origin'); h.set('Cross-Origin-Embedder-Policy', 'require-corp'); h.set('Cross-Origin-Resource-Policy', 'same-origin');
  return new Response(r.body, { status: r.status, statusText: r.statusText, headers: h });
};
const fixed = u => ['v-', 'icons-'].some(f => u.href.startsWith(self.registration.scope + f));
// What is fetched goes to the page at once, and beside that into the box: the engine is compiled while it comes, and its progress can be seen.
const keep = (e, box, key, r) => { if (r.ok) e.waitUntil(box.put(key, r.clone()).catch(() => {})); return r; };
async function answer(e) {
  const req = e.request;
  const u = new URL(req.url), key = u.origin + u.pathname, box = await caches.open(NAME);
  if (fixed(u)) {
    const k = await kept(key); if (k) return k;
    return keep(e, box, key, await fetch(req));
  }
  // the start page: the newest there is, but a slow or missing network does not hold up what is kept
  const k = await kept(key) ?? (req.mode === 'navigate' ? await kept(self.registration.scope) : null);
  const now = fetch(req, { cache: 'no-cache' }).then(r => keep(e, box, key, r));
  if (!k) return now;
  return Promise.race([now.then(r => r.ok ? r : k, () => k), new Promise(r => setTimeout(r, 3000, k))]);
}
// 3. Nothing is sent: whatever is not a request for a file of this page is refused.
// 4. move.html opens a window of the page's other address and talks to it, which a page with the two headers cannot. It needs no threads.
const alone = u => new URL(u).pathname === new URL('move.html', self.registration.scope).pathname;
self.addEventListener('fetch', e => {
  if (e.request.method !== 'GET' && e.request.url.startsWith(self.registration.scope)) return e.respondWith(Response.error());
  if (e.request.method === 'GET' && e.request.url.startsWith(self.registration.scope)) e.respondWith(alone(e.request.url) ? answer(e) : answer(e).then(isolated));
});
// The page says what it needs once it runs; older versions go when this one is complete.
self.addEventListener('message', e => {
  if (!e.data?.keep) return;
  e.waitUntil((async () => {
    // all of it into the box of this version, because the older boxes go: what one of them has already is copied, not fetched again
    const box = await caches.open(NAME);
    for (const f of e.data.keep) {
      const u = new URL(f, self.registration.scope), key = u.origin + u.pathname; if (await box.match(key)) continue;
      const r = (fixed(u) ? await kept(key) : null) ?? await fetch(u, fixed(u) ? {} : { cache: 'no-cache' }); if (!r.ok) throw new Error(key + ': ' + r.status); await box.put(key, r);
    }
    if (e.data.keep.some(f => f.includes('v-' + V))) for (const n of await caches.keys()) if (n.startsWith(MINE) && n !== NAME) await caches.delete(n);
    e.source?.postMessage({ kept: true });
  })());
});
