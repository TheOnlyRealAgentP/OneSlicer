// The tests of the keyboard shortcuts: what the app's keys do in the page, and the list of them. Run by page.mjs.
import { has, idle, text, press, give, saved, o } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ slice, notes, parts, ready, model, names }) => {
  /// 'Control+Shift+a', one after the other, without a pause between them
  const keys = async (p, ...l) => { for (const c of l) { const k = c.split('+').filter(Boolean), last = c.endsWith('+') ? '+' : k.pop(); for (const m of k) await p.keyboard.down(m); await p.keyboard.press(last); for (const m of k.reverse()) await p.keyboard.up(m); } await wait(120); await idle(p); };
  const chosen = p => p.$$eval('button[id^=part-].name', l => l.filter(e => e.getAttribute('aria-pressed') === 'true').length), count = p => p.$$eval('button[id^=part-].name', l => l.length);
  /// the list of parts is shown: count, choose and read them there
  const listed = async p => { await press(p, 'label:has(#kind-parts)'); await wait(100); await idle(p); };
  /// where each part lies, by the tool "Move": [x, y, width, depth]
  const places = async p => { const n = await count(p), out = []; await away(p); if (await tool(p) !== 'Move') await keys(p, 'm'); for (let i = 0; i < n; i++) { for (let k = 0; k < 9 && (await chosen(p) !== 1 || !await p.$eval(`#part-${i}`, e => e.getAttribute('aria-pressed') === 'true')); k++) { await press(p, `#part-${i}`); await wait(60); await idle(p); } const s = (await text(p, `#part-${i}`)).match(/([\d.]+) × ([\d.]+) ×/).slice(1).map(Number); out.push([...(await at(p)).slice(0, 2), ...s]); } await away(p); await keys(p, 'Escape'); return out; };
  const apart = l => l.every((a, i) => l.every((b, k) => k <= i || Math.abs(a[0] - b[0]) >= (a[2] + b[2]) / 2 || Math.abs(a[1] - b[1]) >= (a[3] + b[3]) / 2));
  const at = (p, f = 'position') => p.$$eval(`[id^=give-${f}-]`, l => l.map(e => Number(e.value.replace('\u2212', '-')))), near = (a, b, by = 0.06) => assert.ok(a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) <= by), `${a} is not ${b}`);
  const tool = p => p.evaluate(() => document.querySelector('#tool header h2')?.innerText ?? ''), picture = p => p.evaluate(() => { const c = document.querySelector('#view'), d = document.createElement('canvas'); d.width = d.height = 64; const g = d.getContext('2d'); g.drawImage(c, 0, 0, 64, 64); return g.getImageData(0, 0, 64, 64).data.join(); });
  const changes = async (p, f) => { const was = await picture(p); await f(); for (let i = 0; i < 100; i++) { await wait(100); if (await picture(p) !== was) return true; } return false; };
  const away = p => p.evaluate(() => document.activeElement?.blur?.());
  return {
    async shortcuts(b, s) {   // choose, copy, paste, cut, one more, remove, empty: each by its key, also faster than the page works them off
      const p = await ready(b, s); await give(p, model('testpart.stl')); await give(p, model('cube20.stl')); await mode(p, 'middle'); await listed(p); await away(p);
      await keys(p, 'Control+a'); assert.equal(await chosen(p), 2); await keys(p, 'Control+c', 'Control+v'); assert.equal(await count(p), 4); assert.equal(await chosen(p), 2, 'what came is chosen');
      // they lie beside the others, laid out as they were copied, and so do the next ones
      await keys(p, 'Control+v'); const l = await places(p); console.log('  ' + JSON.stringify(l)); assert.equal(l.length, 6); assert.ok(apart(l), 'none lies in another'); for (const k of [2, 4]) near([l[k + 1][0] - l[k][0], l[k + 1][1] - l[k][1]], [l[1][0] - l[0][0], l[1][1] - l[0][1]]); await keys(p, 'Control+z');
      await keys(p, 'Control+z'); assert.equal(await count(p), 2); await press(p, '#part-1'); await idle(p); if (await chosen(p) !== 1) { await press(p, '#part-1'); await idle(p); } await away(p); await keys(p, 'Control+x'); assert.deepEqual([await count(p), (await parts(p)).some(t => /cube/.test(t))], [1, false]); await keys(p, 'Control+v'); assert.ok((await parts(p)).some(t => /cube/.test(t)) && await count(p) === 2);
      await keys(p, 'Control+k'); assert.equal(await count(p), 3); await keys(p, 'Control+a', 'Delete'); assert.equal(await count(p), 0, 'Ctrl+A and Delete at once'); await keys(p, 'Control+z'); assert.equal(await count(p), 3);
      await keys(p, 'Control+d'); assert.equal(await count(p), 0); assert.match(await notes(p), /Everything was removed/); await press(p, '.notes button[data-do=undo]'); await wait(100); await idle(p); assert.equal(await count(p), 3); assert.doesNotMatch(await notes(p) ?? '', /Everything was removed/);
      // nothing chosen: nothing happens, and nothing is said
      await keys(p, 'Control+a'); await keys(p, 'Delete'); await give(p, model('cube20.stl')); if (await chosen(p)) { await press(p, '#part-0'); await idle(p); } await away(p); assert.equal(await chosen(p), 0); await keys(p, 'Delete', 'Control+k', 'Control+x', 'ArrowLeft'); assert.equal(await count(p), 1);
      // several, in the list and in the picture: with Ctrl one more or one less
      await give(p, model('brick.stl')); await press(p, '#part-0'); await idle(p); if (await chosen(p) !== 1) { await press(p, '#part-0'); await idle(p); } await p.keyboard.down('Control'); await press(p, '#part-1'); await wait(80); await idle(p); assert.equal(await chosen(p), 2); await press(p, '#part-0'); await wait(80); await idle(p); await p.keyboard.up('Control'); assert.deepEqual(await p.$$eval('button[id^=part-].name', l => l.map(e => e.getAttribute('aria-pressed'))), ['false', 'true']);
      const r = await (await p.$('#view')).boundingBox(); await p.keyboard.down('Shift'); await p.mouse.click(r.x + 30, r.y + r.height - 90); await wait(400); await idle(p); await p.keyboard.up('Shift'); assert.equal(await chosen(p), 1, 'beside all parts: what was chosen stays'); await p.mouse.click(r.x + 30, r.y + r.height - 90); await wait(400); await idle(p); assert.equal(await chosen(p), 0); await press(p, '#part-del-1'); await idle(p); await away(p);
      // one more, one less, not printed
      await keys(p, 'Control+a', '+', '+'); assert.match((await parts(p))[0], /, 3 times/); await keys(p, '-'); assert.match((await parts(p))[0], /, 2 times/); await keys(p, 'v'); assert.equal(await p.$eval('#part-show-0', e => e.getAttribute('aria-pressed')), 'true'); await keys(p, 'v'); assert.equal(await p.$eval('#part-show-0', e => e.getAttribute('aria-pressed')), 'false'); return p;
    },
    async keysmove(b, s) {   // tools by letter, the arrows move and Page Up turns what is chosen; a text field keeps its keys
      const p = await ready(b, s); await give(p, model('testpart.stl')); await mode(p, 'middle'); await listed(p); await away(p); await keys(p, 'Control+a', 'm'); assert.equal(await tool(p), 'Move'); const [x, y] = await at(p);
      await keys(p, 'ArrowRight'); near((await at(p)).slice(0, 2), [x + 10, y]); await keys(p, 'Shift+ArrowUp'); near((await at(p)).slice(0, 2), [x + 10, y + 1]); await keys(p, 'ArrowLeft', 'ArrowLeft', 'ArrowDown'); near((await at(p)).slice(0, 2), [x - 10, y - 9]);
      await keys(p, 'r'); assert.equal(await tool(p), 'Turn'); await keys(p, 'PageUp'); near([(await at(p, 'absolute_rotation'))[2]], [45]); await keys(p, 'PageDown', 'PageDown'); near(await at(p, 'absolute_rotation'), [0, 0, -45]); await p.$eval('#give-absolute_rotation-0', e => { e.focus(); e.select(); }); await p.keyboard.type('90'); await p.keyboard.press('Enter'); await wait(150); await idle(p); await away(p); near(await at(p, 'absolute_rotation'), [90, 0, -45], 0.1); await keys(p, 'r'); assert.equal(await tool(p), '', 'the same key closes it');
      for (const [k, t] of [['s', 'Size'], ['f', 'On a face'], ['c', 'Cut'], ['t', 'Text'], ['m', 'Move']]) { await keys(p, k); assert.equal(await tool(p), t, k); } await keys(p, 'Escape'); assert.equal(await tool(p), '');
      // Pro only, and with one material there is nothing to paint colors with
      await keys(p, 'u'); assert.equal(await tool(p), ''); await keys(p, 'n'); assert.equal(await tool(p), '');
      // written into a field, the same letters are letters, Ctrl+A marks the text and the arrows go through it
      await keys(p, 'Control+f'); assert.equal(await p.evaluate(() => document.activeElement.id), 'search'); await p.keyboard.type('scam'); await keys(p, 'Control+a', 'ArrowLeft'); assert.deepEqual([await p.$eval('#search', e => e.value), await tool(p)], ['scam', '']); await keys(p, 'Control+a', 'Backspace'); await away(p);
      // text that is marked in the page is copied as text, not the part
      await keys(p, 'Control+a'); await p.evaluate(() => getSelection().selectAllChildren(document.querySelector('#printer b'))); const n = await count(p); assert.equal(await p.evaluate(() => { const e = new KeyboardEvent('keydown', { key: 'c', code: 'KeyC', ctrlKey: true, bubbles: true, cancelable: true }); document.body.dispatchEvent(e); return e.defaultPrevented; }), false); await p.evaluate(() => getSelection().removeAllRanges()); assert.equal(await count(p), n);
      // painting: the letters choose the brush now, those of another tool included
      await keys(p, 'l'); assert.equal(await tool(p), 'Supports'); for (const [k, id] of [['s', 'sphere'], ['f', 'smart_fill'], ['c', 'circle']]) { await keys(p, k); assert.ok(await p.$eval(`#brush-${id}`, e => e.checked), id); } await keys(p, 'h'); assert.ok(await p.$eval('#brush-circle', e => e.checked), 'no band for supports'); await keys(p, 'p'); assert.equal(await tool(p), 'Seam'); return p;
    },
    async keysview(b, s) {   // the list, in each mode; the picture, reached with Tab, keeps the arrows
      const p = await ready(b, s); await give(p, model('testpart.stl')); await away(p); await keys(p, 'm'); assert.equal(await tool(p), '', 'Easy has no tools');
      const rows = async () => (await p.$$eval('#dialog .shortcuts li', l => l.map(e => [e.children[0].innerText, [...e.querySelectorAll('kbd')].map(k => k.innerText).join('+')])));
      await keys(p, '?'); await has(p, '#dialog .shortcuts'); const easy = await rows(); await p.screenshot({ path: `${o.shots}/keys.png` }); await keys(p, 'Escape'); assert.equal(await p.$('dialog[open]'), null); await mode(p, 'pro'); await press(p, '#about'); await press(p, '#keys'); await has(p, '#dialog .shortcuts'); const pro = await rows(); console.log(`  ${easy.length} shortcuts in Easy, ${pro.length} in Pro`); assert.ok(easy.length > 20 && pro.length > easy.length + 10);
      const has_ = (l, k) => l.some(r => r[1] === k); for (const k of ['Ctrl+A', 'Ctrl+C', 'Ctrl+V', 'Ctrl+K', 'Ctrl+Z', 'Ctrl+S', '?']) assert.ok(has_(easy, k) && has_(pro, k), k); for (const k of ['M', 'C', 'U']) assert.ok(!has_(easy, k) && has_(pro, k), k); for (const k of ['Ctrl+N', 'Ctrl+R', 'Ctrl+Q', 'Tab', 'Ctrl+Tab', 'Ctrl+0']) assert.ok(!has_(pro, k), `${k} belongs to the browser`); assert.ok(pro.every(r => r[0] && r[1])); await keys(p, 'Escape');
      await keys(p, 'Control+a', 'm'); const place = await at(p); await p.$eval('#view', e => e.focus({ focusVisible: true })); assert.ok(await changes(p, () => keys(p, 'ArrowLeft')), 'the view turns'); near(await at(p), place); await away(p); await keys(p, 'Escape');
      assert.ok(await changes(p, () => keys(p, 'Control+1')), 'from above'); assert.ok(await changes(p, () => keys(p, 'Home')), 'the usual view'); assert.ok(await changes(p, () => keys(p, 'i')), 'closer'); assert.ok(await changes(p, () => keys(p, 'o')), 'farther'); return p;
    },
    async keysprint(b, s) {   // in the preview the arrows go through layers and moves; files by key
      const p = await ready(b, s); await away(p); await keys(p, 'Control+s'); assert.match(await notes(p), /The plate is empty/); await give(p, model('testpart.stl')); await mode(p, 'middle'); await away(p); await keys(p, 'Control+g'); assert.match(await notes(p), /There is no print file yet/);
      const file = async k => { for (const f of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, f)); await keys(p, k); const f = await saved(b); await idle(p); return f; };
      const project = await file('Control+s'); assert.ok(names(project).includes('3D/3dmodel.model') && !names(project).some(n => /\.gcode$/.test(n)), 'a project, not a print'); await slice(p); await away(p); const layer = () => p.$eval('#layer', e => Number(e.value)), move = () => p.$eval('#move', e => Number(e.value)), top = await layer();
      await keys(p, 'ArrowDown'); assert.equal(await layer(), top - 1); await keys(p, 'Shift+ArrowDown'); assert.equal(await layer(), top - 6); await keys(p, 'ArrowUp'); assert.equal(await layer(), top - 5); let end = await move(); for (let same = 0; same < 6;) { await wait(150); const now = await move(); same = now === end ? same + 1 : 0; end = now; } await keys(p, 'ArrowLeft'); assert.equal(await move(), end - 1); await keys(p, 'Home'); const first = await move(); assert.ok(first < end - 1); await keys(p, 'ArrowRight'); assert.equal(await move(), first + 1); await keys(p, 'End'); assert.equal(await move(), end);
      const print = await file('Control+g'); assert.ok(names(print).some(n => /\.gcode$/.test(n))); await keys(p, 'Control+a', 'Delete'); await press(p, '#tab-prepare'); await listed(p); assert.equal(await count(p), 1, 'keys of the plate do nothing in the preview'); assert.ok(await text(p, '.parts')); return p;
    },
  };
};
