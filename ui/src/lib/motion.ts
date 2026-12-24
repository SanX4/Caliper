// The springs of tokens.css, for what has to be moved from here.

type Spring = 'press' | 'slide' | 'open' | 'settle';
/** Less motion was asked for: things are where they belong at once. */
export const still = () => document.documentElement.dataset.motion === 'less';

const read = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const milliseconds = (text: string) => parseFloat(text) * (text.endsWith('ms') ? 1 : 1000);

/** For `element.animate`. */
export const spring = (name: Spring) => ({ duration: milliseconds(read(`--time-${name}`)), easing: read(`--spring-${name}`) });

const curves = new Map<Spring, number[]>();
/** The way done after a part of its time, both from 0 to 1. */
function along(name: Spring, part: number) {
  let points = curves.get(name);
  if (!points) curves.set(name, (points = read(`--spring-${name}`).replace(/[^\d.,]/g, '').split(',').map(Number)));
  if (part >= 1) return 1;
  const at = Math.max(0, part) * (points.length - 1);
  const i = Math.floor(at);
  return points[i] + (points[i + 1] - points[i]) * (at - i);
}

/** The same for Svelte's transitions. It counts backwards when things go. */
export const springy = (name: Spring) => ({ duration: still() ? 0 : spring(name).duration, easing: (part: number) => along(name, part) });

/** Goes from one side of the window to the other, for panels. */
export const aside = (_: Element) => {
  const side = document.documentElement.dir === 'rtl' ? -100 : 100;
  return { ...springy('open'), css: (_t: number, left: number) => `translate: ${left * side}% 0` };
};
/** A dialog closes by itself, see base.css. It only has to stay so long. */
export const leaving = (box: HTMLDialogElement) => {
  box.close();
  return { duration: still() ? 0 : milliseconds(read('--smooth')) };
};

/** Lets something glide from where another one was. The side in front is ahead
    of the one behind, so it stretches on its way. */
export function glide(el: HTMLElement, from: DOMRect) {
  const to = el.getBoundingClientRect();
  const { duration } = spring('slide');
  if (!duration || !to.height || !from.height || from.top === to.top) return;
  const down = to.top > from.top;
  const STEPS = 30;
  const frames = Array.from({ length: STEPS + 1 }, (_, i) => {
    const part = i / STEPS;
    const [front, back] = [along('slide', part / 0.75), along('slide', part)];
    let top = from.top + (to.top - from.top) * (down ? back : front);
    let bottom = from.bottom + (to.bottom - from.bottom) * (down ? front : back);
    // Not longer than twice its size.
    const over = bottom - top - 2 * to.height;
    if (over > 0) down ? (top += over) : (bottom -= over);
    return { transform: `translateY(${(top - to.top).toFixed(2)}px) scaleY(${((bottom - top) / to.height).toFixed(3)})`, transformOrigin: 'top' };
  });
  el.animate(frames, { duration: duration * 1.15 });
}
