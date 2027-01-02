// The tests of looking inside: the picture is cut open, the print is not. Run by page.mjs.
import { has, idle, text, press, give, o, arrived } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, ready, gcodeOf, model }) => {
  /// the picture, small; how many of its points are other ones than in another
  const picture = async p => { await wait(150); await arrived(p); await wait(300); return p.evaluate(() => { const c = document.querySelector('#view'), d = document.createElement('canvas'); d.width = 200; d.height = 120; const g = d.getContext('2d'); g.drawImage(c, 0, 0, 200, 120); return [...g.getImageData(0, 0, 200, 120).data]; }); };
  const other = (a, b) => { let n = 0; for (let i = 0; i < a.length; i += 4) if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 24) n++; return n; };
  const to = async (p, v) => { await p.$eval('#inside', (e, v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }, v); await wait(150); await idle(p); };
  const body = g => g.split('\n').filter(l => /^G[0-3] /.test(l)).join('\n'), pressed = p => p.$eval('#plates-inside', e => e.getAttribute('aria-pressed'));
  return {
    async inside(b, s) {   // on the plate and in the preview; from another side; whole again; the print stays the same
      const p = await ready(b, s); await give(p, model('testpart.stl')); assert.equal(await p.$('#plates-inside'), null, 'not in Easy'); await mode(p, 'middle'); await slice(p); const print = body(gcodeOf(await take(b, p))), lines = await picture(p); await press(p, '#tab-prepare'); const whole = await picture(p); assert.equal(await pressed(p), 'false');
      await press(p, '#plates-inside'); await has(p, '#inside'); await idle(p); assert.equal(await p.$eval('#inside', e => e.value), '50'); const half = await picture(p); await p.screenshot({ path: `${o.shots}/inside.png` }); assert.ok(other(whole, half) > 250, `the cut is seen: ${other(whole, half)} points`);
      await to(p, 70); assert.match(await text(p, '#tool'), /70 %/); const more = await picture(p); assert.ok(other(half, more) > 80, `${other(half, more)}`);
      // turned: the cut stays where it is in the part until it is taken from here
      await p.$eval('#view', e => e.focus({ focusVisible: true })); for (let i = 0; i < 12; i++) await p.keyboard.press('ArrowLeft'); const turned = await picture(p); await press(p, '#inside-turn'); const again = await picture(p); assert.ok(other(turned, again) > 80, `${other(turned, again)}`);
      await press(p, '#tool-done'); await idle(p); assert.equal(await pressed(p), 'true', 'it stays, and that is seen'); assert.ok(other(await picture(p), again) < 400);
      await press(p, '#tab-preview'); await has(p, '#h-inside'); const cut = await picture(p); await p.screenshot({ path: `${o.shots}/inside-preview.png` }); await press(p, '#inside-whole'); await idle(p); const all = await picture(p); assert.ok(other(cut, all) > 250, `the lines are cut too: ${other(cut, all)}`); assert.equal(await p.$eval('#inside-whole', e => e.disabled), true);
      await to(p, 40); assert.ok(other(all, await picture(p)) > 80); assert.ok(await p.$eval('#go', e => /print|save/i.test(e.innerText)), 'the slice still counts'); assert.equal(body(gcodeOf(await take(b, p))), print, 'the same print'); assert.ok(lines.length);
      await mode(p, 'easy'); await press(p, '#tab-prepare'); const end = await picture(p); await mode(p, 'middle'); assert.equal(await pressed(p), 'false', 'Easy shows it whole'); assert.ok(end.length); return p;
    },
  };
};
