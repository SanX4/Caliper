// Installs, updates and uninstalls for real: in a folder inside the project,
// under another name and on throwaway data. Given an older version, it installs
// that first and then updates it.
//   node scripts/installer-check.mjs [folder with programs of an older version]
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { createInterface } from 'node:readline';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { appExe, cliExe, database, envName, id, name as product } from './product.mjs';

const root = resolve(import.meta.dirname, '..');
const work = join(root, '.cache', 'installer-check');
const [app, data, temp] = ['app folder', 'data', 'temp'].map((x) => join(work, x));
const NAME = 'Installer Check';
const GUID = 'E1D0B7A4-53C6-4F0E-8A19-7B6C2D94F5AA';
const UNINSTALL = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall';
const KEY = `${UNINSTALL}\\{${GUID}}_is1`;
// Where the setups up to 0.2.0 were listed.
const FORMER = `${UNINSTALL}\\${NAME}`;
const RUN = `HKCU\\Software\\${id}-test`;
const old = process.argv[2] ? resolve(process.argv[2]) : join(root, '.cache/dist');
const env = { ...process.env, [envName('DATA_DIR')]: data, [envName('TEST_WINDOW')]: '1', TEMP: temp, TMP: temp };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const failed = [];
const check = (name, ok, more = '') => {
  console.log(ok ? '  ok ' : 'FAIL ', name, ok ? '' : more);
  if (!ok) failed.push(name);
};
const until = async (name, test) => {
  for (let i = 0; i < 100; i++) {
    if (await test()) return check(name, true);
    await sleep(100);
  }
  check(name, false, existsSync(app) ? readdirSync(app).join() : '');
};
const SILENT = ['/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'];
const run = (file, args) => spawnSync(file, args, { env, timeout: 60000 }).status;
const install = (file, to = app) => run(file, [...SILENT, `/DIR=${to}`]);
const uninstall = (...more) => run(join(app, 'unins000.exe'), [...SILENT, ...more]);
const read = (key, value) => {
  const r = spawnSync('reg', ['query', key, '/v', value], { encoding: 'utf8' });
  return r.status ? null : r.stdout.split('REG_SZ')[1]?.trim();
};
const registry = (value) => read(KEY, value);
// Only programs out of the folder of this check.
const running = () =>
  JSON.parse(execFileSync('powershell', ['-NoProfile', '-Command', `ConvertTo-Json -Compress -InputObject @(Get-Process | Where-Object { $_.Path -like '${app}\\*' } | ForEach-Object { @{ pid = $_.Id; path = $_.Path } })`], { encoding: 'utf8' }) || '[]');
const apps = () => running().filter((p) => p.path.toLowerCase().includes(appExe));
const stopAll = () => running().forEach((p) => process.kill(p.pid));

// An AI app: runs the command line program as an MCP server.
function connect() {
  const server = spawn(join(app, cliExe), ['mcp'], { env, stdio: ['pipe', 'pipe', 'inherit'] });
  const waiting = new Map();
  const told = [];
  createInterface({ input: server.stdout }).on('line', (line) => {
    const m = JSON.parse(line);
    if (m.id) waiting.get(m.id)?.(m);
    else told.push(m.method);
  });
  let last = 0;
  const send = (method, params = {}) =>
    new Promise((ok, no) => {
      waiting.set(++last, ok);
      setTimeout(() => no(new Error(`no answer to ${method}`)), 20000).unref();
      server.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: last, method, params }) + '\n');
    });
  const tool = async (name, args = {}) => {
    const { result, error } = await send('tools/call', { name, arguments: args });
    if (!result || result.isError) throw new Error(`${name}: ${JSON.stringify(error ?? result)}`);
    return JSON.parse(result.content[0].text);
  };
  const hello = () => send('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'check', version: '1' } });
  return { server, told, send, tool, hello };
}
/** All that is in the database, and how it is laid out. `runtime` changes by itself, and
 * SQLite writes statistics about the indexes when the app closes. */
const contents = () => {
  const db = new DatabaseSync(join(data, database), { readOnly: true });
  const tables = db.prepare("SELECT name, sql FROM sqlite_schema WHERE type = 'table' AND name <> 'runtime' AND name NOT LIKE 'sqlite_stat%' ORDER BY name").all();
  const version = db.prepare('PRAGMA user_version').get().user_version;
  const all = tables.map(({ name, sql }) => ({ name, sql, columns: db.prepare(`PRAGMA table_info("${name}")`).all().map((c) => c.name), rows: db.prepare(`SELECT * FROM "${name}"`).all() }));
  db.close();
  return { version, tables: all };
};
/** The tables that lost or changed something. A newer version may lay out the
 * database anew and add to it, but what was there has to be there still. */
const changed = (before, after) => {
  if (before.version === after.version) return JSON.stringify(before) === JSON.stringify(after) ? [] : ['the same layout, other data'];
  return before.tables.filter((was) => {
    const is = after.tables.find((t) => t.name === was.name);
    const rows = (t) => JSON.stringify(t.rows.map((row) => was.columns.map((c) => row[c])));
    return !is || was.columns.some((c) => !is.columns.includes(c)) || rows(is) !== rows(was);
  }).map((t) => t.name);
};
/** As `pipe_name` in crates/protocol. */
function pipeName(dir) {
  const sid = /S-1-[\d-]+/.exec(spawnSync(`${process.env.SystemRoot}/System32/whoami.exe`, ['/user'], { encoding: 'utf8' }).stdout)[0];
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(dir.toLowerCase())) hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  return `\\\\.\\pipe\\${id}-${sid}-${hash.toString(16).padStart(16, '0')}`;
}
const titles = async (ai) => (await ai.tool('search_tasks', { limit: 50 })).tasks.map((t) => t.title).sort().join();

