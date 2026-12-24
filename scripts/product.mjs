// The product's names for the scripts, from the app's own settings.
import { readFileSync } from 'node:fs';

const config = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'));
export const id = config.identifier.split('.')[1];
export const name = config.productName;
export const appExe = `${id}.exe`;
export const cliExe = `${id}-cli.exe`;
export const database = `${id}.db`;
export const envName = (name) => `${id.toUpperCase()}_${name}`;
