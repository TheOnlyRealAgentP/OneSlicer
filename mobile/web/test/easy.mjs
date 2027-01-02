// The tests of what Easy has beside quality and strength: what the part is for, everything fits, the fold, ready by, back by name.
// Run by page.mjs. The rules are tested in lookkit/src (purpose.rs, ready.rs, more.rs, by.rs) and core/tests/scripts/put_right.steps: here that each
// button does on the page what it says.
import { browser, open, has, idle, text, press, printer, give, o, soon } from './drive.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms)), file = f => path.join(import.meta.dirname, '../../core/tests/files', f);
const settle = async p => { await wait(150); await idle(p); };
const box = async p => ((await text(p, '.ready-of')) ?? '').replace(/\s+/g, ' ').trim();
const put = async (p, what) => { await p.waitForFunction(w => [...document.querySelectorAll('.ready-of button')].some(b => b.innerText.trim() === w), {}, what); await p.evaluate(w => [...document.querySelectorAll('.ready-of button')].find(b => b.innerText.trim() === w).click(), what); await settle(p); };
const until = (p, re) => p.waitForFunction(re => new RegExp(re).test((document.querySelector('.ready-of')?.innerText ?? '').replace(/\s+/g, ' ')), { timeout: 60e3 }, re.source);
const take = async (p, id) => { await press(p, '#use'); await has(p, 'dialog[open] .use-cards'); await press(p, `.card:has(#use-${id})`); await wait(80); };
const quiet = p => assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
const begin = async (b, s, f, id = ['k1c', 'Creality K1C']) => { const p = await open(b, s.url); await p.setViewport({ width: 1366, height: 900 });   /* in a lower window Easy says less, see easylow */ await has(p, 'dialog[open] #query'); await printer(p, ...id); if (f) { await give(p, f); await idle(p); } return p; };
const parts = p => p.$$eval('.parts li', l => l.map(e => e.innerText.replace(/\s+/g, ' ').trim()));
const kept = (p, k) => p.evaluate(k => JSON.parse(localStorage.getItem(Object.keys(localStorage).find(x => x.includes('choice'))) ?? '{}')[k], k);

