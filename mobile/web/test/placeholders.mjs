// The tests of the values that the slicer fills into own code. Run by page.mjs.
import { has, idle, text, press, give, o, soon } from './drive.mjs';
import { mode } from './settings.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export default ({ take, slice, ready, gcodeOf, model }) => {
  const code = p => p.$eval('#query', e => e.value), tap = async (p, id) => { await press(p, id); await wait(150); };
  const open = async (p, key) => { await press(p, 'label:has(#kind-printer)'); await wait(100); await idle(p); await p.$eval('#search', e => { e.focus(); e.select(); }); await p.keyboard.type(key); await wait(300); await idle(p); await p.waitForFunction(() => document.querySelector('[data-do^="code:printer:"]'), { timeout: 20e3 }); await p.$eval('[data-do^="code:printer:"]', e => e.click()); await has(p, 'dialog[open] #hold-open'); };
  return {
    async placeholders(b, s) {   // found by a word, explained, put in where the cursor stands; what was typed stays; and the print has the number in its place
      const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'pro'); await open(p, 'Layer change G-code'); const was = await code(p); await p.$eval('#query', e => { e.focus(); e.setSelectionRange(0, 0); }); await p.keyboard.type('; MINE \n'); await tap(p, '#hold-open'); await p.waitForFunction(() => document.querySelector('.holders li'), { timeout: 30e3 }); assert.equal(await code(p), '; MINE \n' + was, 'what was typed stays'); const groups = await p.$$eval('.holders > li > .group', l => l.map(e => e.innerText.trim())); console.log('  ' + groups.join(', ')); assert.ok(groups.length > 4 && groups.some(g => /Presets/.test(g)), 'the settings are among them');
      // one group opened by hand, then the search
      await p.type('#hold-find', 'layer_z'); await wait(150); await soon(async () => assert.equal(await p.$eval('#hold-find', e => e === document.activeElement), true)); await p.$$eval('.leaf button', l => l.find(e => e.innerText.trim() === 'layer_z').click()); await p.waitForFunction(() => document.querySelector('#hold-put') && !/^…$/.test(document.querySelector('.about p').innerText), { timeout: 20e3 }); console.log('  layer_z: ' + (await text(p, '.about p')).replace(/\\n/g, ' ')); assert.match(await text(p, '.about p'), /layer/i); await p.screenshot({ path: `${o.shots}/placeholders.png` });
      await p.$eval('#query', e => { e.focus(); e.setSelectionRange(7, 7); }); await tap(p, '#hold-put'); assert.equal(await code(p), '; MINE layer_z\n' + was); await p.evaluate(() => { const e = document.querySelector('#query'); e.value = e.value.replace('layer_z\n', '[layer_z]\n'); }); await tap(p, '#code-save'); await idle(p); await slice(p); const g = gcodeOf(await take(b, p)), l = [...g.matchAll(/^; MINE (.*)$/gm)].map(m => m[1]); assert.ok(l.length > 90 && l.every(x => /^[\d.]+$/.test(x)), l.slice(0, 3).join()); assert.equal(Number(l.at(-1)), 20);
      // a text that is no code has none of it
      await press(p, '#tab-prepare'); return p;
    },
  };
};
