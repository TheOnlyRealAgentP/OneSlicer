// The tests of the strengths and extras on the page. Run by page.mjs. What they set is tested in lookkit/src/easy.rs and core/tests/scripts/strengths.steps:
// here that Easy, Intermediate and Pro show one and the same choice, that it survives a visit, a project and another quality, and that going back is going back.
import { browser, open, has, idle, text, press, printer, give, o, soon } from './drive.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));

// a word with the engine itself: what it has, not what the page says it has
const call = (p, cmd, args) => p.evaluate((cmd, args) => new Promise((ok, no) => {
  const w = window.engineWorker, id = 900000 + Math.floor(Math.random() * 1e6), h = e => { if (e.data.event !== 'result') return; const v = JSON.parse(e.data.data); if (v.id !== id) return; w.removeEventListener('message', h); v.error ? no(new Error(v.error)) : ok(v.result ?? v.ok ?? v.data ?? v); };
  w.addEventListener('message', h); w.postMessage({ type: 'call', id, cmd, args });
}), cmd, args);
const start = async (at, s, part) => {
  const p = await open(at, s.url); await p.evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); window.engineWorker = this; } }; });
  await p.goto(s.url, { waitUntil: 'load' }); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, part); await idle(p); return p;
};

export default ({ slice, take, model, gcodeOf }) => {
  const settle = async p => { await wait(150); await idle(p); };
  const pick = async (p, id) => { await press(p, `.card:has(#strength-${id})`); await settle(p); };
  const extra = async (p, id) => { await press(p, `.card:has(#extra-${id})`); await settle(p); };
  const on = (p, sel) => p.$eval(sel, e => e.checked);
  const changed = async p => (await call(p, 'compare.changed', {})).changed;
  const heat = async p => (await call(p, 'strength.values', { print: [], filament: ['nozzle_temperature'] })).filaments[0].values.nozzle_temperature.v[0];
  const mode = async (p, m) => { if (await p.$eval('.modes', e => getComputedStyle(e).display !== 'none').catch(() => false)) await press(p, `.modes label:has(#mode-${m})`); else { await press(p, '#mode-now'); await has(p, 'dialog[open]'); await press(p, `dialog .modes label:has(#mode-${m}), dialog [data-do="mode:${m}"], dialog label:has([data-do="mode:${m}"])`); } await settle(p); };
  const wide = p => p.evaluate(() => { const s = document.querySelector('#side'); return [...s.querySelectorAll('*')].filter(e => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX === 'visible' && e.getBoundingClientRect().right > s.getBoundingClientRect().right + 1).map(e => e.outerHTML.slice(0, 90)); });
  const quiet = p => assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
  return {
    async strengths(b, s) {   // chosen in Easy, changed in Intermediate, looked at in Pro, another quality, a project, the next visit, and back
      const at = await browser({ language: 'en-US' });
      try {
        const p = await start(at, s, model('cube20.stl'));
        assert.equal(await p.$$eval('#side .cards.five > .card', l => l.length), 5); assert.ok(await on(p, '#strength-standard')); assert.deepEqual(await changed(p), {});
        // the same piece of a part in all five: as wide, as high, never stretched, and how much of it is filled
        const cards = await p.$$eval('#side .cards.five > .card', l => l.map(e => { const d = e.querySelector('svg'), r = d.getBoundingClientRect(), w = d.querySelector(':scope > path').getBoundingClientRect(); return [r.width, r.height, d.getAttribute('viewBox'), Math.round(w.width), Math.round(w.height), d.querySelector('text').textContent]; }));
        for (const [i, c] of cards.entries()) assert.deepEqual(c, [88, 76, null, 71, 63, ['10 %', '15 %', '30 %', '40 %', '60 %'][i]]);
        // the sixth place: what each of them takes
        await press(p, '#strength-compare'); await has(p, '.tries tbody tr'); await settle(p); assert.ok(await on(p, '#tries-strength')); assert.match(await text(p, '.tries'), /Light[\s\S]*Standard[\s\S]*Strong[\s\S]*Extra strong[\s\S]*Impact/); await p.keyboard.press('Escape'); await settle(p);
        await pick(p, 'impact'); assert.ok(await on(p, '#strength-impact')); let c = await changed(p); assert.deepEqual([c.wall_loops, c.sparse_infill_density, c.sparse_infill_pattern], ['4', '60%', 'gyroid']); assert.equal(await heat(p), '230');
        assert.match(await text(p, '#side'), /PLA breaks without warning/); assert.equal(await p.$('.custom'), null, 'nothing of it is "customized"');
        await extra(p, 'quiet'); assert.equal((await changed(p)).travel_speed, '200'); await press(p, '#what-changes'); await wait(100); await soon(async () => assert.match(await text(p, '.what'), /Travel speed[\s\S]*From Quiet/)); assert.deepEqual(await wide(p), []); await p.screenshot({ path: `${o.shots}/strengths-easy.png` });
        // sliced: the card says what it takes, and only this one
        await slice(p); await press(p, '#tab-prepare'); await settle(p); assert.deepEqual(await p.$$eval('.five .known', l => l.map(e => e.closest('.card').querySelector('b').innerText)), ['Impact']); assert.match(await text(p, '.five .known'), /\d+ min · \d/);
        await press(p, '#what-changes'); await mode(p, 'middle'); assert.match(await text(p, '#strengths'), /Impact \+ Quiet[\s\S]*\d+ settings changed/); assert.equal(await p.$('#strength-impact'), null, 'folded'); await p.screenshot({ path: `${o.shots}/strengths-folded.png` });
        await press(p, '#strengths'); await wait(100); const line = async name => p.$$eval('.live li', (l, n) => l.findIndex(e => e.querySelector('.name b').innerText === n), name); const i = await line('Number of walls'); assert.ok(i >= 0);
        await p.$eval(`#line-now-${i}`, e => { e.value = '5'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await settle(p); assert.equal((await changed(p)).wall_loops, '5'); assert.match(await text(p, '#strengths'), /Impact \+ Quiet, changed/); assert.match(await text(p, '.live li.hand'), /By hand, Impact has 4/);
        await p.$eval(`#line-now-${i}`, e => { e.value = 'many'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await settle(p); assert.match(await text(p, '.live .why.bad'), /not a number/); assert.equal((await changed(p)).wall_loops, '5');
        const j = await line('Pattern of the infill'); await press(p, `.live li:nth-child(${j + 1}) .tick`); await settle(p); assert.equal((await changed(p)).sparse_infill_pattern, undefined); assert.match(await text(p, '.live li.off'), /Off, Impact has Gyroid/); assert.deepEqual(await wide(p), []); await p.screenshot({ path: `${o.shots}/strengths-open.png` });
        await press(p, `#line-go-${i}`); await settle(p); assert.ok(await p.$('#set-wall_loops'), 'its name leads to its place'); assert.match(await text(p, '#set-wall_loops'), /5/);
        await mode(p, 'pro'); assert.equal(await p.$('#strengths'), null); assert.equal((await changed(p)).wall_loops, '5'); await mode(p, 'easy'); assert.ok(await on(p, '#strength-impact')); assert.match(await text(p, '#h-strength'), /Impact, changed/);
        // the card again asks first
        await pick(p, 'impact'); await has(p, 'dialog[open] #replace-no'); assert.match(await text(p, 'dialog[open]'), /Impact replaces a value that you set by hand:\s*Wall loops\s*5\s*4/); await press(p, '#replace-no'); await settle(p); assert.equal((await changed(p)).wall_loops, '5');
        await pick(p, 'strong'); await has(p, 'dialog[open] #replace-no'); await press(p, '#replace-no'); await settle(p); assert.ok(await on(p, '#strength-impact'), 'the card that was not taken is not on');
        await pick(p, 'strong'); await has(p, '#replace-yes'); await press(p, '#replace-yes'); await settle(p); c = await changed(p); assert.deepEqual([c.wall_loops, c.sparse_infill_density, c.sparse_infill_pattern, c.travel_speed], ['4', '30%', undefined, '200']); assert.equal(await heat(p), '220');
        // another quality: worked out from that preset, and nobody is asked
        await press(p, '.card:has(#quality-fine)'); await settle(p); assert.equal(await p.$('dialog[open]'), null); assert.ok(await on(p, '#strength-strong') && await on(p, '#extra-quiet')); assert.doesNotMatch(await text(p, '#h-strength'), /changed/); await press(p, '.card:has(#quality-standard)'); await settle(p);
        // the next visit
        await pick(p, 'impact'); await wait(4500); const before = await changed(p); await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await settle(p); assert.ok(await on(p, '#strength-impact') && await on(p, '#extra-quiet')); assert.deepEqual(await changed(p), before); assert.equal(await heat(p), '230'); assert.doesNotMatch(await text(p, '#h-strength'), /changed/);
        // a project keeps it
        await give(p, model('cube20.stl')); await slice(p); const file = path.join(o.tmp, 'strengths.3mf'); fs.copyFileSync(await take(at, p, '#save-project'), file); await press(p, '#tab-prepare'); await settle(p);
        await extra(p, 'quiet'); await pick(p, 'standard'); assert.deepEqual(await changed(p), {}); assert.equal(await heat(p), '220');
        await (await p.$('#file')).uploadFile(file); await has(p, '#dialog .answers'); await wait(200); await p.evaluate(() => [...document.querySelectorAll('.answers button')].find(b => b.innerText === 'Open as project').click()); await settle(p); await has(p, '#strength-impact');
        assert.ok(await on(p, '#strength-impact') && await on(p, '#extra-quiet')); assert.equal((await changed(p)).wall_loops, '4'); assert.equal(await heat(p), '230'); assert.doesNotMatch(await text(p, '#h-strength'), /changed/);
        quiet(p);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async supportsways(b, s) {   // how supports come off: only with supports; easy to remove, a smooth underside, balanced again; in Easy and Intermediate the same
      const at = await browser({ language: 'en-US' });
      try {
        const p = await start(at, s, model('cube20.stl')); assert.equal(await p.$('.ways'), null, 'nothing without supports'); await press(p, '.switch:has(#supports)'); await settle(p); await has(p, '#come-balanced'); assert.ok(await on(p, '#come-balanced')); const before = await changed(p);
        await press(p, '.card:has(#come-easy)'); await settle(p); assert.ok(await on(p, '#come-easy')); assert.equal((await changed(p)).support_style, 'tree_slim'); assert.match(await text(p, '.ways'), /Thin tips that touch the part little/); assert.deepEqual(await wide(p), []); await p.evaluate(() => document.querySelector('.ways').scrollIntoView({ block: 'center' })); await wait(200); await p.screenshot({ path: `${o.shots}/supports-ways.png` });
        await mode(p, 'middle'); await press(p, '#group-supports'); await settle(p); assert.ok(await on(p, '#come-easy')); await press(p, '.card:has(#come-smooth)'); await settle(p); assert.equal((await changed(p)).support_interface_top_layers, '3'); assert.equal((await changed(p)).support_style, undefined); await press(p, '.card:has(#come-balanced)'); await settle(p); assert.deepEqual(await changed(p), before); quiet(p);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async strengthsback(b, s) {   // everything on, everything off: the slice from before stands for the plate again, so nothing at all is different
      const at = await browser({ language: 'en-US' });
      try {
        const p = await start(at, s, model('cube20.stl')); await slice(p); const first = gcodeOf(await take(at, p)); await press(p, '#tab-prepare'); await settle(p); await pick(p, 'extra'); for (const x of ['smooth', 'fit', 'water', 'quiet']) await extra(p, x); assert.ok(Object.keys(await changed(p)).length > 12); assert.equal(await p.$('#go[data-do=save]'), null);
        await slice(p); const all = gcodeOf(await take(at, p)); assert.match(all, /^; wall_loops = 6$/m); assert.match(all, /^; travel_speed = 200$/m); assert.match(first, /^; wall_loops = 2$/m); await press(p, '#tab-prepare'); await settle(p);
        for (const x of ['smooth', 'fit', 'water', 'quiet']) await extra(p, x); await pick(p, 'standard'); assert.deepEqual(await changed(p), {}); assert.equal(await heat(p), '220'); await slice(p); const moves = t => t.split('\n').filter(l => l && !l.startsWith(';')).join('\n'); assert.equal(moves(gcodeOf(await take(at, p))), moves(first)); quiet(p);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async strengthsphone(b, s) {   // a phone, the tablet held upright, held sideways: nothing is cut off, everything can be reached with a finger
      for (const [w, h, shot] of [[360, 780, 'phone'], [870, 1393, 'tablet'], [780, 360, 'side'], [812, 375, 'side2']]) {
        const at = await browser({ width: w, height: h, touch: true, language: 'en-US' });
        try {
          const p = await start(at, s, model('cube20.stl')); if (await p.evaluate(() => document.body.dataset.sheet !== undefined && document.querySelector('#grip')?.offsetParent)) { const g = await p.$eval('#grip', e => { const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; }); await p.touchscreen.touchStart(g.x, g.y); for (let y = g.y; y > 90; y -= 40) { await p.touchscreen.touchMove(g.x, y); await wait(16); } await p.touchscreen.touchEnd(); await wait(500); }
          await p.evaluate(() => document.querySelector('.cards.five').scrollIntoView({ block: 'start' })); await wait(300);
          await p.evaluate(() => document.querySelector('#strength-impact').click()); await settle(p); await p.evaluate(() => document.querySelector('#more-part[aria-expanded=false]')?.click()); await has(p, '#extra-water'); await p.evaluate(() => document.querySelector('#extra-water').click()); await settle(p); assert.deepEqual(await wide(p), [], `${w} x ${h}`); assert.ok(await p.evaluate(() => { const e = document.querySelector('#side'); return e.scrollWidth <= e.clientWidth; }), `${w} x ${h}: the panel is too wide`); await p.evaluate(() => document.querySelector('.cards.five').scrollIntoView({ block: 'start' })); await wait(300); await p.screenshot({ path: `${o.shots}/strengths-${shot}.png` });
          const small = await p.$$eval('.five .card, .extras .card', l => l.filter(e => e.getBoundingClientRect().height < 44 || e.getBoundingClientRect().width < 44).length); assert.equal(small, 0); quiet(p);
        } finally { await at.end(); }
      }
      return open(b, s.url);
    },
  };
};
