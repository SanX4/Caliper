// Inbox, projects, tags and the days ahead, used the way a person would.
//   node scripts/ui-check-lists.mjs [debug]
import { join } from 'node:path';
import { launch, root, sleep } from './ui-drive.mjs';

const app = await launch({ name: 'ui-check-lists', port: 9352, profile: process.argv[2] ?? 'release' });
const failed = [];
const check = (name, ok, more = '') => {
  console.log(ok ? '  ok ' : 'FAIL ', name, ok ? '' : more);
  if (!ok) failed.push(name);
};
const titles = (group) => app.js(`[...document.querySelectorAll('${group ? `[data-group="${group}"]` : '[data-tasks]'} .title')].map((e) => e.textContent)`);
const until = async (name, test) => {
  for (let i = 0; i < 40; i++) {
    if (await test()) return check(name, true);
    await sleep(50);
  }
  check(name, false, JSON.stringify(await titles()));
};
const heading = () => app.js(`document.querySelector('header h1').textContent`);
const lists = () => app.rpc('get_lists');
const view = (view, id) => app.rpc('get_view', { view, id });
const place = (text) => app.js(`[...document.querySelectorAll('nav .link')].find((e) => e.textContent.includes('${text}')).click()`);
const choose = async (text) => {
  await app.wait(`document.querySelector('.panel:popover-open .item')`);
  await app.js(`[...document.querySelectorAll('.panel:popover-open .item, .panel:popover-open .tile')].find((e) => e.textContent.includes('${text}')).click()`);
};
const add = async (...texts) => {
  await app.key('KeyN');
  for (const text of texts) {
    await app.type(text);
    await app.key('Enter');
  }
  await app.key('Escape');
  await sleep(250);
};
const shot = (name) => app.shot(join(root, `.cache/shots/lists-${name}.png`));

