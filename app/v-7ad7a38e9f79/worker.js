// Loads the engine and passes messages between it and the page. This worker itself stays idle while the engine works on its own threads:
// the browser can start threads and open files for the engine only from here.
let engine, t0 = performance.now(), marks = {};
const mark = name => { marks[name] = Math.round(performance.now() - t0); };

async function unpack(url, root) {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  const buf = new Uint8Array(await new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
  const n = new DataView(buf.buffer).getUint32(0, true), index = JSON.parse(new TextDecoder().decode(buf.subarray(4, 4 + n)));
  return () => {   // written once the engine is there
    let at = 4 + n; const made = new Set();
    for (const [name, size] of index) {
      const path = root + '/' + name, dir = path.slice(0, path.lastIndexOf('/'));
      if (!made.has(dir)) { engine.FS.mkdirTree(dir); made.add(dir); }
      try { engine.FS.unlink(path); } catch {} engine.FS.writeFile(path, buf.subarray(at, at + size)); at += size;   // it would append to a file that is there
    }
  };
}

// The page is told how much memory the engine has: when it stops without a word, that says why.
let heap = 0;
const tellHeap = () => { const h = engine?.wasmMemory.buffer.byteLength ?? 0; if (h !== heap) postMessage({ event: 'heap', data: String(heap = h) }); };
const pack = n => unpack(new URL(`res/${encodeURIComponent(n)}.pack`, import.meta.url), '/res');
const withText = (text, f) => { const p = engine.stringToNewUTF8(text); try { return f(p); } finally { engine._free(p); } };

// The engine's memory grows as needed, up to a limit that fits the device: when that is reached the engine can still say so. Without a limit the
// system would end the whole page. Some browsers cannot promise 4 GB at once; they are asked for less.
function memory(shared, limit) {
  for (const mb of [4096, 3072, 2048, 1280, 900]) if (mb <= limit) try { return new WebAssembly.Memory({ initial: 1024, maximum: mb * 16, shared }); } catch (e) { if (mb === 900) throw e; }
}

// The engine is the largest file of the page. While it comes for the first time the page is told how much of it is there; from the browser's own
// storage it comes at once, and then the browser may take what it has made of it before.
const BYTES = {"mt": 31313492, "st": 31174610};
async function fetchEngine(kind, imports, done) {
  const url = new URL(`${kind}/engine.wasm`, import.meta.url).href;
  let r = await (async () => { for (const n of await caches.keys()) { const k = await (await caches.open(n)).match(url); if (k) return k; } })().catch(() => null);
  if (!r) {
    r = await fetch(url, { credentials: 'same-origin' }); if (!r.ok) throw new Error(`the engine could not be fetched: ${r.status}`);
    let n = 0, said = 0; const all = BYTES[kind];
    r = new Response(r.body.pipeThrough(new TransformStream({ transform(part, out) { n += part.byteLength; const t = performance.now(); if (t - said > 200 || n >= all) { said = t; postMessage({ event: 'fetched', data: JSON.stringify([n, all]) }); } out.enqueue(part); } })), { headers: { 'Content-Type': 'application/wasm' } });
  }
  const { instance, module } = await WebAssembly.instantiateStreaming(r, imports); done(instance, module);
}

// "Cancel" without threads: the engine asks now and then, in the middle of its work, for an address that the page takes away when it is pressed.
let stays = '', asked = 0;
function wantsOut() {
  if (!stays || performance.now() - asked < 150) return false;
  asked = performance.now();
  try { const r = new XMLHttpRequest(); r.open('GET', stays, false); r.send(); return false; } catch { stays = ''; return true; }
}

async function start({ kind, threads, vendors, limit = 4096 }) {
  t0 = performance.now();
  const packs = ['base', 'OrcaFilamentLibrary', ...vendors].map(pack);
  const { default: createEngine } = await import(`./${kind}/engine.mjs`);
  engine = await createEngine({
    threads, wasmMemory: memory(kind === 'mt', limit),
    instantiateWasm: (imports, done) => { fetchEngine(kind, imports, done).catch(e => postMessage({ event: 'died', data: String(e?.message ?? e) })); return {}; },
    // the questions to the design tool are not in the queue: they are answered beside it
    onEvent: (event, data) => { tellHeap(); if (event === 'result') { if (BESIDE.some(c => data.startsWith(`{"cmd":"${c}"`))) besides--; else queue.shift(); } else if (event === 'slice') slicing = true; else if (event === 'slice_finished') slicing = false; if (view && event !== 'slice') view.due = true; postMessage({ event, data }); },
    wantsOut,
    print: t => postMessage({ event: 'log', data: t }), printErr: t => postMessage({ event: 'log', data: t }),
    onAbort: what => postMessage({ event: 'died', data: String(what) }),
  });
  mark('engine');
  for (const p of packs) (await p)();
  engine.FS.mkdirTree('/data'); engine.FS.mkdirTree('/in'); engine.FS.mkdirTree('/out');
  mark('files');
  engine._web_start(threads);
  postMessage({ event: 'loaded', data: JSON.stringify({ marks, kind, threads, heap: engine.wasmMemory.buffer.byteLength }) });
}

// The app's own 3D view, drawn from here into the page's canvas; only when something changed.
let view = null;
// Files are opened and written by this thread for the engine's threads. While it draws, they wait: a large print file took 14 s instead of 3.
// So nothing is drawn while a command writes one. The commands run one after the other, the first of the queue is the one that runs.
let slicing = false;
const queue = [], writing = () => queue.length && /export|save/.test(queue[0]);
// Without a driver for its graphics chip the browser draws with the processor. Then smooth edges cost more than everything else: they are left to more
// points while the picture rests, and fewer points while it moves.
function drawnBy() { try { const g = new OffscreenCanvas(1, 1).getContext('webgl2'), d = g.getExtension('WEBGL_debug_renderer_info'), t = String(g.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : g.RENDERER)); g.getExtension('WEBGL_lose_context')?.loseContext(); return t; } catch { return ''; } }
function show({ canvas, width, height }) {
  const graphics = drawnBy(), soft = /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(graphics), gl = engine.GL.createContext(canvas, { alpha: false, depth: true, stencil: true, antialias: !soft, majorVersion: 2, minorVersion: 0, enableExtensionsByDefault: true, powerPreference: 'low-power' });
  if (!gl) return postMessage({ event: 'log', data: 'no WebGL 2 for the 3D view' });
  // how many points for each one of the page: now, while it rests, and while it moves
  view = { canvas, gl, graphics, soft, due: true, wait: 0, frames: 0, ms: 0, full: [width, height], scale: 1, still: soft ? 1.5 : 1, moving: soft ? .7 : 1, moved: 0, began: 0, last: 0, gap: 16 };
  engine.GL.getContext(gl).GLctx.getExtension('WEBGL_debug_renderer_info');   // the engine asks whether a graphics chip draws or the processor
  engine.GL.makeContextCurrent(gl); engine._web_view_start(); engine._web_view_resize(width, height); viewDo({ do: 'view', name: 'bench' }); viewDo({ do: 'zoom_to', name: 'plate', now: true });
  const frame = () => {
    requestAnimationFrame(frame);
    const t = performance.now();
    if (view.scale !== view.still && t - view.moved > 220) { points(view.still); view.due = true; }   // it rests: all points again
    if (!view.due || writing() || t < view.wait) return;
    view.due = false;
    // how long one picture takes after the other while a finger moves the view: a device that is too slow for this many points gets fewer
    if (view.last > view.began && view.moved > view.last) { view.gap = view.gap * .8 + Math.min(t - view.last, 60) * .2; if (view.gap > 27 && view.moving > .5) { view.moving = view.moving > .7 ? .7 : .5; view.gap = 16; points(view.moving); } }
    view.last = t;
    engine.GL.makeContextCurrent(view.gl); const more = engine._web_view_draw(); if (more) {   // it waits for something the engine still has in hand: look again now and then, and leave the engine the time
      const now = performance.now(); view.due = true; view.wait = now + Math.max(queue.length || slicing ? 400 : 60, Math.min(4 * (now - t), 300));
    }
    // Going to the part. What the engine still has in hand may be the plate of a printer that was just chosen, and then the view goes to the whole
    // plate after this: in that case it goes to the part once more when all is there, unless somebody has moved the view meanwhile.
    const go = m => { viewDo(m); if (m.room) viewDo({ do: 'zoom', factor: m.room, x: view.full[0] / 2, y: view.full[1] / 2 }); };
    if (view.after) { const m = view.after; view.after = null; go(m); view.once = more ? m : null; }
    else if (view.once && !more) { const m = view.once; view.once = null; go(m); }
    if (view.design) camera();
    view.frames++; view.ms += performance.now() - t;
  };
  frame();
}
// Over a design lie sizes and handles, which the page draws: it has to know where the picture is seen from.
let place = 0, seen = '';
function camera() {
  place ||= engine._malloc(168); engine._web_view_camera(place);
  const now = JSON.stringify(Array.from(new Float64Array(engine.wasmMemory.buffer, place, 21)));
  if (now !== seen) postMessage({ event: 'camera', data: seen = now });
}
// what is on the plate reaches the view with the next picture: a look at everything waits for that one
// Fewer points than the canvas has room for; the browser enlarges the picture.
const points = k => { if (k === view.scale) return; view.scale = k; const [w, h] = view.full.map(v => Math.max(1, Math.round(v * k))); view.canvas.width = w; view.canvas.height = h; engine.GL.makeContextCurrent(view.gl); engine._web_view_resize(w, h); inPoints(); };
// what the page said in shares of the picture and in its own points, in the points that are drawn now
const tellView = m => withText(JSON.stringify(m), p => engine._web_view_do(p));
const inPoints = () => { const [w, h] = view.full.map(v => v * view.scale); if (view.free) tellView({ do: 'free', x: view.free.x * w, y: view.free.y * h, r: view.free.r * w, b: view.free.b * h }); if (view.design) tellView({ do: 'design', on: true, scale: view.ui * view.scale }); };
const viewDo = m => {
  if (m.do === 'design') { view.design = m.on; view.ui = m.scale; seen = ''; if (m.on) { inPoints(); view.due = true; return; } }
  if (!m.now && /^(view|orbit|pan|zoom|zoom_to|drag_start|drag_move)$/.test(m.do)) view.once = null;
  if (m.do === 'free') { view.free = m; inPoints(); view.due = true; view.wait = 0; return; }
  if (/^(orbit|pan|zoom|drag_move)$/.test(m.do) || m.do === 'preview_set' && (m.set.layer_range || m.set.view_range)) { const now = performance.now(); if (now - view.moved > 250) view.began = now; view.moved = now; points(view.moving); }
  // places are in points of the whole picture; turning goes by the way of the finger
  if (view.scale !== 1 && m.do !== 'orbit' && m.x !== undefined) m = { ...m, x: m.x * view.scale, y: m.y * view.scale };
 if (m.do === 'zoom_to' && !m.now) view.after = { ...m, now: true }; else if (m.do !== 'redraw') withText(JSON.stringify(m), p => engine._web_view_do(p));
  view.due = true; view.wait = 0;
};

