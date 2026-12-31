import { Engine } from './engine.js';
const $ = id => document.getElementById(id), q = new URLSearchParams(location.search), log = t => { $('log').textContent += t + '\n'; };
const say = t => { $('state').textContent = t; };

// The page's own files get the two headers for shared memory from sw.js; the browser applies them after one reload.
if ('serviceWorker' in navigator && !q.has('nosw')) {
  await navigator.serviceWorker.register('sw.js').catch(e => log('no service worker: ' + e.message));
  if (!crossOriginIsolated && !sessionStorage.reloaded) {
    await Promise.race([navigator.serviceWorker.ready, new Promise(r => setTimeout(r, 4000))]);
    if (navigator.serviceWorker.controller || (await navigator.serviceWorker.getRegistration())?.active) { sessionStorage.reloaded = 1; location.reload(); await new Promise(() => {}); }
  }
}
const kind = q.get('kind') || (crossOriginIsolated ? 'mt' : 'st'), threads = kind === 'st' ? 1 : Number(q.get('threads')) || Math.min(navigator.hardwareConcurrency || 2, 8);
const engine = window.engine = new Engine();
engine.addEventListener('log', e => log(typeof e.detail === 'string' ? e.detail : JSON.stringify(e.detail)));
engine.addEventListener('died', e => { say('The engine stopped: ' + e.detail); document.querySelectorAll('button,select,input').forEach(x => { x.disabled = true; }); window.died = e.detail; });
engine.addEventListener('ask', e => { const b = e.detail.question.buttons ?? [], yes = confirm(e.detail.question.message ?? 'Continue?'); e.detail.answer({ id: (yes ? b[0] : b.at(-1))?.id }); });

const t0 = performance.now(), num = window.numbers = { kind, threads, isolated: crossOriginIsolated };
const fill = async type => {
  const list = await engine.call('presets.list', { type });
  $(type).replaceChildren(...list.map(p => Object.assign(document.createElement('option'), { value: p.name, textContent: p.label, selected: p.selected })));
};
const refill = async () => { for (const t of ['printer', 'print', 'filament']) await fill(t); };
const ready = on => { for (const id of ['file', 'printer', 'print', 'filament']) $(id).disabled = !on; $('slice').disabled = !on || !num.model; };

try {
  Object.assign(num, await engine.start({ kind, threads, vendors: ['BBL'] }));
  const first = await engine.timed('init', { resources: '/res', data: '/data', language: 'en' });
  num.init = Math.round(first.ms);
  // the choices of the setup wizard: this printer with its usual nozzle and the materials its maker recommends
  if (first.ok.first_run) {
    const t = performance.now();
    await engine.call('guide.open', { page: 'printers' });
    await engine.call('guide.message', { message: JSON.stringify({ command: 'save_userguide_models', data: [{ model: 'Bambu Lab A1' }] }) });
    await engine.call('guide.message', { message: JSON.stringify({ command: 'user_guide_finish' }) });
    num.setup = Math.round(performance.now() - t);
  }
  await engine.call('presets.select', { type: 'printer', name: 'Bambu Lab A1 0.4 nozzle' });
  await engine.call('presets.select', { type: 'print', name: '0.20mm Standard @BBL A1' });
  await engine.call('presets.select', { type: 'filament', name: 'Bambu PLA Basic @BBL A1' });
  await refill();
  num.ready = Math.round(performance.now() - t0);
  say(`Ready (${kind === 'st' ? 'one thread' : threads + ' threads'}).`);
  ready(true);
  log(JSON.stringify(num));
  window.isReady = true;
  if (!q.has('noview')) showView();
} catch (e) { say('It did not start: ' + e.message); log(e.stack || String(e)); window.died = e.message; }

for (const type of ['printer', 'print', 'filament'])
  $(type).onchange = async () => { ready(false); try { await engine.call('presets.select', { type, name: $(type).value }); await refill(); } catch (e) { say(e.message); } ready(true); };

const open = window.openModel = async file => {
  ready(false); say('Opening ' + file.name);
  try {
    const t = performance.now(), path = '/in/' + file.name.replace(/[^\w.\- ]/g, '_');
    await engine.write(path, await file.arrayBuffer());
    await engine.call('project.new', { skip_confirm: true });
    const s = await engine.call('project.load', { paths: [path], names: [file.name], ask_multi: false });
    num.open = Math.round(performance.now() - t);
    num.model = file.name; num.facets = s.objects.reduce((n, o) => n + o.facets, 0);
    $('model').textContent = s.objects.map(o => `${o.name}: ${o.size.map(x => x.toFixed(1)).join(' × ')} mm, ${o.facets.toLocaleString()} triangles`).join('; ');
    say(s.objects.length ? 'Opened.' : 'There was nothing in that file.');
  } catch (e) { say('It could not be opened: ' + e.message); num.model = ''; }
  $('save').disabled = true; $('result').hidden = true; $('layerRow').hidden = true; preview(false); ready(true);
};
$('file').onchange = () => $('file').files[0] && open($('file').files[0]);
document.ondragover = e => { e.preventDefault(); document.body.classList.add('drop'); };
document.ondragleave = () => document.body.classList.remove('drop');
document.ondrop = e => { e.preventDefault(); document.body.classList.remove('drop'); if (e.dataTransfer.files[0] && !$('file').disabled) open(e.dataTransfer.files[0]); };

