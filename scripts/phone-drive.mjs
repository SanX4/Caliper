// The screens of the Android app without a phone: the same files and the same
// core, in a browser without a window that takes fingers. It cannot show what
// only a phone can: its speed, its keyboard and its way back are made up here.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import { extname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { attach, freePort, root, sleep } from './ui-drive.mjs';

// Not Edge: even as a guest it signs in by itself with the account of Windows,
// and brings along everything that is synced there.
const CHROME = process.env.CHROME ?? 'C:/Program Files/Google/Chrome/Application/chrome.exe';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.png': 'image/png' };
const run = (command, args, cwd = root) =>
  new Promise((ok, no) => spawn(command, args, { cwd, stdio: ['ignore', 'ignore', 'inherit'] }).on('exit', (code) => (code ? no(new Error(`${command} ${args.join(' ')} failed`)) : ok())));

export const screens = join(root, '.cache/phone/ui');
export async function build() {
  await run(process.execPath, ['node_modules/vite/bin/vite.js', 'build', '--outDir', screens, '--emptyOutDir', '--mode', 'phone'], join(root, 'ui'));
  await run('cargo', ['build', '-q', '-p', 'caliper-mobile', '--example', 'desk']);
}

/** What app.caliper.Page and MainActivity do for the page. */
const HOST = `(() => {
  // What needs Android. A check sets other answers.
  const own = {
    open_path: () => null, phone_settings: () => null, choose_backup: () => ({ path: null }),
    copy_backup: () => ({ path: 'copy.db' }), export_worklog: () => ({ path: 'worklog.csv' }),
    take_target: () => { const target = host.target; host.target = null; return target; },
    phone_state: () => ({ quiet: false, inexact: false, held: false }),
    update_state: () => ({ can: true, step: 'none', version: null, percent: 0, problem: null, looked_ms: null, releases: 'https://github.com/SanX4/Caliper/releases' }),
    update_look: () => own.update_state(), update_install: () => true,
  };
  const host = { onmessage: null, asked: [], target: null, own, postMessage(message) {
    const end = message.indexOf('\\n'), [id, command, method] = message.slice(0, end).split(' '), body = message.slice(end + 1);
    if (command !== 'rpc') {
      host.asked.push([command, JSON.parse(body)]);
      return queueMicrotask(() => host.onmessage({ data: '+' + id + '\\nnull' }));
    }
    host.asked.push([method, JSON.parse(body)]);
    if (own[method]) return queueMicrotask(() => host.onmessage({ data: '+' + id + '\\n' + JSON.stringify(own[method](JSON.parse(body)))}));
    fetch('/rpc/' + method, { method: 'POST', body }).then((r) => r.json()).then(([value, error, change]) => {
      host.onmessage({ data: (error ? '-' : '+') + id + '\\n' + JSON.stringify(error ?? value) });
      if (change) host.onmessage({ data: '!changed\\n' + JSON.stringify(change) });
    });
  } };
  window.caliperHost = host;
  window.hostSays = (event, value) => host.onmessage({ data: '!' + event + '\\n' + JSON.stringify(value) });
  addEventListener('DOMContentLoaded', () => setTimeout(() => { hostSays('insets', { top: 34, right: 0, bottom: 15, left: 0 }); hostSays('keyboard', 0); }));
})()`;

