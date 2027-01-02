// The tests of the design tool in the page, run by page.mjs: with a mouse, with fingers and with the keyboard.
import { open, has, idle, text, press, printer, give, saved, o, answered } from './drive.mjs';
import { mode } from './settings.mjs';
import { execFileSync, spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
const box = (p, q) => p.$eval(q, e => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, cx: r.x + r.width / 2, cy: r.y + r.height / 2, right: r.right, bottom: r.bottom }; });
/// the design tool is open, and it has done all it was asked for
const calm = async p => { await has(p, '#d-title, #d-done'); for (let i = 0, same = 0, was = ''; i < 1200 && same < 4; i++) { await answered(p); const now = await p.evaluate(() => document.querySelector('.told[aria-busy]') ? '' : document.querySelector('#side').innerText + document.querySelector('#marks').innerHTML.length); same = now && now === was ? same + 1 : 0; was = now; await wait(60); } };
const value = (p, k) => p.$eval(`#d-value-${k}`, e => e.value);
/// types a size in the panel
const type = async (p, k, v) => { await has(p, `#d-value-${k}`); await p.$eval(`#d-value-${k}`, e => { e.focus(); e.select(); }); await p.keyboard.type(v); await p.keyboard.press('Enter'); await calm(p); };
const whole = p => text(p, '#d-whole');
const told = p => text(p, '#d-told');
const names = p => p.$$eval('#side .steps li span', l => l.map(e => e.innerText));
/// a tool, then a press on that place beside the middle of the picture
const use = async (p, tool, ...spots) => { await press(p, `#d-tool-${tool}`); await calm(p); const v = await box(p, '#view'); for (const [x, y] of spots) { await p.mouse.click(v.cx + x, v.cy + y); await calm(p); } };
/// a tool, then a press on the top of the shape that is selected: where its arrow begins, moved by (dx, dy)
const onTop = async (p, tool, dx = 0, dy = 0) => { const v = await box(p, '#view'), at = await p.evaluate(() => [...document.querySelectorAll('#marks path.stem:not(.halo)')].map(e => e.getAttribute('d').match(/-?[\d.]+/g).map(Number)).filter(l => l[3] < l[1] && Math.abs(l[2] - l[0]) < 3).sort((a, b) => a[1] - b[1])[0]); assert.ok(at, 'an arrow on the top'); await press(p, `#d-tool-${tool}`); await calm(p); await p.mouse.click(v.x + at[0] + dx, v.y + at[1] + dy); await calm(p); };
const drag = async (p, a, b) => { await p.mouse.move(...a); await p.mouse.down(); await wait(250); for (let i = 1; i <= 8; i++) { await p.mouse.move(a[0] + (b[0] - a[0]) * i / 8, a[1] + (b[1] - a[1]) * i / 8); await wait(25); } await p.mouse.up(); await calm(p); };
/// a file for the open design
const hand = async (p, ...files) => { const n = await p.evaluate(() => Number(document.body.dataset.done ?? 0)); await (await p.$('#design-file')).uploadFile(...files); await p.waitForFunction(n => Number(document.body.dataset.done) > n, { timeout: 120e3 }, n); await calm(p); };
/// what the design tool said last is `said` in the page from now on
const spy = async b => { const q = (await b.pages())[0]; await q.evaluateOnNewDocument(() => { const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); this.addEventListener('message', ({ data: d }) => { if (d.event === 'result' && d.data.startsWith('{"cmd":"cad.')) { const v = JSON.parse(d.data).ok; if (v?.volume !== undefined) window.said = v; } }); } }; }); };
/// what the page has to say when something is on its way or went wrong
const fine = async p => { const n = await p.$$eval('.note.bad', l => l.map(e => e.innerText).join()); assert.equal(n, ''); };
const shot = (p, n) => p.screenshot({ path: `${o.shots}/design-${n}.png` });
/// a new sheet with one shape on it, put down in the middle of the picture
const place = async (p, tool, dx = 0, dy = 40) => { await press(p, `#d-tool-${tool}`); await calm(p); if (await p.$('#d-cancel')) { const v = await box(p, '#view'); await p.mouse.click(v.cx + dx, v.cy + dy); await calm(p); } };   // the first shape is put down by itself

