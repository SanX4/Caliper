<script lang="ts" generics="T extends string | number | boolean">
  // Choices next to each other, one of them taken. The thumb slides to the one
  // that is chosen and can be dragged there. What it covers is drawn a second
  // time in its colors and cut out, so letters change color as it passes.
  import { untrack } from 'svelte';

  let {
    options,
    value,
    onchange,
    label,
    tabs = false,
    fill = false,
    dir,
    turns,
  }: {
    options: readonly (readonly [T, string])[];
    /** Null: none of them is taken. */
    value: T | null | undefined;
    onchange: (value: T) => void;
    label: string;
    /** They show different pages, instead of being values. */
    tabs?: boolean;
    /** As wide as there is room, all of them equal. */
    fill?: boolean;
    /** The order stays the same in every language. */
    dir?: 'ltr' | 'rtl';
    /** What changes in the whole window with it, see app.svelte.ts. */
    turns?: string;
  } = $props();

  type Sides = { left: number; right: number };
  let box: HTMLElement;
  /** Where each choice is, from the left and the right side of the box. */
  let places = $state.raw<Sides[]>([]);
  /** The thumb while it is dragged. */
  let held = $state.raw<Sides | null>(null);
  /** It jumps to its place instead of sliding: at first, and when sizes change. */
  let still = $state(true);

  const at = $derived(options.findIndex(([v]) => v === value));
  const spot = $derived(held ?? places[at]);
  let before = 0;
  /** The side in front moves faster than the one behind, which stretches it. */
  const way = $derived.by(() => {
    const left = spot?.left ?? 0;
    const moved = left < before ? 'left' : 'right';
    before = left;
    return moved;
  });

  function measure() {
    const next = ([...box.querySelectorAll('button')] as HTMLElement[]).map((b) => ({ left: b.offsetLeft, right: box.clientWidth - b.offsetLeft - b.offsetWidth }));
    if (next.length === places.length && next.every((x, i) => x.left === places[i].left && x.right === places[i].right)) return;
    still = true;
    places = next;
    // Two frames: one to put it there, one before it may slide again.
    requestAnimationFrame(() => requestAnimationFrame(() => (still = false)));
  }
  $effect(() => {
    void options.length;
    const sizes = new ResizeObserver(() => untrack(measure));
    sizes.observe(box);
    for (const b of box.querySelectorAll('button')) sizes.observe(b);
    return () => sizes.disconnect();
  });

  function grab(e: PointerEvent) {
    if (e.button !== 0 || places.length < 2) return;
    const middle = (s: Sides) => (s.left + box.clientWidth - s.right) / 2;
    const wide = (s: Sides) => box.clientWidth - s.left - s.right;
    const from = box.getBoundingClientRect().left;
    const taken = places[at];
    const on = !!taken && e.clientX - from >= taken.left && e.clientX - from <= box.clientWidth - taken.right;
    /** From where it was taken to its middle. */
    const off = on ? middle(taken) - (e.clientX - from) : 0;
    const order = [...places.keys()].sort((a, b) => middle(places[a]) - middle(places[b]));
    let nearest = at;
    const move = (m: PointerEvent) => {
      if (!held && Math.abs(m.clientX - e.clientX) < 4) return;
      if (!held) box.setPointerCapture(e.pointerId);
      const x = m.clientX - from + off;
      const first = middle(places[order[0]]);
      const last = middle(places[order[order.length - 1]]);
      const center = Math.min(last, Math.max(first, x));
      // Between two choices it is as wide as it is near to each.
      const next = Math.max(1, order.findIndex((i) => middle(places[i]) >= center));
      const [a, b] = [places[order[next - 1]], places[order[next]]];
      const part = (center - middle(a)) / (middle(b) - middle(a));
      const half = (wide(a) + (wide(b) - wide(a)) * part) / 2;
      nearest = order[part < 0.5 ? next - 1 : next];
      held = { left: center - half, right: box.clientWidth - center - half };
    };
    const stop = (u: PointerEvent) => {
      box.removeEventListener('pointermove', move);
      box.removeEventListener('pointerup', stop);
      box.removeEventListener('pointercancel', stop);
      if (!held) return;
      held = null;
      if (u.type === 'pointerup' && nearest >= 0 && nearest !== at) onchange(options[nearest][0]);
    };
    box.addEventListener('pointermove', move);
    box.addEventListener('pointerup', stop);
    box.addEventListener('pointercancel', stop);
  }

  function keys(e: KeyboardEvent) {
    const right = getComputedStyle(box).direction === 'rtl' ? -1 : 1;
    const by = { ArrowRight: right, ArrowLeft: -right, ArrowDown: 1, ArrowUp: -1 }[e.key];
    const n = options.length;
    const to = by ? (Math.max(at, 0) + by + n) % n : e.key === 'Home' ? 0 : e.key === 'End' ? n - 1 : -1;
    if (to < 0) return;
    e.preventDefault();
    e.stopPropagation();
    box.querySelectorAll('button')[to].focus();
    if (to !== at) onchange(options[to][0]);
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div bind:this={box} class={['tabs', { fill, held, still }]} role={tabs ? 'tablist' : 'radiogroup'} aria-label={label} {dir} data-way={way} data-turns={turns} onpointerdown={grab} onkeydown={keys}>
  {#each options as [v, text], i (v)}
    <button
      type="button"
      role={tabs ? 'tab' : 'radio'}
      aria-checked={tabs ? undefined : i === at}
      aria-selected={tabs ? i === at : undefined}
      class="own-dir"
      tabindex={i === Math.max(at, 0) ? 0 : -1}
      onclick={() => i !== at && onchange(v)}>{text}</button
    >
  {/each}
  <div class={['lit', { none: !spot }]} aria-hidden="true" style:--left={`${spot?.left ?? 0}px`} style:--right={`${spot?.right ?? 0}px`}>
    {#each options as [v, text] (v)}<span class="own-dir">{text}</span>{/each}
  </div>
</div>

<style>
  .tabs {
    position: relative;
    display: flex;
    gap: 2px;
    max-width: 100%;
    height: var(--control);
    padding: 3px;
    border-radius: var(--radius);
    background: var(--field);
    font-weight: 500;
    touch-action: pan-y;
  }
  button,
  span {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 var(--space-3);
    border-radius: var(--radius-m);
    white-space: nowrap;
  }
  .fill > button,
  .fill span {
    flex: 1 1 0;
    min-width: 0;
    padding: 0 var(--space-1);
  }
  button {
    color: var(--text-2);
    transition: scale var(--time-press) var(--spring-press);
  }
  button:hover {
    color: var(--text-strong);
  }
  button:active {
    scale: 0.95;
    transition: scale var(--quick) var(--ease);
  }
  .lit {
    position: absolute;
    inset: 0;
    display: flex;
    gap: inherit;
    padding: inherit;
    border-radius: inherit;
    background: var(--primary);
    color: var(--on-primary);
    pointer-events: none;
    clip-path: inset(calc(3px + var(--inset)) calc(var(--right) + var(--inset)) calc(3px + var(--inset)) calc(var(--left) + var(--inset)) round var(--radius-m));
    --front: calc(var(--time-slide) * 0.8);
    --back: calc(var(--time-slide) * 1.15);
    transition:
      --left var(--back) var(--spring-slide),
      --right var(--front) var(--spring-slide),
      --inset var(--time-press) var(--spring-press),
      opacity var(--smooth) var(--ease);
  }
  [data-way='left'] > .lit {
    transition-duration: var(--front), var(--back), var(--time-press), var(--smooth);
  }
  /* The thumb gives way when it is pressed itself. */
  .held > .lit,
  .tabs:has(> [aria-checked='true']:active, > [aria-selected='true']:active) > .lit {
    --inset: 1.5px;
  }
  .none {
    opacity: 0;
  }
  /* Close behind the pointer. */
  .held > .lit {
    transition-duration: 60ms;
    transition-timing-function: linear;
  }
  .still > .lit {
    transition: none;
  }
</style>
