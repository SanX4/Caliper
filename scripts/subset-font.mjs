// Cuts Vazirmatn down to what a Persian UI needs. Latin comes from Windows.
//
//   npm i vazirmatn subset-font   (somewhere outside the repository)
//   node scripts/subset-font.mjs <that folder>/node_modules
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

const modules = resolve(process.argv[2]);
const subset = createRequire(join(modules, 'x.js'))('subset-font');
const source = process.argv[3] ?? join(modules, 'vazirmatn/fonts/webfonts/Vazirmatn[wght].woff2');
const target = resolve(import.meta.dirname, '../ui/src/assets');

const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => String.fromCodePoint(a + i)).join('');
// Persian and Arabic letters, marks and digits, joiners and quotation marks.
// The font's own shaping rules bring in the joined forms. The spaces are there
// because a browser lays lines out by the first font that has one.
const text = ' \u00a0' + range(0x600, 0x6ff) + '\u200c\u200d\u200e\u200f«»‹›…' + range(0xfb50, 0xfb9f);

const out = await subset(readFileSync(source), text, {
  targetFormat: 'woff2',
  variationAxes: { wght: { min: 400, max: 700 } },
});
mkdirSync(target, { recursive: true });
writeFileSync(join(target, 'vazirmatn.woff2'), out);
console.log(`${(out.length / 1024).toFixed(1)} KB`);
