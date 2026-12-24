/** Changes the whole window in one soft movement, see base.css for how it looks.
    The browser shows pictures of the page meanwhile, which take no pointer:
    whoever presses something ends the movement and has pressed it. */
export function turnOver(types: string[], update: () => void) {
  const turn = document.startViewTransition({ types, update });
  const root = document.documentElement;
  const listening = new AbortController();
  const on = { signal: listening.signal, capture: true };
  addEventListener('wheel', () => turn.skipTransition(), { ...on, passive: true });
  addEventListener(
    'pointerdown',
    (e) => {
      if (e.target !== root) return;
      turn.skipTransition();
      const below = document.elementFromPoint(e.clientX, e.clientY);
      if (!below || below === root) return;
      e.stopImmediatePropagation();
      below.dispatchEvent(new PointerEvent('pointerdown', e));
      // The browser saw both ends of this click on the root.
      const click = (c: MouseEvent) => {
        if (c.target !== root) return;
        c.stopImmediatePropagation();
        const under = document.elementFromPoint(c.clientX, c.clientY);
        if (!(under instanceof HTMLElement || under instanceof SVGElement) || !(under.contains(below) || below.contains(under))) return;
        under.closest<HTMLElement>('input, textarea, button')?.focus();
        under.dispatchEvent(new MouseEvent('click', c));
      };
      addEventListener('click', click, { capture: true, once: true });
      addEventListener('pointerup', () => setTimeout(() => removeEventListener('click', click, true)), { once: true });
    },
    on,
  );
  // One that comes right after ends it, and a window that is hidden has none.
  turn.ready.catch(() => {});
  void turn.finished.finally(() => listening.abort());
}
