// Runs the original app's own recurrence and quick-add functions over many
// inputs and stores the answers as fixtures for the Rust tests.
//
//   node scripts/golden/build.mjs      (needs reference/ and ui/node_modules)
process.env.TZ = 'UTC';
import { createRequire } from 'node:module';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const require = createRequire(path.join(root, 'ui/package.json'));
const esbuild = require('esbuild');
const out = path.join(root, '.cache/golden/bundle.mjs');
const app = path.join(root, 'reference/src/app');

const stubs = {
  name: 'stubs',
  setup(b) {
    // Angular decorators and the logger have no bearing on the results.
    b.onResolve({ filter: /^@angular\/core$/ }, () => ({ path: 'ng', namespace: 'stub' }));
    b.onResolve({ filter: /core\/log$/ }, () => ({ path: 'log', namespace: 'stub' }));
    b.onResolve({ filter: /dev-error$/ }, () => ({ path: 'deverror', namespace: 'stub' }));
    b.onResolve({ filter: /^@angular\/common\/locales/ }, () => ({ path: "locale", namespace: "stub" }));
    b.onLoad({ filter: /.*/, namespace: 'stub' }, ({ path: p }) => ({
      contents: {
        locale: "export default {};",
        ng: 'export const Pipe = () => (c) => c; export const Injectable = Pipe; export const inject = () => ({});',
        log: 'const n = () => {}; export const Log = { warn: n, err: n, log: n, error: n };',
        deverror: 'export const devError = () => {};',
      }[p],
    }));
  },
};

await esbuild.build({
  stdin: {
    contents: `
      export { getNextRepeatOccurrence } from './features/task-repeat-cfg/store/get-next-repeat-occurrence.util';
      export { getNewestPossibleDueDate } from './features/task-repeat-cfg/store/get-newest-possible-due-date.util';
      export { getFirstRepeatOccurrence } from './features/task-repeat-cfg/store/get-first-repeat-occurrence.util';
      export { getNextCreatedOccurrence } from './features/task-repeat-cfg/store/get-next-created-occurrence.util';
      export { shortSyntax } from './features/tasks/short-syntax';`,
    resolveDir: app,
    loader: 'ts',
  },
  bundle: true, format: 'esm', platform: 'node', outfile: out,
  nodePaths: [path.join(root, 'ui/node_modules')],
  plugins: [stubs], logLevel: 'error',
  tsconfigRaw: { compilerOptions: { experimentalDecorators: true } },
});
const ref = await import(pathToFileURL(out));
const fixtures = path.join(root, 'crates/core/tests/fixtures');
const save = (name, rows) => {
  fs.writeFileSync(path.join(fixtures, name), '[\n' + rows.map((r) => JSON.stringify(r)).join(',\n') + '\n]\n');
  console.log(name, rows.length, 'cases');
};
const { recurrenceCases } = await import('./recurrence.mjs');
const { quickAddCases } = await import('./quick-add.mjs');
save('recurrence.json', recurrenceCases(ref));
save('quick_add.json', await quickAddCases(ref));
