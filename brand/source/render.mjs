// Draws every PNG of the kit and the setup program's pictures from the SVGs, with
// a hidden Edge window. Needs only Node and Edge.
//   node brand/source/render.mjs [part of a file name]
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const here = import.meta.dirname;
const root = resolve(here, '../..');
const page = (file, query = '') => pathToFileURL(join(here, file)).href + query;
const svg = (name, pad = '') => page('icon.html', `?svg=../svg/${name}.svg${pad && `&pad=${pad}`}`);
// Up to 32 px the icon has a simpler drawing.
const icon = (size) => (size <= 32 ? 'caliper-app-icon-small' : 'caliper-app-icon');

const jobs = [
  ...[16, 24, 32, 48, 64, 128, 256, 512, 1024].map((n) => [`brand/png/caliper-app-icon-${n}.png`, n, n, svg(icon(n))]),
  ...['on-dark', 'on-light'].flatMap((kind) => [
    [`brand/png/caliper-horizontal-${kind}-1548.png`, 1548, 376, svg(`caliper-horizontal-${kind}`)],
    [`brand/png/caliper-stacked-${kind}-712.png`, 712, 712, svg(`caliper-stacked-${kind}`)],
  ]),
  ...['black', 'white'].map((kind) => [`brand/png/caliper-mark-${kind}-512.png`, 512, 512, svg(`caliper-mark-${kind}`)]),
  ['brand/github/social-preview.png', 1280, 640, page('social-preview.html')],
  // Inno Setup takes the size nearest to the screen's scale, 100 % to 250 %.
  ...[[202, 386], [269, 515], [336, 643], [430, 824], [534, 1022]].map(([w, h]) => [`installer/images/wizard-${w}.png`, w, h, page('installer-side.html')]),
  // With some space around it, so that it does not touch the window's edges.
  ...[58, 77, 97, 124, 159].map((n) => [`installer/images/wizard-small-${n}.png`, n, n, svg('caliper-app-icon', '82')]),
  // Last: it shows the pictures above.
  ['brand/preview/kit-board.png', 1400, 1340, page('kit-board.html')],
].filter(([file]) => file.includes(process.argv[2] ?? ''));

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const profile = mkdtempSync(join(tmpdir(), 'caliper-kit-'));
const edge = spawn(
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', '--disable-gpu', '--disable-extensions', '--no-first-run', '--hide-scrollbars', '--allow-file-access-from-files', '--remote-debugging-port=9388', `--user-data-dir=${profile}`, 'about:blank'],
  { stdio: 'ignore' },
);
try {
  let tab;
  for (let i = 0; i < 60 && !tab; i++) {
    await wait(250);
    tab = (await fetch('http://127.0.0.1:9388/json').then((r) => r.json()).catch(() => [])).find((t) => t.type === 'page' && t.url === 'about:blank');
  }
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let last = 0;
  let loaded;
  const waiting = {};
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) waiting[m.id](m.result ?? m.error);
    else if (m.method === 'Page.loadEventFired') loaded?.();
  };
  const send = (method, params = {}) => new Promise((r) => { waiting[++last] = r; ws.send(JSON.stringify({ id: last, method, params })); });
  await send('Page.enable');
  await send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
  for (const [file, width, height, url] of jobs) {
    await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
    const done = new Promise((r) => (loaded = r));
    await send('Page.navigate', { url });
    await done;
    await send('Runtime.evaluate', { expression: 'document.fonts.ready.then(() => Promise.all([...document.images].map((i) => i.decode())))', awaitPromise: true });
    const out = join(root, file);
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
    console.log(file);
  }
  ws.close();
} finally {
  edge.kill();
  await wait(500);
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
}
