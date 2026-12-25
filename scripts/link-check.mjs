// The packaged Windows app and the screens of the Android app get to know each
// other and have the same tasks: node scripts/link-check.mjs [--built]
// Both are on this computer and talk over 127.0.0.1.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { join } from 'node:path';
import { cliExe, envName } from './product.mjs';
import { build, open } from './phone-drive.mjs';
import { launch, root, sleep } from './ui-drive.mjs';

if (!process.argv.includes('--built')) await build();
let good = 0;
let bad = 0;
const check = (what, ok, seen = '') => {
  ok ? good++ : bad++;
  if (!ok) console.log(`FAILED  ${what}  ${JSON.stringify(seen)}`);
};
const until = async (what, seen, wanted = (x) => x === true, times = 60) => {
  let last;
  for (let i = 0; i < times; i++) {
    last = await seen().catch((e) => e.message);
    if (wanted(last)) return check(what, true);
    await sleep(50);
  }
  check(what, false, last);
};

const [pc, phone] = await Promise.all([launch({ name: 'link-pc', port: 9490 }), open({ name: 'link', port: 9492 })]);
const shot = (app, name) => app.shot(join(root, `.cache/shots/link-${name}.png`));
// Names stand between marks that keep their direction.
const says = (app, text) => () => app.js(`document.body.innerText.replace(/[\\u2066-\\u2069]/g, '').includes(${JSON.stringify(text)})`);
const titles = async (app) => (await app.rpc('search_tasks', { query: '' })).tasks.map((t) => t.title).sort().join();
const add = async (app, title) => (await app.rpc('add_tasks', { tasks: [{ title, due: 'today' }] })).tasks[0].id;
const press = async (app, text) => {
  await app.wait(`(() => { document.querySelector('#here')?.removeAttribute('id'); const e = [...document.querySelectorAll('button')].filter((b) => b.offsetParent || b.closest('dialog, [popover]')).findLast((b) => b.textContent.trim() === ${JSON.stringify(text)}); if (e) { e.id = 'here'; e.scrollIntoView({ block: 'center' }); } return !!e; })()`, `a button called ${text}`);
  await (app.tap ?? app.click)('#here');
};

// What an AI does goes through the command line that the AI starts.
const ai = spawn(join(root, 'target/release', cliExe), ['mcp'], { env: { ...process.env, [envName('DATA_DIR')]: pc.data }, stdio: ['pipe', 'pipe', 'ignore'] });
const answers = new Map();
createInterface({ input: ai.stdout }).on('line', (line) => {
  const m = JSON.parse(line);
  answers.get(m.id)?.(m.result);
});
let last = 0;
const send = (method, params) => new Promise((ok) => (answers.set(++last, ok), ai.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: last, method, params }) + '\n')));
const tool = async (name, args) => JSON.parse((await send('tools/call', { name, arguments: args })).content[0].text);

