// Measures an installed test build on the connected phone: how fast it starts,
// how much memory it takes, how smooth it scrolls and what it does at rest.
//   node scripts/android-measure.mjs [package] [activity]
import { adb, phone, sh, sleep, TRIAL } from './android-adb.mjs';

const app = process.argv[2] ?? TRIAL;
const activity = process.argv[3] ?? 'app.caliper.MainActivity';
if (!/^app\.caliper\.android\.(trial|lab)$/.test(app)) throw new Error('Only a test build is measured.');

const middle = (list) => list.toSorted((a, b) => a - b)[Math.floor(list.length / 2)];
const out = {};
console.log(phone(), app);
if (!sh('dumpsys power | grep mWakefulness=').includes('Awake') || sh('dumpsys window | grep isKeyguardShowing=').includes('=true')) throw new Error('Turn the screen on and unlock the phone.');
// As it is held now, not as it was built.
const [width, height] = sh('dumpsys window displays | grep -m1 cur=').match(/cur=(\d+)x(\d+)/).slice(1).map(Number);

/** The app's own processes and the web view's, which Android runs for it.
    Other apps have such processes too; whose they are is in their user: u0a39i364
    belongs to the app that is u0a39. */
function processes() {
  const all = [...sh('dumpsys activity processes | grep "APP\\* UID"').matchAll(/ (\d+):(\S+)\/(u\d+a\d+)(i\S*)?\}/g)];
  const own = all.filter(([, , name, , isolated]) => name === app && !isolated);
  const user = own[0]?.[3];
  const web = all.filter(([, , , of, isolated]) => user && of === user && isolated);
  return { own: own.map((p) => p[1]), web: web.map((p) => p[1]) };
}
const pss = (pid) => Number(/TOTAL PSS:\s+(\d+)/.exec(sh(`dumpsys meminfo ${pid}`))?.[1] ?? /TOTAL\s+(\d+)/.exec(sh(`dumpsys meminfo ${pid}`))?.[1] ?? 0) / 1024;
function memory() {
  const { own, web } = processes();
  const [a, b] = [own, web].map((list) => list.reduce((sum, pid) => sum + pss(pid), 0));
  return { app: Math.round(a), web: Math.round(b), total: Math.round(a + b) };
}
/** Processor time used so far, in ms. */
const work = () => Object.values(processes()).flat().reduce((sum, pid) => {
  const f = sh(`cat /proc/${pid}/stat 2>/dev/null`).split(') ')[1]?.split(' ');
  return sum + (f ? (Number(f[11]) + Number(f[12])) * 10 : 0);
}, 0);

const start = () => {
  adb('logcat', '-c');
  return sh(`am start -W -n ${app}/${activity}`);
};
const drawn = async () => {
  for (let i = 0; i < 40; i++) {
    const m = new RegExp(`Fully drawn ${app.replaceAll('.', '\\.')}/\\S+: \\+(?:(\\d+)s)?(\\d+)ms`).exec(adb('logcat', '-d', '-s', 'ActivityTaskManager'));
    if (m) return Number(m[1] ?? 0) * 1000 + Number(m[2]);
    await sleep(100);
  }
  return NaN;
};

// The first start also makes the sample data and what the system prepares once.
start();
await sleep(4000);
const cold = [];
for (let i = 0; i < 5; i++) {
  sh(`am force-stop ${app}`);
  await sleep(800);
  start();
  cold.push(await drawn());
  await sleep(500);
}
out['cold start, ms'] = `${middle(cold)} (${cold.join(', ')})`;
await sleep(3000);
out['memory open, MB'] = memory();

sh(`dumpsys gfxinfo ${app} reset`);
const x = width >> 1;
for (let i = 0; i < 12; i++) sh(`input swipe ${x} ${Math.round(height * (i % 6 < 3 ? 0.75 : 0.35))} ${x} ${Math.round(height * (i % 6 < 3 ? 0.35 : 0.75))} 160`);
await sleep(600);
const frames = sh(`dumpsys gfxinfo ${app}`);
const of = (what) => new RegExp(`${what}: (.*)`).exec(frames)?.[1];
out['screen, Hz'] = sh('dumpsys display').match(/renderFrameRate ([\d.]+)/)?.[1];
out['scrolling'] = { frames: of('Total frames rendered'), janky: of('Janky frames'), p50: of('50th percentile'), p95: of('95th percentile'), p99: of('99th percentile') };
out['memory after scrolling, MB'] = memory();

await sleep(2500);
const before = work();
await sleep(8000);
out['work at rest, ms in 8 s'] = work() - before;

sh('input keyevent KEYCODE_HOME');
await sleep(36_000);
out['memory away, MB'] = memory();
console.log(JSON.stringify(out, null, 2));
