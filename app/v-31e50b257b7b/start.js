// The only script of the page itself besides the engine's worker: it checks what the browser can do, has the service worker send the two
// headers that threads need, and starts the page, which is written in Rust (../pagekit).
// The first visit loads the page twice (see below), and the browser may keep the first one and show it again when the person reloads: it would
// say "Starting" for ever, because its work was done by the second. So it loads itself once more then.
let left = false;
addEventListener('pageshow', e => { if (e.persisted && left) location.reload(); });
// The browser says once that the page can be installed as an app: the Models page offers it then, nothing else does.
addEventListener('beforeinstallprompt', e => { e.preventDefault(); window.installer = e; document.dispatchEvent(new Event('installable')); });
addEventListener('appinstalled', () => { delete window.installer; document.dispatchEvent(new Event('installable')); });
const base = new URL('.', import.meta.url).href, root = document.baseURI, q = new URLSearchParams(location.search);
const never = (title, text) => { const s = document.querySelector('#side section'); s.className = 'wait'; s.setAttribute('role', 'alert'); s.removeAttribute('aria-busy'); s.innerHTML = '<h2></h2><p></p>'; s.querySelector('h2').textContent = title; s.querySelector('p').textContent = text; };
// one function with the older kind of exceptions, one with 128-bit numbers: the engine is made of both
const can = bytes => { try { return WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, ...bytes])); } catch { return false; } };
const exceptions = can([1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 10, 8, 1, 6, 0, 6, 64, 25, 11, 11]);

async function go() {
  if (typeof WebAssembly !== 'object') return never('This browser runs no WebAssembly', 'The slicing engine needs it. On a computer that belongs to a school or a company it may be turned off by the people who look after it.');
  if (!exceptions || !window.CSS?.supports('selector(:has(a))') || !window.DecompressionStream || !window.OffscreenCanvas || !HTMLCanvasElement.prototype.transferControlToOffscreen)
    return never('This browser is too old', 'The page needs Chrome or Edge 105, Firefox 121, Safari 17, or newer ones. Update the browser and open the page again.');
  if ('serviceWorker' in navigator && !q.has('nosw')) {
    try {
      const sw = await navigator.serviceWorker.register(new URL('sw.js', root), { updateViaCache: 'none' });
      // Another version was here before: the new service worker knows what it need not fetch again (sw.js), so it takes over first. Its own box is there
      // as soon as it has answered once.
      if (navigator.serviceWorker.controller && !await caches.has('oneslicer-web-' + base.match(/v-([0-9a-f]+)\/$/)?.[1])) {
        const ready = async () => { await sw.update(); const next = sw.installing ?? sw.waiting; if (next) await new Promise(r => { const on = () => ['activated', 'redundant'].includes(next.state) && r(); next.addEventListener('statechange', on); on(); }); };
        await Promise.race([ready().catch(() => {}), new Promise(r => setTimeout(r, 12000))]);
      }
      // the headers count from the next load on, also after a forced reload: once more, but never in a circle
      const last = 'oneslicer-web.reloaded';
      if (!crossOriginIsolated && Date.now() - (sessionStorage[last] ?? 0) > 20000) {
        await Promise.race([navigator.serviceWorker.ready, new Promise(r => setTimeout(r, 5000))]);
        sessionStorage[last] = Date.now(); left = true; location.reload(); return;
      }
    } catch (e) { console.log('no service worker: ' + e.message); }
  }
  const kind = q.get('kind') ?? (crossOriginIsolated ? 'mt' : 'st'), cores = navigator.hardwareConcurrency || 2;
  // more than 8 threads bring little and take memory; with 4 GB or less, 4 are enough. iPhones and iPads do not tell how much they have, and end a
  // page that takes more than they like.
  const apple = /iPhone|iPad/.test(navigator.userAgent) || /Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1;
  const threads = kind === 'st' ? 1 : Number(q.get('threads')) || Math.min(cores, (navigator.deviceMemory ?? 8) <= 4 || apple ? 4 : 8);
  const page = await import('./page.js');
  // once more when it was torn on its way: then it comes as the usual file (sw.js)
  const part = () => page.default({ module_or_path: new URL('page_bg.wasm', base) });
  await part().catch(part);
  page.start(base, kind, threads);
}
go().catch(e => never('The page could not be started', String(e?.message ?? e)));
