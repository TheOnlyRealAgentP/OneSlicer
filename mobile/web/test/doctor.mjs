// "What went wrong?" on the page: every fault with its causes; what a cause changes is in the settings and in the print file, and "Undo" takes all of it back.
import { has, idle, text, press, give, o } from './drive.mjs';
import { listen, call } from './work.mjs';
import { all } from './chosen.mjs';
import assert from 'node:assert/strict';

export default ({ ready, slice, take, gcodeOf, conf, model }) => ({
  async doctor(b, s) {
    await listen((await b.pages())[0]); const p = await ready(b, s); await idle(p); const sums = async () => JSON.stringify(await all(p)), first = async k => [(await call(p, 'config.get', { type: 'filament' })).values[k]].flat()[0];
    // from the About box, before anything is sliced: each fault has at least three causes, and back leads to the faults
    await press(p, '#about'); await press(p, '#about-doctor'); await has(p, '#fault-strings'); const ids = await p.$$eval('[id^=fault-]', l => l.map(e => e.id.slice(6))); assert.equal(ids.length, 8); await p.screenshot({ path: `${o.shots}/doctor.png` }); const before = await sums(); let can = 0;
    for (const id of ids) { await press(p, `#fault-${id}`); await has(p, '.causes li'); await idle(p); const n = await p.$$eval('.causes li', l => l.length); assert.ok(n >= 3, `${id}: ${n}`); can += await p.$$eval('[id^=cause-]', l => l.length); assert.equal(await p.$$eval('.causes dl div', l => l.filter(e => /undefined|null|NaN|nil/.test(e.innerText)).length), 0, id); await press(p, '#faults'); await has(p, '#fault-strings'); }
    assert.ok(can >= 12, `${can} changes are offered`); assert.equal(await sums(), before, 'looking changes nothing');
    // the first cause of strings is the heat: changed twice, taken back at once
    const was = await first('nozzle_temperature'); await press(p, '#fault-strings'); await has(p, '#cause-0'); await press(p, '#cause-0'); await idle(p); await has(p, '#cause-back-0'); const one = await first('nozzle_temperature'); assert.ok(Number(one) < Number(was), `${was} → ${one}`); await p.screenshot({ path: `${o.shots}/doctor-changed.png` });
    await press(p, '#cause-0'); await idle(p); const two = await first('nozzle_temperature'); assert.ok(Number(two) < Number(one), `${one} → ${two}`); assert.match(await text(p, '.causes li'), new RegExp(`${was} °C → ${two} °C`)); await press(p, '#dialog-close');
    await give(p, model('cube20.stl')); await slice(p); assert.match(conf(gcodeOf(await take(b, p)), 'nozzle_temperature'), new RegExp(`^${two}\\b`), 'it is in the print file');
    // the line in the preview leads there too; "Undo" gives back all of it
    await press(p, '#doctor'); await press(p, '#fault-strings'); await has(p, '#cause-back-0'); await press(p, '#cause-back-0'); await idle(p); assert.equal(await p.$('#cause-back-0'), null); assert.equal(await first('nozzle_temperature'), was); assert.equal(await sums(), before, 'everything is as it was'); await press(p, '#dialog-close');
    // a setting that takes the printer's value is empty again afterwards, not that value
    await press(p, '#about'); await press(p, '#about-doctor'); await press(p, '#fault-strings'); await has(p, '.causes li'); const n = await p.$$eval('.causes li', l => l.findIndex(e => /pulled back/.test(e.querySelector('h3').innerText) && e.querySelector('[id^=cause-]'))); assert.ok(n > 0, 'the one about pulling back'); await press(p, `#cause-${n}`); await idle(p); assert.notEqual(await sums(), before); await press(p, `#cause-back-${n}`); await idle(p); assert.equal(await sums(), before, 'also an empty one'); await press(p, '#dialog-close');
    return p;
  },
});
