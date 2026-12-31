// Takes the engine's own descriptions and values for the tests of ../pagekit. usage: node data.mjs --chrome PATH --page DIR --tmp DIR --layout settings_layout.json --out engine.json.gz
import { serve, browser, open, has, printer, o } from './drive.mjs';
import fs from 'node:fs';
import zlib from 'node:zlib';
const s = await serve(o.page), b = await browser(), p = (await b.pages())[0];
await p.evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); window.engineWorker = this; } }; });
await open(b, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'a1', 'Bambu Lab A1');
export const call = (p, cmd, args) => p.evaluate((cmd, args) => new Promise((ok, no) => {
  const w = window.engineWorker, id = 900000 + Math.floor(Math.random() * 1e6), h = e => { if (e.data.event !== 'result') return; const v = JSON.parse(e.data.data); if (v.id !== id) return; w.removeEventListener('message', h); v.error ? no(new Error(v.error)) : ok(v.ok); };
  w.addEventListener('message', h); w.postMessage({ type: 'call', id, cmd, args });
}), cmd, args);
// the version of the page that was asked, so that nobody takes old answers for new ones (the wiki looks at it)
const d = { version: await p.evaluate(() => document.body.dataset.release), layout: JSON.parse(fs.readFileSync(o.layout)), schema: await call(p, 'config.schema', {}), lists: await call(p, 'layout.lists', {}), state: await call(p, 'presets.state', {}), prints: await call(p, 'presets.list', { type: 'print' }) };
for (const t of ['print', 'filament', 'printer']) d[t] = await call(p, 'config.get', { type: t });
fs.writeFileSync(o.out, zlib.gzipSync(JSON.stringify(d), { level: 9 })); console.log(`${o.out}: ${fs.statSync(o.out).size} bytes`);
await b.end(); s.stop();
