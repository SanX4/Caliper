// The pictures for the README, of the real app with made-up tasks, and the frames
// of its moving preview.
//   node scripts/docs-images.mjs [en|fa] [profile]     to docs/images
//   node scripts/docs-images.mjs film [profile]        to .cache/film, see docs-film.py
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cliExe, envName } from './product.mjs';
import { launch, root, sleep } from './ui-drive.mjs';

const what = process.argv[2] ?? 'en';
const lang = what === 'fa' ? 'fa' : 'en';
const profile = process.argv[3] ?? 'release';
const s = JSON.parse(readFileSync(join(root, 'scripts/ui-samples.json'), 'utf8'))[lang];
const out = join(root, 'docs/images');
mkdirSync(out, { recursive: true });

// A made-up home, so that the pictures say nothing about this computer.
const home = join(root, `.cache/docs-home-${what}`);
rmSync(home, { recursive: true, force: true });
for (const d of ['.claude', '.cursor', '.codex', 'AppData/Roaming/Claude', 'AppData/Local']) mkdirSync(join(home, d), { recursive: true });
for (const f of ['.claude.json', '.cursor/mcp.json']) writeFileSync(join(home, f), '{}');
const more = { USERPROFILE: home, APPDATA: join(home, 'AppData/Roaming'), LOCALAPPDATA: join(home, 'AppData/Local') };

