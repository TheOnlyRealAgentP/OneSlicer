// The tests of "Texture": a picture as a relief on the painted part of a surface, with the mouse, with fingers and on a phone. Run by page.mjs.
import { open, has, idle, text, press, printer, give, o, soon } from './drive.mjs';
import { mode } from './settings.mjs';
import { listen, call, send } from './work.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const wait = ms => new Promise(r => setTimeout(r, ms));
/// a PNG file in color, made of what `at` says for every point
const png = (w, h, at) => {
  const raw = Buffer.concat(Array.from({ length: h }, (_, y) => Buffer.concat([Buffer.from([0]), ...Array.from({ length: w }, (_, x) => Buffer.from(at(x, y)))])));
  const chunk = (t, d) => { const c = Buffer.concat([Buffer.from(t), d]), n = Buffer.alloc(4), s = Buffer.alloc(4); n.writeUInt32BE(d.length); s.writeUInt32BE(zlib.crc32(c)); return Buffer.concat([n, c, s]); }, head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
};

export default ({ take, slice, notes, ready, model, gcodeOf }) => {
  const tap = async (p, sel) => { await press(p, sel); await wait(150); await idle(p); };
  const state = p => call(p, 'texdisp.state');
  const layer = async p => { const st = await state(p); return st.layers.find(l => l.slot === st.active); };
  const facets = async p => (await call(p, 'project.state')).objects[0].facets;
  const slide = async (p, id, v) => { await has(p, `#${id}`); await p.$eval(`#${id}`, (e, v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); }, v); await wait(120); await idle(p); };
  const list = async (p, id, t) => { await has(p, id); await p.$eval(id, (e, t) => { e.value = [...e.options].findIndex(x => x.text === t); e.dispatchEvent(new Event('change', { bubbles: true })); }, t); await wait(150); await idle(p); assert.equal(await p.$eval(id, e => e.selectedOptions[0].text), t); };
  const shot = (p, n) => p.screenshot({ path: `${o.shots}/tex-${n}.png` });
  /// the tool is opened with one part on the plate
  const start = async (b, s, file = 'cube20.stl', m = 'middle', q) => {
    const first = (await b.pages())[0]; await listen(first); if (q) await q(first);
    const p = await ready(b, s); await give(p, model(file)); await mode(p, m); await tool(p); return p;
  };
  const tool = async p => { await press(p, '#tool-texture'); await has(p, '#tx-bake'); await idle(p); };
  /// the picture as numbers, small, without what lies over it
  const picture = p => p.evaluate(() => { const c = document.querySelector('#view'), d = document.createElement('canvas'); d.width = 80; d.height = 60; const g = d.getContext('2d'); g.drawImage(c, 0, 0, 80, 60); return [...g.getImageData(0, 0, 80, 60).data]; });
  const differs = (a, b) => a.reduce((n, v, i) => n + (Math.abs(v - b[i]) > 16 ? 1 : 0), 0) / a.length;
  /// until the relief is in the picture: the engine makes it beside its commands
  const seen = async (p, was, least = 0.01) => { for (let i = 0; ; i++) { await wait(250); const now = await picture(p); if (differs(was, now) > least) return now; assert.ok(i < 240, 'the picture never changed'); } };
  const drag = async (p, a, b, n = 8) => { await p.mouse.move(...a); await p.mouse.down(); for (let i = 1; i <= n; i++) { await p.mouse.move(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n); await wait(40); } await p.mouse.up(); await wait(250); await idle(p); };
  const box = (p, q) => p.$eval(q, e => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, cx: r.x + r.width / 2, cy: r.y + r.height / 2 }; });
  /// a place on the part: the picture is centered on it, but the box of the tool lies at its left
  const onPart = async p => { const v = await box(p, '#view'); return [v.cx, v.cy]; };
  const choose = async (p, id, f) => { const [c] = await Promise.all([p.waitForFileChooser(), press(p, id)]); await c.accept([f]); await wait(400); await idle(p); };
  const pictures = p => p.waitForFunction(() => document.querySelectorAll('.tx-lib img').length === document.querySelectorAll('.tx-lib li > button:first-child').length - 1 && [...document.querySelectorAll('.tx-lib img')].every(e => e.complete && e.naturalWidth === 128), { timeout: 60e3 });
  return {
    async texture(b, s) {   // the whole part, another texture, deeper, baked, sliced, and back again
      const p = await start(b, s), before = await facets(p); assert.equal(before, 12); assert.match(await text(p, '#tool'), /Nothing is painted yet/); assert.equal(await p.$eval('#tx-bake', e => e.disabled), true); await shot(p, 'open');
      let was = await picture(p); await tap(p, '#tx-all'); assert.equal(await p.$eval('#tx-bake', e => e.disabled), false); was = await seen(p, was); await shot(p, 'all');
      await press(p, '#tx-pick'); await has(p, 'dialog[open] .tx-lib'); assert.ok(await p.$$eval('.tx-lib li', l => l.length) > 40); await pictures(p); await shot(p, 'library');
      await p.evaluate(() => [...document.querySelectorAll('.tx-lib button')].find(x => x.title === 'Bricks').click()); await wait(200); await idle(p); assert.equal(await p.$('dialog[open]'), null); assert.match(await text(p, '#tx-pick'), /Bricks/); was = await seen(p, was);
      await slide(p, 'tx-depth', 340); let l = await layer(p); assert.match(await text(p, '#tx-depth-text'), /^3\.\d+ mm$/); assert.ok(Math.abs(l.depth - 3.55) < 0.1, `${l.depth}`); await seen(p, was); await slide(p, 'tx-depth', 214); await slide(p, 'tx-rotation', 90); l = await layer(p); assert.equal(l.rotation, 90); assert.ok(Math.abs(l.depth - 0.4) < 0.02, `${l.depth}`);
      for (const id of ['tx-invert', 'tx-edge_smoothing']) { await tap(p, `label:has(#${id})`); assert.equal(await p.$eval(`#${id}`, e => e.checked), true, id); } l = await layer(p); assert.deepEqual([l.invert, l.edge_smoothing], [true, true]); await tap(p, 'label:has(#tx-invert)');
      // a second layer, taken away again
      await tap(p, '#tx-add'); assert.match(await text(p, '#tool'), /2 \/ 8/); await list(p, '#tx-blend', 'Subtract'); assert.equal((await layer(p)).blend, 1); await tap(p, '[id^=tx-row-]'); assert.match(await text(p, '#tx-pick'), /Bricks/); assert.equal(await p.$('#tx-blend'), null, 'the first layer always adds'); await tap(p, '#tx-down'); assert.equal((await state(p)).layers.length, 2); await tap(p, '[id^=tx-row-]'); await tap(p, '#tx-remove'); assert.equal((await state(p)).layers.length, 1); if (!await p.$('#tx-pick')) await tap(p, '[id^=tx-row-]'); assert.match(await text(p, '#tx-pick'), /Bricks/);
      await press(p, '#tx-bake'); await has(p, '#work'); await idle(p); const after = await facets(p); console.log(`  ${after} triangles`); assert.ok(after > 50e3, `${after}`); assert.equal(await notes(p), null); assert.match(await text(p, '#tool'), /Nothing is painted yet/); await press(p, '#tool-done'); await wait(400); await shot(p, 'baked');
      await slice(p); const g = gcodeOf(await take(b, p)); assert.ok(g.length > 1e6, 'a rough surface has many moves'); await press(p, '#tab-prepare'); await idle(p); await tap(p, '#tool-undo'); assert.equal(await facets(p), 12, 'one step back'); return p;
    },
    async texturebrush(b, s) {   // with the brush, a single face, up to an edge, and off again
      const p = await start(b, s), at = await onPart(p), painted = async () => (await layer(p)).painted; assert.equal(await painted(), false);
      await drag(p, at, [at[0] + 60, at[1] + 10]); assert.equal(await painted(), true, 'a stroke'); assert.doesNotMatch(await text(p, '#tool'), /Nothing is painted/); await wait(1500); await shot(p, 'stroke');
      await tap(p, '#tx-nothing'); assert.equal(await painted(), false); await tap(p, 'label:has(#tx-brush-pointer)'); assert.match(await text(p, '#tool'), /Click a triangle/); await drag(p, at, at, 1); assert.equal(await painted(), true, 'one face'); await tap(p, '#tx-nothing');
      await tap(p, 'label:has(#tx-brush-smart_fill)'); await has(p, '#paint-angle'); await drag(p, at, at, 1); assert.equal(await painted(), true, 'up to the edge'); await press(p, '#tx-bake'); await wait(200); await idle(p); const side = await facets(p); console.log(`  one side: ${side} triangles`); assert.ok(side > 5000 && side < 200e3); await tap(p, '#tool-undo');
      if (!await p.$('#tx-bake')) await tool(p); assert.equal(await painted(), true, 'the paint is there again'); await tap(p, 'label:has(#tx-erase-true)'); await drag(p, at, at, 1); assert.equal(await painted(), false, 'erased'); assert.equal(await notes(p), null); return p;
    },
    async texturemine(b, s) {   // a picture of one's own: imported, used, still there in the next visit, taken away after a question
      const f = path.join(fs.mkdtempSync(path.join(o.tmp, 'tex-')), 'my waves.png'); fs.writeFileSync(f, png(96, 64, (x, y) => { const v = Math.round(127 + 127 * Math.sin((x + y) / 6)); return [v, Math.round(v / 2), 40]; }));
      let p = await start(b, s); await press(p, '#tx-pick'); await has(p, '.tx-lib'); await choose(p, '#tx-import', f); assert.equal(await p.$('dialog[open]'), null); assert.match(await text(p, '#tx-pick'), /my waves/); let l = await layer(p); assert.equal(l.has_color, true, 'a picture in color'); await tap(p, 'label:has(#tx-color)'); assert.equal((await layer(p)).color, true); assert.ok(await p.$('#tx-mix') && await p.$('#tx-despeckle'));
      await p.reload({ waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await give(p, model('cube20.stl')); await tool(p); await press(p, '#tx-pick'); await has(p, '.tx-lib'); await pictures(p); assert.equal(await p.$$eval('.tx-lib [title="my waves"]', l => l.length), 1, 'kept for the next visit'); await shot(p, 'mine'); await p.click('.tx-lib [title="my waves"]'); await wait(300); await idle(p); assert.match(await text(p, '#tx-pick'), /my waves/);
      await press(p, '#tx-pick'); await has(p, '.tx-lib'); await press(p, '.tx-lib [aria-label="Remove my waves"]'); await has(p, '#dialog .answers'); assert.match(await text(p, '#dialog'), /my waves/); await p.evaluate(() => [...document.querySelectorAll('.answers button')].find(x => x.innerText === 'Yes').click()); await has(p, '.tx-lib'); await wait(300); await soon(async () => assert.equal(await p.$('.tx-lib [title="my waves"]'), null)); await p.keyboard.press('Escape'); await wait(200);
      assert.ok(await p.evaluate(async () => (await (await caches.open('oneslicer-textures')).keys()).length) === 0, 'and gone from this device'); assert.equal(await notes(p), null); return p;
    },
    async textureadjust(b, s) {   // brighter, sharper; not taken; and as a copy
      const p = await start(b, s); await tap(p, '#tx-all'); await press(p, '#tx-adjust'); await has(p, 'dialog[open] .tx-shot img'); await idle(p); const src = () => p.$eval('.tx-shot img', e => e.src), first = await src(); assert.match(await text(p, '#dialog'), /grayscale/); assert.equal(await p.$eval('#tx-hue', e => e.disabled), true); assert.equal(await p.$eval('#tx-adjust-save', e => e.disabled), true);
      await slide(p, 'tx-brightness', 0.5); await p.waitForFunction(f => document.querySelector('.tx-shot img')?.src !== f, { timeout: 20e3 }, first); assert.equal(await text(p, '#tx-brightness-text'), '0.50'); await shot(p, 'adjust'); await tap(p, '#tx-adjust-reset'); assert.equal(await p.$eval('#tx-brightness', e => e.value), '0');
      await slide(p, 'tx-contrast', 0.4); await p.keyboard.press('Escape'); await wait(500); await idle(p); assert.equal(await p.$('dialog[open]'), null); assert.equal((await state(p)).adjust, null, 'closed is not taken');
      const n = (await state(p)).library.length; await press(p, '#tx-adjust'); await has(p, 'dialog[open] .tx-shot img'); await idle(p); await slide(p, 'tx-blur', 0.3); await tap(p, '#tx-adjust-save'); await wait(300); await idle(p); assert.equal(await p.$('dialog[open]'), null); const st = await state(p); assert.equal(st.library.length, n + 1); assert.equal(st.layers[0].image, st.library.find(e => e.source === 1).path); assert.equal(await notes(p), null); return p;
    },
    async textureuv(b, s) {   // the surface laid flat: unwrapped, a piece chosen, moved, turned, taken back; the views that belong to it
      const p = await start(b, s); await tap(p, '#tx-all'); await list(p, '#tx-mapping', 'Unwrap (LSCM)'); if (!await p.$('#uv')) await tap(p, '#tx-uv'); await has(p, '#uv-canvas'); await wait(400);
      if (await p.$('#uv-unwrap.due')) { await press(p, '#uv-unwrap'); } await p.waitForFunction(() => /6 islands, 12 faces/.test(document.querySelector('#uv-foot')?.innerText), { timeout: 30e3 }); await idle(p); await wait(400); await shot(p, 'uv');
      const view = () => call(p, 'texdisp.uv').then(r => r.uv_view), c = await box(p, '#uv-canvas'); let v = await view(); const on = (v, i) => [c.x + ((v.uvs[i * 2] - v.pan[0]) / v.half[0] + 1) * c.w / 2, c.y + ((v.uvs[i * 2 + 1] - v.pan[1]) / v.half[1] + 1) * c.h / 2];
      const inside = v.uvs.every((_, i) => { if (i % 2) return true; const [x, y] = on(v, i / 2); return x > c.x - 2 && x < c.x + c.w + 2 && y > c.y - 2 && y < c.y + c.h + 2; }); assert.ok(inside, 'all pieces are in sight');
      const middle = v => { const l = v.vertex_island.map((n, i) => n === 0 ? on(v, i) : null).filter(Boolean); return [0, 1].map(k => l.reduce((n, q) => n + q[k], 0) / l.length); };
      const at = middle(v); await p.mouse.click(at[0] + 3, at[1] + 5); await p.waitForFunction(() => /selected/.test(document.querySelector('#uv-foot')?.innerText), { timeout: 10e3 }); assert.equal(await p.$eval('#uv-cut', e => e.disabled), false); v = await view(); assert.deepEqual(v.selection, [0]);
      const place = async () => middle(await view()), from = await place(); await drag(p, [from[0] + 3, from[1] + 5], [from[0] + 43, from[1] + 25]); await wait(300); let to = await place(); assert.ok(Math.abs(to[0] - from[0] - 40) < 6 && Math.abs(to[1] - from[1] - 20) < 6, `moved from ${from} to ${to}`); await shot(p, 'uv-moved');
      // turned with the key of the program, or with the button
      const width = v => { const l = v.vertex_island.map((n, i) => n === 0 ? on(v, i) : null).filter(Boolean).map(q => q[0]); return Math.max(...l) - Math.min(...l); }, w = width(await view()); await press(p, '#uv-turn'); await wait(200); await p.mouse.move(to[0] + 80, to[1] + 10); await wait(100); await p.mouse.move(to[0] + 60, to[1] + 70); await wait(300); await shot(p, 'uv-turned'); assert.match(await text(p, '#uv-foot'), /Rotating island/); await p.mouse.click(to[0] + 60, to[1] + 70); await wait(400); assert.ok(Math.abs(width(await view()) - w) > 4, 'it lies at an angle');
      await press(p, '#uv-clear-edits').catch(() => {}); for (const [id, n] of [['tx-view-2', 2], ['tx-view-3', 3]]) { await tap(p, `label:has(#${id})`); assert.equal((await state(p)).view, n); await wait(500); await shot(p, id); } await press(p, '#uv-bg-1'); await wait(500); assert.equal((await state(p)).uv.background, 1); await press(p, '#uv-mode-1'); await wait(300); assert.equal((await state(p)).uv.select_mode, 1);
      const q = await box(p, '#uv-canvas'), h = (await view()).half[0]; await p.mouse.move(q.cx, q.cy); await p.mouse.wheel({ deltaY: -240 }); await wait(400); assert.ok((await view()).half[0] < h, 'the wheel makes it larger'); await press(p, '#uv-frame'); await wait(300);
      await press(p, '#uv-close'); await p.waitForFunction(() => !document.querySelector('#uv'), { timeout: 10e3 }); await idle(p); await tap(p, 'label:has(#tx-view-0)'); await press(p, '#tx-bake'); await wait(200); await idle(p); assert.ok(await facets(p) > 50e3); assert.equal(await notes(p), null); return p;
    },
    async textureframe(b, s) {   // thrown onto the part from where one looks, all over or through a frame
      const p = await start(b, s); await list(p, '#tx-mapping', 'From view'); await tap(p, 'label:has(#tx-visible)'); let l = await layer(p); assert.equal(l.projection, 'view'); assert.equal(l.painted, true, 'what is seen is painted'); await tap(p, '#tx-capture'); await tap(p, '#tx-nothing');
      await tap(p, 'label:has(#tx-open)'); await has(p, '#tx-frame'); await p.waitForFunction(() => document.querySelector('#tx-frame img').naturalWidth > 0, { timeout: 20e3 }); let f = await box(p, '#tx-frame'); const v = await box(p, '#view'); assert.ok(Math.abs(f.cx - v.cx) < 3 && Math.abs(f.w - v.w / 2) < 3, JSON.stringify(f)); await drag(p, [f.cx, f.cy], [f.cx + 60, f.cy - 20]); let g = await box(p, '#tx-frame'); assert.ok(Math.abs(g.x - f.x - 60) < 2 && Math.abs(g.y - f.y + 20) < 2);
      await drag(p, [g.x + g.w - 5, g.y + g.h - 5], [g.x + g.w - 125, g.y + g.h - 45]); f = await box(p, '#tx-frame'); assert.ok(Math.abs(f.w - g.w + 120) < 3 && Math.abs(f.h - g.h + 40) < 3, JSON.stringify([f, g])); await p.focus('#tx-frame'); await p.keyboard.press('ArrowLeft'); assert.ok(Math.abs((await box(p, '#tx-frame')).x - f.x + 8) < 1); await slide(p, 'tx-opacity', 80); assert.match(await p.$eval('#tx-frame img', e => e.getAttribute('style')), /0\.31/); await shot(p, 'frame');
      await tap(p, '#tx-frame-apply'); l = await layer(p); assert.deepEqual([l.projective, l.painted], [true, true]); assert.match(await text(p, '#tool'), /Placed by projection frame/); await wait(2500); await shot(p, 'framed'); await tap(p, '#tx-frame-clear'); assert.equal((await layer(p)).projective, false);
      // beside the part there is nothing to put it on, and that is said
      await p.evaluate(() => { const e = document.querySelector('#tx-frame'); e.focus(); }); for (let i = 0; i < 200; i++) await p.keyboard.press('ArrowRight'); for (let i = 0; i < 90; i++) await p.keyboard.press('ArrowUp'); await tap(p, '#tx-frame-apply'); assert.match(await notes(p) ?? '', /Nothing of the model is inside the frame|could not be applied/); await tap(p, 'label:has(#tx-open)'); assert.equal(await p.$('#tx-frame'), null); return p;
    },
    async textureplace(b, s) {   // pulled in the picture itself
      const p = await start(b, s); await tap(p, '#tx-place'); assert.match(await notes(p) ?? '', /Paint something with this layer first/); await tap(p, '#tx-all'); await tap(p, '#tx-place'); assert.equal((await state(p)).adjust_placement, true); assert.equal(await p.$eval('#tx-place', e => e.getAttribute('aria-pressed')), 'true'); await wait(800); await shot(p, 'place'); await tap(p, '#tx-place'); assert.equal((await state(p)).adjust_placement, false); return p;
    },
    async texturepro(b, s) {   // the mesh is prepared by hand
      const p = await start(b, s, 'cube20.stl', 'pro'); await tap(p, '#tx-all'); assert.equal(await p.$('#tx-mesh-remesh_edge'), null); await tap(p, 'label:has(#tx-pro)'); await has(p, '#tx-mesh-remesh_edge'); if (await p.$eval('#tx-mesh-adaptive', e => e.checked)) await tap(p, 'label:has(#tx-mesh-adaptive)');
      await slide(p, 'tx-mesh-steps', 3); await tap(p, '#tx-sub-look'); assert.match(await text(p, '#tool'), /Preview: [\d,. ]+ triangles/); assert.match(await text(p, '#tool'), /takes the painting away/); await shot(p, 'pro'); await tap(p, '#tx-sub'); assert.equal(await facets(p), 12 * 64); assert.match(await text(p, '#tool'), /not painted/); await tap(p, '#tx-all'); await tap(p, '#tx-sub-look'); await slide(p, 'tx-mesh-remesh_edge', 300); await tap(p, '#tx-remesh'); const n = await facets(p); console.log(`  ${n} triangles after remeshing`); assert.ok(n !== 768 && n > 12);
      await tap(p, 'label:has(#tx-mesh-adaptive)'); assert.ok(await p.$('#tx-mesh-target')); await tap(p, 'label:has(#tx-smooth)'); assert.ok(await p.$('#tx-smooth_strength')); await slide(p, 'tx-smooth_iterations', 4); assert.equal((await state(p)).options.smooth_iterations, 4); await slide(p, 'tx-budget_k', 100); assert.equal((await state(p)).options.budget_k, 100); await press(p, '#tx-bake'); await wait(200); await idle(p); const m = await facets(p); console.log(`  ${m} with a budget of 100 k`); assert.ok(m > 20e3 && m < 130e3); return p;
    },
    async texturesmall(b, s) {   // a phone has no 3 GB for the finest relief of a large part: it is made coarser, and that is said
      const p = await start(b, s, '3DBenchy.stl', 'middle', q => q.evaluateOnNewDocument(() => Object.defineProperty(navigator, 'deviceMemory', { get: () => 2 }))); await tap(p, '#tx-all'); await p.waitForFunction(() => /does not have the memory for the finest relief/.test(document.querySelector('#tool')?.innerText), { timeout: 120e3 }); await press(p, '#tx-bake'); await wait(200); await idle(p); const n = await facets(p); console.log(`  ${n} triangles`); /* the mesh is made anew for it, as fine as the device allows: with fewer triangles than the boat had is fine, too */ assert.ok(n !== 225154 && n > 1e5, 'baked'); assert.match(await text(p, '#tool'), /Nothing is painted yet/); assert.equal(await notes(p), null); await shot(p, 'small');
      for (const w of p.workers()) if (/worker\.js/.test(w.url())) { const mb = await w.evaluate(() => self.peek().heap / 1048576); console.log(`  ${mb.toFixed(0)} MB`); assert.ok(mb < 900); } await press(p, '#tool-done'); await slice(p); return p;
    },
    // for texture.sh: the same reliefs as the program for Linux makes them, written as files
    ...(o.same ? { async texturesame(b, s) {
      const p = await start(b, s); await tap(p, '#tool-done');
      for (const [name, file, texture, layer] of JSON.parse(fs.readFileSync(path.join(o.same, 'cases.json')))) {
        await call(p, 'objects.delete_all'); await send(p, { type: 'write', path: `/in/${file}`, data: [...fs.readFileSync(model(file))] }); await call(p, 'project.load', { paths: [`/in/${file}`] }); await call(p, 'selection.set', { items: [{ obj: 0, inst: -1, vol: -1 }] }); await call(p, 'gizmo.set', { name: 'Texture displacement' });
        await call(p, 'texdisp.set_texture', { slot: 0, path: `/res/textures/displacement/${texture}.png` }); await call(p, 'texdisp.layer', { slot: 0, ...layer }); await call(p, 'texdisp.select_all', { paint: true }); await call(p, 'texdisp.bake'); await call(p, 'export.stl', { path: '/out/relief.stl' }); await call(p, 'gizmo.set', { name: '' });
        const got = await p.evaluate(id => new Promise(ok => { const w = window.engineWorker, h = e => { if (e.data.event !== 'done' || e.data.id !== id) return; w.removeEventListener('message', h); const r = new FileReader(); r.onload = () => ok(r.result.split(',')[1]); r.readAsDataURL(new Blob([e.data.data])); }; w.addEventListener('message', h); w.postMessage({ type: 'read', path: '/out/relief.stl', remove: true, id }); }), 990000); fs.writeFileSync(path.join(o.same, `page_${name}.stl`), Buffer.from(got, 'base64'));
      }
      return p;
    } } : {}),
  };
};
