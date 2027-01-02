// The tests of "My spools" on the page. Run by page.mjs. What is worked out is tested in lookkit (spools.rs, stock.rs, join.rs, csv.rs); here it
// is used: a spool from the slot, one that has not enough, the cost, what this browser keeps, two windows, tables and copies, small screens.
import { browser, open, has, idle, text, press, printer, give, saved, o, soon } from './drive.mjs';
import { bottomRow } from './bottom_row.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const wait = ms => new Promise(r => setTimeout(r, ms));

export default ({ slice, model }) => {
  const until = (p, sel, re, t = 15e3) => p.waitForFunction((q, r) => new RegExp(r).test(document.querySelector(q)?.innerText ?? ''), { timeout: t }, sel, re.source).catch(async () => { throw new Error(`${sel} never said ${re}: ${await text(p, sel)}`); });
  const type = async (p, id, t) => { const q = `[id="${id}"]`; await has(p, q); await p.$eval(q, e => { e.scrollIntoView({ block: 'center' }); e.focus(); e.select?.(); }); await p.keyboard.press('Backspace'); if (t) await p.keyboard.type(t); await p.keyboard.press('Tab'); await wait(260); };
  const close = async p => { await press(p, '#dialog-close'); await wait(150); };
  const kept = p => p.evaluate(async () => { const b = await caches.open('oneslicer-stock'), r = await b.match('./stock/spools.json'); return r ? (await r.json()).spools.map(s => [s.number, s.left, s.color]) : null; });
  // the browser writes a moment after the change
  const keeps = async (p, f) => { for (let i = 0; i < 60; i++) { const k = await kept(p); if (k && f(k)) return; await wait(100); } throw new Error('not kept: ' + JSON.stringify(await kept(p))); };
  const fits = async p => assert.deepEqual(await p.evaluate(() => {
    const d = document.querySelector('dialog[open]'), r = d.getBoundingClientRect(), bad = []; if (r.left < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1) bad.push(`the box: ${r.left} ${r.right} ${r.bottom} in ${innerWidth} ${innerHeight}`);
    for (const e of d.querySelectorAll('button, input, select, b, small, p, h3')) { const x = e.getBoundingClientRect(); if (x.width > 1 && !e.closest('.chips, footer .answers') && (x.left < r.left - 1 || x.right > r.right + 1)) bad.push(`${e.tagName} ${e.id || e.innerText.slice(0, 30)}: ${Math.round(x.left)} to ${Math.round(x.right)} in ${Math.round(r.right)}`); }
    for (const e of d.querySelectorAll('button, select')) { const x = e.getBoundingClientRect(); if (x.width && !e.closest('.colors') && (x.height < 33 || x.width < 33)) bad.push(`small: ${e.id} ${x.width} x ${x.height}`); }
    // no text over another one, and of list and part a phone shows one
    for (const e of d.querySelectorAll('.line-num, .spool, .top')) { const r = e.getBoundingClientRect(); for (const c of e.querySelectorAll('span, b, small, h3, p')) { const x = c.getBoundingClientRect(); if (x.width > 1 && (x.bottom > r.bottom + 2 || x.top < r.top - 2)) bad.push(`over its row: ${c.innerText.slice(0, 40)}`); } }
    const both = ['.all-of', '.one'].map(q => d.querySelector('.stock ' + q)?.offsetWidth > 0); if (innerWidth <= 900 && both[0] && both[1]) bad.push('the list and one of it at once');
    return bad;
  }), []);
  // a spool of the filament that hangs, from the slot in the panel
  const first = async (p, price = '17.99', count = 2) => {
    await press(p, '#spool-at-0'); await has(p, 'dialog[open] .choose'); assert.match(await text(p, 'dialog .ask'), /no spool in “My spools” yet/); await press(p, '#pick-new'); await has(p, '#new-price'); await fits(p);
    await type(p, 'new-price', price); await press(p, '#new-c-D32F2F'); if (count > 1) { await press(p, `label:has(> #new-n-${count})`); await wait(100); } assert.match(await text(p, '#new-add'), count > 1 ? new RegExp(`Add ${count} of these`) : /Add it/);
  };
  return {
    async spools(b, s) {   // from the slot to a spool that has not enough: the cost, the warning before the file, another spool; kept for the next visit
      const at = await browser({ language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('3DBenchy.stl')); await idle(p); const asked = s.asked.length;
        await first(p, 'cheap'); await press(p, '#new-add'); await until(p, '#stock-wrong', /That is not a price/); await type(p, 'new-price', '17.99'); await p.screenshot({ path: `${o.shots}/spools-add.png` }); await press(p, '#new-add'); await until(p, '.stock .heard', /2 spools are added/); await idle(p);
        assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 2); assert.match(await text(p, '.stock .sum'), /2 spools, 2 kg \(4\.4 lb\), worth about \$35\.98/); assert.equal(await p.$eval('#spool-hangs', e => e.value), '1'); assert.equal(await p.$eval('#color-0', e => e.value), '#d32f2f', 'the filament took the color of its spool');
        // weighed: the empty spool is asked for once, a usual one is offered and said as about
        await type(p, 'spool-weigh', '235'); await until(p, '#stock-wrong', /How heavy is the empty spool/); await press(p, '#usual-230'); await until(p, '.stock .one', /About 230 g .*is subtracted for the empty spool/); await type(p, 'spool-weigh', '235'); await until(p, '.stock .top', /about 5 g/); await fits(p); await p.screenshot({ path: `${o.shots}/spools.png` });
        await keeps(p, k => k.length === 2 && k[0][1] === 5); await close(p); assert.equal(await text(p, '#spool-at-0'), '1');
        // the cost knows the spool; not enough is said there and before the file goes out
        await slice(p); await press(p, '#cost'); await has(p, 'dialog[open] .cost'); assert.match(await text(p, '.cost .items'), /for \$17\.99\s*price of spool 1/); assert.match(await text(p, '.cost .sum'), /Needs [\d.]+ g .*about 5 g .*left on spool 1/); await close(p);
        await press(p, '#go'); await has(p, 'dialog[open] #short-change'); await fits(p); await p.screenshot({ path: `${o.shots}/spools-short.png` }); assert.match(await text(p, 'dialog[open]'), /These have enough:[^]*Spool 2: 1 kg/); assert.equal(fs.readdirSync(at.down).length, 0);
        await close(p); await press(p, '#go'); await has(p, 'dialog[open] #short-change'); await press(p, '#short-change'); assert.match(await saved(at), /\.gcode$/); await idle(p); assert.equal(await p.$('dialog[open]'), null); assert.ok(await p.evaluate(() => !document.querySelector('#side').innerText.includes('before the change')), 'the plate is still sliced');
        await press(p, '#tab-prepare'); assert.equal(await text(p, '#spool-at-0'), '2');
        // enough: nothing is asked
        await press(p, '#tab-preview'); for (const f of fs.readdirSync(at.down)) fs.rmSync(`${at.down}/${f}`); await press(p, '#go'); await saved(at); assert.equal(await p.$('dialog[open]'), null); assert.deepEqual(s.asked.slice(asked).filter(u => !/\/res\/.*pack$|\/sw\.js$/.test(u)), [], 'nothing was fetched or sent but the picture of the plate');
        // another visit, also after an update of the page has cleared its old versions
        await keeps(p, k => k.length === 2); await p.evaluate(async () => { for (const n of await caches.keys()) if (n.startsWith('oneslicer-web-')) await caches.delete(n); }); await p.reload({ waitUntil: 'load' }); await idle(p); await until(p, '#spool-at-0', /^2$/); await press(p, '#stock'); await has(p, 'dialog[open] .stock'); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 2);
        assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async spoolslist(b, s) {   // the list: search, filters, a step back; a table and a copy out and in again; two windows; a damaged list
      const at = await browser({ language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await idle(p); await press(p, '#stock'); await until(p, '.stock .first', /What filament is at home\?/); await fits(p); await p.screenshot({ path: `${o.shots}/spools-first.png` });
        await press(p, '#spool-first'); await has(p, '#new-price'); await type(p, 'new-price', '20'); await press(p, '#new-add'); await until(p, '.stock .heard', /The spool is added/); await press(p, '#spool-add'); await has(p, '#new-price'); await p.select('#new-slot', '0'); await wait(200); await press(p, '#new-c-1976D2'); await press(p, '#new-w-500'); await wait(100); await press(p, '#new-add'); await until(p, '.stock .heard', /The spool is added/);
        await type(p, 'spool-brand', 'Prusament'); await type(p, 'spool-kind', 'PETG'); await type(p, 'spool-note', 'Box "2" <b>'); await until(p, '#spool-rows', /Prusament PETG[^]*Blue · Box "2" <b>/); assert.equal(await p.$$eval('.stock .chips button', l => l.map(e => e.innerText.replace(/\s+/g, ' ')).join('|')), 'All 2|PETG 1|PLA 1');
        // typed letter by letter: the field keeps the word and the place in it
        await p.focus('#spool-search'); await p.keyboard.type('blue box'); await until(p, '#spool-rows', /Prusament/); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 1); assert.equal(await p.$eval('#spool-search', e => e.value), 'blue box'); await p.keyboard.type('zz'); await until(p, '#spool-rows', /No spool fits that/); await p.$eval('#spool-search', e => { e.value = ''; e.dispatchEvent(new Event('input', { bubbles: true })); });
        await press(p, '#spools-PETG'); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 1); await press(p, '#spools-all'); await press(p, '#stock-limits'); await has(p, '#spool-low-PETG'); await type(p, 'spool-low-PETG', '600'); await press(p, '#low-done'); await until(p, '.stock .chips', /Running low/);
        await press(p, '#spool-delete'); await until(p, '.stock .heard', /deleted/); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 1); await press(p, '#stock-undo'); await until(p, '.stock .heard', /Taken back: deleting the spool/); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 2);
        // out and in again: nothing twice; a copy into an empty browser brings everything
        const file = async id => { for (const f of fs.readdirSync(at.down)) fs.rmSync(`${at.down}/${f}`); await press(p, id); return saved(at); }; const put = async (q, f) => (await q.$('#stock-file')).uploadFile(f); const csv = await file('#stock-csv'); assert.match(fs.readFileSync(csv, 'utf8'), /^\ufeffNumber,Brand,Material/); const t = `${o.tmp}/spools-test.csv`; fs.copyFileSync(csv, t); await put(p, t); await until(p, '.stock .heard', /\b2 spools updated\./);
        const copy = await file('#stock-backup'), c = `${o.tmp}/spools-copy.json`; fs.copyFileSync(copy, c); fs.writeFileSync(`${o.tmp}/spools-bad.csv`, 'hello\nworld\n'); await put(p, `${o.tmp}/spools-bad.csv`); await until(p, '.stock .heard', /first line has to name the columns/);
        const other = await browser({ language: 'en-US' }); try { const q = await open(other, s.url); await has(q, 'dialog[open] #query'); await printer(q, 'k1c', 'Creality K1C'); await idle(q); await press(q, '#stock'); await has(q, '.stock .first'); await put(q, c); await until(q, '.stock .heard', /2 spools added\./); assert.match(await text(q, '#spool-rows'), /Prusament/); } finally { await other.end(); }
        // a second window of the page: what one changes, the other shows, and neither loses anything
        await press(p, '#spools-all'); const q = await at.newPage(); await q.goto(s.url, { waitUntil: 'load' }); await idle(q); await press(q, '#stock'); await has(q, '#spool-rows .spool'); await q.$$eval('#spool-rows .spool', l => l[l.length - 1].click()); await has(q, '#spool-left'); await type(q, 'spool-left', '321'); await keeps(q, k => k.some(x => x[1] === 321)); await p.bringToFront(); await until(p, '#spool-rows', /321 g/);
        await p.$$eval('#spool-rows .spool', l => l[0].click()); await wait(200); await type(p, 'spool-left', '123'); await keeps(p, k => k.some(x => x[1] === 123) && k.some(x => x[1] === 321)); await q.close();
        // a list that cannot be read is put aside and said, not written over
        await p.evaluate(async () => (await caches.open('oneslicer-stock')).put('./stock/spools.json', new Response('{"version":1,"spo'))); await p.reload({ waitUntil: 'load' }); await idle(p); await wait(300); await press(p, '#about'); await press(p, '#about-stock'); await has(p, 'dialog[open] .stock');
        assert.ok(await p.evaluate(async () => (await (await caches.open('oneslicer-stock')).keys()).some(r => r.url.includes('damaged')))); await put(p, c); await until(p, '.stock .heard', /2 spools added\./); assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async spoolsfull(b, s) {   // no room, or a browser that keeps nothing: it is said, everything works until the page is closed, and a copy can be saved; a clock that goes backwards
      const at = await browser({ language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await idle(p); await press(p, '#stock'); await press(p, '#spool-first'); await has(p, '#new-price'); await press(p, '#new-add'); await keeps(p, k => k.length === 1);
        await p.evaluate(() => { const put = Cache.prototype.put; self.full = true; Cache.prototype.put = function (r, x) { return self.full && String(r.url ?? r).includes('/stock/') ? Promise.reject(new DOMException('no room', 'QuotaExceededError')) : put.call(this, r, x); }; });
        await press(p, '#spool-add'); await has(p, '#new-price'); await press(p, '#new-add'); await until(p, '.stock .all-of', /This browser keeps nothing for the page/); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 2); assert.equal((await kept(p)).length, 1); for (const f of fs.readdirSync(at.down)) fs.rmSync(`${at.down}/${f}`); await press(p, '#stock-backup'); assert.equal(JSON.parse(fs.readFileSync(await saved(at), 'utf8')).stock.spools.length, 2);
        // there is room again: what waited is written with the next change, and the message goes
        await p.evaluate(() => { self.full = false; }); await type(p, 'spool-note', 'later'); await keeps(p, k => k.length === 2); await p.waitForFunction(() => !document.querySelector('.stock .all-of').innerText.includes('keeps nothing'));
        // the clock was years ahead and is set right: later words still count
        await p.evaluate(() => { const now = Date.now; self.ahead = 5e11; Date.now = () => now() + self.ahead; }); await type(p, 'spool-left', '500'); await p.evaluate(() => { self.ahead = 0; }); await type(p, 'spool-left', '400'); await keeps(p, k => k.some(x => x[1] === 400)); await p.reload({ waitUntil: 'load' }); await idle(p); await press(p, '#stock'); await until(p, '#spool-rows', /400 g/);
        // no storage at all
        await p.evaluateOnNewDocument(() => { Object.defineProperty(self, 'caches', { get() { throw new DOMException('no', 'SecurityError'); } }); Storage.prototype.setItem = () => { throw new DOMException('no', 'SecurityError'); }; }); await p.reload({ waitUntil: 'load' }); await has(p, 'dialog[open] #query, #spool-at-0', 120e3); if (await p.$('dialog[open] #query')) await printer(p, 'k1c', 'Creality K1C'); await idle(p); await press(p, '#stock'); await press(p, '#spool-first'); await has(p, '#new-price'); await press(p, '#new-add'); await until(p, '.stock .all-of', /This browser keeps nothing for the page/); assert.equal(await p.$$eval('#spool-rows .spool', l => l.length), 1); assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async spoolssmall(b, s) {   // phones and other sizes: everything in reach, nothing wider than the screen
      for (const [width, height, touch] of [[390, 844, true], [360, 640, true], [844, 390, true], [1920, 1080, false], [820, 1180, true]]) {
        const at = await browser({ width, height, touch, language: 'en-US' });
        try {
          const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await idle(p); const phone = await p.evaluate(() => document.body.dataset.phone); if (phone === 'upright') { await press(p, '#about'); await press(p, '#about-stock'); } else await press(p, await p.$eval('#stock', e => e.offsetWidth > 0).catch(() => false) ? '#stock' : '#about'); if (!await p.$('dialog[open] .stock')) await press(p, '#about-stock');
          await has(p, 'dialog[open] .stock'); await fits(p); await press(p, '#spool-first'); await has(p, '#new-price'); await fits(p); await p.screenshot({ path: `${o.shots}/spools-${width}-add.png` }); await press(p, 'label:has(> #new-n-3)'); await wait(100); await press(p, '#new-add'); await until(p, '.stock .heard', /3 spools are added/); await fits(p); await p.screenshot({ path: `${o.shots}/spools-${width}-list.png` }); if (await p.$eval('#stock-back', e => e.offsetWidth > 0).catch(() => false)) { await press(p, '#stock-back'); await wait(100); }   // on an upright tablet the new spool is open
          await bottomRow(p, at, 'stock-more', ['stock-import', 'stock-backup', 'stock-limits', 'stock-spoolman'], 'stock-backup', `${o.shots}/spools-${width}-more.png`);
          await p.$eval('#spool-rows .spool', e => e.click()); await has(p, '#spool-price'); await fits(p); await p.screenshot({ path: `${o.shots}/spools-${width}-one.png` }); if (await p.$eval('#stock-back', e => e.offsetWidth > 0)) { await press(p, '#stock-back'); await wait(100); await soon(async () => assert.ok(await p.$eval('#spool-rows', e => e.offsetWidth > 0))); } await close(p);
        } finally { await at.end(); }
      }
      return open(b, s.url);
    },
  };
};
