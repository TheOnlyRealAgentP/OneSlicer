// A browser that a test starts has a home of its own. What it puts there, like an installed page in the menu of programs and on the desktop, is gone with
// the test's folder. And whoever uses this fails at the end when something new is in the real menu after all.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const real = os.userInfo().homedir, PLACES = ['.local/share/applications', 'Desktop'];
/// what is in the menu and on the desktop of the person at this computer
export const menu = () => PLACES.flatMap(d => { try { return fs.readdirSync(path.join(real, d)).filter(f => f.endsWith('.desktop')).map(f => path.join(real, d, f)); } catch { return []; } });
let before = null;
/// The surroundings for a browser: `dir` is a folder of the test; without one there is a new one that goes when the test ends.
export function home(dir) {
  if (!dir) { dir = fs.mkdtempSync(path.join(os.tmpdir(), 'home-')); const d = dir; process.on('exit', () => fs.rmSync(d, { recursive: true, force: true })); }
  if (!before) {
    before = new Set(menu());
    process.on('exit', () => { const more = menu().filter(f => !before.has(f)); if (more.length) { console.log(`FAIL a test has put something into the menu or on the desktop of this computer:\n  ${more.join('\n  ')}`); process.exitCode = 1; } });
  }
  const h = path.join(path.resolve(dir), 'home'), at = { XDG_DATA_HOME: '.local/share', XDG_CONFIG_HOME: '.config', XDG_CACHE_HOME: '.cache', XDG_STATE_HOME: '.local/state', XDG_DESKTOP_DIR: 'Desktop' }, env = { ...process.env, HOME: h };
  for (const [k, d] of Object.entries(at)) { env[k] = path.join(h, d); fs.mkdirSync(env[k], { recursive: true }); }
  fs.writeFileSync(path.join(env.XDG_CONFIG_HOME, 'user-dirs.dirs'), 'XDG_DESKTOP_DIR="$HOME/Desktop"\nXDG_DOWNLOAD_DIR="$HOME/Downloads"\n');
  // Without the session's bus Chrome stays in the group that this test runs in. Otherwise systemd gives it one of its own: then no limit on
  // memory holds for it, and it goes on when the test is stopped.
  return { ...env, DBUS_SESSION_BUS_ADDRESS: 'disabled:' };
}
