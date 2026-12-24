// Unzips the portable copy and checks that all it keeps stays in its folder, also
// after the folder has moved.
//   node scripts/portable-check.mjs     (needs target/dist/release from package.ps1)
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { envName, id } from './product.mjs';

const root = resolve(import.meta.dirname, '..');
const release = join(root, 'target/dist/release');
const zip = readdirSync(release).find((f) => f.endsWith('-portable.zip'));
const work = join(root, '.cache/portable check');
const env = { ...process.env, [envName('TEST_WINDOW')]: '1' };
delete env[envName('DATA_DIR')];
let failed = 0;
const check = (what, ok, more = '') => { console.log(`${ok ? '  ok ' : 'FAIL '} ${what} ${ok ? '' : more}`); if (!ok) failed++; };
const stamp = (dir) => (existsSync(dir) ? JSON.stringify(readdirSync(dir).sort().map((f) => [f, statSync(join(dir, f)).size])) : 'none');

rmSync(work, { recursive: true, force: true });
mkdirSync(work, { recursive: true });
execFileSync('powershell', ['-NoProfile', '-Command', `Expand-Archive -LiteralPath '${join(release, zip)}' -DestinationPath '${work}'`]);
const [folder] = readdirSync(work);
let dir = join(work, folder);
check('one folder with everything', ['caliper.exe', 'caliper-cli.exe', 'portable.txt', 'README.txt', 'LICENSE.txt', 'THIRD-PARTY-LICENSES.txt'].every((f) => existsSync(join(dir, f))));
const own = join(homedir(), `.${id}`);
const before = stamp(own);
const cli = (...args) => spawnSync(join(dir, `${id}-cli.exe`), args, { env, encoding: 'utf8', timeout: 20000 });
const quit = () => spawnSync(join(dir, `${id}.exe`), ['--quit'], { env, timeout: 20000 }).status;
try {
  const added = cli('add', 'Portable task');
  check('adds a task', added.status === 0, added.stderr);
  check('the data is in the folder', existsSync(join(dir, 'data')) && readdirSync(join(dir, 'data')).some((f) => f.endsWith('.db')), String(existsSync(join(dir, 'data')) && readdirSync(join(dir, 'data'))));
  check('quits', quit() === 0);
  const moved = join(work, 'moved elsewhere');
  await new Promise((r) => setTimeout(r, 500));
  renameSync(dir, moved);
  dir = moved;
  check('after moving the folder the task is there', cli('search', 'Portable').stdout.includes('Portable task'));
  check('quits again', quit() === 0);
  check('the data of an installed copy is not touched', stamp(own) === before);
} finally {
  quit();
}
await new Promise((r) => setTimeout(r, 500));
rmSync(work, { recursive: true, force: true });
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
