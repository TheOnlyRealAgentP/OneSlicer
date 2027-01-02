// The tests of the page's two addresses: what a browser keeps at one of them is taken along to the other, through a window or a file. Two servers with
// the same page stand for the two addresses ("?place=", web/pagekit/src/place.rs). Run by page.mjs.
import { serve, open, has, idle, press, give, printer, text, o, soon } from './drive.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// all that a page keeps, the files as sums of their bytes
const all = p => p.evaluate(async () => {
  const out = {}, base = new URL('.', location).href; for (let i = 0; i < localStorage.length; i++) out['line ' + localStorage.key(i)] = localStorage[localStorage.key(i)];
  for (const n of ['oneslicer-recent', 'oneslicer-plates', 'oneslicer-design', 'oneslicer-stock']) { if (!await caches.has(n)) continue; const b = await caches.open(n); for (const k of await b.keys()) { const d = new Uint8Array(await (await b.match(k)).arrayBuffer()); out[`${n}/${k.url.slice(base.length)}`] = `${d.length} ${d.reduce((h, v) => (h * 31 + v) >>> 0, 7)}`; } } return out;
});
/// puts something into the storage of a page's address, as the page itself does
const put = (p, lines, files) => p.evaluate(async (lines, files) => { for (const [k, v] of Object.entries(lines)) localStorage['oneslicer-web.' + k] = typeof v === 'string' ? v : JSON.stringify(v); for (const [k, v] of Object.entries(files)) { const [box, ...at] = k.split('/'); await (await caches.open(box)).put('./' + at.join('/'), new Response(typeof v === 'number' ? new Uint8Array(v).map((_, i) => i * 7) : v)); } }, lines, files);
const preset = (name, more = {}) => JSON.stringify({ name, from: 'User', inherits: '0.20mm Standard @BBL A1', ...more });
const spool = (id, number, brand) => ({ id, number, brand, kind: 'PLA', name: 'Basic', color: '#112233', full: 1000, left: 700, changed: 1700000000 + number });

