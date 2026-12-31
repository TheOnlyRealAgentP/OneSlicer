// Measures the page as a school's Chromebook has it: an ASUS C204 or C214 with a Celeron N4020, two cores of a quarter of the speed of a new laptop's,
// a chip for graphics with 12 units, 4 GB, 1366x768 of which the browser leaves 625. Whoever starts this gives it two cores and 4 GB (taskset, systemd-run);
// here every program of the browser is stopped for a part of the time, so that both cores are slower by --slow. The graphics chip cannot be slowed: what
// "one whole picture" takes on it has to be multiplied by hand. Without --gpu the processor draws, as in a browser that has no driver for its chip.
// usage: node chromebook.mjs --chrome PATH --page DIR --models DIR --tmp DIR --shots DIR
//   [--slow 2.5] [--cores 2] [--model FILE] [--layer 0.2] [--copies N] [--scale 1] [--gpu 1] [--kind st] [--width 1366 --height 625] [--profile FILE]
//   [--json FILE] [--sliceslow 1] [--quick 1] [--shortest 1] [--draws 1]
import { serve, browser, open, has, idle, press, printer, give, o } from './drive.mjs';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { spawn, execFileSync } from 'node:child_process';

const wait = ms => new Promise(r => setTimeout(r, ms)), out = {}, put = (k, v) => { out[k] = v; console.log(`  ${k}: ${typeof v === 'object' ? JSON.stringify(v) : v}`); };
const args = o.gpu ? ['--use-angle=gl-egl', '--ignore-gpu-blocklist', '--enable-gpu'] : [], width = Number(o.width ?? 1366), height = Number(o.height ?? 625);
const s = await serve(o.page), b = await browser({ width, height, args: [...args, '--enable-features=SharedArrayBuffer'] }), p = (await b.pages())[0];
await p.setViewport({ width, height, deviceScaleFactor: Number(o.scale ?? 1) });
await p.evaluateOnNewDocument((m, cores) => {
  if (m) Object.defineProperty(navigator, 'deviceMemory', { get: () => m });
  Object.defineProperty(navigator, 'hardwareConcurrency', { get: () => cores });
  const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a); if (/worker\.js/.test(a[0])) window.engineWorker = this; } };
  window.long = []; new PerformanceObserver(l => { for (const e of l.getEntries()) window.long.push([Math.round(e.startTime), Math.round(e.duration)]); }).observe({ entryTypes: ['longtask'] });
}, Number(o.memory ?? 4), Number(o.cores ?? 2));
/// all programs of this browser, by their numbers
const programs = () => { const kids = {}; for (const l of execFileSync('ps', ['-eo', 'pid,ppid']).toString().split('\n').slice(1)) { const [a, c] = l.trim().split(/\s+/).map(Number); (kids[c] ??= []).push(a); } const all = x => [x, ...(kids[x] ?? []).flatMap(all)]; return all(b.process().pid); };
/// memory of the browser in MB, for each kind of its programs; what several share is counted for each by its part
const rss = () => { const l = { all: 0 }; for (const i of programs()) try { const kind = fs.readFileSync(`/proc/${i}/cmdline`, 'utf8').match(/--type=([a-z-]+)/)?.[1] ?? 'browser', mb = Number(fs.readFileSync(`/proc/${i}/smaps_rollup`, 'utf8').match(/^Pss:\s+(\d+)/m)[1]) / 1024; l[kind] = Math.round((l[kind] ?? 0) + mb); l.all = Math.round(l.all + mb); } catch {} return l; };
/// What all of them have used of the processor, in ms: on a computer that is busy with other things this says more than the clock.
const cpu = () => { let n = 0; for (const i of programs()) try { const f = fs.readFileSync(`/proc/${i}/stat`, 'utf8').split(') ')[1].split(' '); n += Number(f[11]) + Number(f[12]); } catch {} return n * 10; };
let brake = null; const slower = n => { brake?.kill(); brake = n > 1 ? spawn('python3', [path.join(import.meta.dirname, 'slow.py'), String(n), ...programs().map(String)], { stdio: 'ignore' }) : null; };
const slow = Number(o.slow ?? 2.5), secs = t => Number(((performance.now() - t) / 1000).toFixed(2));
const engine = () => p.workers().find(w => /\/worker\.js/.test(w.url())), peek = () => engine().evaluate(() => { const v = self.inside().view; return { ...self.peek(), drawn: v?.frames, ms: v?.ms, scale: v?.scale }; });
const q = o.kind ? `?kind=${o.kind}` : '';
if (o.slowstart) slower(slow);
let t = performance.now(); await open(b, s.url, q); await has(p, 'dialog[open] #query', 600e3); put('start, first question', secs(t)); await printer(p, 'a1', 'Bambu Lab A1'); await idle(p, 900e3); put('start, usable', secs(t));
put('memory at the start, MB', rss()); await give(p, o.model ? path.resolve(o.models, o.model) : path.join(o.models, '3DBenchy.stl')); await idle(p, 900e3);
if (o.layer) await p.evaluate(v => { const w = window.engineWorker; w.postMessage({ type: 'call', id: 990001, cmd: 'config.set', args: { type: 'print', key: 'layer_height', value: v } }); }, String(o.layer)), await wait(1500), await idle(p);
if (o.copies) { for (let i = 1; i < Number(o.copies); i++) { await p.evaluate(() => { const e = document.createElement('button'); e.dataset.do = 'copy'; document.querySelector('#stage').append(e); e.click(); e.remove(); }); await wait(300); await idle(p); } await p.evaluate(() => { const e = document.createElement('button'); e.dataset.do = 'arrange'; document.querySelector('#stage').append(e); e.click(); e.remove(); }); await wait(500); await idle(p, 600e3); }
put('renderer', await engine().evaluate(() => { const g = self.inside().view.gl, G = self.inside().engine.GL.contexts[g].GLctx, d = G.getExtension('WEBGL_debug_renderer_info'); return d ? G.getParameter(d.UNMASKED_RENDERER_WEBGL).slice(0, 80) : '?'; }));
/// sliced at full speed: this is not what is measured here
await p.evaluate(() => { window.ends = null; window.engineWorker.addEventListener('message', e => { if (e.data.event === 'slice_finished' && !window.ends) window.ends = performance.now(); if (e.data.event === 'preview') window.pace = JSON.parse(e.data.data).pace; if (e.data.event === 'preview' && window.ends) (window.previews ??= []).push(Math.round(performance.now() - window.ends)); }); });
if (o.draws) await engine().evaluate(() => { const e = self.inside().engine, f = e._web_view_draw; self.draws = []; e._web_view_draw = () => { const t = performance.now(), r = f(); self.draws.push([Math.round(performance.timeOrigin + t), Math.round(performance.now() - t), r]); return r; }; });
let prof = null; const profile = async () => { const c = engine().client; await c.send('Profiler.enable'); await c.send('Profiler.setSamplingInterval', { interval: 1000 }); await c.send('Profiler.start'); prof = async () => { const { profile } = await c.send('Profiler.stop'); fs.writeFileSync(o.profile, JSON.stringify(profile)); }; };
if (o.profile && o.shortest) await profile();
const sliceSlow = !!o.sliceslow; if (!o.slowstart && !sliceSlow) slower(1); else slower(slow); t = performance.now(); await press(p, '#go');
if (!sliceSlow) { await p.waitForFunction(() => { const x = document.querySelector('#go')?.innerText ?? ''; const m = x.match(/(\d+)\s*%/); return m && Number(m[1]) >= 70 || window.ends; }, { timeout: 900e3, polling: 20 }).catch(() => {}); slower(slow); }
await p.waitForFunction(() => window.ends, { timeout: 1800e3, polling: 20 }); put('slicing', secs(t)); put('memory when sliced, MB', rss());
/// the picture shows the layers when the engine has told of them and has nothing left to draw
const shown = async () => { for (;;) { const v = await peek(), ready = await p.evaluate(() => document.body.dataset.tab === 'preview' && !document.querySelector('#scale')?.hidden && !document.querySelector('.busy.slowly')); if (ready && !v.due && !v.queue.length) return; await wait(20); } };
await shown(); put('preview after slicing', Number(((await p.evaluate(() => performance.now() - window.ends)) / 1000).toFixed(2))); if (o.draws) { const end = await p.evaluate(() => performance.timeOrigin + window.ends); put('drawn: after the slice, for so long, again', (await engine().evaluate(() => self.draws)).map(d => [Math.round(d[0] - end), d[1], d[2]]).filter(d => d[0] > -200)); }
put('lines told after ms', await p.evaluate(() => window.previews)); await wait(800);
const facts = await p.evaluate(() => document.querySelector('#layer')?.max); put('layers', Number(facts) + 1); await p.screenshot({ path: `${o.shots}/cb-rest.png` });
const settle = async () => { for (let same = 0; same < 6;) { const v = await peek(); same = v.due || v.queue.length ? 0 : same + 1; await wait(50); } };
/// One picture, from the first order until every point of it is there: the full one, or the light one that is drawn while something moves. With its points.
const one = light => engine().evaluate(light => {
  const { engine: e, view: v } = self.inside(), g = e.GL.contexts[v.gl].GLctx, px = new Uint8Array(4), end = () => g.readPixels(0, 0, 1, 1, g.RGBA, g.UNSIGNED_BYTE, px), tell = m => { const p = e.stringToNewUTF8(JSON.stringify(m)); e._web_view_do(p); e._free(p); };
  e.GL.makeContextCurrent(v.gl); tell({ do: 'preview_set', set: { light } }); if (light === 1) tell({ do: 'orbit', x: 0, y: 0 }); const t0 = performance.now(); e._web_view_draw(); end(); const first = performance.now() - t0, l = [];
  for (let i = 0; i < 3; i++) { if (light === 1) tell({ do: 'orbit', x: 0, y: 0 }); const t = performance.now(); e._web_view_draw(); end(); l.push(performance.now() - t); }
  const w = g.drawingBufferWidth, h = g.drawingBufferHeight, all = new Uint8Array(w * h * 4); g.readPixels(0, 0, w, h, g.RGBA, g.UNSIGNED_BYTE, all); tell({ do: 'preview_set', set: { light: 0 } }); v.due = true; let s = ''; for (let i = 0; i < all.length; i += 32768) s += String.fromCharCode(...all.subarray(i, i + 32768));
  return { first: Math.round(first), ms: Math.round(l.sort((a, b) => a - b)[1] * 10) / 10, w, h, all: btoa(s) }; }, light);
