/** What the screens run in: the Windows app (Tauri) or the Android app. Both
    answer the same commands and send the same events. */
import { invoke as ask } from '@tauri-apps/api/core';
import { listen as hear } from '@tauri-apps/api/event';

/** Put into the page by the Android app before anything else runs. */
interface Port {
  postMessage(message: string): void;
  onmessage: ((e: { data: string }) => void) | null;
}
const port = (window as { caliperHost?: Port }).caliperHost;

/** The screens are in the Android app. */
export const onPhone = !!port;

const waiting = new Map<string, [(value: unknown) => void, (error: unknown) => void]>();
const listeners = new Map<string, (payload: unknown) => void>();
let last = 0;

// A message begins with what it is: + an answer, - a failure, ! an event. Then
// come a name and, after a line break, JSON.
if (port)
  port.onmessage = ({ data }) => {
    const end = data.indexOf('\n');
    const name = data.slice(1, end);
    const value: unknown = JSON.parse(data.slice(end + 1));
    if (data[0] === '!') return listeners.get(name)?.(value);
    const [ok, no] = waiting.get(name)!;
    waiting.delete(name);
    (data[0] === '+' ? ok : no)(value);
  };

export function invoke<T>(command: string, args: object = {}): Promise<T> {
  if (!port) return ask<T>(command, { ...args });
  const { method, params } = args as { method?: string; params?: object };
  return new Promise<T>((ok, no) => {
    const id = String(++last);
    waiting.set(id, [ok as (value: unknown) => void, no]);
    port.postMessage(command === 'rpc' ? `${id} rpc ${method}\n${JSON.stringify(params)}` : `${id} ${command}\n${JSON.stringify(args)}`);
  });
}

export async function listen<T>(event: string, heard: (payload: T) => void): Promise<void> {
  if (port) listeners.set(event, heard as (payload: unknown) => void);
  else await hear<T>(event, (e) => heard(e.payload));
}

/** Android draws its bars over the page, which has to leave room for them. The
    keyboard is in layers.svelte.ts. */
if (port) {
  document.documentElement.dataset.phone = '';
  void listen<Record<string, number>>('insets', (sides) => {
    for (const [side, px] of Object.entries(sides)) document.documentElement.style.setProperty(`--inset-${side}`, `${px}px`);
  });
}
