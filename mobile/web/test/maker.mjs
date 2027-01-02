// The tests of the makers, run by page.mjs: a photo and a code become something to print. How the shapes are made is tested in src/makers; here it is
// the page that is looked at, and that the browser's engine makes the same as a computer does: the volumes are those of
//   cargo run --release --example make -- lithophane picture=tests/pictures/plain.jpg     (and what else a test sets, as key=value)
import { has, idle, text, press, give, o, answered, soon } from './drive.mjs';
import { mode } from './settings.mjs';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const PICTURES = path.join(import.meta.dirname, '../../../work/orca/src/makers/tests/pictures'), wait = ms => new Promise(r => setTimeout(r, ms));
const box = (p, q) => p.$eval(q, e => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, cx: r.x + r.width / 2, cy: r.y + r.height / 2 }; });
/// a gray picture of this size as PNG: many points, few bytes
const png = (w, h) => {
  const part = (kind, d) => { const b = Buffer.alloc(12 + d.length); b.writeUInt32BE(d.length); b.write(kind, 4); d.copy(b, 8); b.writeUInt32BE(zlib.crc32(b.subarray(4, 8 + d.length)), 8 + d.length); return b; };
  const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 0, 0, 0, 0], 8); const line = Buffer.alloc(w + 1); for (let i = 0; i < w; i++) line[i + 1] = 255 * i / w;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', zlib.deflateSync(Buffer.concat(Array(h).fill(line)), { level: 1 })), part('IEND', Buffer.alloc(0))]);
};
/// what the engine says of the open maker is `window.made`; all that is asked of it is in `window.asked`
const spy = async b => { const q = (await b.pages())[0]; await q.evaluateOnNewDocument(() => { const W = Worker; window.asked = []; window.Worker = class extends W { constructor(...a) { super(...a); this.addEventListener('message', ({ data: d }) => { if (d.event === 'result' && d.data.startsWith('{"cmd":"cad.call"')) { const r = JSON.parse(d.data).ok; if (r?.maker) window.made = r; } }); } postMessage(m, ...a) { if (m.type === 'call') window.asked.push(m.cmd); return super.postMessage(m, ...a); } }; }); };
/// everything that was asked for is made
const calm = async p => { await has(p, '#m-title'); await wait(120); await answered(p); await p.waitForFunction(() => window.made && !window.made.stale && !document.querySelector('.told[aria-busy]'), { timeout: 120e3, polling: 50 }); await wait(80); };
const made = p => p.evaluate(() => window.made);
const near = (a, b, by, what = '') => assert.ok(Math.abs(a - b) <= by, `${what} ${a}, not ${b}`);
const phone = p => p.evaluate(() => document.body.dataset.phone === 'upright');
const shot = async (p, n) => { await wait(500); await p.screenshot({ path: `${o.shots}/maker-${n}.png` }); };
const set = async (p, k, v) => { await has(p, `#m-${k}`); if (await p.$eval(`#m-${k}`, e => e.type === 'range')) await p.$eval(`#m-${k}`, (e, v) => { e.value = v; for (const n of ['input', 'change']) e.dispatchEvent(new Event(n, { bubbles: true })); }, v); else { await p.$eval(`#m-${k}`, e => { e.focus(); e.select(); }); await p.keyboard.type(v); await p.keyboard.press('Tab'); } await calm(p); };
const choose = (p, f) => p.$('#m-file').then(e => e.uploadFile(f.includes('/') ? f : path.join(PICTURES, f)));
const bad = p => p.$$eval('.note.bad', l => l.map(e => e.innerText).join('\n'));

