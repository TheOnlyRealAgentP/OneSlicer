// A real Chrome, an https page at a public address, a station at a private one. Started by chrome.sh in a network of its own.
import fs from 'node:fs'; import https from 'node:https'; import net from 'node:net'; import { spawn } from 'node:child_process'; import { createRequire } from 'node:module'; import readline from 'node:readline';
const [site, chrome, modules, program, key, cert] = process.argv.slice(2);
const puppeteer = createRequire(modules + '/')('puppeteer-core');
const PAGE = 'https://page.example', HOME = '192.168.77.20', PORT = 47800;
const types = { html: 'text/html', js: 'text/javascript', wasm: 'application/wasm' };
https.createServer({ key: fs.readFileSync(key), cert: fs.readFileSync(cert) }, (q, a) => {
  const f = q.url === '/' ? '/index.html' : q.url.split('?')[0];
  if (f === '/index.html') return a.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>t</title><script type="module">import init, * as s from "./page.js"; await init(); window.s = s; window.news = []; window.ready = true;</script>');
  const p = site + f; if (!/^\/[\w.]+$/.test(f) || !fs.existsSync(p)) return a.writeHead(404).end();
  a.writeHead(200, { 'content-type': types[p.split('.').pop()] ?? 'application/octet-stream' }).end(fs.readFileSync(p));
}).listen(443, '203.0.113.5');
let failed = 0; const check = (what, ok, more = '') => { console.log(ok ? 'ok   ' : 'FAIL ', what, ok ? '' : more); if (!ok) failed++; };

const house = spawn(program, [PAGE, String(PORT), 'bambu-a1', 'creality-k2', 'moonraker', 'octoprint'], { stdio: ['pipe', 'pipe', 'inherit'] });
const lines = []; let code = ''; readline.createInterface({ input: house.stdout }).on('line', l => { lines.push(l); if (l.startsWith('code ')) code = l.slice(5); });
const say = w => house.stdin.write(w + '\n'); const wait = ms => new Promise(r => setTimeout(r, ms));
const until = async (what, f, ms = 20000) => { for (const end = Date.now() + ms; Date.now() < end; await wait(50)) if (await f()) return true; check(what, false, 'waited in vain'); return false; };
// the simulated printers only listen on this computer itself; for the page they stand in the network, where such printers do
const inner = n => JSON.parse(lines.find(l => l.startsWith(`printer ${n} `)).split(' ').slice(2).join(' ')).http;
const last = () => JSON.parse(lines.filter(l => l.startsWith('{')).pop() ?? '{}');
await until('the station', () => code);
for (const [port, name] of [[7125, 'moonraker'], [5000, 'octoprint']]) net.createServer(a => { const b = net.connect(inner(name), '127.0.0.1'); a.pipe(b).pipe(a); for (const s of [a, b]) s.on('error', () => { a.destroy(); b.destroy(); }); }).listen(port, HOME);

