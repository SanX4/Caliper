// Fingers on things that can be moved. A page scrolls below a finger, so a
// thing is lifted only when the finger has rested on it. Pushed to a side, it
// goes along at once.
import { invoke, onPhone } from './host';
import { spring } from './motion';

/** The phone answers with a short tremble. */
export const tremble = (kind: 'lift' | 'tick' | 'drop' | 'done') => {
  if (onPhone) void invoke('tremble', { kind });
};

/** The click that ends a movement must not press anything. It does not always
    come, and the next real one must get through. */
export function swallowClick() {
  const swallow = (c: Event) => c.stopPropagation();
  window.addEventListener('click', swallow, { capture: true, once: true });
  setTimeout(() => window.removeEventListener('click', swallow, true), 50);
}

const REST = 320;
/** So far a finger that rests may stray. */
const STRAY = 8;
/** Something is carried: the page must not scroll. */
let carried = false;
/** A finger is down on something that can be lifted. */
let waiting = false;
if (onPhone) {
  addEventListener('touchmove', (e) => carried && e.preventDefault(), { passive: false });
  // The menu comes when the finger goes, not while it may still carry it away.
  addEventListener('contextmenu', (e) => e.isTrusted && (waiting || carried) && (e.preventDefault(), e.stopImmediatePropagation()), true);
}

/** `lift` takes over when the finger has rested. Let go in the same place, the
    thing shows its menu instead. */
export function hold(e: PointerEvent, el: HTMLElement, lift?: () => void) {
  let moved = false;
  waiting = true;
  const timer = setTimeout(() => {
    carried = true;
    tremble('lift');
    lift?.();
  }, REST);
  const move = (m: PointerEvent) => {
    if (m.pointerId !== e.pointerId || Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < STRAY) return;
    moved = true;
    if (!carried) end(m);
  };
  const end = (u: PointerEvent) => {
    clearTimeout(timer);
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', end);
    window.removeEventListener('pointercancel', end);
    const was = carried;
    waiting = carried = false;
    if (!was || u.type !== 'pointerup') return;
    swallowClick();
    if (moved) tremble('drop');
    else setTimeout(() => el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: e.clientX, clientY: e.clientY })));
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', end);
  window.addEventListener('pointercancel', end);
}

interface Push {
  /** How far it has to go to count. */
  far?: number;
  /** Which way it goes: 1 to the right, -1 to the left, 0 back in its place.
      `counts`: let go now, it would do something. */
  on?: (way: -1 | 0 | 1, counts: boolean) => void;
  done: (way: -1 | 1) => void;
  /** Whatever comes instead moves by itself. */
  replaced?: boolean;
}

/** Follows a finger to the side. The element needs `touch-action: pan-y`. */
export function push(e: PointerEvent, el: HTMLElement, { far = 76, on, done, replaced = false }: Push) {
  if (!e.isPrimary) return;
  let taken = false;
  let counts = false;
  let way: -1 | 1 = 1;
  let x = 0;
  let last = { x: e.clientX, at: e.timeStamp, speed: 0 };
  const move = (m: PointerEvent) => {
    if (m.pointerId !== e.pointerId) return;
    const dx = m.clientX - e.clientX;
    if (!taken) {
      if (carried || Math.abs(m.clientY - e.clientY) > STRAY) return end(m);
      if (Math.abs(dx) < STRAY) return;
      taken = true;
      el.setPointerCapture(e.pointerId);
      el.getAnimations().forEach((a) => a.id === 'push' && a.cancel());
    }
    if (m.timeStamp > last.at) last = { x: m.clientX, at: m.timeStamp, speed: 0.6 * ((m.clientX - last.x) / (m.timeStamp - last.at)) + 0.4 * last.speed };
    const by = Math.max(0, Math.abs(dx) - STRAY);
    // Past the point where it counts, it gets heavier.
    x = Math.sign(dx) * (by < far * 1.4 ? by : far * 1.4 + (by - far * 1.4) / 3);
    way = dx < 0 ? -1 : 1;
    const now = by >= far;
    if (now !== counts) tremble('tick');
    counts = now;
    el.style.translate = `${x}px 0`;
    on?.(way, counts);
  };
  const end = (u: PointerEvent) => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', end);
    window.removeEventListener('pointercancel', end);
    if (!taken) return;
    swallowClick();
    const speed = u.timeStamp - last.at > 80 ? 0 : last.speed * way;
    const does = u.type === 'pointerup' && speed > -0.1 && (counts || (speed > 0.5 && Math.abs(x) > 20));
    if (does && replaced) done(way);
    el.style.translate = '';
    if (does && replaced) return;
    const back = el.animate([{ translate: `${x}px 0` }, { translate: '0 0' }], { ...spring('open'), id: 'push' });
    const still = () => on?.(0, false);
    back.finished.then(still, () => {});
    if (does) done(way);
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', end);
  window.addEventListener('pointercancel', end);
}
