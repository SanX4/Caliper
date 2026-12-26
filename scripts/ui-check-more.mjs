// Reminders, focus sessions, settings, and repeats and links in the details.
//   node scripts/ui-check-more.mjs [debug]
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { launch, root, sleep } from './ui-drive.mjs';

const app = await launch({ name: 'ui-check-more', profile: process.argv[2] ?? 'release' });
const failed = [];
const check = (name, ok, more = '') => {
  console.log(ok ? '  ok ' : 'FAIL ', name, ok ? '' : more);
  if (!ok) failed.push(name);
};
const until = async (name, test, tries = 40) => {
  for (let i = 0; i < tries; i++) {
    if (await test()) return check(name, true);
    await sleep(50);
  }
  check(name, false);
};
const settings = () => app.rpc('get_settings');
const focus = () => app.rpc('focus', { action: 'status' });
const task = (id) => app.rpc('get_task', { id });
const press = (label) => app.wait(`(() => { const b = [...document.querySelectorAll('main button')].find((e) => e.getAttribute('aria-label') === '${label}' || e.textContent.trim() === '${label}'); b?.click(); return !!b; })()`, label);
const text = (selector) => app.js(`document.querySelector('${selector}')?.textContent.trim()`);
const choose = async (label) => {
  await app.wait(`document.querySelector('.panel:popover-open .item')`);
  await app.js(`[...document.querySelectorAll('.panel:popover-open .item')].find((e) => e.textContent.trim().startsWith('${label}')).click()`);
  await sleep(150);
};
const told = () => {
  const file = join(root, '.cache/ui-check-more/notified.jsonl');
  return existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : [];
};
const shot = (name) => app.shot(join(root, `.cache/shots/more-${name}.png`));

