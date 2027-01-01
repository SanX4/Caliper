// Updates an installed and a portable copy for real, from releases that this
// script makes and serves itself: in a folder inside the project, under another
// name, with a key of its own and on throwaway data.
//   node scripts/update-check.mjs [folder with programs of an older version]
// Without that folder the "new" version has the same programs, so the app rightly
// says afterwards that it is still the old one.
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash, generateKeyPairSync, sign } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join, resolve } from 'node:path';
import { appExe, cliExe, envName, id, name as product } from './product.mjs';
import { attach, freePort, root, sleep } from './ui-drive.mjs';

const work = join(root, '.cache', 'update check');
const NAME = 'Update Check';
const GUID = 'C2B4F1D7-0E8A-4B6D-93A5-1F7C60E2D8B3';
const KEY = `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{${GUID}}_is1`;
const older = process.argv[2] && resolve(process.argv[2]);
const newest = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8')).version;
const version = older ? newest : '9.0.0';
const failed = [];
const check = (name, ok, more = '') => {
  console.log(ok ? '  ok ' : 'FAIL ', name, ok ? '' : more);
  if (!ok) failed.push(name);
};
const until = async (name, test, seconds = 20) => {
  let last;
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await sleep(150)) {
    last = await Promise.resolve().then(test).catch((e) => void (last = e.message));
    if (last) {
      check(name, true);
      return last;
    }
  }
  check(name, false, String(last));
};
const powershell = (command) => execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', command], { encoding: 'utf8' });
const running = (dir) => JSON.parse(powershell(`ConvertTo-Json -Compress -InputObject @(Get-Process | Where-Object { $_.Path -like '${dir}\\*' } | ForEach-Object { @{ pid = $_.Id; path = $_.Path } })`) || '[]');
const sha256 = (data) => createHash('sha256').update(data).digest('hex');

// What GitHub would have.
const { privateKey, publicKey } = generateKeyPairSync('rsa', { modulusLength: 3072 });
const modulus = Buffer.from(publicKey.export({ format: 'jwk' }).n, 'base64url');
/** For each copy releases of its own, as both are checked at the same time. */
const releases = { installed: new Map(), portable: new Map() };
const asked = [];
function release(name, more = {}) {
  const files = releases[name];
  const list = [...files].filter(([name]) => name.startsWith(product)).map(([name, data]) => `${sha256(data)}  ${name}\n`).join('');
  files.set('SHA256SUMS.txt', Buffer.from(list));
  files.set('SHA256SUMS.txt.sig', sign('sha256', Buffer.from(list), privateKey));
  for (const [file, change] of Object.entries(more)) files.set(file, change(files.get(file)));
}
const server = createServer((q, a) => {
  asked.push(q.url);
  const [, whose, ...rest] = q.url.split('/');
  const [url, name] = [`/${rest.join('/')}`, rest.at(-1)];
  // As GitHub does: the file is at another address, and comes in pieces.
  const place = name.startsWith('SHA') ? '/latest/download/' : `/download/v${name.split('-')[1]}/`;
  if (url === place + name) return a.writeHead(302, { location: `/${whose}/files/${name}` }).end();
  const data = url === `/files/${name}` && releases[whose]?.get(name);
  if (!data) return a.writeHead(404).end('Not Found');
  a.setHeader('content-length', data.length);
  a.write(data.subarray(0, data.length / 2));
  setTimeout(() => a.end(data.subarray(data.length / 2)), 150);
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));

/** Starts a copy as its user would, and drives its window. */
async function start(name, dir, data, ...args) {
  const port = await freePort();
  const env = {
    ...process.env, TEMP: join(work, 'temp'), TMP: join(work, 'temp'),
    [envName('TEST_WINDOW')]: '1', [envName('TEST_UPDATES')]: `http://127.0.0.1:${server.address().port}/${name}`,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
  };
  delete env[envName('DATA_DIR')];
  if (data) env[envName('DATA_DIR')] = data;
  spawn(join(dir, appExe), args, { env, stdio: 'ignore' });
  const drive = async () => {
    const page = await attach(port);
    page.rpc = (method, params = {}) => page.js(`window.__TAURI_INTERNALS__.invoke('rpc', ${JSON.stringify({ method, params })}).catch((e) => { throw new Error(${JSON.stringify(method)} + ': ' + (e.message ?? e)); })`);
    return page;
  };
  const quit = () => spawnSync(join(dir, appExe), ['--quit'], { env, timeout: 20000 }).status;
  return { drive, quit };
}
const step = async (page) => (await page.rpc('update_state')).step;

