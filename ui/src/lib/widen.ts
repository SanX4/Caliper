// A panel at the side opens or closes. The page has its new width at once, and
// what stands in it glides there from where it was.
import { tick } from 'svelte';
import { onPhone } from './host';
import { spring, still } from './motion';

/** Each stands at the start or at the end of the page. What has `data-slides`
    is a column in it. */
const PARTS = [
  ['header .place, header .names, .scroll > *, .scroll [data-slides]', false],
  ['header .actions, .scroll .end', true],
] as const;

export function widen(change: () => void) {
  // On a phone they come over the page.
  if (still() || document.hidden || onPhone) return change();
  const rtl = document.documentElement.dir === 'rtl';
  const look = () =>
    PARTS.flatMap(([selector, end]) =>
      [...document.querySelectorAll<HTMLElement>(`main :is(${selector})`)].flatMap((el) => {
        const b = el.getBoundingClientRect();
        return b.bottom < 0 || b.top > innerHeight ? [] : [[el, end === rtl ? b.left : b.right] as const];
      }),
    );
  const before = new Map(look());
  const scroll = document.querySelector<HTMLElement>('.scroll')!;
  const old = scroll.getBoundingClientRect();
  change();
  void tick().then(() => {
    // What cuts off the page, or columns in it.
    const cuts = [scroll];
    for (let el = scroll.querySelector('[data-slides]')?.parentElement; el && el !== scroll; el = el.parentElement) if (getComputedStyle(el).overflowX !== 'visible') cuts.push(el);
    for (const el of [...before.keys(), ...cuts]) for (const a of el.getAnimations()) if (a.id === 'widen') a.cancel();
    // Where the page gets narrower, it is still seen until the panel is there.
    const now = scroll.getBoundingClientRect();
    const [left, right] = [Math.max(0, now.left - old.left), Math.max(0, old.right - now.right)];
    const page = document.querySelector('.scroll > *');
    const own = new Map<Element, number>();
    const wider = (el: HTMLElement) => {
      const { paddingLeft, paddingRight } = getComputedStyle(el);
      const as = { marginLeft: `${-left}px`, paddingLeft: `calc(${paddingLeft} + ${left}px)`, marginRight: `${-right}px`, paddingRight: `calc(${paddingRight} + ${right}px)` };
      el.animate([as, as], { duration: spring('open').duration, id: 'widen' });
    };
    const places = look();
    if (left + right) cuts.forEach(wider);
    for (const [el, x] of places) own.set(el, (before.get(el) ?? x) - x);
    for (const [el, x] of own) {
      // The page takes what is in it along.
      const by = x - (el !== page && page?.contains(el) ? (own.get(page) ?? 0) : 0);
      if (Math.abs(by) > 0.5) el.animate([{ translate: `${by}px 0` }, { translate: '0 0' }], { ...spring('open'), id: 'widen' });
    }
  });
}
