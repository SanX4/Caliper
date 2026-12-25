// From one screen to another. What is seen of the old one stays as a picture
// that fades while the new one glides in, from the side it has in the sidebar.
// The new screen is there at once and takes every click.
import { tick } from 'svelte';
import { onPhone } from './host';
import { glide, spring, still } from './motion';

type Pair = [Element, Element];

/** A copy of what is in view. The rest only keeps its size. */
function picture(from: Element, view: DOMRect, scrolled: Pair[]): Element {
  if (from instanceof SVGElement) return from.cloneNode(true) as Element;
  const to = from.cloneNode(false) as HTMLElement;
  for (const name of ['id', 'data-id', 'data-tasks', 'data-card', 'data-drop']) to.removeAttribute(name);
  if (from.matches('dialog, [popover]')) return to;
  const b = from.getBoundingClientRect();
  if (b.height && (b.bottom < view.top || b.top > view.bottom)) {
    to.style.cssText += `;flex:none;width:${b.width}px;height:${b.height}px`;
    return to;
  }
  if (from instanceof HTMLInputElement || from instanceof HTMLTextAreaElement) (to as HTMLInputElement).value = from.value;
  if (from.scrollTop || from.scrollLeft) scrolled.push([from, to]);
  for (const x of from.childNodes) to.append(x instanceof Element ? picture(x, view, scrolled) : x.cloneNode());
  return to;
}

/** Puts the picture over the thing itself, and lets it fade away. */
function leave(el: HTMLElement) {
  const box = el.offsetParent as HTMLElement;
  const seen = getComputedStyle(el);
  const [opacity, translate] = [seen.opacity, seen.translate];
  const scrolled: Pair[] = [];
  const copy = picture(el, box.getBoundingClientRect(), scrolled) as HTMLElement;
  copy.inert = true;
  copy.style.cssText += `;position:absolute;margin:0;pointer-events:none;left:${el.offsetLeft}px;top:${el.offsetTop}px;width:${el.offsetWidth}px;height:${el.offsetHeight}px`;
  box.append(copy);
  for (const [x, y] of scrolled) [y.scrollTop, y.scrollLeft] = [x.scrollTop, x.scrollLeft];
  copy.animate([{ opacity, translate }, { opacity: 0, translate }], { duration: 90, easing: 'ease-out', fill: 'forwards' }).finished.then(
    () => copy.remove(),
    () => copy.remove(),
  );
}

function arrive(el: HTMLElement | null, by: string) {
  el?.animate([{ translate: by }, { translate: '0 0' }], spring('open'));
  el?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 170, delay: 45, easing: 'ease-out', fill: 'backwards' });
}

/** Where a screen comes from: the entries stand below each other, or next to
    each other in the bar of a phone. */
const aside = (by: number) => (onPhone ? `${2 * by * (document.documentElement.dir === 'rtl' ? -1 : 1)}px 0` : `0 ${by}px`);

const find = (selector: string) => document.querySelector<HTMLElement>(selector);
/** Its place among the entries of the sidebar. Screens without one come last. */
const place = () => {
  const entries = [...document.querySelectorAll('nav .link')];
  const at = entries.findIndex((x) => x.ariaCurrent);
  return at < 0 ? entries.length : at;
};

/** To be called before the screen changes. It gives back what to call when the
    new one is there, and when its data is. */
export function turnPage() {
  const nothing = { there: () => {}, filled: () => {} };
  const names = ['header .place', 'header .names'];
  const scroll = find('.scroll');
  if (still() || document.hidden || !scroll) return nothing;
  const before = place();
  const mark = find('nav .here')?.getBoundingClientRect();
  // Only the last of several quick changes is worth a picture.
  document.querySelectorAll('.view > [inert]').forEach((x) => x.remove());
  let way = 1;
  leave(scroll);
  for (const name of names) leave(find(name)!);
  return {
    there() {
      way = place() < before ? -1 : 1;
      scroll.scrollTop = 0;
      for (const name of names) arrive(find(name), aside(5 * way));
      const here = find('nav .here');
      if (here && mark) glide(here, mark);
    },
    filled: () => arrive(scroll, aside(14 * way)),
  };
}

/** The same for parts of a screen, when they show another month or tab: `x`
    along the lines, `y` down, in pixels. Each stands in a box of its own. */
export function turnPart(parts: (HTMLElement | undefined)[], change: () => void, { x = 0, y = 0 }: { x?: number; y?: number }) {
  if (still()) return change();
  const here = parts.filter((el) => !!el);
  const by = `${x * (document.documentElement.dir === 'rtl' ? -1 : 1)}px ${y}px`;
  for (const el of here) {
    for (const old of el.parentElement!.querySelectorAll(':scope > [inert]')) old.remove();
    leave(el);
  }
  change();
  void tick().then(() => here.forEach((el) => arrive(el, by)));
}
