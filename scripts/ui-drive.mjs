// Runs the real, packaged app on a throwaway database and drives its window
// through the WebView's debugging port. Used by the UI checks and screenshots.
import { spawn, execFileSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';
import { appExe, cliExe, envName } from './product.mjs';

export const root = resolve(import.meta.dirname, '..');
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Windows and its virtual machines keep changing blocks of ports to
    themselves, so none is taken for granted. */
export const freePort = () => new Promise((ok) => {
  const server = createServer().listen(0, '127.0.0.1', () => {
    const { port } = server.address();
    server.close(() => ok(port));
  });
});

export async function launch({ name = 'ui', profile = 'release', keep = false, more = {} } = {}) {
  const data = join(root, '.cache', name);
  if (!keep) rmSync(data, { recursive: true, force: true });
  mkdirSync(data, { recursive: true });
  const bin = join(root, 'target', profile);
  const port = await freePort();
  const env = {
    ...process.env,
    [envName('DATA_DIR')]: data,
    ...more,
    // On the other monitor, without taking the focus.
    [envName('TEST_WINDOW')]: '1',
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} ${process.env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS ?? ''}`,
  };
  const child = spawn(join(bin, appExe), [], { env, stdio: 'ignore' });
  const driven = await attach(port).catch((e) => {
    child.kill();
    throw e;
  });
  const cli = (...args) => execFileSync(join(bin, cliExe), args, { env, encoding: 'utf8' });
  const call = (method, params = {}) => JSON.parse(cli('call', method, JSON.stringify(params)));
  const rpc = (method, params = {}) =>
    driven.js(`window.__TAURI_INTERNALS__.invoke('rpc', ${JSON.stringify({ method, params })})
      .catch((e) => { throw new Error(${JSON.stringify(method)} + ': ' + (e.message ?? e)); })`);
  const close = async () => {
    driven.detach();
    child.kill();
    await sleep(300);
  };
  return { ...driven, pid: child.pid, data, cli, call, rpc, close };
}

/** Drives the page behind a debugging port. */
export async function attach(port) {
  let page;
  for (let i = 0; i < 80 && !page; i++) {
    await sleep(100);
    const list = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).catch(() => []);
    page = list.find((x) => x.type === 'page' && !x.url.startsWith('about:'));
  }
  if (!page) throw new Error('the window did not open');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = no)));
  let last = 0;
  const waiting = new Map();
  const problems = [];
  /** What to do with other messages of the page, by their names. */
  const events = new Map();
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) {
      const [ok, no] = waiting.get(m.id);
      waiting.delete(m.id);
      m.error ? no(new Error(m.error.message)) : ok(m.result);
    } else if (events.has(m.method)) {
      events.get(m.method)(m.params);
    } else if (m.method === 'Runtime.exceptionThrown') {
      const d = m.params.exceptionDetails;
      problems.push(d.exception?.description ?? d.text);
    } else if (m.method === 'Runtime.consoleAPICalled' && /error|warn/.test(m.params.type)) {
      problems.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
    } else if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') {
      problems.push(m.params.entry.text);
    }
  };
  const send = async (method, params = {}) => {
    // A reload cuts off what the page is just asking for, which it would report.
    if (method === 'Page.reload') await sleep(250);
    return new Promise((ok, no) => {
      waiting.set(++last, [ok, no]);
      ws.send(JSON.stringify({ id: last, method, params }));
    });
  };
  await send('Runtime.enable');
  await send('Log.enable');
  // The window never has the focus, but the page must behave as if it did.
  await send('Emulation.setFocusEmulationEnabled', { enabled: true });

  const js = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  const wait = async (expression, what = expression) => {
    for (let i = 0; i < 60; i++) {
      const v = await js(expression).catch(() => null);
      if (v) return v;
      await sleep(50);
    }
    throw new Error(`waited in vain for: ${what}`);
  };
  await wait(`(window.__TAURI_INTERNALS__ ?? window.caliperHost) && document.querySelector('header')`, 'the first screen');
  /** Where something is. Nobody can aim at what is still on its way, so it is
      waited for until it stands in the same place for two pictures. */
  const box = (selector) =>
    wait(`(async () => { const e = document.querySelector(${JSON.stringify(selector)}); if (!e) return null;
      const at = () => { const b = e.getBoundingClientRect(); return b.x + ' ' + b.y + ' ' + b.width; };
      const was = at(); await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      if (!e.isConnected || at() !== was) return null;
      const b = e.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2, w: b.width, h: b.height, l: b.x, t: b.y }; })()`, selector);
  const mouse = (type, x, y, more = {}) =>
    send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' && !more.buttons ? 'none' : 'left', clickCount: type === 'mouseMoved' ? 0 : 1, ...more });
  const click = async (selector, modifiers = 0, button = 'left') => {
    const b = await box(selector);
    await mouse('mouseMoved', b.x, b.y, { modifiers });
    await mouse('mousePressed', b.x, b.y, { modifiers, button });
    await mouse('mouseReleased', b.x, b.y, { modifiers, button });
    await sleep(60);
  };
  const hover = async (selector) => {
    const b = await box(selector);
    await mouse('mouseMoved', b.x, b.y);
  };
  const type = (text) => send('Input.insertText', { text });
  const CODES = { Backspace: 8, Enter: 13, Escape: 27, ' ': 32, ArrowUp: 38, ArrowDown: 40, Delete: 46, Tab: 9 };
  /** key('KeyK', 2): modifiers are alt 1, ctrl 2, shift 8. */
  const key = async (k, modifiers = 0) => {
    const letter = /^Key(.)$/.exec(k)?.[1];
    const params = {
      key: letter ? letter.toLowerCase() : k,
      code: k === ' ' ? 'Space' : k,
      windowsVirtualKeyCode: letter ? letter.charCodeAt(0) : CODES[k],
      modifiers,
      ...(modifiers & 3 ? {} : k === 'Enter' ? { text: '\r' } : letter ? { text: letter.toLowerCase() } : k === ' ' ? { text: ' ' } : {}),
    };
    await send('Input.dispatchKeyEvent', { type: params.text ? 'keyDown' : 'rawKeyDown', ...params });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...params, text: undefined });
    await sleep(60);
  };
  const shot = async (file) => {
    const { data } = await send('Page.captureScreenshot', { format: 'png' });
    mkdirSync(resolve(file, '..'), { recursive: true });
    writeFileSync(file, Buffer.from(data, 'base64'));
  };
  return { send, js, wait, box, mouse, click, hover, type, key, shot, detach: () => ws.close(), problems, events };
}
