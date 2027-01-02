// The tests of "Colors" on the page. Run by page.mjs. How a part is cut and what the changes cost is tested in toolpaths (sections.rs, changes.rs) and in
// core/tests/scripts/colors_sections.steps, the words in lookkit/src/colors.rs: here that a touch colors what it touches, and that one step is one step.
import { browser, open, has, idle, text, press, printer, give, o } from './drive.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms)), file = f => path.join(import.meta.dirname, '../../core/tests/files', f);
const settle = async p => { await wait(150); await idle(p); };
const ready = p => p.waitForFunction(() => document.querySelector('#colors-list') && !document.querySelector('#colors-list').disabled, { timeout: 60e3 });
const cost = async p => ((await text(p, '.cost-of')) ?? '').replace(/\s+/g, ' ');
const middle = p => p.evaluate(() => { const r = document.querySelector('#view').getBoundingClientRect(), side = document.querySelector('#side').getBoundingClientRect(), left = document.body.dataset.phone ? r.x : Math.max(r.x, side.right); return [(left + r.right) / 2, r.y + r.height * (document.body.dataset.phone ? 0.28 : 0.5)]; });
const quiet = p => assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);

export default () => ({
  async sections(b, s) {
    const p = await open(b, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k2 plus', 'Creality K2 Plus'); await give(p, o.models + '/cube20.stl'); await idle(p); await press(p, '#colors'); await ready(p); await settle(p);
    assert.equal(await p.$$eval('.chips-of label', l => l.length), 2, 'a second filament came with it'); assert.match(await cost(p), /^(One color|No changes) Nothing is thrown away/);
    // the mouse over it: it lights up; a click colors it
    const [x, y] = await middle(p); await p.mouse.move(x, y); await wait(400); await p.screenshot({ path: `${o.shots}/colors-over.png` }); await p.mouse.click(x, y); await settle(p); await p.waitForFunction(() => /About \d+ changes/.test(document.querySelector('.cost-of').innerText)); await p.screenshot({ path: `${o.shots}/colors-touched.png` }); const dot = async () => { const c = await p.$('#view'), r = await c.boundingBox(), png = await p.screenshot({ clip: { x: x - 2, y: y - 2, width: 4, height: 4 }, encoding: 'base64' }); return p.evaluate(async t => { const i = new Image(); i.src = 'data:image/png;base64,' + t; await i.decode(); const k = document.createElement('canvas'); k.width = k.height = 4; const g = k.getContext('2d'); g.drawImage(i, 0, 0); return [...g.getImageData(1, 1, 1, 1).data].slice(0, 3); }, png); };
    await p.mouse.move(5, y); let seen; for (let n = 0; n < 50 && Math.max(...seen = await dot()) >= 60; n++) await wait(200); assert.ok(Math.max(...seen) < 60, 'the side under the mouse took the color: ' + seen);
    assert.match(await text(p, '.tip-of'), /look like it/); await press(p, '#colors-undo'); await settle(p); assert.match(await cost(p), /Nothing is thrown away/);
    // the list: two of them and all that look alike
    await press(p, '#colors-list'); await has(p, '.secs .sec'); assert.match(await text(p, '.count-of'), /6 sections/); assert.match(await text(p, '.secs'), /Flat, 20 × 20 mm/); await press(p, 'label:has(#sec-0)'); await settle(p); await press(p, '#colors-alike'); await settle(p); assert.match(await text(p, '#colors-go'), /Color \d sections/); await p.screenshot({ path: `${o.shots}/colors-list.png` }); await press(p, '#colors-go'); await settle(p); await press(p, '#colors-back'); await settle(p); assert.match(await cost(p), /About \d+ changes/);
    await press(p, '#colors-clear'); await settle(p); assert.match(await cost(p), /Nothing is thrown away/);
    // the angle of the edges: while the slider moves the section of the finger stays lit, and the words follow; the panel is not drawn anew under the finger
    const slide = async (v, end) => { await p.$eval('#colors-angle', (e, v, end) => { window.slider = e; e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); if (end) e.dispatchEvent(new Event('change', { bubbles: true })); }, v, end); await wait(300); await idle(p); };
    await p.mouse.move(x, y); await wait(300); await slide('70', false); assert.equal(await text(p, '#colors-angle-said'), '70°'); assert.match(await text(p, '#colors-here'), /bends by more than 70°\.\s*Lit now: Flat, 20 × 20 mm/); assert.ok(await p.evaluate(() => window.slider.isConnected), 'the slider is still the same one'); await slide('5', true); assert.equal(await p.$eval('#colors-angle', e => e.value), '5'); await slide('30', true);
    // from a height up: one change; the slice has one too
    await press(p, 'label:has(> #colors-way-height)'); await p.$eval('#colors-from', e => { e.value = '10'; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }); await settle(p); await press(p, '#colors-height'); await settle(p); assert.match(await cost(p), /^1 change /); await press(p, '#colors-done'); await settle(p); assert.ok(!await p.$('.chips-of')); await has(p, '#use'); quiet(p); return p;
  },
  async sectionsboat(b, s) {   // a real part: smaller angles cut finer, and quickly moved only the last one counts
    const p = await open(b, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k2 plus', 'Creality K2 Plus'); await give(p, o.models + '/3DBenchy.stl'); await idle(p); await press(p, '#colors'); await ready(p); await settle(p); const count = async was => { await press(p, '#colors-list'); await has(p, '.count-of'); /* the cut comes when it is done, the list is there before */ await p.waitForFunction(was => +document.querySelector('.count-of').innerText.match(/\d+/)?.[0] !== was, { timeout: 60e3 }, was ?? 0); const n = +(await text(p, '.count-of')).match(/\d+/)[0]; await press(p, '#colors-back'); await settle(p); return n; };
    const n30 = await count(), t = Date.now(); for (let v = 30; v >= 10; v -= 1) await p.$eval('#colors-angle', (e, v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); }, String(v)); await p.$eval('#colors-angle', e => e.dispatchEvent(new Event('change', { bubbles: true }))); await p.waitForFunction(() => document.querySelector('#colors-angle-said')?.innerText === '10°', { timeout: 20e3 }); await idle(p); await wait(400); await idle(p); console.log(`  21 angles in ${Date.now() - t} ms`); const n10 = await count(n30); console.log(`  the boat: ${n30} sections at 30°, ${n10} at 10°`); assert.ok(n10 > n30);
    const [x, y] = await middle(p); await p.mouse.click(x, y); await p.waitForFunction(() => /changes/.test(document.querySelector('.cost-of').innerText), { timeout: 60e3 }); await settle(p); await p.screenshot({ path: `${o.shots}/colors-boat.png` }); await press(p, '#colors-done'); await settle(p); quiet(p); return p;
  },
  async sectionsletters(b, s) {   // a word is laid into the side that is clicked, and goes again in one step; without a word it says what is missing
    const p = await open(b, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k2 plus', 'Creality K2 Plus'); await give(p, o.models + '/cube20.stl'); await idle(p); await press(p, '#colors'); await ready(p); await settle(p); if (!await p.$('#colors-way-letters')) { console.log('  Letters is switched off (lookkit/src/colors.rs)'); return p; } await press(p, 'label:has(> #colors-way-letters)'); await has(p, '#colors-word');
    const [x, y] = await middle(p); await p.mouse.click(x, y); await p.waitForFunction(() => /Type a word first/.test(document.body.innerText), { timeout: 20e3 }); await settle(p); assert.match(await cost(p), /Nothing is thrown away/);
    await p.type('#colors-word', 'Ab 7'); await p.$eval('#colors-size', e => { e.value = '6'; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }); await settle(p); assert.equal(await p.$eval('#colors-word', e => e.value), 'Ab 7'); assert.match(await text(p, '#colors-size-said'), /^6/);
    await p.mouse.click(x, y); await settle(p); await p.waitForFunction(() => /changes?/.test(document.querySelector('.cost-of').innerText)); await p.screenshot({ path: `${o.shots}/colors-letters.png` }); assert.equal(await p.$eval('#colors-clear', e => e.disabled), false); await press(p, '#colors-undo'); await settle(p); assert.match(await cost(p), /Nothing is thrown away/);
    await p.mouse.click(x, y); await settle(p); await press(p, '#colors-clear'); await settle(p); assert.match(await cost(p), /Nothing is thrown away/); assert.equal(await p.$eval('#colors-clear', e => e.disabled), true); await press(p, '#colors-done'); await settle(p); quiet(p); return p;
  },
  async sectionslow(b, s) {   // in a low window and on a phone: the panel opens at its top, and in the list both buttons are in sight and nothing lies over them
    const free = (p, q) => p.evaluate(q => { const e = document.querySelector(q), r = e.getBoundingClientRect(), on = document.elementFromPoint((r.left + r.right) / 2, (r.top + r.bottom) / 2); return r.top >= 0 && r.bottom <= innerHeight && !!on && (e === on || e.contains(on)); }, q);
    for (const [width, height, touch] of [[1024, 640, false], [390, 844, true]]) { const at = await browser({ width, height, touch });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k2 plus', 'Creality K2 Plus'); await give(p, o.models + '/3DBenchy.stl'); await idle(p); await press(p, '#colors'); await ready(p); await settle(p); await p.screenshot({ path: `${o.shots}/colors-low-${width}.png` });
        for (const q of ['#colors-done', '#colors-slot-2 + *, label:has(> #colors-slot-2)', 'label:has(> #colors-way-section)']) assert.ok(await free(p, q), `${width}: ${q} is in sight when it opens`);
        await press(p, '#colors-list'); await has(p, '.secs .sec'); await settle(p); for (const q of ['#colors-back', '#colors-go']) assert.ok(await free(p, q), `${width}: ${q} is in sight`); await press(p, 'label:has(#sec-0)'); await settle(p); await p.screenshot({ path: `${o.shots}/colors-low-${width}-list.png` });
        await press(p, '#colors-go'); await settle(p); await press(p, '#colors-back'); await p.waitForFunction(() => /change/.test(document.querySelector('.cost-of').innerText), { timeout: 60e3 }); quiet(p);
      } finally { await at.close(); } }
    const last = await open(b, s.url); await has(last, 'dialog[open] #query'); return last;
  },
  async sectionsphone(b, s) {
    const at = await browser({ language: 'en-US', width: 390, height: 844, touch: true });
    try {
      const p = await open(at, s.url); await p.setViewport({ width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true }); await has(p, 'dialog[open] #query'); await printer(p, 'k2 plus', 'Creality K2 Plus'); await give(p, file('hanger.stl')); await idle(p); await press(p, '#colors'); await ready(p); await settle(p);
      const wide = () => p.evaluate(() => { const r = document.querySelector('#side').getBoundingClientRect(); return [...document.querySelectorAll('#side *')].filter(e => e.getBoundingClientRect().width > 0 && e.getBoundingClientRect().right > r.right + 1).map(e => `${e.tagName} ${e.id} ${e.className}`).slice(0, 5); }); assert.deepEqual(await wide(), []); await p.screenshot({ path: `${o.shots}/colors-phone.png` });
      await press(p, '#colors-list'); await has(p, '.secs .sec'); assert.deepEqual(await wide(), []); await p.screenshot({ path: `${o.shots}/colors-phone-list.png` }); quiet(p);
    } finally { await at.close(); }
    const last = await open(b, s.url); await has(last, 'dialog[open] #query'); return last;
  },
});
