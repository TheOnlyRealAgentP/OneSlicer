// The test of the table with all parts. Run by page.mjs.
import { has, idle, text, press, give, o, soon } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, ready, gcodeOf, model }) => {
  const tap = async (p, id) => { await press(p, id); await wait(120); await idle(p); }, value = (p, id) => p.$eval(`#${id}`, e => e.type === 'checkbox' ? e.checked : e.value);
  const type = async (p, id, t) => { await p.$eval(`#${id}`, e => { e.scrollIntoView({ block: 'center', inline: 'center' }); e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Tab'); await wait(120); await idle(p); };
  const heights = g => [...new Set([...g.matchAll(/^; ?LAYER_HEIGHT: ([\d.]+)/gm)].map(m => Number(m[1]).toFixed(2)))];
  return {
    async table(b, s) {   // each part has its own values in one table: typed, taken back, one alone or a group; the print follows
      const p = await ready(b, s); await give(p, model('cube_a.stl'), model('cube_b.stl')); await mode(p, 'middle'); await tap(p, 'label:has(#kind-parts)'); await tap(p, '#parts-table'); await has(p, 'dialog[open] .table'); assert.equal(await p.$('#table-0-0-extruder'), null, 'one material: no choice'); assert.equal((await p.$$('.table tr')).length, 3);
      const usual = await value(p, 'table-1-0-sparse_infill_density'); await type(p, 'table-0-0-sparse_infill_density', '55'); assert.equal(await value(p, 'table-0-0-sparse_infill_density'), '55'); assert.equal(await value(p, 'table-1-0-sparse_infill_density'), usual); assert.ok(await p.$('#table-0-0-sparse_infill_density-back'));
      for (const [k, t, w] of [['sparse_infill_density', '140', '0 to 100'], ['wall_loops', '2.5', 'a whole number'], ['outer_wall_speed', 'fast', 'a number']]) { const was = await value(p, `table-0-0-${k}`); await type(p, `table-0-0-${k}`, t); assert.match(await text(p, '#dialog .said'), new RegExp(`“${t}” is not taken over. It takes ${w}`)); assert.equal(await value(p, `table-0-0-${k}`), was); }
      await type(p, 'table-1-0-layer_height', '0.12'); await tap(p, '#table-1-0-enable_support'); assert.equal(await value(p, 'table-1-0-enable_support'), true); await type(p, 'table-0-0-name', 'Left one'); await p.select('#table-0-0-brim_type', 'no_brim'); await wait(120); await idle(p); await p.screenshot({ path: `${o.shots}/table.png` });
      // by group; one back, then all of the group
      await tap(p, 'label:has(#table-group-quality)'); assert.equal(await p.$('#table-0-0-brim_type'), null); assert.ok(await p.$('#table-1-0-layer_height-back')); await tap(p, 'label:has(#table-group-all)'); await tap(p, '#table-1-0-enable_support-back'); assert.equal(await value(p, 'table-1-0-enable_support'), false);
      await p.keyboard.press('Escape'); await wait(150); await soon(async () => assert.match(await text(p, '.parts'), /Left one/)); await slice(p); const g = gcodeOf(await take(b, p)); assert.ok(heights(g).includes('0.12') && heights(g).includes('0.20'), heights(g).join()); await press(p, '#tab-prepare'); await tap(p, '#parts-table'); await tap(p, 'label:has(#table-group-quality)'); await tap(p, '#table-all-back'); assert.equal(await p.$('#table-1-0-layer_height-back'), null); await tap(p, 'label:has(#table-group-all)'); assert.ok(await p.$('#table-0-0-sparse_infill_density-back'), 'the other groups stay'); await tap(p, '#table-all-back'); assert.equal(await p.$('#table-0-0-sparse_infill_density-back'), null); assert.equal(await p.$eval('#table-all-back', e => e.disabled), true); return p;
    },
    tablephone: Object.assign(async (b, s) => {   // on a phone the table is moved sideways inside its box, and a finger finds everything
      const p = await ready(b, s); await give(p, model('cube_a.stl'), model('cube_b.stl')); await mode(p, 'middle'); await tap(p, 'label:has(#kind-parts)'); await tap(p, '#parts-table'); await has(p, 'dialog[open] .table'); await type(p, 'table-0-0-wall_loops', '4'); await p.screenshot({ path: `${o.shots}/table-phone.png` });
      const r = await p.evaluate(() => { const d = document.querySelector('dialog'), g = d.querySelector('.grid'), small = [...d.querySelectorAll('input:not([type=checkbox]):not([type=radio]), select, button')].filter(e => { const r = e.getBoundingClientRect(); return r.width && r.height < 43.5; }).map(e => e.id); return { box: d.getBoundingClientRect().width === innerWidth && d.scrollWidth <= d.clientWidth + 1, moves: g.scrollWidth > g.clientWidth + 100, small }; }); assert.deepEqual(r, { box: true, moves: true, small: [] }); assert.equal(await value(p, 'table-0-0-wall_loops'), '4'); return p;
    }, { browser: { width: 390, height: 844, touch: true } }),
  };
};