/// a picture of the engine as a PNG file; its lowest line comes first
const png = (f, { w, h, all }) => { const a = Buffer.from(all, 'base64'), raw = Buffer.concat(Array.from({ length: h }, (_, y) => Buffer.concat([Buffer.from([0]), a.subarray((h - 1 - y) * w * 4, (h - y) * w * 4)]))), chunk = (t, d) => { const c = Buffer.concat([Buffer.from(t), d]), n = Buffer.alloc(4), s = Buffer.alloc(4); n.writeUInt32BE(d.length); s.writeUInt32BE(zlib.crc32(c)); return Buffer.concat([n, c, s]); }, head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 6, 0, 0, 0], 8); fs.writeFileSync(f, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))])); };
const both = async name => { const l = {}; for (const [k, v] of [['full', 2], ['light', 1]]) { const c = cpu(), r = await one(v); l[k] = r; put(`${name}, ${k} picture`, { ms: r.ms, 'the first': r.first, 'ms of the processor': Math.round((cpu() - c) / 4) }); png(`${o.shots}/cb-${name.replaceAll(' ', '-')}-${k}.png`, r); } const a = Buffer.from(l.full.all, 'base64'), z = Buffer.from(l.light.all, 'base64'); let sum = 0, off = 0, n = 0; for (let i = 0; i < a.length; i += 4) { const d = Math.max(Math.abs(a[i] - z[i]), Math.abs(a[i + 1] - z[i + 1]), Math.abs(a[i + 2] - z[i + 2])); sum += d; if (d > 40) off++; if (d) n++; } put(`${name}, light beside full`, { 'points that differ clearly, %': Number((off / (a.length / 4) * 100).toFixed(2)), 'on average, of 255': Number((sum / Math.max(1, n)).toFixed(1)) }); };
/// Pictures in a second while something is moved with every picture of the page, as the browser passes on what a hand does.
const rate = async (name, kind, ms = 4000) => {
  await settle(); const a = await peek(), busy = cpu(), r = await p.evaluate((kind, ms) => new Promise(ok => {
    window.long.length = 0; const v = document.querySelector('#view'), q = v.getBoundingClientRect(), id = 7, t0 = performance.now(); let n = 0, last = t0, worst = 0;
    const at = i => [q.width / 2 + 120 * Math.sin(i / 14), q.height / 2 + 30 * Math.cos(i / 14)], send = (type, i) => { const [x, y] = at(i); v.dispatchEvent(new PointerEvent(type, { pointerId: id, pointerType: 'mouse', isPrimary: true, bubbles: true, cancelable: true, button: type === 'pointermove' ? -1 : 0, buttons: type === 'pointerup' ? 0 : 1, clientX: q.x + x, clientY: q.y + y })); };
    v.setPointerCapture = () => {}; const range = kind === 'layer' || kind === 'move' ? document.querySelector('#' + kind) : null; if (kind === 'turn') send('pointerdown', 0);
    const step = t => { n++; worst = Math.max(worst, t - last); last = t; if (t - t0 > ms) { if (kind === 'turn') send('pointerup', n); if (range) range.dispatchEvent(new Event('change', { bubbles: true })); return ok({ steps: n, worst: Math.round(worst), long: [window.long.length, Math.max(0, ...window.long.map(x => x[1]))] }); }
      if (kind === 'turn') send('pointermove', n); else if (kind === 'zoom') v.dispatchEvent(new WheelEvent('wheel', { deltaY: n % 60 < 30 ? -40 : 40, bubbles: true, cancelable: true, clientX: q.x + q.width / 2, clientY: q.y + q.height / 2 }));
      else { range.value = Math.round(range.max * (.55 + .4 * Math.cos(n / 20))); range.dispatchEvent(new Event('input', { bubbles: true })); } requestAnimationFrame(step); };
    requestAnimationFrame(step); }), kind, ms), z = await peek();
  const sec = ms / 1000; put(name, { points: await engine().evaluate(() => self.inside().view.moving), 'pictures a second': Number(((z.drawn - a.drawn) / sec).toFixed(1)), 'orders for one, ms': Math.round((z.ms - a.ms) / Math.max(1, z.drawn - a.drawn)), 'processor for one, ms': Math.round((cpu() - busy) / Math.max(1, z.drawn - a.drawn)), 'page a second': Math.round(r.steps / sec), 'page stood still, ms': r.worst, 'long tasks': r.long }); const t2 = performance.now(); await settle(); put(`${name}: at rest after`, secs(t2)); };
