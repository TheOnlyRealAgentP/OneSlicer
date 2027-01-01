// For tests that ask the engine beside the page. Long work of the engine, and "Cancel", is tested in large.mjs.
/// what the page does not press itself is sent to the engine as the page sends it
export const listen = p => p.evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); if (/worker\.js/.test(a[0])) window.engineWorker = this; } }; });
export const send = (p, m) => p.evaluate(m => new Promise((ok, no) => {
  const w = window.engineWorker, id = 900000 + Math.floor(Math.random() * 1e6), h = e => { const d = e.data, end = (f, x) => { w.removeEventListener('message', h); f(x); }; if (d.event === 'done' && d.id === id) return end(ok, d.data); if (d.event !== 'result') return; const v = JSON.parse(d.data); if (v.id === id) v.error ? end(no, new Error(v.error)) : end(ok, v.ok); };
  w.addEventListener('message', h); w.postMessage({ ...m, id });
}), m);
export const call = (p, cmd, args = {}) => send(p, { type: 'call', cmd, args });

const wait = ms => new Promise(r => setTimeout(r, ms));
// where every thread of the engine stands (names need a link with --profiling-funcs), and what the page shows
export async function stacks(p) {
  console.log('  page: ' + await Promise.race([wait(3000).then(() => 'does not answer'), p.evaluate(() => JSON.stringify([{ ...document.body.dataset }, document.querySelector('#go')?.innerText, document.querySelector('dialog').innerText, document.querySelector('.busy')?.innerText, document.querySelector('.notes')?.innerText]))]).catch(e => e.message));
  for (const w of p?.workers() ?? []) await Promise.race([wait(3000), (async () => {
    const c = w.client, hit = new Promise(r => c.once('Debugger.paused', r)); await c.send('Debugger.enable'); await c.send('Debugger.pause'); const f = (await hit).callFrames.map(x => x.functionName).slice(0, 40);
    if (f.length > 3) console.log(`  -- ${w.url().split('/').pop()}: ${f.join(' < ')}`); await c.send('Debugger.resume'); })().catch(e => console.log('  -- ' + e.message))]);
}
