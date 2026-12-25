// Checks how the screens of the Android app answer a finger: node scripts/phone-check.mjs
import { build, fill, open } from './phone-drive.mjs';
import { sleep } from './ui-drive.mjs';

if (!process.argv.includes('--built')) await build();
const app = await open({ name: 'check' });
const { js, tap, drag, lift, back, says, keyboard, rpc } = app;
let good = 0;
let bad = 0;
const check = (what, ok, seen = '') => {
  ok ? good++ : bad++;
  if (!ok) console.log(`FAILED  ${what}  ${JSON.stringify(seen)}`);
};
const is = async (what, expression) => check(what, (await js(expression)) === true, await js(expression));
const row = (n) => `[data-group="today"] li:nth-child(${n})`;
const titles = () => js(`[...document.querySelectorAll('[data-group="today"] li:not([inert]) .title')].map((x) => x.textContent)`);
const sheet = `document.querySelector('.sheet.up')`;
const panel = `document.querySelector('.panel:popover-open')`;
const layers = () => js(`caliperHost.asked.filter(([x]) => x === 'layers').at(-1)?.[1].any ?? false`);

try {
  await fill(app, 'en');

  // The bar below
  await tap('.dock .link:nth-of-type(2)');
  await is('the calendar opens from the bar', `document.querySelector('h1').textContent === 'Calendar' && !!document.querySelector('.days')`);
  check('there is a way back from it', await layers());
  await back();
  await is('back leads to today', `document.querySelector('h1').textContent === 'Today'`);
  check('from today, back is for Android', !(await layers()));

  // Sheets
  await tap('.dock .link:last-child');
  await is('all screens come up', `${sheet}.querySelectorAll('.places .link').length === 9`);
  await is('the page below takes no touch', `document.querySelector('main').inert`);
  await says('back', { step: 'move', part: 0.6 });
  await is('the sheet gives way to the finger on its way back', `${sheet}.style.scale !== '' && ${sheet}.classList.contains('pulled')`);
  await says('back', { step: 'cancel' });
  await sleep(500);
  await is('and returns when it is not meant', `${sheet}.style.scale === '' && ['1', 'none'].includes(getComputedStyle(${sheet}).scale)`);
  await drag('.sheet .handle', 0, 60);
  await sleep(200);
  await is('pulled a little and slowly, it stays', `!!${sheet}`);
  await drag('.sheet .handle', 0, 420);
  await is('pulled down it goes', `!document.querySelector('.sheet')`);
  await tap('.dock .link:last-child');
  await tap({ x: 190, y: 60 });
  await is('a touch beside it closes it', `!document.querySelector('.sheet')`);

  await tap(`${row(2)} .title`);
  await is('a touch opens the details', `${sheet}.querySelector('.title textarea').value === 'Write the text of the first page'`);
  await tap('.sheet .check.small');
  await is('a subtask can be ticked there', `document.querySelectorAll('.sheet .check.small.done').length === 1`);
  await tap('.sheet .item[aria-label="Priority"]');
  await is('a menu comes over it', `!!${panel} && !!${sheet}`);
  await tap({ x: 190, y: 60 });
  await is('a touch beside the menu closes it alone', `!${panel} && !!${sheet}`);
  await back();
  await is('back closes the details', `!document.querySelector('.sheet')`);

  // Tasks under a finger
  const before = await titles();
  await drag(row(3), 0, -150);
  check('a page scrolls below a finger and nothing is lifted', (await js(`document.querySelector('.scroll').scrollTop`)) > 60 && String(await titles()) === String(before));
  await js(`document.querySelector('.scroll').scrollTop = 0`);
  await drag(row(2), 0, 0, { rest: 400, steps: 0 });
  await is('resting shows the menu', `${panel}.textContent.includes('Write the text') && !document.querySelector('.sheet')`);
  await back();
  await is('and back closes it', `!${panel}`);
  await drag(row(1), 0, 130, { rest: 400 });
  await sleep(500);
  const after = await titles();
  check('lifted, it is put down in another place', after[2] === before[0] && after[0] === before[1], after);
  check('which is kept', (await rpc('get_view', { view: 'today' })).tasks[2].title === before[0]);
  await drag(row(1), 40, 0);
  check('pushed a little, nothing happens', String(await titles()) === String(after));
  await drag(row(1), 130, 0, { wait: 1000 });
  check('pushed to where the text goes on, it is done', !(await titles()).includes(after[0]), await titles());
  await drag(row(1), -130, 0);
  await is('pushed the other way, it asks for a day', `!!${panel}.querySelector('.picker')`);
  await tap(`.panel:popover-open .quick button:nth-child(2)`);
  await sleep(400);
  check('and goes there', !(await titles()).includes(after[1]), await titles());

  // Several
  await drag(row(1), 0, 0, { rest: 400, steps: 0 });
  await js(`[...${panel}.querySelectorAll('.item')].find((x) => x.textContent.includes('Select')).id = 'pick'`);
  await tap('#pick');
  await tap(`${row(2)} .title`);
  await is('more tasks are selected by touch', `document.querySelectorAll('.row.chosen').length === 2 && !document.querySelector('.sheet')`);
  await back();
  await is('back ends that', `!document.querySelector('.bulk') && !document.querySelector('.row.chosen')`);

  // A message over the details
  await tap(`${row(1)} .title`);
  const gone = await js(`${sheet}.querySelector('.title textarea').value`);
  await tap('.sheet .top .icon-button:nth-of-type(2)');
  await sleep(200);
  await is('a deleted task takes its details with it', `!${sheet} && !!document.querySelector('.toast .undo')`);
  await tap('.toast .undo');
  await sleep(300);
  check('and can be brought back', (await titles()).includes(gone));

  // A new one
  await tap('.dock .new');
  await keyboard(300);
  await is('the line for a new task stands on the keyboard', `Math.round(document.querySelector('dialog[open]').getBoundingClientRect().bottom) === innerHeight - 300`);
  await is('the page behind stays as it is', `!document.documentElement.hasAttribute('data-typing')`);
  await app.type('Buy bread #errand');
  await tap('.send', 700);
  check('it is added', (await titles()).includes('Buy bread'), await titles());
  await app.type('Half a thought');
  await js(`Object.defineProperty(document, 'hidden', { value: true, configurable: true }); document.dispatchEvent(new Event('visibilitychange'))`);
  await app.send('Page.reload');
  await sleep(1000);
  await is('what was being written is there after the app was away', `document.querySelector('dialog[open] input').value === 'Half a thought'`);
  await tap('.send', 700);
  await app.send('Page.reload');
  await sleep(1000);
  await is('sent, it does not come again', `!document.querySelector('dialog[open]')`);
  check('and is there once', (await rpc('search_tasks', { query: 'Half a thought' })).total === 1);

  // Calendar
  await tap('.dock .link:nth-of-type(2)');
  const day = () => js(`document.querySelector('.bar strong').textContent`);
  const first = await day();
  await drag({ x: 250, y: 600 }, -120, 0);
  check('pushed aside, the next day comes', (await day()) !== first);
  const next = await day();
  await js(`Object.defineProperty(document, 'hidden', { value: true, configurable: true }); document.dispatchEvent(new Event('visibilitychange'))`);
  await app.send('Page.reload');
  await sleep(1000);
  check('it shows the same day after the app was away', (await js(`document.querySelector('.bar strong')?.textContent`)) === next);
  await drag({ x: 150, y: 600 }, 120, 0);
  check('and the one before', (await day()) === first, await day());

  // At rest
  await sleep(700);
  await js(`caliperHost.asked.length = 0`);
  await sleep(3000);
  await is('at rest nothing moves', `document.getAnimations().filter((x) => x.playState === 'running').length === 0`);
  await is('and nothing is asked for', `caliperHost.asked.length === 0`);
  check('no errors', app.problems.filter((x) => !x.includes('404')).length === 0, app.problems);
} catch (e) {
  bad++;
  console.log(e.stack);
  await app.shot('.cache/phone/failed.png');
} finally {
  await lift(0).catch(() => {});
  await app.close();
}
console.log(`${good} ok, ${bad} failed`);
process.exit(bad ? 1 : 0);
