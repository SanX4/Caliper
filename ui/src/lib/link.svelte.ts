/** The other device with the same data: crates/sync. */
import { app } from './app.svelte';
import { listen } from './host';
import { rpc } from './api';

export type Trouble = 'away' | 'code' | 'refused' | 'stranger' | 'update_here' | 'update_there' | 'write' | 'lost';
export interface Peer {
  id: string;
  name: string;
  /** Connected right now. */
  live: boolean;
  /** When both last had the same. */
  last_ms: number | null;
  problem: Trouble | null;
}
interface State {
  role: 'computer' | 'phone';
  name: string;
  /** Also while the app is closed. */
  away: boolean;
  peers: Peer[];
  invite: { code: string; addresses: string[]; until_ms: number; picture: { size: number; path: string } } | null;
  /** A phone that has the code and waits for a yes. */
  asking: string | null;
  joining: 'looking' | 'waiting' | null;
  problem: Trouble | null;
}

class Link {
  state = $state.raw<State | null>(null);
  #hears = false;

  /** For a page that shows it: read once, and then told of. */
  watch() {
    if (!this.#hears) void listen<State>('link', (state) => (this.state = state));
    this.#hears = true;
    rpc<State>('link_state').then((state) => (this.state = state), () => {});
  }

  async run(method: 'invite' | 'cancel' | 'answer' | 'join' | 'forget' | 'away', params: object = {}) {
    const state = await app.run<State>(`link_${method}`, params);
    if (state) this.state = state;
    return !!state;
  }
}

export const link = new Link();

const two = (n: number) => String(n).padStart(2, '0');
/** A moment as the core writes it. */
export function momentText(ms: number) {
  const d = new Date(ms);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}T${two(d.getHours())}:${two(d.getMinutes())}`;
}
