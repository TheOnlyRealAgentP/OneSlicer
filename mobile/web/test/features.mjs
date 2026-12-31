// What the browser can do that matters here. usage: node features.mjs CHROME
import puppeteer from 'puppeteer-core';
import http from 'node:http';
import { home } from './home.mjs';
const srv = http.createServer((q, s) => { s.setHeader('Content-Type', 'text/html'); if (q.url.includes('iso')) { s.setHeader('Cross-Origin-Opener-Policy', 'same-origin'); s.setHeader('Cross-Origin-Embedder-Policy', 'require-corp'); } s.end('<title>x</title>'); }).listen(0, '127.0.0.1');
await new Promise(r => srv.on('listening', r));
const b = await puppeteer.launch({ executablePath: process.argv[2], headless: true, env: home(), args: ['--no-first-run', '--disable-extensions'] });
for (const path of ['plain', 'iso']) {
  const p = await b.newPage(); await p.goto(`http://127.0.0.1:${srv.address().port}/${path}`);
  console.log(path, JSON.stringify(await p.evaluate(async () => {
    const ok = bytes => WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, ...bytes]));
    const gl = new OffscreenCanvas(1, 1).getContext('webgl2');
    const dbg = gl && gl.getExtension('WEBGL_debug_renderer_info');
    let mem4g = false, mem64 = false; try { new WebAssembly.Memory({ initial: 1, maximum: 65536 }); mem4g = true; } catch {}
    try { new WebAssembly.Memory({ initial: 1n, maximum: 262144n, address: 'i64' }); mem64 = true; } catch {}
    return {
      chrome: navigator.userAgent.match(/Chrome\/([\d.]+)/)[1], cores: navigator.hardwareConcurrency, deviceMemory: navigator.deviceMemory, isolated: crossOriginIsolated, sharedMemory: typeof SharedArrayBuffer !== 'undefined',
      simd: ok([1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]),
      relaxedSimd: ok([1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 15, 1, 13, 0, 65, 1, 253, 15, 65, 2, 253, 15, 253, 128, 2, 11]),
      exceptionsOld: ok([1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 10, 8, 1, 6, 0, 6, 64, 25, 11, 11]), exceptionsNew: 'JSTag' in WebAssembly, jspi: 'Suspending' in WebAssembly,
      mem4g, mem64, gzip: (() => { try { new DecompressionStream('gzip'); return true; } catch { return false; } })(), brotli: ['br', 'brotli'].some(f => { try { new DecompressionStream(f); return true; } catch { return false; } }),
      zstd: (() => { try { new DecompressionStream('zstd'); return true; } catch { return false; } })(),
      saveDialog: 'showSaveFilePicker' in window, opfs: !!navigator.storage?.getDirectory, webgl2: dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : !!gl, webgpu: !!navigator.gpu, serviceWorker: 'serviceWorker' in navigator };
  })));
  await p.close();
}
await b.close(); srv.close();
