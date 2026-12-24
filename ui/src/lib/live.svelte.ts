import { rpc } from './api';
import { app } from './app.svelte';

/** Data one screen reads for itself, read again whenever something changes. */
export function live<T>(request: () => [string, object] | null) {
  let value = $state.raw<T | null>(null);
  let about = $state('');
  let asked = 0;
  $effect(() => {
    void app.version;
    const what = request();
    const mine = ++asked;
    if (!what) return;
    rpc<T>(...what).then(
      (v) => {
        if (mine === asked) [value, about] = [v, JSON.stringify(what)];
      },
      () => {},
    );
  });
  return {
    get value() {
      return value;
    },
    /** To show a change before the backend confirms it. */
    set value(v) {
      value = v;
    },
    /** What it was asked for. What is seen is about something else until then. */
    get about() {
      return about;
    },
  };
}
