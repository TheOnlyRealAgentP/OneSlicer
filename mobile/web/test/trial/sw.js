// Two jobs. 1) Web spaces like GitHub Pages cannot send the two headers a browser wants before it gives a page threads with shared memory:
// this adds them to the page's own files. 2) Everything is kept, so the page works without a network afterwards.
const KEEP = 'page-v1';
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil((async () => {
  for (const k of await caches.keys()) if (k.startsWith('page-') && k !== KEEP) await caches.delete(k);
  await self.clients.claim();
})()));
const isolated = r => {
  if (r.status === 0) return r;
  const h = new Headers(r.headers);
  h.set('Cross-Origin-Opener-Policy', 'same-origin'); h.set('Cross-Origin-Embedder-Policy', 'require-corp'); h.set('Cross-Origin-Resource-Policy', 'same-origin');
  return new Response(r.body, { status: r.status, statusText: r.statusText, headers: h });
};
self.addEventListener('fetch', e => {
  const u = new URL(e.request.url);
  if (e.request.method !== 'GET' || u.origin !== location.origin || !u.href.startsWith(self.registration.scope)) return;
  e.respondWith((async () => {
    const kept = await caches.open(KEEP), key = u.origin + u.pathname;
    try {   // the network first, so that a new version is taken at once; what is kept only helps out
      const r = await fetch(e.request, { cache: 'no-cache' });
      if (r.ok) e.waitUntil(kept.put(key, r.clone()));
      return isolated(r);
    } catch (err) {
      const k = await kept.match(key) || (e.request.mode === 'navigate' && await kept.match(self.registration.scope));
      if (k) return isolated(k);
      throw err;
    }
  })());
});
