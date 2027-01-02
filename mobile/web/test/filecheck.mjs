// The tests of the look through the finished print file: a good one is not talked about, a bad one is asked about before it is saved. Run by page.mjs.
import { open, has, idle, text, press, give, saved, o } from './drive.mjs';
import { mode, row, type } from './settings.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

/** A block as an STL with words. */
const box = (x, y, z) => { const P = [[0, 0, 0], [x, 0, 0], [x, y, 0], [0, y, 0], [0, 0, z], [x, 0, z], [x, y, z], [0, y, z]], F = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
  return `solid box\n${F.map(f => `facet normal 0 0 0\nouter loop\n${f.map(i => `vertex ${P[i].join(' ')}`).join('\n')}\nendloop\nendfacet`).join('\n')}\nendsolid box\n`; };
const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, ready, gcodeOf, model, notes }) => ({
  async filecheck(b, s) {
    const p = await ready(b, s, '', 'Creality K1C', 'creality k1c'); await give(p, model('cube20.stl')); await slice(p);
    assert.doesNotMatch(await notes(p) ?? '', /print this yet|Worth a look|could be checked/, 'nothing is said about a good file'); assert.match(gcodeOf(await take(b, p)), /^G1 /m); assert.equal(await p.$('dialog[open]'), null, 'and nothing is asked');
    // the nozzle goes off in the middle, by a code of one's own
    await press(p, '#tab-prepare'); await mode(p, 'pro'); const id = await row(p, 'layer_change_gcode'); await press(p, `#raw-now-${id}`); await has(p, 'dialog textarea'); await p.$eval('#query', e => { e.value = '{if layer_num == 9}M104 S0{endif}'; }); await press(p, '#code-save'); await idle(p);
    await slice(p); assert.match(await notes(p), /Don't print this yet[^]*The nozzle is off while it prints, 2(\.\d+)? mm above the plate/); await p.screenshot({ path: `${o.shots}/filecheck-stop.png` });
    for (const f of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, f));
    await press(p, '#go'); await has(p, '#answer-0.main'); assert.match(await text(p, '#dialog'), /The nozzle is off[^]*Save or send it anyway\?[^]*Back[^]*Anyway/); await p.screenshot({ path: `${o.shots}/filecheck-asked.png` });
    await p.setViewport({ width: 360, height: 640 }); await wait(400); assert.ok(await p.$$eval('#dialog button', l => l.every(e => { const r = e.getBoundingClientRect(); return r.left >= 0 && r.right <= 361 && r.height >= 40; })), 'both answers can be touched on a phone'); await p.screenshot({ path: `${o.shots}/filecheck-phone.png` }); await p.setViewport({ width: 1366, height: 768 }); await wait(300);
    await press(p, '#answer-0'); await idle(p); await wait(500); assert.deepEqual(fs.readdirSync(b.down), [], 'Back: nothing is saved'); assert.doesNotMatch(await notes(p), /did not work|Nothing was saved/, 'and nobody is told off for it');
    await press(p, '#go'); await has(p, '#answer-1'); await press(p, '#answer-1'); await saved(b); await idle(p); await take(b, p); assert.equal(await p.$('dialog[open]'), null, 'asked once for each slice');
    // in Easy the box does not say that everything fits
    await mode(p, 'easy'); await press(p, '#tab-prepare'); assert.match(await text(p, '.ready-of'), /Don't print this yet/); assert.doesNotMatch(await text(p, '.ready-of'), /Everything fits/); await p.screenshot({ path: `${o.shots}/filecheck-easy.png` });
    await p.close();
    // the skirt beside a full plate: worth a look, with the way out below it, and nobody is asked
    const q = await open(b, s.url), full = path.join(o.tmp, 'full_plate.stl'); fs.writeFileSync(full, box(218, 218, 1)); await has(q, '#printer'); await idle(q); await give(q, full);
    await mode(q, 'pro'); for (const [key, v] of [['skirt_loops', 2], ['skirt_distance', 4]]) { const id = await row(q, key); await type(q, `#raw-now-${id}`, v); }
    await slice(q); assert.match(await notes(q), /Worth a look before you print[^]*The skirt lies up to/); await q.screenshot({ path: `${o.shots}/filecheck-skirt.png` });
    await press(q, '[data-do="check-set:skirt_loops:0"]'); await q.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('[data-do^="check-set"]'), { timeout: 120e3 }); await idle(q);
    assert.doesNotMatch(await notes(q) ?? '', /Worth a look|print this yet/, 'without a skirt there is nothing to say'); const g = gcodeOf(await take(b, q)); assert.match(g, /^; skirt_loops = 0$/m); assert.doesNotMatch(g, /^;TYPE:Skirt/m);
    return q;
  },
});
