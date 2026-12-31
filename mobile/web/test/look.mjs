// Pictures of the page in its modes and sizes, to look at. usage: node look.mjs --chrome PATH --page DIR --models DIR --tmp DIR --shots DIR [--sizes 1366x768,390x844]
import { serve, browser, open, has, idle, press, printer, give, o } from './drive.mjs';
import path from 'node:path';
const s = await serve(o.page), wait = ms => new Promise(r => setTimeout(r, ms));
for (const size of (o.sizes ?? '1366x768').split(',')) {
  const [width, height] = size.split('x').map(Number), b = await browser({ width, height, touch: width < 700 });
  try {
    const p = await open(b, s.url); if (o.dark) await p.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'dark' }]); await has(p, 'dialog[open] #query'); await printer(p, 'a1', 'Bambu Lab A1'); await give(p, path.join(path.resolve(o.models), '3DBenchy.stl')); await wait(1500);
    const shot = async n => { await wait(500); await p.screenshot({ path: `${o.shots}/${size}-${n}.png` }); };
    await shot('easy');
    await press(p, '.modes label:nth-child(2)'); await idle(p); await shot('middle');
    await press(p, '#group-infill'); await press(p, '#open-sparse_infill_density'); await shot('middle-open');
    await p.evaluate(() => { const e = document.querySelector('#drag-sparse_infill_density'); e.value = 40; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }); await wait(100); await idle(p); await shot('middle-changed');
    await press(p, '#open-sparse_infill_pattern'); await shot('middle-choice');
    await press(p, '.modes label:nth-child(3)'); await idle(p); await shot('pro');
    await press(p, '#page-strength'); await idle(p); await shot('pro-page'); await press(p, 'label:has(#kind-filament)'); await idle(p); await shot('pro-material');
    await p.type('#search', 'ironing'); await wait(200); await shot('pro-search');
    await press(p, 'label:has(#kind-parts)'); await shot('parts'); await press(p, '#tool-scale'); await idle(p); await shot('size'); await press(p, '#tool-done'); await idle(p);
    await press(p, width < 760 ? '#go2' : '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview', { timeout: 100e3 }); await idle(p); await wait(700); await shot('preview'); await p.select('#view-type', '3'); await wait(600); await shot('speed'); await press(p, width < 760 ? '#foot-prepare' : '#tab-prepare');
    await press(p, '.modes label:nth-child(1)'); await idle(p); await p.evaluate(() => { document.querySelector('#side').scrollTop = 9999; }); await shot('easy-custom');
    console.log(size, p.log.filter(l => /error|panic/i.test(l)).slice(0, 5));
  } finally { await b.end(); }
}
s.stop();
