// What the engine makes of every printer with every nozzle, as one line for each: to compare two versions of the page, or two ways.
// usage: node all_printers.mjs --chrome PATH --page DIR --tmp DIR --models DIR --way setup|only --out FILE [--part 0/4] [--fresh 1] [--show "Maker|Model|0.4"]
//   --fresh: each printer as the first one after the engine has started (as at a visit); otherwise after another printer (as when it is changed)
//   --more 1: goes on with a file that was not finished
//   --show: all of it for one printer, as JSON, to see what differs
import { serve, browser, has, idle, o } from './drive.mjs';
import { listen, call, send, stacks } from './work.mjs';
import { setup, only, nozzle, all } from './chosen.mjs';
import fs from 'node:fs';
import crypto from 'node:crypto';

const s = await serve(o.page), b = await browser(); let p = null;
// a new page each time; a printer may come with a question of the engine, like the one about firmware retraction: always the first answer
const begin = async () => { const old = await b.pages(); p = await b.newPage(); for (const x of old) await x.close().catch(() => {}); await listen(p); await p.evaluateOnNewDocument(() => setInterval(() => document.querySelector('dialog[open] .answers button')?.click(), 200)); await p.goto(s.url, { waitUntil: 'load' }); await has(p, 'dialog[open] #query', 300e3); await idle(p, 300e3); }; await begin();
const [part, parts] = String(o.part ?? '0/1').split('/').map(Number), way = { setup, only }[o.way]; if (!way) throw new Error('--way setup or only');
const brands = await p.evaluate(async () => (await (await fetch(new URL('brands.json', document.querySelector('script[type=module]').src))).json()).map(b => [b.id, b.models]));
let list = brands.flatMap(([maker, models]) => models.flatMap(([model, nozzles]) => (o.fresh ? nozzles.slice(0, 1) : nozzles).map(n => [maker, model, n])));
if (o.show) list = list.filter(x => x.join('|') === o.show); else { const mine = [...new Set(list.map(x => x[0]))].filter((_, i) => i % parts === part); list = list.filter(x => mine.includes(x[0])); }
const had = o.more && fs.existsSync(o.out) ? new Set(fs.readFileSync(o.out, 'utf8').split('\n').filter(l => / .*=/.test(l) && !/ error=/.test(l)).map(l => l.slice(0, l.indexOf(' state=')))) : new Set(); if (had.size) { fs.writeFileSync(o.out, fs.readFileSync(o.out, 'utf8').split('\n').filter(l => l && !/ error=/.test(l)).join('\n') + '\n'); list = list.filter(x => !had.has(x.join('|'))); console.log(`${had.size} are there, ${list.length} to do`); }
const pack = name => send(p, { type: 'pack', name }), out = fs.createWriteStream(o.out, { flags: o.more ? 'a' : 'w' }), sum = v => crypto.createHash('sha256').update(JSON.stringify(v)).digest('hex').slice(0, 16); let maker = '', took = 0, n = 0; const watched = f => Promise.race([f(), new Promise((_, no) => setTimeout(no, 60e3, new Error('no answer')))]);
for (const [m, model, want] of list) {
  // a maker that was there once stays there: with many of them every step would take longer than the one before
  if (o.fresh || m !== maker) { if (n) await begin(); maker = m; await pack(m); if (!o.fresh) await pack('Geeetech'); }
  let r; try { r = await watched(async () => { if (!o.fresh) await way(p, ...(m === 'Geeetech' ? ['Geeetech', 'Geeetech A20', '0.4'] : ['Geeetech', 'Geeetech A10 M', '0.4'])); const t = Date.now(); await way(p, m, model, want); await nozzle(p, want); took += Date.now() - t; return all(p); }); } catch (e) { r = { error: String(e.message).slice(0, 200) }; }
  // the engine does not answer any more: where does it stand? Then it begins anew with the next one
  if (r.error === 'no answer') { console.log(`NO ANSWER at ${m}, ${model}, ${want}, after ${n} others`); await stacks(p); maker = ''; }
  n++; if (o.show) out.write(JSON.stringify(r, null, 1)); else out.write(`${m}|${model}|${want} ${Object.entries(r).map(([k, v]) => `${k.replace(/[ ,]+/g, '_')}=${sum(v)}`).join(' ')}${r.error ? ' ' + r.error : ''}\n`); if (n % 50 === 0) console.log(`${n} of ${list.length}, ${m}, on average ${Math.round(took / n)} ms`);
}
await new Promise(ok => out.end(ok)); console.log(`${n} done, on average ${Math.round(took / Math.max(1, n))} ms`); await b.end(); s.stop(); process.exit(0);
