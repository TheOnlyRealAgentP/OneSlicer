// The page as a person uses it: clicks, keys, files, a second visit without a network. usage: node page.mjs --chrome PATH --page DIR --models DIR --tmp DIR --shots DIR [--only a,b] [--not PREFIX] [--old DIR]
import { serve, browser, open, has, idle, text, press, printer, give, saved, o, turn, viewBox, soon } from './drive.mjs';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import settings, { mode } from './settings.mjs';
import tools from './tools.mjs';
import extras from './extras.mjs';
import models from './models.mjs';
import learn from './learn.mjs';
import units from './units.mjs';
import phone from './phone.mjs';
import plate from './plate.mjs';
import heights from './heights.mjs';
import calib from './calib.mjs';
import cost from './cost.mjs';
import spools from './spools.mjs';
import prints from './prints.mjs';
import compare from './compare.mjs';
import strengths from './strengths.mjs';
import looks from './looks.mjs';
import easy from './easy.mjs';
import colors from './colors.mjs';
import stepfiles from './stepfiles.mjs';
import keyboard from './keys.mjs';
import purging from './purging.mjs';
import inside from './inside.mjs';
import filecheck from './filecheck.mjs';
import cutopen from './cutopen.mjs';
import maker from './maker.mjs';
import ownplate from './ownplate.mjs';
import cable from './cable.mjs';
import takeover from './takeover.mjs';
import table from './table.mjs';
import placeholders from './placeholders.mjs';
import bundle from './bundle.mjs';
import leaflet from './leaflet.mjs';
import mixing from './mixing.mjs';
import design from './design.mjs';
import pace from './pace.mjs';
import moving from './moving.mjs';
import paths from './paths.mjs';
import large from './large.mjs';
import { stacks } from './work.mjs';
import chosen from './chosen.mjs';
import doctor from './doctor.mjs';
import speed from './speed.mjs';
import work from './work.mjs';
import texture from './texture.mjs';
const model = n => path.join(path.resolve(o.models), n), wait = ms => new Promise(r => setTimeout(r, ms));
const unzip = (f, n) => execFileSync('unzip', ['-p', f, n], { maxBuffer: 1e9 }).toString();
const names = f => execFileSync('unzip', ['-Z1', f]).toString().trim().split('\n');
const take = async (b, p, sel = '#go') => { for (const f of fs.readdirSync(b.down)) fs.rmSync(path.join(b.down, f)); await press(p, sel); const f = await saved(b); await idle(p); return f; };
// (a plate that is sliced already has "Save" on that button: nothing would be sliced then, and nobody has to wait for it)
const slice = async p => { const now = await p.evaluate(() => [document.body.dataset.tab, document.querySelector('#go')?.dataset.do]); assert.ok(now[0] === 'preview' || now[1] === 'slice', `there is nothing new to slice: ${now}`); await press(p, '#go'); const h = await p.waitForFunction(() => /could not be sliced|^Not enough memory|slicing engine stopped/.test(document.querySelector('.notes')?.innerText) ? document.querySelector('.notes').innerText : document.body.dataset.tab === 'preview' && document.querySelector('#side .big') && !document.querySelector('#scale[hidden]'), { timeout: 600e3 });
  const said = await h.jsonValue(); if (said !== true) throw new Error(said); await idle(p); };