export default ({ slice, model }) => ({
  async easyfits(b, s) {   // an arm in the air: another way up, supports, and back by name; too tall: two halves with pins
    const p = await begin(b, s, file('hanger.stl')); await until(p, /Lay it on its side/); assert.match(await box(p), /Part of it hangs in the air From 75 mm up there is nothing under 17 cm² of it\./); assert.equal(await p.$('.note'), null, 'said once, not over the picture as well'); await p.screenshot({ path: `${o.shots}/easy-hangs.png` });
    await put(p, 'Lay it on its side'); await until(p, /Everything fits Flat on the plate, nothing hangs, closed model/); assert.match((await parts(p))[0], /80 × 65 × 30 mm/); assert.match(await text(p, '#easy-back'), /Back: Turn it/);
    await press(p, '#easy-back'); await settle(p); await until(p, /Part of it hangs/); assert.match((await parts(p))[0], /30 × 65 × 80 mm/); assert.equal(await p.$('#easy-back'), null);
    await put(p, 'Turn on supports'); assert.ok(await p.$eval('#supports', e => e.checked)); await until(p, /Nothing hangs in the air then, and it needs no supports/); await put(p, 'Leave it'); assert.match(await box(p), /Everything fits Flat on the plate, supports where it hangs/); await press(p, '#easy-back'); await settle(p); assert.ok(!await p.$eval('#supports', e => e.checked));
    await press(p, '#part-del-0'); await settle(p); await give(p, file('tall_bar.stl')); await until(p, /150 mm too tall for the Creality K1C It is 400 mm high, the printer prints up to 250 mm\./); await put(p, 'Cut it in two, with pins'); assert.equal((await parts(p)).length, 2); await until(p, /Everything fits/); await slice(p); await p.screenshot({ path: `${o.shots}/easy-halves.png` });
    await press(p, '#tab-prepare'); await press(p, '#easy-back'); await settle(p); assert.equal((await parts(p)).length, 1); await until(p, /too tall/); await put(p, 'Make it 62 %'); await until(p, /Everything fits/); quiet(p); return p;
  },
  async easylow(b, s) {   // a small Chromebook: quality is seen without scrolling; what is set at the printer stands in one line, can be opened, and stays open
    const p = await begin(b, s, model('cube20.stl')), size = async (width, height) => { await p.setViewport({ width, height }); await wait(300); await settle(p); await p.$eval('#side', e => { e.scrollTop = 0; }); }, seen = q => p.$eval(q, e => e.getClientRects().length > 0), end = q => p.$eval(q, e => Math.ceil(e.getBoundingClientRect().bottom));
    await until(p, /Everything fits/); for (const [w, h] of [[1024, 640], [1280, 720], [1366, 768]]) { await size(w, h); const at = await end('#side .cards'); assert.ok(at <= h, `${w}x${h}: quality ends at ${at}`); assert.match(await text(p, '#printer'), /Creality K1C\s+Nozzle 0\.4, .*Plate/); assert.equal(await seen('#nozzle'), false); } await size(1024, 640); await p.screenshot({ path: `${o.shots}/easy-low.png` });
    // opened: nozzle, plate type and filament unit are there and do what they did; and it is still open on the next visit
    await press(p, '#printer-fold'); await settle(p); assert.ok(await seen('#nozzle') && await seen('#bed') && await seen('#unit')); const other = await p.$eval('#bed', e => [...e.options].find(x => !x.selected).text); await p.select('#bed', await p.$eval('#bed', e => [...e.options].find(x => !x.selected).value)); await settle(p);
    await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await settle(p); assert.ok(await seen('#nozzle')); await press(p, '#printer-fold'); await settle(p); assert.equal(await seen('#nozzle'), false); assert.ok((await text(p, '#printer')).includes(other), `it says ${other}`);
    // the small buttons beside the headings
    await press(p, '#slot-add'); await settle(p); assert.equal(await p.$$eval('#side .mat', l => l.length), 2); await press(p, '#slot-del-1, #mat-del-1'); await settle(p);
    // in a high window all is there, folded or not
    await size(1366, 900); assert.ok(await seen('#nozzle') && await seen('#unit') && !await seen('#printer-fold')); quiet(p); return p;
  },
  async easytall(b, s) {   // what keeps a part from being printed is read without scrolling, with its button, before and after Slice: on a small Chromebook and on a phone
    const p = await begin(b, s, file('tall_bar.stl'));
    const seen = async where => { const r = await p.evaluate(() => { const n = document.querySelector('.note'), f = n?.querySelector('button[data-do^="shrink:"]'); if (!f) return n?.innerText ?? 'no note'; const on = e => { const r = e.getBoundingClientRect(), t = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return r.top >= 0 && r.bottom <= innerHeight && e.contains(t); }; return { says: n.innerText.replace(/\s+/g, ' '), text: on(n.querySelector('p')), press: on(f) }; }); assert.match(String(r.says), /^Too tall for this printer .* is 400 mm high, the printer reaches 250 mm\. Make it 62 % as large$/, `${where}: ${JSON.stringify(r)}`); assert.ok(r.text && r.press, `${where}: ${JSON.stringify(r)}`); };
    for (const [width, height, touch] of [[1366, 768], [1024, 640], [640, 360, true], [844, 390, true], [360, 640, true]]) { await p.setViewport({ width, height, hasTouch: !!touch, isMobile: !!touch }); await has(p, '#head'); await wait(500); await idle(p); if (!await p.$('#side .parts')) await give(p, file('tall_bar.stl')); await settle(p); const at = `${width}x${height}`;
      await seen(at); await press(p, height > width ? '#go2' : '#go'); await p.waitForFunction(() => /could not be sliced/.test(document.querySelector('.notes')?.innerText), { timeout: 60e3 }); await settle(p); await seen(`${at}, after Slice`); await p.screenshot({ path: `${o.shots}/easy-tall-${width}.png` }); }
    await p.setViewport({ width: 1024, height: 640 }); await has(p, '#head'); await wait(500); await idle(p); if (!await p.$('#side .parts')) await give(p, file('tall_bar.stl')); await settle(p); await p.click('.note button[data-do^="shrink:"]'); await settle(p); assert.doesNotMatch(await p.evaluate(() => document.querySelector('.notes')?.innerText ?? ''), /Too tall/); await until(p, /Everything fits/); return p;
  },
  async easyuses(b, s) {   // what it is for: strength, extras, filament and the way up follow, and can be taken back
    const p = await begin(b, s, file('hanger.stl')); await take(p, 'outdoors'); assert.match(await text(p, '.uses .hint'), /With this: Strong, 4 walls\. PLA is a poor choice for it\. It goes soft from about 60 °C and is not for outdoors\./); await p.screenshot({ path: `${o.shots}/easy-uses.png` });
    await press(p, '#use-take'); await settle(p); assert.ok(await p.$eval('#strength-strong', e => e.checked)); assert.match(await text(p, '#use'), /Outdoors\s+Strong, 4 walls\. Not with PLA\s+Change/); await until(p, /PLA is a poor choice outdoors/); await put(p, 'Leave it'); assert.doesNotMatch(await box(p), /poor choice/);
    await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await settle(p); assert.match(await text(p, '#use'), /^Outdoors/, 'the next visit knows it');
    await press(p, '#use'); await has(p, '#use-none'); await press(p, '#use-none'); await settle(p); assert.match(await text(p, '#use'), /What is it for\?/); assert.ok(await p.$eval('#strength-standard', e => e.checked));
    await take(p, 'test'); await press(p, '#use-take'); await settle(p); assert.ok(await p.$eval('#strength-light', e => e.checked)); assert.ok(await p.$eval('#quality-fast', e => e.checked)); await press(p, '#easy-back'); await settle(p); assert.ok(await p.$eval('#quality-standard', e => e.checked)); assert.ok(await p.$eval('#strength-standard', e => e.checked)); assert.match(await text(p, '#use'), /What is it for\?/);
    await give(p, file('hanger.stl')); await take(p, 'load'); await press(p, '#use-take'); await settle(p); await has(p, '#pull-z'); await press(p, 'label:has(> #pull-z)'); await settle(p); await until(p, /It pulls the layers apart That is where a print is weakest\./); await p.screenshot({ path: `${o.shots}/easy-load.png` });
    await put(p, 'Lay it on its side'); await until(p, /the pull runs along the layers/); assert.ok(!await p.$eval('#pull-z', e => e.checked), 'it turned with the part'); quiet(p); return p;
  },
  async easyfold(b, s) {   // the fold: copies, seam, hold; what is not as usual is said while it is closed
    const p = await begin(b, s, file('hanger.stl')); await put(p, 'Lay it on its side'); await until(p, /Everything fits/); assert.equal(await p.$('#supports'), null); assert.match(await text(p, '#more-part'), /(Colors, c|C)opies, a time to be ready, seam, extras, supports, hold on the plate/);
    await press(p, '#more-part'); await has(p, '#copies-more'); assert.match(await text(p, '#more-copies'), /About \d+ fit on the plate/); await press(p, '#copies-more'); await settle(p); assert.match(await text(p, '#more-copies .count b'), /^2$/); await press(p, '#copies-fill'); await settle(p); const n = +await text(p, '#more-copies .count b'); assert.ok(n >= 3, `${n} copies`); await p.screenshot({ path: `${o.shots}/easy-fold.png` });
    await press(p, 'label:has(> #seam-aligned_back)'); await settle(p); await press(p, '.card:has(#hold-on)'); await settle(p); await press(p, '.card:has(#extra-fit)'); await settle(p); await press(p, '#more-part'); await wait(100); await soon(async () => assert.match(await text(p, '#more-part'), new RegExp(`${n} copies, seam at the back`))); assert.ok(await p.$('#extra-fit') && await p.$('#hold-on') && !await p.$('#supports'), 'what is on stands outside');
    for (const [name, gone] of [['Exact fit', '#extra-fit'], ['Hold on the plate', '#hold-on'], ['Seam', null], ['Fill the plate', null], ['Copies', null]]) { assert.match(await text(p, '#easy-back'), new RegExp(`Back: ${name}$`)); await press(p, '#easy-back'); await settle(p); if (gone) assert.equal(await p.$(gone), null, name); } assert.match(await text(p, '#more-part'), /^More for this part\s+(Colors, c|C)opies, a time/); // typed into the search of Pro: what Easy has comes too, at once, and leads there
    await press(p, '.modes label:has(#mode-pro)'); await settle(p); for (const [w, id] of [['deadline', 'by'], ['brim stick', 'hold']]) { await p.$eval('#search', e => { e.focus(); e.select(); }); await p.keyboard.type(w); await wait(250); await soon(async () => assert.ok(await p.$(`#easy-go-${id}`), w)); } await p.$eval('#search', e => { e.focus(); e.select(); }); await p.keyboard.type('deadline'); await press(p, '#easy-go-by'); await has(p, 'dialog[data-box=by][open]'); await p.keyboard.press('Escape'); await wait(150); await soon(async () => assert.ok(await p.$eval('#mode-easy', e => e.checked))); quiet(p); return p;
  },
  async easyby(b, s) {   // a time to be ready: every quality is sliced until the finest that fits is known
    const p = await begin(b, s, o.models + '/cube20.stl'); await press(p, '#by'); await has(p, '#by-go'); const at = await text(p, '.by .count b'); await press(p, '#by-more'); await wait(60); await soon(async () => assert.notEqual(await text(p, '.by .count b'), at)); await press(p, '#by-go'); await has(p, '#by-take', 240e3);
    assert.match(await text(p, '.by .say'), /^Fine is the finest that is done by .+: at .+\.\s+If you start now\./); await p.screenshot({ path: `${o.shots}/easy-by.png` }); await press(p, '#by-take'); await settle(p); await idle(p); assert.ok(await p.$eval('#quality-fine', e => e.checked)); assert.match(await text(p, '#easy-back'), /Back: Ready by/); await press(p, '#easy-back'); await settle(p); assert.ok(await p.$eval('#quality-standard', e => e.checked)); quiet(p); return p;
  },
  async easyphone(b, s) {   // on a phone and a small tablet nothing of it is wider than its place
    for (const [w, h] of [[360, 760], [834, 1112]]) {
      const at = await browser({ language: 'en-US', width: w, height: h, touch: true });
      try {
        const p = await open(at, s.url); await p.setViewport({ width: w, height: h, deviceScaleFactor: 2, isMobile: true, hasTouch: true }); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, file('hanger.stl')); await idle(p);
        const wide = () => p.evaluate(() => { const d = document.querySelector('dialog[open]') ?? document.querySelector('#side'), r = d.getBoundingClientRect(); return [...d.querySelectorAll('*')].filter(e => e.getBoundingClientRect().width > 0 && e.getBoundingClientRect().right > r.right + 1).map(e => `${e.tagName} ${e.id} ${e.className}`).slice(0, 5); });
        await take(p, 'load'); assert.deepEqual(await wide(), []); await p.screenshot({ path: `${o.shots}/easy-uses-${w}.png` }); await press(p, '#use-take'); await settle(p); await press(p, 'label:has(> #pull-z)'); await settle(p); await until(p, /It pulls the layers apart/); assert.deepEqual(await wide(), []); await p.screenshot({ path: `${o.shots}/easy-box-${w}.png` });
        await press(p, '#more-copies'); assert.deepEqual(await wide(), []); await p.screenshot({ path: `${o.shots}/easy-fold-${w}.png` }); quiet(p);
      } finally { await at.close(); }
    }
    const last = await open(b, s.url); await has(last, 'dialog[open] #query'); return last;
  },
});
