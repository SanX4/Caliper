// Pictures of the real app in both languages and both themes.
//   node scripts/ui-shots.mjs [en|fa] [folder] [debug]
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { launch, root, sleep } from './ui-drive.mjs';

const lang = process.argv[2] ?? 'en';
const out = resolve(process.argv[3] ?? join(root, '.cache/shots'));
mkdirSync(out, { recursive: true });
const samples = JSON.parse(readFileSync(join(root, 'scripts/ui-samples.json'), 'utf8'))[lang];

const app = await launch({ name: `shots-${lang}`, port: lang === 'en' ? 9341 : 9342, profile: process.argv[4] ?? 'release' });
try {
  const window = (name) =>
    console.log(name, execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(root, 'scripts/capture-window.ps1'),
      '-ProcessId', String(app.pid), '-File', join(out, `${lang}-${name}.png`)], { encoding: 'utf8' }).trim());
  await app.rpc('set_settings', { language: lang, calendar: lang === 'fa' ? 'jalali' : 'gregorian', week_start: lang === 'fa' ? 6 : 1, theme: 'light' });
  await app.rpc('manage_projects', { create: samples.projects.map((title) => ({ title })) });
  const { tasks } = await app.rpc('add_tasks', { tasks: samples.tasks.map(({ done, ...t }) => t) });
  await app.rpc('update_tasks', { tasks: samples.tasks.flatMap((t, i) => (t.done ? [{ id: tasks[i].id, done: true }] : [])) });
  for (const [i, t] of samples.tasks.entries()) if (t.done) await app.rpc('timer', { action: 'log', task: tasks[i].id, minutes: t.estimate_min });
  const first = await app.rpc('get_task', { id: tasks[0].id });
  await app.rpc('update_tasks', { tasks: [{ id: first.subtasks[0].id, done: true }] });
  await app.rpc('timer', { action: 'log', task: tasks[2].id, minutes: 17 });
  await app.rpc('timer', { action: 'start', task: tasks[2].id });
  // The pages were set up before the language was; show it as a user would see it.
  await app.send('Page.reload');
  await app.wait(`document.querySelectorAll('[data-id]').length > 6`);
  await sleep(4500);

  for (const theme of ['light', 'dark']) {
    await app.rpc('set_settings', { theme });
    await app.send('Page.reload');
    await app.wait(`document.documentElement.dataset.theme === '${theme}' && document.querySelectorAll('[data-id]').length > 6`);
    await sleep(400);
    window(`${theme}-today`);
    await app.click(`[data-id="${tasks[0].id}"] .title`);
    await app.wait(`document.querySelector('.details .items')`);
    await sleep(300);
    window(`${theme}-details`);
    await app.key('Escape');
    if (theme === 'light') {
      await app.key('KeyN');
      await app.type(samples.typed);
      await app.wait(`document.querySelector('.mirror mark')`);
      await sleep(250);
      window(`${theme}-typing`);
      await app.js(`(() => { const i = document.querySelector('.add input'); i.value = ''; i.dispatchEvent(new Event('input')); })()`);
      await app.key('Escape');
      await sleep(250);
    } else {
      await app.key('KeyK', 2);
      await sleep(300);
      window(`${theme}-palette`);
      await app.key('Escape');
    }
  }
  console.log(app.problems.length ? app.problems : 'no errors in the console');
} finally {
  await app.close();
}