export default ({ take, slice, conf, parts, ready, gcodeOf, model }) => {
  /// the shelf, a word for it, and its button
  const open = async (p, id, word) => {
    await press(p, await phone(p) ? '#foot-models' : '#tab-models'); await has(p, '#fold-objects'); if (await p.$eval('#fold-objects', e => e.getAttribute('aria-expanded')) === 'false') await press(p, '#fold-objects');
    await has(p, '#shelf-search'); await p.$eval('#shelf-search', e => { e.focus(); e.select(); }); await p.keyboard.type(word); await press(p, `#make-${id}`); await calm(p);
  };
  return {
    async maker_photo(b, s) {   // a photo: chosen, made brighter, cut, turned; the same volume as on a computer; onto the plate with its settings and printed
      await spy(b); const p = await ready(b, s); await open(p, 'lithophane', 'photo'); assert.equal(await p.evaluate(() => document.body.dataset.tab), 'make'); assert.equal(await p.$eval('#tab-models', e => e.getAttribute('aria-selected')), 'true');
      assert.ok(await p.$eval('#go', e => e.disabled)); assert.match(await text(p, '#m-drop'), /stays on this device/); await shot(p, 'photo-first'); await choose(p, 'plain.jpg'); await has(p, '#m-crop'); await calm(p);
      let m = await made(p); near(m.volume, 16624.866863, .1, 'volume');   // (a computer reads a JPG with commands of its own processor, which round differently)
       assert.deepEqual(m.size.map(x => Math.round(x * 10) / 10), [100, 4, 76.5]); assert.equal(await bad(p), ''); assert.match(await text(p, '#m-size'), /100 × 4 × 76\.5 mm, about \d+ g/); await shot(p, 'photo');
      await press(p, '#m-light'); await p.waitForFunction(() => document.querySelector('#m-light').getAttribute('aria-pressed') === 'false', { timeout: 20e3 }); await wait(200); await shot(p, 'photo-plain'); await press(p, '#m-light');
      // as a computer makes it: other numbers, another kind of picture
      await choose(p, 'lossy.webp'); await p.waitForFunction(() => window.made.picture.name === 'lossy.webp'); await calm(p); await set(p, 'width', '80'); await set(p, 'bright', '20'); await press(p, 'label:has(#m-shape-bent)'); await calm(p); near((await made(p)).volume, 10401.561037, .001, 'bent'); await shot(p, 'photo-bent');
      await set(p, 'width', '3 in'); near((await made(p)).size[2], 58.7, 2.5); await set(p, 'width', '9999'); assert.match(await bad(p), /has to be between/); await p.$eval('.note.bad button:last-child', e => e.click()); assert.equal(await p.$eval('#m-width', e => e.value), '76.2', 'what was wrong is not kept');
      // the frame on the picture is dragged by its right side, and all of it moved
      await p.$eval('#m-crop', e => e.scrollIntoView()); const c = await box(p, '#m-crop'); await p.mouse.move(c.x + c.w - 3, c.cy); await p.mouse.down(); await p.mouse.move(c.x + c.w * .7, c.cy, { steps: 5 }); await p.mouse.move(c.x + c.w * .5, c.cy, { steps: 5 }); await p.mouse.up(); await wait(200); await calm(p);
      m = await made(p); near(m.picture.crop[2], .5, .03); assert.deepEqual([m.picture.crop[0], m.picture.crop[1], m.picture.crop[3]], [0, 0, 1]); const d = await box(p, '#m-crop'); await p.mouse.move(d.x + d.w * .25, d.cy); await p.mouse.down(); await p.mouse.move(d.x + d.w * .45, d.cy, { steps: 6 }); await p.mouse.up(); await wait(200); await calm(p);
      m = await made(p); near(m.picture.crop[0], .2, .03); near(m.picture.crop[2] - m.picture.crop[0], .5, .03); await press(p, '#m-right'); await calm(p); m = await made(p); assert.deepEqual([m.picture.w, m.picture.h], [60, 80], 'turned'); await press(p, '#m-mirror'); await calm(p); await shot(p, 'photo-cut');
      // printed: one part, thin layers, solid
      await press(p, 'label:has(#m-shape-flat)'); await calm(p); await set(p, 'width', '40'); const last = await made(p); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); assert.match((await parts(p)).join(), /^Lithophane 40 × 4 × 29 mm$/); await shot(p, 'photo-plate');
      await slice(p); const g = gcodeOf(await take(b, p)); near(Number(conf(g, 'max_z_height') ?? g.match(/^; max_z_height: ([\d.]+)/m)?.[1]), last.size[2], .2, 'height'); assert.match(g, /^; total layer(s? number| number|s count)?.*?[:=] *\d+/m); const n = Number(g.match(/^; total layer[^\n]*?[:=] *(\d+)/m)[1]); assert.ok(n > last.size[2] / .13, `${n} layers for ${last.size[2]} mm`); return p;
    },
    async maker_code(b, s) {   // Wi-Fi as a code: another reader reads it from the picture; nothing of it is kept; the print pauses for the other color
      await spy(b); const p = await ready(b, s), word = 'open-sesame-42'; await open(p, 'qr', 'wifi'); assert.equal(await p.$('#m-secrets'), null, 'an address is no secret'); await p.select('#m-what', 'wifi').catch(() => press(p, 'label:has(#m-what-wifi)')); await has(p, '#m-net'); await calm(p); assert.match(await text(p, '#m-secrets'), /not kept/); assert.match(await text(p, '#m-told'), /name of the network/); assert.ok(await p.$eval('#go', e => e.disabled));
      for (const [f, t] of [['#m-net', 'Guests'], ['#m-word', word]]) { await p.evaluate(f => document.querySelector(f).focus(), f); /* in one step: the field is a new one after each letter */ await p.keyboard.type(t); } await calm(p); assert.equal(await p.$eval('#m-word', e => e.value), word, 'every letter, also when they come fast'); let m = await made(p); near(m.volume, 5198.964495 + 643.652972, .01, 'volume'); await shot(p, 'code');
      await p.$eval('#view', e => e.focus()); await p.keyboard.press('Home'); for (let i = 0; i < 30; i++) await p.keyboard.press('ArrowDown'); await wait(900);   // straight from above
      await p.screenshot({ path: `${o.shots}/maker-code-above.png`, captureBeyondViewport: false /* else the page changes its size for a moment, and the picture is empty */, clip: await p.$eval('#view', e => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y + 60, width: r.width, height: r.height - 60 }; }) });
      if (o.read) assert.ok(execFileSync(o.read, [`${o.shots}/maker-code-above.png`], { encoding: 'utf8' }).includes(`WIFI:T:WPA;S:Guests;P:${word};;`), 'read from the picture');
      await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); assert.match(await p.$$eval('.note', l => l.map(e => e.innerText).join()), /pauses where the color changes/); await slice(p); const g = gcodeOf(await take(b, p)), at = [...g.matchAll(/^; ?(?:Z_HEIGHT|Z): ?([\d.]+)|^(M400 U1|PAUSE|M600|M0)\b/gm)]; let z = 0, stop = []; for (const x of at) if (x[1]) z = Number(x[1]); else if (z > .5) stop.push(z);
      assert.ok(stop.length === 1 && stop[0] > 1.9 && stop[0] < 2.5, `pauses at ${stop}`);
      // it is in nothing that the page leaves behind, and not in the project either
      assert.ok(!g.includes(word)); assert.ok(!(await p.evaluate(async () => { let t = JSON.stringify({ ...localStorage }) + JSON.stringify({ ...sessionStorage }); for (const n of await caches.keys()) { const c = await caches.open(n); for (const r of await c.keys()) if (!/\.(wasm|pack|png|woff2)$/.test(r.url)) t += r.url + await (await c.match(r)).text().catch(() => ''); } return t; })).includes(word)); assert.ok(!p.log.join().includes(word));
      // opened again it begins anew
      await open(p, 'qr', 'wifi'); assert.equal((await made(p)).fields.find(f => f.key === 'what').value, 'web'); await set(p, 'link', 'example.com'); await set(p, 'label', 'Scan me'); await p.waitForFunction(() => window.made.ready && !window.made.wrong, { timeout: 60e3 }); await calm(p); assert.equal(await bad(p), ''); assert.ok((await made(p)).size[1] > 55, 'with room for the words'); await shot(p, 'code-words'); return p;
    },
    async maker_shapes(b, s) {   // the makers with outlines, colors and rooms: the same volumes as on a computer, with the sample picture; colors onto the plate
      await spy(b); const p = await ready(b, s);
      for (const [id, word, sets, volume] of [['logo', 'badge', {}, 6793.720113], ['stamp', 'seal', { grip: 'knob' }, 19974.305358], ['cutter', 'biscuit', { stamp: true }, 27374.548076], ['relief', 'coin', {}, 13639.771327], ['gridfinity', 'drawer', { x: '2', y: '1', label: true, across: '3' }, 44447.888292]]) {
        await open(p, id, word); if (await p.$('#m-sample')) { await press(p, '#m-sample'); await has(p, '#m-crop'); await calm(p); }
        for (const [k, v] of Object.entries(sets)) { if (v === true) { await p.$eval(`#m-${k}`, e => e.closest('label').scrollIntoView()); await press(p, `label:has(#m-${k})`); await calm(p); } else if (await p.$(`#m-${k}-${v}`)) { await press(p, `label:has(#m-${k}-${v})`); await calm(p); } else await set(p, k, v); }
        const m = await made(p); assert.ok(m.ready, `${id}: ${JSON.stringify(m.wrong)}`); near(m.volume, volume, volume * 1e-5, id); assert.equal(await bad(p), '', id); await shot(p, id);
      }
      await open(p, 'logo', 'badge'); await press(p, '#m-sample'); await has(p, '#m-crop'); await calm(p); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); await shot(p, 'logo-plate'); await slice(p); const g = gcodeOf(await take(b, p)); assert.equal([...g.matchAll(/^(M400 U1|PAUSE|M600|M0)\b/gm)].length, 3, 'three pauses'); return p;
    },
    async maker_wrong(b, s) {   // broken pictures, a drawing instead of a picture, a very large one; leaving while it works; the design tool and the plate afterwards
      await spy(b); const p = await ready(b, s), tmp = n => path.join(path.resolve(o.tmp), n), whole = fs.readFileSync(path.join(PICTURES, 'plain.jpg')); await give(p, model('cube20.stl')); await open(p, 'relief', 'coin');
      for (const [n, d] of [['cut.jpg', whole.subarray(0, 300)], ['words.png', Buffer.from('this is no picture')], ['none.webp', Buffer.alloc(0)]]) { fs.writeFileSync(tmp(n), d); await choose(p, tmp(n)); await p.waitForFunction(() => document.querySelector('.note.bad'), { timeout: 30e3 }); assert.match(await bad(p), /picture|file/i, n); assert.ok(await p.$eval('#go', e => e.disabled)); await p.$eval('.note.bad button:last-child', e => e.click()); await wait(200); }
      fs.writeFileSync(tmp('large.png'), png(12000, 9000)); let t = Date.now(); await choose(p, tmp('large.png')); await has(p, '#m-crop'); await calm(p); console.log(`  108 million points: ${Date.now() - t} ms`); let m = await made(p); assert.deepEqual(m.picture.came, [12000, 9000]); assert.ok(m.ready && m.triangles <= 700e3, `${m.triangles}`); await shot(p, 'relief');
      // a slider that is dragged fast: only the last one counts
      await p.evaluate(() => { const e = document.querySelector('#m-bright'); for (let i = -90; i <= 40; i += 5) { e.value = i; e.dispatchEvent(new Event('input', { bubbles: true })); } e.dispatchEvent(new Event('change', { bubbles: true })); }); await calm(p); assert.equal((await made(p)).fields.find(f => f.key === 'bright').value, '40'); assert.equal(await text(p, '#m-bright-now'), '40 %');
      // closed: the plate is as it was, and can be touched
      await press(p, '#m-close'); await wait(200); await soon(async () => assert.equal(await p.evaluate(() => document.body.dataset.tab), 'models')); await press(p, '#tab-prepare'); await idle(p); assert.match((await parts(p)).join(), /^cube20/); await shot(p, 'plate-again');
      // from a maker straight into the design tool, and back; a model that is dropped there goes onto the plate
      await open(p, 'relief', 'coin'); await press(p, '#tab-design'); await has(p, '#d-title'); await wait(500); assert.equal(await bad(p), ''); assert.match(await text(p, '#d-title'), /New part/); await open(p, 'qr', 'wifi'); await set(p, 'link', 'example.com'); assert.ok((await made(p)).ready); await give(p, model('testpart.stl')); await press(p, '#tab-prepare'); await idle(p); assert.equal((await parts(p)).length, 2); assert.equal(await bad(p), '');
      // while the slicer works another one can be opened and made
      await give(p, model('3DBenchy.stl')); await press(p, '#go'); await open(p, 'qr', 'wifi'); await set(p, 'link', 'example.com'); assert.ok((await made(p)).ready); assert.equal(await bad(p), '');
      // when it has finished nobody is taken away from what they make; a press leads to the print
      await p.waitForFunction(() => /The plate is sliced/.test(document.querySelector('.notes')?.innerText ?? ''), { timeout: 120e3 }); assert.deepEqual(await p.evaluate(() => [document.body.dataset.tab, document.querySelector('#m-link').value]), ['make', 'example.com']);
      await press(p, '.note [data-do="tab:preview"]'); await p.waitForFunction(() => document.body.dataset.tab === 'preview'); await idle(p); assert.match(await text(p, '#side'), /min/); assert.doesNotMatch(await p.$$eval('.note', l => l.map(e => e.innerText).join()), /is sliced/); return p;
    },
    async maker_sizes(b, s) {   // every size of window: nothing sticks out, the picture has room
      await spy(b); const p = await ready(b, s), wrong = []; await mode(p, 'pro');
      for (const [id, word] of [['lithophane', 'photo'], ['qr', 'wifi'], ['gridfinity', 'drawer'], ['stamp', 'seal'], ['logo', 'badge']]) { await p.setViewport({ width: 1366, height: 768 }); await p.waitForFunction(() => !document.body.dataset.phone); await wait(900); await open(p, id, word); if (id === 'qr') { await p.select('#m-what', 'contact').catch(() => press(p, 'label:has(#m-what-contact)')); await calm(p); } else if (id === 'gridfinity') assert.match(await text(p, '#side'), /Units wide[^]*One unit is 42 mm[^]*Compartments across[^]*Ledge for a label[^]*Stackable/); else if (id !== 'lithophane') { await press(p, '#m-sample'); await has(p, '#m-crop'); await calm(p); } else { await choose(p, 'plain.jpg'); await has(p, '#m-crop'); await calm(p); }
        for (const [w, h] of [[1920, 1080], [1366, 768], [1024, 768], [820, 1180], [844, 390], [640, 360], [390, 844], [360, 640], [320, 568]]) { await p.setViewport({ width: w, height: h }); await wait(500); await calm(p); await wait(300);
          for (const sheet of [0, 1]) { if (sheet) { if (!await phone(p)) continue; await press(p, '#info'); await wait(500); }
            wrong.push(...await p.evaluate((w, h, id) => { const out = []; if (document.documentElement.scrollWidth > innerWidth) out.push('wider than the window');
              for (const e of document.querySelectorAll('button, select, .crop, #m-told, .drop, input:not([type=file]):not([type=radio]):not([type=checkbox]), .switch')) { const r = e.getBoundingClientRect(); if (!r.width || getComputedStyle(e).visibility === 'hidden' || e.id === 'grip') continue; if ((r.left < -1 || r.right > innerWidth + 1) && !e.closest('.tools')) out.push(`${e.id || e.className} sticks out: ${r.left | 0}..${r.right | 0}`); }
              for (const e of document.querySelectorAll('#side label > span, #side label small, #side .seg span, #side h2, #side h3')) if (e.scrollWidth > e.clientWidth + 2) out.push(`${e.innerText} is cut off`);
              return out.map(x => `${id} ${w}x${h}: ${x}`); }, w, h, id));
            await p.screenshot({ path: `${o.shots}/maker-${id}-${w}x${h}${sheet ? '-open' : ''}.png` }); if (sheet) { await press(p, '#info'); await wait(300); } } } }
      assert.deepEqual(wrong, []); return p;
    },
    async maker_own(b, s) {   // a maker of one's own: made from a design, shown, used on the plate, shared as a file, removed, added from the file, there after a reload
      await spy(b); const p = await ready(b, s), card = '[data-do^="m-open:own_"]';
      const mine = async () => { await press(p, await phone(p) ? '#foot-models' : '#tab-models'); await has(p, '#fold-objects'); if (await p.$eval('#fold-objects', e => e.getAttribute('aria-expanded')) === 'false') await press(p, '#fold-objects'); await has(p, '#shelf-maker'); await press(p, '#shelf-maker'); await has(p, '#own-ask'); };
      const drawn = id => p.waitForFunction(id => document.querySelector(`#make-${id}`)?.closest('li').querySelector('img')?.src.startsWith('data:image/png'), { timeout: 120e3 }, id);
      // without a design there is nothing to make it of
      // (on a first visit the page loads itself once more: the engine may still be on its way)
      await mine(); for (let i = 0; !/Open a design/.test(await text(p, '.notes') ?? ''); i++) { assert.ok(i < 120, await text(p, '.notes')); if (await p.$('.note button:last-child')) await p.$eval('.note button:last-child', e => e.click()).catch(() => {}); if (!await p.$('#own-ask')) await mine(); await press(p, '#own-ask'); await wait(1500); }
      // the box of a maker, opened in the design tool
      await open(p, 'box_lid', 'lidded'); await press(p, '#m-edit'); await p.waitForFunction(() => document.body.dataset.tab === 'design', { timeout: 120e3 }); await idle(p);
      await mine(); await press(p, '#own-ask'); await has(p, '#own-name'); assert.equal(await p.$('#own-open-nozzle'), null, 'only what is a size of the part');
      await p.$eval('#own-name', e => e.focus()); await p.keyboard.type('Coin box'); await press(p, '#own-ask'); await wait(800); await soon(async () => assert.equal(await p.$eval('#own-name', e => e.value), 'Coin box', 'what was typed stays'));
      await press(p, '#own-cancel'); await p.waitForFunction(() => !document.querySelector('#own-name'));
      await press(p, '#own-ask'); await has(p, '#own-name'); await p.$eval('#own-name', e => e.focus()); await p.keyboard.type('Coin box'); await press(p, 'label:has(#own-open-width)'); await press(p, '#own-save');
      await has(p, card); const id = await p.$eval(card, e => e.dataset.do.split(':')[1]); await drawn(id); assert.match(await p.$eval(`#make-${id}`, e => e.closest('li').innerText), /Coin box/); await shot(p, 'own');
      // used: it asks for the one size that was left open, and goes onto the plate
      await press(p, `#make-${id}`); await calm(p); await set(p, 'width', '100'); assert.equal(await p.$('#m-depth'), null); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); assert.match((await parts(p)).join(), /Coin box/);
      // shared as a file, removed, added again from that file
      await mine(); const got = await take(b, p, `#own-share-${id}`), file = path.join(o.tmp, 'coin-box.json'); fs.copyFileSync(got, file); const j = JSON.parse(fs.readFileSync(file, 'utf8')); assert.deepEqual([j.name, j.id, path.basename(got)], ['Coin box', id, 'Coin box.json']);
      await press(p, `#own-remove-${id}`); await p.waitForFunction(q => !document.querySelector(q), { timeout: 30e3 }, card);
      const [chooser] = await Promise.all([p.waitForFileChooser({ timeout: 30e3 }), press(p, '#own-add')]); await chooser.accept([file]); await has(p, `#make-${id}`); await drawn(id);
      await p.reload({ waitUntil: 'load' }); await has(p, '#tab-models'); await idle(p); await mine(); await has(p, `#make-${id}`); await drawn(id); return p;
    },
  };
};
