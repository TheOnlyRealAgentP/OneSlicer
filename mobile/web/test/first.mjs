import { serve, browser, open, has, idle, text, press, printer, give, saved, o } from './drive.mjs';
import fs from 'node:fs';
const s = await serve(o.page), b = await browser({ width: Number(o.w) || 1366, height: Number(o.h) || 768, touch: !!o.touch });
const p = (await b.pages())[0]; await p.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: o.dark ? 'dark' : 'light' }]); await open(b, s.url); const t0 = Date.now(), shot = n => p.screenshot({ path: `${o.shots}/${o.name ?? ''}${n}.png` });
try {
  await has(p, 'dialog[open] #query', 60e3); console.log('first start', Date.now() - t0, 'ms', 'isolated', await p.evaluate('crossOriginIsolated')); await shot('a-first');
  await printer(p, 'a1', 'Bambu Lab A1'); console.log('ready', Date.now() - t0); await new Promise(r => setTimeout(r, 1500)); await shot('b-empty');
  await give(p, `${o.models}/3DBenchy.stl`); await new Promise(r => setTimeout(r, 1500)); await shot('c-model');
  await press(p, o.touch ? '#go2' : '#go'); await new Promise(r => setTimeout(r, 1000)); await shot('d-slicing'); await idle(p); await new Promise(r => setTimeout(r, 2500)); await shot('e-preview');
  console.log((await text(p, '#side'))?.replace(/\n+/g, ' | ').slice(0, 300));
  await press(p, o.touch ? '#go2' : '#go'); const f = await saved(b); console.log(f, fs.statSync(f).size);
} catch (e) { console.log('ERROR', e.message); await shot('x-error').catch(() => {}); }
console.log(p.log.slice(-8).join('\n').slice(0, 1200)); await b.end(); s.stop();
