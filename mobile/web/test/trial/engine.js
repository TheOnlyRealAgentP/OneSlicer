// The page's handle on the engine: the Android app's commands as promises.
export class Engine extends EventTarget {
  #w; #next = 1; #wait = new Map(); #loaded;
  constructor() { super(); }
  start(options) {
    this.#w = new Worker('worker.js', { type: 'module' });
    this.#w.onmessage = ({ data: m }) => this.#message(m);
    this.#w.onerror = e => this.#emit('died', e.message || 'the engine could not be loaded');
    this.#w.postMessage({ type: 'start', ...options });
    return new Promise((ok, no) => { this.#loaded = { ok, no }; });
  }
  #emit(kind, detail) { this.dispatchEvent(new CustomEvent(kind, { detail })); }
  #message(m) {
    if (m.event === 'loaded') return this.#loaded.ok(JSON.parse(m.data));
    if (m.event === 'result' || m.event === 'done') {
      const r = m.event === 'result' ? JSON.parse(m.data) : m, w = this.#wait.get(r.id);
      this.#wait.delete(r.id);
      if (!w) return;
      if ('error' in r) w.no(Object.assign(new Error(r.error), { ms: r.ms })); else w.ok(m.event === 'result' ? (w.raw ? r : r.ok) : r.data);
      return;
    }
    if (m.event === 'died') { this.#loaded?.no(new Error(m.data)); for (const w of this.#wait.values()) w.no(new Error(m.data)); this.#wait.clear(); return this.#emit('died', m.data); }
    let d = m.data; try { d = JSON.parse(m.data); } catch {}
    if (m.event === 'ask') return this.#emit('ask', { question: d, answer: a => this.#w.postMessage({ type: 'answer', data: a }) });
    this.#emit(m.event, d);
  }
  #send(m, transfer = [], raw = false) { const id = this.#next++; return new Promise((ok, no) => { this.#wait.set(id, { ok, no, raw }); this.#w.postMessage({ ...m, id }, transfer); }); }
  call(cmd, args) { return this.#send({ type: 'call', cmd, args }); }
  timed(cmd, args) { return this.#send({ type: 'call', cmd, args }, [], true); }
  write(path, buffer) { return this.#send({ type: 'write', path, data: buffer }, [buffer]); }
  read(path, remove = true) { return this.#send({ type: 'read', path, remove }); }
  heap() { return this.#send({ type: 'heap' }); }
  cancel() { return this.call('slice.cancel', {}); }
  stop() { this.#w?.terminate(); }
  // the 3D view: a canvas once, then what to do in it
  canvas(c, width, height) { const o = c.transferControlToOffscreen(); o.width = width; o.height = height; this.#w.postMessage({ type: 'canvas', canvas: o, width, height }, [o]); }
  resize(width, height) { this.#w.postMessage({ type: 'size', width, height }); }
  view(what) { this.#w.postMessage({ type: 'view', what }); }
  viewStats() { return this.#send({ type: 'viewStats' }); }
  // slices the plate; onProgress gets { percent, text }
  slice(onProgress) {
    return new Promise((ok, no) => {
      let last = {};
      const step = e => { const s = e.detail; if (s.state === 'progress') onProgress?.(s); else if (s.state !== 'warning') last = s; };
      const end = () => { this.removeEventListener('slice', step); this.removeEventListener('slice_finished', end); this.removeEventListener('died', dead); last.state === 'done' ? ok(last) : no(new Error(last.text || last.state || 'nothing was sliced')); };
      const dead = e => { this.removeEventListener('slice', step); this.removeEventListener('slice_finished', end); no(new Error(e.detail)); };
      this.addEventListener('slice', step); this.addEventListener('slice_finished', end); this.addEventListener('died', dead, { once: true });
      this.call('slice.start', { plate: 0 }).catch(no);
    });
  }
}
