// What the page tests share: a plain web server like GitHub Pages (no special headers, gzip, a path below the top) and a browser with helpers.
import puppeteer from 'puppeteer-core';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { home } from './home.mjs';
export const o = {}; for (let i = 2; i < process.argv.length; i++) { const k = process.argv[i].slice(2); o[k] = process.argv[i + 1]?.startsWith('--') || i + 1 === process.argv.length ? true : process.argv[++i]; }
const types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.txt': 'text/plain; charset=utf-8', '.webmanifest': 'application/manifest+json' };
export const PREFIX = '/OneSlicer/app/';
export async function serve(dir) {
  const zip = new Map(), s = { sent: 0, asked: [], down: false, rate: 0, latency: 0, lines: 0, dir: path.resolve(dir) };   // rate: bytes in a second, 0 for as fast as it goes; latency: ms until the first of them
  const server = http.createServer((q, r) => {
    const u = decodeURIComponent(new URL(q.url, 'http://x').pathname);
    if (s.down) return q.socket.destroy();
    s.asked.push(u);
    if (s.missing?.test(u)) { r.statusCode = 404; return r.end('404'); }
    const p = path.join(s.dir, u.startsWith(PREFIX) ? u.slice(PREFIX.length - 1).replace(/\/$/, '/index.html') : '/no');
    if (!p.startsWith(s.dir) || !fs.existsSync(p) || fs.statSync(p).isDirectory()) { r.statusCode = 404; return r.end('404'); }
    const plain = /\.(pack|png|woff2)$/.test(p), key = p + fs.statSync(p).mtimeMs;
    if (!plain && !zip.has(key)) zip.set(key, zlib.gzipSync(fs.readFileSync(p), { level: 6 }));
    const body = plain ? fs.readFileSync(p) : zip.get(key); s.sent += body.length;
    r.setHeader('Content-Type', types[path.extname(p)] ?? 'application/octet-stream'); r.setHeader('Cache-Control', 'max-age=600');
    if (!plain) r.setHeader('Content-Encoding', 'gzip');
    if (!s.rate) return r.end(body);
    // all that is on its way at a time shares the line
    let at = 0, over = false; const end = () => { if (!over) s.lines--; over = true; }; r.on('close', end);
    const part = () => { if (r.destroyed) return; const n = Math.ceil((s.rate || 1e9) / 20 / s.lines); r.write(body.subarray(at, at += n)); if (at < body.length) setTimeout(part, 50); else { r.end(); end(); } }; s.lines++; setTimeout(part, s.latency);
  }).listen(0, '127.0.0.1');
  await new Promise(r => server.on('listening', r));
  s.url = `http://127.0.0.1:${server.address().port}${PREFIX}`; s.stop = () => { server.closeAllConnections(); server.close(); };
  return s;
}
/** the design tool and the makers are asked beside the other orders: all of that is answered */
export const answered = async p => { const w = p.workers().find(w => /\/worker\.js/.test(w.url())); for (let n = 0; w && n < 2400 && await w.evaluate(() => self.peek().besides > 0).catch(() => false); n++) await new Promise(r => setTimeout(r, 50)); };
/** from dark to light and back, in the box "Look" */
export async function turn(p) {
  const to = await p.evaluate(() => getComputedStyle(document.documentElement).colorScheme) === 'dark' ? 'light' : 'dark';
  await press(p, '#shade'); await has(p, '#shade-' + to); await p.evaluate(to => document.querySelector('#shade-' + to).click(), to); await p.keyboard.press('Escape'); await p.waitForFunction(() => !document.querySelector('dialog[open]'));
}
// Some things may take ten minutes on a busy computer. But when the page has nothing to do and nothing on it changes any more, what a test waits for
// will not come: then it says so, with what the page shows, and the round goes on.
const REST = 100e3;
const atRest = async p => {
  const of = await p.evaluate(() => { const b = document.body; if (b?.dataset.busy === undefined) return null; return { busy: b.dataset.busy !== '' || !!document.querySelector('.main.stop, .busy, #work, [aria-busy=true]'), shows: JSON.stringify({ ...b.dataset }) + b.innerText, tab: b.dataset.tab, go: document.querySelector('#go')?.innerText, notes: document.querySelector('.notes')?.innerText, box: document.querySelector('dialog[open]')?.innerText.slice(0, 200) }; });
  if (!of || of.busy) return null;
  for (const k of p.workers()) if (/\/worker\.js/.test(k.url())) { const e = await k.evaluate(() => self.peek?.()); if (e?.queue?.length || e?.slicing || e?.besides) return null; }
  return of;
};
const unlessAtRest = (p, f, waits) => {
  let over = false; waits.then(() => { over = true; }, () => { over = true; });
  const watch = async () => {
    for (let was = '', since = Date.now(); !over;) {
      await new Promise(r => setTimeout(r, 2000)); if (over) return waits;
      const now = await atRest(p).catch(() => null); if (!now || now.shows !== was) { was = now?.shows ?? ''; since = Date.now(); continue; }
      if (Date.now() - since > REST) { const { shows, ...rest } = now; throw new Error(`the page is at rest, so this will not come: ${String(f).replace(/\s+/g, ' ').slice(0, 200)}; it shows ${JSON.stringify(rest).slice(0, 500)}`); }
    }
    return waits;
  };
  return Promise.race([waits, watch()]);
};
export async function browser({ width = 1366, height = 768, touch = false, args = [], profile, prefs, language = 'en-GB', ...more } = {}) {   // a place that measures in mm
  const dir = profile ?? fs.mkdtempSync(path.join(o.tmp, 'profile-')), down = fs.mkdtempSync(path.join(o.tmp, 'down-'));
  if (prefs) { fs.mkdirSync(path.join(dir, 'Default'), { recursive: true }); fs.writeFileSync(path.join(dir, 'Default/Preferences'), JSON.stringify(prefs)); }
  const b = await puppeteer.launch({ executablePath: o.chrome, headless: true, env: home(dir), userDataDir: dir, protocolTimeout: 900e3, defaultViewport: { width, height, hasTouch: touch, isMobile: touch, deviceScaleFactor: touch ? 2 : 1 },
    args: ['--no-first-run', '--disable-extensions', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--disable-background-timer-throttling', `--accept-lang=${language}`, ...args], ...more });
  // the same for everything that is waited for
  let kind = Object.getPrototypeOf((await b.pages())[0]); while (!Object.hasOwn(kind, 'waitForFunction')) kind = Object.getPrototypeOf(kind); if (!kind.calm) { const w = kind.waitForFunction; kind.calm = true; kind.waitForFunction = function (f, x, ...a) { const r = w.call(this, f, { polling: 60, ...x }, ...a); return (x?.timeout ?? 0) > REST ? unlessAtRest(this, f, r) : r; }; }
  const c = await b.target().createCDPSession(); await c.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: down, eventsEnabled: true });
  b.down = down; b.dir = dir; b.end = async () => { await b.close(); if (!profile) fs.rmSync(dir, { recursive: true, force: true }); fs.rmSync(down, { recursive: true, force: true }); };
  return b;
}
export async function open(b, url, q = '') {
  const p = (await b.pages())[0] ?? await b.newPage(); p.log = [];
  p.on('console', m => p.log.push(m.text())); p.on('pageerror', e => p.log.push('page error: ' + e.message));
  await p.evaluateOnNewDocument(() => { delete window.showSaveFilePicker; });   // the dialog of the system cannot be used by a test
  await p.goto(url + q, { waitUntil: 'load' });
  return p;
}
// looks every 60 ms and not with every picture: on a busy computer the browser may draw none for a long time
// (the first visit loads itself once more, into another frame: then it looks again)
export const has = async (p, sel, t = 120e3) => { const until = Date.now() + t; for (;;) try { return await seen(p, sel, until - Date.now()); } catch (e) { if (!/detached|destroyed/.test(e.message) || Date.now() > until) throw e; await new Promise(r => setTimeout(r, 200)); } };
const seen = async (p, sel, t) => { await p.waitForFunction(q => { const e = document.querySelector(q); if (!e) return false; if (document.body.dataset.phone && document.body.dataset.sheet === '0' && e.closest('#side')) return true;   /* in the closed sheet of a phone: press opens it */ const s = getComputedStyle(e), r = e.getBoundingClientRect(); return s.visibility !== 'hidden' && s.visibility !== 'collapse' && r.width > 0 && r.height > 0; }, { timeout: t, polling: 60 }, sel).catch(e => { throw new Error(`Waiting for ${sel}: ${e.message}`); }); return p.$(sel); };
export const idle = (p, t = 300e3) => p.waitForFunction(() => document.body.dataset.busy === '' && !document.querySelector('.main.stop') && !document.querySelector('#side .wait[aria-busy]'), { timeout: t, polling: 50 });
/// what was pressed shows a moment later, and on a busy computer a longer one: looked at again and again until it is so
export const soon = async (f, t = 20e3) => { for (const end = Date.now() + t; ;) try { return await f(); } catch (e) { if (Date.now() > end) throw e; await new Promise(r => setTimeout(r, 80)); } };
/// until the view has come to where it goes: to the part, and not past it to the plate of a printer that was just chosen
export const arrived = async (p, t = 30e3) => { for (const end = Date.now() + t; Date.now() < end; await new Promise(r => setTimeout(r, 80))) { const w = p.workers().find(w => /\/worker\.js/.test(w.url())), e = await w?.evaluate(() => self.peek()).catch(() => null); if (e && !e.due && !e.going && !e.queue.length) return; } throw new Error('the view never comes to rest'); };
/// the middle of the view, where the part is
export const viewBox = async p => { await idle(p); await arrived(p); return (await p.$('#view')).boundingBox(); };
export const middle = async p => { const r = await viewBox(p); return [r.x + r.width / 2, r.y + r.height / 2]; };
export const text = (p, sel) => p.$eval(sel, e => e.innerText).catch(() => null);
// One real click in the middle of a control, when it is in sight and nothing covers it. (The page draws its areas anew when something changes;
// puppeteer's own click can then fail after it has clicked, and a second one would press what is there by then.)
export const press = async (p, sel) => {
  // a busy computer may draw no picture for seconds, and until then nothing moves: a place counts when nothing is on its way any more
  for (const began = Date.now(); ;) {
    if (await p.evaluate(sel => { const b = document.body.dataset, e = document.querySelector(sel), open = b.phone && b.sheet === '0' && e?.closest('#side') && !document.querySelector('dialog[open]'); if (open) document.querySelector('#grip').click(); return open; }, sel))
      for (let was = '', same = 0; same < 4;) { const now = await p.evaluate(() => { const r = document.querySelector('#side').getBoundingClientRect(); return `${r.x},${r.y},${r.height}`; }); same = now === was ? same + 1 : 0; was = now; await new Promise(r => setTimeout(r, 60)); }
    // what Easy keeps folded is opened first, as a person does
    await p.evaluate(sel => { const f = document.querySelector('#more-part[aria-expanded=false]'); if (f && !document.querySelector(sel) && !document.querySelector('dialog[open]')) f.click(); }, sel);
    await p.evaluate(sel => { const e = document.querySelector(sel), f = document.querySelector('#printer-fold[aria-expanded=false]'); if (f?.offsetParent && e?.closest('.details.folded') && !document.querySelector('dialog[open]')) f.click(); }, sel);
    await has(p, sel);
    const at = await p.evaluate(sel => { const e = document.querySelector(sel); if (!e) return null; const way = document.getAnimations().find(a => a instanceof CSSTransition && a.playState === 'running' && !a.effect.target.closest(sel)); if (way) return { by: `${way.effect.target.id || way.effect.target.className} still moves` }; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2, on = document.elementFromPoint(x, y); return on && (e.contains(on) || on.contains(e)) ? [x, y] : { by: on ? `${on.tagName} ${on.id} ${on.className} "${(on.innerText ?? '').slice(0, 60)}"` : 'nothing', at: [r.x, r.y, r.width, r.height].map(Math.round), panel: [document.querySelector('#side').scrollTop, innerHeight], tab: document.body.dataset.tab, busy: document.body.dataset.busy, dialog: document.querySelector('dialog').open }; }, sel);
    if (Array.isArray(at)) return p.mouse.click(...at);
    if (Date.now() - began > 30e3) throw new Error(`${sel} is covered or out of sight: ${JSON.stringify(at)}`);
    await new Promise(r => setTimeout(r, 50));
  }
};
export async function printer(p, word, name) {
  if (!await p.$('dialog[open] #query')) await press(p, '#side [data-do=printer]');
  await has(p, '#query'); await p.$eval('#query', e => e.select()); await p.type('#query', word);
  await p.waitForFunction(n => [...document.querySelectorAll('#hits button span')].some(e => e.textContent === n), { timeout: 30e3 }, name);
  await (await p.evaluateHandle(n => [...document.querySelectorAll('#hits button')].find(e => e.querySelector('span').textContent === n), name)).click();
  await p.waitForFunction(() => !document.querySelector('dialog[open]')); await idle(p);
}
// files are handed over in the browser's own time: the page has dealt with them when one more job is done
const done = p => p.evaluate(() => Number(document.body.dataset.done ?? 0));
export async function give(p, ...files) { const n = await done(p); await (await p.$('#file')).uploadFile(...files); await p.waitForFunction(n => Number(document.body.dataset.done) > n, { timeout: 600e3, polling: 50 }, n); await idle(p); }
export async function saved(b, t = Number(o.patience) || 120e3) {
  for (const end = Date.now() + t; Date.now() < end; await new Promise(r => setTimeout(r, 100))) { const f = fs.readdirSync(b.down).filter(x => !x.endsWith('.crdownload')); if (f.length) return path.join(b.down, f[0]); }
  throw new Error('nothing was saved');
}

/// The pointer held down from one place to another, slowly enough for the page to follow.
export const drag = async (p, a, b) => { await p.mouse.move(...a); await p.mouse.down(); await new Promise(r => setTimeout(r, 350)); for (let i = 1; i <= 12; i++) { await p.mouse.move(a[0] + (b[0] - a[0]) * i / 12, a[1] + (b[1] - a[1]) * i / 12); await new Promise(r => setTimeout(r, 25)); } await p.mouse.up(); await new Promise(r => setTimeout(r, 350)); await idle(p); };
