// Whether everybody can use the screens of the Android app: what a screen reader
// would say, room for a finger, contrast, and larger letters.
//   node scripts/phone-check-access.mjs [--built]
// Two parts that need nothing of each other run at the same time.
import { spawn } from 'node:child_process';
import { build, fill, open } from './phone-drive.mjs';
import { sleep } from './ui-drive.mjs';

const part = process.argv.find((x) => /^--part=/.test(x))?.slice(7);
if (!part) {
  if (!process.argv.includes('--built')) await build();
  const one = (p) => new Promise((ok) => spawn(process.execPath, [import.meta.filename, `--part=${p}`], { stdio: 'inherit' }).on('exit', ok));
  process.exit((await Promise.all(['en-light', 'fa-dark'].map(one))).some(Boolean) ? 1 : 0);
}

/** Runs in the page and says what is wrong in what can be seen of it. */
const LOOK = `(() => {
  const wrong = new Set();
  const top = [...document.querySelectorAll('dialog[open], [popover]:popover-open')].at(-1) ?? document.body;
  const called = (e) => (e.tagName.toLowerCase() + (typeof e.className === 'string' && e.className ? '.' + e.className.split(' ').filter((c) => !c.startsWith('svelte')).join('.') : '') + ' "' + (e.getAttribute('aria-label') ?? e.textContent).trim().slice(0, 30) + '"');
  const seen = (e) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !e.closest('[aria-hidden=true], [inert]');
  const canvas = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
  const rgba = (color) => { canvas.clearRect(0, 0, 1, 1); canvas.fillStyle = color; canvas.fillRect(0, 0, 1, 1); const [r, g, b, a] = canvas.getImageData(0, 0, 1, 1).data; return [r, g, b, a / 255]; };
  const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const light = (c) => { const [r, g, b] = c.slice(0, 3).map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const ground = (e) => { const all = []; for (; e; e = e.parentElement) { const s = getComputedStyle(e); if (s.backgroundImage !== 'none') return null; const c = rgba(s.backgroundColor); if (c[3]) all.push(c); if (c[3] === 1) break; } return all.reverse().reduce((under, c) => over(c, under), [255, 255, 255, 1]); };
  for (const e of top.querySelectorAll('button, a[href], input, textarea, select, [role=button], [role=checkbox], [role=switch], [role=tab], [tabindex="0"]')) {
    if (!seen(e)) continue;
    const field = e.matches('input, textarea, select');
    const name = (e.getAttribute('aria-label') ?? '') || document.getElementById(e.getAttribute('aria-labelledby') ?? '')?.textContent || (field ? [...(e.labels ?? [])].map((l) => l.textContent).join('') || e.placeholder : e.textContent) || e.title;
    if (!name?.trim()) wrong.add('no name: ' + called(e) + ' in ' + called(e.parentElement));
    const b = e.getBoundingClientRect();
    const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
    if (x < 0 || y < 0 || x > innerWidth || y > innerHeight || e.disabled) continue;
    // The room is what answers to the finger, not what is drawn.
    const mine = (at) => at && (e === at || e.contains(at) || at.contains(e) && at.matches('label') || at.closest('label')?.control === e);
    if (!mine(document.elementFromPoint(x, y))) continue;
    const reach = (dx, dy) => { let n = 0; while (n < 24 && mine(document.elementFromPoint(x + dx * (n + 1), y + dy * (n + 1)))) n++; return n; };
    const [w, h] = [reach(-1, 0) + reach(1, 0) + 1, reach(0, -1) + reach(0, 1) + 1];
    // A month shows its tasks as small as they are; the day has them large. What
    // is half under the edge is reached by scrolling.
    if (e.matches('.chip, .more, .check.small')) continue;
    if (Math.max(w, b.width) < 40 || Math.max(h, b.height) < 40) wrong.add('small ' + w + 'x' + h + ': ' + called(e));
  }
  const walk = document.createTreeWalker(top, NodeFilter.SHOW_TEXT);
  for (let n; (n = walk.nextNode()); ) {
    const e = n.parentElement;
    if (!n.data.trim() || !seen(e) || e.closest('svg, script, style, :disabled, [aria-disabled=true]')) continue;
    const s = getComputedStyle(e), behind = ground(e);
    if (!behind) continue;
    let faint = 1; for (let p = e; p; p = p.parentElement) faint *= Number(getComputedStyle(p).opacity);
    const c = rgba(s.color); c[3] *= faint;
    const [a, b] = [light(over(c, behind)), light(behind)];
    const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    const large = parseFloat(s.fontSize) >= 24 || (parseFloat(s.fontSize) >= 18.6 && s.fontWeight >= 700);
    if (ratio < (large ? 3 : 4.5) - 0.05) wrong.add('contrast ' + ratio.toFixed(1) + ': ' + called(e));
  }
  return [...wrong];
})()`;
/** Letters that do not fit where they are, or push the page aside. */
const FITS = `(() => {
  const wrong = new Set();
  if (document.documentElement.scrollWidth > innerWidth + 1) wrong.add('the page is wider than the phone: ' + document.documentElement.scrollWidth);
  for (const e of document.querySelectorAll('button, .label, h1, h2, h3, label')) {
    if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) || !e.textContent.trim()) continue;
    const s = getComputedStyle(e);
    if (e.scrollHeight > e.clientHeight + 3 && e.clientHeight && s.overflowY !== 'visible' && s.overflowY !== 'auto') wrong.add('cut off: ' + e.tagName + ' ' + e.className + ' "' + e.textContent.trim().slice(0, 30) + '" ' + e.scrollHeight + ' in ' + e.clientHeight);
    const b = e.getBoundingClientRect();
    if (b.width && (b.right > innerWidth + 2 || b.left < -2) && !e.closest('[data-scrolls]')) { let p = e.parentElement; while (p && !/auto|scroll|hidden|clip/.test(getComputedStyle(p).overflowX)) p = p.parentElement; if (!p || p === document.body || p.id === 'app') wrong.add('outside: ' + e.tagName + ' "' + e.textContent.trim().slice(0, 30) + '"'); }
  }
  return [...wrong];
})()`;

