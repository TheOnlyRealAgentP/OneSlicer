// The tests of the object tools of the app: text and drawings on a part, measuring, joining parts, fewer triangles, the dovetail cut, the menu
// of a part, the settings of a plate, arranging with choices, the files that go out, and the print code. Run by page.mjs.
import { has, idle, text, press, give, saved, o, drag } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const tool = async (p, t) => { await press(p, `#tool-${t}`); await idle(p); await has(p, '#tool header'); };
const done = async p => { await press(p, '#tool-done'); await idle(p); assert.equal(await p.$('#tool header'), null); };
const rows = p => p.$$eval('.parts li', l => l.map(e => e.innerText.replace(/\s+/g, ' ').trim()));
const list = async p => { if (await p.$('#kind-parts') && !await p.$eval('#kind-parts', e => e.checked)) await press(p, 'label:has(#kind-parts)'); return rows(p); };
const near = (a, b, t = 0.2) => { assert.ok(a.every((v, i) => Math.abs(v - b[i]) <= t), `${a} against ${b}`); };
const menu = async (p, ...path) => { await press(p, '#part-menu-0'); await idle(p); await has(p, '#part-menu');
  for (const name of path) { await p.waitForFunction(n => [...document.querySelectorAll('#part-menu button span')].some(e => e.textContent === n), { timeout: 30e3 }, name); const id = await p.evaluate(n => [...document.querySelectorAll('#part-menu button')].find(e => e.querySelector('span').textContent === n).id, name); await press(p, `#${id}`); }
  await idle(p); };
const pick = async (p, ...files) => { await has(p, 'body'); const e = await p.waitForSelector('#extra-file'); await e.uploadFile(...files); await new Promise(r => setTimeout(r, 300)); await idle(p); };
const fill = async (p, sel, t) => { await has(p, sel); await p.$eval(sel, e => { e.focus(); e.select(); }); await p.keyboard.type(t); await p.keyboard.press('Tab'); await new Promise(r => setTimeout(r, 200)); await idle(p); };
const middle = async p => { const r = await (await p.$('#view')).boundingBox(); return [r.x + r.width / 2, r.y + r.height / 2]; };

/// Is anything wider than the screen, or too low for a finger?
const fits = p => p.evaluate(() => [...document.querySelectorAll('#tool button, #tool input:not([type=checkbox]):not([type=radio]), #tool select, #tool textarea, dialog[open] button, dialog[open] input:not([type=checkbox]), dialog[open] select')].flatMap(e => { const r = e.getBoundingClientRect(); return !r.width ? [] : r.left < -1 || r.right > innerWidth + 1 ? [`${e.id} sticks out: ${r.left | 0}..${r.right | 0}`] : r.height < 34 ? [`${e.id} low: ${r.height}`] : []; }));