export default ({ take, slice, parts, ready, model, notes }) => {
  const design = async p => { await press(p, '#tab-design'); await calm(p); };
  const T = {
    async design(b, s) {   // one shape: placed, sized in the panel and over the picture, pulled, and put onto the plate, then sliced
      const p = await ready(b, s), t = Date.now(); await has(p, '#to-design'); await press(p, '#to-design'); await calm(p); console.log(`  the design tool was there after ${((Date.now() - t) / 1000).toFixed(1)} s`);
      assert.match(await text(p, '#d-title'), /New part/); assert.ok(await p.$eval('#go', e => e.disabled)); await shot(p, 'empty');
      await place(p, 'box'); await shot(p, 'box'); assert.match(await text(p, '#side'), /The whole part/); assert.equal(await p.$eval('#go', e => e.disabled), false);
      await type(p, 'width', '40'); await type(p, 'depth', '30'); await type(p, 'height', '12.5'); assert.equal(await whole(p), '40 × 30 × 12.5 mm');
      // over the picture: a press on the size opens the box, Enter takes it, Escape closes it
      await press(p, '#d-size-width'); await has(p, '#d-key'); assert.equal(await p.evaluate('document.activeElement.id'), 'd-key'); await shot(p, 'keys'); await p.keyboard.type('44'); await p.keyboard.press('Enter'); await calm(p); assert.equal(await whole(p), '44 × 30 × 12.5 mm'); assert.equal(await p.$('#d-keys'), null);
      await press(p, '#d-size-width'); await has(p, '#d-key'); await p.keyboard.type('99'); await p.keyboard.press('Escape'); await calm(p); assert.equal(await p.$('#d-keys'), null); assert.equal(await whole(p), '44 × 30 × 12.5 mm');
      // the arrow at the top is pulled
      const tip = await p.evaluate(() => [...document.querySelectorAll('#marks path.pull:not(.halo)')].map(e => { const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }).sort((a, b) => a[1] - b[1])[0]);
      await p.mouse.move(...tip); await p.mouse.down(); await wait(400); for (let i = 1; i <= 10; i++) { await p.mouse.move(tip[0], tip[1] - 6 * i); await wait(40); } await p.mouse.up(); await calm(p); const high = Number(await value(p, 'height')); assert.ok(high > 14, `the arrow makes it higher: ${high}`);
      // back and forth: button and keys
      await press(p, '#d-undo'); await calm(p); assert.equal(await whole(p), '44 × 30 × 12.5 mm'); await press(p, '#d-redo'); await calm(p); assert.equal(Number(await value(p, 'height')), high); await p.keyboard.down('Control'); await p.keyboard.press('z'); await p.keyboard.up('Control'); await calm(p); assert.equal(await whole(p), '44 × 30 × 12.5 mm');
      await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); assert.match((await parts(p)).join(), /44 × 30 × 12.5 mm/); await shot(p, 'plate'); await slice(p); return p;
    },
    async designshapes(b, s) {   // every shape and every tool for edges does something, and each step is in the list
      const p = await ready(b, s); await mode(p, 'middle'); await design(p); await shot(p, 'middle');
      for (const [t, name] of [['box', 'Box'], ['cylinder', 'Cylinder'], ['sphere', 'Sphere'], ['cone', 'Cone'], ['tube', 'Tube'], ['wedge', 'Wedge'], ['ring', 'Ring'], ['slot', 'Slot'], ['bolt', 'Bolt'], ['nut', 'Nut'], ['cap', 'Screw cap'], ['gear', 'Gear'], ['text', 'Text']]) {
        await press(p, `#d-tool-${t}`); await calm(p); if (t === 'text') await p.waitForFunction(() => !/letters/.test(document.querySelector('#d-told')?.innerText ?? ''), { timeout: 60e3 }); await calm(p);
        assert.match(await text(p, '#d-title'), new RegExp(name), t); assert.ok(await whole(p), t); await fine(p); assert.equal(await p.$('#side .note'), null, t); if (['bolt', 'gear', 'text'].includes(t)) await shot(p, t); await press(p, '#d-new'); await calm(p);
      }
      // a second one waits for a place
      await press(p, '#d-tool-box'); await calm(p); await type(p, 'width', '60'); await type(p, 'depth', '40'); await type(p, 'height', '20');
      await onTop(p, 'hole'); assert.match(await text(p, '#d-title'), /Hole/); await type(p, 'diameter', '8'); const drilled = await text(p, '#side dl');
      await use(p, 'round'); assert.ok(await told(p)); await press(p, '#d-cancel'); await calm(p); assert.equal(await p.$('#d-cancel'), null);
      await press(p, '#d-step-1'); await calm(p); await onTop(p, 'hollow', 40, 0); assert.notEqual(await text(p, '#side dl'), drilled); assert.deepEqual((await names(p)).map(x => x.replace(/^\d+\s+/, '')).slice(0, 2), ['Box', 'Hole']); await shot(p, 'hollow'); await fine(p);
      await use(p, 'mirror', [200, 80]); await shot(p, 'mirror'); await press(p, '#d-undo'); await calm(p);
      // a step is shown when it is asked for, and goes away with the bar over it or with the key
      await press(p, '#d-step-2'); await calm(p); assert.match(await text(p, '#d-title'), /Hole/); await has(p, '#d-act-repeat'); await press(p, '#d-act-repeat'); await calm(p); await shot(p, 'repeat'); assert.ok(await p.$('#d-again')); await press(p, 'label:has(#d-again-round)'); await calm(p); await fine(p);
      await press(p, '#d-step-2'); await calm(p); await p.keyboard.press('Delete'); await calm(p); assert.ok(!(await names(p)).some(x => /Hole/.test(x)), 'the hole is gone with the key'); return p;
    },
    async designthread(b, s) {   // a thread, what fits to it, and gears that fit
      const p = await ready(b, s); await design(p); await press(p, '#d-tool-cylinder'); await calm(p); await type(p, 'diameter', '20'); await type(p, 'height', '30'); await use(p, 'thread', [0, 20]); await shot(p, 'thread'); assert.match(await text(p, '#side'), /Make what fits/); await press(p, '#d-mate-nut'); await calm(p); assert.match(await text(p, '#side'), /All 2 parts/); await fine(p); await shot(p, 'nut');
      await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); await slice(p); return p;
    },
    async designdraw(b, s) {   // a drawing: lines, sizes, rules, pulled up, saved in three kinds and opened again
      const p = await ready(b, s); await mode(p, 'middle'); await design(p); await press(p, '#d-tool-draw'); await calm(p); assert.match(await text(p, '#d-title'), /Drawing/); await wait(300); const v = await box(p, '#view'), c = [v.cx, v.cy + 40];
      await press(p, '#d-tool-rectangle'); await calm(p); await drag(p, [c[0] - 150, c[1] + 90], [c[0] + 150, c[1] - 90]); await press(p, '#d-tool-circle'); await calm(p); await drag(p, c, [c[0] + 40, c[1]]); await shot(p, 'drawing'); await fine(p);
      assert.ok(await p.$$eval('#marks .cu:not(.halo)', l => l.length) >= 5, 'four lines and a circle'); await press(p, '#d-tool-move'); await calm(p); await p.mouse.click(c[0], c[1] + 90); await calm(p); assert.match(await text(p, '#side'), /Remove this line/); await shot(p, 'line');
      // turned away it can be looked at straight again
      await p.mouse.move(v.x + 60, v.bottom - 60); await p.mouse.down({ button: 'left' }); await p.mouse.move(v.x + 160, v.bottom - 160, { steps: 5 }); await p.mouse.up(); await calm(p); await has(p, '#d-straight'); await press(p, '#d-straight'); await wait(600); await calm(p); assert.equal(await p.$('#d-straight'), null);
      const files = {}; for (const k of ['dxf', 'svg', 'pdf']) { files[k] = await take(b, p, `#d-save-${k}`); const t = path.join(o.tmp, `drawing.${k}`); fs.copyFileSync(files[k], t); files[k] = t; assert.ok(fs.statSync(t).size > 300, k); }
      assert.match(fs.readFileSync(files.dxf, 'latin1'), /SECTION/); assert.match(fs.readFileSync(files.svg, 'utf8'), /<svg/); assert.match(fs.readFileSync(files.pdf, 'latin1'), /^%PDF/);
      await press(p, '#go'); await calm(p); assert.match(await text(p, '#side'), /The whole part|Height/); await shot(p, 'pulled'); const is = await whole(p); await fine(p);
      for (const k of ['dxf', 'svg']) { await press(p, '#d-new'); await calm(p); await hand(p, files[k]); await shot(p, `from-${k}`); await fine(p); if (await p.$('#d-done')) { await press(p, '#go'); await calm(p); } assert.equal((await whole(p)).split(' × ').slice(0, 2).join(), is.split(' × ').slice(0, 2).join(), k); }
      return p;
    },
    async designfour(b, s) {   // the four rounded corners of a rectangle are chosen, each with a size of the same name: every one takes what is typed into its own field
      const p = await ready(b, s); await mode(p, 'middle'); await design(p); await press(p, '#d-tool-draw'); await calm(p); await wait(300); const v = await box(p, '#view'), c = [v.cx, v.cy + 40], [w, h] = [180, 110], corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
      await press(p, '#d-tool-rectangle'); await calm(p); await drag(p, [c[0] - w, c[1] + h], [c[0] + w, c[1] - h]); const round = await p.$$eval('.tools button', l => l.find(e => /^Round$/.test(e.innerText.trim())).id); await press(p, '#' + round); await calm(p); for (const [x, y] of corners) { await p.mouse.click(c[0] + x * w, c[1] + y * h); await calm(p); } await shot(p, 'rounded');
      // the middle of each round corner: the longest way a small curve goes is in there
      const arcs = await p.$$eval('#marks .cu:not(.halo)', l => l.map(e => { const r = e.getBoundingClientRect(), n = e.getTotalLength?.() ?? 0, q = n ? e.getPointAtLength(n / 2) : null, m = q && e.getScreenCTM(); return { w: r.width, h: r.height, at: q && [q.x * m.a + q.y * m.c + m.e, q.x * m.b + q.y * m.d + m.f] }; }).filter(a => a.at && a.w > 1 && a.h > 1 && a.w < 90 && a.h < 90).map(a => a.at)); assert.equal(arcs.length, 4, JSON.stringify(arcs));
      await press(p, '#d-tool-move'); await calm(p); for (const a of arcs) { await p.mouse.click(...a); await calm(p); } await shot(p, 'four');
      const fields = () => p.$$eval('#side .num input[id^=d-value-]', l => l.map(e => [e.id, e.value])), f = await fields(); console.log('  ' + JSON.stringify(f)); assert.equal(f.length, 4); assert.equal(new Set(f.map(x => x[0])).size, 4, 'each has a name of its own'); assert.deepEqual(await p.evaluate(() => [...document.querySelectorAll('[id]')].map(e => e.id).filter((id, i, l) => l.indexOf(id) !== i)), [], 'no name is there twice');
      for (const [i, [id]] of f.entries()) { await p.$eval(`[id="${id}"]`, e => { e.focus(); e.select(); }); await p.keyboard.type(String(4 + i)); await p.keyboard.press(i % 2 ? 'Tab' : 'Enter'); await calm(p); } assert.deepEqual((await fields()).map(x => parseFloat(x[1])), [4, 5, 6, 7]); return p;
    },
    async designfiles(b, s) {   // a model is opened here, changed, compared and put back; one of the plate comes here and returns to its place
      const p = await ready(b, s); await design(p); await hand(p, model('cube20.stl')); assert.match(await whole(p), /20 × 20 × 20 mm/); assert.match(await text(p, '#side'), /Opened model/); await fine(p);
      await use(p, 'hole', [0, -30]); await fine(p); await press(p, '#d-compare'); await calm(p); assert.match(await text(p, '#side'), /Taken away\s*[\d.]+ cm³/); await shot(p, 'compared'); await press(p, '#d-compare'); await calm(p);
      for (const [f, says] of [['nothing.step', /STEP/], ['a.zip', /ZIP/], ['words.txt', /cannot be opened/]]) { const t = path.join(o.tmp, f); fs.writeFileSync(t, 'x'); await (await p.$('#design-file')).uploadFile(t); await p.waitForFunction(r => new RegExp(r).test(document.querySelector('.notes')?.innerText ?? ''), { timeout: 20e3 }, says.source); for (const e of await p.$$('.note .square')) await e.click().catch(() => {}); }
      // a STEP file comes in through the page's own reader
      await press(p, '#d-new'); await calm(p); await hand(p, model('plate-small.step')); assert.match(await whole(p), /21 × 32 × 6 mm/); assert.equal(await p.evaluate(() => document.body.dataset.busy), ''); await press(p, '#d-new'); await calm(p); await hand(p, model('cube20.stl'));
      const torn = path.join(o.tmp, 'torn.dxf'); fs.writeFileSync(torn, 'this is no drawing'); await hand(p, torn); assert.ok(await p.$('.note.bad') || /drawing|line/i.test(await told(p) ?? ''), 'it is said'); assert.match(await whole(p), /20 × 20 × 20 mm/, 'and nothing is lost');
      // dropped onto the picture it comes in too
      await press(p, '#d-new'); await calm(p); await p.evaluate(async t => { const d = new DataTransfer(); d.items.add(new File([Uint8Array.from(atob(t), c => c.charCodeAt(0))], 'dropped.stl')); document.querySelector('#stage').dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: d })); }, fs.readFileSync(model('cube20.stl')).toString('base64')); await wait(500); await calm(p); assert.match(await whole(p), /20 × 20 × 20 mm/);
      await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); await give(p, model('testpart.stl')); const was = await parts(p); assert.equal(was.length, 2);
      if (await p.$eval('#part-1', e => e.getAttribute('aria-pressed') !== 'true')) { await press(p, '#part-1'); await idle(p); } await press(p, '#tool-edit'); await p.waitForFunction(() => document.body.dataset.tab === 'design', { timeout: 60e3 }); await calm(p); assert.match(await whole(p), /72 × 40 × 30 mm/); await shot(p, 'edit'); await use(p, 'hole', [0, 0]); await fine(p); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); assert.equal((await parts(p)).length, 2, 'it takes the place of the old one'); await slice(p); return p;
    },
    async designpro(b, s) {   // Pro is asked how a model is prepared, and not again when it said so; the other modes never
      const p = await ready(b, s); await mode(p, 'pro'); await design(p); const file = async f => { await (await p.$('#design-file')).uploadFile(model(f)); await wait(500); };
      await file('cube20.stl'); await has(p, '#d-ready-go'); assert.match(await text(p, '#dialog'), /cube20\.stl/); await press(p, 'label:has(#d-ready-steps)'); await has(p, '#d-ready-faces'); await press(p, 'label:has(#d-ready-unit-2)'); await press(p, 'label:has(#d-ready-remember)'); await wait(200); await shot(p, 'prepare'); await press(p, '#d-ready-go'); await wait(500); await calm(p); assert.match(await whole(p), /508 × 508 × 508 mm/, 'inches, as chosen'); await fine(p);
      await press(p, '#d-new'); await calm(p); await file('cube20.stl'); await calm(p); assert.equal(await p.$('dialog[open]'), null); assert.match(await whole(p), /508 × /); await press(p, '#d-ask-again'); await wait(200); await press(p, '#d-new'); await calm(p); await file('cube20.stl'); await has(p, '#d-ready-go'); await p.keyboard.press('Escape'); await wait(300); await calm(p); assert.equal(await p.$('dialog[open]'), null); assert.match(await text(p, '#d-title'), /New part/, 'not now');
      await mode(p, 'easy'); await file('cube20.stl'); await calm(p); assert.equal(await p.$('dialog[open]'), null); assert.match(await whole(p), /20 × 20 × 20 mm/); return p;
    },
    async designdied(b, s) {   // the engine stops while one designs: the page starts it again and asks before it opens the same design; one that was not open then comes back by itself
      const p = await ready(b, s); await mode(p, 'middle'); await design(p); await press(p, '#d-tool-cone'); await calm(p); const is = await whole(p); await wait(2500); const die = async () => { await p.workers().find(w => /\/worker\.js/.test(w.url())).evaluate(() => postMessage({ event: 'died', data: 'a test' })); await wait(500); await idle(p); };
      await die(); assert.equal(await p.evaluate(() => document.body.dataset.tab), 'prepare'); await design(p); await p.waitForFunction(() => /Your last design is not open/.test(document.querySelector('.notes')?.innerText), { timeout: 30e3 }); assert.match(await text(p, '#d-title'), /New part/); await shot(p, 'stopped'); await wait(2000); await press(p, '.note [data-do=d-again]'); await wait(300); await calm(p); assert.equal(await whole(p), is); await wait(2500);
      // and what is made from then on is kept too
      await press(p, '#d-step-1'); await calm(p); await type(p, 'height', '37'); const now = await whole(p); assert.notEqual(now, is); await wait(2500); await press(p, '#tab-prepare'); await idle(p); await die(); await design(p); await calm(p); assert.equal(await whole(p), now); assert.doesNotMatch(await notes(p) ?? '', /last design/); return p;
    },
    async designkept(b, s) {   // closed and opened again: the design is there, with its steps, its letters and how far the lessons are; also without a network
      let p = await ready(b, s); await mode(p, 'middle'); await design(p); await press(p, '#d-tool-text'); await calm(p); await p.waitForFunction(() => document.querySelector('#d-value-text') && !document.querySelector('.told[aria-busy]'), { timeout: 60e3 }); await calm(p); await p.$eval('#d-value-text', e => { e.focus(); e.select(); }); await p.keyboard.type('Hallo'); await p.keyboard.press('Enter'); await calm(p); const is = await whole(p); await shot(p, 'letters');
      await wait(2500); await p.waitForFunction(() => document.querySelector('#say') !== null); await p.goto(s.url, { waitUntil: 'load' }); await idle(p); await design(p); await p.waitForFunction(() => !document.querySelector('.told[aria-busy]'), { timeout: 60e3 }); await calm(p); assert.equal(await whole(p), is); assert.equal((await names(p)).length, 1);
      await wait(3000); s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await idle(p); await design(p); await wait(1500); await calm(p); assert.equal(await whole(p), is, 'without a network too'); s.down = false; return p;
    },
    async designpaper(b, s) {   // on paper: the sheet, its choices, a size by touch, both files
      const p = await ready(b, s); await mode(p, 'middle'); await design(p); await press(p, '#d-tool-box'); await calm(p); await type(p, 'width', '60'); await press(p, '#d-paper'); await calm(p); await has(p, '#sheet path'); await shot(p, 'paper'); assert.match(await p.$eval('#sheet', e => e.textContent), /60/);
      await press(p, 'label:has(#d-paper-paper-a3)'); await calm(p); await p.waitForFunction(() => document.querySelector('#sheet').getAttribute('width') === '420', { timeout: 20e3 }); await press(p, 'label:has(#d-paper-third-on)'); await calm(p); await press(p, '.switch:has(#d-paper-slanted)'); await calm(p);
      const pdf = await take(b, p, '#go'); assert.match(fs.readFileSync(pdf, 'latin1'), /^%PDF/); const dxf = await take(b, p, '#d-save-dxf'); assert.match(fs.readFileSync(dxf, 'latin1'), /SECTION/);
      const r = await box(p, '#sheet'); await press(p, '#d-closer'); const n = await box(p, '#sheet'); assert.ok(n.w > r.w * 1.4); await press(p, '#d-fit'); assert.ok(Math.abs((await box(p, '#sheet')).w - r.w) < 2); await p.keyboard.press('Escape'); await calm(p); assert.equal(await p.$('#sheet'), null); assert.match(await whole(p), /60 × /); return p;
    },
    async designinches(b, s) {   // inches: shown and read, and the switch goes back and forth without a step
      const p = await ready(b, s); await design(p); await press(p, '#d-tool-box'); await calm(p); await press(p, 'label:has(#unit-in)'); await calm(p); await p.waitForFunction(() => / in$/.test(document.querySelector('#d-whole')?.innerText), { timeout: 20e3 }); await type(p, 'width', '1 1/2'); assert.match(await whole(p), /^1\.5 × /); await shot(p, 'inches'); await press(p, 'label:has(#unit-mm)'); await calm(p); await p.waitForFunction(() => / mm$/.test(document.querySelector('#d-whole')?.innerText), { timeout: 20e3 }); assert.match(await whole(p), /^38\.1 × /); await press(p, '#d-undo'); await calm(p); assert.match(await whole(p), /^20 × /); return p;
    },
    async designphone(b, s) {   // by finger, upright on small phones: tools, sheet, a size over the picture, the arrow, a drawing, a lesson, and onto the plate
      let p = (await b.pages())[0]; await p.setUserAgent('Mozilla/5.0 (Linux; Android 16; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Mobile Safari/537.36');
      for (const [w, h] of o.sizes ? JSON.parse(o.sizes) : [[360, 640], [390, 844], [844, 390], [640, 360]]) {
        await p.setViewport({ width: w, height: h, hasTouch: true, isMobile: true, deviceScaleFactor: 2 }); const n = `phone-${w}`, lying = w > h; if (p.log) { await p.evaluate(() => localStorage.clear()); await p.evaluate(async () => { for (const k of await caches.keys()) if (/design/.test(k)) await caches.delete(k); }); await p.goto(s.url, { waitUntil: 'load' }); await has(p, 'dialog[open] #query'); await printer(p, 'a1', 'Bambu Lab A1'); } else p = await ready(b, s);
        const rest = async () => { await wait(150); for (let was = '', same = 0; same < 4;) { const now = await p.evaluate(() => ['#stage', '#side', '#guide'].map(q => { const r = document.querySelector(q).getBoundingClientRect(); return `${r.y},${r.height}`; }).join()); same = now === was ? same + 1 : 0; was = now; await wait(70); } await calm(p); };
        const tapOn = async q => { const r = await box(p, q); await p.touchscreen.tap(r.cx, r.cy); await rest(); };
        /// everything that can be pressed is large enough, inside of the screen, and no text is cut
        const roomy = async what => { const bad = await p.evaluate(() => { const l = []; for (const e of document.querySelectorAll('#over button, #marks button, #guide button, #foot button, #side button, #side label.seg label, #d-keys input')) { const r = e.getBoundingClientRect(), st = getComputedStyle(e); if (!r.width || st.visibility === 'hidden' || e.closest('#side') && document.body.dataset.sheet === '0' && document.body.dataset.phone === 'upright') continue; const tall = e.classList.contains('tag') ? r.height + 8 : r.height; if (tall < 36 || r.width < 36) l.push(`${e.id} is ${r.width.toFixed(0)} x ${r.height.toFixed(0)}`); if (!e.closest('.tools') && (r.left < -1 || r.right > innerWidth + 1)) l.push(`${e.id} is outside`); if (e.scrollWidth > e.clientWidth + 1 && !e.matches('.lies, .tag')) l.push(`${e.id} is cut`); } if (document.documentElement.scrollWidth > innerWidth) l.push('the page is too wide'); return l; }); assert.deepEqual(bad, [], `${what} at ${w} x ${h}`); };
        await tapOn(lying ? '#tab-design' : '#foot-design'); await rest(); assert.match(await text(p, '#info') ?? await text(p, '#side'), /New part/); await shot(p, `${n}-empty`); await roomy('empty');
        await press(p, '#d-tool-box'); await rest(); await shot(p, `${n}-box`); await roomy('a box'); const v = await box(p, '#view'); assert.ok(v.h > h * (lying ? .5 : .6), `the picture has ${v.h} of ${h}`);
        // the arrow on top, with a finger; beside the part one finger turns the view
        const tip = () => p.evaluate(() => [...document.querySelectorAll('#marks path.pull:not(.halo)')].map(e => { const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }).sort((a, b) => a[1] - b[1])[0]);
        const slide = async (a, b) => { await p.touchscreen.touchStart(...a); await wait(300); for (let i = 1; i <= 8; i++) { await p.touchscreen.touchMove(a[0] + (b[0] - a[0]) * i / 8, a[1] + (b[1] - a[1]) * i / 8); await wait(40); } await p.touchscreen.touchEnd(); await rest(); };
        const t = await tip(); await slide(t, [t[0], t[1] - 40]); await press(p, lying ? '#d-title' : '#info'); await rest(); if (!lying && await p.evaluate(() => document.body.dataset.sheet) === '0') { await tapOn('#info'); } const high = Number(await value(p, 'height')); assert.ok(high > 21, `${high}`); await shot(p, `${n}-sheet`); await roomy('the sheet'); if (!lying) { await tapOn('#info'); assert.equal(await p.evaluate(() => document.body.dataset.sheet), '0'); }
        const all = () => p.$$eval('#marks path.pull:not(.halo)', l => l.map(e => e.getAttribute('d')).join()), before = await all(); await slide([v.x + 30, v.bottom - 110], [v.x + 110, v.bottom - 110]); assert.notEqual(await all(), before, 'one finger turns it');
        // a size over the picture
        const q = await p.evaluate(() => [...document.querySelectorAll('#marks .tag')].map(e => `#${e.id}`)[0]); await tapOn(q); await has(p, '#d-key'); await shot(p, `${n}-keys`); await roomy('the keys'); await p.keyboard.type('33'); await tapOn('#d-key-set'); assert.equal(await p.$('#d-keys'), null); assert.match(await p.$eval('#d-whole', e => e.textContent), /33/);
        // a drawing: a rectangle with one finger
        await press(p, '#d-tool-draw'); await rest(); assert.match(await told(p), /Touch the flat face/); await shot(p, `${n}-asks`); { const f = await box(p, '#view'), t = await box(p, '#over .tools'); await p.touchscreen.tap(f.x + 40, t.y - 30); await rest(); } await press(p, '#d-tool-rectangle'); await rest(); const c = await box(p, '#view'); await slide([c.cx - 70, c.cy + 50], [c.cx + 70, c.cy - 40]); await shot(p, `${n}-drawing`); await roomy('a drawing'); assert.ok(await p.$$eval('#marks .cu:not(.halo)', l => l.length) >= 4); await press(p, lying ? '#go' : '#go2'); await rest(); await fine(p);
        // a lesson has its card below the picture, and the tool it speaks of is in sight
        await press(p, '#d-new'); await rest(); await press(p, '#d-lesson-jar'); await has(p, '#d-next'); await rest(); if (!lying && await p.evaluate(() => document.body.dataset.sheet) !== '0') await tapOn('#info'); await press(p, '#d-next'); await rest(); await shot(p, `${n}-lesson`); await roomy('a lesson'); const m = await p.$eval('.marked', e => { const r = e.getBoundingClientRect(); return [e.id, r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight]; }); assert.ok(m[1], `${m[0]} is in sight`); await press(p, '#guide-close'); await rest(); assert.equal(await p.$('#d-next'), null);
        await press(p, '#d-tool-cylinder'); await rest(); await press(p, lying ? '#go' : '#go2'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); await shot(p, `${n}-plate`); assert.equal((await parts(p)).length, 1);
      }
      return p;
    },
    async designboth(b, s) {   // run by design.sh: projects of the program for Linux are opened here as designs, and two that are made here are saved for it
      const dir = o.designs; if (!dir || dir === true) { console.log('  nothing to compare with: design.sh starts this one'); return ready(b, s); }
      await spy(b);
      const p = await ready(b, s), now = async () => { await calm(p); await p.waitForFunction(() => window.said?.settled, { timeout: 60e3 }); return p.evaluate(() => ({ volume: said.volume, steps: said.steps.map(x => x.name), notes: said.steps.filter(x => x.note).length, parts: said.parts })); };
      const toPlate = async () => { await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'prepare', { timeout: 60e3 }); await idle(p); };
      const clean = async () => { await press(p, '#tab-prepare'); await idle(p); for (let n = (await parts(p)).length; n; n--) { await press(p, '#part-del-0'); await idle(p); } };
      for (const f of fs.readdirSync(dir).filter(f => /^linux_.*\.3mf$/.test(f))) {
        const want = JSON.parse(fs.readFileSync(path.join(dir, f.replace('.3mf', '.json')))); await clean(); await give(p, path.join(dir, f)); await idle(p); if (await p.$eval('#part-0', e => e.getAttribute('aria-pressed') !== 'true')) { await press(p, '#part-0'); await idle(p); }
        await press(p, '#tool-edit'); await p.waitForFunction(() => document.body.dataset.tab === 'design', { timeout: 60e3 }); await wait(500); await p.waitForFunction(() => !document.querySelector('.told[aria-busy]'), { timeout: 60e3 }); const is = await now(); await shot(p, f.replace('.3mf', '')); await fine(p);
        console.log(`  ${f}: ${want.volume} on Linux, ${is.volume} here, ${is.steps.length} steps`); assert.deepEqual(is.steps, want.steps.map(x => x.name)); assert.equal(is.notes, 0); assert.ok(Math.abs(is.volume - want.volume) <= 1e-9 * want.volume, `${f}: ${is.volume} against ${want.volume}`); assert.equal(is.parts, want.parts);
      }
      const make = { box: async () => { await press(p, '#d-tool-box'); await calm(p); await type(p, 'width', '60'); await onTop(p, 'hollow'); }, letters: async () => { await press(p, '#d-tool-text'); await p.waitForFunction(() => document.querySelector('#d-value-text') && !document.querySelector('.told[aria-busy]'), { timeout: 60e3 }); await calm(p); } };
      for (const [n, f] of Object.entries(make)) { await clean(); await press(p, '#tab-design'); await calm(p); if (await p.$('#d-new')) { await press(p, '#d-new'); await calm(p); } await f(); await wait(400); const is = await now(); fs.writeFileSync(path.join(dir, `page_${n}.json`), JSON.stringify(is)); await toPlate(); await slice(p); fs.copyFileSync(await take(b, p, '#save-project'), path.join(dir, `page_${n}.3mf`)); console.log(`  ${n}: ${is.volume}, ${is.steps}`); }
      return p;
    },
    async designslow(b, s) {   // a school computer: all of the browser stands still three quarters of the time (slow.py). The longest work, and whether the page answers meanwhile
      await spy(b); const p = await ready(b, s), rate = o.rate ?? '4', list = execFileSync('ps', ['-eo', 'pid,ppid,args']).toString().split('\n').map(l => l.trim().match(/^(\d+)\s+(\d+)\s+(.*)$/)).filter(Boolean), mine = new Set([b.process().pid]); for (let n = -1; n !== mine.size;) { n = mine.size; for (const [, a, c] of list) if (mine.has(Number(c))) mine.add(Number(a)); }
      const pids = list.filter(([, a, , c]) => mine.has(Number(a)) && /--type=(renderer|gpu-process)/.test(c)).map(l => l[1]); let brake; const slow = () => { brake = spawn('python3', [path.join(import.meta.dirname, 'slow.py'), rate, ...pids]); };
      // the longest pause between two pictures of the page, while the engine works
      const watch = () => p.evaluate(() => { window.gaps = []; window.beats = []; let beat = performance.now(); window.pulse = setInterval(() => { const t = performance.now(); beats.push(t - beat); beat = t; }, 20); let was = performance.now(); const next = () => { const t = performance.now(); if (t - was > 400) console.log(`${Math.round(t - was)} ms without a picture: ${document.querySelector('.told')?.innerText ?? ''} ${document.querySelector('.said h2')?.innerText ?? ''}`); gaps.push(t - was); was = t; window.frame = requestAnimationFrame(next); }; next(); }), seen = () => p.evaluate(() => { cancelAnimationFrame(frame); clearInterval(pulse); const l = window.gaps.slice(1).sort((a, b) => a - b); return `the page: ${l.length} pictures, usually ${Math.round(l[l.length >> 1])} ms apart, at most ${Math.round(l.at(-1))}; it answers after ${Math.round(Math.max(...beats))} ms at most`; });
      const timed = async (what, f) => { await watch(); const t = Date.now(); await f(); console.log(`  ${what}: ${((Date.now() - t) / 1000).toFixed(1)} s; ${await seen()}`); };
      const still = () => p.waitForFunction(() => document.querySelector('#d-title') && !document.querySelector('.told[aria-busy]') && !document.querySelector('#go')?.disabled, { timeout: 300e3, polling: 30 });
      const bring = async (f = o.slowmodel ?? 'testpart.stl') => { await (await p.$('#design-file')).uploadFile(model(f)); await p.waitForFunction(() => /Opened model/.test(document.querySelector('#side').innerText), { timeout: 300e3, polling: 30 }); await still(); };
      const facts = async () => (await p.$eval('#side dl', e => e.textContent)).replace(/\s+/g, ' '), rounded = async () => { if (!await p.$('#d-edge')) return false; await calm(p); if (await p.evaluate(() => said.steps.at(-1).note === null)) return true; await press(p, '#d-undo'); await calm(p); return false; };
      try {
        // where an edge is: looked for before it gets slow
        await design(p); await bring(); await calm(p); const v = await box(p, '#view'); let spot; for (let y = -200; y <= 260 && !spot; y += 14) for (let x = -260; x <= 260 && !spot; x += 26) { if (!await p.$('#d-cancel')) { await press(p, '#d-tool-round'); await p.waitForSelector('#d-cancel'); } await p.mouse.click(v.cx + x, v.cy + y); await wait(70); if (await rounded()) spot = [v.cx + x, v.cy + y]; } assert.ok(spot, 'an edge'); await calm(p); console.log('  ' + await facts()); await press(p, '#d-undo'); await calm(p); console.log('  ' + await facts());
        await press(p, '#d-new'); await calm(p); slow();
        await timed('the lesson with the longest work, all steps one after the other', async () => { await press(p, '#d-lesson-name-on-model'); await has(p, '#d-next'); for (let n = 0; n < 30 && await p.$('#d-next'); n++) { const at = await text(p, '#guide .at small'); await press(p, '#d-next'); await p.waitForFunction(was => document.querySelector('#guide .at small')?.innerText !== was, { timeout: 200e3, polling: 30 }, at); } });
        await calm(p); await timed('a large downloaded model comes in (3DBenchy, 225,000 triangles)', () => bring('3DBenchy.stl')); await calm(p); await press(p, '#d-new'); await calm(p); await timed('a downloaded model comes in', () => bring()); await calm(p); await press(p, '#d-tool-round'); await p.waitForSelector('#d-cancel');
        await timed('an edge of it is rounded', async () => { await p.mouse.click(...spot); await p.waitForFunction(() => said.kind === 'round' && said.settled && said.drawn === said.scene, { timeout: 200e3, polling: 30 }); }); await calm(p); console.log('  ' + await facts()); await shot(p, 'slow');
        await timed('turning it for two seconds', async () => { await p.mouse.move(v.x + 60, v.bottom - 60); await p.mouse.down(); for (let i = 0; i < 40; i++) { await p.mouse.move(v.x + 60 + i * 5, v.bottom - 60 - i); await wait(45); } await p.mouse.up(); });
      } finally { brake?.kill(); } console.log(p.log.filter(l => /without a picture/.test(l)).map(l => '  ' + l).join('\n')); return p;
    },
    async designlessons(b, s) {   // each lesson, step by step: it has its card, marks what can be seen, and goes on when it is asked to; the design from before comes back
      const p = await ready(b, s); await design(p); await press(p, '#d-tool-cone'); await calm(p); const mine = await whole(p); await press(p, '#d-new'); await calm(p); await press(p, '#d-tool-box'); await calm(p); await press(p, '#d-undo'); await calm(p);
      const ids = await p.$$eval('.lessons button', l => l.map(e => e.id.slice(9))); assert.ok(ids.length >= 16, ids.join()); let steps = 0; const blind = [];
      for (const id of ids) {
        await press(p, `#d-lesson-${id}`); await has(p, '#d-next'); await calm(p);
        for (let n = 0; n < 30 && await p.$('#d-next'); n++) {
          const at = await text(p, '#guide .at small'); steps++; if (!await p.$('.marked')) blind.push(`${id} ${at}: ${await text(p, '.said h2')}`);
          if (n === 2) await shot(p, `lesson-${id}`); await press(p, '#d-next'); await p.waitForFunction(was => document.querySelector('#guide .at small')?.innerText !== was, { timeout: 60e3 }, at); await calm(p); await fine(p);
        }
        assert.equal(await p.$('#d-next'), null, id); await has(p, `#d-lesson-${id}`); assert.match(await text(p, `#d-lesson-${id}`), /Done/, id);
      }
      console.log(`  ${ids.length} lessons, ${steps} steps; without a mark: ${blind.join(' | ')}`); assert.ok(blind.length < 14, 'most steps point at something'); return p;
    },
  };
  // with the graphics card of this computer instead of drawing with the processor
  if (o.gpu) T.designslow.browser = { args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] };
  return T;
};