export default () => {
  /// both addresses, with their service workers at work: a window between two pages is only possible because those leave move.html alone
  const both = async (b, s) => {
    const t = await serve(s.dir), [old, now] = [s, t].map(x => x.url.replace('127.0.0.1', 'localhost')), at = (place, other) => `?place=${place}&other=${other}`, close = t.stop; const p = await open(b, old, at('old', now)); await has(p, 'dialog[open] #query', 120e3); await printer(p, 'a1', 'Bambu Lab A1'); await idle(p); const q = await b.newPage(); await q.goto(now + at('new', old)); await has(q, 'dialog[open] #query', 120e3); await wait(500); assert.ok(await q.evaluate(() => crossOriginIsolated && !!navigator.serviceWorker.controller)); return { p, q, old, now, oldq: at('old', now), newq: at('new', old), close };
  };
  const moves = async (b, now) => { const t = await b.waitForTarget(t => t.url().startsWith(now + 'move.html'), { timeout: 60e3 }); return t.page(); }, said = (p, re, ms = 60e3) => p.waitForFunction(s => new RegExp(s).test(document.querySelector('#moving')?.innerText ?? ''), { timeout: ms, polling: 60 }, re.source).catch(async () => assert.fail(`not said: ${re} but: ${await text(p, '#moving')}`));
  const LINES = { presets: { 'process/Mine.json': preset('Mine'), 'process/Mine.info': 'sync_info = \n', 'filament/My PLA.json': preset('My PLA') }, prices: { power: 0.31 }, prints: ['m1'], network: { secret: 'k-e-y' } };
  const FILES = { 'oneslicer-plates/plates/My%20plate.png': 5000, 'oneslicer-stock/stock/spools.json': JSON.stringify({ version: 1, spools: [spool('s1', 1, 'Inland'), spool('s2', 2, 'Bambu')], next: 3 }), 'oneslicer-stock/stock/pictures/x1.png': 900, 'oneslicer-design/design/design.json': '{"a":1}', 'oneslicer-design/design/m1.bin': 70000 };
  return {
    async moves(b, s) {   // from the first address to the new one, through a window; then once more, where nothing comes twice
      const { p, q, old, now, newq, close } = await both(b, s); await give(p, path.join(path.resolve(o.models), 'cube20.stl')); await idle(p); await q.close();
      // the quiet line: nobody is sent away
      assert.match(await text(p, '.address'), /OneSlicer Lite has a new address: oneslicer3d\.com\. This one keeps working/); assert.equal(await p.evaluate(() => [...document.querySelectorAll('a[href*=wiki]')].every(a => a.getAttribute('href').startsWith('../wiki/'))), true); await p.$eval('.address', e => e.scrollIntoView({ block: 'end' })); await p.screenshot({ path: `${o.shots}/address.png` });
      await put(p, LINES, FILES); const before = await all(p); await press(p, '#address-take'); const m = await (await b.waitForTarget(t => t.url().startsWith(old + 'move.html'), { timeout: 60e3 })).page(); await m.bringToFront(); await has(m, '#m-go');
      assert.equal(await m.evaluate(() => crossOriginIsolated), false); const what = await text(m, '#moving'); for (const w of ['Printer, material and settings', '2 presets of your own', '2 spools', '1 model you opened before', '1 picture or model of your build plate', 'Your last design', 'The connection to your printer, too', 'Nothing is deleted here']) assert.ok(what.includes(w), `${w}: ${what}`); assert.equal(await m.$eval('#m-keys', e => e.checked), false); await m.screenshot({ path: `${o.shots}/move-offer.png` }); await m.setViewport({ width: 390, height: 844, isMobile: true, hasTouch: true, deviceScaleFactor: 2 }); await m.screenshot({ path: `${o.shots}/move-phone.png` }); assert.ok(await m.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'nothing sticks out'); await m.setViewport({ width: 1366, height: 768 });
      await press(m, '#m-go'); const n = await moves(b, now); await said(n, /These are here now/); await said(m, /at the new address now\. Nothing was deleted/); await n.bringToFront(); await n.screenshot({ path: `${o.shots}/move-done.png` }); assert.match(await text(n, '#moving'), /Connect your printer once more/);
      const here = await all(n), gone = Object.keys(before).filter(k => !/line oneslicer-web\.(network|stock|address|design-stopped)$/.test(k) && here[k] !== before[k] && !/spools\.json|prints\.json|line/.test(k)); assert.deepEqual(gone, [], 'every file is there, byte for byte'); assert.equal(here['line oneslicer-web.network'], undefined, 'the key only when it is ticked');
      for (const k of ['presets', 'prices', 'prints']) assert.deepEqual(JSON.parse(here['line oneslicer-web.' + k]), LINES[k], k); assert.deepEqual(await all(p), before, 'nothing changed at the old address');
      // the page there finds it all
      await n.goto(now + newq); await has(n, '#printer'); await idle(n); assert.match(await text(n, '#printer'), /A1/); assert.equal(await n.$('.address'), null, 'no line at the new address'); await press(n, '#h-about, [data-do=about]').catch(() => {}); assert.equal(await n.evaluate(() => JSON.parse(localStorage['oneslicer-web.recent']).length), 1);
      // once more, with the key; a preset of that name was changed at the new address meanwhile
      await put(n, { presets: { ...LINES.presets, 'process/Mine.json': preset('Mine', { wall_loops: '5' }) } }, { 'oneslicer-plates/plates/My%20plate.png': 4000 }); await n.close(); await m.reload(); await has(m, '#m-keys'); await m.$eval('#m-keys', e => e.click()); await press(m, '#m-go'); const n2 = await moves(b, now); await said(n2, /These are here now/); const t2 = await text(n2, '#moving');
      assert.match(t2, /Another “Mine” was here already\. The one that came is called “Mine \(old address\)”/); assert.match(t2, /Another “My plate\.png” was here already/); assert.match(t2, /The printer and the settings you chose here stay chosen/); assert.match(t2, /A design is open here already/); const z = await all(n2), l = JSON.parse(z['line oneslicer-web.presets']); assert.deepEqual(Object.keys(l).sort(), ['filament/My PLA.json', 'process/Mine (old address).info', 'process/Mine (old address).json', 'process/Mine.info', 'process/Mine.json']); assert.equal(JSON.parse(l['process/Mine.json']).wall_loops, '5'); assert.equal(JSON.parse(z['line oneslicer-web.network']).secret, 'k-e-y');
      assert.equal(JSON.parse(await n2.evaluate(async () => (await (await caches.open('oneslicer-stock')).match('./stock/spools.json')).text())).spools.length, 2, 'no spool twice'); await n2.screenshot({ path: `${o.shots}/move-again.png` }); await n2.close(); await m.close();
      // the line goes for good
      await p.bringToFront(); await press(p, '#address-hide'); await wait(200); await soon(async () => assert.equal(await p.$('.address'), null)); await p.reload(); await has(p, '#printer'); await idle(p); assert.equal(await p.$('.address'), null); close(); return p;
    },
    async movesfile(b, s) {   // a school that blocks windows: the same through a file
      const { p, q, old, now, oldq, newq, close } = await both(b, s); await put(p, LINES, FILES); await p.goto(old + 'move.html' + oldq); await has(p, '#m-go'); await p.evaluate(() => { window.open = () => null; }); await press(p, '#m-go'); await said(p, /did not open the window\. Save your things as a file/);
      await press(p, '#m-save'); await said(p, /in the file OneSlicer-things\.zip/); const f = path.join(b.down, 'OneSlicer-things.zip'); for (let i = 0; i < 100 && !fs.existsSync(f); i++) await wait(100); assert.ok(!fs.readFileSync(f).includes('k-e-y'), 'no key in it'); await p.screenshot({ path: `${o.shots}/move-saved.png` });
      await q.goto(now + 'move.html' + newq); await has(q, '#m-open'); const bad = path.join(o.tmp, 'other.zip'); fs.writeFileSync(bad, 'PK'); await (await q.$('#m-file')).uploadFile(bad); await said(q, /not a file with saved things/);
      await (await q.$('#m-file')).uploadFile(f); await said(q, /These are here now/); const a = await all(p), z = await all(q); for (const k of Object.keys(FILES)) if (!/spools\.json/.test(k)) assert.equal(z[k], a[k], k); assert.deepEqual(JSON.parse(z['line oneslicer-web.presets']), LINES.presets); assert.ok(z['oneslicer-stock/stock/spools.json']); fs.rmSync(f); await p.goto(old + oldq); await has(p, '#printer'); await idle(p); close(); return p;
    },
    async movesnobody(b, s) {   // a page of somebody else gets nothing, and brings nothing
      const { p, q, old, now, oldq, newq, close } = await both(b, s); await put(p, LINES, FILES); const e = await serve(s.dir), x = await b.newPage(); await x.goto(e.url + 'source.html');
      await x.evaluate(u => { window.heard = []; addEventListener('message', m => window.heard.push(m.data)); window.w = open(u); }, old + 'move.html' + oldq); await wait(1500); await x.evaluate(() => { for (const t of [{ oneslicer: 'ready' }, { oneslicer: 'give', path: 'oneslicer-plates/plates/My%20plate.png' }]) window.w.postMessage({ text: JSON.stringify(t) }, '*'); }); await wait(1000); assert.deepEqual(await x.evaluate(() => window.heard), [], 'the old address says nothing');
      await x.evaluate(u => { window.heard = []; window.v = open(u); }, now + 'move.html' + newq + '#from'); for (let i = 0; i < 8; i++) { await wait(300); await x.evaluate(() => window.v.postMessage({ text: JSON.stringify({ oneslicer: 'offer', things: { lines: { 'oneslicer-web.prices': '{"power":9}' }, files: {} } }) }, '*')); }
      assert.equal(await q.evaluate(() => localStorage['oneslicer-web.prices'] ?? null), null, 'the new address takes nothing'); assert.deepEqual(await x.evaluate(() => window.heard), []); e.stop(); close(); return p;
    },
  };
};
