// Recovers the original app's sources from its own bundle into ./reference (kept out of git).
// Usage: node scripts/extract-reference.cjs "<path to app.asar>"
// Reads the bundle as data only; nothing from it is executed.
const fs = require('fs');
const path = require('path');

const asar = process.argv[2];
if (!asar) throw new Error('Give the path of app.asar.');
const outRoot = path.resolve(__dirname, '..', 'reference');

const fd = fs.openSync(asar, 'r');
const head = Buffer.alloc(16);
fs.readSync(fd, head, 0, 16, 0);
const base = 8 + head.readUInt32LE(4);
const header = Buffer.alloc(head.readUInt32LE(12));
fs.readSync(fd, header, 0, header.length, 16);

const files = [];
(function walk(node, prefix) {
  for (const [name, f] of Object.entries(node.files)) {
    if (f.files) walk(f, prefix + name + '/');
    else if (f.offset !== undefined) files.push({ p: prefix + name, size: f.size, offset: +f.offset });
  }
})(JSON.parse(header.toString()), '');

const read = (f) => {
  const b = Buffer.alloc(f.size);
  fs.readSync(fd, b, 0, f.size, base + f.offset);
  return b;
};
let written = 0;
const write = (rel, data) => {
  const dest = path.resolve(outRoot, rel);
  if (!dest.startsWith(outRoot + path.sep)) return; // never write outside ./reference
  fs.mkdirSync(path.dirname(dest), { recursive: true });
  fs.writeFileSync(dest, data);
  written++;
};

for (const f of files) {
  if (/browser\/[^/]*\.js\.map$/.test(f.p)) {
    const map = JSON.parse(read(f).toString());
    map.sources.forEach((src, i) => {
      const content = map.sourcesContent && map.sourcesContent[i];
      const m = src.match(/^\.\.\/((?:src|packages|electron)\/.*)$/);
      if (content && m) write(m[1], content);
    });
  } else if (/^electron\/.*\.(js|css|html)$/.test(f.p)) {
    write('electron-dist/' + f.p.slice('electron/'.length), read(f));
  } else if (/browser\/assets\/i18n\/(en|fa)\.json$/.test(f.p)) {
    write('i18n/' + path.basename(f.p), read(f));
  } else if (/browser\/assets\/snd\//.test(f.p)) {
    write('snd/' + path.basename(f.p), read(f));
  }
}
console.log(`${written} files written to ${outRoot}`);
