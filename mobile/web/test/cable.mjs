// The tests of printing over a USB cable, run by page.mjs. The browser's Web Serial is replaced by a cable made of code with a board like Marlin
// at its end: it checks numbers and checksums, asks for a line again, and forgets one it has had already. Nothing real is ever plugged in.
import { open, has, idle, text, press, printer, give, o } from './drive.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// runs in the page before anything of it: `window.board` is what the test looks at
const board = () => {
  const b = window.board = { done: [], again: 0, opened: [], speed: 250000, fault: 0, n: 0, silent: false, last: 0, nozzle: 0, bed: 0, slow: 0, each: 0, out: null, port: null };
  const enc = new TextEncoder(), say = t => { try { b.out?.enqueue(enc.encode(t + '\n')); } catch { /* unplugged */ } };
  const heat = () => `T:${b.nozzle || 21.5} /${b.nozzle}.0 B:${b.bed || 21} /${b.bed}.0 @:0 B@:0`;
  const finish = async l => {
    if (b.slow && /^(G28|M109|M190)/.test(l)) await new Promise(r => setTimeout(r, b.slow));
    if (b.each) await new Promise(r => setTimeout(r, b.each));
    b.done.push(l); const s = Number(/ S(\d+)/.exec(l)?.[1] ?? 0);
    if (/^M10[49]\b/.test(l)) b.nozzle = s; if (/^M1[49]0\b/.test(l)) b.bed = s;
    if (/^M105/.test(l)) return say('ok ' + heat());
    if (/^M27/.test(l)) say(b.cardless ? 'echo:Unknown command: "M27"' : b.card ? `SD printing byte ${b.read = (b.read ?? 0) + 512}/815234` : 'Not SD printing');
    if (/^M115/.test(l)) say('FIRMWARE_NAME:Marlin 2.1.2.5 (Sep  1 2024) PROTOCOL_VERSION:1.0 MACHINE_TYPE:Ender-3 EXTRUDER_COUNT:1\nCap:AUTOREPORT_TEMP:0');
    say('ok');
  };
  const wrong = why => { b.again++; say(`Error:${why}, Last Line: ${b.last}\nResend: ${b.last + 1}\nok`); };
  const line = l => {
    const m = /^N(-?\d+) ?(.*)\*(\d+)$/.exec(l); if (!l) return; if (!l.startsWith('N')) return finish(l); if (!m) return wrong('No Checksum with line number');
    const sum = [...l.slice(0, l.lastIndexOf('*'))].reduce((a, c) => a ^ c.charCodeAt(0), 0), n = Number(m[1]), reset = m[2].startsWith('M110');
    if (n !== b.last + 1 && !reset) return n === b.last || n === b.last - 1 ? undefined : wrong('Line Number is not Last Line Number+1');
    if (sum !== Number(m[3])) return wrong('checksum mismatch');
    b.last = n; return finish(m[2]);
  };
  const port = () => {
    const p = { readable: null, writable: null, setSignals: async () => {}, getInfo: () => ({}), forget: async () => {},
      async open({ baudRate }) {
        if (p.readable) throw new DOMException('open already', 'InvalidStateError'); b.opened.push(baudRate); let rest = '', queue = Promise.resolve(); b.last = 0;
        p.readable = new ReadableStream({ start(c) { b.out = c; setTimeout(() => say(baudRate === b.speed ? 'start\necho:Marlin 2.1.2.5' : '\u00ff\u0000x~'), 30); } });
        p.writable = new WritableStream({ write(d) {
          if (b.gone) throw new DOMException('The device has been lost.', 'NetworkError'); if (baudRate !== b.speed || b.silent) return;
          let t = new TextDecoder('latin1').decode(d);
          // every so many lines one letter arrives as another one, or not at all
          if (b.fault && ++b.n % b.fault === 0) { const i = 1 + (b.n * 7) % (t.length - 2); t = t.slice(0, i) + (b.n % 2 ? '' : String.fromCharCode(t.charCodeAt(i) ^ 1)) + t.slice(i + 1); }
          rest += t; const l = rest.split('\n'); rest = l.pop(); for (const x of l) queue = queue.then(() => line(x.trim()));
        } });
      },
      async close() { p.readable = p.writable = null; } };
    return p;
  };
  b.unplug = () => { b.gone = true; try { b.out.error(new DOMException('The device has been lost.', 'NetworkError')); } catch { /* closed already */ } };
  Object.defineProperty(Navigator.prototype, 'serial', { configurable: true, get: () => b.serial }); b.serial = { requestPort: async () => { if (b.no) throw new DOMException('No port selected by the user.', 'NotFoundError'); return b.port = port(); }, getPorts: async () => [], addEventListener() {}, removeEventListener() {} };
};
export default ({ take, gcodeOf, model }) => {
  const box = p => text(p, '#dialog').then(t => (t ?? '').replace(/\s*\n\s*/g, ' | ')), said = (p, re, ms = 60e3) => p.waitForFunction(s => new RegExp(s).test((document.querySelector('#dialog')?.innerText ?? '').replace(/\s*\n\s*/g, ' | ')), { timeout: ms }, re.source).catch(async () => assert.fail(`${re} was not said: ${(await box(p)).slice(0, 400)}`));
  const look = (p, f, ...more) => p.evaluate(f, ...more), until = async (p, what, f, ms = 90e3) => { for (const end = Date.now() + ms; Date.now() < end; await wait(80)) if (await p.evaluate(f)) return; assert.fail(`waited in vain for ${what}: ${JSON.stringify(await p.evaluate(() => [board.done.length, board.done.slice(-4), board.again]))} ${await box(p)}`); };
  const sliced = async (b, s) => { const p = await open(b, 'about:blank'); await p.evaluateOnNewDocument(board); await p.goto(s.url); await has(p, 'dialog[open] #query'); await printer(p, 'ender-3 v2', 'Creality Ender-3 V2'); await give(p, model('cube20.stl')); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview', { timeout: 300e3 }); await idle(p); return p; };
  const cable = async p => { await press(p, '#print'); await press(p, 'label:has(#net-way-cable)'); await said(p, /list of the browser/); }, connect = async p => { await press(p, '#net-pair'); await said(p, /Ender-3.*Print/); };
  const begin = async p => { await press(p, '#net-print'); await said(p, /Is the plate empty\?/); assert.equal(await look(p, () => board.done.filter(l => /^(G28|M109|M190)/.test(l)).length), 0, 'nothing moves before the yes'); await press(p, '#net-yes'); await said(p, /It prints/); await press(p, '#net-done'); await said(p, /Pause/); };
  /// what the file wants, as the board gets it
  const wanted = g => g.split('\n').map(l => l.split(';')[0].trim()).filter(l => /^[GMT]\d/.test(l)), moved = p => look(p, () => board.done.filter(l => !/^M(27|105|110|115|155|400)\b/.test(l)));
  return {
    async cable(b, s) {   // another speed, moves by hand, a print over a bad cable: every line once and in order; the page asks before it is left
      const p = await sliced(b, s), g = gcodeOf(await take(b, p)); await cable(p); await p.screenshot({ path: `${o.shots}/cable-first.png` });
      await look(p, () => { board.no = true; }); await press(p, '#net-pair'); await said(p, /No printer was chosen/); await look(p, () => { board.no = false; }); await connect(p); assert.deepEqual(await look(p, () => board.opened), [115200, 250000], 'asked at one speed after the other'); assert.match(await box(p), /Nozzle: 22 °C/);
      await press(p, '#cable-home'); await until(p, 'home', () => board.done.includes('G28')); await press(p, '#cable-x-'); await until(p, 'the move', () => board.done.join().includes('G91,G1 X-10 F3000,G90')); await p.screenshot({ path: `${o.shots}/cable-hand.png` });
      // somebody starts a print at the printer's own screen: nothing goes out beside it, and the page says why
      const touched = () => look(p, () => board.done.filter(l => /^(G|M104|M140)/.test(l)).length), n = await touched(); await look(p, () => { board.card = true; }); await press(p, '#cable-home'); await said(p, /printing from its own card/, 20e3); await said(p, /Busy/, 20e3); assert.equal(await touched(), n); assert.equal(await p.$('#cable-home'), null); await p.screenshot({ path: `${o.shots}/cable-card.png` });
      // a board that can't say it: the person is asked, and a yes does what was pressed
      await look(p, () => { board.card = false; board.cardless = true; }); await until(p, 'the buttons', () => document.querySelector('#cable-home'), 90e3); await press(p, '#cable-home'); await said(p, /Is nothing printing right now\?/, 20e3); assert.equal(await touched(), n); await p.screenshot({ path: `${o.shots}/cable-asks.png` }); await press(p, '#cable-no'); await wait(300); assert.equal(await touched(), n); await press(p, '#cable-home'); await said(p, /Is nothing printing right now\?/, 20e3); await press(p, '#cable-sure'); await until(p, 'home after the yes', () => board.done.filter(l => l === 'G28').length === 2); await look(p, () => { board.cardless = false; });
      for (const [w, h] of [[360, 640], [844, 390]]) { await p.setViewport({ width: w, height: h }); await wait(400); const bad = await p.$$eval('#dialog button', (l, w) => l.filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.right > w + 1 || r.left < 0 || r.height < 38); }).map(e => e.id || e.innerText), w); assert.deepEqual(bad, [], `${w}x${h}`); } await p.setViewport({ width: 1366, height: 768 }); await wait(300);
      await look(p, () => { board.done.length = 0; board.fault = 17; board.each = 20; }); await begin(p); assert.equal(await p.$('#cable-home'), null, 'no moves by hand while it prints'); assert.match(await box(p), /Leave this page open/); await p.screenshot({ path: `${o.shots}/cable-prints.png` });
      // the browser asks before the page is left
      assert.ok(await p.evaluate(() => { const e = new Event('beforeunload', { cancelable: true }); dispatchEvent(e); return e.defaultPrevented; }), 'the page asks before it is closed'); await look(p, () => { board.each = 0; });
      await p.waitForFunction(() => /Ready|Finished/.test(document.querySelector('#dialog')?.innerText ?? ''), { timeout: 600e3 }); const now = await moved(p), want = wanted(g), at = want.findIndex((l, i) => l !== now[i]);
      assert.equal(at, -1, `line ${at}: ${want.slice(at - 1, at + 2)} but ${now.slice(at - 1, at + 2)}`); assert.equal(now.length, want.length, `after the file: ${now.slice(want.length)}`); assert.ok(await look(p, () => board.again) > 5, 'the cable was bad'); console.log(`  ${want.length} lines, ${await look(p, () => board.again)} asked for again`);
      assert.ok(!await p.evaluate(() => { const e = new Event('beforeunload', { cancelable: true }); dispatchEvent(e); return e.defaultPrevented; })); await press(p, '#net-new'); await said(p, /list of the browser/); return p;
    },
    async cableagain(b, s) {   // one part more, the same settings, sliced again: the box, which stays connected, shows that plate and prints that plate
      const p = await sliced(b, s); await cable(p); await connect(p); await p.waitForFunction(() => !document.querySelector('#net-print')?.disabled, { timeout: 60e3 }); const first = await box(p); await press(p, '#dialog-close'); await wait(200);
      await press(p, '#tab-prepare'); await give(p, model('testpart.stl')); await idle(p); await press(p, '#go'); await p.waitForFunction(() => document.body.dataset.tab === 'preview', { timeout: 300e3 }); await idle(p); const g = gcodeOf(await take(b, p));
      await press(p, '#print'); await said(p, /Ender-3.*Print/); await p.waitForFunction(() => document.querySelector('#net-print')?.disabled === false && !document.querySelector('#dialog [aria-busy=true]'), { timeout: 60e3 }); await wait(500); const then = await box(p); console.log(`  ${first.slice(0, 200)}\n  ${then.slice(0, 200)}`);
      await look(p, () => { board.done.length = 0; board.each = 0; }); await begin(p); await p.waitForFunction(() => /Ready|Finished/.test(document.querySelector('#dialog')?.innerText ?? ''), { timeout: 600e3 });
      const now = await moved(p), want = wanted(g), at = want.findIndex((l, i) => l !== now[i]); assert.equal(at, -1, `line ${at} of ${want.length}: ${want.slice(at - 1, at + 2)} but ${now.slice(at - 1, at + 2)} of ${now.length}`); assert.equal(now.length, want.length); return p;
    },
    async cablestop(b, s) {   // pause, go on, stop; then the cable comes loose in the middle of a print
      const p = await sliced(b, s); await look(p, () => { board.speed = 115200; board.slow = 300; board.each = 15; }); await cable(p); await connect(p); await begin(p); await until(p, 'a few lines', () => board.done.length > 60); await press(p, '#net-pause'); await said(p, /Paused/); await has(p, '#net-resume'); const n = await look(p, () => board.done.length); await wait(1500); const more = await look(p, n => board.done.slice(n), n); assert.ok(more.every(l => /^M105/.test(l)), more.join()); assert.ok(await look(p, () => board.nozzle > 0), 'it stays warm'); await p.screenshot({ path: `${o.shots}/cable-paused.png` });
      await press(p, '#net-resume'); await until(p, 'it goes on', () => board.done.length > 0 && board.done.filter(l => /^G1 .*E/.test(l)).length > 40); await press(p, '#net-stop'); await press(p, '#net-stop-yes'); await said(p, /Stopped/); await until(p, 'the heaters are off', () => board.nozzle === 0 && board.bed === 0); assert.ok(await look(p, () => board.done.some(l => /^M10[78]|^M410/.test(l))));
      await until(p, 'it is free', () => !document.querySelector('#net-print')?.disabled); await look(p, () => { board.done.length = 0; }); await begin(p); await until(p, 'a few lines', () => board.done.length > 40); await look(p, () => board.unplug()); await said(p, /cable|not connected/i); const t = await box(p); assert.match(t, /hot/i, t); await p.screenshot({ path: `${o.shots}/cable-gone.png` }); return p;
    },
    async cablenot(b, s) {   // a board that never answers, and a browser that can't
      const p = await sliced(b, s); await look(p, () => { board.silent = true; board.speed = 1; }); await cable(p); await press(p, '#net-pair'); await said(p, /The board does not answer/, 90e3); assert.deepEqual(await look(p, () => board.opened), [115200, 250000, 500000]); await look(p, () => { board.serial = undefined; }); await press(p, 'label:has(#net-way-station)'); await press(p, 'label:has(#net-way-cable)'); await said(p, /can't use a USB cable/); assert.equal(await p.$('#net-pair'), null); await p.screenshot({ path: `${o.shots}/cable-not.png` }); return p;
    },
  };
};