const [language, theme] = part.split('-');
const app = await open({ name: `access-${part}` });
const all = new Map();
let screens = 0;
const note = (where, list) => list.forEach((what) => all.set(what, [...(all.get(what) ?? []), where]));
const look = async (where) => {
  await sleep(450);
  screens++;
  note(where, await app.js(LOOK));
};
try {
  await fill(app, language, theme);
  const id = (await app.rpc('get_view', { view: 'today' })).tasks[0].id;
  const go = async (target, wait = 500) => {
    await app.js(`caliperHost.target = ${JSON.stringify(target)}`);
    await app.says('navigate', {});
    await sleep(wait);
  };
  const views = ['today', 'inbox', 'upcoming', 'planner', 'calendar', 'boards', 'habits', 'notes', 'stats', 'endday', 'focus', 'settings', 'connect'];
  for (const view of views) {
    await go({ view });
    await look(view);
  }
  await go({ view: 'today' });
  await app.tap('.dock .link:last-child');
  await look('more');
  await app.back();
  await go({ task: id }, 700);
  await look('details');
  await app.back();
  await go({ add: true }, 700);
  await look('new task');
  await app.back();

  // As Android's own setting for larger letters does it.
  await app.js(`(() => { const s = getComputedStyle(document.documentElement); for (const kind of ['size', 'high']) for (let i = 1; i < 6; i++) { const px = parseFloat(s.getPropertyValue('--' + kind + '-' + i)); if (px) document.documentElement.style.setProperty('--' + kind + '-' + i, px * 1.3 + 'px'); } })()`);
  for (const view of views) {
    await go({ view });
    note(`${view}, large`, await app.js(FITS));
  }
  await go({ task: id }, 700);
  note('details, large', await app.js(FITS));
} catch (e) {
  note('the check itself', [e.stack]);
}
// The browser asks for an icon that no web view asks for.
for (const problem of app.problems.filter((p) => !String(p).includes('404'))) note('the page', [problem]);
await app.close();
for (const [what, where] of all) console.log(`FAILED  ${part}  ${what}  (${where.slice(0, 4).join(', ')}${where.length > 4 ? ', …' : ''})`);
console.log(`${part}: ${screens} screens, ${all.size} wrong`);
process.exit(all.size ? 1 : 0);
