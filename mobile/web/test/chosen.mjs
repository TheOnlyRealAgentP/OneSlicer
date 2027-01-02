// A printer is chosen: the page sets it with one order that reads the presets once ("printer.only", core/src/Guide.cpp). What comes out has to be what
// the program's own setup makes. A few printers here, run by page.mjs; all of them, with every nozzle, in all_printers.mjs.
import { idle } from './drive.mjs';
import { listen, call, send } from './work.mjs';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const LIST = [['Creality', 'Creality K1C'], ['Prusa', 'Prusa MK4S'], ['BBL', 'Bambu Lab A1 mini'], ['Anycubic', 'Anycubic Kobra 3'], ['Voron', 'Voron 2.4 350'], ['Sovol', 'Sovol SV08'], ['Custom', 'Generic Klipper Printer']];
/// the setup of the program without its pages, as the page used it until 0.15.0
export const setup = async (p, maker, model) => { await call(p, 'guide.open', { page: 'printers' }); for (const m of [{ command: 'save_userguide_models', data: [{ model }] }, { command: 'user_guide_finish' }]) await call(p, 'guide.message', { message: JSON.stringify(m) }); };
export const only = (p, maker, model) => call(p, 'printer.only', { maker, model });
/// as the page goes on: the nozzle is chosen when another one came
export const nozzle = async (p, want) => { const v = (await call(p, 'presets.state')).printer.variants ?? [], x = v.find(v => v.variant === want) ?? v[0]; if (x && x.selected !== true) await call(p, 'presets.select', { type: 'printer', name: x.name, force: true }); };
/// all that the page asks about the presets, which of them are switched on, and every value (it never asks for printers that are not switched on:
/// for that the engine would take in the presets of all of them)
export const all = async p => { const r = { state: await call(p, 'presets.state') }; for (const type of ['printer', 'filament', 'print']) { for (const hidden of type === 'printer' ? [false] : [false, true]) r[type + (hidden ? ', not switched on' : '')] = await call(p, 'presets.list', { type, hidden }); r[type + ' values'] = (await call(p, 'config.get', { type })).values; } return r; };

