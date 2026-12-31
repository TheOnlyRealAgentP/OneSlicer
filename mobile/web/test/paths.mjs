// The tests of what changes the paths themselves, run by page.mjs: tall prints slower toward the top, infill that is lighter inside, ironing.
import { idle, give, press } from './drive.mjs';
import { mode, set, group, value, row } from './settings.mjs';
import assert from 'node:assert/strict';

export default ({ take, slice, conf, ready, gcodeOf, model }) => ({
  async paths(b, s) {   // chosen in Intermediate, numbers in Pro; the print file says so, and says nothing when they are off
    const p = await ready(b, s); await mode(p, 'middle'); await give(p, model('tall.stl'));
    const file = async () => { await slice(p); return gcodeOf(await take(b, p)); };
    await group(p, 'speed'); assert.match(await value(p, 'tall_slowdown'), /Same speed/);
    let g = await file(); assert.equal(conf(g, 'tall_slowdown'), undefined); assert.equal(conf(g, 'graded_infill'), undefined); assert.equal(conf(g, 'ironing_min_area'), undefined);
    const least = g => Math.min(...[...g.matchAll(/^M204 S(\d+)/gm)].map(m => +m[1])), usual = least(g), weight = g => +conf(g, 'filament used \\[g\\]') || +g.match(/total filament weight \[g\] : ([\d.]+)/)?.[1];
    await press(p, '#tab-prepare'); await idle(p);
    await set(p, 'speed', 'tall_slowdown', 2); await set(p, 'infill', 'sparse_infill_pattern', 0); await set(p, 'infill', 'graded_infill', 1); g = await file();
    assert.equal(conf(g, 'tall_slowdown'), 'thin'); assert.equal(conf(g, 'graded_infill'), 'walls_and_top'); assert.ok(least(g) < usual, `${least(g)} instead of ${usual}`); assert.ok(weight(g) > 0);
    await press(p, '#tab-prepare'); await idle(p); await mode(p, 'pro'); for (const k of ['tall_slowdown_start_ratio', 'graded_infill_depth']) await row(p, k);
    return p;
  },
  async ownspeed(b, s) {   // a material's own number of walls and speed: in the file, and said at the setting of the print that does not decide any more
    const p = await ready(b, s); await mode(p, 'middle'); await give(p, model('cube20.stl')); const file = async () => { await slice(p); const g = gcodeOf(await take(b, p)); await press(p, '#tab-prepare'); await idle(p); return g; };
    const inner = g => { let role = '', n = 0; for (const l of g.split('\n')) { if (l.startsWith('; FEATURE: ')) role = l.slice(11).trim(); else if (role === 'Inner wall' && l.startsWith('G1 X') && / E[\d.]/.test(l)) n++; } return n; };
    const before = await file(); assert.equal(conf(before, 'filament_print_wall_loops'), undefined);
    await set(p, 'heat', 'filament_print_wall_loops', '5'); await set(p, 'heat', 'filament_print_outer_wall_speed', '40'); const after = await file();
    assert.equal(conf(after, 'filament_print_wall_loops'), '5'); assert.equal(conf(after, 'filament_print_outer_wall_speed'), '40'); console.log(`  lines of inner walls: ${inner(before)} > ${inner(after)}`); assert.ok(inner(after) > 2.5 * inner(before));
    await group(p, 'walls'); await press(p, '#open-wall_loops'); await idle(p); assert.match(await p.$eval('#set-wall_loops', e => e.innerText), /has a value of its own: 5/); return p;
  },
});