export async function open({ name = 'phone', width = 384, height = 832, keep = false } = {}) {
  const data = join(root, '.cache/phone/data', name);
  if (!keep) rmSync(data, { recursive: true, force: true });
  mkdirSync(join(data, 'browser'), { recursive: true });

  const core = spawn(join(root, 'target/debug/examples/desk.exe'), [data], { stdio: ['pipe', 'pipe', 'inherit'] });
  const waiting = [];
  // A line that begins with "!" is news: an event and its JSON.
  let news = () => {};
  createInterface({ input: core.stdout }).on('line', (line) => (line[0] === '!' ? news(...line.slice(1).split('\t', 2)) : waiting.shift()(line)));
  const ask = (method, params) => new Promise((ok) => (waiting.push(ok), core.stdin.write(`${method} ${params}\n`)));

  const server = createServer(async (q, a) => {
    const path = new URL(q.url, 'http://x').pathname;
    if (path.startsWith('/rpc/')) {
      let body = '';
      for await (const part of q) body += part;
      return a.end(await ask(path.slice(5), body));
    }
    try {
      const file = readFileSync(join(screens, path === '/' ? 'index.html' : path));
      a.setHeader('content-type', TYPES[extname(path)] ?? 'text/html');
      a.end(path === '/' ? String(file).replace('<head>', `<head><script>${HOST}</script>`) : file);
    } catch {
      a.writeHead(404).end();
    }
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const url = `http://127.0.0.1:${server.address().port}/`;
  const rpc = async (method, params = {}) => {
    const [value, error] = JSON.parse(await ask(method, JSON.stringify(params)));
    if (error) throw new Error(`${method}: ${error.message}`);
    return value;
  };

  const port = await freePort();
  const browser = spawn(CHROME, ['--headless=new', '--disable-sync', `--remote-debugging-port=${port}`, `--user-data-dir=${join(data, 'browser')}`, `--window-size=${width},${height}`, '--no-first-run', '--disable-extensions', '--force-prefers-color-scheme=light', url], { stdio: 'ignore' });
  const driven = await attach(port).catch((e) => (browser.kill(), core.kill(), server.close(), Promise.reject(e)));
  const { send, js, box } = driven;
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: true });
  await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
  await sleep(300);

  const finger = (type, x, y) => send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
  const spot = async (to) => (typeof to === 'string' ? box(to) : to);
  const tap = async (to, wait = 420) => {
    const { x, y } = await spot(to);
    await finger('touchStart', x, y);
    await sleep(40);
    await finger('touchEnd');
    await sleep(wait);
  };
  /** A finger goes down, may rest, moves by so much, and may stay there. */
  const drag = async (to, dx, dy, { rest = 0, steps = 12, stay = false, wait = 450 } = {}) => {
    const { x, y } = await spot(to);
    await finger('touchStart', x, y);
    if (rest) await sleep(rest);
    for (let i = 1; i <= steps; i++) {
      await finger('touchMove', x + (dx * i) / steps, y + (dy * i) / steps);
      await sleep(14);
    }
    if (stay) return;
    await finger('touchEnd');
    await sleep(wait);
  };
  const lift = async (wait = 450) => (await finger('touchEnd'), await sleep(wait));
  const says = (event, value) => js(`hostSays(${JSON.stringify(event)}, ${JSON.stringify(value)})`);
  news = (event, value) => js(`hostSays(${JSON.stringify(event)}, ${value})`).catch(() => {});
  /** All the way back, as a finger from the edge or a button does it. */
  const back = async (wait = 420) => (await says('back', { step: 'done', part: 0 }), await sleep(wait));
  const keyboard = async (high) => (await says('keyboard', high), await sleep(350));

  const close = async () => {
    await send('Browser.close').catch(() => {});
    driven.detach();
    core.kill();
    server.close();
    await sleep(200);
  };
  return { ...driven, data, rpc, tap, drag, lift, says, back, keyboard, close, finger };
}

/** A life in tasks, in one of the languages. */
export async function fill(app, language = 'fa', theme = 'light') {
  const s = JSON.parse(readFileSync(join(root, 'scripts/ui-samples.json'), 'utf8'))[language];
  const persian = language === 'fa';
  await app.rpc('set_settings', { language, theme, calendar: persian ? 'jalali' : 'gregorian', week_start: persian ? 6 : 1 });
  await app.rpc('manage_projects', { create: s.projects.map((title) => ({ title })) });
  await app.rpc('add_tasks', { tasks: s.tasks });
  await app.rpc('manage_habits', { create: s.habits });
  await app.send('Page.reload');
  await sleep(900);
}
