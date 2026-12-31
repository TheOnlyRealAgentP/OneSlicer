// The tests of what color changes throw away: Clean or Thrifty, and the table of amounts in Pro. Run by page.mjs.
import { open, has, idle, text, press, printer, give, o } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, conf, notes, ready, gcodeOf, model }) => {
  const color = async (p, i, c) => { await p.$eval(`#color-${i}`, (e, c) => { e.value = c; e.dispatchEvent(new Event('change', { bubbles: true })); }, c); await wait(100); await idle(p); };
  const second = async (p, m) => { await mode(p, 'middle'); await press(p, 'label:has(#kind-parts)'); await idle(p); await p.select('#part-slot-1', '2'); await wait(100); await idle(p); await press(p, 'label:has(#kind-all)'); await mode(p, m); };
  const two = async (b, s, m) => { const p = await ready(b, s); await give(p, model('cube_a.stl'), model('cube_b.stl')); assert.equal(await p.$('#purging'), null, 'one color: nothing to choose'); await press(p, '#slot-add'); await idle(p); await color(p, 0, '#101010'); await color(p, 1, '#ffffff'); await second(p, m); return p; };
  const box = async p => { await press(p, '#purging'); await has(p, 'dialog[open] .purging'); await idle(p); }, close = async p => { await p.keyboard.press('Escape'); await wait(150); assert.equal(await p.$('dialog[open]'), null); };
  const tap = async (p, id) => { await press(p, id); await wait(120); await idle(p); }, grams = t => Number(t.match(/([\d.]+) g/)[1]);
  const type = async (p, id, t) => { await p.$eval(`#${id}`, e => { e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Tab'); await wait(150); await idle(p); }, value = (p, id) => p.$eval(`#${id}`, e => e.value);
  const file = async (b, p) => { await slice(p); const g = gcodeOf(await take(b, p)); return { g, factor: conf(g, 'flush_multiplier'), matrix: conf(g, 'flush_volumes_matrix').split(',').map(Number) }; };
  return {
    async purge(b, s) {   // Thrifty and Clean: what each throws away is said before and after, and it is what the print file does
      const p = await two(b, s, 'easy'); assert.match(await text(p, '#purging'), /Thrifty$/); await box(p); assert.match(await text(p, '#dialog'), /Slice the plate to see grams/); assert.equal(await p.$('#purging-table'), null, 'the table is for Pro'); await close(p);
      const a = await file(b, p); assert.equal(a.factor, '0.3'); const note = await notes(p); assert.match(note, /Color changes throw away [\d.]+ g.*\n+.*Set to Thrifty/s); const less = grams(note);
      await press(p, '.notes button[data-do="purging:open"]'); await has(p, 'dialog[open] .purging'); await idle(p); await p.screenshot({ path: `${o.shots}/purging.png` }); const said = await text(p, '#purging-clean'); assert.match(said, /about [\d.]+ g/); assert.equal(await p.$eval('#purging-thrifty', e => e.getAttribute('aria-pressed')), 'true');
      await tap(p, '#purging-clean'); assert.equal(await p.$eval('#purging-clean', e => e.getAttribute('aria-pressed')), 'true'); await close(p); assert.match(await notes(p), /Slice again/); await press(p, '#tab-prepare'); assert.match(await text(p, '#purging'), /Clean$/);
      const c = await file(b, p), more = grams(await notes(p)); assert.equal(c.factor, '1'); assert.deepEqual(a.matrix, c.matrix.map(v => Math.round(v * 0.3)), 'the print file has the amounts with the factor in them'); console.log(`  thrown away: ${less} g, clean ${more} g, said before ${grams(said)} g`); assert.ok(more > less * 2 && Math.abs(more - grams(said)) < more * 0.03);
      await press(p, '.notes button[data-do="purging:open"]'); await has(p, 'dialog[open] .purging'); await idle(p); const back = grams(await text(p, '#purging-thrifty')); assert.ok(Math.abs(back - less) < less * 0.05, `and the other way: ${back} g`); await close(p);
      // it belongs to the project, and that is there again after a reload
      await wait(1500); await p.reload(); await has(p, '#printer'); await idle(p); await wait(500); await idle(p); assert.match(await text(p, '#purging'), /Clean/); return p;
    },
    async purgetable(b, s) {   // Pro: an amount for each change, typed as it is printed; the factor; worked out again; what cannot be is said and not taken
      const p = await two(b, s, 'pro'); await box(p); assert.equal(await p.$('#purging-0-1'), null); await tap(p, '#purging-table'); const [dark, light] = [Number(await value(p, 'purging-0-1')), Number(await value(p, 'purging-1-0'))]; assert.ok(dark > light, `white after black takes more: ${dark}, ${light}`); assert.equal(await p.$eval('#purging-calc', e => e.disabled), true);
      await type(p, 'purging-0-1', '150'); assert.equal(await value(p, 'purging-0-1'), '150'); assert.equal(await value(p, 'purging-1-0'), String(light)); assert.equal(await p.$eval('#purging-calc', e => e.disabled), false); await p.screenshot({ path: `${o.shots}/purgetable.png` });
      for (const t of ['x', 'x', '-5', '99999']) { await type(p, 'purging-0-1', t); assert.match(await text(p, '#dialog .said'), new RegExp(`“${t}” is not taken over. It takes a number from 0 to`)); assert.equal(await value(p, 'purging-0-1'), '150', t); } await type(p, 'purging-factor', '7'); assert.match(await text(p, '#dialog .said'), /from 0 to 3/);
      await type(p, 'purging-factor', '0.6'); assert.equal(await text(p, '#dialog .said') || '', ''); assert.equal(await value(p, 'purging-0-1'), '300'); assert.match(await text(p, '#dialog'), /your own factor, 0.6 times/); await close(p); assert.match(await text(p, '#purging'), /Own amount/); const a = await file(b, p); assert.equal(a.factor, '0.6'); assert.equal(a.matrix[1], 300); assert.equal(a.matrix[0], 0);
      await press(p, '#tab-prepare'); await box(p); await tap(p, '#purging-table'); await tap(p, '#purging-calc'); assert.equal(await value(p, 'purging-0-1'), String(Math.round(dark / 0.3 * 0.6))); await tap(p, '#purging-thrifty'); assert.equal(await value(p, 'purging-0-1'), String(dark)); await close(p);
      // another color: other amounts
      await color(p, 1, '#202020'); await box(p); await tap(p, '#purging-table'); assert.ok(Number(await value(p, 'purging-0-1')) < dark, 'nearly the same color takes less'); await type(p, 'purging-1-0', '140'); await close(p);
      // kept with the settings, although a computer does not keep the plate
      await p.reload(); await has(p, '#printer'); await idle(p); await wait(300); await idle(p); await box(p); await tap(p, '#purging-table'); assert.equal(await value(p, 'purging-1-0'), '140'); assert.equal(await p.$eval('#purging-calc', e => e.disabled), false); await close(p); return p;
    },
    async purgetwo(b, s) {   // a printer with two nozzles has a table for each
      const p = await ready(b, s, '', 'Bambu Lab H2D', 'h2d'); await mode(p, 'pro'); if ((await p.$$('.mat')).length < 2) { await press(p, '#slot-add'); await idle(p); } await color(p, 0, '#101010'); await color(p, 1, '#ffffff'); await box(p); await tap(p, '#purging-table'); await p.screenshot({ path: `${o.shots}/purgetwo.png` }); assert.equal((await p.$$('[id^=purging-nozzle-]')).length, 2); console.log('  ' + (await p.$$eval('.purging .seg span', l => l.map(e => e.innerText))).join(', '));
      const was = await value(p, 'purging-0-1'); await tap(p, 'label:has(#purging-nozzle-1)'); await type(p, 'purging-0-1', '222'); assert.equal(await value(p, 'purging-0-1'), '222'); await tap(p, 'label:has(#purging-nozzle-0)'); assert.equal(await value(p, 'purging-0-1'), was, 'the other nozzle keeps its own'); await tap(p, 'label:has(#purging-nozzle-1)'); assert.equal(await value(p, 'purging-0-1'), '222'); await close(p); return p;
    },
  };
};
