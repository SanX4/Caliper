// Backups, the original app's data, starting with Windows, and the widget.
//   node scripts/ui-check-data.mjs [debug]
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cliExe, id } from './product.mjs';
import { launch, root, sleep } from './ui-drive.mjs';

// A home folder with the settings of all the AI apps.
const profile = process.argv[2] ?? 'release';
const home = join(root, '.cache/ui-check-data-home');
const more = { USERPROFILE: home, APPDATA: join(home, 'AppData/Roaming'), LOCALAPPDATA: join(home, 'AppData/Local') };
rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
// WebView2 needs the first one.
for (const dir of ['AppData/Local', 'AppData/Roaming/Claude', '.cursor', '.codex']) mkdirSync(join(home, dir), { recursive: true });
const other = { command: 'other.exe', env: { KEY: 'value' } };
const json = ['.claude.json', '.cursor/mcp.json', 'AppData/Roaming/Claude/claude_desktop_config.json'];
const settings = (servers) => ({ first: 1, mcpServers: servers, last: [2] });
for (const f of json) writeFileSync(join(home, f), JSON.stringify(settings({ a: other, [id]: { command: 'old.exe' }, z: other })));
const toml = (command) => `model = "x"\n\n[mcp_servers.${id}]\ncommand = '${command}'\nargs = ["mcp"]\n\n[mcp_servers.z]\ncommand = 'other.exe'\n`;
writeFileSync(join(home, '.codex/config.toml'), toml('old.exe'));

let app = await launch({ name: 'ui-check-data', port: 9355, profile, more });
const failed = [];
const check = (name, ok, more = '') => {
  console.log(ok ? '  ok ' : 'FAIL ', name, ok ? '' : more);
  if (!ok) failed.push(name);
};
const until = async (name, test, tries = 60) => {
  for (let i = 0; i < tries; i++) {
    if (await test()) return check(name, true);
    await sleep(50);
  }
  check(name, false);
};
const shots = join(root, '.cache/shots');
mkdirSync(shots, { recursive: true });
const shot = (name) => app.shot(join(shots, `data-${name}.png`));
const press = (label, where = 'main') => app.wait(`(() => { const b = [...document.querySelectorAll('${where} button')].find((e) => e.textContent.trim() === '${label}'); b?.click(); return !!b; })()`, label);
const titles = async () => (await app.rpc('search_tasks', { status: 'all', limit: 200 })).tasks.map((x) => x.title).sort();
const has = (text) => app.js(`document.body.innerText.includes(${JSON.stringify(text)})`);
const widget = (...args) =>
  JSON.parse(execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(root, 'scripts/widget.ps1'), '-ProcessId', String(app.pid), ...args], { encoding: 'utf8' }));

