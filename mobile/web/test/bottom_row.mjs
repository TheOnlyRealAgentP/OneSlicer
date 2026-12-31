// The row at the bottom of "My spools" and "Prints": no button is cut off; up to 900 px the third and later ones are behind "More", a sheet from below.
import { idle, press, saved } from './drive.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));

/** `id`: the sheet; `inside`: what is in it; `file`: a button in it that saves a file */
export async function bottomRow(p, at, id, inside, file, shot) {
  const row = () => p.evaluate(() => { const f = document.querySelector('dialog[open] .stock footer'), r = f.getBoundingClientRect(); return [...f.querySelectorAll('button')].filter(e => e.offsetWidth && !e.closest(':popover-open')).map(e => { const b = e.getBoundingClientRect(); return [e.id, b.left >= r.left - 1 && b.right <= r.right + 1 && b.bottom <= innerHeight + 1 && e.scrollWidth <= e.clientWidth + 1 && e.scrollHeight <= e.clientHeight + 1, b.top | 0]; }); });
  await p.$eval('dialog[open] .stock footer', e => e.scrollIntoView({ block: 'end' })); await wait(100);   // on a lying phone it scrolls with the list
  const seen = await row(); assert.deepEqual(seen.filter(x => !x[1]), [], 'a button of the row is cut off'); const names = seen.map(x => x[0]), small = await p.evaluate(() => innerWidth <= 900);
  if (!small) { assert.ok(!names.includes(`${id}-open`)); for (const x of inside) assert.ok(names.includes(x), `${x} is in the row`); return; }
  assert.equal(names.length, 3); assert.equal(names[2], `${id}-open`); assert.equal(new Set(seen.map(x => x[2])).size, 1, 'one row'); for (const x of inside) assert.ok(!names.includes(x));
  const open = () => p.$eval('#' + id, e => e.matches(':popover-open')); await press(p, `#${id}-open`); await wait(150); assert.ok(await open());
  assert.deepEqual(await p.$$eval(`#${id} button`, l => l.filter(e => { const b = e.getBoundingClientRect(); return b.height < 44 || b.left < 0 || b.right > innerWidth + 1 || b.top < 0 || b.bottom > innerHeight + 1 || e.scrollWidth > e.clientWidth + 1; }).map(e => e.id)), []); assert.deepEqual(await p.$$eval(`#${id} button`, l => l.map(e => e.id)), inside); if (shot) await p.screenshot({ path: shot });
  await p.mouse.click(20, 20); await wait(150); assert.ok(!await open(), 'a touch beside it closes it'); assert.ok(await p.$('dialog[open] .stock'), 'and only it');
  if (file) { await press(p, `#${id}-open`); await wait(150); await press(p, '#' + file); await saved(at); await idle(p); assert.ok(!await p.$(`#${id}:popover-open`), 'what was chosen closes it too'); }
}
