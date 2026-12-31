// For tests that ask the engine beside the page. Long work of the engine, and "Cancel", is tested in large.mjs.
/// what the page does not press itself is sent to the engine as the page sends it
export const listen = p => p.evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); if (/worker\.js/.test(a[0])) window.engineWorker = this; } }; });
export const send = (p, m) => p.evaluate(m => new Promise((ok, no) => {
  const w = window.engineWorker, id = 900000 + Math.floor(Math.random() * 1e6), h = e => { const d = e.data, end = (f, x) => { w.removeEventListener('message', h); f(x); }; if (d.event === 'done' && d.id === id) return end(ok, d.data); if (d.event !== 'result') return; const v = JSON.parse(d.data); if (v.id === id) v.error ? end(no, new Error(v.error)) : end(ok, v.ok); };
  w.addEventListener('message', h); w.postMessage({ ...m, id });
}), m);
export const call = (p, cmd, args = {}) => send(p, { type: 'call', cmd, args });
