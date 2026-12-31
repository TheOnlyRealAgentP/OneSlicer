// The tests of the printer's own build plate, run by page.mjs.
import { open, has, idle, press, printer, give, o } from './drive.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// the picture as numbers, small, once it stands still
const picture = async p => {
  const look = () => p.evaluate(() => { const c = document.querySelector('#view'), d = document.createElement('canvas'); d.width = 160; d.height = 100; const g = d.getContext('2d'); g.drawImage(c, 0, 0, 160, 100); return [...g.getImageData(0, 0, 160, 100).data]; });
  for (let i = 0, last = await look(); ; i++) { await wait(250); const now = await look(); if (i > 40 || differs(last, now) === 0) return now; last = now; }
};
const differs = (a, b) => { let n = 0; for (let i = 0; i < a.length; i += 4) if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 18) n++; return n / (a.length / 4); };
const bright = a => a.reduce((n, v) => n + v, 0) / a.length;
const share = v => `${(v * 100).toFixed(1)} %`;
const come = async (s, brand) => { for (let i = 0; i < 200; i++) { if (s.asked.some(u => u.endsWith(`/res/${brand}.plate.pack`))) return; await wait(100); } assert.fail(`the plates of ${brand} were never asked for`); };
const PRINTERS = [['BBL', 'a1', 'Bambu Lab A1'], ['Creality', 'k2 plus', 'Creality K2 Plus'], ['Prusa', 'mk4s', 'Prusa MK4S']];

// what the plate covers, from the picture: the background is one plain color, so whatever is not that color is plate or part
const covers = p => p.evaluate(() => { const c = document.querySelector('#view'), W = 320, H = Math.round(320 * c.height / c.width), d = document.createElement('canvas'); d.width = W; d.height = H; const g = d.getContext('2d'); g.drawImage(c, 0, 0, W, H); const a = g.getImageData(0, 0, W, H).data, at = (x, y) => [0, 1, 2].map(i => a[(y * W + x) * 4 + i]), back = at(2, 2); let l = W, r = 0, t = H, b = 0, n = 0;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (at(x, y).some((v, i) => Math.abs(v - back[i]) > 4)) { l = Math.min(l, x); r = Math.max(r, x); t = Math.min(t, y); b = Math.max(b, y); n++; } return { left: l / W, right: 1 - r / W, top: t / H, bottom: 1 - b / H, share: n / W / H }; });
const whole = async (p, when) => { await wait(1500); await picture(p); const c = await covers(p); console.log(`  ${when}: free at the left ${share(c.left)}, right ${share(c.right)}, top ${share(c.top)}, bottom ${share(c.bottom)}; the plate has ${share(c.share)}`); await p.screenshot({ path: `${o.shots}/view-${when.replace(/\W+/g, '-')}.png` }); assert.ok(Math.min(c.left, c.right, c.top, c.bottom) > 0.004, `${when}: the plate goes over the edge`); assert.ok(c.share > 0.12, `${when}: too small`); };

