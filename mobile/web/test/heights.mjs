// The tests of what happens along the height of a print: layers of different heights, and changes at a height. Run by page.mjs.
import { open, has, idle, text, press, printer, give, o, viewBox, soon } from './drive.mjs';
import { mode, group, set } from './settings.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms)), DOME = path.join(import.meta.dirname, '../../../work/orca/src/examples/models/dome.stl');
/// [height of the layer's top, its thickness] of every layer in a print file, both kinds of printers
const layers = g => { const out = []; let z = 0; for (const l of g.split('\n')) { let m; if ((m = l.match(/^; ?(?:Z_HEIGHT: |Z:)([\d.]+)/))) z = Number(m[1]); else if ((m = l.match(/^; ?(?:LAYER_HEIGHT: |HEIGHT:)([\d.]+)/)) && out.at(-1)?.[0] !== z) out.push([z, Number(m[1])]); } return out; };
const kinds = l => [...new Set(l.map(x => x[1].toFixed(2)))];

export default ({ take, slice, notes, parts, ready, gcodeOf, model }) => {
  const field = async (p, id, t) => { await p.$eval(`#${id}`, e => { e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Enter'); await wait(150); await idle(p); };
  const tool = async p => { await press(p, '#tool-variable'); await wait(100); await idle(p); await has(p, '#tool header'); };
  const again = async (b, p) => { await slice(p); const g = gcodeOf(await take(b, p)); await press(p, '#tab-prepare'); return layers(g); };
  /// a change at a height is followed by a slice of its own
  const sliced = async p => { await wait(300); await p.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('.main.stop') && document.querySelector('#side .big') && !document.querySelector('#scale[hidden]') && !document.body.dataset.busy && !document.querySelector('#go[data-do=slice], #go2[data-do=slice]'), { timeout: 200e3 }); await idle(p); };
  const atLayer = async p => { await press(p, '#at-layer'); await has(p, 'dialog[open] .changes'); await idle(p); };
  const layer = async (p, n) => { await p.$eval('#layer', (e, v) => { e.value = v - 1; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }, n); await wait(250); await idle(p); };
  return {
    async heights(b, s) {   // one button fits the layers to the shape: thin where the dome is flat, thick at its sides; back again, and by Undo
      const p = await ready(b, s); await give(p, DOME); await mode(p, 'middle'); const plain = await again(b, p); assert.deepEqual(kinds(plain.slice(1)), ['0.20']); const top = plain.at(-1)[0];
      await tool(p); assert.match(await text(p, '#tool'), /By its shape/); assert.equal(await p.$('#heights-reset'), null); await press(p, '#heights-fit'); await wait(150); await idle(p); assert.ok(await p.$('#heights-reset')); await p.screenshot({ path: `${o.shots}/heights.png` }); await press(p, '#tool-done'); const fit = await again(b, p);
      const of = (l, a, b) => l.filter(x => x[0] > top * a && x[0] <= top * b).reduce((n, x, i, all) => n + x[1] / all.length, 0); console.log(`  ${plain.length} layers of 0.2 mm, fitted ${fit.length}: ${of(fit, 0.05, 0.35).toFixed(2)} mm at the sides, ${of(fit, 0.85, 1).toFixed(2)} mm at the top`); assert.ok(kinds(fit).length > 4, kinds(fit).join()); assert.ok(of(fit, 0.85, 1) < of(fit, 0.05, 0.35) - 0.03, 'thinner at the top'); assert.ok(Math.abs(fit.at(-1)[0] - top) < 0.3);
      // faster means fewer layers; softened, the steps between them are smaller
      await tool(p); await p.$eval('#heights-quality', e => { e.value = 1; e.dispatchEvent(new Event('change', { bubbles: true })); }); await wait(120); await idle(p); await press(p, '#heights-fit'); await wait(120); await idle(p); await press(p, '#tool-done'); const fast = await again(b, p); assert.ok(fast.length < fit.length, `${fast.length} against ${fit.length}`);
      await tool(p); await press(p, '#heights-soft'); await wait(120); await idle(p); await press(p, '#tool-done'); const soft = await again(b, p), step = l => Math.max(...l.slice(2).map((x, i) => Math.abs(x[1] - l[i + 1][1]))); console.log(`  largest step ${step(fast).toFixed(3)} mm, softened ${step(soft).toFixed(3)} mm`); assert.ok(step(soft) <= step(fast) + 1e-6);
      await tool(p); await press(p, '#heights-reset'); await wait(120); await idle(p); assert.equal(await p.$('#heights-reset'), null); await press(p, '#tool-done'); assert.deepEqual(kinds((await again(b, p)).slice(1)), ['0.20']); await press(p, '#tool-undo'); await idle(p); await tool(p); assert.ok(await p.$('#heights-reset'), 'Undo brings it back'); return p;
    },
    async heightbar(b, s) {   // the bar at the right edge of the picture: pressed at a height, the layers there get thinner
      const p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'middle'); await tool(p); await press(p, 'label:has(#heights-bar-0)'); await wait(100); await idle(p); await wait(500); const r = await viewBox(p); await p.screenshot({ path: `${o.shots}/heightbar.png` });
      const y = r.y + r.height * 0.35; await p.mouse.move(r.x + r.width - 14, y); await p.mouse.down(); await wait(1200); await p.mouse.up(); await wait(400); await idle(p); assert.ok(await p.$('#heights-reset'), 'something changed'); await p.screenshot({ path: `${o.shots}/heightbar-2.png` }); await press(p, '#tool-done'); const l = await again(b, p), thin = l.filter(x => x[1] < 0.19); console.log(`  thinner layers between ${thin[0]?.[0]} and ${thin.at(-1)?.[0]} mm of 30`); assert.ok(thin.length > 5 && thin[0][0] > 8 && l[2][1] > 0.19, 'only there'); return p;
    },
    async ranges(b, s) {   // between two heights the layers are as thick as they are set; typed in either unit; nonsense is not taken over
      const p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'middle'); await tool(p); await press(p, 'label:has(#heights-hand)'); await has(p, '#heights-add'); assert.match(await text(p, '#tool'), /0\.08 to 0\.28 mm/); await press(p, '#heights-add'); await wait(150); await idle(p); assert.equal(await p.$eval('#heights-min-0', e => e.value), '0.00');
      await field(p, 'heights-max-0', '10'); await field(p, 'heights-layer_height-0', '0.12'); await press(p, '#heights-add'); await wait(150); await idle(p); assert.equal(await p.$eval('#heights-min-1', e => e.value), '10.00'); await field(p, 'heights-max-1', '20'); await field(p, 'heights-layer_height-1', '0.28'); await p.screenshot({ path: `${o.shots}/ranges.png` });
      for (const [id, t, re] of [['heights-layer_height-0', '2', /Layer height: not taken over/], ['heights-layer_height-0', 'x', /0\.08 to 0\.28 mm for this nozzle/], ['heights-max-0', '0', /a height above the lower one/], ['heights-max-0', '15', /not taken over/]]) { await field(p, id, t); assert.match(await notes(p), re, `${id} ${t}`); } assert.deepEqual(await p.$$eval('.ranges input', l => l.map(e => e.value)), ['0.00', '10.00', '0.12', '10.00', '20.00', '0.28']);
      await press(p, '#tool-done'); const l = await again(b, p), at = (a, b) => kinds(l.filter(x => x[0] > a + 0.3 && x[0] < b - 0.3)); assert.deepEqual([at(0, 10), at(10, 20), at(20, 30)], [['0.12'], ['0.28'], ['0.20']]);
      // in inches; the layers stay in mm
      await press(p, 'label:has(#unit-in)'); await tool(p); assert.equal(await p.$eval('#heights-max-0', e => e.value), '0.394'); await field(p, 'heights-max-0', '1/4'); await press(p, 'label:has(#unit-mm)'); await wait(100); await soon(async () => assert.equal(await p.$eval('#heights-max-0', e => e.value), '6.35')); assert.equal(await p.$eval('#heights-layer_height-0', e => e.value), '0.12');
      await press(p, '#heights-del-1'); await wait(120); await idle(p); assert.equal((await p.$$('.ranges li')).length, 1);
      // the two ways replace each other, and it is said before
      await press(p, 'label:has(#heights-shape)'); await wait(100); await soon(async () => assert.match(await text(p, '#tool'), /This replaces the heights set by hand/)); await press(p, '#heights-fit'); await wait(150); await idle(p); await press(p, 'label:has(#heights-hand)'); await wait(100); await soon(async () => assert.match(await text(p, '#tool'), /This replaces the layers fitted to the shape/)); assert.equal((await p.$$('.ranges li')).length, 0); return p;
    },
    async pause(b, s) {   // a pause at a layer, in Easy: chosen at the ruler, in the print file at that height, listed, and taken away again
      const p = await ready(b, s); await give(p, model('cube20.stl')); await slice(p); assert.doesNotMatch(gcodeOf(await take(b, p)), /^M400 U1/m); await layer(p, 50); await atLayer(p); assert.match(await text(p, '#dialog'), /At layer 50, 10 mm/); assert.equal(await p.$('#change-tool-1'), null, 'one filament only'); assert.equal(await p.$('#change-code'), null); await p.screenshot({ path: `${o.shots}/change.png` });
      await press(p, '#change-pause'); await sliced(p); assert.match(await text(p, '#side'), /At a height\s*Pause\s*Layer 50, 10 mm/); assert.equal((await p.$$('#ticks i')).length, 1); await p.screenshot({ path: `${o.shots}/pause.png` }); const g = gcodeOf(await take(b, p)), before = g.slice(0, g.search(/^M400 U1/m)); assert.match(g, /^M400 U1/m); assert.equal(Number(before.match(/^; Z_HEIGHT: ([\d.]+)/gm).at(-1).slice(12)), 10); assert.equal(g.match(/^M400 U1/gm).length, 1);
      // the same layer again: what is there, and the way back; and from the list
      await layer(p, 50); await atLayer(p); assert.match(await text(p, '#dialog'), /Pause/); assert.equal(await p.$('#change-pause'), null); await press(p, '#change-delete'); await sliced(p); assert.doesNotMatch(gcodeOf(await take(b, p)), /^M400 U1/m); assert.doesNotMatch(await text(p, '#side'), /At a height/); assert.equal((await p.$$('#ticks i')).length, 0);
      await layer(p, 30); await atLayer(p); await press(p, '#change-pause'); await sliced(p); await press(p, '#change-del-29'); await sliced(p); assert.equal((await p.$$('#ticks i')).length, 0);
      // closed without a choice: nothing happens
      await atLayer(p); await press(p, '#dialog-close'); await wait(300); await soon(async () => assert.match(await text(p, '#go'), /Save/)); return p;
    },
    async swap(b, s) {   // another filament from a height on, and own code in Pro; both stand in the print file where they belong
      const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await press(p, '#slot-add'); await idle(p); await slice(p); await layer(p, 60); await atLayer(p); assert.match(await text(p, '#dialog'), /Go on with filament 1, PLA/); await press(p, '#change-tool-2'); await sliced(p); assert.match(await text(p, '#side'), /Filament 2, PLA\s*Layer 60, 12 mm/);
      await layer(p, 20); await atLayer(p); await press(p, '#change-code-go'); await wait(150); await soon(async () => assert.ok(await p.$('dialog[open]'), 'nothing typed: nothing done')); await p.type('#change-code', 'M117 <b>hello</b>\nM300 S440'); await press(p, '#change-code-go'); await sliced(p); assert.equal((await p.$$('#ticks i')).length, 2); assert.equal(await p.$('#side b b'), null);
      const g = gcodeOf(await take(b, p)), z = i => Number(g.slice(0, i).match(/^; Z_HEIGHT: ([\d.]+)/gm).at(-1).slice(12)); assert.ok(Math.abs(z(g.indexOf('M117 <b>hello</b>\nM300 S440')) - 4) < 0.21, 'the code at 4 mm'); const t = [...g.matchAll(/^T1$/gm)]; assert.equal(t.length, 1); assert.ok(Math.abs(z(t[0].index) - 12) < 0.21, `the second filament at ${z(t[0].index)}`);
      await layer(p, 20); await atLayer(p); assert.equal(await p.$eval('#change-code', e => e.value), 'M117 <b>hello</b>\nM300 S440'); await p.$eval('#change-code', e => { e.focus(); e.select(); }); await p.keyboard.type('M117 other'); await press(p, '#change-code-go'); await sliced(p); assert.match(gcodeOf(await take(b, p)), /^M117 other$/m);
      // it stays with its plate
      await press(p, '#tab-prepare'); await press(p, '#plates-add'); await idle(p); await give(p, model('cube5.stl')); await slice(p); assert.equal((await p.$$('#ticks i')).length, 0); assert.doesNotMatch(await text(p, '#side'), /At a height/); await press(p, '#plate-of-0'); await idle(p); await wait(500); if (await p.evaluate(() => document.body.dataset.tab) !== 'preview') await slice(p);   // the purge tower of a new plate makes the others old
      await wait(300); assert.equal((await p.$$('#ticks i')).length, 2); assert.match(await text(p, '#side'), /At a height/); return p;
    },
    async nopause(b, s) {   // a printer without a command for a pause: that is said, and nothing is offered that would do nothing. Parts one after the other share no height
      const p = await ready(b, s, '', 'Elegoo Neptune', 'elegoo neptune'); await give(p, model('cube20.stl')); await slice(p); await layer(p, 40); await atLayer(p); assert.match(await text(p, '#dialog'), /no command for a pause/); assert.ok(await p.$eval('#change-pause', e => e.disabled)); await press(p, '#dialog-close');
      await press(p, '#tab-prepare'); await printer(p, 'a1', 'Bambu Lab A1'); await idle(p); await give(p, model('cube5.stl')); await mode(p, 'middle'); await set(p, 'special', 'print_sequence', 1); await press(p, '#tool-arrange'); await idle(p); await press(p, '#arrange-go'); await wait(200); await idle(p); await slice(p); await layer(p, 10); await atLayer(p); assert.match(await text(p, '#dialog'), /printed one after the other/); assert.equal(await p.$('#change-pause'), null); return p;
    },
  };
};