const conf = (g, k) => g.match(new RegExp(`^; ${k} = (.*)$`, 'm'))?.[1];
const notes = p => text(p, '.notes'), parts = p => p.$$eval('.parts li', l => l.map(x => x.innerText.replace(/\n+/g, ' ')));
const ready = async (b, s, q = o.kind ? `?kind=${o.kind}` : '', name = 'Bambu Lab A1', word = 'a1') => { const p = await open(b, s.url, q); await has(p, 'dialog[open] #query'); await printer(p, word, name); return p; };
const gcodeOf = f => f.endsWith('.3mf') ? unzip(f, 'Metadata/plate_1.gcode') : fs.readFileSync(f, 'utf8');
const T = {
  async first(b, s) {
    const p = await open(b, s.url); await has(p, 'dialog[open] #query');
    assert.equal(await p.evaluate('document.activeElement.id'), 'query'); assert.ok(await p.evaluate('crossOriginIsolated'));
    await p.type('#query', 'zzzz'); assert.match(await text(p, '#hits'), /No printer with that name/);
    await printer(p, 'bambu a1', 'Bambu Lab A1');
    const t = await text(p, '#side'); assert.match(t, /Bambu Lab A1/); assert.match(t, /Bambu PLA Basic/);
    assert.equal(await p.$eval('#bed', e => e.selectedOptions[0].text), 'Textured PEI Plate'); assert.equal(await p.$eval('#nozzle', e => e.value), '0.4');
    assert.ok(await p.$eval('#quality-standard', e => e.checked)); assert.ok(await p.$eval('#strength-standard', e => e.checked)); assert.ok(await p.$eval('#go', e => e.disabled));
    await give(p, model('3DBenchy.stl')); assert.deepEqual(await parts(p), ['3DBenchy 60 × 31 × 48 mm']); assert.equal(await notes(p), null);
    await slice(p); assert.match(await text(p, '#side'), /47 min/); assert.match(await text(p, '#side'), /11\.3 g/); assert.match(await text(p, '#layer-text'), /240 of 240/);
    const f = await take(b, p); assert.equal(path.basename(f), '3DBenchy.gcode.3mf'); const g = gcodeOf(f), n = names(f);
    for (const x of ['Metadata/plate_1.gcode.md5', 'Metadata/slice_info.config', 'Metadata/plate_1.png', '[Content_Types].xml']) assert.ok(n.includes(x), x);
    assert.match(g, /^; total layer number: 240$/m); assert.equal(conf(g, 'curr_bed_type'), 'Textured PEI Plate'); assert.match(conf(g, 'printer_settings_id'), /Bambu Lab A1 0.4/);
    // the slider with keys; hiding a kind of line
    await p.focus('#layer'); for (let i = 0; i < 3; i++) await p.keyboard.press('ArrowDown'); await wait(100);
    await soon(async () => { const v = await p.$eval('#layer', e => [e.value, e.getAttribute('aria-valuetext')]); assert.equal(v[0], '236'); assert.match(v[1], /^Layer 237 of 240, 47.4 millimeters$/); });
    await press(p, '.lines button'); await p.waitForFunction(() => document.querySelector('.lines button').getAttribute('aria-checked') === 'false', { timeout: 30e3 });
    return p;
  },
  async parts(b, s) {
    const p = await ready(b, s); await give(p, model('testpart.stl')); const a = (await parts(p))[0].match(/[\d.]+/g).slice(-3).map(Number);
    await press(p, '#tool-turn\\:z'); await idle(p); const z = (await parts(p))[0].match(/[\d.]+/g).slice(-3).map(Number); assert.deepEqual(z, [a[1], a[0], a[2]]);
    await press(p, '#tool-turn\\:x'); await idle(p); const x = (await parts(p))[0].match(/[\d.]+/g).slice(-3).map(Number); assert.deepEqual(x, [z[0], z[2], z[1]]);
    await press(p, '#tool-size'); await has(p, '#query'); await p.type('#query', '50'); await has(p, '#resize'); await p.keyboard.press('Enter'); await idle(p);
    const h = (await parts(p))[0].match(/[\d.]+/g).slice(-3).map(Number); h.forEach((v, i) => assert.ok(Math.abs(v - x[i] / 2) < 0.11, `${h} ${x}`));
    await press(p, '#tool-copy'); await idle(p); assert.equal((await parts(p)).length, 2); await press(p, '#tool-arrange'); await idle(p);
    await press(p, '#tool-laydown'); await idle(p); assert.equal((await parts(p)).length, 2); assert.equal(await notes(p), null);
    // choose one, by its name and by a click on the plate; delete the other
    const on1 = () => p.$eval('#part-1', e => e.getAttribute('aria-pressed') === 'true'), was = await on1();
    for (const want of [!was, was]) { await press(p, '#part-1'); await p.waitForFunction(w => (document.querySelector('#part-1').getAttribute('aria-pressed') === 'true') === w, { timeout: 30e3 }, want); }
    await press(p, '#part-del-0'); await idle(p); assert.equal((await parts(p)).length, 1);
    return p;
  },
  async move(b, s) {
    const p = await ready(b, s); await give(p, model('cube20.stl')); await wait(1200);
    const box = await viewBox(p), mid = [box.x + box.width / 2, box.y + box.height / 2];
    const on = () => p.$eval('#part-0', e => e.getAttribute('aria-pressed') === 'true');
    await p.mouse.click(box.x + 20, box.y + box.height - 150); await wait(800); assert.equal(await on(), false, 'a click beside it lets go');
    await p.mouse.click(...mid); await wait(800); assert.equal(await on(), true, 'a click takes it');
    await p.screenshot({ path: `${o.shots}/m1.png` }); await p.mouse.move(...mid); await p.mouse.down(); await wait(600); for (let i = 1; i <= 10; i++) { await p.mouse.move(mid[0] + i * 45, mid[1] - i * 12); await wait(30); } await p.mouse.up(); await wait(500); await idle(p); await wait(800);
    await p.screenshot({ path: `${o.shots}/m2.png` });
    return p;
  },
  async settings(b, s) {
    const p = await ready(b, s); await give(p, model('testpart.stl')); await slice(p); await press(p, '#tab-prepare');
    await press(p, '.card:has(#quality-fine)'); await idle(p); assert.match(await text(p, '#go'), /^Slice$/, 'an old slice does not count any more'); assert.match(await notes(p), /Settings changed\. Slice again/);
    await press(p, '.card:has(#strength-strong)'); await idle(p); await press(p, '.switch'); await idle(p); assert.ok(await p.$eval('#supports', e => e.checked));
    await p.select('#nozzle', '0.6'); await idle(p); assert.ok(await p.$eval('#strength-strong', e => e.checked)); assert.ok(await p.$eval('#supports', e => e.checked));
    await p.select('#nozzle', '0.4'); await idle(p); assert.ok(await p.$eval('#quality-fine', e => e.checked));
    await slice(p); const g = gcodeOf(await take(b, p));
    assert.deepEqual(['layer_height', 'wall_loops', 'sparse_infill_density', 'enable_support', 'support_type', 'nozzle_diameter'].map(k => conf(g, k)), ['0.12', '4', '30%', '1', 'tree(auto)', '0.4']);
    await press(p, '#tab-prepare'); await press(p, '#mat-0'); await has(p, '#query'); await p.type('#query', 'petg'); await wait(200); await p.keyboard.press('Enter'); await idle(p); assert.match(await text(p, '#mat-0'), /PETG/);
    return p;
  },
  async colors(b, s) {
    const p = await ready(b, s); await give(p, model('cube_a.stl'), model('cube_b.stl')); assert.equal((await parts(p)).length, 2);
    await press(p, '#slot-add'); await idle(p); assert.equal(await p.$$eval('.mat', l => l.length), 2);
    await p.$eval('#color-1', e => { e.value = '#d02020'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p);
    await p.select('#part-slot-1', '2'); await idle(p); await wait(800); await p.screenshot({ path: `${o.shots}/colors.png` }); await slice(p); await wait(1500); await p.screenshot({ path: `${o.shots}/colors2.png` });
    const f = await take(b, p), g = gcodeOf(f), info = unzip(f, 'Metadata/slice_info.config');
    assert.match(conf(g, 'filament_colour'), /;#D02020$/i); assert.equal((info.match(/<filament /g) ?? []).length, 2); assert.ok(/^M620 S1A/m.test(g), 'the second slot is used');
    await press(p, '#tab-prepare'); await press(p, '#mat-del-1'); await idle(p); assert.equal(await p.$$eval('.mat', l => l.length), 1);
    return p;
  },
  async project(b, s) {   // a project with two colors goes out and comes in again, on a page that has one material
    const p = await ready(b, s); await give(p, model('cube_a.stl'), model('cube_b.stl')); await press(p, '#slot-add'); await idle(p); await p.$eval('#color-1', e => { e.value = '#d02020'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p);
    await p.select('#part-slot-1', '2'); await idle(p); await slice(p); const f = path.join(o.tmp, 'two colors.3mf'); fs.copyFileSync(await take(b, p, '#save-project'), f); assert.ok(names(f).includes('3D/3dmodel.model'));
    await press(p, '#tab-prepare'); for (let i = 0; i < 2; i++) { await press(p, '#part-del-0'); await idle(p); } await press(p, '#mat-del-1'); await idle(p);
    await give(p, f); assert.equal((await parts(p)).length, 2); assert.deepEqual(await p.$$eval('.mat input', l => l.map(x => x.value)), ['#c9cdd2', '#d02020'], 'the colors come along');
    await slice(p); const g = gcodeOf(await take(b, p)); assert.equal(conf(g, 'filament_colour'), '#C9CDD2;#D02020'); assert.ok(/^M620 S1A/m.test(g)); return p;
  },
  async card(b, s) {   // what a Bambu printer reads besides the print code, against a file that OrcaSlicer 2.5.0 made of the same part (CubbySlicer)
    const p = await ready(b, s); await give(p, model('testpart.stl')); await slice(p); const f = await take(b, p), j = JSON.parse(unzip(f, 'Metadata/plate_1.json')), info = unzip(f, 'Metadata/slice_info.config');
    const theirs = JSON.parse('{"bbox_all":[92.0,108.0,164.0,148.0],"bbox_objects":[{"area":2052.06640625,"bbox":[92.0,108.0,164.0,148.0],"id":24,"layer_height":0.20000000298023224,"name":"testpart"}],"bed_type":"textured_plate","filament_colors":["#F2754E"],"filament_ids":[0],"first_extruder":0,"first_layer_time":461.0483093261719,"is_seq_print":false,"nozzle_diameter":0.4000000059604645,"version":2}');
    console.log('  ' + JSON.stringify(j)); assert.deepEqual(Object.keys(j).sort(), Object.keys(theirs).sort()); assert.deepEqual(Object.keys(j.bbox_objects[0]).sort(), Object.keys(theirs.bbox_objects[0]).sort());
    for (const k of ['bbox_all', 'bed_type', 'filament_ids', 'first_extruder', 'is_seq_print', 'nozzle_diameter', 'version']) assert.deepEqual(j[k], theirs[k], k);
    for (const k of ['area', 'bbox', 'layer_height']) assert.deepEqual(j.bbox_objects[0][k], theirs.bbox_objects[0][k], k);
    assert.deepEqual(j.filament_colors, ['#C9CDD2']); assert.ok(Math.abs(j.first_layer_time - theirs.first_layer_time) < 2); assert.match(info, /tray_info_idx="GFA00"/, "Bambu's own number of the filament"); return p;
  },
  async question(b, s) {   // a project file: open it, or take only its models?
    const p = await ready(b, s), put = async f => { await (await p.$('#file')).uploadFile(f); await has(p, '#dialog .answers'); await wait(200); }, say = async t => { await p.evaluate(t => [...document.querySelectorAll('.answers button')].find(b => b.innerText === t).click(), t); await wait(200); await idle(p); };
    const make = async (n, look) => { await slice(p); const f = path.join(o.tmp, n); fs.copyFileSync(await take(b, p, '#save-project'), f); await press(p, '#tab-prepare'); return f; };
    await give(p, model('cube_a.stl'), model('cube_b.stl')); await press(p, '#slot-add'); await idle(p); await p.$eval('#color-1', e => { e.value = '#d02020'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p); await p.select('#part-slot-1', '2'); await idle(p);
    await press(p, '.card:has(#quality-fine)'); await idle(p); await press(p, '.card:has(#strength-strong)'); await idle(p); await press(p, '.switch'); await idle(p); const mine = await make('mine.3mf');
    await press(p, '.switch'); await idle(p); await press(p, '.card:has(#strength-standard)'); await idle(p); await press(p, '.card:has(#quality-standard)'); await idle(p); await press(p, '#part-del-0'); await idle(p); await press(p, '#part-del-0'); await idle(p); await press(p, '#mat-del-1'); await idle(p); await give(p, model('cube20.stl'));
    const now = async () => [(await parts(p)).length, await p.$eval('#quality-fine', e => e.checked), await p.$eval('#strength-strong', e => e.checked), await p.$eval('#supports', e => e.checked), await p.$$eval('.mat', l => l.length)];
    await put(mine); assert.match(await text(p, '#dialog'), /^Open a project file/); assert.match(await text(p, '#dialog'), /mine\.3mf/); assert.deepEqual(await p.$$eval('.answers button', l => l.map(b => b.innerText)), ['Add the models', 'Open as project', 'Cancel']); await p.screenshot({ path: `${o.shots}/question.png` });
    await say('Cancel'); assert.deepEqual(await now(), [1, false, false, false, 1]); assert.doesNotMatch(await notes(p) ?? '', /did not work|damaged|failed/);
    await put(mine); await p.evaluate(() => { document.querySelector('dialog').close(); document.querySelector('#tab-prepare').click(); }); await wait(300); await idle(p); assert.equal(await p.$('dialog[open]'), null, 'a question closed by the browser stays closed and is answered'); assert.deepEqual(await now(), [1, false, false, false, 1]);
    await put(mine); await say('Add the models'); assert.deepEqual(await now(), [3, false, false, false, 2], 'the models, and the slots they need');
    await put(mine); await say('Open as project'); assert.deepEqual(await now(), [2, true, true, true, 2], 'everything as it was saved'); assert.equal(await p.$eval('#color-1', e => e.value), '#d02020');
    await slice(p); const g = gcodeOf(await take(b, p)); assert.deepEqual(['layer_height', 'wall_loops', 'enable_support'].map(k => conf(g, k)), ['0.12', '4', '1']); await press(p, '#tab-prepare');
    // on an empty plate nothing is asked: a project for this printer is opened, one for another gives its models
    for (let i = 0; i < 2; i++) { await press(p, '#part-del-0'); await idle(p); } await press(p, '.switch'); await idle(p); await give(p, mine); assert.equal(await p.$('#dialog .answers'), null); assert.deepEqual(await now(), [2, true, true, true, 2]);
    await printer(p, 'k1c', 'Creality K1C'); const other = await make('other.3mf'); for (let i = 0; i < 2; i++) { await press(p, '#part-del-0'); await idle(p); } await printer(p, 'a1', 'Bambu Lab A1'); await give(p, other);
    assert.match(await notes(p), /Made for another printer/); assert.match(await text(p, '#printer'), /Bambu Lab A1/); assert.equal((await parts(p)).length, 2); return p;
  },
  async foreign(b, s) {   // a project for a printer of a brand that was never loaded, opened as a project: its brand comes along, whole
    let p = await ready(b, s); await give(p, model('cube_a.stl')); await slice(p); const f = path.join(o.tmp, 'foreign.3mf'); fs.copyFileSync(await take(b, p, '#save-project'), f);
    await p.evaluate(() => localStorage.clear()); await p.goto(s.url, { waitUntil: 'load' }); await has(p, 'dialog[open] #query'); await printer(p, 'k1c', 'Creality K1C'); await give(p, model('cube20.stl'));
    await (await p.$('#file')).uploadFile(f); await has(p, '#dialog .answers'); await p.evaluate(() => [...document.querySelectorAll('.answers button')].find(b => b.innerText === 'Open as project').click()); await wait(300); await idle(p);
    assert.match(await text(p, '#printer'), /Bambu Lab A1/); assert.deepEqual(await parts(p), ['cube_a 20 × 20 × 20 mm']); assert.match(await text(p, '#mat-0'), /Bambu PLA Basic/); await slice(p); const g = await take(b, p), t = gcodeOf(g); assert.match(g, /\.gcode\.3mf$/, 'a print file for a Bambu printer'); assert.match(conf(t, 'printer_settings_id'), /Bambu Lab A1 0.4/);
    // and at the next visit it is still the printer
    await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); assert.match(await text(p, '#printer'), /Bambu Lab A1/); return p;
  },
  async steadylist(b, s) {   // the list of printers is open while the engine comes: it is not drawn anew under a finger, on the first visit and later
    const p = await open(b, s.url); const steady = async () => { await has(p, 'dialog[open] #hits button'); const h = await p.$('#hits button'), was = await p.evaluate(() => document.body.dataset.busy); await p.waitForFunction(() => document.body.dataset.busy === '', { timeout: 120e3 }); await wait(400); assert.equal(await h.evaluate(e => e.isConnected), true); return was; };
    assert.equal(await steady(), '1', 'the engine was still on its way'); await printer(p, 'a1', 'Bambu Lab A1'); await p.goto(s.url, { waitUntil: 'domcontentloaded' }); await has(p, '#printer'); await press(p, '#printer'); console.log(`  the second time it was ${await steady() ? 'open before the engine came' : 'too late'}`); return p;
  },
  async hang(b, s) {   // a plate on one leg: said before slicing, with a way out; the Benchy and a bridge do without
    const p = await ready(b, s); for (const f of ['3DBenchy.stl', 'bridge.stl']) { await give(p, model(f)); assert.equal(await notes(p), null, f); await press(p, '#part-del-0'); await idle(p); }
    const said = async () => ((await text(p, '.ready-of')) ?? '').replace(/\s+/g, ' '); await give(p, model('tee.stl')); assert.match(await said(), /Part of it hangs in the air/); assert.match(await said(), /From 20 mm up/); await p.screenshot({ path: `${o.shots}/hang.png` });
    await p.evaluate(() => [...document.querySelectorAll('.ready-of button')].find(b => b.innerText === 'Turn on supports').click()); await idle(p); assert.match(await said(), /supports where it hangs/); assert.ok(await p.$eval('#supports', e => e.checked)); await slice(p); assert.equal(await notes(p), null); assert.match(await text(p, '#side'), /Supports/); return p;
  },
  async room(b, s) {   // the next model finds a free place; when there is none a new plate is offered
    const p = await ready(b, s); await give(p, model('cube20.stl')); await give(p, model('cube20.stl')); assert.equal((await parts(p)).length, 2); assert.equal(await notes(p), null); await slice(p);
    const j = JSON.parse(unzip(await take(b, p), 'Metadata/plate_1.json')), [x, y] = j.bbox_objects.map(q => q.bbox), gap = Math.max(x[0] - y[2], y[0] - x[2], x[1] - y[3], y[1] - x[3]); console.log(`  places ${JSON.stringify([x, y])}, ${gap} mm between them`); assert.ok(gap >= 4.9 && gap < 30, `gap ${gap}`); assert.equal(j.bbox_objects.length, 2);
    await press(p, '#tab-prepare'); await (await p.$('#file')).uploadFile(model('slab.stl')); await has(p, '#dialog .answers'); assert.match(await text(p, '#dialog'), /no room left/); await p.screenshot({ path: `${o.shots}/room.png` });
    await p.evaluate(() => [...document.querySelectorAll('.answers button')].find(b => b.innerText === 'New plate').click()); await wait(300); await idle(p); assert.deepEqual(await parts(p), ['slab 235 × 235 × 4 mm']); assert.equal(await p.$eval('#plate', e => e.selectedOptions[0].text), '2 of 2');
    await wait(800); await p.screenshot({ path: `${o.shots}/room2.png` }); await slice(p); assert.match(await text(p, '#layer-text'), /of 20/); const f = await take(b, p); assert.ok(names(f).includes('Metadata/plate_2.gcode') && names(f).includes('Metadata/plate_2.json'));
    await press(p, '#tab-prepare'); await p.select('#plate', '0'); await idle(p); assert.equal((await parts(p)).length, 2); await slice(p); assert.match(await text(p, '#layer-text'), /of 100/); return p;
  },
  async again(b, s) {
    let p = await ready(b, s); await press(p, '.card:has(#quality-fine)'); await idle(p); await p.$eval('#color-0', e => { e.value = '#2040d0'; e.dispatchEvent(new Event('change', { bubbles: true })); }); await idle(p);
    await press(p, '#about'); await p.waitForFunction(() => /Works without a network/.test(document.querySelector('dialog').innerText), { timeout: 60e3 });
    // the network is gone: a new visit from what the browser kept
    s.down = true; const t = Date.now(); await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); console.log(`  second visit, no network: ready after ${Date.now() - t} ms`);
    assert.match(await text(p, '#side'), /Bambu Lab A1/); assert.ok(await p.$eval('#quality-fine', e => e.checked)); assert.equal(await p.$eval('#color-0', e => e.value), '#2040d0');
    await give(p, model('testpart.stl')); await slice(p); assert.ok(fs.statSync(await take(b, p)).size > 50e3);
    await press(p, '#tab-prepare'); await printer(p, 'k1c', 'Creality K1C').catch(() => {}); assert.match(await notes(p), /network/); s.down = false;
    return p;
  },
  async update(b, s) {   // a new version is put on the web space: the next visit has it, the old one goes, and it works without a network
    const p = await ready(b, s), was = fs.readdirSync(o.page).find(x => x.startsWith('v-')), now = 'v-0123456789ab', dir = fs.mkdtempSync(path.join(o.tmp, 'next-')); fs.cpSync(o.page, dir, { recursive: true }); fs.renameSync(path.join(dir, was), path.join(dir, now));
    for (const f of ['index.html', 'sw.js', 'source.html']) fs.writeFileSync(path.join(dir, f), fs.readFileSync(path.join(dir, f), 'utf8').replaceAll(was.slice(2), now.slice(2)));
    const kept = async () => { await press(p, '#about'); await p.waitForFunction(() => /Works without a network/.test(document.querySelector('dialog').innerText), { timeout: 60e3 }); await p.keyboard.press('Escape'); };
    await kept(); s.dir = path.resolve(dir); s.asked.length = 0; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await kept(); await wait(1500);
    assert.ok(s.asked.some(u => u.includes(`${now}/${o.engine ?? 'mt'}/engine.wasm`)), 'the new engine is fetched'); assert.deepEqual(await p.evaluate(async () => (await caches.keys()).map(k => k.split('-').pop())), ['0123456789ab'], 'only the new version is kept');
    s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); assert.ok(await p.evaluate(v => document.querySelector('link[rel=stylesheet]').href.includes(v), now)); await give(p, model('cube20.stl')); await slice(p); s.down = false; fs.rmSync(dir, { recursive: true }); return p;
  },
  async oneline(b, s) {   // what saves the print stands in one line of the bar in every window, and nothing of the bar is cut off
    let p = await ready(b, s); const cube = async () => { await give(p, model('cube20.stl')); await slice(p); }; await cube();
    for (const touch of [false, true]) {
      if (touch) { await p.setViewport({ width: 1920, height: 1080, hasTouch: true }); await has(p, '#printer'); await idle(p); await cube(); }   // another kind of screen loads the page anew
      for (const [width, height] of [[1920, 1080], [1366, 768], [1280, 720], [1240, 800], [1239, 800], [1181, 800], [1180, 820], [1024, 768], [820, 1180], [768, 1024]]) { await p.setViewport({ width, height, hasTouch: touch }); await wait(250); await idle(p); const r = await p.evaluate(() => { const e = document.querySelector('#go'), t = e.querySelector('span'), h = document.querySelector('#head'); return { lines: Math.round(t.getBoundingClientRect().height / parseFloat(getComputedStyle(t).lineHeight) || 1), says: e.innerText.trim(), right: Math.round(e.getBoundingClientRect().right), wide: innerWidth, over: h.scrollWidth - h.clientWidth }; }); const where = `${width}x${height}${touch ? ', touch' : ''}: ${JSON.stringify(r)}`; assert.equal(r.lines, 1, where); assert.ok(r.right <= r.wide && r.over <= 1, where); assert.match(r.says, width >= 1280 ? /^Save print file$/ : /^Save/, where); }
    }
    return p;
  },
  async packed(b, s) {   // the large files come packed with brotli; when one is broken the usual file comes, and the page is there all the same
    const p = await ready(b, s), of = e => s.asked.filter(u => u.endsWith(e)).length; console.log(`  ${(s.sent / 1e6).toFixed(1)} MB for the first visit`); assert.equal(of('mt/engine.wasm.br'), 1); assert.equal(of('mt/engine.wasm'), 0); assert.equal(of('page_bg.wasm.br'), 1);
    await press(p, '#about'); await p.waitForFunction(() => /Works without a network/.test(document.querySelector('dialog').innerText), { timeout: 60e3 }); await p.keyboard.press('Escape'); await wait(500); assert.equal(of('mt/engine.wasm'), 0, 'it is kept unpacked and not fetched twice'); s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await give(p, model('cube20.stl')); await slice(p); s.down = false;
    for (const broken of ['page_bg.wasm.br', 'mt/engine.wasm.br']) {
      const dir = fs.mkdtempSync(path.join(o.tmp, 'torn-')); fs.cpSync(o.page, dir, { recursive: true }); const f = path.join(dir, fs.readdirSync(dir).find(x => x.startsWith('v-')), broken), d = fs.readFileSync(f); d.fill(0xff, d.length >> 1, (d.length >> 1) + 5000); fs.writeFileSync(f, d);
      const t = await serve(dir), q = await b.newPage(); await q.goto(t.url, { waitUntil: 'load' }); await has(q, 'dialog[open] #query', 120e3); await printer(q, 'a1', 'Bambu Lab A1'); await idle(q); await has(q, '#drop'); const plain = broken.replace(/\.br$/, ''); assert.ok(t.asked.some(u => u.endsWith(plain)), `${plain} came instead`); await give(q, model('cube20.stl')); await q.close(); t.stop(); fs.rmSync(dir, { recursive: true });
    }
    return p;
  },
  async updatesmall(b, s) {   // only a style is new in the next version: nothing else is fetched, and it is whole without a network
    const p = await ready(b, s), was = fs.readdirSync(o.page).find(x => x.startsWith('v-')), now = 'v-0123456789ab', dir = fs.mkdtempSync(path.join(o.tmp, 'next-')); fs.cpSync(o.page, dir, { recursive: true }); fs.renameSync(path.join(dir, was), path.join(dir, now)); fs.appendFileSync(path.join(dir, now, 'app.css'), '\n#logo-of-a-test { color: red; }\n');
    for (const f of ['index.html', 'sw.js', 'source.html']) fs.writeFileSync(path.join(dir, f), fs.readFileSync(path.join(dir, f), 'utf8').replaceAll(was.slice(2), now.slice(2))); const all = fs.readdirSync(path.join(dir, now), { recursive: true }).filter(f => fs.statSync(path.join(dir, now, f)).isFile() && f !== 'app.css'); fs.writeFileSync(path.join(dir, 'sw.js'), fs.readFileSync(path.join(dir, 'sw.js'), 'utf8').replace(/^const SAME = .*$/m, `const SAME = ${JSON.stringify({ [was.slice(2)]: all })};`));
    const kept = async () => { await press(p, '#about'); await p.waitForFunction(() => /Works without a network/.test(document.querySelector('dialog').innerText), { timeout: 60e3 }); await p.keyboard.press('Escape'); };
    await kept(); await wait(3000);   /* the plate's picture comes last */ s.dir = path.resolve(dir); s.asked.length = 0; s.sent = 0; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await kept(); await wait(1500); console.log(`  ${(s.sent / 1e6).toFixed(2)} MB for the update: ${[...new Set(s.asked.map(u => u.split('/').pop()))].join(', ')}`);
    assert.ok(s.asked.some(u => u.endsWith(now + '/app.css'))); assert.ok(!s.asked.some(u => /\.(wasm|pack|mjs)$/.test(u)), 'what is the same is not fetched'); assert.ok(s.sent < 2e5); assert.deepEqual(await p.evaluate(async () => (await caches.keys()).filter(k => /web-/.test(k)).map(k => k.split('-').pop())), ['0123456789ab']);
    s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await give(p, model('cube20.stl')); await slice(p); s.down = false; fs.rmSync(dir, { recursive: true }); return p;
  },
  async updateold(b, s) {   // from the version that is online (--old FOLDER) to this one: whoever has the old page gets the whole new one, never one half of each
    assert.ok(o.old, '--old FOLDER: the page as it is online'); const dir = path.resolve(o.page), version = f => fs.readdirSync(f).find(n => /^v-[0-9a-f]{12}$/.test(n)), [was, now] = [version(o.old), version(dir)]; assert.ok(was && now && was !== now, `${was} ${now}`);
    s.dir = path.resolve(o.old); const p = await ready(b, s), kept = async () => { await press(p, '#about'); await p.waitForFunction(() => /Works without a network/.test(document.querySelector('dialog').innerText), { timeout: 90e3 }); await p.keyboard.press('Escape'); }; await kept();
    s.dir = dir; s.asked.length = 0; s.sent = 0; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); const whole = async () => assert.deepEqual(await p.evaluate(() => [...new Set(performance.getEntriesByType('resource').map(e => e.name.match(/\/(v-[0-9a-f]{12})\//)?.[1]).filter(Boolean))]), [now], 'everything is of the new version'); await whole(); assert.ok(!s.asked.some(u => u.includes(was)), 'nothing old is asked for');
    await wait(1500); console.log(`  ${(s.sent / 1e6).toFixed(1)} MB for the update`);
    assert.equal(await p.$eval('body', e => e.dataset.release), fs.readFileSync(path.join(dir, 'index.html'), 'utf8').match(/data-release="([^"]+)"/)[1]); await give(p, model('testpart.stl')); await slice(p); await take(b, p); await kept();
    // and without a network the new one is there, whole
    s.down = true; await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); await whole(); await give(p, model('cube20.stl')); await slice(p); s.down = false; return p;
  },
  async brands(b, s) {
    const p = await ready(b, s, '', 'Creality K1C', 'k1c'); await give(p, model('testpart.stl')); await slice(p);
    let f = await take(b, p); assert.equal(path.basename(f), 'testpart.gcode'); assert.match(gcodeOf(f), /^; printer_settings_id = Creality K1C/m); await press(p, '#tab-prepare');
    for (const [w, n] of [['mk4', 'Prusa MK4'], ['kobra 2', 'Anycubic Kobra 2'], ['voron', 'Voron 2.4 350'], ['ender v3 se', 'Creality Ender-3 V3 SE'], ['a1 mini', 'Bambu Lab A1 mini']]) {
      try { await printer(p, w, n); } catch (e) { console.log('  not found:', n, (await text(p, '#hits'))?.slice(0, 200).replace(/\n+/g, ' | ')); await p.keyboard.press('Escape'); continue; }
      assert.match(await text(p, '#printer'), new RegExp(n.replace(/[.+()]/g, '\\$&'))); assert.equal((await parts(p)).length, 1); await slice(p); f = await take(b, p); assert.ok(gcodeOf(f).length > 1e5, n); assert.equal(f.endsWith('.3mf'), n.startsWith('Bambu')); await press(p, '#tab-prepare');
    }
    return p;
  },
  async closing(b, s) {   // the browser closes a dialog (Escape, Back) and tells so a little later: what is clicked in that moment counts, and the dialog stays closed
    const p = await ready(b, s), quick = sel => p.evaluate(sel => { document.querySelector('dialog').close(); document.querySelector(sel).click(); }, sel), title = () => text(p, 'dialog[open] h2');
    await press(p, '#about'); assert.equal(await title(), 'OneSlicer Lite'); await quick('#tab-prepare'); await wait(300); assert.equal(await title(), null, 'it does not come back');
    await press(p, '#about'); await quick('#side [data-do=printer]'); await wait(300); assert.equal(await title(), 'Choose your printer', 'the one that was opened stays');
    await p.keyboard.press('Escape'); await wait(300); assert.equal(await title(), null); await press(p, '#about'); assert.equal(await title(), 'OneSlicer Lite'); await press(p, '#dialog-close'); await wait(300); assert.equal(await title(), null);
    await press(p, '.card:has(#quality-fine)'); await idle(p); assert.ok(await p.$eval('#quality-fine', e => e.checked)); return p;
  },
  async badfiles(b, s) {
    const p = await ready(b, s), d = b.down, f = (n, c) => { const x = path.join(o.tmp, n); fs.writeFileSync(x, c); return x; };
    for (const [n, c, m] of [['empty.stl', '', /empty/i], ['part.step', 'ISO-10303', /STEP/], ['words.stl', 'this is not a model', /did not work|no model/i], ['noise.3mf', Buffer.from(Array.from({ length: 5000 }, (_, i) => i * 7 % 251)), /did not work|no model/i], ['pic.jpg', 'x', /./], ['cut.stl', fs.readFileSync(model('3DBenchy.stl')).subarray(0, 5e6), /./]]) {
      await give(p, f(n, c)); const t = await notes(p); console.log(`  ${n}: ${t?.replace(/\n+/g, ' | ').slice(0, 150)}`); if (n !== 'cut.stl') { assert.match(t ?? '', m); assert.equal((await parts(p)).length, 0, n); }
    }
    for (const x of (await parts(p))) { await press(p, '#part-del-0'); await idle(p); }
    await give(p, model('testpart.stl')); await slice(p); return p;
  },
  async stop(b, s) {
    const p = await ready(b, s); await give(p, model('ball300k.stl')); await press(p, '#go'); await has(p, '.main.stop'); await wait(1500); const t = Date.now(); await press(p, '.main.stop'); await idle(p); console.log(`  stopped after ${Date.now() - t} ms`);
    assert.equal(await p.evaluate('document.body.dataset.tab'), 'prepare'); assert.equal(await text(p, '#go'), 'Slice'); await slice(p); assert.match(await text(p, '#side'), /g/); return p;
  },
  async keys(b, s) {
    const p = await open(b, s.url); await has(p, 'dialog[open] #query'); await p.keyboard.type('a1'); await wait(200); await p.keyboard.press('Enter'); await has(p, '#printer'); await idle(p); await give(p, model('cube20.stl'));
    const seen = []; await p.evaluate(() => document.activeElement.blur()); for (let i = 0; i < 60; i++) { await p.keyboard.press('Tab'); const x = await p.evaluate(() => { const e = document.activeElement, r = e.getBoundingClientRect(); return [e.id || e.tagName, r.top >= -1 && r.bottom <= innerHeight + 1]; }); if (seen.length && x[0] === seen[0][0]) break; seen.push(x);
      // what Easy keeps folded opens with the space bar, and the way goes on from there
      if (['more-part', 'printer-fold'].includes(x[0])) { await p.keyboard.press('Space'); await wait(200); await soon(async () => assert.equal(await p.evaluate(() => `${document.activeElement.id} ${document.activeElement.ariaExpanded}`), `${x[0]} true`)); } }
    for (const x of ['tab-prepare', 'shade', 'about', 'go', 'open', 'printer', 'nozzle', 'bed', 'mat-0', 'slot-add', 'quality-standard', 'strength-standard', 'supports', 'view', 'tool-size']) assert.ok(seen.some(y => y[0] === x), `Tab does not reach ${x}: ${seen.map(y => y[0])}`);
    assert.deepEqual(seen.filter(x => !x[1] && x[0] !== 'BODY'), [], 'what has the focus is in sight');
    await p.focus('#quality-standard'); await p.keyboard.press('ArrowRight'); await wait(200); await idle(p); assert.ok(await p.$eval('#quality-fast', e => e.checked)); assert.equal(await p.evaluate('document.activeElement.id'), 'quality-fast');
    await p.focus('#supports'); await p.keyboard.press('Space'); await wait(200); await idle(p); assert.ok(await p.$eval('#supports', e => e.checked));
    await p.keyboard.down('Control'); await p.keyboard.press('Enter'); await p.keyboard.up('Control'); await p.waitForFunction(() => document.body.dataset.tab === 'preview', { timeout: 60e3 }); await idle(p);
    assert.match(await text(p, '#say'), /^Sliced: .* grams, \d+ layers$/); await press(p, '#about'); await p.keyboard.press('Escape'); await wait(200); await soon(async () => assert.equal(await p.$('dialog[open]'), null)); return p;
  },
  async reader(b, s) {
    const p = await ready(b, s); await give(p, model('cube20.stl')); const bad = [];
    const look = async w => { const walk = n => { if (['button', 'textbox', 'combobox', 'radio', 'switch', 'slider', 'tab', 'searchbox', 'ColorWell', 'image', 'img'].includes(n.role) && !n.name?.trim()) bad.push(`${w}: ${JSON.stringify(n).slice(0, 120)}`); (n.children ?? []).forEach(walk); }; walk(await p.accessibility.snapshot({ interestingOnly: true })); };
    await look('prepare'); await press(p, '#mat-0'); await has(p, 'dialog[open]'); await look('material'); await p.keyboard.press('Escape'); await press(p, '#about'); await look('about'); await p.keyboard.press('Escape'); await press(p, '#tool-size'); await look('size'); await p.keyboard.press('Escape'); await slice(p); await look('preview');
    assert.deepEqual(bad, []); return p;
  },
  async sizes(b, s) {
    const p = await ready(b, s); await give(p, model('cube20.stl')); const bad = [];
    for (const [w, h] of [[1920, 1080], [1366, 768], [1024, 768], [820, 1180], [800, 600], [760, 500], [640, 360], [390, 780], [360, 640], [320, 568]]) for (const tab of ['design', 'prepare', 'preview']) {
      await p.setViewport({ width: w, height: h }); await wait(200); const m = await p.evaluate(() => document.body.dataset.phone === 'upright'), at = m ? 'foot' : 'tab'; if (tab === 'preview') await p.evaluate((t, go) => { const e = document.querySelector(t); (e.disabled ? document.querySelector(go) : e).click(); }, `#${at}-preview`, m ? '#go2' : '#go'); else await p.$eval(`#${at}-${tab}`, e => e.click()); if (tab === 'design') { await has(p, '#d-title'); await p.evaluate(() => { if (document.querySelector('#d-new') === null) document.querySelector('#d-tool-box').click(); }); await wait(700); }
      await p.waitForFunction(t => document.body.dataset.tab === t, { timeout: 60e3 }, tab); await idle(p); await wait(250);
      bad.push(...await p.evaluate((w, h, tab) => { const out = []; if (document.documentElement.scrollWidth > innerWidth) out.push('wider than the window');
        for (const e of document.querySelectorAll('button, select, input:not([type=file]):not([type=radio]):not([type=checkbox]), .card, .switch')) { const r = e.getBoundingClientRect(); if (!r.width || getComputedStyle(e).visibility === 'hidden' || e.id === 'grip') continue; if ((r.left < -1 || r.right > innerWidth + 1) && !e.closest('.tools')) out.push(`${e.id || e.className} sticks out: ${r.left | 0}..${r.right | 0}`); if (r.height < 35.5 && !e.closest('.note, .tag')) out.push(`${e.id} low: ${r.height}`); if (e.scrollWidth > e.clientWidth + 1 && e.tagName === 'BUTTON' && !e.matches('.tag')) out.push(`${e.id} text cut`); }
        const v = document.getElementById('view').getBoundingClientRect(); if (v.width < 200 || v.height < 100) out.push(`view ${v.width | 0}x${v.height | 0}`); return out.map(x => `${w}x${h} ${tab}: ${x}`); }, w, h, tab));
      await p.screenshot({ path: `${o.shots}/s-${w}-${tab}.png` });
    }
    assert.deepEqual(bad, []); return p;
  },
  async small(b, s) {   // a Chromebook with 4 GB: the browser says so, and the tab gets no more than 2 GB
    const p = (await b.pages())[0]; await p.evaluateOnNewDocument(() => Object.defineProperty(Navigator.prototype, 'deviceMemory', { get: () => 4 })); await ready(b, s);
    const c = await b.target().createCDPSession(), pid = (await c.send('SystemInfo.getProcessInfo')).processInfo.filter(x => x.type === 'renderer').map(x => x.id), kb = k => Math.max(...pid.map(i => { try { return Number(fs.readFileSync(`/proc/${i}/status`, 'utf8').match(new RegExp(k + ':\\s+(\\d+)'))[1]); } catch { return 0; } }));
    execFileSync('busctl', ['--user', 'call', 'org.freedesktop.systemd1', '/org/freedesktop/systemd1', 'org.freedesktop.systemd1.Manager', 'StartTransientUnit', 'ssa(sv)a(sa(sv))', `slicer-web-tab-${process.pid}.scope`, 'fail', '3', 'PIDs', 'au', String(pid.length), ...pid.map(String), 'MemoryMax', 't', '2147483648', 'MemorySwapMax', 't', '0', '0']); await wait(500);
    assert.match(fs.readFileSync(`/proc/${pid[0]}/cgroup`, 'utf8'), /slicer-web-tab/, 'the limit is on');
    for (const [f, fits] of [['3DBenchy.stl', true], ['ball300k.stl', true], ['ball500k.stl', null], ['ball800k.stl', null], ['ball2m.stl', false], ['testpart.stl', true]]) {
      const t = Date.now(); await give(p, model(f)); let n = await notes(p), end = 'opened'; if ((await parts(p)).length) { await press(p, '#go'); await p.waitForFunction(() => !document.querySelector('.main.stop') && !document.querySelector('#side [aria-busy]') && document.body.dataset.busy === '', { timeout: 600e3 }); await wait(500); await idle(p); n = await notes(p);
        end = await p.evaluate('document.body.dataset.tab') === 'preview' ? 'sliced' : 'not sliced'; if (end === 'sliced') { await wait(1500); const x = await take(b, p); end += `, saved ${(fs.statSync(x).size / 1e6).toFixed(1)} MB`; } }
      console.log(`  ${f}: ${end}, ${((Date.now() - t) / 1000).toFixed(1)} s, most memory so far ${(kb('VmHWM') / 1024) | 0} MB; ${n?.replace(/\n+/g, ' | ').slice(0, 260) ?? 'no message'}`);
      /* what does not fit may be sliced all the same, or end the engine, at the last bit of memory: then that is said, and it starts again */ if (fits === false && /Not enough memory/.test(n ?? '')) for (let i = p.log.length; i--;) if (/^page error: unreachable|^Uncaught (\[object ErrorEvent\]|RuntimeError: unreachable)/.test(p.log[i])) p.log.splice(i, 1); if (fits) assert.match(end, /saved/, f); if (fits === false) assert.match(n ?? '', /too large|too much|memory/i, f);
      if (await p.evaluate('document.body.dataset.tab') === 'preview') await press(p, '#tab-prepare'); for (const x of await parts(p)) { await press(p, '#part-del-0'); await idle(p); } for (const x of await p.$$('.note .square')) await p.$eval('.note .square', e => e.click()).catch(() => {});
    }
    return p;
  },
  async old(b, s) {   // honest words instead of an empty page
    const p = (await b.pages())[0], see = async (what, f, m) => { const id = await p.evaluateOnNewDocument(f); await p.goto(s.url, { waitUntil: 'load' }); await p.waitForSelector('#side [role=alert]', { timeout: 15e3 }); assert.match(await text(p, '#side'), m, what); await p.removeScriptToEvaluateOnNewDocument(id.identifier); };
    await see('no WebAssembly', () => { delete window.WebAssembly; }, /runs no WebAssembly/); await see('old browser', () => { WebAssembly.validate = () => false; }, /too old/); await see('no canvas in the worker', () => { delete window.OffscreenCanvas; }, /too old/); p.log ??= []; return p;
  },
  async visits(b, s) {   // the web space cannot send the headers for threads: the service worker adds them, on every kind of visit
    const p = await ready(b, s), iso = () => p.evaluate('crossOriginIsolated'), kind = async () => { await press(p, '#about'); const t = await text(p, 'dialog'); await p.keyboard.press('Escape'); return t.match(/Slices on (\w+) thread/)?.[1]; };
    assert.ok(await iso()); const n = await kind(); assert.match(n, /^\d+$/); const loads = () => s.asked.filter(u => u.endsWith('/app/')).length, first = loads(); assert.ok(first <= 3, `the first visit loads the page ${first} times`);
    await p.reload({ waitUntil: 'load' }); await has(p, '#printer'); await idle(p); assert.ok(await iso(), 'after a reload'); assert.equal(await kind(), n);
    const c = await p.createCDPSession(); await c.send('Page.reload', { ignoreCache: true }); await wait(3000); await has(p, '#printer'); await idle(p); assert.ok(await iso(), 'after a forced reload'); assert.equal(await kind(), n);
    await p.goto('about:blank'); await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p); assert.ok(await iso(), 'after coming back'); return p;
  },
  async blocked(b, s) {   // a browser that lets no page keep anything, as schools can set it: no service worker, no storage, so no threads
    const p = await open(b, s.url); await has(p, 'dialog[open] #query'); assert.equal(await p.evaluate('crossOriginIsolated'), false); assert.equal(await p.evaluate(() => { try { return !!localStorage; } catch { return 'blocked'; } }), 'blocked');
    await printer(p, 'a1', 'Bambu Lab A1'); assert.ok(s.asked.some(u => /\/st\/engine\.wasm$/.test(u)) && !s.asked.some(u => /\/mt\/engine\.wasm$/.test(u)));
    await give(p, model('3DBenchy.stl')); const t = Date.now(); await slice(p); console.log(`  Benchy on one thread: ${((Date.now() - t) / 1000).toFixed(1)} s`); assert.match(await text(p, '#side'), /47 min/); const f = await take(b, p); assert.match(gcodeOf(f), /^; total layer number: 240$/m);
    await press(p, '#about'); const a = await text(p, 'dialog'); assert.match(a, /Slices on one thread/); assert.match(a, /Not stored for use without a network/); await p.keyboard.press('Escape');
    await press(p, '#tab-prepare'); await press(p, '.card:has(#quality-fine)'); await idle(p); await press(p, '#go'); await has(p, '.main.stop'); await wait(700); await press(p, '.main.stop'); await wait(500); await has(p, '#printer', 60e3); await idle(p);   // stopping means starting the engine again here
    assert.deepEqual(await parts(p), ['3DBenchy 60 × 31 × 48 mm'], 'the model is opened again'); assert.ok(await p.$eval('#quality-fine', e => e.checked)); return p;
  },
  async blockedproject(b, s) {   // the same browser: the engine cannot wait for an answer, and still a project is asked about like everywhere else
    const p = await ready(b, s); assert.equal(await p.evaluate('crossOriginIsolated'), false); await give(p, model('cube_a.stl'), model('cube_b.stl')); await press(p, '.card:has(#quality-fine)'); await idle(p); await slice(p);
    const f = path.join(o.tmp, 'whole.3mf'); fs.copyFileSync(await take(b, p, '#save-project'), f); await press(p, '#tab-prepare'); await press(p, '#part-del-0'); await idle(p); await press(p, '#part-del-0'); await idle(p); await press(p, '.card:has(#quality-standard)'); await idle(p); await give(p, model('cube20.stl'));
    const put = async t => { await (await p.$('#file')).uploadFile(f); await has(p, '#dialog .answers'); assert.equal(await p.evaluate(() => document.querySelector('.busy') !== null || document.body.dataset.busy === '1'), true, 'it is not done yet'); if (t) await p.evaluate(t => [...document.querySelectorAll('.answers button')].find(b => b.innerText === t).click(), t); else await p.keyboard.press('Escape'); await wait(250); await idle(p); return (await parts(p)).map(x => x.split(' ')[0]).join(); };
    assert.equal(await put('Cancel'), 'cube20'); assert.equal(await put(''), 'cube20', 'closed is canceled'); assert.equal(await put('Add the models'), 'cube20,cube_a,cube_b'); assert.ok(await p.$eval('#quality-standard', e => e.checked)); assert.equal(await put('Open as project'), 'cube_a,cube_b'); assert.ok(await p.$eval('#quality-fine', e => e.checked), 'with its settings');
    for (let i = 0; i < 2; i++) { await press(p, '#part-del-0'); await idle(p); } await give(p, f); assert.equal((await parts(p)).length, 2, 'on an empty plate nothing is asked'); return p;
  },
  async blockedroom(b, s) {   // no room on the plate: asked after the fact, and then it lies on a new plate as if it had been asked before; one Undo takes it back
    const p = await ready(b, s); await give(p, model('cube20.stl')); await mode(p, 'middle'); const plates = () => p.$$eval('#plates [data-do^="plate-go:"]', l => l.length), put = async t => { await (await p.$('#file')).uploadFile(model('slab.stl')); await has(p, '#dialog .answers'); assert.match(await text(p, '#dialog'), /no room left/); await p.evaluate(t => [...document.querySelectorAll('.answers button')].find(b => b.innerText === t).click(), t); await wait(250); await idle(p); };
    const all = () => p.$eval('#kind-parts + span, label:has(#kind-parts)', e => e.innerText.replace(/\D+/g, '')); await put('New plate'); assert.deepEqual([await plates(), await all()], [2, '2']); await press(p, '#tool-undo'); await idle(p); assert.deepEqual([await plates(), await all()], [1, '1'], 'one step back is all of it'); await put('Leave it here'); assert.deepEqual([await plates(), await all()], [1, '2']); return p;
  },
  async died(b, s) {   // the engine stops for a reason nobody thought of: it starts again, the choices are kept
    const p = await ready(b, s); await press(p, '.card:has(#quality-fine)'); await idle(p); await give(p, model('cube20.stl'));
    for (const w of p.workers()) if (/\/worker\.js/.test(w.url())) await w.evaluate(() => { postMessage({ event: 'died', data: 'RuntimeError: unreachable' }); }); await wait(300); await has(p, '#printer', 30e3); await idle(p);
    assert.match(await notes(p), /engine stopped/); assert.ok(await p.$eval('#quality-fine', e => e.checked)); assert.equal((await parts(p)).length, 0); await give(p, model('cube20.stl')); await slice(p); return p;
  },
  async beside(b, s) {   // while a file is written the view does not draw. What is asked beside the line of commands must not end that: neither the question nor its answer
    const p = await ready(b, s), w = p.workers().find(w => /\/worker\.js/.test(w.url())), lines = await w.evaluate(async () => {
      const { queue, beside } = self.peek(), send = self.postMessage, out = {}; let id = 1e6;
      const ask = cmd => new Promise((done, no) => { const n = ++id; setTimeout(() => no(new Error(cmd + ' was not answered')), 60e3); self.postMessage = (m, ...a) => { send.call(self, m, ...a); if (m.event === 'result' && JSON.parse(m.data).id === n) done(); }; self.onmessage({ data: { type: 'call', id: n, cmd, args: {} } }); });
      for (let calm = 0; calm < 20; calm++) { if (queue.length) calm = 0; await new Promise(r => setTimeout(r, 50)); }   // the page itself still asks for something after it is ready
      try { for (const cmd of [...beside, 'app.get']) { queue.push('export.gcode'); await ask(cmd); out[cmd] = [...queue]; queue.length = 0; } } finally { self.postMessage = send; } return out; });
    assert.ok(Object.keys(lines).length >= 5 && lines['mixed.blend'], Object.keys(lines).join()); const { 'app.get': own, ...others } = lines;
    for (const [cmd, l] of Object.entries(others)) assert.deepEqual(l, ['export.gcode'], `the answer to ${cmd} leaves the file that is written alone`);
    assert.equal(own.length, 1, 'a command of the line leaves it with its answer'); await turn(p); await idle(p); return p;
  },
  async pressed(b, s) {   // every kind of control is used once, wherever it is found, also inside of boxes: none of them may end the page
    const p = await ready(b, s), used = new Map(), bad = []; await p.evaluateOnNewDocument(() => { window.open = () => null; }); await p.goto(s.url); await has(p, '#printer'); await idle(p);
    const SKIP = ['open', 'open-download', 'own-open', 'install'];   // they open a window of the system
    // these come only in a certain moment; the test named after them uses them
    const ELSEWHERE = { 'check-set': 'filecheck', 'look-live': 'looks', 'own-ask': 'maker_own', 'own-save': 'maker_own', 'own-cancel': 'maker_own', 'own-add': 'maker_own', 'own-share': 'maker_own', 'own-remove': 'maker_own', 'strengths-turn': 'strengths', 'strengths-line': 'strengths', 'strengths-find': 'strengths', 'strengths-replace': 'strengths', address: 'moves', speed: 'speed', 'work-cancel': 'manylines', lighter: 'lighter', answer: 'question', hold: 'placeholders', 'hold-find': 'placeholders', bundle: 'bundles', leaflet: 'leaflet', apart: 'apart', 'changes-take': 'presets', 'changes-drop': 'presets', 'changes-save': 'presets', shrink: 'large', 'quick-plate': 'arrives', 'quick-stop': 'quick', 'quick-supports': 'says', zip: 'zips', 'zip-all': 'zips', 'zip-go': 'zips', 'nozzle-of': 'two', 'supports-slice': 'hang', beside: 'links', stop: 'stop', 'slice-all': 'allplates', 'save-all': 'allplates', 'own-back': 'own', 'own-reset': 'own', 'objects-again': 'shelf', guide: 'guided', 'empty-plate': 'putaway', share: 'sharing', for: 'arrives', sheet: 'phone', modes: 'phone', center: 'numbers', 'cut-opt': 'cut', 'cut-go': 'cut', 'paint-color': 'paint', 'name-part': 'split', 'name-save': 'split', edit: 'slots', 'show-changed': 'modes', 'all-back': 'modes', 'all-back-yes': 'modes', drag: 'handles', use: 'pro', code: 'pro', 'code-save': 'pro', learn: 'guided', 'learn-plain': 'guidedmore', invite: 'invited', 'invite-no': 'invited', 'paint-height': 'band', 'to-objects': 'starts', show: 'band', redo: 'numbers', plate: 'room', 'pick-set': 'settings', 'nozzle-use': 'oldnozzle', step: 'stepcoarse', heights: 'heights', changes: 'pause', calib: 'calibration', purging: 'purge', take: 'brands', sizes: 'shelfsizes', mix: 'mixed', table: 'table', cable: 'cable' };
    const kind = d => { const [v, a] = d.split(':'); return ['tool', 'mode', 'tab', 'kind', 'brush', 'for', 'arrive', 'show', 'group', 'fold', 'page', 'heights', 'changes', 'colors'].includes(v) ? `${v}:${a}` : v; };
    // what was opened last comes first: a box, the tool, an open setting; what leads away from there comes after everything else in it
    const LAST = ['close', 'own-back', 'kind', 'group', 'page', 'fold', 'delete', 'plate-del', 'tab'], next = seen => p.evaluate((seen, skip) => { const kind = eval(skip.kind), box = document.querySelector('dialog[open]'), rank = e => { const [v, a] = e.dataset.do.split(':'); return skip.last.includes(v) || v === 'tool' && !a || v === 'colors' && a === 'done' ? 1 : 0; };
      for (const q of box ? ['#dialog'] : ['#tool', '.open', 'body']) { const l = [...document.querySelectorAll(`${q} [data-do]`)].filter(e => e.tagName !== 'A' && !e.disabled && !e.closest('[inert]') && e.getBoundingClientRect().width > 0 && !seen.includes(kind(e.dataset.do)) && !skip.list.includes(e.dataset.do.split(':')[0])).sort((a, b) => rank(a) - rank(b)); if (l.length) return { d: l[0].dataset.do, more: box ? l.filter(e => !rank(e)).length - 1 : 0 }; } return box ? { d: 'Escape', more: 0 } : null; }, seen, { kind: `(${kind})`, list: SKIP, last: LAST });
    const use = d => p.evaluate(d => { const e = [...document.querySelectorAll(`${document.querySelector('dialog[open]') ? '#dialog ' : ''}[data-do]`)].find(e => e.dataset.do === d && !e.disabled && e.getBoundingClientRect().width > 0); if (!e) return; const say = k => e.dispatchEvent(new Event(k, { bubbles: true })); if (e.tagName === 'SELECT') { e.selectedIndex = (e.selectedIndex + 1) % e.options.length; say('change'); } else if (e.tagName === 'INPUT' && !/checkbox|radio/.test(e.type)) { if (e.type === 'range') e.value = Number(e.min) * 0.7 + Number(e.max) * 0.3; else if (e.inputMode === 'decimal' && /^[\d.]+$/.test(e.value)) e.value = String(Number(e.value) + 1); else if (e.type === 'color') e.value = '#226644'; else if (!e.value) e.value = 'x'; say('input'); say('change'); } else e.click(); }, d);
    // one more part; sizes were changed on the way here, so the engine may ask what to do when the plate is full
    const add = async f => { let there = false; const g = give(p, model(f)).finally(() => there = true); while (!there) { await wait(150); await p.evaluate(() => document.querySelector('dialog[open] [data-do^="answer:"]')?.click()).catch(() => {}); } await g; };
    const alive = async d => { await wait(70); await idle(p, 120e3).catch(() => {}); if (o.loud) { const w = p.workers().find(w => /\/worker\.js/.test(w.url())); console.log(`    after ${d}: ${await p.evaluate(() => `${document.querySelectorAll('.parts li').length} parts, tab ${document.body.dataset.tab}, empty ${!!document.querySelector('#drop')}, `)}${await Promise.race([w?.evaluate(() => (self.peek().heap / 1e6 | 0) + ' MB'), wait(4000).then(() => 'does not answer')]).catch(e => e.message)}`); } const broken = p.log.find(l => /panicked|page error|unreachable/.test(l)); if (!broken) return; bad.push(`${d}: ${broken.split('\n').slice(0, 2).join(' ')}`); p.log.length = 0; await p.goto(s.url); await has(p, '#printer'); await idle(p); await give(p, model('cube20.stl')); };
    const press_ = async (d, where) => { used.set(kind(d), where); if (o.loud) console.log(`  ${where}: ${d}`); try { await use(d); await alive(d); } catch (e) { e.message += `, after ${d} in ${where}`; throw e; } };
    const crawl = async where => { let opener = '', again = 0, last = ''; const looked = new Set(); for (let n = 0; n < 400; n++) { let x = await next([...used.keys()]);
      // nothing new here: the other pages of the panel once more, one of them may have something by now
      if (!x) { const other = await p.evaluate(looked => [...document.querySelectorAll('[data-do^="kind:"], [data-do^="group:"], [data-do^="fold:"], [data-do^="page:"]')].map(e => e.dataset.do).find(d => !looked.includes(d)), [...looked]); if (!other) return; looked.add(other); await press_(other, where); continue; }
      const { d, more } = x; if (d === 'Escape') { await p.keyboard.press('Escape'); await alive(d); continue; }
      const boxed = !!await p.$('dialog[open]'); if (!boxed) opener = d; await press_(d, where);
      // a box that closes with this control is opened once more for the others in it
      if (boxed && more && opener && again < 40 && !await p.$('dialog[open]') && last !== `${opener}${more}`) { again++; last = `${opener}${more}`; await use(opener); await alive(opener); }
      if (d.startsWith('pick:')) { await use(d); await alive(d); } if (d === 'scale-fit') await p.$eval('#scale-reset', e => e.click()); if (d === 'search') { await p.$eval('#search', e => { e.value = ''; e.dispatchEvent(new Event('input', { bubbles: true })); }); await alive(d); }
      if (d === 'only-changed') { await use(d); await alive(d); }   // the pages of Pro are only there without words in the search and with all settings shown
      if (/^(remove|delete|cut-go|split|empty-plate|tool:Mirror)/.test(d)) await add('testpart.stl');   // chosen again, and never an empty plate
      if (await p.evaluate(t => document.body.dataset.tab !== t, where.split(' ')[1]) && !await p.$('dialog[open]')) { await p.evaluate(t => document.querySelector(`#tab-${t}`).click(), where.split(' ')[1]); await alive('tab'); } } assert.fail('no end'); };
    // the loop itself goes through the modes and workspaces: a crawl that changes them would leave the rest of its own place unseen
    for (const k of ['mode:easy', 'mode:middle', 'mode:pro', 'tab:prepare', 'tab:preview', 'tab:models']) used.set(k, 'the loop');
    for (const m of ['easy', 'middle', 'pro']) for (const tab of ['prepare', 'preview', 'models']) {
      await p.goto(s.url, { waitUntil: 'load' }); await has(p, '#printer'); await idle(p);   // each place begins with a plate of its own
      if (!await p.$('#printer') && await p.$('#tab-prepare')) await p.$eval('#tab-prepare', e => e.click()); await p.evaluate(m => document.querySelector(`#mode-${m}`).click(), m); await alive(`mode:${m}`); await p.$eval('#tab-prepare', e => e.click()); await alive('tab'); await add('testpart.stl'); await p.evaluate(() => { const e = document.querySelector('[data-do="pick:0"][aria-pressed=false]'); if (e) e.click(); }); await alive('pick');
      if (tab === 'preview') { await p.evaluate(() => { const g = document.querySelector('#go[data-do=slice]'); if (g && !g.disabled) g.click(); }); await p.waitForFunction(() => document.body.dataset.tab === 'preview' && !document.querySelector('.main.stop') && document.querySelector('#side .big') && !document.querySelector('#scale[hidden]'), { timeout: 200e3 }); await idle(p); } await p.$eval(`#tab-${tab}`, e => e.click()); await alive(`tab:${tab}`); await crawl(`${m} ${tab}`);
    }
    // a control that is new has to be used here, or by a test of its own; what needs a print station is in station.mjs
    const src = fs.readFileSync(path.join(import.meta.dirname, '../pagekit/src/page.rs'), 'utf8'), act = src.slice(src.search(/\n(?:pub\(crate\) )?fn act\(/)).split('\n}\n')[0], verbs = [...new Set([...act.matchAll(/^ {8}((?:"[a-z-]+"(?: \| )?)+)(?: if [^=]*?)? =>/gm)].flatMap(m => [...m[1].matchAll(/"([a-z-]+)"/g)].map(x => x[1])))], seen = new Set([...used.keys()].map(k => k.split(':')[0]));
    console.log(`  ${used.size} kinds of controls used, ${verbs.length} orders`); assert.deepEqual(bad, []); const station = fs.readFileSync(path.join(import.meta.dirname, 'station.mjs'), 'utf8'), left = verbs.filter(v => !seen.has(v) && !SKIP.includes(v) && !ELSEWHERE[v] && !(/^(net-|quick-print|skip|queue|shelves|plane|camera|fill|desk)/.test(v) && new RegExp(`[#"]${v}\\b`).test(station))); if (left.length) console.log('  not used: ' + left.join(' ')); assert.equal(left.length, 0, 'orders without a test: listed above'); assert.deepEqual(Object.values(ELSEWHERE).filter(n => !T[n]), []); return p;
  },
  async quiet(b, s) {   // nothing goes out: every request is for a file of the page itself, and none carries data
    const p = await open(b, 'about:blank'), all = []; p.on('request', r => all.push([r.method(), r.url(), r.postData()]));
    await p.goto(s.url); await has(p, 'dialog[open] #query'); await printer(p, 'a1', 'Bambu Lab A1'); await give(p, model('testpart.stl')); await slice(p); await take(b, p);
    assert.ok(all.length > 5); for (const [m, u, d] of all) assert.ok(m === 'GET' && !d && (u.startsWith(s.url) || u.startsWith('blob:') || u.startsWith('data:')), `${m} ${u}`); assert.ok(s.asked.every(u => !/testpart/.test(u))); return p;
  },
};
const kit = { take, slice, conf, notes, parts, ready, gcodeOf, model, wait, names, unzip }; Object.assign(T, settings(kit), tools(kit), extras(kit), models(kit), learn(kit), phone(kit), units(kit), plate(kit), heights(kit), cost(kit), calib(kit), filecheck(kit), stepfiles(kit), keyboard(kit), purging(kit), inside(kit), ownplate(kit), table(kit), placeholders(kit), bundle(kit), leaflet(kit), mixing(kit), chosen(kit), doctor(kit), speed(kit), pace(kit), moving(kit), large(kit), design(kit), spools(kit), prints(kit), compare(kit), strengths(kit), maker(kit), cable(kit), takeover(kit), paths(kit), looks(kit), cutopen(kit), work(kit), texture(kit), easy(kit), colors(kit));
const only = o.only ? o.only.split(',') : Object.keys(T).filter(n => (!o.not || !n.startsWith(o.not)) && (n !== 'updateold' || o.old)); let failed = 0;
for (const n of only) {
  const s = await serve(o.page), b = await browser({ ...(T[n].browser ?? {}), prefs: n.startsWith('blocked') ? { profile: { default_content_setting_values: { cookies: 2 } } } : null }), t = Date.now(); let p;
  const late = o.dump ? setTimeout(async () => { console.log(`after ${o.dump} s:`); const q = (await b.pages())[0]; await stacks(q); await q.screenshot({ path: `${o.shots}/late-${n}-${process.pid}.png` }).catch(() => {}); console.log('  log: ' + (q.log ?? []).slice(-6).join(' | ').slice(0, 800)); }, Number(o.dump) * 1000) : null;
  try { p = await T[n](b, s); const err = p.log.filter(l => /page error|panicked|Uncaught/i.test(l)); assert.deepEqual(err, []); assert.deepEqual(await p.evaluate(() => [scrollY, document.body.scrollTop, document.documentElement.scrollTop, document.querySelector('#head')?.getBoundingClientRect().top]), [0, 0, 0, 0], 'the page as a whole never scrolls'); console.log(`ok   ${n} (${((Date.now() - t) / 1000).toFixed(1)} s, ${(s.sent / 1e6).toFixed(1)} MB sent)`); }
  catch (e) { failed++; p = (await b.pages())[0]; console.log(`FAIL ${n}: ${String(e.message).replace(/\\n' \+\n\s*'/g, ' | ').slice(0, 700)}`); console.log((p?.log ?? []).slice(-4).join('\n').slice(0, 600)); await p?.screenshot({ path: `${o.shots}/fail-${n}.png` }).catch(() => {});
    if (o.stacks) await stacks(p);
    for (const w of p?.workers() ?? []) if (/\/worker\.js/.test(w.url())) console.log('  engine: ' + await Promise.race([w.evaluate(() => JSON.stringify(self.peek())), wait(4000).then(() => 'does not answer')]).catch(e => e.message)); }
  clearTimeout(late); await b.end().catch(() => {}); s.stop();
}
console.log(failed ? `${failed} failed` : 'all passed'); process.exit(failed ? 1 : 0);
