// The tests of "Look inside" in the design tool: the part is cut open in the picture, and stays as it is. Run by page.mjs.
import { has, text, press, o, arrived } from './drive.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ ready }) => {
  const calm = async p => { await has(p, '#d-title'); for (let i = 0, same = 0, was = ''; i < 1200 && same < 4; i++) { const now = await p.evaluate(() => document.querySelector('.told[aria-busy]') ? '' : document.querySelector('#side').innerText + document.querySelector('#marks').innerHTML.length); same = now && now === was ? same + 1 : 0; was = now; await wait(60); } };
  const type = async (p, q, v) => { await has(p, q); await p.$eval(q, e => { e.focus(); e.select(); }); await p.keyboard.type(v); await p.keyboard.press('Enter'); await calm(p); };
  /// the picture, small; how many of its points are other ones than in another
  const picture = async p => { await wait(150); await arrived(p); await wait(300); return p.evaluate(() => { const c = document.querySelector('#view'), d = document.createElement('canvas'); d.width = 200; d.height = 120; const g = d.getContext('2d'); g.drawImage(c, 0, 0, 200, 120); return [...g.getImageData(0, 0, 200, 120).data]; }); };
  const other = (a, b) => { let n = 0; for (let i = 0; i < a.length; i += 4) if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 24) n++; return n; };
  const deep = p => p.$eval('#d-section-deep', e => e.value), said = p => text(p, '#d-section-to-text');
  return {
    async cutopen(b, s) {   // from three sides, typed, with the slider, the other half, whole again; the size and volume of the part stay
      const p = await ready(b, s); await press(p, '#tab-design'); await calm(p);
      assert.equal(await p.$('#d-inside'), null, 'nothing is there to look into'); await press(p, '#d-tool-box'); await calm(p);
      await type(p, '#d-value-width', '60'); await type(p, '#d-value-depth', '40'); await type(p, '#d-value-height', '20');
      const facts = () => text(p, '#side dl.facts'), before = await facts(), whole = await picture(p);
      await press(p, '#d-inside'); await calm(p); assert.equal(await deep(p), '20', 'through the middle'); const front = await picture(p); await p.screenshot({ path: `${o.shots}/cutopen.png` });
      assert.ok(other(whole, front) > 150, `${other(whole, front)}`); assert.ok(await p.$eval('#d-section-front', e => e.checked));
      await press(p, 'label:has(#d-section-side)'); await calm(p); assert.equal(await deep(p), '30'); const side = await picture(p); assert.ok(other(front, side) > 150, `${other(front, side)}`);
      await type(p, '#d-section-deep', '45'); assert.equal(await deep(p), '45'); assert.match(await said(p), /^45 mm/); const more = await picture(p); assert.ok(other(side, more) > 100, `${other(side, more)}`);
      // the slider: the number follows the hand, and the panel does not take it away from under it
      const r = await p.$eval('#d-section-to', e => { e.scrollIntoView({ block: 'center' }); const q = e.getBoundingClientRect(); return { x: q.x, y: q.y + q.height / 2, w: q.width }; }); await p.mouse.move(r.x + r.w * .75, r.y); await p.mouse.down();
      const seen = new Set(); for (let i = 0; i < 20; i++) { await p.mouse.move(r.x + r.w * (.75 - i * .025), r.y); await wait(40); seen.add(await said(p)); } await p.mouse.up(); await calm(p);
      assert.ok(seen.size > 5, [...seen].join()); const now = Number(await deep(p)); assert.ok(now > 10 && now < 25, `${now}`); await p.screenshot({ path: `${o.shots}/cutopen-side.png` });
      await press(p, '#d-section-flip'); await calm(p); assert.ok(Math.abs(Number(await deep(p)) - (60 - now)) < .11, await deep(p));
      assert.equal(await facts(), before, 'the part is as it was'); await press(p, '#d-section-off'); await calm(p); assert.ok(other(whole, await picture(p)) < 40, 'whole again'); assert.equal(await p.$('#d-section-deep'), null);
      return p;
    },
  };
};
