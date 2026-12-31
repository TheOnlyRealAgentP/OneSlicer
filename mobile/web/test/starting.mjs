// Measures how long the page takes to start on a slow computer with a slow line: the first visit, and the one after it, when all of it is in the
// browser's storage. Tells what the engine was asked for in that time, and when the page stood still.
// usage: node starting.mjs --chrome PATH --page DIR --models DIR --tmp DIR --shots DIR [--slow 2.5] [--cores 8] [--memory 4] [--mbit 5] [--latency 80] [--kind st]
import { serve, browser, open, has, idle, printer, o } from './drive.mjs';
import path from 'node:path';
import { spawn, execFileSync } from 'node:child_process';

const wait = ms => new Promise(r => setTimeout(r, ms)), put = (k, v) => console.log(`  ${k}: ${typeof v === 'object' ? JSON.stringify(v) : v}`), slow = Number(o.slow ?? 2.5);
const s = await serve(o.page), b = await browser({ width: 1366, height: 625, args: o.gpu ? ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] : [] }), p0 = (await b.pages())[0];
s.rate = Number(o.mbit ?? 5) * 125000; s.latency = Number(o.latency ?? 80);
const programs = () => { const kids = {}; for (const l of execFileSync('ps', ['-eo', 'pid,ppid']).toString().split('\n').slice(1)) { const [a, c] = l.trim().split(/\s+/).map(Number); (kids[c] ??= []).push(a); } const all = x => [x, ...(kids[x] ?? []).flatMap(all)]; return all(b.process().pid); };
// new programs of the browser are slowed, too, soon after they have started
let brake = null, known = ''; const watch = setInterval(() => { const l = programs().map(String); if (l.join() === known || slow <= 1) return; known = l.join(); const old = brake; brake = spawn('python3', [path.join(import.meta.dirname, 'slow.py'), String(slow), ...l], { stdio: 'ignore' }); old?.kill(); }, 400);
await p0.evaluateOnNewDocument((memory, cores) => {
  Object.defineProperty(navigator, 'deviceMemory', { get: () => memory }); Object.defineProperty(navigator, 'hardwareConcurrency', { get: () => cores });
  window.long = []; new PerformanceObserver(l => { for (const e of l.getEntries()) window.long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ entryTypes: ['longtask'] });
  // what the engine is asked for, and when it has answered
  window.asked = []; const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); if (!/worker\.js/.test(a[0])) return; const send = this.postMessage.bind(this), open = new Map(); this.postMessage = (m, ...r) => { if (m?.id) open.set(m.id, [m.cmd ?? `${m.type} ${m.name ?? ''}`, performance.now()]); send(m, ...r); };
    this.addEventListener('message', ({ data: m }) => { if (m.event === 'loaded') window.loaded = [Math.round(performance.now()), JSON.parse(m.data)]; let id = m.id; if (m.event === 'result') try { id = JSON.parse(m.data).id; } catch {} const q = open.get(id); if (q) { window.asked.push([q[0], Math.round(q[1]), Math.round(performance.now() - q[1])]); open.delete(id); } }); } };
}, Number(o.memory ?? 4), Number(o.cores ?? 8));
const began = Date.now(), at = () => Number(((Date.now() - began) / 1000).toFixed(1));
const facts = async (p, name) => {
  const f = await p.evaluate(() => ({ origin: performance.timeOrigin, paint: performance.getEntriesByName('first-contentful-paint')[0]?.startTime, long: window.long, asked: window.asked, loaded: window.loaded, now: performance.now() }));
  put(`${name}: engine there after`, `${(f.loaded[0] / 1000).toFixed(1)} s, ${JSON.stringify(f.loaded[1].marks)}`);
  put(`${name}: the engine's work`, `${f.asked.length} orders, ${(f.asked.reduce((n, a) => n + a[2], 0) / 1000).toFixed(1)} s`); put(`${name}: the longest`, f.asked.sort((a, b) => b[2] - a[2]).slice(0, 14).map(a => `${a[0]} ${a[2]} ms at ${(a[1] / 1000).toFixed(1)}`).join(', '));
  put(`${name}: the page stood still`, f.long.filter(l => l[1] > 100).map(l => `${l[1]} ms at ${(l[0] / 1000).toFixed(1)}`).join(', ') || 'never longer than 100 ms');
};
const q = o.kind ? `?kind=${o.kind}` : '', p = await open(b, s.url, q);
await has(p, 'dialog[open] #query', 600e3); put('first visit: something to see', `${((await p.evaluate(() => performance.timeOrigin + performance.getEntriesByName('first-contentful-paint')[0]?.startTime) - began) / 1000).toFixed(1)} s`); put('first visit: first question', `${at()} s, ${(s.sent / 1e6).toFixed(1)} MB`);
await printer(p, 'a1', 'Bambu Lab A1'); await idle(p, 900e3); await has(p, '#drop', 300e3); put('first visit: ready for a model', `${at()} s, ${(s.sent / 1e6).toFixed(1)} MB`); await facts(p, 'first visit');
// what comes afterwards for the visits without a network
for (let n = -1, same = 0; same < 8; await wait(500)) { same = s.sent === n ? same + 1 : 0; n = s.sent; } put('all of it is kept', `${at() - 4} s, ${(s.sent / 1e6).toFixed(1)} MB`);
for (const n of ['second visit', 'third visit']) { const t = Date.now(); s.sent = 0; await p.goto(s.url + q); await has(p, '#drop', 300e3); await idle(p, 600e3); put(`${n}: ready`, `${((Date.now() - t) / 1000).toFixed(1)} s, ${(s.sent / 1e6).toFixed(2)} MB`); await facts(p, n); await wait(3000); }
clearInterval(watch); brake?.kill(); await wait(50); for (const i of programs()) try { process.kill(i, 'SIGCONT'); } catch {} await b.end(); s.stop(); process.exit(0);
