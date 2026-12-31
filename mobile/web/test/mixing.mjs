// The tests of mixed colors and of joining two materials. Run by page.mjs.
import { has, idle, text, press, give, o } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, conf, notes, ready, gcodeOf, model }) => {
  const tap = async (p, id) => { await press(p, id); await wait(150); await idle(p); }, color = async (p, i, c) => { await p.$eval(`#color-${i}`, (e, c) => { e.value = c; e.dispatchEvent(new Event('change', { bubbles: true })); }, c); await wait(100); await idle(p); };
  const look = p => p.$eval('.mixture', e => getComputedStyle(e).backgroundColor + getComputedStyle(e).backgroundImage), type = async (p, id, t) => { await p.$eval(`#${id}`, e => { e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Tab'); await wait(250); }, value = (p, id) => p.$eval(`#${id}`, e => e.value);
  const colored = async (b, s, n) => { const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'middle'); for (let i = 1; i < n; i++) await tap(p, '#slot-add'); for (const [i, c] of ['#e02020', '#2040e0', '#f0e020'].slice(0, n).entries()) await color(p, i, c); return p; };
  const open = async (p, id) => { await press(p, id); await has(p, 'dialog[open] .mixing'); await wait(300); };
  /// how often each material is taken, by the changes in the print file
  const changes = g => { const n = {}; for (const m of g.matchAll(/^T(\d)\s*(?:;.*)?$/gm)) n[m[1]] = (n[m[1]] ?? 0) + 1; return n; };
  /// the share of the first material in the outer walls, in the lowest and in the highest quarter
  const walls = g => { let t = 0, z = 0, on = false; const sum = [[0, 0], [0, 0]]; for (const l of g.split('\n')) { let m; if ((m = l.match(/^T(\d)\s*(?:;.*)?$/))) t = Number(m[1]); else if ((m = l.match(/^; Z_HEIGHT: ([\d.]+)/))) z = Number(m[1]); else if (/^; FEATURE:/.test(l)) on = /Outer wall/.test(l); else if (on && t < 2 && (m = l.match(/^G[123] .*E([\d.]+)/)) && (z < 5 || z > 15)) sum[z < 5 ? 0 : 1][t] += Number(m[1]); } return sum.map(([a, b]) => a / (a + b)); };
  return {
    async mixed(b, s) {   // red and blue make a violet: its recipe, its look, a part in it, and the print changes between both; canceled, changed and removed
      const p = await colored(b, s, 2); assert.ok(await p.$('#mix-add')); await open(p, '#mix-add'); await tap2(p, '#mix-no'); assert.equal(await p.$('#mix-0'), null, 'canceled: nothing is there'); await open(p, '#mix-add'); const half = await look(p); assert.match(half, /rgb\(/); assert.notEqual(half, 'rgb(136, 136, 136)none');
      await type(p, 'mix-share-0', '80'); assert.equal(await value(p, 'mix-share-1'), '20'); assert.notEqual(await look(p), half); await p.screenshot({ path: `${o.shots}/mixed.png` }); await type(p, 'mix-share-0', '97'); assert.deepEqual([await value(p, 'mix-share-0'), await value(p, 'mix-share-1')], ['90', '10'], 'each has its least share'); await type(p, 'mix-share-0', 'x'); assert.equal(await value(p, 'mix-share-0'), '90'); await type(p, 'mix-share-1', '50'); await tap2(p, '#mix-ok');
      assert.match(await text(p, '#mix-0'), /50 % of 1 \+ 50 % of 2/); await tap(p, 'label:has(#kind-parts)'); assert.match(await text(p, '#part-slot-0'), /3 mixed/); await p.select('#part-slot-0', '3'); await wait(150); await idle(p); await p.screenshot({ path: `${o.shots}/mixed-2.png` }); await slice(p); const n = changes(gcodeOf(await take(b, p))); console.log('  changes to each material: ' + JSON.stringify(n)); assert.ok(n[0] > 20 && n[1] > 20, 'both are printed in turns');
      await press(p, '#tab-prepare'); await open(p, '#mix-0'); assert.equal(await value(p, 'mix-share-0'), '50'); await tap2(p, 'label:has(#mix-fade)'); await wait(300); assert.match(await look(p), /linear-gradient/); assert.equal(await p.$('#mix-share-0'), null); const way = await look(p); await tap2(p, '#mix-turn'); await wait(300); assert.notEqual(await look(p), way); await p.screenshot({ path: `${o.shots}/mixed-3.png` }); await tap2(p, '#mix-ok'); await wait(200); await idle(p); assert.match(await text(p, '#mix-0'), /From \d to \d/);
      // turned around it begins with the second color, in the picture and in the print
      await slice(p); const [low, high] = walls(gcodeOf(await take(b, p))); console.log(`  the first color in the outer wall: ${(low * 100).toFixed(0)} % below, ${(high * 100).toFixed(0)} % above`); assert.ok(low < 0.35 && high > 0.65); await press(p, '#tab-prepare');
      await tap(p, '#mix-del-0'); assert.equal(await p.$('#mix-0'), null); assert.equal(await p.$('.note.bad'), null); return p;
    },
    async mixedthree(b, s) {   // three of one kind; a material of another kind cannot be in it
      const p = await colored(b, s, 3); await open(p, '#mix-add'); await tap2(p, '#mix-third'); assert.deepEqual([await value(p, 'mix-share-0'), await value(p, 'mix-share-1'), await value(p, 'mix-share-2')], ['34', '33', '33']); await type(p, 'mix-share-2', '60'); assert.deepEqual([await value(p, 'mix-share-0'), await value(p, 'mix-share-1')], ['20', '20']); await tap2(p, '#mix-ok'); assert.match(await text(p, '#mix-0'), /20 % of 1 \+ 20 % of 2 \+ 60 % of 3/);
      await press(p, '#mat-2'); await has(p, '#query'); await p.type('#query', 'generic petg'); await wait(250); await p.keyboard.press('Enter'); await wait(300); await idle(p); assert.match(await text(p, '#mix-0'), /missing/); return p;
    },
    async joined(b, s) {   // two materials become one: what had the first gets the other
      const p = await colored(b, s, 2); await give(p, model('cube5.stl')); await tap(p, 'label:has(#kind-parts)'); await p.select('#part-slot-0', '2'); await wait(150); await idle(p); await press(p, '#mat-1'); await has(p, '#mat-join'); await p.screenshot({ path: `${o.shots}/joined.png` }); await p.select('#mat-join', '0'); await wait(300); await idle(p); assert.equal((await p.$$('.mat')).length, 1); assert.equal(await p.$('dialog[open]'), null); assert.equal(await p.$eval('#color-0', e => e.value), '#e02020'); await slice(p); const g = gcodeOf(await take(b, p)); assert.equal(conf(g, 'filament_colour').toUpperCase(), '#E02020'); return p;
    },
  };
  async function tap2(p, id) { await press(p, id); await wait(250); if (!await p.$('dialog[open]')) await idle(p); }
};