/// A cube as a binary STL with its corner at `at`: two of them overlap by a part that can be counted on.
const cube = (file, side, at = [0, 0, 0]) => {
  const v = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]].map(p => p.map((c, i) => at[i] + c * side));
  const f = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
  return triangles(file, f.map(t => t.map(i => v[i])));
};
const triangles = (file, t) => {
  const b = Buffer.alloc(84 + 50 * t.length); b.writeUInt32LE(t.length, 80);
  t.forEach((tri, i) => tri.flat().forEach((c, k) => b.writeFloatLE(c, 96 + 50 * i + 4 * k)));
  fs.writeFileSync(file, b); return file;
};
const corners = file => { const b = fs.readFileSync(file), n = b.readUInt32LE(80); return Array.from({ length: n }, (_, i) => [0, 1, 2].map(k => [0, 1, 2].map(j => b.readFloatLE(96 + 50 * i + 12 * k + 4 * j)))); };
/// mm\u00b3 inside of the triangles of a binary STL
export const volume = file => corners(file).reduce((v, [a, b, c]) => v + (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6, 0);
/// where the corners of the triangles lie on the average: another place as soon as anything was moved
const extent = file => { const p = corners(file).flat(); return [0, 1, 2].map(i => Math.round(p.reduce((v, q) => v + q[i], 0) / p.length * 100) / 100); };

export default ({ take, slice, conf, ready, gcodeOf, model, wait, names, unzip }) => {
// a press on the picture, and the engine's answer to it: on a busy computer that can take longer than any fixed time
const tapped = async (p, x, y) => { const n = await p.evaluate(() => document.body.dataset.done); await p.mouse.click(x, y); await p.waitForFunction(n => document.body.dataset.done !== n, { timeout: 20e3, polling: 30 }, n).catch(() => {}); await idle(p); };
const small = async (b, s, w) => {   // the same on a phone: the boxes fit and can be hit
  const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await wait(500);
  const shot = async n => { await wait(400); await p.screenshot({ path: `${o.shots}/x-${w}-${n}.png` }); assert.deepEqual(await fits(p), [], n); };
  await tool(p, 'text'); await has(p, '#text-now'); await shot('text'); await done(p);
  await tool(p, 'measure'); await shot('measure'); await done(p);
  await press(p, '#plates-set'); await idle(p); await shot('platemenu'); await press(p, '#plate-do-settings'); await idle(p); await has(p, '#plate-name'); await shot('plate'); await press(p, '#plate-no'); await idle(p);
  await press(p, '#tool-arrange'); await idle(p); await has(p, '#arrange-gap'); await shot('arrange'); await press(p, '#arrange-no'); await idle(p);
  if (await p.evaluate('!!document.body.dataset.phone')) { await press(p, '#grip'); await wait(500); } await list(p); await press(p, '#part-menu-0'); await idle(p); await has(p, '#part-menu'); await shot('menu');
  return p;
};
// all models in one STL file, as the page writes it
/// the first part chosen: pressing it again would let it go
const choose = async p => { await list(p); if (await p.$eval('#part-0', e => e.getAttribute('aria-pressed') !== 'true')) { await press(p, '#part-0'); await idle(p); } };
const stl = async (b, p) => { await list(p); for (const x of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, x)); await press(p, '#export-all'); const f = await saved(b); await idle(p); const g = path.join(o.tmp, `now-${process.pid}.stl`); fs.copyFileSync(f, g); fs.rmSync(f); return g; };
const sizes = async p => (await list(p)).filter(t => / mm/.test(t)).map(t => t.match(/([\d.]+) \u00d7 ([\d.]+) \u00d7 ([\d.]+) mm/).slice(1).map(Number));
return {
  async boolean(b, s) {   // join, cut out and overlap of two cubes that share a corner of 10 mm: the volumes are those of the program on a computer
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await list(p);
    const off = cube(path.join(o.tmp, 'corner.stl'), 20, [10, 10, 10]); await menu(p, 'Add Part', 'Load...'); await pick(p, off);
    assert.ok(Math.abs(volume(await stl(b, p)) - 16000) < 1, 'two cubes of 8000 before');
    const read = () => p.$eval('#tool', e => e.innerText.replace(/\s+/g, ' '));
    for (const [kind, del, want] of [['union', false, 15000], ['difference', true, 7000], ['intersection', true, 1000]]) {
      await press(p, '#part-0'); await idle(p); await tool(p, 'combine'); await press(p, `label:has(#combine-mode-${kind})`); await idle(p);
      if (kind !== 'union') { await press(p, 'label:has(#combine-delete)'); await idle(p); }
      // the first cube where only it is, then the other one where only that is: found by pressing until the box names both
      const box = await (await p.$('#view')).boundingBox();
      const places = []; for (let y = 0.3; y < 0.8; y += 0.07) for (let x = 0.3; x < 0.75; x += 0.07) places.push([box.x + box.width * x, box.y + box.height * y]);
      const named = async () => ({ src: (await read()).includes('cube20'), both: /cube20.*corner/.test(await read()) });
      for (const [x, y] of places) { await p.mouse.click(x, y); await wait(150); await idle(p); const n = await named(); if (n.both) break; if (!n.src && await p.$('#combine-reset_src')) { await press(p, '#combine-reset_src'); await idle(p); await press(p, '#combine-source'); await idle(p); } else if (n.src && await p.$('#combine-reset_tool') && !n.both) { await press(p, '#combine-reset_tool'); await idle(p); await press(p, '#combine-tool'); await idle(p); } }
      assert.match(await read(), /cube20.*corner/, `${kind}: both are chosen`); await press(p, '#combine-go'); await idle(p); await done(p);
      const v = volume(await stl(b, p)); console.log(`  ${kind}: ${v.toFixed(1)} mm3`); assert.ok(Math.abs(v - want) < 2, `${kind}: ${v}, expected ${want}`);
      await press(p, '#tool-undo'); await idle(p); assert.ok(Math.abs(volume(await stl(b, p)) - 16000) < 1, `${kind}: undone`);
    }
    return p;
  },
  async gaps(b, s) {   // small patches of color take the color around them, and the print file is another
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await press(p, '#slot-add'); await idle(p); await p.$eval('#color-1', e => { e.value = '#d02020'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p);
    await wait(800); await tool(p, 'color'); await press(p, 'label:has(#paint-color-1)'); await idle(p); await p.$eval('#paint-radius', e => { e.value = 0.6; e.dispatchEvent(new Event('change', { bubbles: true })); }); await wait(100); await idle(p);
    const [x, y] = await middle(p); for (const [dx, dy] of [[0, -20], [40, 30], [-40, 30], [20, 60]]) { await p.mouse.click(x + dx, y + dy); await wait(300); await idle(p); }
    const moves = async () => { await slice(p); const g = gcodeOf(await take(b, p)); await press(p, '#tab-prepare'); await idle(p); return { g, swaps: (g.match(/^M620 S\dA/gm) ?? []).length }; };
    await done(p); const dots = await moves(); assert.ok(dots.swaps > 1, 'the dots are printed in their color');
    await tool(p, 'color'); await press(p, 'label:has(#brush-gap_fill)'); await idle(p); await p.$eval('#paint-gap', e => { e.value = 5; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p); await p.screenshot({ path: `${o.shots}/x-gaps.png` }); await press(p, '#paint-gap-go'); await idle(p); await done(p);
    const after = await moves(); console.log(`  changes of material ${dots.swaps} > ${after.swaps}`); assert.ok(after.swaps < dots.swaps, 'fewer changes: the dots are gone'); return p;
  },
  async replacing(b, s) {   // another file in the place of a part, all parts by name, and a file that is read again
    const p = await ready(b, s), dir = fs.mkdtempSync(path.join(o.tmp, 'repl-')), file = (n, side) => cube(path.join(dir, n), side);
    await give(p, file('one.stl', 20)); await mode(p, 'pro'); await list(p);
    await menu(p, 'Replace 3D file...'); await pick(p, file('two.stl', 12)); near((await sizes(p))[0], [12, 12, 12]);
    await press(p, '#part-0'); await idle(p); await menu(p, 'Replace all with 3D files...'); fs.mkdirSync(path.join(dir, 'new')); await pick(p, cube(path.join(dir, 'new', 'two.stl'), 8)); console.log('  ' + await text(p, '.notes')); near((await sizes(p))[0], [8, 8, 8]); assert.match(await text(p, '.notes'), /Replaced volumes/);
    await press(p, '#part-0'); await idle(p); await menu(p, 'Reload from disk'); await has(p, '.note button'); assert.match(await text(p, '.notes'), /Choose the file again/);
    await p.evaluate(() => [...document.querySelectorAll('.note button')].find(b => b.innerText === 'Choose it').click()); await wait(300); await pick(p, cube(path.join(dir, 'new', 'two.stl'), 16)); near((await sizes(p))[0], [16, 16, 16]); return p;
  },
  async sides(b, s) {   // a piece of a cut goes to the other side: a right click, and a long press with a finger
    const two = () => { const a = corners(cube(path.join(o.tmp, 'a.stl'), 10)), c = corners(cube(path.join(o.tmp, 'c.stl'), 10, [30, 0, 0])); return triangles(path.join(o.tmp, 'pair.stl'), [...a, ...c]); };
    const p = await ready(b, s); await give(p, two()); await mode(p, 'middle'); await list(p); const before = await sizes(p); assert.equal(before.length, 1);
    const cut = async (how) => { await press(p, '#part-0'); await idle(p); await tool(p, 'cut'); await wait(800);
      if (how) await how(); await press(p, '#cut-go'); await idle(p); const l = (await sizes(p)).map(v => v.join('x')).sort(); await press(p, '#tool-undo'); await idle(p); return l; };
    const plain = await cut(); assert.deepEqual(plain, ['40x10x5', '40x10x5'], `${plain}`);
    // the piece on the right of the upper half: found by where a right click changes what the cut makes
    const box = await (await p.$('#view')).boundingBox(), places = []; for (let x = 0.55; x < 0.8; x += 0.05) for (let y = 0.35; y < 0.65; y += 0.06) places.push([box.x + box.width * x, box.y + box.height * y]);
    let at;
    for (const q of places) { const l = await cut(async () => { await p.mouse.click(...q, { button: 'right' }); await wait(200); await idle(p); }); if (l.join() !== plain.join()) { at = q; console.log(`  after a right click: ${l}`); break; } }
    assert.ok(at, 'a right click moves a piece');
    const long = await cut(async () => { const c = await p.createCDPSession(); await c.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: at[0], y: at[1] }] }); await wait(800); await c.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); await c.detach(); await wait(200); await idle(p); });
    assert.notEqual(long.join(), plain.join(), 'and so does a finger that stays'); return p;
  },
  async dragging(b, s) {   // words and drawings are pulled over the surface of their part
    const p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'pro');
    const star = path.join(o.tmp, 'drag.svg'); fs.writeFileSync(star, '<svg xmlns="http://www.w3.org/2000/svg" width="8mm" height="8mm" viewBox="0 0 8 8"><path d="M0 0H8V8H0Z"/></svg>');
    for (const what of ['text', 'svg']) {
      if (what === 'text') { await choose(p); await wait(500); await tool(p, 'text'); await has(p, '#text-now'); await fill(p, '#text-now', 'MMM'); await wait(800); await idle(p); await p.screenshot({ path: `${o.shots}/x-drag-text0.png` }); }
      else { await press(p, '#tool-undo'); await idle(p); await choose(p); await give(p, star); await has(p, '#tool .shape'); }
      await wait(800); assert.equal((await sizes(p)).length, 1, `${what}: it is on the part, not beside it`); const before = extent(await stl(b, p));
      const box = await (await p.$('#view')).boundingBox();
      let moved = false;
      for (let y = 0.35; y < 0.75 && !moved; y += 0.05) for (let x = 0.3; x < 0.7 && !moved; x += 0.05) {
        const q = [box.x + box.width * x, box.y + box.height * y];
        await p.mouse.move(...q); await p.mouse.down(); await wait(250); for (let i = 1; i <= 6; i++) { await p.mouse.move(q[0] - 12 * i, q[1] + 3 * i); await wait(25); } await p.mouse.up(); await wait(300); await idle(p);
        const now = extent(await stl(b, p)); if (now.join() !== before.join()) { moved = true; console.log(`  ${what}: ${before} > ${now}`); }
      }
      assert.ok(moved, `${what} can be pulled`); await p.screenshot({ path: `${o.shots}/x-drag-${what}.png` }); await done(p);
    }
    return p;
  },
  async drawings(b, s) {   // another file, the path forgotten, and the drawing made a shape like any other
    const p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'middle');
    const svg = (n, d) => { const f = path.join(o.tmp, n); fs.writeFileSync(f, `<svg xmlns="http://www.w3.org/2000/svg" width="16mm" height="16mm" viewBox="0 0 16 16"><path d="${d}"/></svg>`); return f; };
    await give(p, svg('square.svg', 'M0 0H16V16H0Z')); await has(p, '#tool .shape'); assert.match(await text(p, '#tool'), /square\.svg/);
    const shape = () => p.$eval('#tool .shape path', e => e.getAttribute('d'));
    const was = await shape(); await press(p, '#svg-change'); await pick(p, svg('wedge.svg', 'M0 0H16L8 16Z')); await has(p, '#tool .shape'); assert.notEqual(await shape(), was); assert.match(await text(p, '#tool'), /wedge\.svg/);
    assert.equal(await p.$eval('#svg-forget', e => e.disabled), false); await press(p, '#svg-forget'); await idle(p); assert.equal(await p.$eval('#svg-forget', e => e.disabled), true, 'nothing to forget any more');
    await press(p, '#svg-bake'); await idle(p); assert.equal(await p.$('#tool .shape'), null, 'it is a shape like any other now'); await slice(p); return p;
  },
  async text(b, s) {   // words on a part, in another size, and in the print file
    const p = await ready(b, s); await give(p, model('testpart.stl'));
    assert.equal(await p.$('#tool-text'), null, 'Easy has no text, as in the app');
    const asked = () => s.asked.filter(u => /font|letters/.test(u)).map(u => u.split('/').pop()).sort();
    await mode(p, 'middle'); await tool(p, 'text'); await has(p, '#text-now');
    assert.deepEqual(asked(), ['fontnames.pack', 'fonts.json', 'letters.pack'], 'only the usual font comes with the tool');
    const face = async name => { const v = await p.$$eval('#text-face option', (l, n) => l.find(o => o.textContent === n)?.value, name); assert.ok(v !== undefined, `${name} is offered`); await p.select('#text-face', v); await wait(500); await idle(p); };
    await face('Sarabun Medium'); assert.equal(await p.$eval('#text-face', e => e.selectedOptions[0].text), 'Sarabun Medium'); assert.ok(asked().includes('font-Sarabun-Medium.pack')); assert.ok(!asked().some(u => /Nanum|SC_Bold/.test(u)));
    await face('HarmonyOS Sans SC'); await press(p, 'label:has(#text-bold)'); await wait(500); await idle(p); assert.ok(asked().includes('font-HarmonyOS_Sans_SC_Bold.pack'), 'bold letters are fetched for bold'); assert.ok(await p.$eval('#text-bold', e => e.checked));
    assert.doesNotMatch(await text(p, '#tool'), /can't|not supported|missing/i);
    assert.ok((await p.$$('#text-face option')).length >= 3, 'the fonts came');
    await fill(p, '#text-now', 'Hi'); await wait(800); await idle(p);
    await fill(p, '#text-height', '8'); assert.equal(await p.$eval('#text-height', e => e.value), '8');
    await p.screenshot({ path: `${o.shots}/x-text.png` });
    await done(p); const l = await list(p); assert.ok(l.some(x => /Hi/.test(x)), `the text is a part of it: ${l}`);
    await slice(p); return p;
  },
  async drawing(b, s) {   // an SVG file raised from a part
    const p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'middle');
    const f = path.join(b.down, '..', `star-${process.pid}.svg`); fs.writeFileSync(f, '<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><path d="M10 1 13 8 19 8 14 12 16 19 10 15 4 19 6 12 1 8 7 8Z"/></svg>');
    await give(p, f); await has(p, '#tool .shape'); await fill(p, '#svg-depth', '2'); assert.equal(await p.$eval('#svg-depth', e => e.value), '2');
    await p.screenshot({ path: `${o.shots}/x-svg.png` });
    for (const x of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, x));
    await press(p, '#svg-save'); assert.match(await saved(b), /\.svg$/); fs.rmSync(f); await done(p); await slice(p); return p;
  },
  async measure(b, s) {
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await wait(800); await tool(p, 'measure');
    const [x, y] = await middle(p); await p.mouse.click(x, y - 20); await wait(500); await idle(p); await has(p, '#measure-reset1');
    const first = await text(p, '#tool'); assert.doesNotMatch(first, /Selection 1\s*None/); await p.screenshot({ path: `${o.shots}/x-measure.png` });
    await done(p); return p;
  },
  async menu(b, s) {   // the menu of a part: copies, a name, hiding, another part loaded into it, joined, and the files that go out
    const p = await ready(b, s); await give(p, model('cube_a.stl')); await mode(p, 'pro'); await list(p);
    await menu(p, 'Set number of instances...'); await has(p, '#query'); await fill(p, '#query', '2'); await press(p, '#prompt-ok'); await idle(p); assert.match((await list(p))[0], /2 times/); await menu(p, 'Remove instance'); assert.doesNotMatch((await list(p))[0], /times/);
    await press(p, '#part-show-0'); await idle(p); assert.equal(await p.$eval('#part-show-0', e => e.getAttribute('aria-pressed')), 'true'); await press(p, '#part-show-0'); await idle(p);
    await menu(p, 'Add Part', 'Load...'); await pick(p, model('cube5.stl')); assert.equal((await rows(p)).filter(x => /cube/i.test(x)).length >= 2, true, `${await rows(p)}`);
    await press(p, '#part-0'); await idle(p); await tool(p, 'combine'); await has(p, '#combine-mode-union');
    assert.match(await text(p, '#tool'), /Union/); await p.screenshot({ path: `${o.shots}/x-combine.png` }); await done(p);
    await list(p); for (const x of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, x)); await press(p, '#export-all'); let f = await saved(b); await idle(p); assert.match(f, /\.stl$/); assert.ok(fs.statSync(f).size > 84);
    fs.rmSync(f); await press(p, '#export-each'); f = await saved(b); await idle(p); assert.match(f, /STL\.zip$/); assert.ok(names(f).every(n => n.endsWith('.stl')));
    for (const x of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, x)); await press(p, '#part-0'); await idle(p); await menu(p, 'Export as one DRC...'); f = await saved(b); await idle(p); assert.match(f, /\.drc$/); assert.equal(fs.readFileSync(f).subarray(0, 5).toString(), 'DRACO'); fs.rmSync(f);
    await menu(p, 'Clone'); await has(p, '#query'); await press(p, '#prompt-ok'); await idle(p); assert.equal((await list(p)).filter(x => /cube_a/.test(x)).length >= 2, true);
    return p;
  },
  async simplify(b, s) {
    const p = await ready(b, s); await give(p, model('3DBenchy.stl')); await mode(p, 'pro'); await list(p); await menu(p, 'Simplify Model'); await has(p, '#simplify-go:not([disabled])');
    const n = () => p.$eval('#tool', e => Number(e.innerText.match(/Triangles\s+(\d+)/)[1])), was = await n();
    await p.screenshot({ path: `${o.shots}/x-simplify.png` }); await press(p, '#simplify-go'); await idle(p); await menu(p, 'Simplify Model'); await has(p, '#simplify-go');
    assert.ok(await n() < was, `${await n()} of ${was}`); await done(p); return p;
  },
  async nothreads(b, s) {   // the same without threads: there the engine does the work before it answers (needs an engine built from this source)
    const p = await ready(b, s, '?kind=st'); await give(p, model('3DBenchy.stl')); await mode(p, 'pro'); await list(p); await menu(p, 'Simplify Model'); await has(p, '#simplify-go:not([disabled])', 90e3);
    assert.equal(await p.evaluate('performance.getEntriesByType("resource").some(e => e.name.includes("/st/engine"))') || s.asked.some(u => /\/st\/engine\.wasm(\.br)?$/.test(u)), true);
    const n = () => p.$eval('#tool', e => Number(e.innerText.match(/Triangles\s+(\d+)/)[1])), was = await n(); await press(p, '#simplify-go'); await idle(p); await menu(p, 'Simplify Model'); await has(p, '#simplify-go'); assert.ok(await n() < was, `${await n()} of ${was}`); await done(p); return p;
  },
  async brimears(b, s) {   // ears where a finger says so, and by themselves; they are printed once the brim is set to them
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await wait(500); await choose(p); await tool(p, 'brim');
    const count = async () => Number((await text(p, '#tool')).match(/Create: (\d+)/)[1]); assert.equal(await count(), 0);
    const [x, y] = await middle(p); await p.mouse.click(x, y - 20); await wait(300); await idle(p); assert.equal(await count(), 1, 'a press adds an ear');
    await press(p, '#brim-remove-all'); await idle(p); assert.equal(await count(), 0); await press(p, '#brim-auto'); await idle(p); assert.ok(await count() >= 4, 'an ear for each corner');
    await press(p, '#brim-painted'); await idle(p); assert.equal(await p.$('#brim-painted'), null); await p.screenshot({ path: `${o.shots}/x-brim.png` }); await done(p);
    await slice(p); assert.match(gcodeOf(await take(b, p)), /^; FEATURE: Brim/m); return p;
  },
  async ironing(b, s) {   // a stroke of the brush on top of the part is ironed although ironing is off; one with "not here" on it is not
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); const lines = async () => { await slice(p); const g = gcodeOf(await take(b, p)); await press(p, '#tab-prepare'); await idle(p); return (g.match(/^; FEATURE: Ironing/gm) ?? []).length; };
    assert.equal(await lines(), 0); const stroke = async () => { const [x, y] = await middle(p); await drag(p, [x - 45, y - 62], [x + 45, y - 62]); await wait(500); await idle(p); };
    await tool(p, 'ironing'); await stroke(); await p.screenshot({ path: `${o.shots}/x-ironing.png` }); await done(p); assert.match((await list(p)).join(), /ironing painted/i); const painted = await lines(); assert.ok(painted > 0, 'the stroke is ironed');
    await tool(p, 'ironing'); await press(p, '#tool-undo'); await idle(p); await done(p); assert.equal(await lines(), 0, 'taken back');
    console.log(`  painted: ${painted} pieces of ironing`); return p;
  },
  async fuzzy(b, s) {   // where fuzzy skin is painted the outer wall is printed in many short moves
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); const moves = async () => { await slice(p); const n = (gcodeOf(await take(b, p)).match(/^G1 /gm) ?? []).length; await press(p, '#tab-prepare'); await idle(p); return n; };
    const before = await moves(); await wait(500); await tool(p, 'fuzzy'); assert.match(await text(p, '#tool'), /Add fuzzy skin/); const [x, y] = await middle(p); for (const dx of [-40, 0, 40]) { await p.mouse.click(x + dx, y + 30); await wait(300); await idle(p); } await p.screenshot({ path: `${o.shots}/x-fuzzy.png` }); await done(p);
    const after = await moves(); console.log(`  moves ${before} > ${after}`); assert.ok(after > before + 100, 'the painted places are printed in small moves'); return p;
  },
  async assemble(b, s) {   // a face of one part against a face of another
    const p = await ready(b, s); await give(p, model('cube_a.stl'), model('cube_b.stl')); await mode(p, 'pro'); await wait(800); await tool(p, 'assemble'); await has(p, '#measure-mode');
    const box = await (await p.$('#view')).boundingBox(), read = () => text(p, '#tool');
    for (let y = 0.35; y < 0.75 && !await p.$('#measure-center'); y += 0.08) for (let x = 0.25; x < 0.8 && !await p.$('#measure-center'); x += 0.08) { await tapped(p, box.x + box.width * x, box.y + box.height * y); }
    assert.ok(await p.$('#measure-center'), `two faces are chosen: ${await read()}`); await p.screenshot({ path: `${o.shots}/x-assemble.png` }); await done(p); return p;
  },
  async distances(b, s) {   // the distance stands in the picture too, and every value can be copied
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await wait(800); await p.evaluate(() => { navigator.clipboard.writeText = async t => { window.copied = t; }; }); await tool(p, 'measure');
    const box = await (await p.$('#view')).boundingBox();
    for (let y = 0.35; y < 0.75 && !await p.$('#measure-copy0'); y += 0.08) for (let x = 0.3; x < 0.75 && !await p.$('#measure-copy0'); x += 0.08) { await tapped(p, box.x + box.width * x, box.y + box.height * y); }
    await has(p, '#measure-copy0'); await press(p, '#measure-copy0'); assert.match(await p.evaluate('window.copied'), /: .*(mm|\u00b0|\u00b2)/);
    await p.waitForFunction(() => document.querySelector('#distances span'), { timeout: 30e3 }); await p.screenshot({ path: `${o.shots}/x-labels.png` }); await done(p); await wait(600); assert.equal(await p.$('#distances span'), null); return p;
  },
  async handy(b, s) {   // a ready model and a shape, as the app's menu of the plate has them (the engine has to read Draco)
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await list(p);
    // a press on one name after the other in the menu of the plate
    const go = async (...names) => { await press(p, '#add-ready'); await idle(p); await has(p, '#part-menu'); for (const n of names) { await p.waitForFunction(n => [...document.querySelectorAll('#part-menu button span')].some(e => e.textContent === n), { timeout: 30e3 }, n); await press(p, `#${await p.evaluate(n => [...document.querySelectorAll('#part-menu button')].find(e => e.querySelector('span').textContent === n).id, n)}`); } };
    await go('Add Handy models', '3DBenchy'); await idle(p); assert.ok((await rows(p)).some(x => /Benchy/i.test(x)), `${await rows(p)}`);
    await go('Add Primitive', 'Cylinder'); await has(p, '#shape-1', 60e3); await p.$eval('#shape-1', e => { e.focus(); e.select(); }); await p.keyboard.type('7'); await p.screenshot({ path: `${o.shots}/x-shape.png` }); await press(p, '#shape-ok'); await idle(p); assert.ok((await rows(p)).some(x => /× 7 mm/.test(x)), `${await rows(p)}`); assert.ok((await rows(p)).some(x => /Cylinder/.test(x)), `${await rows(p)}`); return p;
  },
  async dovetail(b, s) {
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'middle'); await tool(p, 'cut'); await has(p, '#cut-mode-1'); await press(p, 'label:has(#cut-mode-1)'); await idle(p); await has(p, '#groove-depth');
    await fill(p, '#groove-width', '6'); assert.equal(await p.$eval('#groove-width', e => e.value), '6');
    await p.screenshot({ path: `${o.shots}/x-dovetail.png` }); await press(p, '#cut-go'); await idle(p); assert.equal((await list(p)).length >= 2, true); return p;
  },
  async platebox(b, s) {   // arranging asks in Intermediate; a plate gets a name, is doubled and moved to the front
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'middle');
    await press(p, '#tool-arrange'); await idle(p); await has(p, '#arrange-gap'); await fill(p, '#arrange-gap', '9'); await p.screenshot({ path: `${o.shots}/x-arrange.png` }); await press(p, '#arrange-go'); await idle(p); assert.equal(await p.$('dialog[open]'), null);
    await press(p, '#tool-arrange'); await idle(p); await has(p, '#arrange-gap'); assert.equal(await p.$eval('#arrange-gap', e => e.value), '9'); await press(p, '#arrange-no'); await idle(p);
    await press(p, '#plates-set'); await idle(p); await press(p, '#plate-do-settings'); await idle(p); await has(p, '#plate-name'); await p.screenshot({ path: `${o.shots}/x-plate.png` }); await fill(p, '#plate-name', 'Left'); await press(p, '#plate-ok'); await idle(p); assert.match(await text(p, '#plates'), /Left/);
    await press(p, '#plates-set'); await idle(p); await press(p, '#plate-do-duplicate'); await idle(p); assert.equal(await p.$$eval('#plates > button[id^=plates-]:not(.square)', l => l.length) >= 2, true);
    await press(p, '#plates-1'); await idle(p); await press(p, '#plates-set'); await idle(p); await press(p, '#plate-do-front'); await idle(p);
    await press(p, '#plates-set'); await idle(p); await press(p, '#plate-do-lock'); await idle(p); await press(p, '#plates-set'); await idle(p); assert.equal(await text(p, '#plate-do-lock'), 'Unlock'); await press(p, '#plate-do-delete'); await idle(p); assert.equal(await p.$$eval('#plates > button[id^=plates-]:not(.square)', l => l.length), 1); return p;
  },
  async code(b, s) {   // the lines of the print file beside the picture, and the toolpaths as OBJ
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await slice(p);
    await press(p, '#code-show'); await idle(p); await has(p, '.code li');
    for (const x of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, x)); await press(p, '#export-obj'); const f = await saved(b); await idle(p); assert.match(f, /toolpaths\.zip$/); assert.ok(names(f).includes('toolpaths.obj'));
    await press(p, '#code-show'); await wait(300); assert.equal(await p.$('.code'), null); return p;
  },
  toolwide: Object.assign((b, s) => small(b, s, '1920'), { browser: { width: 1920, height: 1080 } }),
  toolphone: Object.assign((b, s) => small(b, s, '390'), { browser: { width: 390, height: 844, touch: true } }),
  toolsmall: Object.assign((b, s) => small(b, s, '360'), { browser: { width: 360, height: 640, touch: true } }),
};
};
