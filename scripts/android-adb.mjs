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
export const adb = (...args) => execFileSync(adbPath, args, { encoding: 'utf8', maxBuffer: 1 << 26 });
export const sh = (command) => adb('shell', command).replaceAll('\r', '');

/** The phone, or a message that says what is missing. */
export function phone() {
  // adb takes any program that listens on a port from 5555 on for an emulator,
  // so those do not count.
  const all = adb('devices').trim().split(/\r?\n/).slice(1).map((l) => l.split('\t')).filter(([name]) => name && !name.startsWith('emulator-'));
  const [name, state] = all.find(([name]) => name === process.env.ANDROID_SERIAL) ?? all[0] ?? [];
  if (!name) throw new Error('No phone. Connect it with USB debugging turned on.');
  if (all.length > 1 && !process.env.ANDROID_SERIAL) throw new Error('More than one phone: name one in ANDROID_SERIAL.');
  if (state !== 'device') throw new Error(`The phone is ${state}: allow USB debugging on it.`);
  // What follows goes to this one.
  process.env.ANDROID_SERIAL = name;
  const prop = (name) => sh(`getprop ${name}`).trim();
  return { model: `${prop('ro.product.manufacturer')} ${prop('ro.product.model')}`, android: prop('ro.build.version.release'), api: Number(prop('ro.build.version.sdk')), abi: prop('ro.product.cpu.abi') };
}
