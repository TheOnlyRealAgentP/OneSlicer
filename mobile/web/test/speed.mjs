// The tests of "How fast is this device?": it runs by itself to the end, keeps nothing and sends nothing, and the numbers can be copied. Run by page.mjs.
import { open, has, idle, text, press } from './drive.mjs';
import { o } from './drive.mjs';
import assert from 'node:assert/strict';

const wait = ms => new Promise(r => setTimeout(r, ms));
export const measured = async (b, url, q = '?measure') => {
  const p = await b.newPage(); p.log = []; p.on('pageerror', e => p.log.push('page error: ' + e.message)); await p.goto(url + q, { waitUntil: 'load' }); await has(p, '.speed', 120e3);
  await p.waitForFunction(() => document.querySelector('#speed-copy') || /could not|does not/.test(document.querySelector('.speed')?.innerText ?? ''), { timeout: 900e3, polling: 200 }); return p;
};
export default ({ ready }) => ({
  async speed(b, s) {
    const p = await ready(b, s), kept = () => p.evaluate(async () => JSON.stringify([{ ...localStorage }, await Promise.all((await caches.keys()).filter(k => !/^oneslicer-web-/.test(k)).map(async k => [k, (await (await caches.open(k)).keys()).map(r => r.url)]))])); await p.evaluate(() => { localStorage['oneslicer-web.recent'] = '[{"id":1,"name":"mine.stl","size":5,"when":1}]'; });
    const before = await kept(); await press(p, '#about'); assert.equal(await p.$eval('#speed', e => e.getAttribute('href')), './?measure'); await p.keyboard.press('Escape');
    const m = await measured(b, s.url), t = await text(m, '#speed-facts'); console.log('  ' + t.replace(/\n+/g, '\n  ')); await m.screenshot({ path: `${o.shots}/speed.png` });
    for (const w of ['Device', 'Graphics', 'Ready for a model after', 'One core', '3DBenchy sliced in', 'Preview while it turns', 'Design tool open after', 'A new size', 'Memory of the whole page']) assert.ok(t.includes(w), w); assert.doesNotMatch(t, /–|NaN|null|ended early/);
    assert.equal(await kept(), before, 'nothing of it is kept'); assert.ok(s.asked.every(u => !/\?/.test(u)));
    await b.defaultBrowserContext().overridePermissions(new URL(s.url).origin, ['clipboard-read', 'clipboard-write', 'clipboard-sanitized-write']); await m.bringToFront(); await press(m, '#speed-copy'); await wait(300); assert.match(await m.evaluate(() => navigator.clipboard.readText()), /^OneSlicer Lite \d+\.\d+\.\d+ \([0-9a-f]+\), .*\nDevice: .*3DBenchy sliced in: /s);
    await m.setViewport({ width: 390, height: 844, isMobile: true, hasTouch: true, deviceScaleFactor: 2 }); await wait(400); await m.screenshot({ path: `${o.shots}/speed-phone.png` }); assert.ok(await m.evaluate(() => document.documentElement.scrollWidth <= innerWidth)); assert.deepEqual(m.log, []); await m.close();
    // its short address
    const q = await b.newPage(); await q.goto(s.url + 'speed/', { waitUntil: 'load' }); for (let i = 0; i < 100 && !q.url().endsWith('/?measure'); i++) await wait(100); await wait(1500); assert.ok(q.url().endsWith('/?measure'), q.url()); await has(q, '.speed', 120e3); await q.close(); await p.bringToFront(); await idle(p); return p;
  },
});
