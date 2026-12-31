// The tests of "Prints" on the page. Run by page.mjs. What is worked out is tested in lookkit (prints.rs, stock.rs); here a print file is saved, it
// stands in the list with its picture, somebody says how it went, and the spool, the sums and the hours follow.
import { browser, open, has, idle, text, press, printer, give, saved, o } from './drive.mjs';
import { bottomRow } from './bottom_row.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const wait = ms => new Promise(r => setTimeout(r, ms));

export default ({ slice, model }) => {
  const until = (p, sel, re, t = 15e3) => p.waitForFunction((q, r) => new RegExp(r).test(document.querySelector(q)?.innerText ?? ''), { timeout: t }, sel, re.source).catch(async () => { throw new Error(`${sel} never said ${re}: ${await text(p, sel)}`); });
  const close = async p => { await press(p, '#dialog-close'); await wait(150); };
  const fits = async p => assert.deepEqual(await p.evaluate(() => {
    const d = document.querySelector('dialog[open]'), r = d.getBoundingClientRect(), bad = []; if (r.left < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1) bad.push(`the box: ${r.left} ${r.right} ${r.bottom} in ${innerWidth} ${innerHeight}`);
    for (const e of d.querySelectorAll('button, input, select, b, small, p, h3, td, dd')) { const x = e.getBoundingClientRect(); if (x.width > 1 && !e.closest('.chips, footer .answers') && (x.left < r.left - 1 || x.right > r.right + 1)) bad.push(`${e.tagName} ${e.id || e.innerText.slice(0, 30)}: ${Math.round(x.left)} to ${Math.round(x.right)} in ${Math.round(r.right)}`); }
    for (const e of d.querySelectorAll('button, select')) { const x = e.getBoundingClientRect(); if (x.width && (x.height < 33 || x.width < 33)) bad.push(`small: ${e.id} ${x.width} x ${x.height}`); }
    // no text over another one, and of list and part a phone shows one
    for (const e of d.querySelectorAll('.line-num, .spool, .top')) { const r = e.getBoundingClientRect(); for (const c of e.querySelectorAll('span, b, small, h3, p')) { const x = c.getBoundingClientRect(); if (x.width > 1 && (x.bottom > r.bottom + 2 || x.top < r.top - 2)) bad.push(`over its row: ${c.innerText.slice(0, 40)}`); } }
    const both = ['.all-of', '.one'].map(q => d.querySelector('.stock ' + q)?.offsetWidth > 0); if (innerWidth <= 900 && both[0] && both[1]) bad.push('the list and one of it at once');
    return bad;
  }), []);
  const boxes = async p => { await press(p, '#stock'); await has(p, 'dialog[open] .stock'); await press(p, '#stock-prints'); await has(p, 'dialog[open] .prints'); };
  return {
    async prints(b, s) {   // saved, said, taken off the spool, taken back; sums and hours; kept
      const at = await browser({ language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('3DBenchy.stl')); await idle(p);
        await boxes(p); assert.match(await text(p, '.prints .first'), /Nothing printed yet/); await fits(p); await close(p);
        await press(p, '#spool-at-0'); await press(p, '#pick-new'); await has(p, '#new-price'); await press(p, '#new-add'); await until(p, '.stock .heard', /The spool is added/); await idle(p); await close(p);
        await slice(p); const grams = Number((await text(p, '#side')).match(/([\d.]+) g/)[1]); await press(p, '#go'); await saved(at); await idle(p); await wait(600);
        await boxes(p); await until(p, '#spool-rows', /3DBenchy/); assert.equal(await p.$$eval('.prints .spool', l => l.length), 1); assert.match(await text(p, '#spool-rows'), new RegExp(`Today[^]*Creality K1C[^]*${grams} g .*· \\$0\\.\\d\\d`, 'i')); await p.waitForSelector('.prints .shot img', { timeout: 15e3 }); await p.waitForFunction(() => document.querySelector('.prints .shot img').naturalWidth > 100); await fits(p); await p.screenshot({ path: `${o.shots}/prints.png` });
        // saved again on the same day: the same print
        await close(p); await press(p, '#go'); await saved(at); await idle(p); await wait(600); await boxes(p); assert.equal(await p.$$eval('.prints .spool', l => l.length), 1);
        // one touch: it failed; why, and how far it came
        const left = async () => p.evaluate(async () => (await (await (await caches.open('oneslicer-stock')).match('./stock/spools.json')).json()).spools[0].left); assert.equal(await left(), 1000); await p.$eval('.tell .bad', e => e.click()); await has(p, '#why-loose'); await press(p, '#why-loose'); await until(p, '.prints .one', /Failed/); await wait(400); assert.ok(Math.abs(await left() - (1000 - grams / 2)) < 0.2, `half of ${grams}: ${await left()}`); await p.select('#print-part', '25'); await wait(500); assert.ok(Math.abs(await left() - (1000 - grams / 4)) < 0.2); await fits(p); await p.screenshot({ path: `${o.shots}/prints-one.png` });
        await press(p, 'label:has(> #went-good)'); await until(p, '.stock .heard', /taken off your spools/); await wait(400); assert.ok(Math.abs(await left() - (1000 - grams)) < 0.2); await press(p, '#stock-undo'); await until(p, '.stock .heard', /Taken back/); await wait(400); assert.ok(Math.abs(await left() - (1000 - grams / 4)) < 0.2); await press(p, 'label:has(> #went-good)'); await wait(200);
        assert.match(await text(p, '.prints .one'), /taken from spool 1/); await p.$eval('#spool-note', e => { e.value = 'first <b>one'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await wait(300);
        // sums, hours, and a reminder
        await press(p, 'label:has(> #part-sums)'); await until(p, '.sums', /\w+ \d{4}\s*1 print/); await press(p, 'label:has(> #by-material)'); await until(p, '.sums', /PLA/); await fits(p); await press(p, '#sum-0'); await until(p, '#spool-rows', /3DBenchy/);
        await press(p, 'label:has(> #part-printers)'); await until(p, '.machines', /Creality K1C[^]*0\.4 mm nozzle/); await press(p, '#remind-0'); await press(p, '#idea-0'); await press(p, '#todo-yes'); await until(p, '.machines', /Clean the nozzle\s*Due in 200 h/); await fits(p); await p.screenshot({ path: `${o.shots}/prints-printers.png` });
        // another visit
        await wait(500); await p.reload({ waitUntil: 'load' }); await idle(p); await boxes(p); await until(p, '#spool-rows', /3DBenchy[^]*Good/); await p.waitForSelector('.prints .shot img', { timeout: 15e3 }); await p.$eval('.prints .spool', e => e.click()); await has(p, '#spool-note'); assert.equal(await p.$eval('#spool-note', e => e.value), 'first <b>one'); await press(p, '#print-delete'); await until(p, '.stock .heard', /deleted from the list/); assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async spareplate(b, s) {   // "Use a different spot each time": what was printed where is known, the next one goes elsewhere; off, it stays in the middle
      const at = await browser({ language: 'en-US' });
      try {
        await (await at.pages())[0].evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); window.engineWorker = this; } }; });
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl')); await idle(p); await press(p, 'label:has(> #mode-middle)'); await idle(p);
        const spot = () => p.evaluate(() => new Promise(ok => { const w = window.engineWorker, id = 900000 + Math.floor(Math.random() * 1e6), h = e => { if (e.data.event !== 'result') return; const v = JSON.parse(e.data.data); if (v.id !== id) return; w.removeEventListener('message', h); ok(v.ok.spots[0].slice(0, 2).map(Math.round)); }; w.addEventListener('message', h); w.postMessage({ type: 'call', id, cmd: 'print.facts', args: {} }); }));
        const arrange = async on => { await press(p, '#tool-arrange'); await has(p, '#arrange-spare'); if (await p.$eval('#arrange-spare', e => e.checked) !== on) { await p.$eval('#arrange-spare', e => e.click()); await wait(150); } await press(p, '#arrange-go'); await idle(p); return spot(); };
        const save = async () => { await slice(p); await press(p, '#go'); await saved(at); for (const f of fs.readdirSync(at.down)) fs.rmSync(`${at.down}/${f}`); await idle(p); await wait(800); await press(p, '#tab-prepare'); };
        const middle = await arrange(false); assert.deepEqual(middle, [100, 100]); assert.deepEqual(await arrange(true), middle, 'nothing was printed yet'); await save();
        const next = await arrange(true); assert.ok(Math.hypot(next[0] - middle[0], next[1] - middle[1]) >= 20, `it went to ${next}`); await save(); const third = await arrange(true); for (const o of [middle, next]) assert.ok(Math.abs(third[0] - o[0]) >= 20 || Math.abs(third[1] - o[1]) >= 20, `${third} is where ${o} was`);
        for (const v of [...next, ...third]) assert.ok(v >= 12 && v <= 188); assert.deepEqual(await arrange(false), middle); assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async printssmall(b, s) {   // phones and other sizes
      for (const [width, height, touch] of [[390, 844, true], [360, 640, true], [844, 390, true], [1920, 1080, false], [820, 1180, true]]) {
        const at = await browser({ width, height, touch, language: 'en-US' });
        try {
          const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl')); await press(p, await p.evaluate(() => document.body.dataset.phone) === 'upright' ? '#go2' : '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('.main.stop'), { timeout: 300e3 }); await idle(p);
          await press(p, await p.evaluate(() => document.body.dataset.phone) === 'upright' ? '#go2' : '#go'); await saved(at); await idle(p); await wait(600); await press(p, '#about'); await press(p, '#about-prints'); await has(p, 'dialog[open] .prints'); await until(p, '#spool-rows', /cube20/); await fits(p); await p.screenshot({ path: `${o.shots}/prints-${width}.png` }); await bottomRow(p, at, 'prints-rest', ['prints-delete'], null, `${o.shots}/prints-${width}-more.png`);
          await p.$eval('.prints .spool', e => e.click()); await has(p, '#went-good'); await press(p, 'label:has(> #went-failed)'); await has(p, '#why-loose'); await fits(p); await p.screenshot({ path: `${o.shots}/prints-${width}-one.png` }); if (await p.$eval('#prints-back', e => e.offsetWidth > 0)) await press(p, '#prints-back');
          for (const x of ['sums', 'printers']) { await press(p, `label:has(> #part-${x})`); await wait(200); await fits(p); } await p.screenshot({ path: `${o.shots}/prints-${width}-printers.png` }); await close(p);
        } finally { await at.end(); }
      }
      return open(b, s.url);
    },
  };
};
