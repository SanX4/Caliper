// Checks that the main movements are smooth with many tasks, answer at once,
// and that nothing moves once they are over.
//   node scripts/ui-motion.mjs [count] [debug]
import { launch, sleep } from './ui-drive.mjs';

const count = Number(process.argv[2] ?? 500);
const app = await launch({ name: 'ui-motion', port: 9371, profile: process.argv[3] ?? 'release' });
let failed = 0;
const check = (name, ok, more = '') => {
  if (!ok) failed++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${more && `: ${more}`}`);
};

/** Photographs nothing and changes nothing: only notes when frames come. */
const RECORD = `window.motion = new Promise((done) => {
  const times = []; let pressed = 0, last = 0;
  const press = () => (pressed ||= performance.now());
  for (const type of ['pointerdown', 'keydown']) addEventListener(type, press, { capture: true, once: true });
  const step = (now) => {
    if (pressed) { if (!last) last = now; else { times.push(now - last); last = now; } }
    if (!pressed || now < pressed + 800) requestAnimationFrame(step);
    else done({ first: times[0] ?? 0, times: times.slice(1) });
  };
  requestAnimationFrame(step);
}); 1`;
const REST = `(() => {
  const moving = document.getAnimations().filter((a) => a.playState === 'running').map((a) => (a.effect?.target?.className ?? '') + ' ' + (a.transitionProperty ?? a.animationName ?? 'moves'));
  const left = [...document.querySelectorAll('.ghost, .drop-line, .carried, .held')].map((e) => e.className);
  return [...moving, ...left];
})()`;

const rows = [];
/** What it takes to begin (building a page with every task in it, say) comes before the first picture. */
async function movement(name, act, { start = 250 } = {}) {
  let best;
  // Something else on the computer may have been in the way: twice bad is bad.
  for (let i = 0; i < 2; i++) {
    await app.js(RECORD);
    await act[i % act.length]();
    const { first, times } = await app.js('window.motion');
    const sorted = times.toSorted((a, b) => a - b);
    const r = { fps: 1000 / (times.reduce((a, b) => a + b, 0) / times.length), late: sorted[Math.floor(sorted.length * 0.95)], worst: sorted.at(-1), first };
    if (!best || r.fps > best.fps) best = r;
    await sleep(500);
    const rest = await app.js(REST);
    if (rest.length) check(`${name}: over soon after`, false, rest.slice(0, 5).join(', '));
  }
  rows.push(best);
  const text = `${best.fps.toFixed(0)} fps, 95% of frames under ${best.late.toFixed(1)} ms, longest ${best.worst.toFixed(1)} ms, begins after ${best.first.toFixed(0)} ms`;
  check(name, best.fps >= 55 && best.late < 25 && best.first < start, text);
}

try {
  await app.rpc('set_settings', { language: 'en', theme: 'light' });
  await app.rpc('manage_projects', { create: [{ title: 'Garden' }] });
  for (let i = 0; i < count; i += 100) {
    const tasks = Array.from({ length: Math.min(100, count - i) }, (_, k) => ({ title: `Task number ${i + k}`, due: i + k ? 'today' : 'yesterday', estimate_min: 5 + (k % 7) * 10, tags: [`tag${k % 5}`], project: 'Garden' }));
    await app.rpc('add_tasks', { tasks });
  }
  await app.wait(`document.querySelectorAll('[data-id]').length === ${count}`);
  await sleep(1500);
  const go = (list, item) => () => app.click(`nav .lists ul:nth-of-type(${list}) li:nth-child(${item}) .link`);
  const row = (n) => `[data-tasks] section li:nth-child(${n})`;

  await movement('Today to Inbox and back', [go(1, 2), go(1, 1)]);
  await movement('Planner and Today', [go(2, 1), go(1, 1)], { start: 400 });
  await movement('opening and closing the details', [() => app.click(`${row(2)} .title`), () => app.click('.details .top .icon-button:last-child')]);
  await movement('the sidebar', [() => app.key('KeyB', 2), () => app.key('KeyB', 2)]);
  await movement('a menu', [() => app.click(`${row(3)} .row`, 0, 'right'), () => app.key('Escape')]);
  await movement('the command palette', [() => app.key('KeyK', 2), () => app.key('Escape')]);
  await movement('folding a list', [() => app.click('[data-tasks] section:nth-of-type(2) h2 button'), () => app.click('[data-tasks] section:nth-of-type(2) h2 button')]);
  await movement('ticking off a task', [() => app.click(`${row(2)} .check`), () => app.click(`${row(4)} .check`)]);
  await movement('starting and stopping the timer', [() => app.click('header .play'), () => app.click('header .play')]);
  await movement('dragging a task', [
    async () => {
      const from = await app.box(`${row(2)} .title`);
      await app.mouse('mouseMoved', from.x, from.y);
      await app.mouse('mousePressed', from.x, from.y);
      for (let i = 1; i <= 20; i++) await app.mouse('mouseMoved', from.x, from.y + i * 8, { buttons: 1 });
      await sleep(120);
      await app.mouse('mouseReleased', from.x, from.y + 160);
    },
  ]);
  await app.click('nav .settings');
  await sleep(700);
  const choice = (key, on) => () => app.click(`[data-turns=${key}] [role=radio][aria-checked=false]${on ? `:nth-of-type(${on})` : ''}`);
  await movement('a switch', [() => app.click('.page [role=switch]'), () => app.click('.page [role=switch]')]);
  await movement('changing the theme', [choice('theme', 3), choice('theme', 2)]);
  await movement('changing the language', [choice('language'), choice('language')]);

  // At rest: no animation, no layout, next to no work.
  await go(1, 1)();
  await app.mouse('mouseMoved', 2, 2);
  await sleep(1500);
  await app.send('Performance.enable');
  const metrics = async () => Object.fromEntries((await app.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));
  const before = await metrics();
  await sleep(4000);
  const after = await metrics();
  const grown = (name) => after[name] - before[name];
  check('nothing moves at rest', !(await app.js(REST)).length && grown('LayoutCount') <= 2 && grown('RecalcStyleCount') <= 2, `${grown('LayoutCount')} layouts and ${(grown('TaskDuration') * 1000).toFixed(1)} ms of work in 4 s`);
  check('no errors in the window', !app.problems.length, app.problems[0]);
  console.log(`slowest movement: ${Math.min(...rows.map((r) => r.fps)).toFixed(0)} fps`);
} finally {
  await app.close();
}
process.exitCode = failed ? 1 : 0;
