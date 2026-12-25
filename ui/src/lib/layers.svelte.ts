// What lies over the page on a phone, the last one on top. A sheet follows the
// finger that pulls it down. Android's way back goes through them one by one.
import type { Attachment } from 'svelte/attachments';
import { invoke, listen, onPhone } from './host';

interface Layer {
  /** What gives way while a finger is still on its way back. */
  el?: () => HTMLElement | null;
  close: () => void;
  /** It is a screen and not a sheet over one. */
  page?: boolean;
}
const layers: Layer[] = [];
let told = false;
/** The app closes on its own as long as nothing is there to go back from. */
const tell = () => {
  if (layers.length > 0 !== told) void invoke('layers', { any: (told = !told) });
};

/** Gives back what takes it away again. */
export function lay(layer: Layer) {
  if (layer.page) layers.unshift(layer);
  else layers.push(layer);
  tell();
  return () => {
    const at = layers.indexOf(layer);
    if (at >= 0) layers.splice(at, 1);
    tell();
  };
}

const root = document.documentElement;
if (onPhone) {
  void listen<{ step: 'move' | 'cancel' | 'done'; part?: number }>('back', ({ step, part = 0 }) => {
    const top = layers.at(-1);
    if (!top) return;
    const el = top.el?.();
    if (el) {
      const by = step === 'move' ? 1 - (1 - part) ** 2 : 0;
      el.classList.toggle('pulled', step === 'move');
      el.style.scale = by ? `${1 - 0.06 * by}` : '';
      if (!top.page) el.style.translate = by ? `0 ${0.12 * by * el.offsetHeight}px` : '';
    }
    if (step === 'done') top.close();
  });

  let was = 0;
  void listen<number>('keyboard', (high) => {
    const sheet = layers.at(-1);
    const over = !!sheet && !sheet.page;
    root.style.setProperty('--keyboard', `${high}px`);
    root.toggleAttribute('data-keyboard', high > 0);
    // Behind a sheet the page stays as it is.
    root.toggleAttribute('data-typing', high > 0 && !over);
    const el = over ? sheet.el?.() : null;
    el?.animate([{ translate: `0 ${high - was}px` }, { translate: '0 0' }], { duration: 260, easing: 'cubic-bezier(0.2, 0, 0, 1)', composite: 'add' });
    was = high;
    if (high && !over) document.activeElement?.scrollIntoView({ block: 'nearest' });
  });
}

/** Pulled down far or fast enough, it closes. What scrolls in it scrolls first. */
function pull(el: HTMLElement, close: () => void) {
  let from: { x: number; y: number } | null = null;
  let on = false;
  let last = { y: 0, at: 0, speed: 0 };
  const start = (e: TouchEvent) => {
    from = null;
    on = false;
    if (e.touches.length > 1) return;
    for (let x = e.target as Element | null; x && x !== el.parentElement; x = x.parentElement) if (x.scrollTop > 0) return;
    const { clientX: x, clientY: y } = e.touches[0];
    from = { x, y };
    last = { y, at: e.timeStamp, speed: 0 };
  };
  const move = (e: TouchEvent) => {
    if (!from) return;
    const { clientX, clientY: y } = e.touches[0];
    // The first step says whose the finger is: the sheet's, or of what is in it.
    if (!on && (e.defaultPrevented || y - from.y <= Math.abs(clientX - from.x))) return void (from = null);
    on = true;
    e.preventDefault();
    e.stopPropagation();
    if (e.timeStamp > last.at) last = { y, at: e.timeStamp, speed: 0.6 * ((y - last.y) / (e.timeStamp - last.at)) + 0.4 * last.speed };
    el.classList.add('pulled');
    const by = y - from.y;
    el.style.translate = `0 ${by > 0 ? by : by / 8}px`;
  };
  const end = (e: TouchEvent) => {
    if (!on || !from) return;
    const by = last.y - from.y;
    const speed = e.timeStamp - last.at > 80 ? 0 : last.speed;
    from = null;
    el.classList.remove('pulled');
    el.style.translate = '';
    if (e.type === 'touchend' && (speed > 0.5 || (by > el.offsetHeight / 3 && speed > -0.1))) close();
  };
  el.addEventListener('touchstart', start, { passive: true });
  el.addEventListener('touchmove', move, { passive: false });
  el.addEventListener('touchend', end);
  el.addEventListener('touchcancel', end);
  return () => {
    el.removeEventListener('touchstart', start);
    el.removeEventListener('touchmove', move);
    el.removeEventListener('touchend', end);
    el.removeEventListener('touchcancel', end);
  };
}

/** Makes a dialog or a popover a sheet on a phone. `shown` is for those that
    are neither and say by themselves whether they are there. */
export const sheet =
  (close: () => void, shown?: () => boolean): Attachment<HTMLElement> =>
  (el) => {
    if (!onPhone) return;
    const stop = pull(el, close);
    let away: (() => void) | undefined;
    const set = (open: boolean) => {
      away?.();
      away = open ? lay({ el: () => el, close }) : undefined;
    };
    if (shown) $effect(() => set(shown()));
    const toggled = (e: ToggleEvent) => e.target === el && set(e.newState === 'open');
    el.addEventListener('toggle', toggled);
    return () => {
      el.removeEventListener('toggle', toggled);
      stop();
      away?.();
    };
  };
