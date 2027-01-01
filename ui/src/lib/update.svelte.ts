/** New versions of the app: src-tauri/src/update.rs and Updates.kt. */
import { app } from './app.svelte';
import { rpc } from './api';
import { listen } from './host';

export type UpdateProblem = 'away' | 'broken' | 'unsigned' | 'write' | 'failed';
interface State {
  /** This copy can be replaced by a newer one. */
  can: boolean;
  step: 'none' | 'looking' | 'loading' | 'ready';
  version: string | null;
  percent: number;
  problem: UpdateProblem | null;
  /** When the last look came through. */
  looked_ms: number | null;
  releases: string;
}

class Updates {
  state = $state.raw<State | null>(null);
  /** The app is about to close for it. */
  leaving = $state(false);
  readonly ready = $derived(this.state?.step === 'ready' ? this.state.version : null);

  async start() {
    await listen<State>('update', (state) => {
      this.state = state;
      this.leaving = false;
    });
    this.state = await rpc<State>('update_state').catch(() => null);
  }

  async look() {
    this.state = (await app.run<State>('update_look')) ?? this.state;
  }

  async install() {
    if (this.leaving) return;
    this.leaving = true;
    if ((await app.run<true>('update_install')) === null) this.leaving = false;
  }
}

export const updates = new Updates();