const browser = await puppeteer.launch({ executablePath: chrome, headless: true, args: ['--no-sandbox', '--ignore-certificate-errors', '--disable-gpu', `--host-resolver-rules=MAP page.example 203.0.113.5, MAP other.example 203.0.113.5`] });
console.log(await browser.version());
const visit = async (setting, origin = PAGE) => {
  const c = await browser.createBrowserContext(); const p = await c.newPage(); p.on('pageerror', e => console.log('page:', e.message));
  if (setting) { const s = await browser.target().createCDPSession(); for (const name of ['local-network', 'loopback-network']) await s.send('Browser.setPermission', { permission: { name }, setting, origin, browserContextId: c.id }); }
  await p.goto(origin + '/'); await p.waitForFunction('window.ready');
  p.do = (f, ...a) => p.evaluate(async (f, a) => { try { return { ok: await window.s[f](...a) }; } catch (e) { return { no: typeof e === 'string' ? e : String(e) }; } }, f, a);
  return p;
};
const direct = async p => {
  // as they come out of the box: there, but closed to other pages
  let r = await p.do('find', HOME + ':7125', ''); check('Klipper does not let a strange page in', kind(r) === 'not_allowed', JSON.stringify(r)); console.log('      ', r.no);
  check('nobody at that port', kind(await p.do('find', HOME + ':81', '')) === 'unreachable');
  say('allow'); await wait(300);
  const send = (name, mb) => p.evaluate(async (name, mb) => {
    const lines = 'G1 X10.5 Y20.25 E0.0312\n'.repeat(43690), told = [];
    try { const j = JSON.parse(await window.s.print_directly(JSON.stringify({ printer: 'direct', name, size: 0, start: true }), new Blob(['G28\n', ...Array(mb).fill(lines)]), x => told.push(x))); return { ...j, told: told.length, last: told.at(-1) }; } catch (e) { return { no: String(e) }; }
  }, name, mb);
  for (const [name, address, key, sort] of [['Klipper', HOME, '', 'klipper'], ['OctoPrint', HOME + ':5000', '0c70e0c1d2e3f4a5b6c7d8e9f0a1b2c3', 'octoprint']]) {
    if (sort === 'octoprint') check('OctoPrint wants its key', kind(await p.do('find', address, 'wrong')) === 'key');
    r = await p.do('find', address, key); const found = r.ok && JSON.parse(r.ok); check(name + ' is found', found && found.door.sort === sort && found.printer.state === 'idle', JSON.stringify(r));
    r = await send('Small box', 20); check(name + ' takes 20 MB and starts', r.stage === 'started' && r.told > 0 && r.last === 1, JSON.stringify(r));
    const state = async want => { for (let i = 0; i < 100; i++) { const now = JSON.parse((await p.do('look')).ok ?? '{}'); if (now.state === want) return now; await wait(100); } return {}; };
    const now = await state('printing'); check(name + ' prints', now.job?.name === 'Small_box.gcode' && now.mine, JSON.stringify(now));
    check(name + ' is busy', kind({ no: (await send('Other', 1)).no }) === 'busy');
    await p.do('act', 'pause'); check(name + ' pauses', (await state('paused')).mine); await p.do('act', 'resume'); check(name + ' goes on', (await state('printing')).mine);
    check(name + ' stops', kind(await p.do('act', 'stop')) === 'ok' && !(await state('stopped').then(s => s.job ?? (sort === 'octoprint' ? null : s.job))));
  }
  say('forbid'); await wait(300); check('closed again', kind(await p.do('look')) !== 'ok');
};
const kind = r => { try { return JSON.parse(r.no).kind; } catch { return r.no ?? 'ok'; } };
try {
  const no = await visit('denied');
  check('the page knows that it may not', (await no.do('may')).ok === 'Denied');
  const r = await no.do('pair', HOME, code); check('not allowed: a clear word', kind(r) === 'permission', JSON.stringify(r)); console.log('      ', r.no);
  await no.close();

  const other = await visit('granted', 'https://other.example');
  check('another page gets nothing', kind(await other.do('pair', HOME, code)) === 'unreachable'); await other.close();

  const p = await visit('granted');
  check('allowed', (await p.do('may')).ok === 'Granted'); check('secure page', await p.evaluate('isSecureContext && location.protocol === "https:"'));
  check('an address outside is refused', kind(await p.do('pair', '203.0.113.5', code)) === 'address');
  check('nobody there', kind(await p.do('pair', HOME + ':5', code)) === 'unreachable');
  check('wrong code', kind(await p.do('pair', HOME, code === '111111' ? '222222' : '111111')) === 'wrong_code');
  const paired = await p.do('pair', HOME, code); check('paired', !!paired.ok, JSON.stringify(paired));
  const open = pass => p.evaluate(async pass => { window.news = []; try { return JSON.parse(await window.s.open(pass, t => window.news.push(JSON.parse(t)))); } catch (e) { return { no: String(e) }; } }, pass);
  const welcome = await open(paired.ok); check('open', welcome.printers?.length === 4, JSON.stringify(welcome));
  await until('both printers', () => p.evaluate(() => !window.news.length || (window.news.filter(n => n.printers).pop()?.printers ?? []).every(x => x.online)));
  // 60 MB of G-code for the K2, made in the page
  const print = (printer, name, mb) => p.evaluate(async (printer, name, mb) => {
    const lines = 'G1 X10.5 Y20.25 E0.0312\n'.repeat(43690), head = '; HEADER_BLOCK_START\nG28\n; printer_model = Creality K2 Plus\n'; const t0 = performance.now();
    try { const j = JSON.parse(await window.s.print(JSON.stringify({ printer, name, size: 0, start: true, filaments: [] }), new Blob([head, ...Array(mb).fill(lines)]))); return { ...j, ms: Math.round(performance.now() - t0) }; } catch (e) { return { no: String(e) }; }
  }, printer, name, mb);
  const job = await print('creality-k2', 'Large box', 60); check('60 MB arrive', job.stage === 'checking', JSON.stringify(job)); console.log('       60 MB in', job.ms, 'ms');
  await until('the question on the station', () => last().jobs?.some(j => j.job.stage === 'asking')); say('yes');
  await until('the start', () => p.evaluate(() => window.news.some(n => n.job?.stage === 'started')));
  check('all steps came', await p.evaluate(() => ['asking', 'sending', 'starting', 'started'].every(s => window.news.some(n => n.job?.stage === s))), await p.evaluate(() => JSON.stringify(window.news.filter(n => n.job).map(n => n.job.stage))));
  await until('the print is ours', () => p.evaluate(() => window.news.filter(n => n.printers).pop()?.printers.some(x => x.id === 'creality-k2' && x.mine && x.state === 'printing')));
  check('stopped', kind(await p.do('stop', 'creality-k2')) === 'ok');
  await direct(p);
  const wrong = await print('bambu-a1', 'x', 1); check('sent', wrong.stage === 'checking', JSON.stringify(wrong));
  await until('G-code is nothing for an A1', () => p.evaluate(() => window.news.some(n => n.job?.trouble?.kind === 'file')));
  // the page is loaded again
  await p.do('close'); await p.reload(); await p.waitForFunction('window.ready'); const again = await open(paired.ok); check('known after loading again', again.jobs?.length === 2, JSON.stringify(again));
  say('off'); await until('the page hears that the station is off', () => p.evaluate(() => window.news.includes('bye') && window.news.includes('gone')));
  check('off means off', kind(await p.evaluate(async pass => { try { await window.s.open(pass, () => {}); return {}; } catch (e) { return { no: e }; } }, paired.ok)) === 'unreachable');
  say('on'); await until('on again', () => last().on); check('and on again', (await open(paired.ok)).name === 'Workshop');
  // what the browser itself does without an answer to its question
  const ask = await visit(null); console.log('       without a setting:', (await ask.do('may')).ok);
} catch (e) { check('no accident', false, e.stack); }
await browser.close(); say('quit'); await wait(300); house.kill(); console.log(failed ? failed + ' failed' : 'all good'); process.exit(failed ? 1 : 0);
