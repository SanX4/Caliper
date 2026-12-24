// End-to-end check of AI control: the app is closed, an MCP client connects,
// and everything it does must arrive in the database.
//
//   node scripts/e2e-mcp.mjs [debug|release]
import { spawn, execFileSync } from 'node:child_process';
import { DatabaseSync } from 'node:sqlite';
import { createInterface } from 'node:readline';
import { mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { appExe, cliExe, database, envName, id } from './product.mjs';
import samples from './e2e-samples.json' with { type: 'json' };
import assert from 'node:assert/strict';

const root = resolve(import.meta.dirname, '..');
const bin = join(root, 'target', process.argv[2] ?? 'debug');
const data = join(root, '.cache', 'e2e');

const apps = () =>
  JSON.parse(
    execFileSync('powershell', [
      '-NoProfile',
      '-Command',
      "ConvertTo-Json -InputObject @(Get-CimInstance Win32_Process -Filter \"Name='" + appExe + "'\" | ForEach-Object { @{ pid = $_.ProcessId; cmd = $_.CommandLine; parent = (Get-Process -Id $_.ParentProcessId -EA 0).ProcessName } })",
    ]).toString() || '[]',
  ).filter((p) => p.cmd?.includes(data));
const stopApp = () => apps().forEach((p) => process.kill(p.pid));

stopApp();
await new Promise((r) => setTimeout(r, 500));
rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
mkdirSync(data, { recursive: true });

const env = { ...process.env, [envName('DATA_DIR')]: data };
const server = spawn(join(bin, cliExe), ['mcp'], { env, stdio: ['pipe', 'pipe', 'inherit'] });
const waiting = new Map();
createInterface({ input: server.stdout }).on('line', (line) => {
  const message = JSON.parse(line);
  waiting.get(message.id)?.(message);
  waiting.delete(message.id);
});
let nextId = 1;
const send = (method, params) =>
  new Promise((resolve) => {
    const number = nextId++;
    waiting.set(number, resolve);
    server.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: number, method, params }) + '\n');
  });
const tool = async (name, args = {}, fails = false) => {
  const { result, error } = await send('tools/call', { name, arguments: args });
  assert.ok(result, `${name}: ${JSON.stringify(error)}`);
  const text = result.content[0].text;
  assert.equal(result.isError, fails, `${name}: ${text}`);
  return fails ? text : JSON.parse(text);
};
const db = () => new DatabaseSync(join(data, database), { readOnly: true });
const row = (sql, ...args) => {
  const d = db();
  try {
    return d.prepare(sql).get(...args);
  } finally {
    d.close();
  }
};
const step = (text) => console.log('ok  ' + text);

try {
  assert.equal(apps().length, 0);
  const init = await send('initialize', {
    protocolVersion: '2025-06-18',
    capabilities: {},
    clientInfo: { name: 'e2e', version: '1' },
  });
  assert.equal(init.result.serverInfo.name, id);
  const { tools } = (await send('tools/list')).result;
  assert.equal(apps().length, 0, 'listing tools must not start the app');
  step(`${tools.length} tools listed, app still closed`);

  const started = performance.now();
  await tool('get_overview');
  const running = apps();
  assert.equal(running.length, 1);
  assert.equal(running[0].parent, 'explorer');
  step(`app started by the first call in ${Math.round(performance.now() - started)} ms, as a child of Explorer`);

  await tool('manage_projects', { create: [{ title: 'Website' }] });
  const added = await tool('add_tasks', {
    tasks: [
      { title: 'Write copy', project: 'Website', due: 'tomorrow 10:00' },
      { title: 'Pick photos', project: 'Website', tags: ['design'] },
      { title: 'Launch', project: 'Website', priority: 'high', subtasks: [{ title: 'DNS' }] },
    ],
    request_id: 'batch-1',
  });
  const [a, b, c] = added.tasks.map((t) => t.id);
  assert.equal(row('SELECT count(*) n FROM task').n, 4);
  assert.equal(row('SELECT due_time t FROM task WHERE id = ?', a).t, '10:00');
  await tool('add_tasks', { tasks: [{ title: 'Write copy' }], request_id: 'batch-1' });
  assert.equal(row('SELECT count(*) n FROM task').n, 4);
  step('created a project and 3 tasks; a retry added nothing');

  await tool('timer', { action: 'start', task: a });
  assert.equal((await tool('timer', { action: 'status' })).task_id, a);
  await tool('timer', { action: 'stop' });
  step('timer started and stopped');

  await tool('update_tasks', { tasks: [{ id: a, title: 'Write the copy', estimate_min: 45 }, { id: b, done: true }] });
  assert.equal(row('SELECT title t FROM task WHERE id = ?', a).t, 'Write the copy');
  assert.ok(row('SELECT done_at d FROM task WHERE id = ?', b).d);
  await tool('undo');
  assert.equal(row('SELECT title t FROM task WHERE id = ?', a).t, 'Write copy');
  assert.equal(row('SELECT done_at d FROM task WHERE id = ?', b).d, null);
  step('edited, then undone');

  await tool('delete_tasks', { ids: [c] });
  assert.equal(row('SELECT count(*) n FROM task WHERE deleted_at IS NOT NULL').n, 2);
  const history = await tool('list_ai_changes');
  assert.equal(history.changes[0].by, 'e2e');
  await tool('undo', { change_id: history.changes[0].change_id });
  assert.equal(row('SELECT count(*) n FROM task WHERE deleted_at IS NOT NULL').n, 0);
  step('deleted with its subtask, then undone by id');

  const wrong = await tool('add_tasks', { tasks: [{ title: 'x', project: 'Web' }] }, true);
  assert.match(wrong, /Options: Website/);
  assert.ok((await send('tools/call', { name: 'empty_trash', arguments: {} })).error);
  step('unknown project explained; emptying the trash is not on offer');

  stopApp();
  await new Promise((r) => setTimeout(r, 500));
  assert.equal(apps().length, 0);
  assert.equal((await tool('search_tasks', { project: 'Website' })).total, 4);
  assert.equal(apps().length, 1);
  step('app killed; the next call started it again and nothing was lost');

  const { title, word, tag } = samples.persian;
  const cli = (...args) => execFileSync(join(bin, cliExe), args, { env }).toString();
  assert.ok(cli('add', ...title.split(' '), '@tomorrow', `#${tag}`).includes(title));
  assert.ok(cli('search', word).includes(title));
  step('command line, in Persian');
  console.log('\nAll passed.');
} finally {
  server.kill();
  stopApp();
}