export default ({ ready, notes, model }) => { const T = {
  async bedplate(b, s) {   // each printer has its own plate, in light and dark
    const plain = {}, own = {}, kinds = ['light', 'dark']; let p;
    for (const lost of [true, false]) {
      s.missing = lost ? /\.plate\.pack$/ : null; s.asked.length = 0; p = await open(b, s.url); await has(p, 'dialog[open] #query'); const into = lost ? plain : own;
      for (const [brand, word, name] of PRINTERS) {
        await printer(p, word, name); await idle(p); if (!lost) await come(s, brand); await wait(400); await idle(p); assert.equal(await notes(p), null, 'nothing is said about it'); assert.equal(await p.$eval('#nozzle', e => e.selectedOptions[0].text.trim()), '0.4', 'the usual nozzle, not the smallest');
        for (const shade of kinds) { if (await p.evaluate(() => getComputedStyle(document.documentElement).colorScheme) !== shade) { await press(p, '#shade'); await idle(p); } for (let i = 0; i < 40 && bright(await picture(p)) > 160 !== (shade === 'light'); i++) await wait(100); into[`${name} ${shade}`] = await picture(p); await p.screenshot({ path: `${o.shots}/plate-${brand}-${shade}${lost ? '-plain' : ''}.png` }); }
      }
      // everything is forgotten, for a first visit once more
      if (lost) await p.evaluate(async () => { localStorage.clear(); for (const n of await caches.keys()) await caches.delete(n); for (const r of await navigator.serviceWorker.getRegistrations()) await r.unregister(); });
    }
    for (const k of Object.keys(own)) { const d = differs(own[k], plain[k]); console.log(`  ${k}: ${share(d)} of the picture is another than with the plain grid`); assert.ok(d > 0.005 && d < 0.3, k); }
    for (const shade of kinds) assert.ok(differs(own[`Bambu Lab A1 ${shade}`], own[`Prusa MK4S ${shade}`]) > 0.02, 'one printer and another'); return p;
  },
  async oldnozzle(b, s) {   // older versions gave some printers the first nozzle of the maker's list: who still has it is asked once, and nothing changes without an answer
    const stored = p => p.evaluate(() => JSON.parse(localStorage['oneslicer-web.choice'])), nozzle = p => p.$eval('#nozzle', e => e.selectedOptions[0].text.trim());
    const old = async (p, change = {}) => { await p.evaluate(change => { const c = JSON.parse(localStorage['oneslicer-web.choice']); delete c.nozzle_sure; localStorage['oneslicer-web.choice'] = JSON.stringify({ ...c, nozzle: '0.2', ...change }); }, change); await again(p); }, again = async p => { await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await wait(300); await idle(p); };
    const p = await ready(b, s, '', 'Creality K2 Plus', 'k2 plus'); assert.equal(await nozzle(p), '0.4'); assert.equal((await stored(p)).nozzle_sure, true); await again(p); assert.equal(await notes(p), null, 'a new printer: no question');
    await old(p); assert.equal(await nozzle(p), '0.2', 'not changed silently'); assert.match(await notes(p), /Your printer is set to a 0\.2 mm nozzle/); assert.match(await notes(p), /Most have 0\.4 mm\./); await p.screenshot({ path: `${o.shots}/old-nozzle.png` }); await press(p, '[data-do="nozzle-use:0.2"]'); await wait(200); await idle(p); assert.equal(await notes(p), null); assert.equal(await nozzle(p), '0.2'); await again(p); assert.equal(await notes(p), null, 'asked once'); assert.equal(await nozzle(p), '0.2');
    await old(p); await press(p, '[data-do="nozzle-use:0.4"]'); await wait(200); await idle(p); assert.equal(await nozzle(p), '0.4'); assert.equal(await notes(p), null); await again(p); assert.equal(await nozzle(p), '0.4'); assert.equal(await notes(p), null);
    // closed without an answer; not answered at all; another nozzle; a printer that always began with 0.4
    await old(p); await press(p, '.note [data-do^="close-note"]'); await again(p); assert.equal(await notes(p), null); assert.equal(await nozzle(p), '0.2'); await old(p); await again(p); assert.match(await notes(p), /0\.2 mm nozzle/, 'still open'); await old(p, { nozzle: '0.6' }); assert.equal(await notes(p), null); assert.equal(await nozzle(p), '0.6');
    await printer(p, 'a1', 'Bambu Lab A1'); await idle(p); await old(p); assert.equal(await notes(p), null); assert.equal(await nozzle(p), '0.2'); return p;
  },
  async bedkinds(b, s) {   // the kind of plate of the A1 is written on it
    const p = await ready(b, s); await come(s, 'BBL'); await wait(400); await idle(p); const seen = []; for (const v of await p.$$eval('#bed option', l => l.map(e => e.value))) { await p.select('#bed', v); await wait(100); await idle(p); await wait(200); seen.push([await p.$eval('#bed', e => e.selectedOptions[0].text), await picture(p)]); await p.screenshot({ path: `${o.shots}/bed-${v}.png` }); }
    for (let i = 0; i < seen.length; i++) for (let k = i + 1; k < seen.length; k++) console.log(`  ${seen[i][0]} and ${seen[k][0]}: ${share(differs(seen[i][1], seen[k][1]))}`); assert.ok(seen.length >= 4); assert.ok(seen.slice(1).every((x, i) => differs(x[1], seen[i][1]) > 0.0005), 'each kind of plate looks different'); return p;
  },
  async bedview(b, s) {   // the largest plate is in view as a whole: at the first start with a slow engine, after a reload with what was on the plate, and on a phone
    s.rate = 3e6; const p = await open(b, s.url); await has(p, 'dialog[open] #query', 120e3); await p.type('#query', 'k2 plus'); await p.waitForFunction(() => [...document.querySelectorAll('#hits button span')].some(e => e.textContent === 'Creality K2 Plus')); await p.evaluate(() => [...document.querySelectorAll('#hits button')].find(e => e.querySelector('span').textContent === 'Creality K2 Plus').click()); await has(p, '#printer', 120e3); await idle(p); await come(s, 'Creality'); await whole(p, 'first start'); s.rate = 0;
    await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await whole(p, 'second visit');
    return p;
  },
  async bedkept(b, s) {   // on a phone the plate is put away when the page goes out of sight: back again, the part lies where it lay, on the whole plate of the printer
    const p = await ready(b, s, '', 'Creality K2 Plus', 'k2 plus'); await come(s, 'Creality'); await whole(p, 'phone, empty plate'); await give(p, model('testpart.stl')); await idle(p); await wait(600); const was = await covers(p), before = await picture(p); await p.screenshot({ path: `${o.shots}/view-phone-part.png` });
    await p.evaluate(() => { Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true }); document.dispatchEvent(new Event('visibilitychange')); }); await p.waitForFunction(() => localStorage['oneslicer-web.kept'], { timeout: 60e3 }); s.asked.length = 0; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#info'); await idle(p); await wait(2500); await idle(p); const now = await covers(p), d = differs(before, await picture(p)); await p.screenshot({ path: `${o.shots}/view-phone-kept.png` });
    console.log(`  phone: with the part the plate had ${share(was.share)} of the picture, after the reload ${share(now.share)}; ${share(d)} is different`); assert.ok(d < 0.02, 'the same view as before'); return p;
  },
  async bedoffline(b, s) {   // the plate is kept with the rest; and files that don't come hold up nothing
    const p = await ready(b, s); await come(s, 'BBL'); await wait(500); await idle(p); const was = await picture(p); await p.waitForFunction(async () => { const l = []; for (const n of await caches.keys()) l.push(...(await (await caches.open(n)).keys()).map(r => r.url)); return ['/BBL.plate.pack', '/plates.pack', 'engine.wasm', '/BBL.pack'].every(f => l.some(u => u.endsWith(f))); }, { timeout: 60e3, polling: 200 });
    s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await wait(1500); await idle(p); const d = differs(was, await picture(p)); console.log(`  without a network: ${share(d)} of the picture is different`); assert.ok(d < 0.01); s.down = false;
    // another brand, and its plates don't come: the page works with the plain grid and says nothing
    s.missing = /\.plate\.pack$/; await printer(p, 'mk4s', 'Prusa MK4S'); await wait(600); await idle(p); assert.equal(await notes(p), null); await give(p, model('cube20.stl')); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview', { timeout: 200e3 }); await idle(p);
    // they are there again: the next change brings the plate
    s.missing = null; s.asked.length = 0; await press(p, '#tab-prepare'); await press(p, '.switch:has(#supports)'); await idle(p); await come(s, 'Prusa'); return p;
  },
};
  T.bedkept.browser = { width: 390, height: 844, touch: true }; return T;
};
