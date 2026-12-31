// The tests of the calibration prints, run by page.mjs.
import { open, has, idle, text, press, printer, give, o } from './drive.mjs';
import { mode, set } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms)), card = async p => (await text(p, '#guide') ?? '').replace(/\s*\n\s*/g, ' | '), kept = p => p.evaluate(() => JSON.parse(localStorage['oneslicer-web.choice']));
const nums = (g, re) => [...new Set([...g.matchAll(re)].map(m => Number(m[1])))];

export default ({ take, slice, notes, parts, ready, gcodeOf, model }) => {
  const setUp = async (p, id) => { if (await p.evaluate(() => document.body.dataset.tab) !== 'models') await press(p, '#tab-models'); await has(p, '#words'); if (!await p.$('#calib')) await press(p, '#fold-calib'); await press(p, `#calib-${id}`); await has(p, '#calib-go'); await idle(p); };
  const go = async p => { await press(p, '#calib-go'); await wait(200); await p.waitForFunction(() => !document.body.dataset.busy && (!document.querySelector('dialog[open]') || document.querySelector('.notes')), { timeout: 120e3 }); await idle(p); };
  const typed = async (p, key, t) => { await p.$eval(`#calib-${key}`, e => { e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Tab'); await wait(80); };
  /// what each test has to have in its print file
  const HAS = {
    temp: g => { const t = nums(g, /^M10[49] S(\d+)/gm).filter(x => x >= 180); return [t.length >= 8 && t.includes(230) && t.includes(190), `temperatures ${t.join(' ')}`]; },
    max_flowrate: g => { const f = nums(g, /^G1 .*F(\d+)/gm); return [f.length > 20, `${f.length} speeds`]; },
    pa: g => { const k = nums(g, /^M900 K([\d.]+)/gm); return [k.length > 20, `${k.length} values, up to ${Math.max(...k)}`]; },
    flowrate: g => [g.length > 200e3, `${(g.length / 1e6).toFixed(1)} MB`],
    retraction: g => { const e = nums(g, /^G1 E-([\d.]+)/gm); return [e.length > 5, `${e.length} lengths of retraction`]; },
    cornering: g => { const j = nums(g, /^M205 X([\d.]+)/gm); return [j.length > 5, `${j.length} values of jerk`]; },
    is_freq: g => { const f = g.match(/^(M593|SET_INPUT_SHAPER|M970|M974|M975).*/gm) ?? []; return [f.length > 5, `${f.length} orders for the shaper, ${f[1]}`]; },
    is_damp: g => { const f = g.match(/^(M593|SET_INPUT_SHAPER|M970|M974|M975).*/gm) ?? []; return [f.length > 5, `${f.length} orders for the shaper, ${f[1]}`]; },
    vfa: g => { const f = nums(g, /^G1 .*F(\d+)/gm); return [f.length > 10, `${f.length} speeds`]; },
  };
  return {
    async calibration(b, s) {   // each test comes onto the plate, is sliced and has in its print file what it is about; afterwards everything is as it was
      const p = await ready(b, s); await press(p, '.card:has(#quality-fine)'); await wait(100); await idle(p); const side = async () => (await text(p, '#side')).replace(/\s+/g, ' '), was = await side(), before = await kept(p); await press(p, '#tab-models'); await press(p, '#fold-calib'); assert.equal((await p.$$('.tests li')).length, 9); await p.screenshot({ path: `${o.shots}/calib-list.png` });
      assert.ok(await p.$eval('#calib-is_freq', e => e.disabled)); assert.match(await text(p, '.tests'), /measure this themselves/); let state = [was, before];
      for (const id of Object.keys(HAS).filter(x => !o.guide || o.guide.split(',').includes(x))) {
        // input shaping: with a printer whose firmware knows it
        if (id === 'is_freq') { await press(p, '#tab-prepare'); await printer(p, 'voron 2.4', 'Voron 2.4 300'); await idle(p); state = [await side(), await kept(p)]; }
        const t = Date.now(); await setUp(p, id); if (['temp', 'pa'].includes(id)) await p.screenshot({ path: `${o.shots}/calib-${id}.png` }); await go(p); assert.doesNotMatch(await notes(p) ?? '', /not|wrong|could|valid/i, id); const n = (await parts(p)).length; assert.ok(n > 0, id); assert.match(await card(p), /^Test print \|/); assert.deepEqual((await kept(p)).changed, state[1].changed, 'what is stored stays the person\'s'); await p.screenshot({ path: `${o.shots}/calib-${id}-plate.png` });
        await slice(p); const [ok, what] = HAS[id](gcodeOf(await take(b, p))); console.log(`  ${id}: ${n} parts, ${what}, ${((Date.now() - t) / 1000).toFixed(0)} s`); assert.ok(ok, `${id}: ${what}`); await press(p, '#calib-back'); await wait(200); await idle(p); assert.equal(await card(p), ''); await press(p, '#tab-prepare'); assert.equal(await side(), state[0], `${id}: as it was`); assert.ok(await p.$('#drop'));
      }
      return p;
    },
    async calibsafe(b, s) {   // nonsense makes no test; the plate is only emptied after it was said; a test does not outlive the visit; its settings can be kept
      const p = await ready(b, s); await give(p, model('cube20.stl')); await press(p, '.card:has(#strength-strong)'); await wait(100); await idle(p); const before = await kept(p); await setUp(p, 'temp'); assert.match(await text(p, '#dialog'), /takes the place of everything/); assert.equal(await p.$eval('#calib-filament_type', e => e.selectedOptions[0].text), 'PLA'); await press(p, '#dialog-close'); await press(p, '#tab-prepare'); assert.equal((await parts(p)).length, 1, 'closed: nothing happened');
      await setUp(p, 'temp'); await p.select('#calib-filament_type', '2'); await wait(200); await idle(p); assert.equal(await p.$eval('#calib-start', e => e.value), '250', 'another material, other temperatures'); await typed(p, 'start', '100'); await typed(p, 'end', '900'); await go(p); assert.ok(await notes(p), 'it is said'); console.log('  nonsense: ' + (await notes(p)).replace(/\n+/g, ' | ').slice(0, 160)); if (await p.$('dialog[open]')) await press(p, '#dialog-close'); assert.equal(await card(p), ''); const now = await kept(p); assert.deepEqual([now.strength, now.changed], [before.strength, before.changed]);
      await setUp(p, 'retraction'); await go(p); assert.match(await card(p), /Retraction/); await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); assert.equal(await card(p), ''); const then = await kept(p); assert.deepEqual([then.strength, then.changed], [before.strength, before.changed], 'the next visit begins with what the person had'); assert.ok(await p.$eval('#strength-strong', e => e.checked));
      await setUp(p, 'retraction'); await go(p); await press(p, '#calib-keep'); await wait(150); assert.equal(await card(p), ''); assert.equal((await parts(p)).length, 1); return p;
    },
    async calibparts(b, s) {   // the parts of the tests are fetched when they are needed; without a network that is said, and nothing is lost
      const p = await ready(b, s); assert.ok(!s.asked.some(u => /calib\.pack/.test(u))); s.missing = /calib\.pack/; await give(p, model('cube20.stl')); await setUp(p, 'vfa'); await go(p); assert.match(await notes(p), /could not be fetched\. Is there a network\?/); if (await p.$('dialog[open]')) await press(p, '#dialog-close'); await press(p, '#tab-prepare'); assert.equal((await parts(p)).length, 1, 'the plate is untouched'); s.missing = null; await setUp(p, 'vfa'); await go(p); assert.match(await card(p), /Fine upright lines/);
      // the search of the settings leads there
      await press(p, '#calib-back'); await wait(200); await idle(p); await mode(p, 'middle'); await p.type('#search', 'calibr'); await press(p, '#calib-show'); await has(p, '.tests'); return p;
    },
  };
};
