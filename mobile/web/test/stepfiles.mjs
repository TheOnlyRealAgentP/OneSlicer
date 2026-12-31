// The tests of STEP files in the page, run by page.mjs. The program for them by itself: step.mjs. Small files are those of the engine's own tests; the large ones are made by bigstep.cpp.
import { open, has, idle, text, press, printer, give, o } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, notes, parts, ready, gcodeOf, model }) => {
  const size = async p => (await parts(p)).map(t => t.replace(/^\S+ /, ''));
  const memory = (b, gb) => b.pages().then(l => l[0].evaluateOnNewDocument(gb => Object.defineProperty(navigator, 'deviceMemory', { value: gb }), gb));
  const T = {
    async steps(b, s) {   // a STEP file is opened like any other: its solids are pieces of one part with their names; it is fetched only then, and there without a network afterwards
      const p = await ready(b, s); assert.ok(!s.asked.some(u => /step/.test(u))); await give(p, model('plate-small.step')); assert.equal(await notes(p), null); assert.deepEqual(await size(p), ['21 × 32 × 6 mm']); assert.ok(s.asked.some(u => /step\.wasm/.test(u))); await p.screenshot({ path: `${o.shots}/step.png` }); await slice(p); const g = gcodeOf(await take(b, p)); assert.match(g, /^; total layer number: 30$/m); await press(p, '#tab-prepare');
      await mode(p, 'middle'); await give(p, model('utf8_part_names.step')); await press(p, 'label:has(#kind-parts)'); const l = await p.$$eval('.parts li', l => l.map(e => e.innerText.replace(/\s+/g, ' ').trim())); assert.ok(['pièce', 'Gehäuse', 'bracket'].every(n => l.some(t => t.startsWith(n))), l.join());
      // in a ZIP file it is offered like the others; and a Draco file, which the engine reads by itself
      const zip = path.join(o.tmp, 'parts.zip'); fs.rmSync(zip, { force: true }); execFileSync('zip', ['-q', '-j', zip, model('bear.step'), model('cube20.stl')]); await mode(p, 'easy'); await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await (await p.$('#file')).uploadFile(zip); await has(p, '#zip-go', 60e3); assert.equal((await p.$$('dialog[open] input[type=checkbox]')).length >= 2, true); await press(p, '#zip-go'); await wait(300); await p.waitForFunction(() => !document.body.dataset.busy && !document.querySelector('dialog[open]'), { timeout: 60e3 }); await idle(p); assert.equal((await parts(p)).length, 2); await give(p, path.join(import.meta.dirname, '../../../work/orca/resources/calib/vfa/vfa.drc')); assert.equal((await parts(p)).length, 3);
      await p.waitForFunction(async () => { for (const n of await caches.keys()) if ((await (await caches.open(n)).keys()).some(r => r.url.endsWith('step/step.wasm'))) return true; return false; }, { timeout: 60e3, polling: 200 }); s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await give(p, model('bear.step')); assert.equal((await parts(p)).length, 1, 'without a network'); s.down = false; return p;
    },
    async stepcoarse(b, s) {   // more triangles than this device can take: made again, coarser, which is said; and as fine as drawn when the person wants it
      if (!fs.existsSync(model('plate-mid.step'))) { console.log('  no plate-mid.step (bigstep.cpp): left out'); return ready(b, s); }
      await memory(b, 2); const p = await ready(b, s); await give(p, model('plate-mid.step')); assert.match(await notes(p), /Shown a little coarser/); console.log('  ' + (await notes(p)).replace(/\n+/g, ' | ')); assert.match(await notes(p), /exact to 0\.0[13] mm/); await p.screenshot({ path: `${o.shots}/step-coarse.png` }); assert.equal((await parts(p)).length, 1); const n = () => p.evaluate(() => document.querySelector('.parts li')?.innerText);
      await press(p, '[data-do="step:fine"]'); await wait(300); await p.waitForFunction(() => !document.body.dataset.busy, { timeout: 120e3 }); await idle(p); assert.equal((await parts(p)).length, 1, 'in place of the coarse one'); assert.doesNotMatch(await notes(p) ?? '', /coarser/); assert.match(await n(), /131 × 131 × 6 mm/); return p;
    },
    async stepstop(b, s) {   // reading can be canceled; a broken file, a cut one and a missing network end with a calm sentence, and the page goes on
      const p = await ready(b, s); await give(p, model('cube20.stl')); const big = fs.existsSync(model('plate-large.step')) ? 'plate-large.step' : 'plate-small.step'; await (await p.$('#file')).uploadFile(model(big)); await has(p, '#busy-stop', 30e3); await wait(1500); await p.screenshot({ path: `${o.shots}/step-busy.png` }); const t = Date.now(); await press(p, '#busy-stop').catch(() => {}); await p.waitForFunction(() => !document.body.dataset.busy, { timeout: 10e3 }); console.log(`  canceled after ${Date.now() - t} ms`); await idle(p); assert.deepEqual(await size(p), ['20 × 20 × 20 mm']); assert.equal(await notes(p), null, 'canceled by the person: nothing to say'); for (let i = 0; i < 50 && p.workers().some(w => /step\.js/.test(w.url())); i++) await wait(100); assert.ok(!p.workers().some(w => /step\.js/.test(w.url())), 'its memory is free again');
      for (const f of ['broken.step', 'cut.step']) { await give(p, model(f)); assert.match(await notes(p), new RegExp(`${f.replace('.', '\\.')} could not be read\\. Save it once more as STEP`)); await press(p, '.note [data-do^=close-note]'); } assert.equal((await parts(p)).length, 1);
      await give(p, model('bear.step')); assert.equal((await parts(p)).length, 2, 'and the next one works'); return p;
    },
    async stepaway(b, s) {   // the program for STEP files doesn't come: that is said
      s.missing = /step\/step\./; const p = await ready(b, s); await give(p, model('bear.step')); assert.match(await notes(p), /could not be fetched\. Is there a network\?/); s.missing = null; await give(p, model('bear.step')); assert.equal((await parts(p)).length, 1); return p;
    },
  };
  return T;
};