try {
  await app.rpc('set_settings', { language: 'en', calendar: 'gregorian', theme: 'dark', week_start: 1 });
  await app.send('Page.reload');
  await sleep(500);
  app.problems.length = 0;

  await place('Inbox');
  await until('an empty inbox says so', () => app.js(`document.querySelector('.empty')?.textContent.includes('inbox is empty')`));
  await add('Loose one', 'Loose two');
  await until('new tasks go where they were written', async () => (await view('inbox')).tasks.length === 2 && (await titles()).length === 2);
  check('without a date', !(await view('inbox')).tasks[0].due);
  check('the inbox does not name itself in every row', !(await app.js(`document.querySelector('[data-tasks] .where')?.innerText.trim()`)));

  await app.click('.new-projects');
  await app.wait(`document.querySelector('dialog[open] form .field')`);
  await app.type('Garden');
  await app.click('.colors label:nth-child(4)');
  await sleep(200);
  await shot('edit');
  await app.key('Enter');
  await until('a new project opens', async () => (await heading()) === 'Garden');
  const garden = (await lists()).projects[0];
  await app.js(`[...document.querySelectorAll('nav li')].find((e) => e.textContent.includes('Garden')).dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 100, clientY: 400 }))`);
  await choose('Edit');
  await app.wait(`document.querySelector('dialog[open] .pick')`);
  await app.click('dialog[open] .pick');
  await choose('New folder');
  await app.wait(`document.querySelector('dialog[open] .folder .field')`);
  await app.type('Home');
  await app.key('Enter');
  await until('a project goes into a new folder', async () => ((l) => l.folders[0]?.title === 'Home' && l.projects[0].folder_id === l.folders[0].id)(await lists()));
  await app.wait(`document.querySelector('nav .folder')`);
  await shot('folder');
  await app.click('nav .folder');
  await until('which can be folded up', () => app.js(`!document.querySelector('nav').innerText.includes('Garden')`));
  await app.click('nav .folder');
  await until('and down', () => app.js(`document.querySelector('nav').innerText.includes('Garden')`));
  check('with its color', garden.color?.toLowerCase() === '#4caf50', JSON.stringify(garden));
  await add('Dig', 'Sow', 'Water @today', 'Weed @tomorrow');
  await until('tasks go into the project', async () => (await titles()).join() === 'Dig,Sow,Water,Weed');

  await sleep(200);
  await app.click('header .icon-button');
  await choose('New section');
  await app.wait(`document.querySelector('dialog[open] form .field')`);
  await app.type('Spring');
  await app.key('Enter');
  await until('a new section shows', () => app.js(`document.querySelector('[data-tasks]').textContent.includes('Spring')`));
  const spring = (await lists()).sections[0].id;
  const id = async (title) => (await view('project', garden.id)).tasks.find((x) => x.title === title).id;
  for (const title of ['Sow', 'Weed']) {
    await app.click(`[data-id="${await id(title)}"] .title`, 0, 'right');
    await choose('Spring');
    await until(`${title} moves to the section`, async () => (await titles(spring)).includes(title));
    await sleep(200);
  }
  const from = await app.box(`[data-id="${await id('Sow')}"] .title`);
  await app.mouse('mouseMoved', from.x, from.y);
  await app.mouse('mousePressed', from.x, from.y);
  for (let y = 0; y <= 60; y += 15) await app.mouse('mouseMoved', from.x, from.y + y, { buttons: 1 });
  await app.mouse('mouseReleased', from.x, from.y + 60);
  await until('dragging works inside a section', async () => (await view('project', garden.id)).tasks.filter((x) => x.section_id).map((x) => x.title).join() === 'Weed,Sow');
  await app.click(`[data-id="${await id('Dig')}"] .title`, 0, 'right');
  await choose('Move to the backlog');
  await until('a task can wait in the backlog, folded up', async () => (await view('project', garden.id)).tasks.find((x) => x.title === 'Dig').backlog && !(await titles()).includes('Dig'));
  await sleep(200);
  await shot('project');

  await place('Upcoming');
  await until('the days ahead are listed', async () => (await titles()).join() === 'Weed' && (await app.js(`document.querySelector('section h2').textContent.includes('Tomorrow,')`)));
  await add('Prune');
  await until('new tasks there are for tomorrow', async () => (await titles()).length === 2);
  await shot('upcoming');

  await app.click('.new-tags');
  await app.wait(`document.querySelector('dialog[open] form .field')`);
  await app.type('outside');
  await app.key('Enter');
  await until('a new tag opens', async () => (await heading()) === 'outside');
  await add('Sweep #tools');
  await until('new tasks there have the tag', async () => (await titles()).join() === 'Sweep');

  await app.click('.new-tags');
  await app.wait(`document.querySelector('dialog[open] form .field')`);
  await app.type('Outside');
  await app.key('Enter');
  await until('a name cannot be used twice', () => app.js(`document.querySelector('dialog[open] .bad')?.textContent.includes('already')`));
  await app.key('Escape');
  await sleep(250);

  await app.key('KeyK', 2);
  await app.type('dig');
  await app.wait(`document.querySelector('#palette-list li')?.textContent.includes('Dig')`);
  await app.key('Enter');
  await until('search opens a task in its project', async () => (await heading()) === 'Garden' && (await app.js(`document.querySelector('.details textarea')?.value === 'Dig'`)));

  await app.click('header .icon-button');
  await choose('Archive');
  await until('an archived project leaves the sidebar', () => app.js(`![...document.querySelectorAll('nav .link')].some((e) => e.textContent.includes('Garden'))`));
  await app.js(`document.querySelector('nav h2 [aria-pressed]').click()`);
  await until('and can be shown', () => app.js(`[...document.querySelectorAll('nav .faded')].some((e) => e.textContent.includes('Garden'))`));
  await app.click('header .icon-button');
  await choose('Take out');
  await until('and taken out again', async () => !(await lists()).projects[0].archived);
  await sleep(250);
  await app.click('header .icon-button');
  await choose('Delete');
  await until('deleting the open project goes to Today', async () => (await heading()) === 'Today');
  await app.wait(`document.querySelector('.toast .undo')`);
  await app.click('.toast:last-child .undo');
  await until('and can be undone with its tasks', async () => (await lists()).projects.length === 1 && (await view('project', garden.id)).tasks.length === 4);

  await app.send('Emulation.setDeviceMetricsOverride', { width: 420, height: 640, deviceScaleFactor: 1, mobile: false });
  await app.rpc('set_settings', { language: 'fa', calendar: 'jalali', week_start: 6 });
  await app.send('Page.reload');
  await app.wait(`document.documentElement.dir === 'rtl' && document.querySelector('header h1')`);
  await sleep(300);
  check('nothing sticks out of a narrow window', await app.js(`document.documentElement.scrollWidth <= 420 && document.querySelector('.scroll').scrollWidth <= document.querySelector('.scroll').clientWidth`));
  check('no errors in the console', !app.problems.length, app.problems.join('\n').slice(0, 900));
} catch (e) {
  await shot('failed').catch(() => {});
  check('ran to the end', false, e.message);
} finally {
  await app.close();
}
console.log(failed.length ? `${failed.length} failed` : 'all passed');
process.exitCode = failed.length ? 1 : 0;
