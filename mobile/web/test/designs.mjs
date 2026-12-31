// The design tool in the engine, without the page: every lesson is done by its own instructions, each step is timed, and the parts are compared
// with those of a computer. usage: node designs.mjs --chrome PATH --page DIR (made with --trial) --tmp DIR [--kind mt|st] [--threads N] [--font FILE] [--with FILE] [--json FILE]
// --with: the lines of "cargo run --release --example lessons" in src/cadkit
import { serve, browser, PREFIX, o } from './drive.mjs';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const s = await serve(o.page), b = await browser();
const p = (await b.pages())[0]; p.log = []; p.on('console', m => p.log.push(m.text())); p.on('pageerror', e => p.log.push('page error: ' + e.message));
let bad = 0;
try {
  await p.goto(s.url + `?${o.kind ? `kind=${o.kind}&` : ''}${o.threads ? `threads=${o.threads}` : ''}`, { waitUntil: 'load' });
  await p.waitForFunction('window.isReady || window.died', { timeout: 300e3, polling: 100 });
  const start = await p.evaluate('window.numbers'); console.log('start', JSON.stringify(start));
  if (o.font) await p.evaluate(async d => { await engine.write('/data/letters.ttf', await (await fetch('data:;base64,' + d)).arrayBuffer()); }, fs.readFileSync(o.font).toString('base64'));
  const before = await p.evaluate(() => engine.heap());
  const got = await p.evaluate(async () => {
    const say = c => engine.call('cad.call', c), out = [];
    let t = performance.now(); await say({ do: 'prepare', font: '/data/letters.ttf', folder: '/data/design' }); out.first = performance.now() - t;
    const list = window.lessons = await say({ do: 'lessons' });
    for (const l of list) {
      let s = await say({ do: 'lesson', id: l.id, at: 0 }), slowest = 0, whole = 0; const volumes = [];
      for (let n = 0; n < l.steps.length; n++) {   // a step that is skipped is done by the lesson
        t = performance.now(); await say({ do: 'lesson_next' }); s = await say({ do: 'settle', seconds: 120 }); const ms = performance.now() - t;
        whole += ms; slowest = Math.max(slowest, ms); volumes.push(Math.round(s.volume * 1000) / 1000);
      }
      out.push({ id: l.id, volumes: volumes.slice(0, -1), ms: Math.round(whole), slowest: Math.round(slowest) });
    }
    return { first: out.first, lessons: out };
  });
  const after = await p.evaluate(() => engine.heap());
  const theirs = o.with ? Object.fromEntries(fs.readFileSync(o.with, 'utf8').trim().split('\n').map(l => JSON.parse(l)).map(l => [l.id, l])) : {};
  for (const l of got.lessons) {
    const t = theirs[l.id]; let same = true; if (t) try { assert.deepEqual(l.volumes, t.volumes); } catch { same = false; bad++; }
    console.log(`${same ? 'ok    ' : 'OTHER '} ${l.id}: ${l.ms} ms, slowest step ${l.slowest} ms${t ? `; computer ${t.ms} ms, ${t.slowest} ms` : ''}${same ? '' : `\n  ${l.volumes}\n  ${t.volumes}`}`);
  }
  console.log(`first question ${Math.round(got.first)} ms, memory ${Math.round(before / 1048576)} > ${Math.round(after / 1048576)} MB`);
  if (o.json) fs.writeFileSync(o.json, JSON.stringify({ start, ...got, before, after }));
} catch (e) { bad++; console.log('ERROR', e.message); }
console.log(p.log.slice(-6).join('\n').slice(0, 1500)); await b.end(); s.stop(); process.exit(bad ? 1 : 0);
