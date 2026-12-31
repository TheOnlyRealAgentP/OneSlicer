// The tests of "Compare" on the page. Run by page.mjs. The table is tested in lookkit/src/compare.rs; here a real plate is sliced with several
// settings: the project stays as it is, what is taken gives the numbers that were compared, and it can be stopped.
import { browser, open, has, idle, text, press, printer, give, saved, o } from './drive.mjs';
import { listen, call } from './work.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));

export default ({ slice, model, ready }) => {
  const done = async p => p.waitForFunction(() => !document.querySelector('#tries-stop') && document.querySelectorAll('.tries tbody tr').length > 1, { timeout: 600e3 });
  const rows = p => p.$$eval('.tries tbody tr', l => l.map(r => ({ name: r.querySelector('th b').innerText, now: !!r.querySelector('.is-now'), v: [...r.querySelectorAll('td b')].map(b => b.innerText.replace(/^the least,\s*/, '').trim()), d: [...r.querySelectorAll('td small')].map(b => b.innerText.trim()) })));
  const facts = async p => { const t = await text(p, '#side'); return { min: t.match(/^\s*(?:(\d+) h )?(\d+) min/m)?.[0].trim(), g: Number(t.match(/([\d.]+) g/)[1]) }; };
  return {
    async compare(b, s) {   // Fine, Standard and Fast; then strengths, one of them is taken
      const at = await browser({ language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl')); await slice(p); const first = await facts(p);
        await press(p, '#cost'); await press(p, '#cost-compare'); await has(p, 'dialog[open] .tries'); await p.waitForFunction(() => document.querySelectorAll('.tries tbody tr').length === 3); let r = await rows(p); assert.deepEqual(r.map(x => [x.name, x.now]), [['Fine', false], ['Standard', true], ['Fast', false]]); assert.match(r[1].v[1], new RegExp(`^${first.g} g`), 'the plate is sliced already: that counts');
        await press(p, '#tries-go'); await done(p); r = await rows(p); await p.screenshot({ path: `${o.shots}/compare.png` }); for (const x of r) { assert.match(x.v[0], /min/); assert.match(x.v[1], /[\d.]+ g/); assert.match(x.v[2], /\$0\.\d\d/); } assert.match(r[0].d[0], /^\+\d+ min$/, 'finer takes longer'); assert.equal(r[1].d[0], '');
        await press(p, '#dialog-close'); await wait(200); assert.deepEqual(await facts(p), first, 'nothing about the project changed'); assert.equal(await p.evaluate(() => document.body.innerText.includes('before the change')), false);
        await press(p, '#cost'); await p.evaluate(() => { document.querySelector('#cost-compare').click(); document.querySelector('#tries-strength').click(); document.querySelector('#tries-go')?.click(); });   // faster than the engine says what is set
        await p.waitForFunction(() => document.querySelector('.tries tbody')?.innerText.includes('Strong')); assert.doesNotMatch(await text(p, '.tries'), /\b0 walls/); if (!await p.$('#tries-stop'))  await press(p, '#tries-go'); await done(p); r = await rows(p); const strong = r.find(x => x.name === 'Strong'); assert.match(strong.d[1], /^\+/);
        const i = r.indexOf(strong); await press(p, `#use-${i}`); await p.waitForFunction(() => !document.querySelector('dialog[open]')); await idle(p); await p.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('.main.stop'), { timeout: 300e3 }); await idle(p); const now = await facts(p); assert.match(strong.v[1], new RegExp(`^${now.g} g`), 'what was compared is what comes out'); assert.equal(now.min, strong.v[0]);
        assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
    async comparemany(b, s) {   // nine parts, sliced on several threads at once, eight times: all of them tell how far they are (core/tests/scripts/compare_many.steps)
      await listen((await b.pages())[0]); const p = await ready(b, s); await p.evaluate(() => { window.states = []; window.engineWorker.addEventListener('message', e => { if (e.data.event === 'compare') window.states.push(JSON.parse(e.data.data)); if (e.data.event === 'died') window.states.push({ died: e.data.data }); }); });
      await (await p.$('#file')).uploadFile(...['cube20', 'testpart', 'cube20', 'testpart', 'cube20', 'testpart', 'cube20', 'testpart', 'cube20'].map(n => `${o.models}/${n}.stl`)); await p.waitForFunction(() => /9/.test(document.querySelector('#info')?.innerText ?? '') || document.querySelectorAll('#side [data-do^="pick:"], .parts li').length >= 9, { timeout: 60e3 }).catch(() => {}); await idle(p); const n = (await call(p, 'project.state')).objects.length; assert.equal(n, 9); await call(p, 'arrange', {}); await call(p, 'config.set', { type: 'print', key: 'enable_support', value: '1' });
      for (let i = 0; i < 8; i++) { await call(p, 'compare.slice', { plate: 0, id: String(i), values: { wall_loops: String(2 + i % 3) } }); await p.waitForFunction(i => window.states.some(x => x.died || x.id === String(i) && ['done', 'error', 'canceled'].includes(x.state)), { timeout: 300e3, polling: 60 }, i); const l = await p.evaluate(i => window.states.filter(x => x.died || x.id === String(i)).at(-1), i); assert.equal(l.state, 'done', JSON.stringify(l).slice(0, 300)); }
      assert.equal((await call(p, 'project.state')).objects.length, 9); return p;
    },
    async comparestop(b, s) {   // stopped in the middle, closed in the middle: the project can be used right after it; presets of one's own choice; a phone
      const at = await browser({ width: 390, height: 844, touch: true, language: 'en-US' });
      try {
        const p = await open(at, s.url); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('3DBenchy.stl')); await press(p, '#go2'); await p.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('.main.stop'), { timeout: 300e3 }); await idle(p); await press(p, '#cost'); await press(p, '#cost-compare'); await has(p, '.tries'); await p.waitForFunction(() => document.querySelectorAll('.tries tbody tr').length === 3); await press(p, '#tries-go'); await has(p, '#tries-stop'); await wait(400); await press(p, '#tries-stop'); await done(p); assert.ok(await p.$('#tries-go')); await p.screenshot({ path: `${o.shots}/compare-390.png` });
        assert.ok(await p.evaluate(() => { const d = document.querySelector('.tries'); return d.scrollWidth <= d.clientWidth + 1; })); await press(p, 'label:has(> #tries-own)'); await has(p, '#try-0'); await press(p, '#try-0'); await wait(100); await press(p, '#try-1'); await p.waitForFunction(() => document.querySelectorAll('.tries tbody tr').length >= 2); await press(p, '#tries-go'); await has(p, '#tries-stop'); await wait(300); await press(p, '#dialog-close'); await wait(300);
        await p.waitForFunction(() => document.body.dataset.busy === '', { timeout: 120e3 }); await press(p, '#go2'); await saved(at); assert.deepEqual(p.log.filter(l => /page error|panicked/.test(l)), []);
      } finally { await at.end(); }
      return open(b, s.url);
    },
  };
};
