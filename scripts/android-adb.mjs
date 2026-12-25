// The Android tools in .cache\android, for the scripts that measure and check
// the app on a phone. They only ever touch the test builds, never the app that
// is in use.
import { execFileSync } from 'node:child_process';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const exe = process.platform === 'win32' ? '.exe' : '';
const adbPath = join(root, '.cache/android/sdk/platform-tools', `adb${exe}`);
/** Beside the real app on the phone, with data of its own. */
export const TRIAL = 'app.caliper.android.trial';

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// As in android-env.ps1: no other program is taken for an emulator.
const env = { ...process.env, ADB_LOCAL_TRANSPORT_MAX_PORT: '5553' };
export const adb = (...args) => execFileSync(adbPath, args, { env, encoding: 'utf8', maxBuffer: 1 << 26 });
export const sh = (command) => adb('shell', command).replaceAll('\r', '');

/** The phone, or a message that says what is missing. */
export function phone() {
  const [line, ...more] = adb('devices').trim().split(/\r?\n/).slice(1).filter(Boolean);
  if (!line) throw new Error('No phone. Connect it with USB debugging turned on.');
  if (more.length && !process.env.ANDROID_SERIAL) throw new Error('More than one phone: name one in ANDROID_SERIAL.');
  if (line.endsWith('unauthorized')) throw new Error('Allow USB debugging on the phone.');
  const prop = (name) => sh(`getprop ${name}`).trim();
  return { model: `${prop('ro.product.manufacturer')} ${prop('ro.product.model')}`, android: prop('ro.build.version.release'), api: Number(prop('ro.build.version.sdk')), abi: prop('ro.product.cpu.abi') };
}
