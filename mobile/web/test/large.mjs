// The tests of drawings with very many lines (SVG): one that is a lot of work can be canceled within a second and done again, one that is too much is
// refused with a sentence. Run by page.mjs.
import { has, idle, text, press, give, o } from './drive.mjs';
import { mode } from './settings.mjs';
import { listen, call } from './work.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// waves side by side in one outline: the work grows with the square of them
const waves = n => { const f = path.join(o.tmp, `waves${n}.svg`); fs.writeFileSync(f, `<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><path d="M0 0${' c1 1 2 -2 3 0'.repeat(n)}"/></svg>`); return f; };

export default ({ ready, slice, parts }) => ({
  async manylines(b, s) {
    await listen((await b.pages())[0]); const p = await ready(b, s); await mode(p, 'middle'); const objects = async () => (await call(p, 'project.state')).objects.length;
    const begun = async f => { await (await p.$('#file')).uploadFile(f); await has(p, '#work-cancel'); };
    for (const after of [0, 500, 1500]) {
      await begun(waves(3000)); assert.match(await text(p, '#work'), /^Reading the drawing\s*Cancel$/); await wait(after);
      if (!after) await p.screenshot({ path: `${o.shots}/large-cancel.png` });
      const t = Date.now(); await press(p, '#work-cancel'); await p.waitForFunction(() => !document.querySelector('#work'), { polling: 20 }); const took = Date.now() - t; console.log(`  canceled ${after} ms after the button came: ${took} ms`);
      assert.ok(took < 1000 * Number(o.slow ?? 1), `canceled only after ${took} ms`); await idle(p); assert.equal(await objects(), 0, 'nothing is left of it');
    }
    await give(p, waves(400)); await idle(p); assert.equal(await objects(), 1, 'after that a drawing is opened as always');
    const t = Date.now(); await (await p.$('#file')).uploadFile(waves(50000)); await p.waitForFunction(() => /too many fine lines close together/.test(document.body.innerText), { timeout: 10e3 * Number(o.slow ?? 1) }); console.log(`  refused after ${Date.now() - t} ms`);
    await p.screenshot({ path: `${o.shots}/large-refused.png` }); assert.equal(await objects(), 1); return p;
  },
  async breaktest(b, s) {   // the useful object for comparing strengths: one mark for its three pieces, onto the plate, sliced
    const p = await ready(b, s); await press(p, '#tab-models'); await idle(p); if (!await p.$('#fold-objects')) return p; await press(p, '#fold-objects'); await has(p, '#shelf-search');
    await p.type('#shelf-search', 'break test'); await wait(150); await press(p, '#get-sizes-break_test'); await has(p, 'li.open input'); const words = await p.$$eval('li.open input', l => l.map(e => [e.id, e.value])); assert.deepEqual(words.map(w => w[1]), ['7', '50', 'A'], 'two sizes and one mark');
    await p.$eval(`#${words[2][0]}`, e => { e.scrollIntoView({ block: 'center' }); e.focus(); e.select(); }); await p.keyboard.type('B2'); await p.keyboard.press('Tab'); await wait(100); await p.screenshot({ path: `${o.shots}/breaktest-card.png` });
    await press(p, '#get-plate-break_test'); await wait(200); await idle(p); await press(p, '#tab-prepare'); await wait(200); await idle(p); const got = (await parts(p))[0]; console.log(`  ${got}`); assert.match(got, /^Break test 102\.7 × 67\.2 × 67\.2 mm/);
    await p.screenshot({ path: `${o.shots}/breaktest.png` }); await slice(p); await p.screenshot({ path: `${o.shots}/breaktest-sliced.png` }); return p;
  },
});
