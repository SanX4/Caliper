// Checks what docs/GUIDE.md promises, on the screens of the Android app and with
// a finger: node scripts/phone-check-screens.mjs [--built]
// Three parts that need nothing of each other run at the same time.
import { spawn } from 'node:child_process';
import { join } from 'node:path';
import { build, fill, open } from './phone-drive.mjs';
import { root, sleep } from './ui-drive.mjs';

const part = process.argv.find((x) => /^--part=/.test(x))?.at(-1);
if (!part) {
  if (!process.argv.includes('--built')) await build();
  const one = (n) => new Promise((ok) => spawn(process.execPath, [import.meta.filename, `--part=${n}`], { stdio: 'inherit' }).on('exit', ok));
  process.exit((await Promise.all([1, 2, 3].map(one))).some(Boolean) ? 1 : 0);
}
const app = await open({ name: `screens${part}` });
const { js, tap, drag, back, rpc } = app;
let good = 0;
let bad = 0;
const check = (what, ok, seen = '') => {
  ok ? good++ : bad++;
  if (!ok) console.log(`FAILED  ${what}  ${JSON.stringify(seen)}`);
};
/** A screen may still be on its way there. */
const is = async (what, expression) => {
  let seen;
  for (let i = 0; i < 20 && seen !== true; i++) {
    if (i) await sleep(80);
    seen = await js(expression).catch((e) => e.message);
  }
  check(what, seen === true, seen ?? null);
};
/** Marks what has this text, for a finger to find it. */
const named = async (where, text) => {
  const found = await js(`(() => { document.querySelector('#here')?.removeAttribute('id'); const all = [...document.querySelectorAll(${JSON.stringify(where)})].filter((x) => x.offsetParent !== null || x.closest('dialog, [popover]')); const e = all.find((x) => x.textContent.trim() === ${JSON.stringify(text)} || x.getAttribute('aria-label') === ${JSON.stringify(text)}) ?? all.find((x) => x.textContent.includes(${JSON.stringify(text)})); if (e) { e.id = 'here'; e.scrollIntoView({ block: 'center' }); } return !!e; })()`);
  if (!found) throw new Error(`nothing called ${text}`);
  return '#here';
};
const touch = async (where, text, wait) => tap(await named(where, text), wait);
const title = () => js(`document.querySelector('h1').textContent`);
const go = async (name) => {
  await tap('.dock .link:last-child');
  await touch('.sheet .link', name, 700);
};
const today = async () => (await rpc('get_view', { view: 'today' })).tasks;
/** Nothing works or moves when nobody touches it. */
const rests = async (name) => {
  await sleep(500);
  await js(`caliperHost.asked.length = 0`);
  await sleep(900);
  await is(`${name} is at rest`, `document.getAnimations().filter((x) => x.playState === 'running').length === 0 && caliperHost.asked.length === 0`);
};

