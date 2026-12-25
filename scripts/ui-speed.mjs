// How the Today screen behaves with many tasks.
//   node scripts/ui-speed.mjs [count] [debug]
import { launch, sleep } from './ui-drive.mjs';

const count = Number(process.argv[2] ?? 500);
const app = await launch({ name: 'ui-speed', port: 9361, profile: process.argv[3] ?? 'release' });
try {
  await app.rpc('set_settings', { language: 'en', theme: 'light' });
  for (let i = 0; i < count; i += 100) {
    const tasks = Array.from({ length: Math.min(100, count - i) }, (_, k) => ({ title: `Task number ${i + k}`, due: 'today', estimate_min: 5 + (k % 7) * 10, tags: [`tag${k % 5}`] }));
    await app.rpc('add_tasks', { tasks });
  }
  await app.wait(`document.querySelectorAll('[data-id]').length === ${count}`);
  await sleep(1500);
  const frames = `new Promise((done) => {
    const box = document.querySelector('.scroll'), times = [];
    let last = performance.now(), end = last + 3000, down = 1;
    const step = (now) => {
      times.push(now - last); last = now;
      box.scrollTop += 30 * down;
      if (box.scrollTop + box.clientHeight >= box.scrollHeight - 1 || box.scrollTop <= 0) down = -down;
      now < end ? requestAnimationFrame(step) : done(times.slice(2).sort((a, b) => a - b));
    };
    requestAnimationFrame(step);
  })`;
  const t = await app.js(frames);
  console.log(`scrolling ${count} tasks: ${(1000 / (t.reduce((a, b) => a + b) / t.length)).toFixed(0)} fps, 99% of frames under ${t[Math.floor(t.length * 0.99)].toFixed(1)} ms, worst ${t.at(-1).toFixed(1)} ms`);
  await app.js(`document.querySelector('.scroll').scrollTop = 0`);
  const ms = await app.js(`(async () => {
    const first = document.querySelector('[data-tasks] .check'), id = first.closest('[data-id]').dataset.id, t = performance.now();
    first.click();
    while (!document.querySelector('[data-id="' + id + '"]')?.closest('section')?.matches('[aria-label="Completed tasks"]')) await new Promise((r) => requestAnimationFrame(r));
    return performance.now() - t;
  })()`);
  console.log(`ticking one off until it is in Done: ${ms.toFixed(0)} ms, of which 260 ms are the animation`);
} finally {
  await app.close();
}
