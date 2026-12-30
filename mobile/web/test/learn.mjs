// The tests of the examples on the Models page: the guided ones with their card, and the shelf of useful objects. Run by page.mjs.
import { open, has, idle, text, press, printer, give, o } from './drive.mjs';
import { mode, value } from './settings.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';

const models = async p => { await press(p, await p.$eval('#foot', e => getComputedStyle(e).display) === 'none' ? '#tab-models' : '#foot-models'); await has(p, '#words'); };
const card = async p => (await text(p, '#guide') ?? '').replace(/\s*\n\s*/g, ' | ');
const at = async p => Number((await card(p)).match(/\| (\d) of \d/)?.[1] ?? 0);
const kept = p => p.evaluate(() => JSON.parse(localStorage['oneslicer-web.choice']));
const wait = ms => new Promise(r => setTimeout(r, ms));

export default ({ take, slice, conf, notes, parts, ready, gcodeOf, model, unzip }) => {
  const start = async (p, id) => { await models(p); if (!await p.$('#guides')) await press(p, '#fold-guides'); await press(p, `#learn-${id}`); await has(p, '#guide-next'); await idle(p); };
  /// does what the card says by pressing what is marked, and nothing else; `own`: what a marked control needs beyond a press
  const through = async (b, p, name, own = {}) => {
    const seen = [];
    for (let i = 0; i < 40; i++) {
      const t = await card(p), n = await at(p); if (!n) return seen; if (seen.at(-1) !== t) seen.push(t);
      await wait(150); const m = await p.evaluate(() => { const l = [...document.querySelectorAll('.marked')]; if (l.length > 1) return 'several'; const e = l[0]; if (!e) return ''; const r = e.getBoundingClientRect(); return r.top >= -1 && r.bottom <= innerHeight + 1 && r.left >= -1 && r.right <= innerWidth + 1 ? (e.id ? '#' + e.id : `${e.tagName.toLowerCase()}:has(#${e.querySelector('[id]').id})`) : `out of sight: ${e.id} ${r.top | 0}..${r.bottom | 0}`; });
      if (/^out|^several/.test(m)) assert.fail(`${name}, step ${n}: ${m}`);
      const waits = /Skip/.test(await text(p, '#guide-next')); if (!waits && (!m || m === '#scale')) { await press(p, '#guide-next'); await wait(100); continue; }
      assert.ok(m, `${name}, step ${n}: nothing is marked for "${t}"`);
      if (/^#go/.test(m) && /Save/.test(await text(p, m))) { if (/Save the print/.test(t)) { seen.file = await take(b, p, m); await wait(200); continue; } assert.fail(`${name}, step ${n}: save is marked for "${t}"`); }
      if (own[m]) await own[m](); else await press(p, m);
      await wait(200); if (/^#go/.test(m)) await p.waitForFunction(n => !new RegExp(`\\b${n} of`).test(document.querySelector('#guide').innerText), { timeout: 200e3 }, n); await idle(p);
    }
    assert.fail(`${name} comes to no end: ${await card(p)}`);
  };
  const T = {
    async guided(b, s) {   // each guided example: only what is marked is pressed, and it comes to its end; before and after, plate, settings and result are the same
      const p = await ready(b, s); assert.match(await text(p, '#over'), /New here\? Try an example/); await give(p, model('cube20.stl')); await press(p, '.card:has(#strength-light)'); await wait(100); await idle(p); await press(p, '.card:has(#quality-fast)'); await wait(100); await idle(p); await slice(p); await press(p, '#tab-prepare'); const side = async () => (await text(p, '#side')).replace(/\s+/g, ' '), was = await side(), before = await kept(p);
      for (const [id, steps, name] of [['first_print', 4, 'First print'], ['supports', 5, 'Supports'], ['strength', 5, 'Strong or fast']]) {
        await start(p, id); assert.match(await card(p), new RegExp(`^${name} \\| 1 of ${steps} \\|`)); assert.equal(await p.evaluate(() => document.body.dataset.tab), 'prepare'); assert.deepEqual((await parts(p)).map(t => t.replace(/ [\d.]+ ×.*/, '')), [name], 'on a plate of its own'); if (id === 'first_print') await p.screenshot({ path: `${o.shots}/guide.png` });
        const seen = await through(b, p, id); console.log(`  ${name}: ${seen.length} steps`); assert.equal(seen.length, steps); assert.match(await card(p), /Done \| That was it/); await p.screenshot({ path: `${o.shots}/guide-${id}.png` }); assert.equal(await p.$('.marked'), null);
        if (id === 'first_print') { assert.equal(path.basename(seen.file), 'First print.gcode.3mf', 'named after what is on this plate'); assert.match(unzip(seen.file, 'Metadata/plate_2.gcode'), /^; total layer number: \d+$/m); } if (id === 'supports') assert.ok(await p.$eval('#side', e => /Supports/.test(e.innerText)));
        await press(p, '#guide-leave'); await wait(200); await idle(p); assert.equal(await card(p), ''); assert.equal(await side(), was, 'as it was'); assert.equal(await p.$('#plate'), null, 'one plate again'); const now = await kept(p); assert.deepEqual({ ...now, learned: [], invited: false }, { ...before, learned: [], invited: false }); assert.ok(now.learned.includes(id)); assert.equal(await p.evaluate(() => localStorage['oneslicer-web.guide']), undefined);
      }
      await press(p, '#go'); await wait(300); await idle(p); await models(p); assert.match(await text(p, '#fold-guides'), /3 done/); await p.goto(s.url); await has(p, '#printer'); await idle(p); assert.equal(await p.$('#invite'), null, 'the line is gone for good'); await models(p); assert.equal(await p.$('#guides'), null, 'folded again'); assert.match(await text(p, '#fold-guides'), /3 done/); return p;
    },
    async guidedmore(b, s) {   // the same in Intermediate and Pro, where the controls lie in groups and on pages
      const p = await ready(b, s); for (const m of ['middle', 'pro']) {
        await mode(p, m); const four = async () => { if (m === 'middle') { if (!await p.$('input#now-wall_loops')) await press(p, '#open-wall_loops'); await has(p, 'input#now-wall_loops'); await p.$eval('#now-wall_loops', e => { e.focus(); e.select(); }); await p.keyboard.type('4'); await p.keyboard.press('Enter'); } else { await p.$eval('.marked input:not([type=checkbox])', e => { e.focus(); e.select(); }); await p.keyboard.type('4'); await p.keyboard.press('Enter'); } };
        const tick = () => p.$eval('.marked input[type=checkbox]', e => e.click()), rows = { '#set-enable_support': tick, '#set-wall_loops': four }, own = new Proxy(rows, { get: (t, k) => t[k] ?? (/^#raw-print-/.test(String(k)) ? async () => { if (await p.$('.marked input[type=checkbox]')) await tick(); else await four(); } : undefined) });
        for (const [id, steps] of [['supports', 5], ['strength', 5]]) { await start(p, id); const seen = await through(b, p, `${id} in ${m}`, own); assert.equal(seen.length, steps, seen.join('\n')); await p.screenshot({ path: `${o.shots}/guide-${m}.png` }); await press(p, '#guide-leave'); await wait(200); await idle(p); assert.equal((await kept(p)).changed.print, undefined, `${id} in ${m}: settings are back`); assert.deepEqual(await p.evaluate(() => document.querySelector('#drop') !== null), true, 'the plate is empty again'); }
      }
      return p;
    },
    async leaves(b, s) {   // left in the middle: put back, kept, gone on with; what the person added stays; closed with the page
      const p = await ready(b, s), print = async () => (await kept(p)).changed.print ?? {}; await press(p, '.switch:has(#supports)'); await wait(100); await idle(p); await start(p, 'supports'); assert.equal(await p.$eval('#supports', e => e.checked), false, 'the example starts without them'); await press(p, '#guide-close'); assert.match(await card(p), /Leave this example\?/); assert.equal(await p.$('.marked'), null); await press(p, '#guide-stay'); assert.equal(await at(p), 1); await press(p, '#guide-next'); assert.equal(await at(p), 2); await press(p, '#guide-back'); assert.equal(await at(p), 1); assert.ok(await p.$eval('#guide-back', e => e.disabled));
      // what the person put beside it stays, with its plate
      await give(p, model('cube20.stl')); assert.equal((await parts(p)).length, 2); await press(p, '#guide-close'); await press(p, '#guide-leave'); await wait(200); await idle(p); assert.deepEqual(await parts(p), ['cube20 20 × 20 × 20 mm']); assert.ok(await p.$eval('#supports', e => e.checked)); assert.equal((await print()).enable_support, '1');
      // the part is kept: so are its settings, and nothing comes back at the next visit
      await start(p, 'supports'); assert.equal(await p.$eval('#plate', e => e.options.length), 2); await press(p, '#guide-close'); await press(p, '#guide-keep'); await wait(100); await idle(p); assert.equal(await card(p), ''); assert.deepEqual((await parts(p)).map(t => t.split(' ')[0]), ['Supports']); assert.equal(await p.$eval('#supports', e => e.checked), false); await press(p, '.switch:has(#supports)'); await wait(100); await idle(p);
      // another one begins while one runs: the first gives back what it changed
      await start(p, 'supports'); await start(p, 'first_print'); assert.match(await card(p), /^First print/); assert.ok(await p.$eval('#supports', e => e.checked)); assert.equal(await p.$eval('#plate', e => e.options.length), 3);
      // the page is closed in the middle of one
      await start(p, 'supports'); assert.equal(await p.$eval('#supports', e => e.checked), false); await p.goto(s.url); await has(p, '#printer'); await idle(p); assert.equal(await card(p), ''); assert.ok(await p.$eval('#supports', e => e.checked), 'the settings are as they were before the example'); assert.equal(await p.evaluate(() => localStorage['oneslicer-web.guide']), undefined);
      // the engine dies in the middle of one
      await start(p, 'supports'); for (const w of p.workers()) if (/\/worker\.js/.test(w.url())) await w.evaluate(() => { postMessage({ event: 'died', data: 'RuntimeError: unreachable' }); }); await wait(300); await has(p, '#printer', 30e3); await idle(p); assert.equal(await card(p), ''); assert.ok(await p.$eval('#supports', e => e.checked));
      // only the part, without the guide
      await models(p); if (!await p.$('#guides')) await press(p, '#fold-guides'); await press(p, '#plain-strength'); await wait(200); await idle(p); assert.equal(await card(p), ''); assert.deepEqual((await parts(p)).map(t => t.replace(/ [\d.]+ ×.*/, '')), ['Strong or fast']); assert.ok(await p.$eval('#supports', e => e.checked)); return p;
    },
    async invited(b, s) {   // the line under the empty plate: leads there, or goes for good; without a printer an example says what is missing
      const p = await open(b, s.url); await has(p, 'dialog[open] #query'); await p.keyboard.press('Escape'); await wait(200); assert.equal(await p.$('#invite'), null); await models(p); assert.equal(await p.$('#guides'), null); await press(p, '#fold-guides'); await press(p, '#learn-supports'); await wait(200); assert.match(await notes(p), /Choose your printer first/); await press(p, '#tab-prepare'); await press(p, '#choose'); await printer(p, 'a1', 'Bambu Lab A1');
      await press(p, '#invite'); await has(p, '#guides'); assert.equal(await p.$eval('#models', e => e.scrollTop), 0); await press(p, '#tab-prepare'); await press(p, '#invite-no'); await wait(100); assert.equal(await p.$('#invite'), null); await p.goto(s.url); await has(p, '#printer'); await idle(p); assert.equal(await p.$('#invite'), null); return p;
    },
    async narrow(b, s) {   // the card in every size: nothing is cut off, it covers nothing, and what is marked is in sight
      const p = await ready(b, s); for (const [w, h] of [[1366, 768], [1024, 600], [820, 1180], [760, 500], [812, 375], [640, 360], [390, 844], [360, 640], [320, 568]]) {
        await p.setViewport({ width: w, height: h }); await wait(250); await models(p); if (!await p.$('#guides')) await press(p, '#fold-guides'); const wide = () => p.evaluate(() => { const out = [], m = document.querySelector('#models'); if (m.scrollWidth > m.clientWidth) out.push(`page ${m.scrollWidth} in ${m.clientWidth}`); for (const e of document.querySelectorAll('#guide button, #guides button, #objects button, .fold, #guide p, #guide h2')) { const r = e.getBoundingClientRect(); if (!r.width || e.closest('.chips')) continue; if (r.left < -1 || r.right > innerWidth + 1) out.push(`${e.id || e.innerText} ${r.left | 0}..${r.right | 0}`); if (e.scrollWidth > e.clientWidth + 1) out.push(`${e.id || e.innerText} cut`); if (e.tagName === 'BUTTON' && r.height < 38) out.push(`${e.id} low ${r.height}`); } return out; });
        assert.deepEqual(await wide(), [], `${w} x ${h}, the list`); await start(p, 'strength'); for (const step of [1, 2, 3, 'leave', 'end']) { if (step === 'leave') await press(p, '#guide-close'); if (step === 'end') { await press(p, '#guide-stay'); while (await at(p)) { await press(p, '#guide-next'); await wait(60); } } await wait(120);
          const bad = await wide(); bad.push(...await p.evaluate(() => { const g = document.querySelector('#guide').getBoundingClientRect(), out = []; if (g.bottom > innerHeight + 1) out.push('below the window'); if (g.height > innerHeight * .42) out.push(`too high: ${g.height}`); for (const q of ['#stage', '#side', '#head', '#foot']) { const r = document.querySelector(q).getBoundingClientRect(); if (r.height && r.bottom > g.top + 1 && r.top < g.bottom - 1) out.push(`over ${q}`); } if (document.querySelector('#stage').getBoundingClientRect().height < 110) out.push('no room for the plate'); return out; })); assert.deepEqual(bad, [], `${w} x ${h}, step ${step}`); if (step === 3) { await p.screenshot({ path: `${o.shots}/guide-${w}.png` }); } if (typeof step === 'number') { await press(p, '#guide-next'); await wait(60); } }
        await press(p, '#guide-leave'); await wait(150); await idle(p); }
      return p;
    },
    async shelf(b, s) {   // the useful objects: fetched only when they are looked at; found by word and group; onto the plate or ready to print, with settings of their own
      const p = await ready(b, s), asked = q => s.asked.filter(u => q.test(u)), look = async t => { await p.$eval('#shelf-search', e => { e.focus(); e.select(); }); await p.keyboard.type(t); await wait(80); }; await models(p); if (!await p.$('#fold-objects')) { console.log('  this page has no objects'); return p; }
      assert.equal(await p.$('#objects'), null); assert.deepEqual(asked(/\/objects\//), [], 'nothing is fetched before it is opened'); await press(p, '#fold-objects'); await has(p, '#shelf-search'); const n = Number((await text(p, '#fold-objects')).match(/\d+/)[0]), all = () => p.$$eval('#shelf-hits li b', l => l.map(e => e.innerText)); assert.equal((await all()).length, n); console.log(`  ${n} objects`); await wait(400); assert.equal(asked(/index\.json$/).length, 1); assert.deepEqual(asked(/model\.(stl|3mf)$/), [], 'no model before it is wanted'); assert.ok(asked(/picture\.png$/).length > 0);
      for (const c of await p.$$eval('.chip[id^=shelf-]', l => l.map(e => [e.id, Number(e.querySelector('b').innerText)]))) { await press(p, `#${c[0]}`); await wait(60); assert.equal((await all()).length, c[1], c[0]); assert.equal(await p.evaluate(() => document.activeElement.id), c[0]); } await press(p, '#shelf-all'); await p.screenshot({ path: `${o.shots}/shelf.png` });
      await press(p, '#shelf-search'); await p.keyboard.type('zzqx'); await wait(60); assert.match(await text(p, '#shelf-hits'), /Nothing like that here/); await look('headphones'); assert.deepEqual(await all(), ['Wall hook'], 'by another word for it'); assert.equal(await p.$eval('#shelf-search', e => e.value), 'headphones'); const size = (await text(p, '#shelf-hits')).match(/[\d.]+ × [\d.]+ × [\d.]+ mm/)[0];
      // ready to print: what this object needs is set for it alone, the settings of the person stay
      await press(p, '#get-print-wall_hook'); await has(p, '#quick-save', 120e3); await idle(p); const g = gcodeOf(await take(b, p, '#quick-save')); assert.equal(conf(g, 'wall_loops'), '2'); assert.equal((await kept(p)).changed.print, undefined); await press(p, '#tab-prepare'); assert.deepEqual(await parts(p), [`Wall hook ${size}`], 'as large as the shelf said'); await mode(p, 'middle'); await press(p, 'label:has(#kind-parts)'); await press(p, '#own-set-0--1'); await wait(150); await idle(p); await press(p, '#group-walls'); assert.equal(await value(p, 'wall_loops'), '4'); await press(p, '#own-back'); await press(p, 'label:has(#kind-all)'); await press(p, '#group-walls'); assert.equal(await value(p, 'wall_loops'), '2'); await mode(p, 'easy');
      // onto the plate, beside what is there
      await models(p); await look('washer'); await press(p, '#get-plate-washer'); await wait(200); await idle(p); assert.equal(await p.evaluate(() => document.body.dataset.tab), 'prepare'); assert.deepEqual((await parts(p)).map(t => t.replace(/ [\d.]+ ×.*/, '')), ['Wall hook', 'Washer']); await models(p); assert.match(await text(p, '.recent'), /Washer\.stl\s*Useful objects/);
      // without a network: what was there once is there again, the rest says what is missing
      await p.goto(s.url); await has(p, '#printer'); await idle(p); await models(p); assert.equal(await p.$('#objects'), null, 'folded at the next visit'); await p.waitForFunction(() => navigator.serviceWorker.controller); s.down = true; await press(p, '#fold-objects'); await has(p, '#shelf-search'); await look('headphones'); await press(p, '#get-plate-wall_hook'); await wait(200); await idle(p); assert.equal((await parts(p)).length, 1); await models(p); await look('coaster'); await press(p, '#get-plate-coaster'); await wait(300); await idle(p); assert.match(await notes(p), /could not be fetched. Is there a network/); s.down = false; return p;
    },
    async everything(b, s) {   // each object of the shelf gets ready to print on an A1 with the usual settings; what is said about it is read here
      const p = await ready(b, s); await models(p); if (!await p.$('#fold-objects')) return p; await press(p, '#fold-objects'); await has(p, '#shelf-search'); const ids = await p.$$eval('[id^=get-print-]', l => l.map(e => e.id.slice(10))), bad = [], t0 = Date.now();
      for (const id of ids) { await models(p); if (!await p.$('#objects')) await press(p, '#fold-objects'); const t1 = Date.now(); await press(p, `#get-print-${id}`); await p.waitForFunction(() => document.querySelector('#quick-save, dialog[open] #quick-plate'), { timeout: 300e3, polling: 100 }); await idle(p); const t = (await text(p, '#dialog')).replace(/\s*\n+\s*/g, ' | '), says = await p.$$eval('.say b', l => l.map(e => e.innerText).join('; ')); console.log(`  ${id}: ${t.match(/(?:[\d]+ [hd] )?\d+ min \| [\d.]+ g/)?.[0] ?? 'not ready'}${says && `. ${says}`} (${((Date.now() - t1) / 1000).toFixed(0)} s)`); if (!/Ready to print/.test(t) || await p.$('.say.bad')) bad.push(`${id}: ${t}`); await press(p, '#dialog-close'); await wait(120); await idle(p); await press(p, '#tab-prepare'); while (await p.$('[id^=part-del-]')) { await press(p, '[id^=part-del-]'); await wait(60); await idle(p); } }
      console.log(`  ${ids.length} objects in ${((Date.now() - t0) / 60e3).toFixed(1)} min`); assert.deepEqual(bad, []); return p;
    },
  };
  return T;
};
