// The tests of what a project says about itself, and of the pictures and guides in it. Run by page.mjs.
import { has, idle, text, press, printer, give, saved, o } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// a PNG file: the left half in one color, the right half in another
const png = (w, h, a, b) => {
  const raw = Buffer.concat(Array.from({ length: h }, () => Buffer.concat([Buffer.from([0]), ...Array.from({ length: w }, (_, x) => Buffer.from(x < w / 2 ? a : b))])));
  const chunk = (t, d) => { const c = Buffer.concat([Buffer.from(t), d]), n = Buffer.alloc(4), s = Buffer.alloc(4); n.writeUInt32BE(d.length); s.writeUInt32BE(zlib.crc32(c)); return Buffer.concat([n, c, s]); }, head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
};
export default ({ notes, unzip, names, model, ready, take, slice }) => {
  const tap = async (p, sel) => { await press(p, sel); await wait(150); await idle(p); }, type = async (p, id, t) => { await p.$eval(id, e => { e.focus(); e.select(); }); await p.keyboard.type(t); };
  const choose = async (p, id, ...f) => { const [c] = await Promise.all([p.waitForFileChooser(), press(p, id)]); await c.accept(f); await wait(300); await idle(p); };
  const opened = async p => { if (await p.$('#tab-prepare[aria-selected=false], #tab-prepare:not([aria-current])')) await p.$eval('#tab-prepare', e => e.click()); await wait(150); await idle(p); if (await p.$('#kind-parts')) await tap(p, 'label:has(#kind-parts)'); await tap(p, '#leaflet'); await has(p, '.leaflet #leaf-name'); };
  const files = p => p.$$eval('.leaves li', l => l.map(e => e.querySelector('.name')?.innerText)), said = (p, t) => p.waitForFunction(t => new RegExp(t).test(document.querySelector('.leaflet .said')?.innerText ?? ''), { timeout: 20e3 }, t.source);
  const loaded = p => p.waitForFunction(() => [...document.querySelectorAll('.leaves img')].every(e => e.complete && e.naturalWidth > 0), { timeout: 20e3 }), form = p => p.evaluate(() => ['#leaf-name', '#leaf-maker', '#leaf-license', '#leaf-text'].map(q => document.querySelector(q)?.value));
  const save = async (p, b) => { for (const f of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, f)); await tap(p, '#leaf-project'); const f = await saved(b), to = path.join(fs.mkdtempSync(path.join(o.tmp, 'leaf-')), 'noted.3mf'); await idle(p); fs.copyFileSync(f, to); return to; }, size = (f, n) => { const d = execFileSync('unzip', ['-p', f, n]); return [d.readUInt32BE(16), d.readUInt32BE(20)]; };
  const empty = async p => { if (await p.$('#kind-parts')) await tap(p, 'label:has(#kind-parts)'); const id = await p.$eval('button[id^=part-].name', e => e.getAttribute('aria-pressed') === 'true' ? '' : `#${e.id}`); if (id) await tap(p, id); await p.evaluate(() => document.activeElement?.blur()); await p.keyboard.press('Delete'); await p.waitForFunction(() => !document.querySelector('button[id^=part-].name'), { timeout: 20e3 }); await idle(p); };
  const PICTURE = 'Auxiliaries/Model Pictures/', TEXT = ['Hook <one> & "two"', 'A. Maker', 'MIT License', 'Print it upright.\nFour walls,\nPETG & patience <3'];
  return {
    async leaflet(b, s) {   // written, with pictures and a guide; saved in the project; there again in the next visit and with another printer
      let p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'middle'); await opened(p); assert.deepEqual(await form(p), ['', '', '', '']); await p.screenshot({ path: `${o.shots}/leaflet-0.png` });
      await type(p, '#leaf-name', TEXT[0]); await type(p, '#leaf-maker', TEXT[1]); await p.select('#leaf-license', TEXT[2]); await idle(p); assert.deepEqual((await form(p)).slice(0, 3), TEXT.slice(0, 3)); await p.$eval('#leaf-text', e => e.focus()); await p.keyboard.type(TEXT[3]);
      // two photos with one name, as phones make them, and a guide
      const dir = fs.mkdtempSync(path.join(o.tmp, 'leaf-')), one = path.join(dir, 'image.png'), two = path.join(dir, 'b', 'image.png'), pdf = path.join(dir, 'Guide.pdf'); fs.mkdirSync(path.join(dir, 'b')); fs.writeFileSync(one, png(400, 300, [200, 30, 30], [30, 30, 200])); fs.writeFileSync(two, png(300, 500, [30, 160, 60], [240, 220, 40])); fs.writeFileSync(pdf, '%PDF-1.4 a guide');
      await choose(p, '#leaf-add-0', one); await choose(p, '#leaf-add-0', two); await choose(p, '#leaf-add-1', pdf); assert.deepEqual((await files(p)).sort(), ['Guide.pdf', 'image 2.png', 'image.png']); await loaded(p); assert.deepEqual(await form(p), TEXT, 'what was typed stays');
      // another name: what is taken or impossible is said
      const at = async n => (await files(p)).indexOf(n); await tap(p, `#leaf-name-0-${await at('image 2.png')}`); await p.keyboard.type('image'); await p.keyboard.press('Enter'); await said(p, /already exists/); await tap(p, `#leaf-name-0-${await at('image 2.png')}`); await p.keyboard.type('a/b'); await p.keyboard.press('Tab'); await said(p, /illegal characters/); await tap(p, `#leaf-name-0-${await at('image 2.png')}`); await p.keyboard.type('On the wall'); await p.keyboard.press('Enter'); await p.waitForFunction(() => /On the wall\.png/.test(document.querySelector('.leaves').innerText), { timeout: 20e3 }); await idle(p);
      // looked at, saved, made the cover
      await loaded(p); await tap(p, `#leaf-look-0-${await at('On the wall.png')}`); await p.waitForFunction(() => document.querySelector('.leaflet .large')?.naturalWidth === 300, { timeout: 9e3 }); for (const f of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, f)); await tap(p, '#leaf-save'); assert.deepEqual(fs.readFileSync(await saved(b)), fs.readFileSync(two)); await tap(p, '#leaf-back'); await tap(p, `#leaf-cover-0-${await at('On the wall.png')}`); await p.waitForFunction(() => document.querySelectorAll('.leaves .on').length === 1, { timeout: 20e3 }); await loaded(p); await p.screenshot({ path: `${o.shots}/leaflet.png` });
      const f = await save(p, b), l = names(f); console.log('  ' + l.filter(n => /^Aux/.test(n)).join(', ')); for (const n of [`${PICTURE}On the wall.png`, `${PICTURE}image.png`, 'Auxiliaries/Assembly Guide/Guide.pdf']) assert.ok(l.includes(n), n); assert.deepEqual(['3mf', 'small', 'middle'].map(n => size(f, `Auxiliaries/.thumbnails/thumbnail_${n}.png`)), [[240, 240], [252, 188], [680, 680]]); const xml = unzip(f, '3D/3dmodel.model').slice(0, 5000).replaceAll('&amp;', '&').replaceAll('&amp;', '&'); for (const t of ['A. Maker', 'MIT License', 'Four walls', 'PETG & patience &lt;3', 'Hook &lt;one&gt; & ']) assert.ok(xml.includes(t), t);
      // the file for the printer has none of it
      await slice(p); const g = await take(b, p); if (/\.3mf$/.test(g)) assert.ok(!names(g).some(n => /^Auxiliaries/.test(n))); fs.rmSync(g, { force: true });
      // the next visit: an empty form at first, then the project says that it has something
      await p.goto(s.url + (o.kind ? `?kind=${o.kind}` : '')); await has(p, '#printer'); await idle(p); await give(p, f); assert.match(await notes(p), /something to read/); await tap(p, '.notes [data-do="leaflet:open"]'); await has(p, '#leaf-name'); await loaded(p); assert.deepEqual(await form(p), TEXT); assert.deepEqual((await files(p)).sort(), ['Guide.pdf', 'On the wall.png', 'image.png']); assert.equal(await p.$$eval('.leaves .on', l => l.length), 1);
      // one is taken out; saved once more: the others are still in it
      await tap(p, `#leaf-del-0-${await at('image.png')}`); assert.deepEqual((await files(p)).sort(), ['Guide.pdf', 'On the wall.png']); const again = names(await save(p, b)).filter(n => /^Aux/.test(n)).sort(); assert.deepEqual(again, ['Auxiliaries/.thumbnails/thumbnail_3mf.png', 'Auxiliaries/.thumbnails/thumbnail_middle.png', 'Auxiliaries/.thumbnails/thumbnail_small.png', 'Auxiliaries/Assembly Guide/Guide.pdf', `${PICTURE}On the wall.png`]);
      // the parts go and something else comes: it says nothing about that
      await p.$eval('#tab-prepare', e => e.click()); await wait(150); await idle(p); await empty(p); await give(p, model('cube20.stl')); await opened(p); assert.deepEqual(await form(p), ['', '', '', '']); assert.deepEqual(await files(p), []); await press(p, '#dialog-close');
      // for another printer: only the models come, but what is written about them too
      await empty(p); await printer(p, 'k1c', 'Creality K1C'); await give(p, f); assert.match(await notes(p), /Made for another printer/); assert.match(await notes(p), /something to read/); await opened(p); await loaded(p); assert.deepEqual(await form(p), TEXT); assert.equal((await files(p)).length, 3); await press(p, '#dialog-close');
      for (const d of fs.readdirSync(o.tmp)) if (d.startsWith('leaf-')) fs.rmSync(path.join(o.tmp, d), { recursive: true }); return p;
    },
  };
};