async function bad(name, dir, data) {
  const copy = await start(name, dir, data);
  const page = await copy.drive();
  const files = releases[name];
  await until(`${name}: without a release to be found it says so`, async () => (await page.rpc('update_state')).problem === 'away');
  const problem = async (what, more) => {
    release(name, more);
    await page.rpc('update_look');
    await until(`${name}: ${what}`, async () => {
      const s = await page.rpc('update_state');
      return s.step === 'none' && s.problem === { 'a list that others have signed': 'unsigned', 'a list without a signature': 'unsigned', 'a file that differs from the list': 'broken' }[what];
    });
  };
  const other = generateKeyPairSync('rsa', { modulusLength: 3072 }).privateKey;
  await problem('a list that others have signed', { 'SHA256SUMS.txt.sig': () => sign('sha256', files.get('SHA256SUMS.txt'), other) });
  await problem('a list without a signature', { 'SHA256SUMS.txt.sig': () => undefined });
  const mine = [...files.keys()].filter((n) => n.startsWith(product));
  const whole = mine.map((n) => files.get(n));
  await problem('a file that differs from the list', Object.fromEntries(mine.map((n) => [n, (d) => Buffer.concat([d.subarray(0, -1), Buffer.from('x')])])));
  mine.forEach((n, i) => files.set(n, whole[i]));
  check(`${name}: nothing of it stays`, !existsSync(join(data ?? join(dir, 'data'), 'update')));
  release(name);
  page.detach();
  return copy;
}

/** From looking to the new version, with a task at hand. */
async function update(name, dir, data) {
  const before = statSync(join(dir, cliExe)).mtimeMs;
  const copy = await bad(name, dir, data);
  const page = await copy.drive();
  // Each in another language, for the pictures.
  await page.rpc('set_settings', name === 'portable' ? { language: 'fa', calendar: 'jalali', theme: 'dark' } : { language: 'en', theme: 'light' });
  await page.send('Page.reload');
  await page.wait(`document.querySelector('.link.settings')`);
  const { tasks: [task] } = await page.rpc('add_tasks', { tasks: [{ title: 'At hand' }] });
  await page.rpc('timer', { action: 'start', task: task.id });
  await page.js(`document.querySelector('.link.settings').click()`);
  await page.wait(`document.querySelector('button.look')`, 'the button that looks');
  await page.js(`document.querySelector('button.look').scrollIntoView({ block: 'center', behavior: 'instant' })`);
  await page.click('button.look');
  if (!(await until(`${name}: it comes, and waits`, async () => (await step(page)) === 'ready'))) throw new Error(JSON.stringify(await page.rpc('update_state')));
  await until(`${name}: the sidebar says so`, () => page.js(`document.querySelector('.new-version')?.textContent.includes('${version}')`));
  mkdirSync(join(root, '.cache/shots'), { recursive: true });
  await page.shot(join(root, `.cache/shots/update-${name}.png`));
  const [was] = running(dir).filter((p) => p.path.endsWith(`\\${appExe}`));
  await page.click('button.install');
  page.detach();
  await until(`${name}: the app starts again by itself`, () => running(dir).some((p) => p.path.endsWith(`\\${appExe}`) && p.pid !== was.pid) && statSync(join(dir, cliExe)).mtimeMs > before + 1000);
  const again = await copy.drive();
  const state = await again.rpc('update_state');
  await until(`${name}: ${older ? 'it is the new one' : 'it knows that it is still the old one'}`, async () => {
    const s = await again.rpc('update_state');
    return older ? s.step === 'none' && !s.problem && !existsSync(join(data ?? join(dir, 'data'), 'update')) : s.problem === 'failed';
  });
  if (!older) {
    // What waits is not lost to a bad day, and gives way to a newer one.
    const files = releases[name];
    const mine = [...files].filter(([n]) => n.startsWith(product));
    files.delete('SHA256SUMS.txt');
    await again.rpc('update_look');
    await sleep(1500);
    check(`${name}: a look that finds nothing takes nothing away`, (await again.rpc('update_state')).version === version);
    mine.forEach(([n, d]) => files.delete(n) && files.set(n.replace(version, '9.0.1'), d));
    release(name);
    await again.rpc('update_look');
    await until(`${name}: after one that failed the next one is found`, async () => {
      const s = await again.rpc('update_state');
      return s.step === 'ready' && s.version === '9.0.1' && !s.problem;
    });
    [...files.keys()].filter((n) => n.startsWith(product)).forEach((n) => files.delete(n));
    mine.forEach(([n, d]) => files.set(n, d));
    release(name);
  }
  const timer = await again.rpc('timer');
  check(`${name}: with the same task at hand`, timer.running && timer.title === 'At hand', JSON.stringify([timer, state]));
  check(`${name}: no old files are left`, readdirSync(dir).every((f) => !/\.(old|new)/.test(f)), readdirSync(dir).join());
  again.detach();
  check(`${name}: it quits`, copy.quit() === 0);
  return copy;
}