const app = await launch({ name: `docs-${what}`, port: { en: 9361, fa: 9362, film: 9363 }[what], profile, more });
const day = (n) => { const d = new Date(Date.now() + n * 864e5); return new Date(d - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10); };
const open = async (view) => { await app.js(`document.querySelectorAll('nav .lists .link')[${view}].click()`); await sleep(800); };
// What an AI app sends, through the program that it starts.
const asAi = async (tool, args) => {
  const mcp = spawn(join(root, 'target', profile, cliExe), ['mcp'], { env: { ...process.env, ...more, [envName('DATA_DIR')]: app.data, [envName('TEST_WINDOW')]: '1' }, stdio: ['pipe', 'pipe', 'inherit'] });
  const say = (m) => mcp.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...m })}\n`);
  const answered = new Promise((ok) => { let text = ''; mcp.stdout.on('data', (d) => { text += d; if (/"id":2\b/.test(text)) ok(text); }); });
  say({ id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'your-assistant', title: 'Your assistant', version: '1' } } });
  say({ method: 'notifications/initialized' });
  say({ id: 2, method: 'tools/call', params: { name: tool, arguments: args } });
  await answered;
  mcp.stdin.end();
};
const VIEW = { today: 0, inbox: 1, upcoming: 2, planner: 3, calendar: 4, boards: 5, habits: 6, notes: 7, stats: 8 };
const theme = async (name) => { await app.rpc('set_settings', { theme: name }); await app.send('Page.reload'); await app.wait(`document.documentElement.dataset.theme === '${name}' && document.querySelectorAll('[data-id]').length > 6`); await sleep(900); };
const window = (name) => console.log(name, execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(root, 'scripts/capture-window.ps1'),
  '-ProcessId', String(app.pid), '-File', join(out, `${name}.png`)], { encoding: 'utf8' }).trim());

try {
  await app.rpc('set_settings', { language: lang, calendar: lang === 'fa' ? 'jalali' : 'gregorian', week_start: lang === 'fa' ? 6 : 1, theme: 'dark' });
  await app.rpc('manage_projects', { create: s.projects.map((title, i) => ({ title, color: ['#29a1aa', '#c0873d'][i] })) });
  const { tasks } = await app.rpc('add_tasks', { tasks: s.tasks.map(({ done, ...t }) => t) });
  const id = tasks.map((t) => t.id);
  await app.rpc('add_tasks', { tasks: s.later.map(({ day: n, time, deadline, ...t }) => ({ ...t, due: time ? `${day(n)}T${time}` : day(n), ...(deadline ? { deadline: day(n + deadline) } : {}) })) });
  for (const [i, t] of s.tasks.entries()) if (t.done) {
    await app.rpc('update_tasks', { tasks: [{ id: id[i], done: true }] });
    await app.rpc('timer', { action: 'log', task: id[i], minutes: t.estimate_min });
  }
  const first = await app.rpc('get_task', { id: id[0] });
  await app.rpc('update_tasks', { tasks: [{ id: first.subtasks[0].id, done: true }] });
  // A few months of work and habits, the same in every run.
  const past = (await app.rpc('add_tasks', { tasks: s.past.map((title, i) => ({ title, project: s.projects[i % 2] })) })).tasks.map((x) => x.id);
  await app.rpc('update_tasks', { tasks: past.map((id) => ({ id, done: true })) });
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let n = 1; n < 150; n++) {
    const weekend = [0, 6].includes(new Date(Date.now() - n * 864e5).getDay());
    if (random() > (weekend ? 0.3 : 0.88)) continue;
    await app.rpc('timer', { action: 'log', task: past[Math.floor(random() * 3)], minutes: Math.round(30 + random() * 270), day: day(-n) });
  }
  await app.rpc('manage_habits', { create: s.habits });
  const log = [];
  for (const [i, h] of s.habits.entries()) for (let n = 0; n < 28; n++) if (random() > 0.15) log.push({ habit: h.title, day: day(-n), value: h.direction === 'avoid' ? Math.floor(random() * 4) : Math.max(1, Math.round(h.goal * (n && random() > 0.25 ? 1 : 0.6))) });
  await app.rpc('manage_habits', { log });
  await app.rpc('manage_notes', { create: s.notes.map((content, i) => ({ content, pinned: i === 0 })) });
  const [work, names] = Object.entries(s.boards)[0];
  const doing = s.doing;
  await app.rpc('manage_tags', { create: [{ title: doing }] });
  await app.rpc('manage_boards', { create: [{ title: work, cols: 3, panels: [{ title: names[0], without_tags: [doing], status: 'open' }, { title: names[1], tags: [doing], status: 'open' }, { title: names[2], status: 'done' }] }] });
  await app.rpc('update_tasks', { tasks: [{ id: id[2], add_tags: [doing] }, { id: id[3], add_tags: [doing] }] });
  await app.rpc('timer', { action: 'log', task: id[2], minutes: 17 });
  await app.rpc('timer', { action: 'start', task: id[2] });
  await app.send('Page.reload');
  await app.wait(`document.querySelectorAll('[data-id]').length > 6`);
  await sleep(4000);

  if (what === 'film') {
    await (await import('./docs-film.mjs')).film({ app, id, VIEW, s, asAi });
  } else if (what === 'fa') {
    await app.click(`[data-id="${id[0]}"] .title`);
    await app.wait(`document.querySelector('.details .items')`);
    await sleep(700);
    window('persian');
  } else {
    await app.click(`[data-id="${id[0]}"] .title`);
    await app.wait(`document.querySelector('.details .items')`);
    await sleep(700);
    window('today');
    await app.key('Escape');
    await open(VIEW.planner);
    window('planner');
    await open(VIEW.calendar);
    await app.js(`(() => { const h = document.querySelector('.hours'); h.scrollTop = h.scrollHeight * 8 / 24; })()`);
    await sleep(500);
    window('calendar');
    await open(VIEW.boards);
    window('boards');
    await open(VIEW.habits);
    window('habits');
    await open(VIEW.stats);
    window('history');
    await app.js(`document.querySelector('nav .connect').click()`);
    await sleep(800);
    for (let i = 0; i < 2; i++) { await app.js(`document.querySelector('.page .button.primary').click()`); await sleep(500); }
    await sleep(4500);
    window('connect');
    await open(VIEW.today);
    await theme('light');
    await app.key('KeyN');
    await app.type(s.typed);
    await app.wait(`document.querySelector('.mirror mark')`);
    await sleep(500);
    window('quick-add');
    await app.js(`(() => { const i = document.querySelector('.add input'); i.value = ''; i.dispatchEvent(new Event('input')); })()`);
    await app.key('Escape');
    await sleep(500);
    await asAi('add_tasks', { tasks: [{ title: 'Book the train to Hamburg', due: 'tomorrow 09:00', estimate_min: 15 }] });
    await sleep(900);
    window('light');
  }
  console.log(app.problems.length ? app.problems : 'no errors in the console');
} finally {
  await app.close();
}