try {
  await app.rpc('set_settings', { language: 'en', calendar: 'gregorian', theme: 'dark', week_start: 1 });
  await app.send('Page.reload');
  await sleep(500);
  app.problems.length = 0;
  await app.rpc('add_tasks', { tasks: [{ title: 'Write the report', due: 'today', estimate_min: 90 }] });
  await app.wait(`document.querySelector('nav .settings')`);
  await app.click('nav .settings');

  // Starting with Windows. While testing, under a key of its own.
  const box = `[...document.querySelectorAll('.page label')].find((e) => e.textContent.includes('Start with Windows')).querySelector('input')`;
  check('it does not start with Windows by itself', !(await app.js(`${box}.checked`)));
  await app.js(`${box}.click()`);
  await until('that can be switched on', async () => (await app.rpc('autostart')).on);
  await app.js(`${box}.click()`);
  await until('and off again', async () => !(await app.rpc('autostart')).on);

  // Backups
  await until('there is no backup at first', () => has('No backup yet'));
  await press('Back up now');
  await until('one can be made', () => has('Last backup: Today'));
  await app.rpc('add_tasks', { tasks: [{ title: 'Afterwards' }] });
  await app.rpc('set_settings', { theme: 'light' });
  await app.js(`document.querySelector('details').open = true`);
  await sleep(200);
  await shot('backups');
  await press('Restore');
  await app.wait(`document.querySelector('dialog[open]')`);
  await shot('restore');
  await press('Restore', 'dialog');
  await until('it brings the tasks back', async () => (await titles()).join() === 'Write the report');
  await until('and the settings, on the screen too', () => app.js(`document.documentElement.dataset.theme === 'dark'`));
  await until('what was there before is a backup too', async () => (await app.rpc('list_backups')).backups[0].kind === 'restore');
  check('the copies are files next to the data', readdirSync(join(app.data, 'backups')).length === 2);
  check('an AI cannot reach them', ['list_backups', 'restore_backup', 'empty_trash', 'import_file', 'choose_backup'].every((m) => {
    try {
      app.call(m);
    } catch {
      return true;
    }
  }));

  // The original's backup
  const file = join(app.data, 'original.json');
  copyFileSync(join(root, 'crates/core/tests/fixtures/original-backup.json'), file);
  const done = await app.rpc('import_file', { path: file });
  check('the original\'s backup comes in', done.added.tasks === 8 && (await titles()).includes('New header'), JSON.stringify(done));
  await until('its projects are in the sidebar', () => app.js(`document.querySelector('nav').innerText.includes('Garden')`));
  await app.rpc('undo');
  await until('and it can be undone', async () => (await titles()).join() === 'Write the report');

  // Connecting an AI: only the entry of this app changes.
  await app.js(`[...document.querySelectorAll('nav button, nav a')].find((e) => e.textContent.includes('Connect an AI')).click()`);
  const buttons = `[...document.querySelectorAll('.page .button.primary')]`;
  await app.wait(`${buttons}.length === 4`, 'four apps to connect');
  for (let left = 3; left >= 0; left--) {
    await app.js(`${buttons}[0].click()`);
    await app.wait(`${buttons}.length === ${left}`);
  }
  await shot('connect');
  const command = join(root, 'target', profile, cliExe);
  const read = (f) => readFileSync(join(home, f), 'utf8');
  const wanted = JSON.stringify(settings({ a: other, [id]: { command, args: ['mcp'] }, z: other }));
  for (const f of json) check(`Connect changes its entry in ${f}, and no other`, JSON.stringify(JSON.parse(read(f))) === wanted, read(f));
  check('and in the settings of Codex', read('.codex/config.toml') === toml(command), read('.codex/config.toml'));

  // The widget
  await app.rpc('set_settings', { widget: true });
  await sleep(300);
  check('the widget keeps away while the window is there', !widget().shown);
  widget('-Minimize');
  const place = widget('-Shot', join(shots, 'widget-dark.png'));
  check('it comes when the window is minimized', place.shown);
  if (place.shown) {
    widget('-Click', '0.94');
    await until('its button starts the timer', async () => (await app.rpc('timer', { action: 'status' })).running);
    await sleep(300);
    widget('-Shot', join(shots, 'widget-running.png'));
    await app.rpc('set_settings', { language: 'fa', theme: 'light' });
    await app.rpc('add_tasks', { tasks: [{ title: '\u062e\u0631\u06cc\u062f \u06a9\u062a\u0627\u0628', due: 'today' }] });
    await app.rpc('timer', { action: 'start', task: (await app.rpc('search_tasks', { query: '\u06a9\u062a\u0627\u0628' })).tasks[0].id });
    await sleep(400);
    widget('-Shot', join(shots, 'widget-fa.png'));
    widget('-Click', '0.94');
    await until('in Persian the tick is on the right', async () => (await app.rpc('search_tasks', { query: '\u06a9\u062a\u0627\u0628', status: 'done' })).tasks.length === 1);
  }
  check('no errors in the console', !app.problems.length, app.problems.join('\n').slice(0, 900));
  // The window
  const again = async () => {
    await app.close();
    app = await launch({ name: 'ui-check-data', port: 9355, profile, more, keep: true });
  };
  const size = () => app.js(`Math.round(innerWidth * devicePixelRatio) + ' ' + Math.round(innerHeight * devicePixelRatio)`);
  await again();
  const first = await size();
  widget('-Width', '1111', '-Height', '777');
  const chosen = await size();
  widget('-Close');
  await again();
  check('the window comes back in the size it had', chosen !== first && (await size()) === chosen, `${first}, ${chosen}, ${await size()}`);
} catch (e) {
  await shot('failed').catch(() => {});
  check('ran to the end', false, e.message);
} finally {
  await app.close();
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exitCode = failed.length ? 1 : 0;
