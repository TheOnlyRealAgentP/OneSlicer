// The tests of "What it costs". Run by page.mjs. What is worked out is tested in lookkit/src/cost.rs; here it is used: the numbers of a real
// plate, prices typed in, kept, wrong ones, other countries, small screens, nothing sent.
import { browser, open, has, idle, text, press, printer, give, saved, o, soon } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const wait = ms => new Promise(r => setTimeout(r, ms));

export default ({ slice, ready, model, take }) => {
  const box = async p => { await press(p, '#cost'); await has(p, 'dialog[open] .cost'); };
  const it = (p, id) => text(p, `li:has(> #cost-i-${id})`);
  const opened = async (p, id) => { if (await p.$eval(`#cost-i-${id}`, e => e.getAttribute('aria-expanded')) !== 'true') { await press(p, `#cost-i-${id}`); await p.waitForFunction(i => document.querySelector(`#cost-i-${i}`)?.getAttribute('aria-expanded') === 'true', {}, id); } };
  const type = async (p, id, t) => { const q = `[id="cost-${id}"]`; await has(p, q); await p.$eval(q, e => { e.scrollIntoView({ block: 'center' }); e.focus(); e.select(); }); await p.keyboard.press('Backspace'); if (t) await p.keyboard.type(t); await p.keyboard.press('Enter'); await wait(120); };
  const total = p => text(p, '.cost .big');
  // nothing sticks out of the box, and what is pressed is large enough
  const fits = async p => assert.deepEqual(await p.evaluate(() => {
    const d = document.querySelector('.cost'), r = d.getBoundingClientRect(), bad = [];
    if (d.scrollWidth > d.clientWidth + 1) bad.push(`wider than its box: ${d.scrollWidth} in ${d.clientWidth}`);
    for (const e of d.querySelectorAll('button, input, select, b, small, strong, p, td')) { const x = e.getBoundingClientRect(); if (x.width && (x.left < r.left - 1 || x.right > r.right + 1)) bad.push(`${e.tagName} ${e.id} ${e.innerText?.slice(0, 30)}`); }
    for (const e of d.querySelectorAll('button, select')) { const x = e.getBoundingClientRect(); if (x.height < 40 || x.width < 40) bad.push(`small: ${e.id}`); }
    return bad;
  }), []);
  const PAID = 'kind:Generic|PLA:price';
  return {
    async cost(b, s) {   // a real plate: the total, what it is made of, a price typed in, the rest behind "More"
      const at = await browser({ language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('3DBenchy.stl')); await slice(p);
        const g = Number((await text(p, '#side')).match(/([\d.]+) g/)[1]); assert.match(await text(p, '#cost'), /^Cost\s*\$0\.\d\d$/); const asked = s.asked.length;
        await box(p); await fits(p); assert.match(await text(p, '.cost .about'), new RegExp(`^Plate 1, Creality K1C, \\d+ min, ${g} g$`)); await p.screenshot({ path: `${o.shots}/cost.png` });
        const before = await total(p); assert.match(await it(p, 'filament-0'), /at \$20\.00 for 1 kg\s*typical price/); assert.match(await it(p, 'power'), /kWh at \d+ watts for \d+ min, \$0\.18 per kWh\s*estimate/); assert.equal(await p.$('#cost-i-wear'), null, 'Easy shows what everybody has');
        // the button leads into the field; one price for all of the brand and material
        await press(p, '#cost-paid-filament-0'); await wait(150); await soon(async () => assert.match(await p.evaluate('document.activeElement.id'), /^cost-kind:.*:price$/)); const id = (await p.evaluate('document.activeElement.id')).slice(5);
        await type(p, id, '40'); assert.match(await it(p, 'filament-0'), /from a spool of 1 kg for \$40\.00/); assert.equal(await p.$('#cost-paid-filament-0'), null); assert.notEqual(await total(p), before); assert.ok(await p.$eval('#cost-all', e => e.checked));
        await type(p, id.replace('price', 'grams'), '500'); assert.match(await it(p, 'filament-0'), /from a spool of 500 g for \$40\.00/); const f = Number((await p.$eval('#cost-i-filament-0 strong', e => e.innerText)).slice(1)); assert.ok(Math.abs(f - g * 0.08) < 0.011, `${f} is not ${g} g at 0.08`);
        // what is no number stays in the field, with a reason; the old one counts on
        const now = await total(p); await opened(p, 'power'); await type(p, 'kwh', 'a lot'); assert.match(await text(p, '#cost-wrong'), /That is not a number/); assert.equal(await p.$eval('#cost-kwh', e => e.value), 'a lot'); assert.equal(await total(p), now);
        await type(p, 'kwh', '0.5'); assert.equal(await p.$('#cost-wrong'), null); assert.match(await it(p, 'power'), /\$0\.50 per kWh/);
        await press(p, '#cost-more'); await opened(p, 'wear'); await fits(p); await type(p, 'machine:Creality_K1C:price', '450'); await type(p, 'machine:Creality_K1C:hours', '4,500'); assert.match(await it(p, 'wear'), /\$0\.10 an hour/);
        await opened(p, 'time'); await type(p, 'minutes', '6'); await type(p, 'hour', '20'); assert.match(await it(p, 'time'), /\$2\.00/); await opened(p, 'failed'); await type(p, 'failed', '10'); await type(p, 'profit', '50'); await p.screenshot({ path: `${o.shots}/cost-all.png` });
        // the total is the sum of what is shown, to the cent
        const sum = await p.$$eval('.it strong', l => l.map(e => e.innerText).filter(t => t.startsWith('$')).reduce((n, t) => n + Math.round(Number(t.slice(1)) * 100), 0)); assert.equal(Math.round(Number((await total(p)).slice(1)) * 100), sum); assert.match(await text(p, '.sell'), /\$\d+\.\d\d/);
        // as a table and as text
        for (const f of fs.readdirSync(at.down)) fs.rmSync(`${at.down}/${f}`); await press(p, '#cost-csv'); const csv = fs.readFileSync(await saved(at), 'utf8'); assert.match(csv, /^\ufeffItem,USD,How,Where the numbers are from\r\n/); assert.match(csv, new RegExp(`\r\nTotal,${(await total(p)).slice(1)},`));
        await press(p, '#cost-text'); await wait(200); await soon(async () => assert.match(await text(p, '#cost-text'), /Copied/));
        const end = await total(p); await press(p, '#dialog-close'); await wait(150); await soon(async () => assert.equal(await text(p, '#cost b'), end)); assert.equal(s.asked.length, asked, 'nothing was fetched or sent');
        // another visit: the prices are there; a change makes the numbers old, and that is said
        await press(p, '#tab-prepare'); await press(p, '.card:has(#quality-fine)'); await idle(p); await press(p, '#tab-preview'); await box(p); assert.match(await text(p, '.cost .say'), /older numbers/); await press(p, '#cost-slice'); await wait(300); await p.waitForFunction(() => !document.querySelector('.main.stop') && document.querySelector('#cost'), { timeout: 300e3 }); await idle(p);
        await p.reload({ waitUntil: 'load' }); await idle(p); await give(p, model('cube20.stl')); await slice(p); await box(p); assert.match(await it(p, 'filament-0'), /from a spool of 500 g for \$40\.00/); assert.match(await it(p, 'wear'), /\$0\.10 an hour/); assert.deepEqual(p.log.filter(l => /page error/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async costwaste(b, s) {   // supports and color changes that take much: said with grams and money, and where to change it
      const p = await ready(b, s); await give(p, model('tee.stl')); await press(p, '.switch'); await idle(p); await slice(p); await box(p); await fits(p); assert.match(await text(p, '.say.warn'), /Supports take \d+ % of the filament, [\d.]+ g or £\d\.\d\d/); await opened(p, 'filament-0'); assert.match(await text(p, '.in table'), /Model\s+[\d.]+ g\s+£.*\s+Supports\s+[\d.]+ g\s+£/s);
      await press(p, '#cost-supports'); await wait(200); await soon(async () => assert.equal(await p.evaluate('document.body.dataset.tab'), 'prepare')); assert.ok(await p.$('#supports')); assert.equal(await p.$('dialog[open]'), null); await press(p, '#part-del-0'); await idle(p);
      await give(p, model('cube_a.stl'), model('cube_b.stl')); await press(p, '#slot-add'); await idle(p); await p.$eval('#color-1', e => { e.value = '#101010'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p); await p.select('#part-slot-1', '2'); await idle(p); await slice(p); await box(p); await fits(p);
      assert.match(await text(p, '.cost .items'), /\(1\)[^]*\(2\)/); assert.match(await text(p, '.cost .sum'), /Color changes take \d+ % of the filament/); await opened(p, 'filament-1'); assert.match(await text(p, '.in table'), /Purge/); assert.match(await text(p, '.cost .rest'), /Each part[^]*only about right/); await p.screenshot({ path: `${o.shots}/cost-waste.png` });
      // one price for the brand and material; and one for this filament alone, whatever color it has
      await type(p, await p.$eval('.in input', e => e.id.slice(5)), '30'); assert.match(await it(p, 'filament-0'), /for £30\.00/); await press(p, 'label:has(#cost-all)'); await wait(150); await type(p, await p.$eval('.in input', e => e.id.slice(5)), '10'); assert.match(await it(p, 'filament-0'), /for £10\.00/); assert.match(await it(p, 'filament-1'), /for £10\.00/);
      // to the choice between Clean and Thrifty; what is purged costs, so the total follows it
      const total = async () => Number((await text(p, '.cost .big')).match(/[\d.]+/)[0]), less = await total(); await press(p, '#cost-colors'); await has(p, 'dialog[open] .purging'); await idle(p); assert.equal(await p.$eval('#purging-thrifty', e => e.getAttribute('aria-pressed')), 'true'); await press(p, '#purging-clean'); await wait(150); await idle(p); await p.keyboard.press('Escape'); await wait(150); await slice(p); await box(p); assert.ok(await total() > less * 1.2, `${less}, clean ${await total()}`); await p.keyboard.press('Escape'); await wait(150);
      // a printer with a nozzle for each color purges nothing: there the tower is what can be changed
      await press(p, '#tab-prepare'); await printer(p, 'xl 5', 'Prusa XL 5T'); await idle(p); await slice(p); await box(p); if (await p.$('#cost-colors')) { await press(p, '#cost-colors'); await wait(300); await soon(async () => assert.equal(await p.evaluate('document.body.dataset.tab'), 'prepare')); assert.equal(await p.evaluate('document.body.dataset.mode'), 'middle'); assert.equal(await p.$eval('#group-special', e => e.getAttribute('aria-pressed')), 'true'); } else console.log('  no word about the tower on the XL'); return p;
    },
    async blockedcost(b, s) {   // the page without threads, in a browser that lets nothing be kept: the same sums, and a price counts until the page is closed
      const p = await ready(b, s); assert.equal(await p.evaluate('crossOriginIsolated'), false); await give(p, model('testpart.stl')); await slice(p); const g = Number((await text(p, '#side')).match(/([\d.]+) g/)[1]), n = t => Number(t.match(/£([\d.]+)/)[1]); const line = n(await text(p, '#cost')); await box(p); await fits(p);
      assert.equal(n(await total(p)), line); const f = await it(p, 'filament-0'), kg = n(f.match(/at (£[\d.]+) for 1 kg/)[1]); assert.ok(Math.abs(n(await p.$eval('#cost-i-filament-0 strong', e => e.innerText)) - g * kg / 1000) < 0.011, `${g} g at £${kg}: ${f}`); assert.match(await it(p, 'power'), /kWh at \d+ watts/);
      await press(p, '#cost-paid-filament-0'); await wait(150); await type(p, (await p.evaluate('document.activeElement.id')).slice(5), '50'); assert.match(await it(p, 'filament-0'), /£50\.00/); assert.ok(n(await total(p)) > line); return p;
    },
    async costland(b, s) {   // Germany: commas, euros, and the electricity is asked for; another currency
      const at = await browser({ language: 'de-DE' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl')); await slice(p); assert.match(await text(p, '#cost'), /from \d,\d\d\s€/);
        await box(p); assert.match(await text(p, '.missing'), /Without electricity: no price yet/); assert.match(await it(p, 'power'), /no price yet\s*–/); await opened(p, 'power'); await type(p, 'kwh', '0,35'); assert.equal(await p.$('.missing'), null); assert.match(await it(p, 'power'), /0,35\s€ per kWh/);
        await opened(p, 'filament-0'); await type(p, PAID, '1.250,50'); assert.match(await it(p, 'filament-0'), /for 1250,50\s€/); await p.select('#cost-currency', 'CHF'); await wait(150); assert.match(await total(p), /CHF/);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async costsmall(b, s) {   // phones and other sizes: everything in reach, nothing wider than the screen
      for (const [width, height, touch] of [[390, 844, true], [360, 640, true], [844, 390, true], [1920, 1080, false], [768, 1024, true]]) {
        const at = await browser({ width, height, touch, language: 'en-US' });
        try {
          const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl'));
          await press(p, await p.evaluate(() => document.body.dataset.phone) === 'upright' ? '#go2' : '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('.main.stop'), { timeout: 300e3 }); await idle(p);
          await box(p); await fits(p); await p.screenshot({ path: `${o.shots}/cost-${width}.png` });
          await press(p, '#cost-paid-filament-0'); await wait(200); await fits(p); await press(p, '#cost-more'); await opened(p, 'wear'); await fits(p); await p.screenshot({ path: `${o.shots}/cost-${width}-open.png` }); await press(p, '#cost-csv'); await saved(at); await press(p, '#dialog-close');
        } finally { await at.end(); }
      }
      return open(b, s.url);
    },
  };
};
