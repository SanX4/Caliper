// Carrying a card to another place. It is lifted off the page: a copy follows the pointer; places that
// take cards have a `data-drop`, and the one below the pointer lights up. Let
// go, it settles where it belongs now.
import { putDown } from './flow.svelte';
import { onPhone } from './host';
import { hold, swallowClick } from './touch';

const START = 5;
/** So close to an edge, the list below scrolls. */
const EDGE = 40;
export const pull = (at: number, low: number, high: number) => (at < low + EDGE ? -8 : at > high - EDGE ? 8 : 0);

export interface Drop {
  to: HTMLElement;
  /** Where the pointer let go, and where the card's upper edge was. */
  x: number;
  y: number;
  top: number;
  /** The cards it was let go between. */
  before?: string;
  after?: string;
}

/** Between which cards of a place something let go at `y` would come. */
function slot(place: HTMLElement, y: number) {
  const cards = [...place.querySelectorAll<HTMLElement>('[data-card]:not(.carried, .done)')];
  const at = cards.findIndex((c) => {
    const b = c.getBoundingClientRect();
    return y < b.top + b.height / 2;
  });
  const i = at < 0 ? cards.length : at;
  return { before: cards[i]?.dataset.card, after: cards[i - 1]?.dataset.card, next: cards[i], last: cards[i - 1] };
}

export function carry(e: PointerEvent, dropped: (d: Drop) => void) {
  if (e.button !== 0 || (e.target as Element).closest('button, input, textarea')) return;
  const card = e.currentTarget as HTMLElement;
  if (e.pointerType === 'touch') hold(e, card, () => lift(e, card, dropped));
  else lift(e, card, dropped);
}

function lift(e: PointerEvent, card: HTMLElement, dropped: (d: Drop) => void) {
  const from = card.getBoundingClientRect();
  let ghost: HTMLElement | null = null;
  let over: HTMLElement | null = null;
  let last = { x: e.clientX, y: e.clientY };
  let frame = 0;
  /** Shows where in the order it would go, in places that keep one. */
  let line: HTMLElement | null = null;

  const light = (place: HTMLElement | null) => {
    if (place === over) return;
    over?.classList.remove('drop');
    place?.classList.add('drop');
    over = place;
  };
  const scroll = () => {
    frame = requestAnimationFrame(scroll);
    const under = document.elementFromPoint(last.x, last.y);
    for (let box = under; box && box !== document.body; box = box.parentElement) {
      const b = box.getBoundingClientRect();
      const { overflowX, overflowY } = getComputedStyle(box);
      if (/auto|scroll/.test(overflowY) && box.scrollHeight > box.clientHeight) box.scrollTop += pull(last.y, b.top, b.bottom);
      // On a phone one column fills the page, and none must fly past.
      if (/auto|scroll/.test(overflowX) && box.scrollWidth > box.clientWidth) box.scrollLeft += pull(last.x, b.left, b.right) / (onPhone ? 2 : 1);
    }
  };
  const move = (m: PointerEvent) => {
    last = { x: m.clientX, y: m.clientY };
    if (!ghost) {
      if (m !== e && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < START) return;
      ghost = card.cloneNode(true) as HTMLElement;
      ghost.classList.add('ghost');
      // Whatever side it hung from in its place, it hangs from these now.
      ghost.style.cssText += `;inset:auto;width:${from.width}px;height:${from.height}px;left:${from.left}px;top:${from.top}px`;
      ghost.querySelectorAll('[popover]').forEach((p) => p.remove());
      document.body.append(ghost);
      card.classList.add('carried');
      frame = requestAnimationFrame(scroll);
    }
    ghost.style.translate = `${m.clientX - e.clientX}px ${m.clientY - e.clientY}px`;
    light(document.elementFromPoint(m.clientX, m.clientY)?.closest<HTMLElement>('[data-drop]') ?? null);
    const { next, last: above } = over?.hasAttribute('data-ordered') ? slot(over, m.clientY) : {};
    const edge = (next ?? above)?.getBoundingClientRect();
    if (!edge) return void (line?.remove(), (line = null));
    if (!line) document.body.append((line = Object.assign(document.createElement('div'), { className: 'drop-line' })));
    line.style.cssText = `width:${edge.width}px;translate:${edge.left}px ${next ? edge.top - 5 : edge.bottom + 3}px`;
  };
  const end = (u: PointerEvent | null) => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', end);
    window.removeEventListener('pointercancel', cancel);
    window.removeEventListener('keydown', key, true);
    cancelAnimationFrame(frame);
    if (!ghost) return;
    const { before, after } = u && over ? slot(over, u.clientY) : {};
    const box = ghost.getBoundingClientRect();
    ghost.remove();
    line?.remove();
    card.classList.remove('carried');
    const to = over;
    light(null);
    swallowClick();
    putDown(card.dataset.flow!, box, () => {
      if (u && to) dropped({ to, x: u.clientX, y: u.clientY, top: from.top + u.clientY - e.clientY, before, after });
    });
  };
  const cancel = () => end(null);
  const key = (k: KeyboardEvent) => {
    if (k.key !== 'Escape') return;
    k.stopPropagation();
    cancel();
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', end);
  window.addEventListener('pointercancel', cancel);
  window.addEventListener('keydown', key, true);
  // A finger has it already.
  if (e.pointerType === 'touch') move(e);
}
