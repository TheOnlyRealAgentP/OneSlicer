// For tests that ask the engine beside the page. Long work of the engine, and "Cancel", is tested in large.mjs.
// The tests of a long piece of the engine's work: the page says what it is and how far, and "Cancel" ends it, also without threads. Run by page.mjs.
import { has, idle, press, give, o } from './drive.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// what the page does not press itself is sent to the engine as the page sends it
export const listen = p => p.evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); if (/worker\.js/.test(a[0])) window.engineWorker = this; } }; });
export const send = (p, m) => p.evaluate(m => new Promise((ok, no) => {
  const w = window.engineWorker, id = 900000 + Math.floor(Math.random() * 1e6), h = e => { const d = e.data, end = (f, x) => { w.removeEventListener('message', h); f(x); }; if (d.event === 'done' && d.id === id) return end(ok, d.data); if (d.event !== 'result') return; const v = JSON.parse(d.data); if (v.id === id) v.error ? end(no, new Error(v.error)) : end(ok, v.ok); };
  w.addEventListener('message', h); w.postMessage({ ...m, id });
}), m);
export const call = (p, cmd, args = {}) => send(p, { type: 'call', cmd, args });

// where every thread of the engine stands (names need a link with --profiling-funcs), and what the page shows
export async function stacks(p) {
  console.log('  page: ' + await Promise.race([wait(3000).then(() => 'does not answer'), p.evaluate(() => JSON.stringify([{ ...document.body.dataset }, document.querySelector('#go')?.innerText, document.querySelector('dialog').innerText, document.querySelector('.busy')?.innerText, document.querySelector('.notes')?.innerText]))]).catch(e => e.message));
  for (const w of p?.workers() ?? []) await Promise.race([wait(3000), (async () => {
    const c = w.client, hit = new Promise(r => c.once('Debugger.paused', r)); await c.send('Debugger.enable'); await c.send('Debugger.pause'); const f = (await hit).callFrames.map(x => x.functionName).slice(0, 40);
    if (f.length > 3) console.log(`  -- ${w.url().split('/').pop()}: ${f.join(' < ')}`); await c.send('Debugger.resume'); })().catch(e => console.log('  -- ' + e.message))]);
}
export default ({ ready }) => ({
  async cancel(b, s) {
    await listen((await b.pages())[0]); const p = await ready(b, s); await give(p, `${o.models}/3DBenchy.stl`);
    await send(p, { type: 'pack', name: 'textures' }); await call(p, 'selection.set', { items: [{ obj: 0, inst: -1, vol: -1 }] }); await call(p, 'gizmo.set', { name: 'Texture displacement' }); await call(p, 'texdisp.select_all', { paint: true });
    const facets = async () => (await call(p, 'project.state')).objects[0].facets ?? (await call(p, 'project.state')).objects[0].volumes?.[0].facets, before = await facets(); assert.ok(before > 1000, `${before} triangles`);
    for (const round of [1, 2]) {   // the second time shows that the first "Cancel" does not end what comes after it
      const done = call(p, 'texdisp.bake').then(() => Date.now()); await has(p, '#work-cancel'); assert.match(await p.$eval('#work', e => e.innerText), /^Baking texture displacement \d+ %\s*Cancel$/);
      if (round === 2) { await p.waitForFunction(() => parseInt(document.querySelector('#work .far')?.innerText) > 20, { timeout: 120e3 }); await wait(300); }
      await p.screenshot({ path: `${o.shots}/cancel${round}.png` }); const t = Date.now(); await press(p, '#work-cancel'); const took = await done - t; await wait(200); console.log(`  canceled after ${took} ms`);
      assert.ok(took < 3000 * Number(o.slow ?? 1), `canceled only after ${took} ms`);
      assert.equal(await p.$('#work'), null, 'nothing is worked on any more'); assert.equal(await facets(), before, 'the part is as it was');
    }
    await call(p, 'texdisp.bake'); assert.ok(await facets() > 2 * before, 'not canceled: the relief is there'); assert.equal(await p.$('#work'), null); return p;
  },
});
