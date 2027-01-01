// Looks at a release before it goes out: every file is there, fits the list, and
// the list has the signature that installed copies ask for.
//   node scripts/release-check.mjs [folder]
import { createHash, createPublicKey, verify } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { name } from './product.mjs';

const root = resolve(import.meta.dirname, '..');
const folder = resolve(process.argv[2] ?? join(root, 'target/dist/release'));
const { version } = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8'));
let failed = 0;
const check = (what, ok, more = '') => { console.log(`${ok ? '  ok ' : 'FAIL '} ${what} ${ok ? '' : more}`); if (!ok) failed++; };

const files = ['android-arm64.apk', 'windows-x64-portable.zip', 'windows-x64-setup.exe'].map((end) => `${name}-${version}-${end}`);
const wanted = [...files, 'SHA256SUMS.txt', 'SHA256SUMS.txt.sig'].sort();
const there = readdirSync(folder).sort();
check(`all files of ${version}, and no others`, wanted.join() === there.join(), there.join());
const list = existsSync(join(folder, 'SHA256SUMS.txt')) ? readFileSync(join(folder, 'SHA256SUMS.txt')) : Buffer.alloc(0);
const right = files.filter((f) => existsSync(join(folder, f))).map((f) => `${createHash('sha256').update(readFileSync(join(folder, f))).digest('hex')}  ${f}\n`).join('');
check('the list has their sums', String(list) === right, String(list));
const n = readFileSync(join(root, 'src-tauri/release-key.bin')).toString('base64url');
const key = createPublicKey({ key: { kty: 'RSA', n, e: 'AQAB' }, format: 'jwk' });
const signature = join(folder, 'SHA256SUMS.txt.sig');
check('and its signature holds', existsSync(signature) && verify('sha256', list, key, readFileSync(signature)));
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