try {
  await fill(app, 'en');
  const { day } = await rpc('get_view', { view: 'today' });

  if (part === '1') {
    // Every screen from every other, by the bar.
    for (const name of ['Inbox', 'Upcoming', 'Planner', 'Boards', 'Habits', 'Notes', 'History', 'Website', 'calls', 'Settings', 'Calendar']) {
      await go(name);
      check(`${name} opens`, (await title()) === name, await title());
      await is(`${name} fits the page`, `document.documentElement.scrollWidth <= innerWidth && document.querySelector('.scroll, main').getBoundingClientRect().width <= innerWidth`);
      if (['Planner', 'History', 'Habits', 'Settings'].includes(name)) await rests(name);
    }

    // Calendar: an empty hour takes a task.
    await tap({ x: 250, y: 560 });
    await is('a touch on an empty hour writes a task there', `!!document.querySelector('dialog[open] input')`);
    await app.type('Dentist');
    await tap('.send', 600);
    await back();
    check('at that hour', (await today()).some((x) => x.title === 'Dentist' && x.due.includes('T')));

    // A block is stretched by its lower edge, and carried to another hour.
    const dentist = async () => (await rpc('get_view', { view: 'range', from: day, to: day })).tasks.find((x) => x.title === 'Dentist');
    const was = await dentist();
    const block = `[data-block="${was.id}"]`;
    await js(`document.querySelector('${block}').scrollIntoView({ block: 'center' })`);
    await sleep(200);
    await drag(`${block} .grip`, 0, 48, { steps: 8 });
    check('pulled by its lower edge, a block gets longer', (await dentist()).estimate_min >= 60, (await dentist()).estimate_min);
    const long = await dentist();
    await drag(`${block} span`, 0, -96, { rest: 420 });
    check('rested on and carried, it goes to another hour', (await dentist()).due < long.due && (await dentist()).estimate_min === long.estimate_min, (await dentist()).due);
    await js(`document.querySelector('${block}').scrollIntoView({ block: 'center' })`);
    await drag(`${block} span`, 0, 0, { rest: 420, steps: 0 });
    await is('rested on and let go, it shows its menu', `document.querySelector('.panel:popover-open')?.textContent.includes('Next week')`);
    await back();

    // Planner: a card to the next day.
    await go('Planner');
    await js(`(() => { const d = document.querySelector('.days'), t = document.querySelector('section.today'); d.scrollLeft = t.offsetLeft - 16; })()`);
    await sleep(500);
    const card = await js(`document.querySelector('section.today .card').dataset.card`);
    await drag('section.today .card .title', 0, -10, { rest: 420, steps: 1, stay: true });
    const at = await js(`(() => { const b = document.querySelector('.ghost').getBoundingClientRect(); return { x: b.x + 60, y: b.y + 20 }; })()`);
    for (let i = 1; i <= 12; i++) {
      await app.finger('touchMove', at.x + ((372 - at.x) * i) / 12, at.y + 20);
      await sleep(16);
    }
    for (let i = 0; i < 60 && !(await js(`document.querySelector('.drop')?.getBoundingClientRect().left < 60 && !document.querySelector('.drop').classList.contains('today')`)); i++) await sleep(30);
    await app.finger('touchMove', 200, 400);
    await sleep(60);
    await app.lift(700);
    const moved = await rpc('get_task', { id: card });
    check('carried to the edge, a card goes to another day', moved.due.slice(0, 10) > day, moved.due);
    await is('and the page stands on one day again', `Math.abs([...document.querySelectorAll('.days section')].map((x) => x.getBoundingClientRect().left - 16).sort((a, b) => Math.abs(a) - Math.abs(b))[0]) < 2`);
    await tap('section.today .card .title').catch(() => {});
    if (await js(`!!document.querySelector('.sheet.up')`)) await back();

    // Boards
    await go('Boards');
    await touch('button', 'Kanban', 800);
    await is('a board fills the page column by column', `document.querySelector('.panels section').getBoundingClientRect().width > 300`);
    await drag('.panels section .card .title', 0, 0, { rest: 420, steps: 0 });
    await is('a card shows its menu', `document.querySelector('.panel:popover-open')?.textContent.includes('Start timer')`);
    await back();
    const first = await js(`document.querySelector('.panels section .card').dataset.card`);
    await drag('.panels section .card .title', 0, -10, { rest: 420, steps: 1, stay: true });
    for (let i = 1; i <= 12; i++) {
      await app.finger('touchMove', 200 + (172 * i) / 12, 260);
      await sleep(16);
    }
    for (let i = 0; i < 60 && !(await js(`document.querySelector('.drop')?.getBoundingClientRect().left < 60 && document.querySelector('.drop').dataset.drop === '1'`)); i++) await sleep(30);
    await app.finger('touchMove', 200, 300);
    await sleep(60);
    await app.lift(700);
    const doing = await rpc('get_task', { id: first });
    check('put into a column, a card gets its tag', JSON.stringify(doing).includes('in progress'), doing);
    await touch('.bar button', 'More');
    await touch('.panel:popover-open .item', 'Edit');
    await is('a board can be edited, and no keyboard comes for that', `!!document.querySelector('dialog[open] fieldset') && document.activeElement.tagName === 'DIALOG'`);
    await back();

    // Habits
    await tap('.dock .link:nth-of-type(4)');
    const water = () => js(`document.querySelector('li .day:nth-child(7)').textContent`);
    await tap('li .day:nth-child(7)');
    await tap('li .day:nth-child(7)');
    check('a touch counts a habit', (await water()) === '2', await water());
    await drag('li .day:nth-child(7)', 0, 0, { rest: 750, steps: 0 });
    check('a finger that rests takes one away', (await water()) === '1', await water());
    await touch('button', 'New habit');
    await app.type('Stretch');
    await touch('dialog[open] button', 'Save', 600);
    check('a new habit is kept', (await rpc('manage_habits', {})).habits.some((h) => h.title === 'Stretch'));

  } else if (part === '2') {
    // Notes
    await go('Notes');
    await tap('.page textarea');
    await app.type('Ask Mina');
    await tap('h1', 600);
    check('a note is kept', JSON.stringify(await rpc('manage_notes', {})).includes('Ask Mina'));

    // History
    const [some] = await today();
    await rpc('timer', { action: 'log', task: some.id, minutes: 50, day });
    await go('History');
    // The week begins on Monday here.
    const column = `.columns .slot:nth-child(${new Date(`${day}T12:00`).getDay() || 7})`;
    await tap(column);
    await is('a touch on a column says its number and stays', `document.querySelector('.tip')?.textContent.includes('50m') && !!document.querySelector('.tiles')`);
    await tap(column, 700);
    await is('the next one opens the worklog', `document.querySelectorAll('.day .entry').length === 1`);
    await js(`(() => { const f = document.querySelector('.day .entry .field'); f.focus(); f.select(); })()`);
    await app.type('1h 20m');
    await js(`document.activeElement.blur()`);
    await sleep(500);
    check('the worklog can be corrected', (await rpc('get_worklog', { from: day, to: day })).entries[0].spent_min === 80);
    await touch('header button', 'Search');
    await touch('dialog[open] li', 'Undo the last change', 700);
    check('and a change undone without keys', (await rpc('get_worklog', { from: day, to: day })).entries[0].spent_min === 50);
    await rpc('delete_tasks', { ids: [some.id] });
    await touch('.bar button', 'Trash', 700);
    await touch('.entry button', 'Restore', 600);
    check('a deleted task comes back', (await today()).some((x) => x.id === some.id));

    // Projects
    await tap('.dock .link:last-child');
    await touch('.sheet button', 'New project');
    await app.type('Garden');
    await touch('dialog[open] button', 'Save', 900);
    check('a new project opens', (await title()) === 'Garden', await title());

    // Search
    await touch('header button', 'Search');
    await app.type('kitchen');
    await sleep(300);
    await touch('dialog[open] li', 'Fix the kitchen tap', 700);
    await is('a task is found and shown', `document.querySelector('.sheet .title textarea')?.value === 'Fix the kitchen tap'`);
    await back();

    // Repeat rule and reminder
    await tap('.row .title');
    await touch('.sheet .item', 'Repeats');
    await touch('.panel:popover-open .item', 'Every week', 600);
    const open = await js(`document.querySelector('.sheet .title textarea').value`);
    check('a task can repeat', (await today()).concat((await rpc('search_tasks', { query: open })).tasks).some((x) => x.title === open && x.repeats));
    await back();

    // Focus
    await tap('.dock .link');
    await tap('header .icon-button:last-child', 700);
    check('focus opens', (await title()) === 'Focus');
    await tap('.round', 700);
    check('a session runs', (await rpc('focus', { action: 'status' })).active === true);
    await is('and counts', `/2[45]:\\d\\d/.test(document.querySelector('.clock').textContent)`);
    await touch('.buttons button', 'End the session', 700).catch(() => tap('.buttons .big', 700));
    check('and can be ended', (await rpc('focus', { action: 'status' })).active === false);

    await touch('.head button', 'Countdown');
    await tap('.round', 700);
    check('a stretch of a chosen length too', (await rpc('focus', { action: 'status' })).mode === 'countdown');
    await rpc('focus', { action: 'stop' });

    // The timer
    await tap('.dock .link', 600);
    await drag('.row .title', 0, 0, { rest: 420, steps: 0 });
    await touch('.panel:popover-open .item', 'Start timer', 600);
    check('the timer runs from the menu of a task', !!(await rpc('timer', { action: 'status' })).running);
    await rpc('timer', { action: 'stop' });

    // The end of the day
    await tap('.dock .link', 600);
    await js(`document.querySelector('.scroll').scrollTop = 1e5`);
    await sleep(200);
    await touch('main button', 'Finish the day', 700);
    await tap('.moods button:nth-child(4)', 500);
    await touch('main button', 'All to tomorrow', 700);
    check('what is left goes to tomorrow', (await today()).length === 0, (await today()).length);

    // Settings
    await go('Settings');
    await is('nothing of Windows is left', `!/Windows|Ctrl/.test(document.querySelector('.page').textContent)`);
    await touch('.page button', 'Back up now', 700);
    check('a backup is made', (await rpc('list_backups')).backups.some((b) => b.kind === 'manual'));
    await rpc('add_tasks', { tasks: [{ text: 'Not in the backup' }] });
    await touch('summary', 'Earlier backups');
    await touch('details li button', 'Restore');
    await touch('dialog[open] button', 'Restore', 1200);
    check('and brought back', (await rpc('search_tasks', { query: 'Not in the backup' })).total === 0);
    await touch('.page button', 'Dark', 700);
    await is('it gets dark', `document.documentElement.dataset.theme === 'dark'`);
    await tap(await js(`(() => { [...document.querySelectorAll('.page [role=radio]')].at(4).id = 'fa'; return '#fa'; })()`), 900);
    await is('and Persian, from right to left', `document.documentElement.dir === 'rtl'`);
  } else {
    // From elsewhere on the phone: a notification, the widget, another app.
    const comes = async (target) => (await js(`caliperHost.target = ${JSON.stringify(target)}`), await app.says('navigate', {}), await sleep(700));
    const [first] = await today();
    await comes({ task: first.id });
    await is('a notification opens its task', `document.querySelector('.details, aside, .sheet')?.textContent.includes(${JSON.stringify(first.title)}) || !!document.querySelector('[data-id="${first.id}"].active, [data-id="${first.id}"].chosen')`);
    await back(700);
    await comes({ view: 'focus' });
    check('and the timer its screen', (await title()) === 'Focus', await title());
    await comes({ add: true, text: 'A good read', notes: 'https://example.com/read' });
    await is('a shared text is there to be added', `document.querySelector('dialog[open] input').value === 'A good read' && document.querySelector('dialog[open] .notes').textContent.includes('example.com')`);
    await tap('dialog[open] .send', 700);
    const { tasks } = await rpc('search_tasks', { query: 'A good read' });
    const kept = await rpc('get_task', { id: tasks[0].id });
    check('with the rest below it, and for no day', kept.notes === 'https://example.com/read' && !kept.due, kept);
    await is('which is for this one alone', `!document.querySelector('dialog[open] .notes') && !document.querySelector('dialog[open] input').value`);
    await back(700);

    // What Android is told after a change: crates/mobile/src/look.rs has the tests.
    await rpc('timer', { action: 'start', task: tasks[0].id });
    const seen = await rpc('look');
    check('the timer stands in a notification', seen.timer.title === 'A good read' && seen.widget.running, seen);
    await rpc('act', { arguments: 'pause:' });
    check('and stops from there', !(await rpc('timer')).running);

    // Settings
    await go('Settings');
    await is('nothing is wrong with the reminders', `[...document.querySelectorAll('.page .label')].some((x) => x.textContent.startsWith('Reminders come late'))`);
    await js(`caliperHost.own.phone_state = () => ({ quiet: true, inexact: false, held: false })`);
    await js(`document.dispatchEvent(new Event('visibilitychange'))`);
    await touch('.page button', 'Turn on');
    await is('a phone that keeps them quiet is told of', `caliperHost.asked.some(([m, p]) => m === 'phone_settings' && p.of === 'quiet')`);
    await rests('Settings');

    // A new version: Updates.kt says the same as is said here.
    const update = (more) => app.says('update', { can: true, step: 'none', version: null, percent: 0, problem: null, looked_ms: Date.now(), releases: 'https://github.com/SanX4/Caliper/releases', ...more });
    await touch('.page button', 'Check now');
    await is('it is looked for a new version', `caliperHost.asked.some(([m]) => m === 'update_look')`);
    await update({ step: 'loading', version: '9.0.0', percent: 40 });
    await is('one sees it coming', `document.querySelector('.page .state').textContent.includes('40%') && document.querySelector('button.look').disabled`);
    await update({ step: 'ready', version: '9.0.0', percent: 100 });
    await is('and that it is there', `!!document.querySelector('button.install') && !!document.querySelector('.dock .news')`);
    await rests('Settings');
    await js(`document.querySelector('button.install').scrollIntoView({ block: 'center', behavior: 'instant' })`);
    await sleep(300);
    check('its words have the width of the screen', await js(`document.querySelector('.state .label').offsetWidth > innerWidth * 0.8`));
    await app.shot(join(root, '.cache/shots/phone-update.png'));
    const speak = async (n) => {
      await tap(await js(`(() => { const r = [...document.querySelectorAll('.page [role=radio]')].at(${n}); r.id = 'tongue${n}'; r.scrollIntoView({ block: 'center', behavior: 'instant' }); return '#tongue${n}'; })()`), 900);
      await js(`document.querySelector('button.install').scrollIntoView({ block: 'center', behavior: 'instant' })`);
      await sleep(300);
    };
    await speak(4);
    await is('in Persian as well', `document.documentElement.dir === 'rtl' && document.querySelector('.state .label').offsetWidth > innerWidth * 0.8`);
    await app.shot(join(root, '.cache/shots/phone-update-fa.png'));
    await speak(3);
    await is('and back', `document.documentElement.dir === 'ltr'`);
    await tap('button.install', 500);
    await is('a tap hands it to Android', `caliperHost.asked.some(([m]) => m === 'update_install')`);
    await update({ step: 'ready', version: '9.0.0', percent: 100, problem: 'failed' });
    await is('and one can try again if that did not work', `document.querySelector('.page .state .bad') && !document.querySelector('button.install').disabled`);
    await update({ problem: 'away' });
    await is('without the network it says so', `document.querySelector('.page .state .bad') && !document.querySelector('button.look').disabled`);

    // Files
    await touch('.page button', 'Save', 700);
    await is('a copy goes out', `caliperHost.asked.some(([m]) => m === 'copy_backup') && document.body.textContent.includes('The copy is saved')`);
    const chosen = (path) => js(`caliperHost.own.choose_backup = () => ({ path: ${JSON.stringify(path)} })`);
    const { name } = await rpc('save_copy', { folder: app.data });
    await rpc('add_tasks', { tasks: [{ text: 'Later than the copy' }] });
    await chosen(join(app.data, name));
    await touch('.page button', 'Choose a file', 700);
    await touch('dialog[open] button', 'Restore', 1200);
    check('and takes the place of everything', (await rpc('search_tasks', { query: 'Later than the copy' })).total === 0);
    const before = (await rpc('get_lists')).projects.length;
    await chosen(join(root, 'crates/core/tests/fixtures/original-backup.json'));
    await touch('.page button', 'Choose a file', 1500);
    check('a backup of the original comes in', (await rpc('get_lists')).projects.length > before);
    await go('History');
    await touch('[role=tab], [role=radio]', 'Worklog', 600);
    await touch('main button', 'CSV', 500);
    await is('the worklog goes into a file', `caliperHost.asked.some(([m]) => m === 'export_worklog') && document.body.textContent.includes('worklog.csv')`);
  }
  check('no errors', app.problems.filter((x) => !x.includes('404')).length === 0, app.problems);
} catch (e) {
  bad++;
  console.log(e.stack);
  await app.shot(`.cache/phone/failed${part}.png`);
} finally {
  await app.close();
}
console.log(`part ${part}: ${good} ok, ${bad} failed`);
process.exit(bad ? 1 : 0);
