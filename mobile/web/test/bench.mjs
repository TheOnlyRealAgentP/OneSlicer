// Runs test cases in a real browser against the finished page and measures. Static files only, sent the way GitHub Pages does.
// usage: node bench.mjs --chrome PATH --page DIR --models DIR --out DIR [--kind mt|st] [--threads N] [--cases a,b] [--slow 4] [--cpus 12-15] [--memory MB] [--json FILE] [--isolate]
import puppeteer from 'puppeteer-core';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { spawn, execFileSync } from 'node:child_process';
import { home } from './home.mjs';
const o = {}; for (let i = 2; i < process.argv.length; i++) { const k = process.argv[i].slice(2); o[k] = process.argv[i + 1]?.startsWith('--') || i + 1 === process.argv.length ? true : process.argv[++i]; }
const here = path.dirname(new URL(import.meta.url).pathname), types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json', '.pack': 'application/octet-stream' };
const zip = new Map(); let sent = 0;
const server = http.createServer((q, r) => {
  const p = path.join(o.page, decodeURIComponent(new URL(q.url, 'http://x').pathname).replace(/^\/slicer/, '').replace(/\/$/, '/index.html'));
  if (!p.startsWith(path.resolve(o.page)) || !fs.existsSync(p)) { r.statusCode = 404; return r.end(); }
  if (!zip.has(p)) zip.set(p, p.endsWith('.pack') ? null : zlib.gzipSync(fs.readFileSync(p), { level: 6 }));
  const body = zip.get(p) ?? fs.readFileSync(p); sent += body.length;
  r.setHeader('Content-Type', types[path.extname(p)] ?? 'application/octet-stream'); r.setHeader('Cache-Control', 'max-age=600');
  if (zip.get(p)) r.setHeader('Content-Encoding', 'gzip');
  if (o.isolate) { r.setHeader('Cross-Origin-Opener-Policy', 'same-origin'); r.setHeader('Cross-Origin-Embedder-Policy', 'require-corp'); }
  r.end(body);
}).listen(Number(o.port) || 0, '127.0.0.1');
await new Promise(r => server.on('listening', r));
o.page = path.resolve(o.page);
const profile = fs.mkdtempSync(path.join(o.tmp || path.dirname(path.resolve(o.out)), 'profile-'));
let exe = o.chrome, pre = [];
if (o.cpus) pre = ['taskset', '-c', o.cpus];
if (o.memory) pre = ['systemd-run', '--user', '--scope', '-q', '-p', `MemoryMax=${o.memory}M`, '-p', `MemorySwapMax=${o.swap ?? 0}M`, ...pre];
if (pre.length) { exe = path.join(profile, 'chrome.sh'); fs.writeFileSync(exe, `#!/bin/sh\nexec ${pre.join(' ')} '${o.chrome}' "$@"\n`, { mode: 0o755 }); }
const browser = await puppeteer.launch({ executablePath: exe, headless: !o.show, env: { ...home(profile), ...(process.env.DBUS_SESSION_BUS_ADDRESS && o.memory ? { DBUS_SESSION_BUS_ADDRESS: process.env.DBUS_SESSION_BUS_ADDRESS } : {}) }, userDataDir: profile, protocolTimeout: 3600e3,
  args: ['--no-first-run', '--disable-extensions', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--disable-background-timer-throttling', ...(o.args ? o.args.split(' ') : [])] });
const page = await browser.newPage();
const text = []; page.on('console', m => text.push(m.text())); page.on('pageerror', e => text.push('page error: ' + e.message)); page.on('dialog', d => d.accept());
const url = `http://127.0.0.1:${server.address().port}/slicer/?download` + (o.kind ? `&kind=${o.kind}` : '') + (o.threads ? `&threads=${o.threads}` : '') + (o.query ? '&' + o.query : '');
const cdp = await browser.target().createCDPSession();
const renderers = async () => (await cdp.send('SystemInfo.getProcessInfo')).processInfo.filter(p => p.type === 'renderer').map(p => p.id);
const kb = (pid, name) => { try { return Number(fs.readFileSync(`/proc/${pid}/status`, 'utf8').match(new RegExp(name + ':\\s+(\\d+)'))?.[1] ?? 0); } catch { return 0; } };
let slow = null, slowPids = [];
const startSlow = async () => { if (!o.slow) return; slowPids = await renderers(); slow = spawn('python3', ['-I', path.join(here, 'slow.py'), o.slow, ...slowPids.map(String)], { stdio: 'ignore' }); };
const stopSlow = () => { if (slow) { slow.kill('SIGTERM'); slow = null; } for (const p of slowPids) { try { process.kill(p, 'SIGCONT'); } catch {} } };
let peak = 0; const watch = setInterval(async () => { try { let s = 0; for (const p of await renderers()) s = Math.max(s, kb(p, 'VmRSS')); peak = Math.max(peak, s); } catch {} }, 250);
const result = { options: { kind: o.kind, threads: o.threads, slow: o.slow, cpus: o.cpus, memory: o.memory }, cases: {} };
const finish = async code => { stopSlow(); clearInterval(watch); try { await browser.close(); } catch {} server.close(); fs.rmSync(profile, { recursive: true, force: true }); if (o.json) fs.writeFileSync(o.json, JSON.stringify(result, null, 1)); console.log(JSON.stringify(result)); process.exit(code); };
try {
  fs.mkdirSync(o.out, { recursive: true });
  await page.goto('about:blank'); await startSlow();
  const t0 = Date.now();
  await page.goto(url, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction('window.isReady || window.died', { timeout: 900e3, polling: 100 });
  if (o.slow) { stopSlow(); await startSlow(); }   // the reload may have moved the page to another process
  result.start = { wallMs: Date.now() - t0, downloaded: sent, ...(await page.evaluate('window.numbers')), died: await page.evaluate('window.died') };
  if (result.start.died) throw new Error(result.start.died);
  result.start.renderMB = Math.round(peak / 1024);
  for (const name of (o.cases ?? 'small').split(',')) {
    const c = result.cases[name] = { steps: {} }; peak = 0;
    const lines = fs.readFileSync(path.join(here, 'cases', name + '.txt'), 'utf8').split('\n').filter(l => l && l[0] !== '#');
    for (const m of new Set(lines.join('\n').match(/@IN@\/[^"]+/g) ?? [])) {
      const f = m.slice(5), data = fs.readFileSync(path.join(o.models, f)).toString('base64');
      await page.evaluate(async (f, data) => { const b = await (await fetch('data:;base64,' + data)).arrayBuffer(); await engine.write('/in/' + f, b); }, f, data);
    }
    for (const l of lines) {
      const sp = l.indexOf(' '), cmd = sp < 0 ? l : l.slice(0, sp), args = JSON.parse((sp < 0 ? '{}' : l.slice(sp + 1)).replaceAll('@IN@', '/in').replaceAll('@OUT@', '/out'));
      if (cmd === 'slice.start') {
        const r = await page.evaluate(async () => { const t = performance.now(), r = await engine.slice(); return { ms: performance.now() - t, ...r, heapMB: Math.round(await engine.heap() / 1048576) }; });
        Object.assign(c, { sliceMs: Math.round(r.ms), time: r.time, weight: r.weight, layers: r.layers, heapAfterSliceMB: r.heapMB, warnings: r.warnings });
      } else c.steps[cmd] = Math.round((c.steps[cmd] ?? 0) + (await page.evaluate(async (cmd, args) => (await engine.timed(cmd, args)).ms, cmd, args)));
      if (args.path?.startsWith('/out/')) {
        const b = await page.evaluate(async p => { const b = new Uint8Array(await engine.read(p)); let s = ''; for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768)); return btoa(s); }, args.path);
        fs.writeFileSync(path.join(o.out, path.basename(args.path)), Buffer.from(b, 'base64'));
      }
    }
    c.heapMB = await page.evaluate(async () => Math.round(await engine.heap() / 1048576)); c.renderPeakMB = Math.round(peak / 1024);
    c.threads = Math.max(...(await renderers()).map(p => kb(p, 'Threads')));
  }
  await finish(0);
} catch (e) {
  result.error = String(e.message ?? e); result.console = text.slice(-15); try { result.log = (await page.evaluate("document.getElementById('log').textContent")).slice(-3000); } catch {}
  result.peakMB = Math.round(peak / 1024);
  await finish(1);
}