try {
  await app.rpc('set_settings', { language: 'en', calendar: 'gregorian', theme: 'dark', week_start: 1 });
  await app.send('Page.reload');
  await sleep(500);
  app.problems.length = 0;

  // Not sooner than in half a minute: by then the app is in the other language.
  const soon = new Date(Date.now() + 90000);
  const time = `${String(soon.getHours()).padStart(2, '0')}:${String(soon.getMinutes()).padStart(2, '0')}`;
  const day = `${soon.getFullYear()}-${String(soon.getMonth() + 1).padStart(2, '0')}-${String(soon.getDate()).padStart(2, '0')}`;
  const { tasks } = await app.rpc('add_tasks', { tasks: [{ title: 'Stand up', due: `${day}T${time}` }, { title: 'Read', due: 'today' }] });
  const [stand, read] = tasks.map((x) => x.id);

  // Details
  await app.click(`[data-id="${stand}"] .title`);
  await app.wait(`document.querySelector('.details .remind')`);
  check('a time comes with a reminder', (await text('.details .remind')) === 'At that time');
  await app.click(`[data-id="${read}"] .title`);
  await until('without a time there is none', () => app.js(`document.querySelector('.details .title textarea')?.value === 'Read' && !document.querySelector('.details .remind')`));
  await app.click('.details .repeat');
  await choose('On working days');
  await until('a repeat can be chosen', async () => (await task(read)).repeat?.weekdays?.length === 5 && (await text('.details .repeat')) === 'On working days');
  await app.click('.details .repeat');
  await choose('None');
  await until('and taken off', async () => !(await task(read)).repeat);
  // At the weekend it has gone to Monday.
  await app.rpc('update_tasks', { tasks: [{ id: read, due: 'today' }] });
  await app.click('.details .repeat');
  await choose('More options');
  await app.wait(`document.querySelector('dialog[open] .tabs')`);
  const inDialog = (label) => app.wait(`(() => { const b = [...document.querySelectorAll('dialog[open] button')].find((e) => e.textContent.trim() === '${label}'); b?.click(); return !!b; })()`, label);
  await inDialog('Monthly');
  await inDialog('On the last day');
  await app.js(`(() => { const i = document.querySelector('dialog[open] [role=spinbutton]'); i.value = '3'; i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await sleep(100);
  await shot('repeat');
  await inDialog('Save');
  await until('every detail of a repeat can be set', async () => ((r) => r?.cycle === 'monthly' && r.every === 3 && r.month_last_day)((await task(read)).repeat));
  await until('and is told', async () => (await text('.details .repeat')) === 'Every 3 months (On the last day)', 40);
  await app.click('.details .repeat');
  await choose('Pause');
  await until('it can be paused', async () => (await task(read)).repeat.paused && (await text('.details .repeat')).startsWith('Paused'));
  await app.rpc('update_tasks', { tasks: [{ id: read, repeat: null, notes: '# Plan\n\n- [ ] **Buy** it\n- [x] Look\n\nSee https://example.com/a_b.' }] });
  await until('notes are drawn', () => app.js(`document.querySelector('.notes strong')?.textContent === 'Buy' && document.querySelector('.notes a')?.textContent === 'https://example.com/a_b' && document.querySelectorAll('.notes input').length === 2`));
  await shot('notes');
  await app.click('.notes input');
  await until('a box in them can be ticked', async () => (await task(read)).notes.includes('- [x] **Buy** it'));
  await app.click('.notes .heading');
  await until('a click starts writing', () => app.js(`document.activeElement?.id === 'notes' && document.activeElement.value.startsWith('# Plan')`));
  await app.key('Escape');
  await until('and leaving draws them again', () => app.js(`!!document.querySelector('.notes strong')`));
  await app.click('.new-link input');
  await app.type('https://example.com/page');
  await app.key('Enter');
  await until('a link can be added', async () => (await task(read)).attachments[0]?.path === 'https://example.com/page');
  await until('and is shown', () => app.js(`!!document.querySelector('.details .item.link')`));
  await shot('details');
  const refused = await app.js(`window.__TAURI_INTERNALS__.invoke('rpc', { method: 'open_path', params: { path: 'ms-settings:' } }).then(() => 'opened', (e) => e.code)`);
  check('other kinds of addresses are not opened', refused === 'not_found', refused);
  await app.key('Escape');
  await app.key('Escape');

  // Settings
  await app.click('nav .settings');
  await app.wait(`document.querySelector('.page [role=switch]')`);
  await app.js(`[...document.querySelectorAll('.page [role=radio]')].find((e) => e.textContent === 'Light').click()`);
  await until('the theme changes', () => app.js(`document.documentElement.dataset.theme === 'light'`));
  await shot('settings');
  await app.js(`document.querySelectorAll('.page [role=spinbutton]')[2].focus()`);
  await app.key('KeyA', 2);
  await app.type('40');
  await app.key('Enter');
  await until('lengths can be set', async () => (await settings()).focus_min === 40);
  await app.js(`document.querySelectorAll('.page .keys')[1].scrollIntoView()`);
  await app.click('.page .row:nth-of-type(2) .keys');
  await app.key('KeyJ', 3);
  await until('a shortcut is recorded', async () => (await settings()).shortcut_add === 'Ctrl+Alt+J');
  await app.click('.page .row:nth-of-type(2) .keys');
  await app.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 });
  await until('and cleared', async () => (await settings()).shortcut_add === null);

  // Focus
  await app.click('header .focus');
  await app.wait(`document.querySelector('.dial .clock')`);
  check('focus takes the length from the settings', (await text('.dial .clock')) === '40:00', await text('.dial .clock'));
  await app.js(`document.querySelector('.task-choice').click()`);
  await choose('Read');
  await press('Start');
  await until('a session runs on the task', async () => (await focus()).active && (await focus()).task_id === read && (await app.rpc('timer', { action: 'status' })).task_id === read);
  await until('its clock counts down', async () => /^39:5\d$/.test(await text('.dial .clock')));
  await shot('focus');
  await press('Pause');
  await until('pausing stops the timer', async () => (await focus()).paused && !(await app.rpc('timer', { action: 'status' })).running);
  await press('Go on');
  await until('going on starts it', async () => !(await focus()).paused && (await app.rpc('timer', { action: 'status' })).running);
  await press('Start the break');
  await until('the break has its own length', async () => (await focus()).phase === 'break' && /^0[45]:/.test(await text('.dial .clock')));
  await press('End the session');
  await until('a session can be ended', async () => !(await focus()).active);

  await app.rpc('set_settings', { language: 'fa', calendar: 'jalali', week_start: 6, theme: 'dark' });
  await app.send('Page.reload');
  await app.wait(`document.documentElement.dir === 'rtl' && document.querySelector('nav .settings')`);
  await app.click('nav .settings');
  await sleep(300);
  await shot('settings-fa');
  await app.send('Emulation.setDeviceMetricsOverride', { width: 420, height: 640, deviceScaleFactor: 1, mobile: false });
  await sleep(300);
  check('settings fit a narrow window', await app.js(`document.querySelector('.scroll').scrollWidth <= document.querySelector('.scroll').clientWidth`));

  await until('the reminder comes at its time', () => told().some((x) => x.title === 'Stand up'), 1700);
  check('once, in the language of the app', told().length === 1 && /[\u06f0-\u06f9]/.test(told()[0].text), JSON.stringify(told()));
  check('no errors in the console', !app.problems.length, app.problems.join('\n').slice(0, 900));
} catch (e) {
  await shot('failed').catch(() => {});
  check('ran to the end', false, e.message);
} finally {
  await app.close();
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exitCode = failed.length ? 1 : 0;