self.peek = () => ({ queue, beside: BESIDE, besides, slicing, due: view?.due, going: !!(view?.after || view?.once), frames: view?.frames, heap: engine?.wasmMemory.buffer.byteLength });   // for the tests
self.inside = () => ({ engine, view });   // so that a test can press on the engine harder than a page does

// Orders with a place in the picture. The page counts in its own points, the engine in those that are drawn now, which can be more or fewer (points).
const TAPS = ['colors.at', 'colors.letters', 'brim_ears.tap', 'measure.tap', 'boolean.tap', 'gizmo.cut_part_toggle', 'gizmo.cut_connector_tap'];
// these have a thread of their own and do not wait in the line (Main_web.cpp)
let besides = 0;   // how many of these are not answered yet
const BESIDE = ['cad.call', 'cad.view', 'make.hurry', 'mixed.blend', 'mixed.curve'];

onmessage = async ({ data: m }) => {
  try {
    if (m.type === 'start') await start(m);
    else if (m.type === 'call') { if (TAPS.includes(m.cmd) && view && view.scale !== 1) m.args = { ...m.args, x: m.args.x * view.scale, y: m.args.y * view.scale }; if (BESIDE.includes(m.cmd)) besides++; else queue.push(m.cmd); withText(m.cmd, c => withText(JSON.stringify(m.args ?? {}), a => engine._web_post(m.id, c, a))); }
    else if (m.type === 'write') { engine.FS.mkdirTree(m.path.slice(0, m.path.lastIndexOf('/'))); try { engine.FS.unlink(m.path); } catch {} engine.FS.writeFile(m.path, new Uint8Array(m.data));   // it would append to a file that is there
      postMessage({ event: 'done', id: m.id }); }
    else if (m.type === 'read') { const d = engine.FS.readFile(m.path); if (m.remove) engine.FS.unlink(m.path); postMessage({ event: 'done', id: m.id, data: d.buffer }, [d.buffer]); }
    else if (m.type === 'files') { for (const [n, t] of Object.entries(m.files)) { const p = `${m.root}/${n}`; engine.FS.mkdirTree(p.slice(0, p.lastIndexOf('/'))); try { engine.FS.unlink(p); } catch {} engine.FS.writeFile(p, t); } postMessage({ event: 'done', id: m.id }); }
    else if (m.type === 'tree') { const all = {}; const walk = d => { for (const n of engine.FS.readdir(m.root + d)) if (n !== '.' && n !== '..') { const p = `${d}/${n}`, s = engine.FS.stat(m.root + p); if ((s.mode & 0o170000) === 0o040000) walk(p); else if (/\.(json|info)$/.test(n)) all[p.slice(1)] = engine.FS.readFile(m.root + p, { encoding: 'utf8' }); } }; try { engine.FS.stat(m.root); } catch { return postMessage({ event: 'done', id: m.id, data: all }); } walk(''); postMessage({ event: 'done', id: m.id, data: all }); }
    // all files of a folder as they are; those in `have` are only named
    else if (m.type === 'folder') { const all = {}; let l = []; try { l = engine.FS.readdir(m.root); } catch {} for (const n of l) if (!n.startsWith('.') && !n.endsWith('.part')) all[n] = m.have.includes(n) ? null : engine.FS.readFile(`${m.root}/${n}`).buffer; postMessage({ event: 'done', id: m.id, data: all }); }
    else if (m.type === 'pack') { (await pack(m.name))(); postMessage({ event: 'done', id: m.id }); }
    else if (m.type === 'remove') { engine.FS.unlink(m.path); postMessage({ event: 'done', id: m.id }); }
    else if (m.type === 'rename') { engine.FS.rename(m.path, m.to); postMessage({ event: 'done', id: m.id }); }
    else if (m.type === 'cancel') withText(m.cmd, c => engine._web_cancel(c));
    else if (m.type === 'stays') stays = m.url;
    else if (m.type === 'answer') withText(JSON.stringify(m.data), a => engine._web_reply(a));
    else if (m.type === 'canvas') show(m);
    else if (m.type === 'size' && view) { view.full = [m.width, m.height]; view.scale = 0; points(view.still); view.due = true; view.wait = 0; }
    else if (m.type === 'view' && view) viewDo(m.what);
    else if (m.type === 'viewStats') { postMessage({ event: 'done', id: m.id, data: view && { frames: view.frames, ms: view.ms, scale: view.moving, graphics: view.graphics, software: view.soft, waits: view.due || queue.length > 0 } }); if (view) view.frames = view.ms = 0; }
    else if (m.type === 'heap') postMessage({ event: 'done', id: m.id, data: engine.wasmMemory.buffer.byteLength });
  } catch (e) {
    postMessage({ event: m.id ? 'done' : 'died', id: m.id, error: String(e && e.message || e) , data: String(e && e.stack || e)});
  }
};