try {
  await send('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'claude-ai', version: '1' } });
  for (const app of [pc, phone]) {
    await app.rpc('set_settings', { language: 'en', theme: 'light', calendar: 'gregorian', week_start: 1 });
    await app.send('Page.reload');
  }
  await sleep(900);
  await add(pc, 'From the computer');
  await add(phone, 'From the phone');

  // Getting to know each other
  await pc.js(`[...document.querySelectorAll('nav button')].find((b) => b.textContent.trim() === 'Settings').click()`);
  await press(pc, 'Show the code');
  await until('the computer shows a code', () => pc.js(`!!document.querySelector('dialog svg path')?.getAttribute('d')`));
  await sleep(500);
  await shot(pc, 'pc-code');
  const { code, uri } = (await pc.rpc('link_state')).invite;
  check('the link has the code and an address', /^caliper:\/\/pair\?c=[0-9A-Z]{12}&a=127\.0\.0\.1:\d+$/.test(uri), uri);
  const link = new URL(uri);

  await phone.js(`caliperHost.target = ${JSON.stringify({ view: 'connect' })}`);
  await phone.says('navigate', {});
  await until('the phone explains itself', says(phone, 'Or type it here'));
  await sleep(500);
  await shot(phone, 'phone-code');
  await phone.js(`caliperHost.target = ${JSON.stringify({ view: 'connect', code: link.searchParams.get('c'), addresses: link.searchParams.get('a') })}`);
  await phone.says('navigate', {});
  await until('a scanned code is filled in', () => phone.js(`document.querySelector('form input').value`), (v) => v === code);
  await sleep(300);
  check('and does nothing by itself', (await phone.rpc('link_state')).joining === null && !(await pc.rpc('link_state')).asking);
  await press(phone, 'Connect');
  await until('the computer asks', says(pc, 'Connect “Phone”?'));
  await until('the phone waits for it', says(phone, 'Now press “Connect” on the computer.'));
  check('nothing has gone over yet', (await titles(phone)) === 'From the phone');
  await shot(pc, 'pc-ask');
  await shot(phone, 'phone-wait');
  await press(pc, 'Connect');
  const both = 'From the computer,From the phone';
  await until('the phone has both lists', () => titles(phone), (t) => t === both);
  await until('the computer too', () => titles(pc), (t) => t === both);
  for (const [name, app] of [['computer', pc], ['phone', phone]]) {
    await until(`the ${name} says so`, says(app, 'Connected'));
    const { backups } = await app.rpc('list_backups');
    check(`the ${name} has a backup from before`, backups.some((b) => b.kind === 'connect'), backups);
  }
  await sleep(500);
  await shot(pc, 'pc-connected');
  await shot(phone, 'phone-connected');

  // Changes go over at once
  await phone.js(`caliperHost.target = { view: 'today' }`);
  await phone.says('navigate', {});
  await pc.js(`[...document.querySelectorAll('nav button')].find((b) => b.textContent.includes('Today')).click()`);
  const mine = await add(pc, 'Typed on the computer');
  await until('a new task is on the screen of the phone', says(phone, 'Typed on the computer'));
  await phone.rpc('complete_tasks', { ids: [mine] }).catch(() => phone.rpc('update_tasks', { tasks: [{ id: mine, done: true }] }));
  await until('done on the phone is done on the computer', async () => (await pc.rpc('get_task', { id: mine })).done);

  // One timer for both
  const task = (await pc.rpc('search_tasks', { query: 'From the computer' })).tasks[0].id;
  await pc.rpc('timer', { action: 'start', task });
  await until('the timer of the computer runs on the phone', async () => (await phone.rpc('timer')).task_id === task);
  await until('and is seen there', () => phone.js(`!!document.querySelector('header .play.running')`));
  await phone.rpc('timer', { action: 'stop' });
  await until('and can be stopped there', async () => (await pc.rpc('timer')).running === false);

  // What an AI does
  await tool('add_tasks', { tasks: [{ title: 'Made by the AI', due: 'today' }] });
  await until('one step of an AI is told on the phone', says(phone, 'added “Made by the AI”'));
  await sleep(400);
  await shot(phone, 'phone-ai');
  await press(phone, 'Undo');
  await until('undone on the phone is undone on the computer', () => titles(pc), (t) => !t.includes('Made by the AI'));

  await phone.rpc('link_close');
  await until('the computer sees it leave', async () => (await pc.rpc('link_state')).peers[0].live === false);
  for (const title of ['One', 'Two', 'Three']) await tool('add_tasks', { tasks: [{ title: `AI ${title}`, due: 'today' }] });
  await add(phone, 'While apart');
  await sleep(300);
  check('apart, nothing goes over', !(await titles(phone)).includes('AI One'));
  await phone.rpc('link_open');
  await until('together again, everything does', async () => (await titles(phone)) === (await titles(pc)) && (await titles(pc)).includes('While apart') && (await titles(phone)).includes('AI Three'));
  await until('several steps are told in one go', says(phone, 'Show'));
  await sleep(500);
  await press(phone, 'Show');
  await until('and are all in a list', () => phone.js(`['One', 'Two', 'Three'].every((n) => document.querySelector('.steps ul')?.innerText.includes('AI ' + n))`));
  await sleep(500);
  await shot(phone, 'phone-steps');
  await phone.js(`[...document.querySelectorAll('.steps li')].find((li) => li.innerText.includes('AI Two')).querySelector('button').id = 'two'`);
  await phone.tap('#two');
  await until('each can be undone by itself', () => titles(pc), (t) => t.includes('AI One') && t.includes('AI Three') && !t.includes('AI Two'));
  await until('and says so', () => phone.js(`[...document.querySelectorAll('.steps li.undone')].some((li) => li.innerText.includes('AI Two'))`));
  await phone.back();

  // At rest
  await sleep(10000);
  await phone.js(`caliperHost.asked.length = 0`);
  await pc.js(`(() => { window.asked = 0; const f = window.fetch; window.fetch = function (...a) { asked++; return f.apply(this, a); }; })()`);
  await sleep(3000);
  check('connected and at rest, the phone asks for nothing', (await phone.js(`caliperHost.asked.length`)) === 0, await phone.js(`caliperHost.asked`));
  check('and the computer neither', (await pc.js('asked')) === 0, await pc.js('asked'));
  for (const [name, app] of [['computer', pc], ['phone', phone]]) check(`nothing moves on the ${name}`, await app.js(`document.getAnimations().filter((x) => x.playState === 'running').length === 0`));

  // Parting
  await phone.js(`caliperHost.target = { view: 'connect' }`);
  await phone.says('navigate', {});
  await press(phone, 'Disconnect');
  await sleep(300);
  await press(phone, 'Disconnect');
  await until('the phone has forgotten the computer', async () => (await phone.rpc('link_state')).peers.length === 0);
  const before = await titles(phone);
  await add(pc, 'Not for the phone');
  await sleep(500);
  check('the tasks stay, new ones do not come', (await titles(phone)) === before && before.includes('From the computer'), await titles(phone));
  const [peer] = (await pc.rpc('link_state')).peers;
  if (peer) await pc.rpc('link_forget', { id: peer.id });
  check('the computer can forget it too', (await pc.rpc('link_state')).peers.length === 0);
  check('no errors on the computer', pc.problems.length === 0, pc.problems);
  check('no errors on the phone', phone.problems.filter((x) => !x.includes('404')).length === 0, phone.problems);
} catch (e) {
  check('it goes through to the end', false, e.message);
  await shot(pc, 'pc-failed').catch(() => {});
  await shot(phone, 'phone-failed').catch(() => {});
} finally {
  ai.kill();
  await Promise.all([pc.close(), phone.close()]);
}
console.log(`${good} fine, ${bad} failed`);
process.exit(bad ? 1 : 0);
