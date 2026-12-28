// Planner, calendar, boards, habits, notes, history and the end of the day.
//   node scripts/ui-check-plan.mjs [debug]
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { launch, root, sleep } from './ui-drive.mjs';

const app = await launch({ name: 'ui-check-plan', profile: process.argv[2] ?? 'release' });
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
  await shot(`failed-${failed.length}`);
};
const task = (id) => app.rpc('get_task', { id });
const go = async (text, ready) => {
  await app.js(`[...document.querySelectorAll('nav .link')].find((e) => e.textContent.trim() === '${text}').click()`);
  await app.wait(`document.querySelector('${ready}')`);
  await sleep(150);
};
const press = (text) => app.wait(`(() => { const b = [...document.querySelectorAll('dialog[open] button, main button')].find((e) => e.textContent.trim() === '${text}' || e.getAttribute('aria-label') === '${text}'); b?.click(); return !!b; })()`, text);
const choose = async (text) => {
  await app.wait(`document.querySelector('.panel:popover-open .item')`);
  await app.js(`[...document.querySelectorAll('.panel:popover-open .item')].find((e) => e.textContent.trim().startsWith('${text}')).click()`);
  await sleep(150);
};
const carry = async (from, to, dy = 0) => {
  const [a, b] = [await app.box(from), typeof to === 'string' ? await app.box(to) : to];
  const end = { x: b.x, y: b.y + dy };
  await app.mouse('mouseMoved', a.x, a.y);
  await app.mouse('mousePressed', a.x, a.y);
  for (let i = 1; i <= 6; i++) await app.mouse('mouseMoved', a.x + ((end.x - a.x) * i) / 6, a.y + ((end.y - a.y) * i) / 6, { buttons: 1 });
  await app.mouse('mouseReleased', end.x, end.y);
  await sleep(120);
};
const still = async (selector) => {
  for (let last = null, i = 0; i < 40; i++) {
    const now = JSON.stringify(await app.box(selector));
    if (now === last) return;
    last = now;
    await sleep(80);
  }
};
const shot = (name) => app.shot(join(root, `.cache/shots/plan-${name}.png`));
const local = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const day = (n) => local(new Date(new Date().setHours(12) + n * 86400000));

