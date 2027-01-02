// The tests of the preview on devices that are slow at drawing: a light picture while something moves, the full one when it rests. Run by page.mjs,
// whose browser draws with the processor, so it is slow by nature.
import { has, idle, press, give, o } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ ready, slice, model }) => {
  /// what the engine tells of the preview is noted, and the page can be watched
  const listen = p => p.evaluateOnNewDocument(() => { window.told = []; const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); if (!/worker\.js/.test(a[0])) return; window.engineWorker = this; this.addEventListener('message', e => { if (e.data.event === 'preview') window.told.push({ at: performance.now(), v: JSON.parse(e.data.data) }); }); } }; });
  const engine = p => p.workers().find(w => /\/worker\.js/.test(w.url()));
  /// draws once and says what kind of picture it was, with its points; `moved`: as if a finger had just turned it
  const draw = (p, moved) => engine(p).evaluate(moved => {
    const { engine: e, view: v } = self.inside(), g = e.GL.contexts[v.gl].GLctx, tell = m => { const t = e.stringToNewUTF8(JSON.stringify(m)); e._web_view_do(t); e._free(t); };
    e.GL.makeContextCurrent(v.gl); if (moved) tell({ do: 'orbit', x: 0, y: 0 }); const again = e._web_view_draw(), w = g.drawingBufferWidth, h = g.drawingBufferHeight, all = new Uint8Array(w * h * 4); g.readPixels(0, 0, w, h, g.RGBA, g.UNSIGNED_BYTE, all); v.due = true;
    // small: the average of each field of 8 x 8 points
    const small = []; for (let y = 0; y + 8 <= h; y += 8) for (let x = 0; x + 8 <= w; x += 8) for (let c = 0; c < 3; c++) { let n = 0; for (let k = 0; k < 64; k++) n += all[((y + (k >> 3)) * w + x + (k & 7)) * 4 + c]; small.push(Math.round(n / 64)); } return { again: !!again, small }; }, moved);
  const set = (p, m) => p.evaluate(m => window.engineWorker.postMessage({ type: 'view', what: { do: 'preview_set', set: m } }), m), pace = p => p.evaluate(() => window.told.at(-1)?.v.pace), rest = async p => { await wait(900); await idle(p); for (let n = 0; n < 600 && !await engine(p).evaluate(() => { const v = self.inside().view; return v.scale === v.still && !v.due; }); n++) await wait(100); /* all points again: two pictures are only compared when they have as many */ };
  const differs = (a, b) => { assert.equal(a.length, b.length, 'as many points'); let n = 0, most = 0; for (let i = 0; i < a.length; i++) { const d = Math.abs(a[i] - b[i]); if (d > 24) n++; most = Math.max(most, d); } return { share: n / a.length, most }; };
  const start = async (b, s, file, m = 'middle') => { await listen((await b.pages())[0]); const p = await ready(b, s); await give(p, model(file)); await mode(p, m); await slice(p); await rest(p); return p; };
  return {
    async lighter(b, s) {   // the light picture looks like the full one, whole and cut at a layer, and says that the full one is still to come
      const p = await start(b, s, 'testpart.stl');
      for (const [name, sets] of [['whole', {}], ['cut', { layer_range: [0, 70] }]]) {
        await set(p, { ...sets, light: 2 }); if (sets.layer_range) await p.waitForFunction(n => window.told.at(-1)?.v.layer_range[1] === n, { timeout: 90e3 }, sets.layer_range[1]); await rest(p); const full = await draw(p, true), kind = await pace(p); assert.equal(full.again, false); await set(p, { light: 1 }); await rest(p); const light = await draw(p, true), d = differs(full.small, light.small);
        console.log(`  ${name}: ${(d.share * 100).toFixed(2)} % of the picture differs, at most by ${d.most}; ${kind.lines} lines, ${(await pace(p)).corners} corners`); const slow = (await pace(p)).full_ms > 1000;   /* on a busy computer the full one takes the processor longer than anybody waits: then it does not follow */ assert.equal(light.again, !slow, 'the full one follows'); assert.ok(d.share < 0.015, `${name}: ${d.share}`); await p.screenshot({ path: `${o.shots}/lighter-${name}.png` });
        if (slow) { console.log('  the full one takes too long here'); continue; } await wait(200); const still = await draw(p, false); assert.equal(still.again, false); assert.ok(differs(full.small, still.small).share < 0.001, 'at rest it is the full one again');
      }
      // never: also while it moves the full one; the choice is remembered
      await press(p, '#lighter'); await p.select('#lighter', '2'); await rest(p); assert.equal((await draw(p, true)).again, false); await p.reload({ waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await give(p, model('cube20.stl')); await slice(p); assert.equal(await p.$eval('#lighter', e => e.value), '2'); return p;
    },
    async slider(b, s) {   // a slider is pulled quickly: the number follows at once, the engine tells the rest a few times a second, and the last step counts
      const p = await start(b, s, 'cube20.stl'), r = await p.$eval('#layer', e => { const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y, r.height]; }), max = Number(await p.$eval('#layer', e => e.max)); await p.evaluate(() => { window.told.length = 0; });
      await p.mouse.move(r[0], r[1] + 8); await p.mouse.down(); const t = Date.now(); for (let i = 0; i <= 60; i++) { await p.mouse.move(r[0], r[1] + 8 + (r[2] - 16) * .7 * i / 60); if (i === 30) { const [n, v] = await p.evaluate(() => [document.querySelector('#layer-text').innerText, Number(document.querySelector('#layer').value)]); assert.match(n, new RegExp(`^${v + 1} of `), 'the number is where the hand is'); } }
      const sec = (Date.now() - t) / 1000; await p.mouse.up(); await rest(p); const told = await p.evaluate(() => window.told.map(x => x.v.layer_range[1])), at = Number(await p.$eval('#layer', e => e.value)); console.log(`  told ${told.length} times in ${sec.toFixed(1)} s and after it`); assert.ok(told.length <= sec * 10 + 5, `${told.length}`); assert.equal(told.at(-1), at); assert.ok(at < max * .5); return p;
    },
  };
};