// the app's own 3D view: drag turns it, two fingers or the right button move it, the wheel zooms
function showView() {
  const c = $('view'), size = () => [Math.round(c.clientWidth * devicePixelRatio), Math.round(c.clientHeight * devicePixelRatio)], at = new Map(); let gap = 0;
  engine.canvas(c, ...size());
  new ResizeObserver(() => engine.resize(...size())).observe(c);
  const k = devicePixelRatio, px = e => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) * k, (e.clientY - r.top) * k]; };
  c.oncontextmenu = e => e.preventDefault();
  c.onpointerdown = e => { c.setPointerCapture(e.pointerId); at.set(e.pointerId, px(e)); gap = 0; };
  c.onpointerup = c.onpointercancel = e => { at.delete(e.pointerId); gap = 0; };
  c.onpointermove = e => {
    if (!at.has(e.pointerId)) return;
    const [x0, y0] = at.get(e.pointerId), [x, y] = px(e); at.set(e.pointerId, [x, y]);
    if (at.size === 1) return engine.view({ do: e.buttons & 2 || e.shiftKey ? 'pan' : 'orbit', x: x - x0, y: y - y0 });
    const [a, b] = [...at.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]);
    engine.view({ do: 'pan', x: (x - x0) / 2, y: (y - y0) / 2 }); if (gap) engine.view({ do: 'zoom', factor: d / gap, x: (a[0] + b[0]) / 2, y: (a[1] + b[1]) / 2 }); gap = d;
  };
  c.addEventListener('wheel', e => { e.preventDefault(); const [x, y] = px(e); engine.view({ do: 'zoom', factor: Math.exp(-e.deltaY / 600), x, y }); }, { passive: false });
}
let previewOn = false;
const preview = window.showPreview = on => { previewOn = on; engine.view({ do: 'preview', on, plate: 0 }); $('mode').textContent = on ? 'Show the model' : 'Show the layers'; $('layer').disabled = !on; };
$('mode').onclick = () => preview(!previewOn);
engine.addEventListener('preview', e => { const n = e.detail.layers?.length; if (!n) return; num.previewLayers = n; $('layer').max = n - 1; $('layer').value = e.detail.layer_range[1]; $('layerText').textContent = `${e.detail.layer_range[1] + 1} of ${n}`; });
$('layer').oninput = () => engine.view({ do: 'preview_set', set: { layer_range: [0, Number($('layer').value)] } });

const clock = s => [s / 3600, s / 60 % 60].map(Math.floor).map((v, i) => v ? v + ['h', 'm'][i] + ' ' : '').join('') + Math.round(s % 60) + 's';
const slice = window.sliceNow = async () => {
  ready(false); $('stop').hidden = false; $('bar').hidden = false; $('bar').value = 0; $('save').disabled = true;
  try {
    const t = performance.now(), r = await engine.slice(p => { $('bar').value = p.percent; say(p.text || 'Slicing'); });
    num.slice = Math.round(performance.now() - t); num.heap = await engine.heap(); num.time = r.time; num.weight = r.weight;
    $('time').textContent = clock(r.time); $('weight').textContent = r.weight.toFixed(2) + ' g'; $('layers').textContent = num.layers = r.layers;
    $('result').hidden = false; $('save').disabled = false; $('layerRow').hidden = false; preview(true); say(`Sliced in ${(num.slice / 1000).toFixed(1)} s.`); log(JSON.stringify(num));
    return num;
  } catch (e) { say(e.message === 'canceled' ? 'Stopped.' : 'It could not be sliced: ' + e.message); throw e; } finally { $('stop').hidden = true; $('bar').hidden = true; ready(true); }
};
$('slice').onclick = () => slice().catch(() => {});
$('stop').onclick = () => engine.cancel();

window.printFile = async () => {
  const t = performance.now(); await engine.call('project.export_sliced', { path: '/out/p.gcode.3mf', plate: 0 });
  const d = await engine.read('/out/p.gcode.3mf'); num.export = Math.round(performance.now() - t); num.heapEnd = await engine.heap(); num.fileBytes = d.byteLength; return d;
};
$('save').onclick = async () => {
  const name = num.model.replace(/\.[^.]*$/, '') + '.gcode.3mf';
  try {
    // Chrome's own save dialog can write straight to a card in the reader; otherwise the file lands in Downloads.
    const to = window.showSaveFilePicker && !q.has('download') ? await showSaveFilePicker({ suggestedName: name, types: [{ description: 'Print file', accept: { 'model/3mf': ['.3mf'] } }] }) : null;
    say('Writing the print file'); const d = await window.printFile();
    if (to) { const w = await to.createWritable(); await w.write(d); await w.close(); } else { const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([d], { type: 'model/3mf' })), download: name }); a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 60000); }
    say(`Saved ${name} (${(d.byteLength / 1e6).toFixed(1)} MB).`);
  } catch (e) { if (e.name !== 'AbortError') say('It could not be saved: ' + e.message); }
};