if (!o.shortest) {
await both('whole print');
{ const max = Number(await p.$eval('#layer', e => e.max)); const to = async v => { await p.$eval('#layer', (e, v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }, v); await wait(300); await settle(); }; put('counted', await p.evaluate(() => window.pace)); if (o.close) { await p.evaluate(() => { const v = document.querySelector('#view'), q = v.getBoundingClientRect(); for (let i = 0; i < 14; i++) v.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true, cancelable: true, clientX: q.x + q.width * .5, clientY: q.y + q.height * .45 })); }); await wait(900); await settle(); await both('from near'); put('counted near', await p.evaluate(() => window.pace)); } await to(Math.round(max * .6)); await both('cut at a layer'); await to(0); await both('one layer only, so mostly the plate'); await to(max); }
}
if (o.shortest) { if (prof) await prof(); slower(1); await b.end(); s.stop(); process.exit(0); }
if (o.profile) await profile();
if (o.quick) { await rate('turning', 'turn', 3000); slower(1); await b.end(); s.stop(); process.exit(0); }
await rate('turning', 'turn'); await p.screenshot({ path: `${o.shots}/cb-turned.png` }); await rate('zooming', 'zoom'); await rate('layer slider', 'layer'); await p.screenshot({ path: `${o.shots}/cb-layer.png` }); if (await p.$eval('#moves', e => !e.hidden)) await rate('line slider', 'move');
if (prof) await prof();
for (const [tab, name] of [['prepare', 'back to Prepare'], ['preview', 'to the preview again']]) { await settle(); const t = performance.now(); await press(p, `#tab-${tab}`); await p.waitForFunction(x => document.body.dataset.tab === x, { polling: 20 }, tab); await wait(30); await settle(); put(name, Number((secs(t) - 0.3).toFixed(2))); }
put('memory of the engine, MB', Math.round((await peek()).heap / 1048576)); put('memory of the browser, MB', rss());
if (o.json) fs.writeFileSync(o.json, JSON.stringify(out, null, 1)); slower(1); await b.end(); s.stop(); process.exit(0);