stopAll();
rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
for (const dir of [data, temp]) mkdirSync(dir, { recursive: true });
let ai;
try {
  // Two installers. The programs of the second one are newer by their date.
  const next = join(work, 'next');
  cpSync(join(root, '.cache/dist'), next, { recursive: true });
  const later = new Date(Date.now() + 3600e3);
  for (const f of [appExe, cliExe]) utimesSync(join(next, f), later, later);
  const make = (source, out) => execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(root, 'installer/package.ps1'), '-SkipBuild', '-Name', NAME, '-Id', GUID, '-Programs', source, '-Out', out], { stdio: 'pipe' });
  const [first, second] = ['first.exe', 'second.exe'].map((f) => join(work, f));
  make(old, first);
  make(next, second);

  // An app that does not leave when it is asked.
  const refuses = createServer((c) => c.on('data', (d) => c.write(JSON.stringify({ id: JSON.parse(d).id, error: { code: 'forbidden', message: 'No.' } }) + '\n')));
  await new Promise((ok) => refuses.listen(pipeName(data), ok));
  // The answers come from this process, which must not be blocked meanwhile.
  const status = await new Promise((ok) => spawn(first, [...SILENT, `/DIR=${app}`], { env }).on('exit', ok));
  check('while an app cannot be closed, nothing is installed', status !== 0 && !existsSync(app) && registry('InstallLocation') === null, String(status));
  await new Promise((ok) => refuses.close(ok));

  check('it installs', install(first) === 0);
  check('the programs, the notices and the uninstaller are there', [appExe, cliExe, 'README.txt', 'LICENSE.txt', 'THIRD-PARTY-LICENSES.txt', 'unins000.exe'].every((f) => existsSync(join(app, f))), readdirSync(app).join());
  check('Windows knows about it', registry('InstallLocation') === `${app}\\` && registry('DisplayName') === NAME, registry('InstallLocation'));
  check('it does not start by itself', apps().length === 0);

  ai = connect();
  await ai.hello();
  await ai.tool('add_tasks', { tasks: [{ title: 'Kept' }] });
  const all = 'Kept';
  check('an AI opens the installed app', apps().length === 1 && (await titles(ai)) === all);

  const command = `"${join(app, appExe)}" --hidden`;
  spawnSync('reg', ['add', RUN, '/v', product, '/d', command, '/f']);
  await ai.tool('update_tasks', { tasks: [{ id: (await ai.tool('search_tasks', { limit: 1 })).tasks[0].id, notes: 'Some notes', estimate_min: 30, tags: ['work'] }] }).catch((e) => check('a task can be changed', false, e.message));
  const before = contents();
  const [{ pid }] = apps();
  check('an update while all is in use', install(second) === 0);
  check('the app was asked to leave', !apps().some((p) => p.pid === pid));
  check('the new programs are in place', statSync(join(app, cliExe)).mtimeMs > Date.now() + 1800e3);
  check('the same connection goes on', (await titles(ai)) === all);
  await sleep(300);
  // The old one stays and passes the messages on to the new one.
  check('with the new program behind it', running().filter((p) => p.path.toLowerCase().includes(cliExe)).length === 2, JSON.stringify(running()));
  check('and the AI is told to look at the tools again', ai.told.includes('notifications/tools/list_changed'), ai.told.join());
  check('the new app runs', apps().length === 1);
  const now = contents();
  const lost = changed(before, now);
  check(`on ${now.version === before.version ? 'exactly the same data' : `the same data, laid out anew (${before.version} to ${now.version})`}`, lost.length === 0, lost.join());
  check('and still starts with Windows', read(RUN, product) === command, read(RUN, product));
  ai.server.stdin.end();
  await sleep(700);
  check('closing the connection ends both', running().length === apps().length, JSON.stringify(running()));

  ai = connect();
  await ai.hello();
  uninstall();
  await until('uninstalling takes the folder away, also while in use', () => !existsSync(app));
  check('and the entries in Windows', registry('InstallLocation') === null && read(RUN, product) === null);
  check('the data stays', existsSync(join(data, database)));

  // A copy from a setup of before: its entry and its uninstaller give way.
  mkdirSync(app);
  writeFileSync(join(app, 'uninstall.exe'), '');
  spawnSync('reg', ['add', FORMER, '/v', 'InstallLocation', '/d', app, '/f']);
  check('installing again', install(second) === 0);
  check('takes over from a setup of before', read(FORMER, 'InstallLocation') === null && !existsSync(join(app, 'uninstall.exe')));
  const elsewhere = join(work, 'another folder');
  check('into another folder', install(second, elsewhere) === 0);
  await until('removes the copy in the first', () => !existsSync(app));
  check('and is listed once, there', registry('InstallLocation') === `${elsewhere}\\`, registry('InstallLocation'));
  check('and back', install(second) === 0);
  await until('which removes the copy there', () => !existsSync(elsewhere));
  ai = connect();
  await ai.hello();
  check('finds it', (await titles(ai)) === all);
  uninstall('/DELETEDATA');
  await until('uninstalling with the data', () => !existsSync(app));
  await until('leaves nothing', () => !existsSync(data));
} catch (e) {
  check('ran to the end', false, e.stack);
} finally {
  stopAll();
  for (const key of [KEY, FORMER, RUN]) spawnSync('reg', ['delete', key, '/f'], { stdio: 'ignore' });
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exit(failed.length ? 1 : 0);
