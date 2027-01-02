// The tests of what color changes throw away: Clean or Thrifty, and the table of amounts in Pro. Run by page.mjs.
import { open, has, idle, text, press, printer, give, o, soon } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict'; import fs from 'node:fs'; import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// a project with two parts, the second one in the second filament (the test of the phone makes one, too)
export const colors = ({ ready, model }) => {
  const color = async (p, i, c) => { await p.$eval(`#color-${i}`, (e, c) => { e.value = c; e.dispatchEvent(new Event('change', { bubbles: true })); }, c); await wait(100); await idle(p); };
  const second = async (p, m) => { await mode(p, 'middle'); await press(p, 'label:has(#kind-parts)'); await idle(p); await p.select('#part-slot-1', '2'); await wait(100); await idle(p); await press(p, 'label:has(#kind-all)'); await mode(p, m); };
  const two = async (b, s, m, ...who) => { const p = await ready(b, s, ...who); await give(p, model('cube_a.stl'), model('cube_b.stl')); assert.equal(await p.$('#purging'), null, 'one color: nothing to choose'); await press(p, '#slot-add'); await idle(p); await color(p, 0, '#101010'); await color(p, 1, '#ffffff'); await second(p, m); return p; };
  return { color, second, two };
};
export default ({ take, slice, conf, notes, ready, gcodeOf, model }) => {
  const { color, second, two } = colors({ ready, model });
  const box = async p => { await press(p, '#purging'); await has(p, 'dialog[open] .purging'); await idle(p); }, close = async p => { await p.keyboard.press('Escape'); await wait(150); await soon(async () => assert.equal(await p.$('dialog[open]'), null)); };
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
    async purgeinside(b, s) {   // where the old color goes: a tower, or the part itself; what was put inside is said, and a choice that helps can be taken
      const p = await two(b, s, 'middle'), on = id => p.$eval(`#purging-to-${id}`, e => e.getAttribute('aria-pressed') === 'true');
      await box(p); assert.match(await text(p, '#dialog'), /Where the old color goes/); assert.equal(await on('tower'), true); assert.equal(await p.$('#purging-inside'), null); await close(p);
      const a = await file(b, p); assert.equal(conf(a.g, 'purge_inside'), undefined, 'off: nothing of it is in the file'); assert.match(a.g, /Prime tower/);
      await press(p, '#tab-prepare'); await box(p); await tap(p, '#purging-to-inside'); assert.equal(await on('inside'), true); await close(p);
      const c = await file(b, p); assert.equal(conf(c.g, 'purge_inside'), '1'); assert.equal(conf(c.g, 'enable_prime_tower'), '0'); assert.doesNotMatch(c.g, /FEATURE: Prime tower|TYPE:Prime tower/);
      await press(p, '.notes button[data-do="purging:open"]'); await has(p, 'dialog[open] .purging'); await idle(p); const said = await text(p, '#purging-inside'); console.log(`  ${said}`); assert.match(said, /go(es)? into the part/); await p.screenshot({ path: `${o.shots}/purgeinside.png` });
      // what is offered when room is short is done with one press
      const help = await p.$('#purging-do-tower') ? '#purging-do-tower' : '#purging-to-tower'; await tap(p, help); assert.equal(await on('tower'), true); await close(p); const d = await file(b, p); assert.equal(conf(d.g, 'enable_prime_tower'), '1'); return p;
    },
    async oldcolor(b, s) {   // "no purge tower" is found: a row of its own says where the old color goes and what that costs, Compare slices each way, and the search knows its words
      const p = await two(b, s, 'easy'), row = async () => (await text(p, '#old-color')).replace(/\s+/g, ' '), on = id => p.$eval(`#purging-to-${id}`, e => e.getAttribute('aria-pressed') === 'true'), cost = id => p.$eval(`#purging-to-${id} .takes-all`, e => e.innerText).catch(() => ''), place = async () => { await press(p, '#old-color'); await has(p, 'dialog[open] .purging'); await idle(p); };
      assert.match(await row(), /^Old color Into a tower$/); await file(b, p); await press(p, '#tab-prepare'); await wait(200); await idle(p); assert.match(await row(), /Into a tower [\d.]+ g thrown away$/);
      await place(); assert.equal(await p.$eval('.purging h3', e => e.innerText), 'Where the old color goes', 'it comes first'); assert.match(await cost('tower'), /^[\d.]+ g thrown away\. [\d.]+ g and .* in all$/); assert.equal(await cost('inside'), '', 'not known yet'); await p.screenshot({ path: `${o.shots}/oldcolor.png` });
      // each way is sliced beside the project
      await press(p, '#purging-compare'); await has(p, '.tries #tries-old_color:checked'); await idle(p); const rows = () => p.$$eval('.tries tbody tr', l => l.map(e => e.innerText.replace(/\s+/g, ' '))); assert.equal((await rows()).length, 3); await press(p, '#tries-go'); await p.waitForFunction(() => /All compared/.test(document.querySelector('#tries-go')?.innerText ?? ''), { timeout: 300e3 }); console.log('  ' + (await rows()).join('\n  ')); await p.screenshot({ path: `${o.shots}/oldcolor-compared.png` }); await close(p);
      await place(); const waste = async id => Number((await cost(id)).match(/^([\d.]+) g/)?.[1] ?? 0); assert.match(await cost('inside'), /in all$/); assert.match(await cost('own'), /in all$/); assert.ok(await waste('inside') < await waste('tower')); const was = await cost('tower'), then = await cost('inside');
      // taken, and sliced: it is what was said, and the others are still known
      await tap(p, '#purging-to-inside'); assert.equal(await on('inside'), true); await close(p); assert.match(await row(), /Into the part, no tower$/); await file(b, p); await press(p, '#tab-prepare'); await wait(200); await idle(p); await place(); assert.equal(await cost('inside'), then); assert.equal(await cost('tower'), was); await close(p);
      // by other words, in the settings
      await mode(p, 'pro'); for (const w of ['tower', 'poop', 'waste', 'flush']) { await p.$eval('#search', e => { e.focus(); e.select(); }); await p.keyboard.type(w); await wait(250); await has(p, '#easy-go-colors-place'); } await press(p, '#easy-go-colors-place'); await has(p, 'dialog[open] .purging'); assert.equal(await on('inside'), true); await close(p);
      // one color: nothing of it
      await mode(p, 'easy'); await press(p, '#slot-del-1, #mat-del-1'); await wait(200); await idle(p); assert.equal(await p.$('#old-color'), null); return p;
    },
    async oldcolorphone(b, s) {   // on a phone with two filaments, and in the window of a small Chromebook with four: the row is there, and everything below it is reached by scrolling
      const p = await two(b, s, 'easy'), sees = async id => { await p.$eval(id, e => e.scrollIntoView({ block: 'center' })); await wait(150); return p.$eval(id, e => { const r = e.getBoundingClientRect(), on = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return r.left >= -1 && r.right <= innerWidth + 1 && !!on && (e.contains(on) || on.contains(e)); }); };
      await p.setViewport({ width: 390, height: 844, hasTouch: true, isMobile: true, deviceScaleFactor: 2 }); await p.waitForFunction(() => document.body.dataset.phone === 'upright', { timeout: 20e3 }); await wait(300); await idle(p); await press(p, '#grip'); await wait(400); assert.ok(await sees('#old-color')); assert.match(await text(p, '#old-color'), /Into a tower/); await p.screenshot({ path: `${o.shots}/oldcolor-phone.png` });
      await press(p, '#old-color'); await has(p, 'dialog[open] .purging'); await idle(p); const wide = await p.evaluate(() => { const d = document.querySelector('dialog[open]').getBoundingClientRect(); return [d.left >= -1 && d.right <= innerWidth + 1, [...document.querySelectorAll('dialog[open] *')].filter(e => e.getBoundingClientRect().width && e.getBoundingClientRect().right > d.right + 1).map(e => e.id || e.className)]; }); assert.deepEqual(wide, [true, []]); await p.screenshot({ path: `${o.shots}/oldcolor-phone-box.png` }); await press(p, '#purging-to-inside'); await wait(150); await idle(p); await press(p, '#dialog-close'); await wait(150); await soon(async () => assert.match(await text(p, '#old-color'), /Into the part, no tower/));
      await p.setViewport({ width: 1366, height: 768 }); await p.waitForFunction(() => !document.body.dataset.phone, { timeout: 20e3 }); await wait(300); for (let n = 2; n < 4; n++) { await press(p, '#slot-add'); await wait(150); await idle(p); } assert.equal(await p.$$eval('[id^=mat-][data-do^="material:"]', l => l.length), 4);
      // one panel that scrolls as a whole: nothing in it keeps a strip for itself
      assert.deepEqual(await p.$$eval('#side *', l => l.filter(e => /auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1).map(e => e.id || e.className)), []); for (const id of ['#old-color', '#strength-strong', '#more-part']) assert.ok(await sees(id === '#strength-strong' ? '.card:has(#strength-strong)' : id), id); await p.$eval('#old-color', e => e.scrollIntoView({ block: 'start' })); await wait(200); await p.screenshot({ path: `${o.shots}/oldcolor-four.png` }); return p;
    },
    async purgebyfile(b, s) {   // a K2 Plus decides by itself how much it purges, until the print file does: then every change stands in it, and the old color can go inside
      const p = await two(b, s, 'middle', '', 'Creality K2 Plus', 'k2 plus'), on = id => p.$eval(`#purging-${id}`, e => e.getAttribute('aria-pressed') === 'true'), g0 = (await file(b, p)).g;
      assert.doesNotMatch(g0, /M8200/); assert.equal(conf(g0, 'purge_by_file'), undefined);
      await press(p, '#tab-prepare'); await box(p); assert.equal(await p.$eval('#purging-to-inside', e => e.disabled), true); assert.match(await text(p, '#purging-by-file'), /1\.1\.4\.8 or later.*Nobody has tried it/s); assert.equal(await on('by-file'), false);
      await tap(p, '#purging-by-file'); assert.equal(await on('by-file'), true); await tap(p, '#purging-to-inside'); assert.equal(await on('to-inside'), true); await p.screenshot({ path: `${o.shots}/purgebyfile.png` }); await close(p);
      const g = (await file(b, p)).g, count = w => g.split('\n').filter(l => l.startsWith(w)).length; assert.equal(conf(g, 'purge_by_file'), '1'); assert.ok(count('M8200 P') > 50, 'a change on every layer'); assert.equal(count('M8200 P'), count('M8200 O')); assert.equal(count('M8200 C'), count('M8200 L')); fs.writeFileSync(path.join(o.tmp, 'by_file.gcode'), g);
      // and back again
      await press(p, '#tab-prepare'); await box(p); await tap(p, '#purging-by-file'); assert.equal(await on('by-file'), false); await close(p); return p;
    },
    async purgetwo(b, s) {   // a printer with two nozzles has a table for each
      const p = await ready(b, s, '', 'Bambu Lab H2D', 'h2d'); await mode(p, 'pro'); if ((await p.$$('.mat')).length < 2) { await press(p, '#slot-add'); await idle(p); } await color(p, 0, '#101010'); await color(p, 1, '#ffffff'); await box(p); await tap(p, '#purging-table'); await p.screenshot({ path: `${o.shots}/purgetwo.png` }); assert.equal((await p.$$('[id^=purging-nozzle-]')).length, 2); console.log('  ' + (await p.$$eval('.purging .seg span', l => l.map(e => e.innerText))).join(', '));
      const was = await value(p, 'purging-0-1'); await tap(p, 'label:has(#purging-nozzle-1)'); await type(p, 'purging-0-1', '222'); assert.equal(await value(p, 'purging-0-1'), '222'); await tap(p, 'label:has(#purging-nozzle-0)'); assert.equal(await value(p, 'purging-0-1'), was, 'the other nozzle keeps its own'); await tap(p, 'label:has(#purging-nozzle-1)'); assert.equal(await value(p, 'purging-0-1'), '222'); await close(p); return p;
    },
  };
};
