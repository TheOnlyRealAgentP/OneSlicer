// Has the finished engine write its fast preset files (NAME.opc) for all brands. usage: node caches.mjs CHROME PAGE_WITH_ALL_BRANDS OUT
import puppeteer from 'puppeteer-core'; import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path'; import { home } from './home.mjs';
const [chrome, dir, out] = process.argv.slice(2), T = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm' };
const s = http.createServer((q, r) => { const p = path.join(dir, decodeURIComponent(new URL(q.url, 'http://x').pathname)); if (!fs.existsSync(p) || fs.statSync(p).isDirectory()) { r.setHeader('Content-Type', 'text/html'); r.setHeader('Cross-Origin-Opener-Policy', 'same-origin'); r.setHeader('Cross-Origin-Embedder-Policy', 'require-corp'); return r.end('<title>x</title>'); }
  r.setHeader('Content-Type', T[path.extname(p)] ?? 'application/octet-stream'); r.setHeader('Cross-Origin-Embedder-Policy', 'require-corp'); r.end(fs.readFileSync(p)); }).listen(0, '127.0.0.1');
await new Promise(r => s.on('listening', r));
const b = await puppeteer.launch({ executablePath: chrome, headless: true, env: home(), protocolTimeout: 1200e3, args: ['--no-first-run'] }), p = await b.newPage();
p.on('console', m => { if (m.type() !== 'debug' || process.env.VERBOSE) console.log(m.text().slice(0, 400)); });
await p.goto(`http://127.0.0.1:${s.address().port}/`);
const { vendors, stamp } = JSON.parse(fs.readFileSync(path.join(dir, 'version.json')));
const files = await p.evaluate(async vendors => {
  const { Engine } = await import('./engine.js'); const e = new Engine(); e.addEventListener('died', x => console.log('died ' + x.detail)); e.addEventListener('ask', x => { console.log('asked: ' + JSON.stringify(x.detail.question).slice(0, 400)); x.detail.answer({}); });
  for (const k of ['log', 'progress']) e.addEventListener(k, x => console.debug(k + ' ' + JSON.stringify(x.detail).slice(0, 200)));
  await e.start({ kind: 'mt', threads: 4, vendors });
  await e.call('init', { resources: '/res', data: '/data', language: 'en' });
  await e.call('guide.open', { page: 'printers' });
  const m = await e.call('guide.message', { message: JSON.stringify({ command: 'request_userguide_profile' }) });
  const names = JSON.parse(m.scripts[0].slice('HandleStudio('.length, -1)).response.model.map(x => ({ model: x.model }));
  console.log(names.length + ' printers');
  await e.call('guide.message', { message: JSON.stringify({ command: 'save_userguide_models', data: names }) });
  await e.call('guide.message', { message: JSON.stringify({ command: 'user_guide_finish' }) });
  const o = {};
  for (const v of [...vendors, 'OrcaFilamentLibrary']) try { const u = new Uint8Array(await e.read(`/data/system/${v}.opc`)); let t = ''; for (let i = 0; i < u.length; i += 32768) t += String.fromCharCode(...u.subarray(i, i + 32768)); o[v] = btoa(t); } catch (x) { console.log('no file for ' + v + ': ' + x.message); }
  return o;
}, vendors);
fs.mkdirSync(out, { recursive: true }); for (const [v, t] of Object.entries(files)) fs.writeFileSync(path.join(out, v + '.opc'), Buffer.from(t, 'base64'));
if (Object.keys(files).length === vendors.length + 1) fs.writeFileSync(path.join(out, 'stamp'), stamp);
console.log(Object.keys(files).length + ' of ' + (vendors.length + 1) + ' written'); await b.close(); s.close();
