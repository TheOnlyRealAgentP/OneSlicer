// 1. GitHub Pages cannot send the two headers that a browser wants before it gives a page threads: they are added here.
// 2. What the page has needed once is kept, so it works without a network. The files of one version and the icons lie in folders named
//    after their contents and never change, so they are taken from here first; only the start page is looked up anew.
// Other pages may live at the same address (user.github.io): only what carries this name is touched.
const V = '@VERSION@', MINE = 'oneslicer-web-', NAME = MINE + V;
// An update only fetches what is new: for each earlier version the files that are still the same. They are taken from its box, under their new address.
const SAME = @SAME@;
const fromBefore = async (key, name = key.slice(self.registration.scope.length)) => {
  const file = name.startsWith(`v-${V}/`) ? name.slice(V.length + 3) : null; if (!file) return null;
  for (const [was, files] of Object.entries(SAME)) if (files.includes(decodeURIComponent(file)) && await caches.has(MINE + was)) { const r = await (await caches.open(MINE + was)).match(`${self.registration.scope}v-${was}/${file}`); if (r) return r; }
  return null;
};
// 5. The largest files also lie there packed with brotli, a third smaller than with gzip. The web space cannot say so, so no browser unpacks them: a small
// program of ours does (../unpack), while they come. When anything about that fails the usual file is fetched, and from then on always.
const PACKED = @PACKED@, PLAIN = self.registration.scope + 'plain';
let unpacker = null, usual = false;
async function unpacked(box, key) {
  // only of this version: the sums of another one are others
  const at = `${self.registration.scope}v-${V}/`, file = key.startsWith(at) ? key.slice(at.length) : ''; if (!PACKED[file] || usual || await box.match(PLAIN)) return null;
  const plain = () => { usual = true; return box.put(PLAIN, new Response('')).catch(() => {}); };
  try {
    unpacker ??= fetch(`${self.registration.scope}v-${V}/unpack.wasm`).then(r => WebAssembly.instantiateStreaming(r)).then(r => r.instance.exports);
    const [u, r] = await Promise.all([unpacker, fetch(key + '.br')]); if (!r.ok || !r.body) return null;
    const s = u.begin(), give = (piece, out) => {
      try {
        // first the room, then the memory: it is another one when the room made it grow
        const at = u.room(piece.length); new Uint8Array(u.memory.buffer, at, piece.length).set(piece);
        const n = u.push(s); if (n < 0 || !piece.length && (u.sum() >>> 0) !== PACKED[file]) throw new Error(`${file} could not be unpacked`);
        if (n) out.enqueue(new Uint8Array(u.memory.buffer, u.out(), n).slice());
      } catch (e) { unpacker = null; plain(); throw e; }
    };
    return new Response(r.body.pipeThrough(new TransformStream({ transform: (p, out) => { if (p.length) give(p, out); }, flush: out => give(new Uint8Array(0), out) })), { headers: { 'content-type': 'application/wasm' } });
  } catch { unpacker = null; await plain(); return null; }
}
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
    const old = await fromBefore(key); if (old) return keep(e, box, key, old);
    return keep(e, box, key, await unpacked(box, key) ?? await fetch(req));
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
      const r = (fixed(u) ? await kept(key) ?? await fromBefore(key) ?? await unpacked(box, key) : null) ?? await fetch(u, fixed(u) ? {} : { cache: 'no-cache' }); if (!r.ok) throw new Error(key + ': ' + r.status); await box.put(key, r);
    }
    // what somebody needed once (letters, a plate, the program for STEP files) goes along when it is still the same
    for (const [was, files] of Object.entries(SAME)) if (await caches.has(MINE + was)) {
      const old = await caches.open(MINE + was), from = `${self.registration.scope}v-${was}/`;
      for (const q of await old.keys()) { const file = q.url.startsWith(from) ? q.url.slice(from.length) : '', to = `${self.registration.scope}v-${V}/${file}`; if (file && files.includes(decodeURIComponent(file)) && !await box.match(to)) { const r = await old.match(q); if (r) await box.put(to, r); } }
    }
    if (e.data.keep.some(f => f.includes('v-' + V))) for (const n of await caches.keys()) if (n.startsWith(MINE) && n !== NAME) await caches.delete(n);
    e.source?.postMessage({ kept: true });
  })());
});