/** With Windows: what has come before goes in place, once. */
async function quietly(name, dir, data) {
  await sleep(500);
  // As if nothing of this had been yet.
  const place = data ?? join(dir, 'data');
  rmSync(place, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
  mkdirSync(place);
  writeFileSync(join(place, 'release-key.bin'), modulus);
  const age = () => {
    const past = new Date(Date.now() - 86400e3);
    for (const f of [appExe, cliExe]) utimesSync(join(dir, f), past, past);
  };
  for (const f of [appExe, cliExe]) cpSync(join(work, 'old', f), join(dir, f));
  age();
  const fresh = () => statSync(join(dir, cliExe)).mtimeMs > Date.now() - 80000e3;
  const alive = () => running(dir).some((p) => p.path.endsWith(`\\${appExe}`));
  const copy = await start(name, dir, data, '--hidden');
  await until(`${name}: it comes without being asked for`, () => existsSync(join(place, 'update', 'SHA256SUMS.txt')));
  await sleep(1000);
  check(`${name}: and stays out of the way`, !fresh() && alive());
  copy.quit();
  await sleep(500);
  await start(name, dir, data, '--hidden');
  await until(`${name}: when Windows starts it goes in place`, () => fresh() && !existsSync(join(dir, `${appExe}.new`)));
  await sleep(2500);
  check(`${name}: and the app runs`, alive());
  copy.quit();
  if (older) return;
  await sleep(500);
  age();
  await start(name, dir, data, '--hidden');
  await sleep(5000);
  check(`${name}: one that did not work is not tried again by itself`, !fresh() && alive());
  copy.quit();
}

const stopAll = () => running(work).forEach((p) => { try { process.kill(p.pid); } catch {} });
stopAll();
rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
for (const dir of ['temp', 'installed data', 'portable/data', 'old', 'new']) mkdirSync(join(work, dir), { recursive: true });
const installed = join(work, 'app folder');
const portable = join(work, 'portable');
const data = join(work, 'installed data');
try {
  const now = join(root, '.cache/dist');
  const programs = [appExe, cliExe];
  for (const f of programs) {
    cpSync(join(older ?? now, f), join(work, 'old', f));
    cpSync(join(now, f), join(work, 'new', f));
    const past = new Date(Date.now() - 86400e3);
    utimesSync(join(work, 'old', f), past, past);
  }
  const make = (from, to) => new Promise((ok, no) => spawn('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(root, 'installer/package.ps1'), '-SkipBuild', '-Name', NAME, '-Id', GUID, '-Programs', join(work, from), '-Out', join(work, to)], { stdio: 'ignore' }).on('exit', (code) => (code ? no(new Error('no setup')) : ok())));
  await make('old', 'old.exe');
  await make('new', 'new.exe');
  const inside = join(work, 'zip', `${product}-${version}`);
  mkdirSync(inside, { recursive: true });
  for (const f of programs) cpSync(join(work, 'new', f), join(inside, f));
  for (const [f, text] of [['portable.txt', 'new'], ['README.txt', 'new']]) writeFileSync(join(inside, f), text);
  powershell(`Compress-Archive -LiteralPath '${inside}' -DestinationPath '${join(work, 'new.zip')}'`);
  for (const [name, files] of Object.entries(releases)) {
    files.set(`${product}-${version}-windows-x64-setup.exe`, readFileSync(join(work, 'new.exe')));
    files.set(`${product}-${version}-windows-x64-portable.zip`, readFileSync(join(work, 'new.zip')));
  }

  // The two copies.
  const env = { ...process.env, [envName('DATA_DIR')]: data, [envName('TEST_WINDOW')]: '1' };
  check('the older version is installed', spawnSync(join(work, 'old.exe'), ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', `/DIR=${installed}`], { env }).status === 0);
  for (const f of programs) cpSync(join(work, 'old', f), join(portable, f), { preserveTimestamps: true });
  writeFileSync(join(portable, 'portable.txt'), 'mine');
  writeFileSync(join(portable, 'my notes.txt'), 'mine');
  for (const f of programs) {
    const past = new Date(Date.now() - 86400e3);
    utimesSync(join(installed, f), past, past);
    utimesSync(join(portable, f), past, past);
  }
  for (const dir of [data, join(portable, 'data')]) writeFileSync(join(dir, 'release-key.bin'), modulus);

  await Promise.all([
    update('installed', installed, data).then(() => quietly('installed', installed, data)),
    update('portable', portable).then(() => quietly('portable', portable)),
  ]);
  check('portable: files of others are left alone', ['portable.txt', 'my notes.txt'].every((f) => readFileSync(join(portable, f), 'utf8') === 'mine') && readFileSync(join(portable, 'README.txt'), 'utf8') === 'new');
  check('nothing else was asked for', asked.every((u) => /^\/\w+\/(latest|download|files)\//.test(u)), asked.join());
} catch (e) {
  check('ran to the end', false, e.stack);
} finally {
  stopAll();
  await sleep(500);
  spawnSync(join(installed, 'unins000.exe'), ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/DELETEDATA'], { env: { ...process.env, [envName('DATA_DIR')]: data, [envName('TEST_WINDOW')]: '1' } });
  check('it is uninstalled', spawnSync('reg', ['query', KEY], { stdio: 'ignore' }).status !== 0);
  server.close();
  server.closeAllConnections();
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exit(failed.length ? 1 : 0);
