// The tests of "Look": presets, one's own, the builder beside the page, files, day and night. Run by page.mjs. Which colors a look has and that all
// of them can be read is tested in lookkit/src/theme.rs; here that the page takes them, keeps them and gives them on.
import { browser, open, has, idle, press, printer, give, o, soon } from './drive.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
const css = (p, name) => p.evaluate(n => getComputedStyle(document.documentElement).getPropertyValue(n).trim(), name);
const box = (p, id) => p.waitForFunction(id => document.querySelector('dialog[open]')?.dataset.box === id, {}, id);
const slide = (p, id, v) => p.evaluate((id, v) => { const i = document.querySelector(id); i.value = v; i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); }, id, v);
const pick = async (p, id) => { await press(p, `.card:has(#look-${id})`); await wait(120); };
const quiet = p => assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);

export default ({ model }) => ({
  async looks(b, s) {
    const at = await browser({ language: 'en-US' });
    try {
      const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl')); await idle(p);
      await press(p, '#shade'); await box(p, 'looks'); assert.equal(await p.$$eval('.look .small', l => l.length), 16);
      const before = await css(p, '--main'); await p.screenshot({ path: `${o.shots}/looks-all.png` });
      // light stays light and dark stays dark, in the cards as well; a touch changes everything at once, with corners and letters
      const mode = async m => { await press(p, `label:has(> #shade-${m})`); await wait(120); }, ground = () => p.$eval('.look .small path', e => e.getAttribute('fill')); await mode('light'); const bright = await ground(); await mode('dark'); assert.notEqual(await ground(), bright); await pick(p, 'neon'); assert.notEqual(await css(p, '--main'), before); assert.equal(await css(p, '--r'), '2px'); assert.equal(await p.evaluate(() => getComputedStyle(document.documentElement).colorScheme), 'dark');
      await pick(p, 'paper'); assert.equal(await p.evaluate(() => getComputedStyle(document.documentElement).colorScheme), 'dark'); await mode('light'); assert.equal(await p.evaluate(() => getComputedStyle(document.documentElement).colorScheme), 'light', 'every look has both'); await mode('dark');
      await pick(p, 'phosphor'); assert.match(await p.evaluate(() => getComputedStyle(document.body).fontFamily), /PlexMono/); assert.ok(await p.evaluate(async () => { await document.fonts.load('14px PlexMono'); return document.fonts.check('14px PlexMono'); }));
      // one's own: begins as a copy, every change is seen at once, one step back is one thing
      await pick(p, 'foundry'); await press(p, '#look-make'); await box(p, 'builder'); assert.equal(await css(p, '--r'), '0px'); await slide(p, '#look-corner', 7); await wait(100); assert.equal(await css(p, '--r'), '7px'); await slide(p, '#look-corner', 12); await wait(100);
      await slide(p, '#look-main', '#ff6a3d'); await wait(100); assert.equal((await css(p, '--main')).toUpperCase(), '#FF6A3D'); await slide(p, '#look-name', 'Garage <b>'); await wait(150); await p.screenshot({ path: `${o.shots}/looks-builder.png` });
      await press(p, '#look-back'); await wait(80); await press(p, '#look-back'); await wait(120); assert.equal(await css(p, '--r'), '12px'); await press(p, '#look-back'); await wait(120); assert.equal(await css(p, '--r'), '0px'); assert.ok(await p.$eval('#look-back', e => e.disabled));
      await slide(p, '#look-main', '#30d5c8'); await slide(p, '#look-name', 'Garage'); await wait(200);
      // the picture of the part can be seen beside it, and is not covered by a dark veil
      assert.ok(await p.evaluate(() => { const d = document.querySelector('dialog').getBoundingClientRect(); return d.left > innerWidth * 0.5 && getComputedStyle(document.querySelector('dialog'), '::backdrop').backgroundColor === 'rgba(0, 0, 0, 0)'; }));
      const [file] = await Promise.all([p.evaluate(() => new Promise(r => { const c = URL.createObjectURL; URL.createObjectURL = b => { b.text().then(r); URL.createObjectURL = c; return c.call(URL, b); }; document.querySelector('#look-save').click(); }))]); assert.match(file, /"oneslicer_look": 1/); assert.match(file, /"name": "Garage"/);
      // the next visit has it; deleted, the first one comes back; out of the file it is there again
      await p.goto(s.url); await has(p, '#printer'); await idle(p); assert.equal((await css(p, '--main')).toUpperCase(), '#30D5C8'); await press(p, '#shade'); await box(p, 'looks'); await press(p, '#look-drop-m1'); await wait(150); await soon(async () => assert.equal(await p.$('#look-m1'), null)); assert.equal(await p.$eval('#look-graphite', e => e.checked), true);
      const f = path.join(o.tmp, 'garage.look.json'); fs.writeFileSync(f, file); const give2 = async f => { const i = await p.$('#look-file'); await i.uploadFile(f); await wait(300); }; await give2(f); assert.equal((await css(p, '--main')).toUpperCase(), '#30D5C8'); assert.ok(await p.$eval('#look-m1', e => e.checked));
      const bad = path.join(o.tmp, 'bad.json'); fs.writeFileSync(bad, '{"name":"x"}'); await give2(bad); assert.match(await p.$eval('.looks', e => e.innerText), /not a look of OneSlicer/); fs.writeFileSync(bad, 'x'.repeat(50000)); await give2(bad); assert.match(await p.$eval('.looks', e => e.innerText), /too large/);
      // day and night have one each
      await press(p, 'label:has(> #shade-clock)'); await wait(100); await press(p, 'label:has(> #half-day)'); await pick(p, 'arctic'); await press(p, 'label:has(> #half-night)'); await pick(p, 'midnight'); const hour = await p.evaluate(() => new Date().getHours()); const light = h => p.evaluate((a, b) => { for (const [id, v] of [['dawn', a], ['dusk', b]]) { const s = document.querySelector('#' + id); s.value = v; s.dispatchEvent(new Event('change', { bubbles: true })); } }, h[0], h[1]);
      await light([hour, (hour + 2) % 24]); await wait(150); assert.equal(await css(p, '--r'), '8px', 'by day'); await light([(hour + 2) % 24, (hour + 4) % 24]); await wait(150); assert.equal(await css(p, '--r'), '10px', 'by night'); quiet(p);
    } finally { await at.close(); }
    const last = await open(b, s.url); await has(last, 'dialog[open] #query'); return last;
  },
  async looksphone(b, s) {   // on a phone and a small tablet nothing is wider than its place, and the page is seen above the builder
    for (const [w, h] of [[360, 760], [834, 1112]]) {
      const at = await browser({ language: 'en-US', width: w, height: h, touch: true });
      try {
        const p = await open(at, s.url); await p.setViewport({ width: w, height: h, deviceScaleFactor: 2, isMobile: true, hasTouch: true }); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl')); await idle(p);
        await p.evaluate(() => (document.querySelector('#shade') ?? document.querySelector('[data-do=look]')).click()); await box(p, 'looks'); await wait(200); const wide = () => p.evaluate(() => { const d = document.querySelector('dialog'); return [...d.querySelectorAll('*')].filter(e => e.getBoundingClientRect().right > d.getBoundingClientRect().right + 1 && !e.closest('svg')).map(e => e.outerHTML.slice(0, 80)); });
        assert.deepEqual(await wide(), []); await p.screenshot({ path: `${o.shots}/looks-${w}.png` }); await p.evaluate(() => { document.querySelector('#look-sunset').click(); }); await wait(200); await p.evaluate(() => document.querySelector('#look-make').click()); await box(p, 'builder'); await wait(300); assert.deepEqual(await wide(), []);
        if (w < 500) assert.ok(await p.evaluate(() => document.querySelector('dialog').getBoundingClientRect().top > innerHeight * 0.35)); await p.screenshot({ path: `${o.shots}/looks-builder-${w}.png` }); quiet(p);
      } finally { await at.close(); }
    }
    const last = await open(b, s.url); await has(last, 'dialog[open] #query'); return last;
  },
});