export default ({ ready, model }) => ({
  async chosen(b, s) {
    await listen((await b.pages())[0]); const p = await ready(b, s); await idle(p); const pack = name => send(p, { type: 'pack', name }), none = () => setup(p, 'Geeetech', 'Geeetech A10 M'); await pack('Geeetech');
    for (const [maker, model] of LIST) {
      await pack(maker); await none(); let t = Date.now(); await setup(p, maker, model); await nozzle(p, '0.4'); const old = Date.now() - t, a = await all(p); await none(); t = Date.now(); await only(p, maker, model, '0.4'); await nozzle(p, '0.4'); const now = Date.now() - t, z = await all(p);
      console.log(`  ${model}: ${a.filament.length} materials, ${old} ms with the setup, ${now} ms now`); assert.ok(JSON.stringify(a.state).includes(model), model); for (const k in a) assert.deepEqual(z[k], a[k], `${model}: ${k}`);
    }
    await assert.rejects(only(p, 'BBL', 'No such printer'), /not known/); return p;
  },
  // Only the presets that fit the chosen printer are loaded. What needs others gets them: everything here comes out as after the setup, which loads all.
  async fitting(b, s) {
    await listen((await b.pages())[0]); const p = await ready(b, s), name = 'Bambu Lab P1S 0.4 nozzle', own = { printer: 'My P1S', print: 'My P1S fine', filament: 'My PLA for the P1S' }; await idle(p); for (const m of ['BBL', 'Creality', 'Geeetech']) await send(p, { type: 'pack', name: m });
    const order = (cmd, args) => call(p, cmd, args), cube = fs.readFileSync(model('cube20.stl')).toString('base64');
    await p.evaluate(d => new Promise(ok => { const w = window.engineWorker, id = 990001, b = Uint8Array.from(atob(d), c => c.charCodeAt(0)).buffer; w.addEventListener('message', function f(e) { if (e.data.event === 'done' && e.data.id === id) { w.removeEventListener('message', f); ok(); } }); w.postMessage({ type: 'write', path: '/in/cube.stl', data: b, id }); }), cube);
    // files of other printers: a project of the same maker, one of another maker
    const made = async (maker, model, path) => { await setup(p, maker, model); await order('project.new', { skip_confirm: true }); await order('project.load', { paths: ['/in/cube.stl'] }); await order('config.set', { type: 'print', key: 'wall_loops', value: '5' }); await order('project.save', { path }); };
    await made('BBL', 'Bambu Lab P1S', '/in/p1s.3mf'); await made('Creality', 'Creality K1C', '/in/k1c.3mf');
    const fresh = async way => { await order('project.new', { skip_confirm: true }); await way(p, 'Geeetech', 'Geeetech A10 M'); await way(p, 'BBL', 'Bambu Lab A1'); await nozzle(p, '0.4'); };
    const same = async (what, f) => { const r = []; for (const way of [setup, only]) { await fresh(way); const t = Date.now(); const said = await f(way); r.push([await all(p), said]); console.log(`  ${what}: ${Date.now() - t} ms${way === only ? ' now' : ' with all presets'}`); } for (const k in r[0][0]) assert.deepEqual(r[1][0][k], r[0][0][k], `${what}: ${k}`); assert.deepEqual(r[1][1], r[0][1], what); return r[1][0]; };
    await same('nothing else', async () => null);
    await same('the printers that are not switched on', () => order('presets.list', { type: 'printer', hidden: true })); await same('also what does not fit', async () => [await order('presets.list', { type: 'filament', all: true }), await order('presets.list', { type: 'print', all: true })]);
    // a spool in a filament unit gets a setting out of these two lists (feeding.rs); what belongs to another printer is not in them, loaded or not
    await same('the settings for a spool', async () => { const l = []; for (const hidden of [false, true]) l.push((await order('presets.list', { type: 'filament', hidden })).map(f => [f.name, f.filament_type ?? f.type])); const names = l.flat().map(f => f[0]); assert.ok(names.includes('Bambu PLA Basic @BBL A1') && names.length > 400, `${names.length}`); assert.ok(!names.includes('Bambu PLA Basic @BBL H2D')); return l; });
    // a maker with two materials asks for one filament more (core/src/Makers.cpp), and names none itself
    await same('one filament more, of another color', async () => { await order('filaments.add', {}); await order('presets.filament_color', { slot: 1, color: '#FF0000' }); const two = (await order('presets.state')).filaments.map(f => [f.name, f.color]); assert.equal(two.length, 2); await order('filaments.delete', { index: 1 }); return two; });
    let a = await same('a project for another printer of the same maker', () => order('project.load', { paths: ['/in/p1s.3mf'] }).then(r => r.objects?.length)); assert.match(a.state.printer.name, /P1S/); assert.equal(a['print values'].wall_loops, '5');
    a = await same('a project for a printer of another maker', () => order('project.load', { paths: ['/in/k1c.3mf'] }).then(r => r.objects?.length)); assert.match(a.state.printer.name, /K1C/);
    // the name of a preset that is not loaded is taken all the same
    await same('a name that is taken', async () => { const r = []; for (const [type, name] of [['filament', 'Bambu PLA Basic @BBL H2D'], ['print', '0.20mm Standard @BBL H2D'], ['filament', 'My own name']]) r.push([name, (await order('presets.validate_name', { type, name })).level]); assert.deepEqual(r.map(x => x[1]), ['error', 'error', 'ok'], r.join()); return r; });
    // files with presets that are based on those of another printer: made for it, taken away, and opened while another one is chosen
    const lent = { filament: 'Out of a file', print: 'Fine, out of a file' }, drop = async () => { for (const [type, name] of Object.entries(lent)) { await order('presets.select', { type, name, force: true }); await order('presets.delete', { type, name }); } };
    await fresh(only); await setup(p, 'BBL', 'Bambu Lab H2D'); await nozzle(p, '0.4'); await order('config.set', { type: 'filament', key: 'nozzle_temperature', value: '221' }); await order('config.set', { type: 'print', key: 'wall_loops', value: '6' }); for (const [type, name] of Object.entries(lent)) await order('presets.save', { type, name });
    const tree = await send(p, { type: 'tree', root: '/data/user' }), paths = []; for (const [n, text] of Object.entries(tree)) if (/ut of a file\.json$/.test(n)) { assert.match(text, /"inherits": ".*H2D/); const path = `/in/${n.split('/').pop()}`; await p.evaluate((path, text) => new Promise(ok => { const w = window.engineWorker, id = 990002, b = new TextEncoder().encode(text).buffer; w.addEventListener('message', function f(e) { if (e.data.event === 'done' && e.data.id === id) { w.removeEventListener('message', f); ok(); } }); w.postMessage({ type: 'write', path, data: b, id }); }), path, text); paths.push(path); } assert.equal(paths.length, 2, Object.keys(tree).join()); await drop();
    await same('files with presets for another printer', async () => { const r = (await order('configs.import', { paths, overwrite: true })).message, l = []; for (const type of ['filament', 'print']) l.push(...(await order('presets.list', { type, all: true })).filter(x => /out of a file/i.test(x.name)).map(x => [x.name, x.inherits])); assert.equal(l.length, 2, JSON.stringify([r, l])); await drop(); return [r, l]; });
    // what was set by hand stays when the others come in
    await fresh(only); await order('config.set', { type: 'print', key: 'wall_loops', value: '7' }); await order('config.set', { type: 'filament', key: 'nozzle_temperature', value: '231' }); const before = await all(p); await order('configs.import', { paths: [], overwrite: true }); const after = await all(p); for (const k in before) assert.deepEqual(after[k], before[k], `the others come in: ${k}`); assert.equal(after['print values'].wall_loops, '7');
    // the person's own presets, based on those of another printer: made once, they are there at the next visit, and can be chosen
    await setup(p, 'BBL', 'Bambu Lab P1S'); await nozzle(p, '0.4'); await order('config.set', { type: 'printer', key: 'printable_height', value: '240' }); await order('presets.save', { type: 'printer', name: own.printer }); await order('config.set', { type: 'print', key: 'wall_loops', value: '4' }); await order('presets.save', { type: 'print', name: own.print }); await order('config.set', { type: 'filament', key: 'nozzle_temperature', value: '219' }); await order('presets.save', { type: 'filament', name: own.filament });
    await same('with own presets of another printer', async () => null);
    a = await same('an own printer is chosen', async () => { await order('presets.select', { type: 'printer', name: own.printer, force: true }); for (const type of ['print', 'filament']) await order('presets.select', { type, name: own[type], force: true }); });
    assert.equal(a.state.printer.name, own.printer); assert.equal(a['printer values'].printable_height, '240'); assert.equal(a['print values'].wall_loops, '4'); assert.equal([a['filament values'].nozzle_temperature].flat()[0], '219');
    // materials that were switched on once stay so, and the next printer gets the material most like the last one. What is switched on stays with the engine: a new one each time
    const walk = async way => { const r = []; for (const [maker, model] of [['BBL', 'Bambu Lab A1'], ['Creality', 'Creality K1C'], ['BBL', 'Bambu Lab P1S'], ['Creality', 'Creality K1C'], ['BBL', 'Bambu Lab A1']]) { await way(p, maker, model); await nozzle(p, '0.4'); r.push(await all(p)); const more = (await call(p, 'presets.list', { type: 'filament', hidden: true })).at(-1); await call(p, 'presets.select', { type: 'filament', name: more.name, force: true }); } return r; };
    const anew = async () => { await p.goto(s.url, { waitUntil: 'load' }); await idle(p); await send(p, { type: 'pack', name: 'Creality' }); }; const walks = []; for (const way of [setup, only]) { await anew(); walks.push(await walk(way)); } walks[0].forEach((a, i) => { for (const k in a) assert.deepEqual(walks[1][i][k], a[k], `back and forth, printer ${i + 1}: ${k}`); }); console.log('  back and forth: the same five times');
    return p;
  },
});
