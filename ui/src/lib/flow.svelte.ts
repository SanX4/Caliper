// Lists that flow: whatever changes in them, each thing glides from where it
// was seen to where it is now, comes in softly, or fades away. The page is laid
// out once, only pictures of its parts move.
import { tick, untrack } from 'svelte';
import { spring, still } from './motion';

type Seen = Map<HTMLElement, DOMRect>;
/** What is on its way, and where to, seen from the corner of its list. */
const moving = new WeakMap<HTMLElement, { by: Animation; x: number; y: number }>();
/** What was just let go: it comes from the hand and not from its old place. */
let hand: { key: string; box: DOMRect } | null = null;

const near = (b: DOMRect) => b.height > 0 && b.bottom > -80 && b.top < innerHeight + 80;

/** The same thing in another list is another element with the same key. */
const keyOf = (el: HTMLElement) => el.dataset.flow;

function move(el: HTMLElement, to: DOMRect, frames: Keyframe[], name: 'open' | 'settle' = 'open') {
  const corner = el.closest('[data-flows]')?.getBoundingClientRect() ?? new DOMRect();
  moving.set(el, { by: el.animate(frames, spring(name)), x: to.left - corner.left, y: to.top - corner.top });
}

/** A list that scrolls cuts off what comes into it from the side. */
function letIn(el: HTMLElement, by: Promise<unknown>) {
  const list = el.parentElement!;
  if (getComputedStyle(list).overflowY !== 'auto' || list.scrollHeight > list.clientHeight + 1) return;
  list.style.overflow = 'visible';
  const back = () => (list.style.overflow = '');
  by.then(back, back);
}

function fly(el: HTMLElement, from: DOMRect, to: DOMRect, name: 'open' | 'settle' = 'open') {
  const [x, y] = [from.left - to.left, from.top - to.top];
  const grown = name === 'settle' ? { scale: String(from.width / to.width) } : {};
  if (Math.abs(x) < 0.5 && Math.abs(y) < 0.5 && !grown.scale) return;
  // Whoever goes past others goes over them.
  const zIndex = Math.abs(y) > to.height || Math.abs(x) > 4 ? '1' : 'auto';
  const start = { translate: `${x}px ${y}px`, ...grown, transformOrigin: '0 0', zIndex };
  move(el, to, [start, { translate: '0 0', ...(grown.scale && { scale: '1' }), transformOrigin: '0 0', zIndex }], name);
  if (Math.abs(x) > 4) letIn(el, moving.get(el)!.by.finished);
}

function fade(el: HTMLElement, box: DOMRect, into: HTMLElement) {
  for (const name of ['data-id', 'data-card', 'data-flow', 'data-block']) el.removeAttribute(name);
  el.inert = true;
  el.style.cssText += `;position:absolute;margin:0;left:0;top:0;width:${box.width}px;height:${box.height}px;pointer-events:none`;
  into.append(el);
  const at = el.getBoundingClientRect();
  el.style.left = `${box.left - at.left}px`;
  el.style.top = `${box.top - at.top}px`;
  const gone = () => el.remove();
  el.animate([{ opacity: getComputedStyle(el).opacity }, { opacity: 0, scale: 0.98 }], { duration: 120, easing: 'ease-out', fill: 'forwards' }).finished.then(gone, gone);
}

/** `watch` reads everything that can change the list. It may give back what the
    list is about: when that is another thing, nothing flows. */
export function flow(root: () => HTMLElement | undefined, selector: string, watch: () => unknown, from = -8) {
  let about: unknown;
  let seen: Seen | null = null;

  const look = (box: HTMLElement): Seen => {
    const out: Seen = new Map();
    for (const el of box.querySelectorAll<HTMLElement>(selector)) if (!el.inert) out.set(el, el.getBoundingClientRect());
    return out;
  };

  function after() {
    const before = seen;
    const box = root();
    seen = null;
    if (!before || !box) return;
    const paused = new Map<HTMLElement, CSSNumberish | null>();
    for (const el of box.querySelectorAll<HTMLElement>(selector)) {
      const m = moving.get(el);
      if (m?.by.playState !== 'running') continue;
      paused.set(el, m.by.currentTime);
      m.by.cancel();
    }
    const now = look(box);
    const corner = box.getBoundingClientRect();
    /** How far each is from its new place. Its parts go with it. */
    const off = new Map<Element, { x: number; y: number }>();
    const gone = new Map<string, DOMRect>();
    for (const [el, b] of before) if (!now.has(el) && keyOf(el)) gone.set(keyOf(el)!, b);
    for (const [el, to] of now) {
      // It follows the hand and nothing else.
      if (el.classList.contains('held')) continue;
      const key = keyOf(el);
      let old = before.get(el) ?? (key ? gone.get(key) : undefined);
      if (old) off.set(el, { x: old.left - to.left, y: old.top - to.top });
      const on = paused.get(el);
      const m = moving.get(el);
      if (on != null && m && Math.abs(m.x - to.left + corner.left) < 0.5 && Math.abs(m.y - to.top + corner.top) < 0.5) {
        // Its goal is the same: it goes on as if nothing had been.
        m.by.currentTime = on;
        m.by.play();
        continue;
      }
      if (!near(to) && !(old && near(old))) continue;
      let around = el.parentElement;
      while (around && around !== box && !now.has(around)) around = around.parentElement;
      const whole = around && now.has(around) ? around : null;
      const along = whole && off.get(whole);
      if (along && old) old = new DOMRect(old.x - along.x, old.y - along.y, old.width, old.height);
      if (hand && key === hand.key) {
        fly(el, hand.box, to, 'settle');
        hand = null;
      } else if (old) fly(el, old, to);
      else if (!whole || along) move(el, to, [{ opacity: 0, translate: `0 ${from}px`, scale: 0.98 }, { opacity: 1, translate: '0 0', scale: 1 }]);
      if (key) gone.delete(key);
    }
    for (const [el, b] of before)
      if (!now.has(el) && !el.isConnected && near(b) && (!keyOf(el) || gone.has(keyOf(el)!))) fade(el, b, box);
  }

  $effect.pre(() => {
    const what = watch();
    untrack(() => {
      const box = root();
      if (box) box.dataset.flows = '';
      const same = JSON.stringify(what) === JSON.stringify(about);
      about = what;
      if (!box || !same || still() || document.hidden) return void (seen = null);
      seen ??= look(box);
      void tick().then(after);
    });
  });
}

/** Something carried is put down: it settles in its place, wherever that is now. */
export function putDown(key: string, box: DOMRect, change: () => void) {
  if (!still()) hand = { key, box };
  change();
  // Nothing has changed, or the change is still on its way: back to where it was.
  // The lists get to know a change before that.
  void tick()
    .then(tick)
    .then(tick)
    .then(() => {
      if (hand?.key !== key) return;
      hand = null;
      const el = [...document.querySelectorAll<HTMLElement>('[data-flow]')].find((x) => keyOf(x) === key);
      if (el) fly(el, box, el.getBoundingClientRect(), 'settle');
    });
}