try {
  await app.rpc('set_settings', { language: 'en', calendar: 'gregorian', theme: 'dark', week_start: 1 });
  await app.rpc('manage_projects', { create: [{ title: 'Website', color: '#29a1aa' }] });
  const { tasks } = await app.rpc('add_tasks', {
    tasks: [
      { title: 'Draft', due: 'today', estimate_min: 60, project: 'Website' },
      { title: 'Meeting', due: `${day(0)}T10:00`, estimate_min: 45 },
      { title: 'Call', due: `${day(0)}T10:30`, estimate_min: 30 },
      { title: 'Report', deadline: day(2) },
      { title: 'Loose', estimate_min: 20 },
      { title: 'Old', due: day(-1) },
    ],
  });
  const [draft, meeting, , , , old] = tasks.map((x) => x.id);
  await app.rpc('add_tasks', { tasks: [{ text: 'Standup @every day 9:15 15m' }] });
  for (const [n, minutes] of [[0, 50], [-1, 120], [-3, 30], [-20, 200], [-90, 90]]) await app.rpc('timer', { action: 'log', task: draft, minutes, day: day(n) });
  await app.send('Page.reload');
  await sleep(500);
  app.problems.length = 0;

  // Planner
  await go('Planner', '.planner .card');
  check('a week is shown', (await app.js(`document.querySelectorAll('.days [data-drop]').length`)) === 7);
  await until('with deadlines and what repeats', () => app.js(`document.querySelector('.line.due')?.textContent.includes('Report') && document.querySelector('.days').textContent.includes('Standup')`));
  await carry(`[data-card="${draft}"] .title`, `.days [data-drop="${day(1)}"] .cards`);
  await until('carrying a card moves it to a day', async () => (await task(draft)).due === day(1));
  check('and does not open it', !(await app.js(`!!document.querySelector('.details')`)));
  await carry(`[data-card="${old}"] .title`, `.days [data-drop="${day(0)}"] .cards`);
  await until('late tasks can be planned again', async () => (await task(old)).due === day(0));
  const order = () => app.js(`[...document.querySelectorAll('.days [data-drop="${day(0)}"] [data-card]')].map((e) => e.dataset.card)`);
  await carry(`[data-card="${old}"] .title`, `[data-card="${meeting}"] .title`);
  await until('the order in a day can be changed', async () => (await order()).indexOf(old) === (await order()).indexOf(meeting) - 1, 40);
  await sleep(300);
  check('and stays', (await order()).indexOf(old) === (await order()).indexOf(meeting) - 1);
  await app.js(`document.querySelector('.days [data-drop="${day(2)}"] .new').click()`);
  await app.wait(`document.querySelector('dialog[open] .add')`);
  await app.type('Planned here');
  await app.key('Enter');
  await app.key('Escape');
  await until('a day takes new tasks', async () => (await app.rpc('search_tasks', { query: 'Planned here' })).tasks[0]?.due === day(2));
  await sleep(250);
  await shot('planner');

  // Calendar
  await go('Calendar', '.calendar .block');
  const side = await app.js(`(() => { const [a, b] = ['Meeting', 'Call'].map((t) => [...document.querySelectorAll('.block')].find((e) => e.textContent.includes(t)).getBoundingClientRect()); return a.right <= b.left + 2 || b.right <= a.left + 2; })()`);
  check('what overlaps stands side by side', side);
  // Where the day is opened depends on the time: at night the morning is out of sight.
  await app.js(`(() => { const b = document.querySelector('[data-block="${meeting}"]'), box = b.closest('.hours'); box.scrollTop += b.getBoundingClientRect().top - box.getBoundingClientRect().top - 100; })()`);
  const column = await app.box(`.column[data-drop="${day(0)}"]`);
  const block = await app.box(`[data-block="${meeting}"]`);
  await carry(`[data-block="${meeting}"]`, { x: block.x, y: block.y }, 96);
  await until('carrying a block two hours down changes its time', async () => (await task(meeting)).due === `${day(0)}T12:00`);
  const grip = await app.box(`[data-block="${meeting}"] .grip`);
  await app.mouse('mouseMoved', grip.x, grip.y);
  await app.mouse('mousePressed', grip.x, grip.y);
  for (const dy of [8, 16, 24]) await app.mouse('mouseMoved', grip.x, grip.y + dy, { buttons: 1 });
  await app.mouse('mouseReleased', grip.x, grip.y + 24);
  await until('stretching it changes the estimate', async () => (await task(meeting)).estimate_min === 75);
  check('and does not open the task', !(await app.js(`!!document.querySelector('.details')`)));
  await app.mouse('mousePressed', column.x, block.t + 240);
  await app.mouse('mouseReleased', column.x, block.t + 240);
  await app.wait(`document.querySelector('dialog[open] .add')`);
  await app.type('At that hour');
  await app.key('Enter');
  await app.key('Escape');
  await until('a click on an hour writes a task for it', async () => /T15:00$/.test((await app.rpc('search_tasks', { query: 'At that hour' })).tasks[0]?.due));
  await sleep(250);
  await shot('week');
  await press('Month');
  await app.wait(`document.querySelectorAll('.cell').length === 42`);
  await sleep(200);
  await carry(`.cell [data-block="${draft}"]`, `.cell[data-drop="${day(0)}"] .number`);
  await until('days can be changed in the month too', async () => (await task(draft)).due === day(0));
  await shot('month');

  // Boards
  await go('Boards', 'main .empty');
  await press('Kanban');
  await app.wait(`document.querySelectorAll('.panels section').length === 3 && document.querySelector('.panels .card')`);
  await carry(`[data-card="${draft}"] .title`, `.panels [data-drop="1"] header`);
  await until('a panel gives its tag', async () => (await task(draft)).tags?.includes('in progress'));
  // It is taken once it lies still in its new column.
  await still(`[data-card="${draft}"]`);
  await carry(`[data-card="${draft}"] .title`, `.panels [data-drop="2"] header`);
  await until('the last one completes', async () => (await task(draft)).done === true);
  await still(`[data-card="${draft}"]`);
  await carry(`[data-card="${draft}"] .title`, `.panels [data-drop="0"] header`);
  await until('and back to the start takes both off', async () => !(await task(draft)).done && !(await task(draft)).tags);
  await shot('board');
  await app.js(`document.querySelector('.boards .bar .icon-button').click()`);
  await choose('Edit');
  await app.wait(`document.querySelectorAll('dialog[open] fieldset').length === 3`);
  await shot('board-edit');
  await press('Add a column');
  await press('Save');
  await until('a panel can be added', () => app.js(`document.querySelectorAll('.panels section').length === 4`));

  // Habits
  await go('Habits', 'main .empty');
  await press('New habit');
  await app.wait(`document.querySelector('dialog[open] .picks')`);
  await app.type('Water');
  await app.js(`(() => { const i = document.querySelector('dialog[open] [role=spinbutton]'); i.value = '\u06f2'; i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await press('Save');
  await app.wait(`document.querySelectorAll('.row .day').length === 7`);
  await app.click('.row .day:last-child');
  await until('a tap counts', () => app.js(`document.querySelector('.row .day:last-child').textContent.trim() === '1'`));
  await app.click('.row .day:last-child');
  await until('up to the goal', () => app.js(`document.querySelector('.row .day:last-child').classList.contains('met')`));
  await app.rpc('manage_habits', { create: [{ title: 'Read', kind: 'time', goal: 10 }] });
  await app.wait(`document.querySelectorAll('.page li').length === 2`);
  await press('Start the stopwatch');
  await until('a stopwatch runs', () => app.js(`!!document.querySelector('.row .clock')`));
  await sleep(1100);
  await press('Stop the stopwatch');
  await until('and stops', () => app.js(`!document.querySelector('.row .clock')`));
  await app.click('.row .name');
  await until('a year of it can be seen', () => app.js(`document.querySelectorAll('.map [data-day]').length > 360`));
  await shot('habits');
  await app.click('.row .icon-button[aria-haspopup], .row .icon-button');
  await choose('Archive');
  await until('a habit can be put away', () => app.js(`document.querySelectorAll('.page .row').length === 1 && !!document.querySelector('.page .old')`));
  await app.click('.page .old');
  await app.wait(`document.querySelector('.put-away .button')`);
  await app.click('.put-away .button');
  await until('and brought back', () => app.js(`document.querySelectorAll('.page .row').length === 2 && !document.querySelector('.page .old')`));

  // Notes
  await go('Notes', '.note.new textarea');
  await app.click('.note.new textarea');
  await app.type('Remember the milk');
  await app.key('Escape');
  await until('a note is kept', async () => (await app.rpc('manage_notes', {})).notes[0]?.content === 'Remember the milk');

  // History
  await go('History', '.chart');
  // On a Monday the two hours of yesterday are in the week before.
  await until('the week has its hours', () => app.js(`[...document.querySelectorAll('.slot')].some((e) => /${new Date().getDay() === 1 ? '50m' : '2h'}/.test(e.getAttribute('aria-label')))`));
  await app.hover('.slot:last-child');
  await until('a column says its number', () => app.js(`!!document.querySelector('.tip')`));
  await press('Year');
  await until('a year is shown by month', () => app.js(`document.querySelectorAll('.slot').length === 12`));
  await shot('stats');
  await press('Worklog');
  await app.wait(`document.querySelectorAll('.entry').length >= 5`);
  await app.click('.entry .field');
  await app.key('KeyA', 2);
  await app.type('1h 5m');
  await app.key('Enter');
  await until('time can be corrected', async () => (await app.rpc('get_worklog', {})).entries.find((x) => x.day === day(0))?.spent_min === 65);
  await shot('worklog');
  await press('Save as CSV');
  const csv = join(root, '.cache/ui-check-plan/worklog.csv');
  await until('and saved as a file', () => existsSync(csv) && readFileSync(csv, 'utf8').includes(`${day(0)},"Website","Draft",65`));

  // End of the day
  await app.rpc('update_tasks', { tasks: [{ id: draft, done: true }] });
  await app.js(`document.querySelector('nav .link').click()`);
  await app.wait(`document.querySelector('.finish')`);
  await press('Finish the day');
  await app.wait(`document.querySelector('.moods')`);
  await press('Good');
  await app.click('.page textarea');
  await app.type('Went well');
  await app.key('Escape');
  await until('a day can be written down', async () => (await app.rpc('get_worklog', {})).days[0]?.note === 'Went well' && (await app.rpc('get_worklog', {})).days[0].mood === 4);
  await shot('endday');
  await press('All to tomorrow');
  await until('what is left goes to tomorrow', async () => (await app.rpc('get_view', { view: 'today' })).tasks.length === 0);
  check('at the same time of the day', (await task(meeting)).due === `${day(1)}T12:00`, (await task(meeting)).due);
  await app.js(`document.querySelector('.finish .primary').click()`);
  await until('finishing archives what is done', async () => (await app.rpc('search_tasks', { archived: true })).total === 1 && (await app.js(`document.querySelector('header h1').textContent`)) === 'Today');

  await go('History', '.page .bar');
  await press('Archive');
  await until('the archive has it', () => app.js(`document.querySelector('.entry')?.textContent.includes('Draft')`));
  await press('Restore');
  await until('and gives it back', async () => (await app.rpc('search_tasks', { archived: true })).total === 0);
  await app.rpc('delete_tasks', { ids: [old] });
  await sleep(200);
  await press('Trash');
  await app.wait(`[...document.querySelectorAll('main button')].some((e) => e.textContent.trim() === 'Empty the trash')`, 'a full trash');
  await app.click('.tools .field');
  await app.type('zz');
  await until('the trash can be searched', () => app.js(`document.querySelector('.none')?.textContent.includes('Nothing')`));
  await app.key('KeyA', 2);
  await app.key('Backspace');
  await until('and is whole again without leaving the field', () => app.js(`!!document.querySelector('.entry') && document.activeElement.matches('.tools .field')`));
  await press('Empty the trash');
  await app.wait(`document.querySelector('dialog[open]')`);
  check('emptying the trash asks first', (await app.rpc('search_tasks', { in_trash: true })).total === 1);
  await press('Delete for good');
  await until('and then does it', async () => (await app.rpc('search_tasks', { in_trash: true })).total === 0);
  await until('an empty trash has nothing to search', () => app.js(`!document.querySelector('.tools') && !!document.querySelector('.none')`));

  // A screen that is only looked at asks for nothing, or it would keep the computer busy.
  await app.js(`(() => { window.asked = 0; const f = window.fetch; window.fetch = function (...a) { asked++; return f.apply(this, a); }; })()`);
  const busy = [];
  const links = `[...document.querySelectorAll('nav .link')]`;
  const names = await app.js(`${links}.map((e) => e.textContent.trim())`);
  for (const name of names) {
    await app.js(`${links}.find((e) => e.textContent.trim() === ${JSON.stringify(name)})?.click()`);
    await sleep(350);
    if (name === names[1]) check('the counting of requests works', (await app.js('asked')) > 0);
    await app.js('asked = 0');
    await sleep(350);
    const asked = await app.js('asked');
    if (asked > 1) busy.push(`${name}: ${asked}`);
    if (await app.js(`!!document.querySelector('dialog[open]')`)) await app.key('Escape');
  }
  check('there were screens to look at', names.length > 9, names.join(', '));
  check('screens at rest ask for nothing', !busy.length, busy.join(', '));

  // The other language, in a narrow window
  await app.rpc('set_settings', { language: 'fa', calendar: 'jalali', week_start: 6, theme: 'light' });
  await app.send('Page.reload');
  await app.wait(`document.documentElement.dir === 'rtl' && document.querySelector('nav .link')`);
  await sleep(400);
  const views = await app.js(`document.querySelectorAll('nav .link').length`);
  const wide = [];
  for (const [i, name] of [[3, 'planner'], [4, 'week'], [5, 'board'], [6, 'habits'], [8, 'stats']]) {
    await app.js(`document.querySelectorAll('nav .lists .link')[${i}].click()`);
    await sleep(450);
    await shot(`fa-${name}`);
  }
  await app.send('Emulation.setDeviceMetricsOverride', { width: 420, height: 640, deviceScaleFactor: 1, mobile: false });
  for (let i = 0; i < 9; i++) {
    await app.js(`document.querySelectorAll('nav .lists .link')[${i}].click()`);
    await sleep(250);
    if (!(await app.js(`document.documentElement.scrollWidth <= 420 && document.querySelector('.scroll').scrollWidth <= document.querySelector('.scroll').clientWidth`))) wide.push(i);
  }
  check('nothing sticks out of a narrow window', views > 8 && !wide.length, `screens ${wide}`);
  await app.send('Emulation.clearDeviceMetricsOverride');

  // Titles of both languages in both languages, and names of days in columns
  const FA = '\u0646\u0648\u0634\u062a\u0646 \u0645\u062a\u0646 \u0635\u0641\u062d\u0647';
  const long = (s) => Array(7).fill(s).join(' ');
  const titles = ['Both sides', FA, long('Many words'), long(FA)];
  const made = await app.rpc('add_tasks', { tasks: titles.map((title, i) => ({ title, due: i ? 'today' : `${day(0)}T09:00`, deadline: day(1), notes: `- [ ] ${title}\n- ${FA}\n- Plain`, subtasks: [{ title: FA }, { title: 'Below' }] })) });
  await app.rpc('manage_habits', { create: titles.map((title) => ({ title })) });
  // Every line of a title begins (or ends, against its own direction) where
  // the box of the title begins in the direction of what is around it.
  const astray = () => app.js(`[...document.querySelectorAll('main .own-dir, aside .own-dir, .details .own-dir')].filter((e) => {
    const around = getComputedStyle(e.parentElement), own = getComputedStyle(e);
    if (!e.offsetWidth || !e.textContent.trim() || around.textAlign === 'center' || own.display === 'inline' || e.scrollWidth > e.clientWidth) return false;
    const range = document.createRange(); range.selectNodeContents(e);
    const box = e.getBoundingClientRect(), rtl = around.direction === 'rtl';
    const edge = rtl ? box.right - parseFloat(own.paddingRight) : box.left + parseFloat(own.paddingLeft);
    return [...range.getClientRects()].filter((r) => r.width > 1).some((r, i, all) => {
      const line = all.filter((o) => Math.abs(o.top - r.top) < 6);
      return Math.abs((rtl ? Math.max(...line.map((o) => o.right)) : Math.min(...line.map((o) => o.left))) - edge) > 6;
    });
  }).map((e) => e.className + ': ' + e.textContent.slice(0, 30))`);
  const DAYS = '.head .week > span, .month > .name, .top .head > button:first-child, .chart .names > span';
  const collide = () => app.js(`(() => {
    const all = [...document.querySelectorAll(${JSON.stringify(DAYS)})].map((e) => { const r = document.createRange(); r.selectNodeContents(e); const b = r.getBoundingClientRect(); return { l: b.left, r: b.right, w: b.width, text: e.textContent.trim() }; }).filter((x) => x.w).sort((a, b) => a.l - b.l);
    return { n: all.length, bad: all.filter((x, i) => i && x.l < all[i - 1].r + 3).map((x) => x.text) };
  })()`);
  const screen = (i, what) => app.js(`document.querySelectorAll('nav .lists .link')[${i}].click()`).then(() => app.wait(`document.querySelector('${what}')`)).then(() => sleep(350));
  const radio = (i) => app.js(`[...document.querySelectorAll('main [role=radiogroup] [role=radio]')].at(${i}).click()`).then(() => sleep(300));
  for (const language of ['fa', 'en']) {
    await app.rpc('set_settings', { language });
    await app.send('Page.reload');
    await app.wait(`document.documentElement.lang === '${language}' && document.querySelector('nav .link')`);
    await sleep(400);
    const off = [];
    const look = async (name) => off.push(...(await astray()).map((x) => `${name}, ${x}`));
    for (const [i, name, what] of [[0, 'today', '[data-id]'], [3, 'planner', '.card'], [5, 'board', '.card'], [6, 'habits', '.row']]) {
      await screen(i, what);
      await look(name);
      await shot(`sides-${language}-${name}`);
    }
    await screen(0, '[data-id]');
    for (const [i, id] of made.tasks.map((x) => x.id).entries()) {
      await app.click(`[data-id="${id}"] .title`);
      await app.wait(`document.querySelector('.details .markdown li')`);
      await sleep(250);
      await look(`details ${i}`);
      if (!(await app.js(`getComputedStyle(document.querySelector('.details .title textarea')).textAlign === '${language === 'fa' ? 'right' : 'left'}'`))) off.push(`details ${i}, the title`);
      if (i === 0 || i === 3) await shot(`sides-${language}-details-${i}`);
    }
    await app.key('Escape');
    check(`${language}: titles stay next to their boxes`, !off.length, off.join(' | '));
    const hit = [];
    for (const width of [1100, 760, 420]) {
      await app.send('Emulation.setDeviceMetricsOverride', { width, height: 720, deviceScaleFactor: 1, mobile: false });
      await sleep(200);
      const see = async (name, n) => {
        const { n: seen, bad } = await collide();
        if (seen < n || bad.length) hit.push(`${name} at ${width}: ${seen} ${bad}`);
        await shot(`days-${language}-${name}-${width}`);
      };
      await screen(6, '.head .week');
      await see('habits', 7);
      const apart = await app.js(`(() => { const x = (s) => [...document.querySelectorAll(s)].map((e) => { const b = e.getBoundingClientRect(); return b.left + b.width / 2; }); const head = x('.head .week > span'); return x('.row .day').filter((d, i) => Math.abs(d - head[i % 7]) > 2).length; })()`);
      if (apart) hit.push(`habits at ${width}: ${apart} boxes are not below their day`);
      await screen(4, '.calendar');
      await radio(1);
      await see('week', 7);
      const cut = await app.js(`[...document.querySelectorAll('.block .own-dir')].filter((e) => {
        const r = document.createRange(), box = e.parentElement.getBoundingClientRect(); r.setStart(e.firstChild, 0); r.setEnd(e.firstChild, 1);
        const c = r.getBoundingClientRect(); return c.left < box.left || c.right > box.right;
      }).map((e) => e.textContent)`);
      if (cut.length) hit.push(`week at ${width}: ${cut} without a beginning`);
      await radio(2);
      await see('month', 7);
      await radio(1);
      await screen(8, '.chart');
      await radio(0);
      await see('chart', 7);
      await radio(2);
      await see('year', 3);
    }
    await app.send('Emulation.clearDeviceMetricsOverride');
    check(`${language}: names of days and months do not run into each other`, !hit.length, hit.join(' | '));
  }
  check('no errors in the console', !app.problems.length, app.problems.join('\n').slice(0, 900));
} catch (e) {
  await shot('failed').catch(() => {});
  check('ran to the end', false, e.message);
} finally {
  await app.close();
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exitCode = failed.length ? 1 : 0;
