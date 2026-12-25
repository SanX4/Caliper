// Uses the real app the way a person would, and checks what comes of it.
//   node scripts/ui-check.mjs [debug]
import { join } from 'node:path';
import { launch, root, sleep } from './ui-drive.mjs';

const app = await launch({ name: 'ui-check', port: 9351, profile: process.argv[2] ?? 'release' });
const failed = [];
const check = (name, ok, more = '') => {
  console.log(ok ? '  ok ' : 'FAIL ', name, ok ? '' : more);
  if (!ok) failed.push(name);
};
const today = () => app.rpc('get_view', { view: 'today' });
const titles = () => app.js(`[...document.querySelectorAll('[data-tasks] .title')].map((e) => e.textContent)`);
const until = async (name, test) => {
  let v;
  for (let i = 0; i < 40; i++) {
    if ((v = await test())) return check(name, true), v;
    await sleep(50);
  }
  check(name, false, JSON.stringify(await titles()));
};
const row = (id) => `[data-id="${id}"]`;
const idOf = async (title) => (await today()).tasks.concat((await today()).done).find((x) => x.title === title)?.id;
const toast = `document.querySelector('.toast')?.textContent`;

try {
  await app.rpc('set_settings', { language: 'en', calendar: 'gregorian', theme: 'light', week_start: 1 });
  await app.send('Page.reload');
  await sleep(500);
  app.problems.length = 0;
  check('an empty day says what to do', (await app.wait(`document.querySelector('.empty')?.textContent`)).includes('What would you like'));

  // Everything that happens in the window goes through a request.
  const requests = await app.js(`(async () => {
    const seen = performance.getEntriesByType('resource').length;
    performance.setResourceTimingBufferSize(5000);
    await new Promise((r) => setTimeout(r, 1000));
    return performance.getEntriesByType('resource').length - seen;
  })()`);
  check('an idle window asks for nothing', requests === 0, `${requests} requests in a second`);

  // Adding
  await app.key('KeyN');
  check('N goes to the new task field', await app.js(`document.activeElement.matches('.add input')`));
  await app.type('Call Sam @today 16:30 #calls 30m');
  await app.wait(`document.querySelectorAll('.mirror mark').length >= 3`, 'marks');
  const mark = await app.js(`(() => { const m = document.querySelector('.mirror mark').getBoundingClientRect(); const i = document.querySelector('.add input').getBoundingClientRect(); return m.left > i.left && m.right < i.right && m.height > 14; })()`);
  check('recognized words are marked', mark);
  await app.key('Enter');
  for (const text of ['Second', 'Third', 'Fourth 45m']) {
    await app.type(text);
    await app.key('Enter');
  }
  await until('four tasks are listed', async () => (await titles()).length === 4);
  const sam = (await today()).tasks.find((x) => x.title === 'Call Sam');
  check('the text was understood', sam?.due?.endsWith('T16:30') && sam.estimate_min === 30 && sam.tags[0] === 'calls', JSON.stringify(sam));
  await app.type('x #ca');
  await app.wait(`document.querySelector('.matches li')`);
  await app.key('Enter');
  await sleep(80);
  check('tags are completed', (await app.js(`document.querySelector('.add input').value`)) === 'x #calls ');
  await app.js(`(() => { const i = document.querySelector('.add input'); i.value = ''; i.dispatchEvent(new Event('input')); })()`);
  await app.type('Fifth');
  await app.click('.chips .chip:nth-of-type(4)');
  await app.wait(`document.querySelector('.panel:popover-open .item')`);
  await app.js(`[...document.querySelectorAll('.panel:popover-open .item')].find((e) => e.textContent.includes('High')).click()`);
  await app.js(`document.querySelector('.add input').focus()`);
  await app.key('Enter');
  await until('what the chips say is used', async () => (await today()).tasks.find((x) => x.title === 'Fifth')?.priority === 'high');
  await app.key('Escape');
  await until('Esc closes the bar for new tasks', () => app.js(`!document.querySelector('dialog[open]')`));
  await sleep(250);

  // The menu of a task
  const fifth = await idOf('Fifth');
  await app.click(`${row(fifth)} .title`, 0, 'right');
  await app.wait(`document.querySelector('.panel:popover-open .tile')`);
  await sleep(200);
  await app.shot(join(root, '.cache/shots/check-menu.png'));
  await app.js(`[...document.querySelectorAll('.panel:popover-open .tile')].find((e) => e.textContent.includes('Tomorrow')).click()`);
  await until('a right click moves a task to tomorrow', async () => (await titles()).length === 4);

  // Ticking off and undoing
  const second = await idOf('Second');
  await app.click(`${row(second)} .check`);
  await until('a ticked task moves to Done', async () => (await today()).done.some((x) => x.id === second));
  await app.key('KeyZ', 2);
  await until('Ctrl+Z brings it back', async () => (await today()).tasks.some((x) => x.id === second));
  await app.key('KeyZ', 10);
  await until('Ctrl+Shift+Z does it again', async () => (await today()).done.some((x) => x.id === second));
  await app.key('KeyZ', 2);
  await until('and back once more', async () => (await titles()).length === 4 && !(await today()).done.length);

  // Dragging
  const before = await titles();
  const from = await app.box(`${row(await idOf(before[0]))} .title`);
  await app.mouse('mouseMoved', from.x, from.y);
  await app.mouse('mousePressed', from.x, from.y);
  for (let y = 0; y <= 120; y += 15) await app.mouse('mouseMoved', from.x, from.y + y, { buttons: 1 });
  check('the held row follows the pointer', await app.js(`!!document.querySelector('.held')`));
  await app.mouse('mouseReleased', from.x, from.y + 120);
  const wanted = [before[1], before[2], before[0], before[3]].join();
  await until('dropping changes the order', async () => (await today()).tasks.map((x) => x.title).join() === wanted);
  await sleep(300);
  check('and the list agrees', (await titles()).join() === wanted);
  check('dragging did not open the task', !(await app.js(`!!document.querySelector('.details')`)));

  // Keyboard
  const order = (await today()).tasks.map((x) => x.id);
  await app.click(`${row(order[0])} .title`);
  await app.key('Escape');
  await app.key('ArrowDown');
  check('arrows move the focus', (await app.js(`document.activeElement.dataset.id`)) === order[1]);
  await app.key('ArrowDown', 1);
  await until('Alt+Down moves the task', async () => (await today()).tasks[2].id === order[1]);
  await app.key('KeyT');
  await until('T starts the timer', () => app.js(`!!document.querySelector('header .play.running')`));
  await sleep(1200);
  check('the time counts', (await app.rpc('timer', { action: 'status' })).spent_ms > 1000);
  check('the header names the task', (await app.js(`document.querySelector('header .now').textContent.trim()`)) === (await app.rpc('timer', { action: 'status' })).title);
  await app.key('KeyT');
  await until('T stops it', () => app.js(`!document.querySelector('header .play.running')`));

  // Selecting several
  const now = (await today()).tasks.map((x) => x.id);
  await app.click(`${row(now[0])} .title`);
  await app.key('Escape');
  await app.click(`${row(now[2])} .title`, 8);
  check('Shift+click selects a range', (await app.js(`document.querySelectorAll('.row.chosen').length`)) === 3);
  await app.click(`${row(now[1])} .title`, 2);
  check('Ctrl+click takes one out', (await app.js(`document.querySelectorAll('.row.chosen').length`)) === 2);
  await app.click(`${row(now[1])} .title`, 2);
  await app.click(`${row(now[0])} .title`, 8);
  await app.click(`${row(now[0])} .title`);
  await app.key('Escape');
  await app.key('ArrowDown', 8);
  await app.key('ArrowDown', 8);
  await app.key('ArrowDown', 8);
  await app.key('ArrowUp', 8);
  check('Shift+arrows grow and shrink it', (await app.js(`document.querySelectorAll('.row.chosen').length`)) === 3);
  await app.key('Delete');
  await until('Delete moves them to the trash', async () => (await today()).tasks.length === 1);
  await app.wait(`document.querySelector('.toast .undo')`);
  await app.click('.toast .undo');
  await until('Undo in the message restores them', async () => (await today()).tasks.length === 4);

  // A message about what has been taken back meanwhile has nothing to undo.
  await sleep(300);
  await app.click(`${row(now[1])} .title`, 0, 'right');
  await app.wait(`document.querySelector('.panel:popover-open .item')`);
  check('a menu does not scroll sideways', await app.js(`[...document.querySelectorAll('.panel:popover-open')].every((e) => e.scrollWidth <= e.clientWidth)`));
  await app.js(`[...document.querySelectorAll('.panel:popover-open .item')].find((e) => e.textContent.includes('Delete')).click()`);
  await app.wait(`document.querySelector('.toast .undo')`);
  await app.key('KeyZ', 2);
  await until('Ctrl+Z takes its message along', () => app.js(`!document.querySelector('.toast .undo') && [...document.querySelectorAll('.toast')].some((e) => e.textContent.includes('Undone'))`));
  check('and the task is there', (await today()).tasks.length === 4);
  await sleep(300);

  // Details
  await app.click(`${row(now[0])} .title`);
  await app.wait(`document.querySelector('.details .items')`);
  await app.click('.details .title textarea');
  await app.key('KeyA', 2);
  await app.type('Renamed');
  // Meanwhile somebody else changes the same task.
  app.call('update_tasks', { tasks: [{ id: now[0], priority: 'high' }] });
  await until('changes from outside show up', () => app.js(`document.querySelector('.details').textContent.includes('High')`));
  check('and leave the text being typed alone', (await app.js(`document.querySelector('.details textarea').value`)) === 'Renamed');
  check('with a message that names the task', await app.js(`[...document.querySelectorAll('.toast')].some((e) => /changed “.+”/.test(e.textContent))`), await app.js(toast));
  await app.key('Enter');
  await until('the title is saved', async () => (await app.rpc('get_task', { id: now[0] })).title === 'Renamed');
  await app.click('#estimate');
  await app.key('KeyA', 2);
  await app.type('1h 30m');
  await app.key('Enter');
  await until('the estimate is saved', async () => (await app.rpc('get_task', { id: now[0] })).estimate_min === 90);
  await app.click('#estimate');
  await app.key('KeyA', 2);
  await app.type('soon');
  await app.key('Enter');
  check('a bad estimate is explained', await app.js(`document.querySelector('.details .bad')?.textContent.includes('45m')`));
  await app.click('.new-sub input');
  await app.type('Part one');
  await app.key('Enter');
  await until('a subtask is added', async () => (await app.rpc('get_task', { id: now[0] })).subtasks?.[0]?.title === 'Part one');
  await app.click('.details li .own-dir');
  await until('a subtask opens', () => app.js(`document.querySelector('.details .title textarea')?.value === 'Part one' && document.querySelector('.details .parent')?.textContent.includes('Renamed')`));
  await app.click('.details .parent');
  await until('and leads back to its task', () => app.js(`document.querySelector('.details .title textarea')?.value === 'Renamed'`));
  await app.click('#notes');
  await app.type('A note');
  await app.key('Escape');
  await until('notes are saved', async () => (await app.rpc('get_task', { id: now[0] })).notes === 'A note');
  await app.click('.details .due');
  await app.wait(`document.querySelector('.panel:popover-open .grid')`);
  await app.type('tomorrow 9:15');
  await app.wait(`document.querySelector('.panel form .note')`);
  await app.shot(join(root, '.cache/shots/check-date.png'));
  await app.key('Enter');
  await until('a date can be written', async () => (await app.rpc('get_task', { id: now[0] })).due?.endsWith('T09:15'));

  // Somebody else works, the user takes it back
  await app.key('Escape');
  const count = (await today()).tasks.length;
  app.cli('add', 'From', 'outside', '@today');
  await until('a task from outside appears', async () => (await titles()).includes('From outside'));
  await app.click('.toast:last-child .undo');
  await until('and one click takes it back', async () => (await today()).tasks.length === count);

  // A form has the keyboard for itself.
  await sleep(300);
  await app.click('.new-tags');
  await app.wait(`document.querySelector('dialog[open] .buttons button')`);
  await app.js(`document.querySelector('dialog[open] .buttons button').focus()`);
  await app.key('KeyN');
  await app.key('KeyK', 2);
  await sleep(200);
  check('keys of the page rest while a form is open', await app.js(`document.querySelectorAll('dialog[open]').length === 1`));
  await app.key('Escape');
  await until('Esc closes the form', () => app.js(`!document.querySelector('dialog[open]')`));
  await sleep(250);

  // What the program refuses
  await app.js(`(() => { const real = window.fetch; window.back = () => (window.fetch = real);
    window.fetch = (u, o) => /ipc\\.localhost\\/rpc/.test(String(u))
      ? Promise.resolve(new Response(JSON.stringify({ code: 'internal', message: 'no luck' }), { headers: { 'Tauri-Response': 'error', 'content-type': 'application/json' } }))
      : real(u, o); })()`);
  await app.key('KeyB', 2);
  await until('a failure is told', () => app.js(`[...document.querySelectorAll('.toast.bad')].some((e) => e.textContent.includes('no luck'))`));
  await app.js(`document.querySelectorAll('nav .link')[1].click()`);
  await until('and a page that cannot be read says so', () => app.js(`!!document.querySelector('.message .button')`));
  await app.js(`window.back(), document.querySelector('.message .button').click()`);
  await until('trying again brings it back', () => app.js(`!document.querySelector('.message .button')`));
  check('with the settings that are kept', (await app.js(`!document.querySelector('.side').inert`)) && (await app.rpc('get_settings')).sidebar_open);
  await app.click('nav .link');
  await sleep(300);

  // A row goes further than what is in sight
  const { tasks: many } = await app.rpc('add_tasks', { tasks: Array.from({ length: 24 }, (_, i) => ({ title: `Row ${i}`, due: 'today' })) });
  await app.wait(`document.querySelectorAll('[data-tasks] [data-id]').length > 24`);
  await sleep(300);
  const high = await app.js(`innerHeight`);
  await app.js(`document.querySelector('${row('ID')}'.replace('ID', '${many[0].id}')).scrollIntoView({ block: 'center' })`);
  const start = await app.box(`${row(many[0].id)} .title`);
  await app.mouse('mouseMoved', start.x, start.y);
  await app.mouse('mousePressed', start.x, start.y);
  // In large steps, as a quick hand does.
  for (let i = 1; i <= 3; i++) await app.mouse('mouseMoved', start.x, start.y + ((high - 6 - start.y) * i) / 3, { buttons: 1 });
  await app.wait(`(() => { const s = document.querySelector('.scroll'); return s.scrollTop + s.clientHeight >= s.scrollHeight - 80; })()`, 'the end of the list');
  check('the page does not get wider meanwhile', await app.js(`document.querySelector('.scroll').offsetHeight === document.querySelector('.scroll').clientHeight`));
  await app.mouse('mouseReleased', start.x, high - 6);
  await until('a row can be carried to the end of a long list', async () => (await today()).tasks.at(-1).id === many[0].id);
  await app.rpc('delete_tasks', { ids: many.map((x) => x.id) });
  await until('the long list is gone', async () => (await titles()).length < 10);
  await sleep(300);

  // The rest of the window
  await app.key('KeyK', 2);
  await app.type('third');
  await app.wait(`document.querySelector('#palette-list li')?.textContent.includes('Third')`);
  await app.key('Enter');
  await until('Ctrl+K finds and opens a task', () => app.js(`document.querySelector('.details textarea')?.value === 'Third'`));
  await app.key('KeyB', 2);
  await until('Ctrl+B hides the sidebar', () => app.js(`document.querySelector('.side').inert`));
  await app.key('KeyB', 2);
  await app.click('nav .connect');
  await until('the AI page lists the apps', () => app.js(`document.querySelectorAll('.page li').length === 4`));
  await app.shot(join(root, '.cache/shots/check-connect.png'));
  await app.click('nav .link');

  await app.send('Emulation.setDeviceMetricsOverride', { width: 420, height: 640, deviceScaleFactor: 1, mobile: false });
  await sleep(300);
  await app.shot(join(root, '.cache/shots/check-narrow-open.png'));
  await app.key('KeyB', 2);
  await sleep(300);
  await app.shot(join(root, '.cache/shots/check-narrow.png'));
  check('nothing sticks out of a narrow window', await app.js(`document.documentElement.scrollWidth <= 420 && document.querySelector('.scroll').scrollWidth <= document.querySelector('.scroll').clientWidth`));
  check('no errors in the console', !app.problems.length, app.problems.join('\n').slice(0, 900));
} catch (e) {
  await app.shot(join(root, '.cache/shots/check-failed.png')).catch(() => {});
  check('ran to the end', false, e.message);
} finally {
  await app.close();
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exitCode = failed.length ? 1 : 0;
