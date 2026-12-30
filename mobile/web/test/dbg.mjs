import { serve, browser, open, has, idle, text, press, printer, give, o } from './drive.mjs';
import path from 'node:path'; const m = n => path.join(path.resolve(o.models), n);
const s = await serve(o.page), b = await browser({ width: 1366, height: 768 }), wait = ms => new Promise(r => setTimeout(r, ms)); const p = await open(b, s.url); if (o.dark) await p.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'dark' }]);
const shot = async n => { await wait(700); await p.screenshot({ path: `${o.shots}/t-${n}.png` }); };
try {
await has(p, 'dialog[open] #query'); await printer(p, 'a1', 'Bambu Lab A1'); await press(p, '.modes label:nth-child(2)'); await idle(p); await give(p, m('3DBenchy.stl'), m('cube20.stl')); await shot('bar');
for (const [id, n] of [['move', 'move'], ['rotate', 'rotate'], ['scale', 'scale'], ['lay', 'face'], ['cut', 'cut'], ['mirror', 'mirror'], ['support', 'support']]) { await press(p, `#tool-${id}`); await idle(p); await shot(n); console.log(n, (await text(p, '#tool'))?.replace(/\n+/g, ' | ').slice(0, 200)); }
await press(p, '#tool-done'); await idle(p); await press(p, 'label:has(#kind-parts)'); await shot('parts'); await press(p, '#own-set-0--1'); await idle(p); await shot('own'); await press(p, '#own-back');
await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview', { timeout: 100e3 }); await idle(p); await wait(800); await shot('preview'); await p.select('#view-type', '3'); await wait(800); await shot('speed'); console.log(await text(p, '#side'));
} catch (e) { console.log(e.message); await shot('fail'); }
console.log(await text(p, '.notes'), p.log.filter(l => /panic|error/i.test(l)).slice(0, 4)); await b.end(); s.stop();
