// The tests of a printer that is in no list, and of the plate of any printer: size, shape, a picture on it. Run by page.mjs.
import { open, has, idle, text, press, printer, give, o, arrived } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, conf, notes, ready, gcodeOf, model }) => {
  const type = async (p, id, t) => { await p.$eval(`#${id}`, e => { e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Tab'); await wait(120); await idle(p); };
  const tap = async (p, id) => { await press(p, id); await wait(150); await idle(p); }, area = g => conf(g, 'printable_area').split(',').map(q => q.split('x').map(Number));
  /// the page asks for a file with a field of its own
  const choose = async (p, id, f) => { const [c] = await Promise.all([p.waitForFileChooser(), press(p, id)]); await c.accept([f]); await wait(300); await idle(p); };
  const picture = async p => { await wait(150); await arrived(p); await wait(300); return p.evaluate(() => { const c = document.querySelector('#view'), d = document.createElement('canvas'); d.width = 160; d.height = 100; const g = d.getContext('2d'); g.drawImage(c, 0, 0, 160, 100); const a = g.getImageData(0, 0, 160, 100).data; let n = 0; for (let i = 0; i < a.length; i += 4) if (a[i] > 120 && a[i + 1] < 90 && a[i + 2] < 90) n++; return n; }); };
  const far = g => { const l = g.split('\n'), end = l.findIndex(x => /^; ?(LAYER_CHANGE|CHANGE_LAYER)/.test(x)); return Math.max(...l.slice(0, end < 0 ? 200 : end).filter(x => /^G[01] /.test(x)).flatMap(x => [...x.matchAll(/ [XY](-?[\d.]+)/g)].map(m => Number(m[1])))); };
  const red = () => { const f = path.join(o.tmp, 'red plate.svg'); fs.writeFileSync(f, '<svg xmlns="http://www.w3.org/2000/svg" width="180" height="180" viewBox="0 0 180 180"><rect width="180" height="180" fill="#d01818"/></svg>'); return f; };
  return {
    async ownprinter(b, s) {   // made on the first visit already: name, firmware, size; its print file fits, the start of the print too; kept; another nozzle
      const p = await open(b, s.url); await has(p, 'dialog[open] #query'); await p.waitForFunction(() => document.querySelector('#own-new'), { timeout: 120e3 }); await idle(p); await tap(p, '#own-new'); await has(p, '#own-go'); assert.equal((await p.$$('#own-base option')).length, 4);
      await tap(p, '#own-go'); assert.match(await text(p, '#dialog .said'), /needs a name/); await type(p, 'own-name', 'My small one'); await p.select('#own-base', '1'); await idle(p); await type(p, 'own-width', 'x'); assert.match(await text(p, '#dialog .said'), /That is no length/); assert.equal(await p.$eval('#own-width', e => e.value), '220.00');
      await type(p, 'own-width', '5'); await tap(p, '#own-go'); assert.match(await text(p, '#dialog .said'), /between 20 and 3000/); await type(p, 'own-width', '180'); await type(p, 'own-depth', '170'); await type(p, 'own-height', '160'); await p.screenshot({ path: `${o.shots}/ownprinter.png` }); await tap(p, '#own-go'); await idle(p); assert.equal(await p.$('dialog[open]'), null); assert.match(await notes(p), /My small one is ready/); assert.match(await text(p, '#printer'), /^My small one/); await wait(600); await p.screenshot({ path: `${o.shots}/ownprinter-2.png` });
      const print = async () => { await slice(p); const g = gcodeOf(await take(b, p)); await press(p, '#tab-prepare'); return g; }; await give(p, model('cube20.stl')); const g = await print(); assert.deepEqual(area(g), [[0, 0], [180, 0], [180, 170], [0, 170]]); assert.equal(Number(conf(g, 'printable_height')), 160); console.log(`  the start of the print goes to ${far(g)} mm at most`); assert.ok(far(g) <= 180 && far(g) > 100);
      await p.reload(); await has(p, '#printer'); await idle(p); await wait(300); await idle(p); await give(p, model('cube20.stl')); assert.deepEqual(area(await print()), [[0, 0], [180, 0], [180, 170], [0, 170]]);
      // the same plate with another firmware and nozzle
      await p.select('#nozzle', '+'); await has(p, '#own-go'); assert.equal(await p.$eval('#own-width', e => e.value), '180.00'); await p.select('#own-base', '0'); await idle(p); await p.select('#own-nozzle', '0.6'); await type(p, 'own-name', 'My small one 0.6'); await tap(p, '#own-go'); await idle(p); const h = await print(); assert.equal(conf(h, 'nozzle_diameter'), '0.6'); assert.equal(conf(h, 'gcode_flavor'), 'klipper'); assert.equal(area(h)[2].join(), '180,170');
      // the name is taken
      await press(p, '#printer'); await tap(p, '#own-new'); await type(p, 'own-name', 'My small one'); const before = (await text(p, '#dialog')).length; await tap(p, '#own-go'); await idle(p); assert.ok(before && (await p.$('dialog[open]') ? await text(p, '#dialog .said') : await notes(p))); return p;
    },
    async ownplate(b, s) {   // Pro: the plate of a printer from the list, round, from a model, with a picture that is there again after a reload
      const p = await ready(b, s, '', 'Creality Ender-3 V3', 'ender-3 v3'); await mode(p, 'pro'); await press(p, 'label:has(#kind-printer)'); await wait(150); await idle(p); const plain = await picture(p); await tap(p, '#own-edit'); await has(p, '#own-go'); assert.equal(await p.$('#own-name'), null); assert.equal(await p.$eval('#own-shape-square', e => e.checked), true); assert.equal(await p.$eval('#own-width', e => e.value), '220.00');
      await choose(p, '#own-picture', red()); assert.match(await text(p, '#dialog'), /red plate\.svg/); await p.screenshot({ path: `${o.shots}/ownplate.png` }); await tap(p, '#own-go'); const colored = await picture(p); await p.screenshot({ path: `${o.shots}/ownplate-2.png` }); console.log(`  red points: ${plain}, with the picture ${colored}`); assert.ok(colored > plain + 300);
      await p.reload(); await has(p, '#printer'); await idle(p); await wait(500); await idle(p); const again = await picture(p); assert.ok(again > plain + 300, `after a reload: ${again}`);
      await tap(p, '#own-edit'); await tap(p, '#own-picture-off'); await tap(p, 'label:has(#own-shape-round)'); await type(p, 'own-width', '200'); await tap(p, 'label:has(#own-zero-middle)'); await tap(p, '#own-go'); assert.ok(await picture(p) < 50); await give(p, model('cube20.stl')); await slice(p); const g = gcodeOf(await take(b, p)), a = area(g); assert.equal(a.length, 128); assert.ok(a.every(([x, y]) => Math.abs(Math.hypot(x, y) - 100) < 0.1)); assert.match(await notes(p) ?? '', /start code goes beyond|Saved/);
      // an outline from a model; what is no model is said
      await press(p, '#tab-prepare'); await tap(p, '#own-edit'); assert.equal(await p.$eval('#own-shape-round', e => e.checked), true); await choose(p, 'label:has(#own-shape-own)', model('testpart.stl')); await p.screenshot({ path: `${o.shots}/ownplate-3.png` }); assert.match(await text(p, '#dialog .said'), /several disjointed areas/); await choose(p, 'label:has(#own-shape-own)', model('brick.stl')); assert.match(await text(p, '#dialog'), /4 corners, taken from a model/); await tap(p, '#own-go'); await idle(p); await tap(p, '#own-edit'); assert.equal(await p.$eval('#own-shape-square', e => e.checked), true, 'four corners are a rectangle'); await p.keyboard.press('Escape'); return p;
    },
  };
};
