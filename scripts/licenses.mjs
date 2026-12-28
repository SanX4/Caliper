// Collects the licences of everything built into a release: the crates, the parts
// of npm packages that end up in the interface, the font and the icons.
//   node scripts/licenses.mjs        writes THIRD-PARTY-LICENSES.txt
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const env = { ...process.env, CARGO_HOME: join(root, '.cache/cargo') };
const cargo = (...args) => execFileSync('cargo', args, { cwd: root, env, encoding: 'utf8', maxBuffer: 1 << 28 });
const WINDOWS = 'x86_64-pc-windows-msvc';
const ANDROID = 'aarch64-linux-android';

// Only what is linked into the programs: no build tools, no other systems.
const linked = new Set();
for (const [name, target] of [['caliper', WINDOWS], ['caliper-cli', WINDOWS], ['caliper-mobile', ANDROID]])
  for (const line of cargo('tree', '--locked', '-p', name, '-e', 'normal,no-proc-macro', '--target', target, '--prefix', 'none', '--format', '{p}').split('\n'))
    if (/^\S+ v/.test(line)) linked.add(line.split(' ').slice(0, 2).join(' ').replace(' v', ' '));

const texts = (dir) =>
  readdirSync(dir)
    .filter((f) => /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(f) && !/\.(rs|toml|spdx)$/i.test(f))
    .sort()
    .flatMap((f) => { try { return [readFileSync(join(dir, f), 'utf8').replaceAll('\r', '').trim()]; } catch { return []; } });

const packages = JSON.parse(cargo('metadata', '--locked', '--format-version', '1', '--filter-platform', WINDOWS, '--filter-platform', ANDROID))
  .packages.filter((p) => p.source && linked.has(`${p.name} ${p.version}`))
  .map((p) => ({ name: p.name, version: p.version, license: p.license ?? 'see its text', authors: p.authors, source: p.repository ?? `https://crates.io/crates/${p.name}`, texts: texts(dirname(p.manifest_path)) }));
for (const name of ['svelte', '@tauri-apps/api', 'esm-env', 'clsx']) {
  const dir = join(root, 'ui/node_modules', name);
  if (!existsSync(dir)) continue;
  const p = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
  const source = (p.repository?.url ?? p.repository ?? '').replace(/^git\+|\.git$/g, '').replace(/^(?=[\w-]+\/[\w-]+$)/, 'https://github.com/');
  packages.push({ name, version: p.version, license: p.license, authors: [p.author?.name ?? p.author ?? ''], source, texts: texts(dir) });
}
packages.sort((a, b) => a.name.localeCompare(b.name));

const line = '='.repeat(78);
const title = (text) => `${line}\n${text}\n${line}\n\n`;
const used = new Map();
for (const p of packages) for (const text of p.texts) used.set(text, [...(used.get(text) ?? []), `${p.name} ${p.version}`]);
// Those without a file of their own are under one of the texts that are here.
const bare = packages.filter((p) => !p.texts.length);

let out = `THIRD-PARTY SOFTWARE IN CALIPER

Caliper is licensed under the GNU General Public License, version 3 (see LICENSE).
The releases also contain the software, font and icons below, each under its own
licence; not every package is in both the Windows and the Android one. Where a package offers a choice of licences, Caliper uses one that
is compatible with GPL version 3. The source of the MPL-2.0 packages, unchanged, is
at the addresses listed. The programs also contain the Rust standard library
(MIT or Apache-2.0, https://github.com/rust-lang/rust), SQLite (public domain,
https://sqlite.org) and, on Windows, Microsoft's WebView2 loader, whose licence is
below. The Android app also contains parts of these, all under the Apache License,
version 2.0, whose text is below: AndroidX (https://github.com/androidx/androidx),
Guava's ListenableFuture (https://github.com/google/guava), JSpecify
(https://github.com/jspecify/jspecify), and Kotlin, its coroutines and JetBrains'
annotations (https://github.com/JetBrains/kotlin, https://github.com/Kotlin/kotlinx.coroutines,
https://github.com/JetBrains/java-annotations).

${title('SUPER PRODUCTIVITY, VAZIRMATN AND MATERIAL SYMBOLS')}${readFileSync(join(root, 'scripts/notices.txt'), 'utf8').replaceAll('\r', '').trim()}

${title(`PACKAGES (${packages.length})`)}`;
for (const p of packages) out += `${p.name} ${p.version}\n    Licence: ${p.license}\n${p.authors.filter(Boolean).length ? `    Authors: ${p.authors.join(', ')}\n` : ''}    Source:  ${p.source}\n\n`;
out += title('LICENCE TEXTS');
for (const [text, names] of used) out += `For ${names.join(', ')}:\n\n${text}\n\n${'-'.repeat(78)}\n\n`;
if (bare.length) out += `These name their licence without including a text; the common ones are above:\n${bare.map((p) => `  ${p.name} ${p.version}: ${p.license}`).join('\n')}\n`;
writeFileSync(join(root, 'THIRD-PARTY-LICENSES.txt'), out);
console.log(`${packages.length} packages, ${used.size} texts, ${bare.length} without a text: ${[...new Set(packages.map((p) => p.license))].join(' | ')}`);
