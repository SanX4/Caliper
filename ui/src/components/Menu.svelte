<script lang="ts" module>
  import type { IconName } from './Icon.svelte';

  export type Tile = { label: string; icon?: IconName; color?: string; run: () => void; checked?: boolean };
  export type MenuItem =
    | { label: string; icon?: IconName; color?: string; run: () => void; checked?: boolean; danger?: boolean; hint?: string }
    | { heading: string }
    /** Choices next to each other. */
    | { tiles: Tile[]; label: string }
    | 'line';
</script>

<script lang="ts">
  // A button that opens a small list of choices. Uses the browser's popover,
  // which is drawn above everything and closes by itself.
  import { flushSync, type Snippet } from 'svelte';
  import { onPhone } from '../lib/host';
  import { sheet } from '../lib/layers.svelte';
  import { spring } from '../lib/motion';
  import Icon from './Icon.svelte';

  let {
    items = [],
    label,
    class: name = '',
    end = false,
    up = false,
    wide = false,
    children,
    content,
    onopen,
  }: {
    items?: MenuItem[];
    label: string;
    class?: string;
    end?: boolean;
    up?: boolean;
    wide?: boolean;
    /** Without it there is no button, and only `openAt` opens the menu. */
    children?: Snippet;
    /** Shown instead of `items`. */
    content?: Snippet<[() => void]>;
    onopen?: () => void;
  } = $props();

  let button = $state<HTMLButtonElement>();
  let panel: HTMLDivElement;
  let open = $state(false);
  /** What is in it stays while it fades away. */
  let filled = $state(false);
  let emptying = 0;
  let point: { x: number; y: number } | null = null;
  let before: HTMLElement | null = null;

  const close = () => {
    panel.hidePopover();
    if (!onPhone) (button ?? before)?.focus();
  };

  /** Opens it where the pointer is, as for a right click. */
  export function openAt(x: number, y: number) {
    point = { x, y };
    before = document.activeElement as HTMLElement;
    if (open) place();
    else show();
  }

  /** Its place is known before it is seen for the first time. */
  function show() {
    clearTimeout(emptying);
    if (onPhone) before = document.activeElement as HTMLElement;
    onopen?.();
    flushSync(() => (filled = true));
    panel.showPopover({ source: point ? undefined : button });
    if (onPhone) {
      // The keyboard goes, and what is behind takes no touch.
      before?.blur();
      window.addEventListener('click', outside, true);
      return;
    }
    place();
    const first = ['input', '.item', 'button'].map((x) => panel.querySelector<HTMLElement>(x)).find((x) => x);
    first?.focus({ preventScroll: true });
  }

  const outside = (e: Event) => panel.contains(e.target as Node) || (e.preventDefault(), e.stopPropagation());

  function place() {
    // A sheet has its place, see styles/phone.css.
    if (onPhone) return;
    const { offsetWidth: w, offsetHeight: h } = panel;
    const rtl = document.documentElement.dir === 'rtl';
    const b = point ? new DOMRect(point.x, point.y) : button!.getBoundingClientRect();
    const gap = point ? 0 : 4;
    const fits = b.bottom + gap + h <= innerHeight - 8;
    const above = b.top - h - gap >= 8;
    const below = up ? !above : fits || b.top < innerHeight - b.bottom;
    // Where it would cover what was pressed, it stands beside it if it can.
    const sides = fits || above ? [] : [b.left - gap - w, b.right + gap].filter((x) => x >= 8 && x + w <= innerWidth - 8);
    const left = sides[0] ?? (rtl !== end ? b.right - w : b.left);
    const x = Math.max(8, Math.min(left, innerWidth - w - 8));
    const y = Math.max(8, Math.min(below ? b.bottom + gap : b.top - h - gap, innerHeight - h - 8));
    // It grows out of what was pressed.
    const inside = (n: number, most: number) => Math.max(0, Math.min(n, most));
    panel.style.cssText = `left:${x}px;top:${y}px;transform-origin:${inside(b.left + Math.min(b.width, w) / 2 - x, w)}px ${inside(below ? b.bottom - y : b.top - y, h)}px`;
  }

  function toggled(e: ToggleEvent) {
    open = e.newState === 'open';
    if (open) return;
    emptying = window.setTimeout(() => (filled = false), spring('open').duration && (onPhone ? 240 : 160));
    if (!onPhone) return;
    // Later than the click that closed it.
    setTimeout(() => window.removeEventListener('click', outside, true), 50);
    // Whoever was writing goes on with it.
    if (before?.matches('input, textarea') && before.isConnected) before.focus();
  }

  function keys(e: KeyboardEvent) {
    const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (!by) return;
    const all = [...panel.querySelectorAll<HTMLElement>('[role^="menuitem"]')];
    if (!all.length) return;
    e.preventDefault();
    const at = all.indexOf(document.activeElement as HTMLElement) + by;
    all[(at + all.length) % all.length].focus();
  }

  const choose = (run: () => void) => {
    close();
    run();
  };
</script>

{#if children}
  <button
    bind:this={button}
    type="button"
    class={name}
    aria-haspopup={content ? 'dialog' : 'menu'}
    aria-expanded={open}
    aria-label={label}
    title={label}
    onclick={(e) => {
      e.stopPropagation();
      point = null;
      if (open) close();
      else show();
    }}
    onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && e.stopPropagation()}>{@render children()}</button
  >
{/if}
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  bind:this={panel}
  popover="auto"
  class={['panel', { wide, custom: content }]}
  role={content ? 'dialog' : 'menu'}
  aria-label={label}
  tabindex="-1"
  ontoggle={toggled}
  {@attach sheet(() => panel.hidePopover())}
  onkeydown={(e) => {
    e.stopPropagation();
    keys(e);
  }}
  onclick={(e) => e.stopPropagation()}
  onpointerdown={(e) => e.stopPropagation()}
>
  {#if filled}
    {#if content}
      {@render content(close)}
    {:else}
      {#each items as item, i (i)}
        {#if item === 'line'}
          <hr />
        {:else if 'heading' in item}
          <p class="heading own-dir">{item.heading}</p>
        {:else if 'tiles' in item}
          <div class="tiles" role="group" aria-label={item.label}>
            {#each item.tiles as tile (tile.label)}
              <button
                type="button"
                role={tile.checked === undefined ? 'menuitem' : 'menuitemradio'}
                aria-checked={tile.checked}
                class="tile"
                tabindex="-1"
                onclick={() => choose(tile.run)}
              >
                {#if tile.icon}<span style:color={tile.color}><Icon name={tile.icon} /></span>{/if}
                <span class="cut">{tile.label}</span>
              </button>
            {/each}
          </div>
        {:else}
          <button
            type="button"
            role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
            aria-checked={item.checked}
            class={['item', { danger: item.danger }]}
            tabindex="-1"
            onclick={() => choose(item.run)}
          >
            {#if item.icon}<span class="icon" style:color={item.color}><Icon name={item.icon} /></span>{/if}
            <span class="cut own-dir">{item.label}</span>
            {#if item.hint}<kbd>{item.hint}</kbd>{/if}
            {#if item.checked}<span class="mark"><Icon name="check" size={18} /></span>{/if}
          </button>
        {/if}
      {/each}
    {/if}
  {/if}
</div>

<style>
  .panel {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: var(--space-2) 0;
    min-width: 180px;
    max-width: min(320px, calc(100vw - 16px));
    max-height: calc(100vh - 16px);
    overflow: auto;
    background: var(--floating);
    color: var(--text);
    border: 0;
    border-radius: var(--radius-l);
    box-shadow:
      0 0 0 1px var(--ring),
      var(--shadow-3);
    opacity: 0;
    scale: 0.97;
    transition:
      opacity var(--smooth) var(--ease),
      scale var(--smooth) var(--ease),
      overlay var(--smooth) allow-discrete,
      display var(--smooth) allow-discrete;
  }
  /* While it goes, what is below can be pressed again. */
  .panel:not(:popover-open) {
    pointer-events: none;
  }
  .wide {
    width: 320px;
  }
  .custom {
    max-width: calc(100vw - 16px);
  }
  .panel:popover-open {
    opacity: 1;
    scale: 1;
    transition:
      opacity var(--quick) var(--ease),
      scale var(--time-open) var(--spring-open);
  }
  @starting-style {
    .panel:popover-open {
      opacity: 0;
      scale: 0.86;
    }
  }
  .panel .item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: calc(100% - 2 * var(--space-2));
    height: 40px;
    margin-inline: var(--space-2);
    padding: 0 var(--space-2);
    border-radius: var(--radius-m);
    transition:
      background-color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .panel .item:hover,
  .panel .item:focus-visible {
    background: var(--hover);
    outline: none;
    transition-duration: 0ms, var(--time-press);
  }
  .panel .item:active {
    background: var(--pressed);
    scale: 0.98;
    transition-duration: 0ms, var(--quick);
  }
  .icon {
    color: var(--text-2);
  }
  .danger .icon {
    color: var(--danger);
  }
  .mark,
  kbd {
    margin-inline-start: auto;
    padding-inline-start: var(--space-4);
  }
  .mark {
    color: var(--brand);
  }
  kbd {
    font: inherit;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  :global([data-phone]) .panel .item {
    height: 52px;
    gap: var(--space-4);
    padding: 0 var(--space-4);
  }
  :global([data-phone]) kbd {
    display: none;
  }
  :global([data-phone]) .tile {
    min-height: 60px;
  }
  :global([data-phone]) .heading {
    overflow: hidden;
    padding: var(--space-1) var(--space-5) var(--space-3);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .heading {
    padding: var(--space-2) var(--space-4) 2px;
    font-size: var(--size-1);
    font-weight: 500;
    color: var(--text-2);
  }
  hr {
    border: 0;
    border-top: 1px solid var(--divider);
    margin: var(--space-2) 0;
  }
  .tiles {
    display: flex;
    gap: var(--space-1);
    padding: 0 var(--space-2);
  }
  .tiles + .tiles {
    margin-top: var(--space-1);
  }
  .tile {
    flex: 1 1 0;
    min-width: 0;
    display: grid;
    justify-items: center;
    align-content: center;
    gap: var(--space-1);
    min-height: var(--control);
    padding: 7px 2px;
    border-radius: var(--radius-m);
    font-size: var(--size-1);
    line-height: var(--high-0);
    transition:
      background-color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .tile:active {
    scale: 0.94;
    transition-duration: 0ms, var(--quick);
  }
  .tile .cut {
    max-width: 100%;
  }
  .tile:hover {
    background: var(--hover);
  }
  .tile[aria-checked='true'] {
    background: var(--selected);
    color: var(--text-strong);
    font-weight: 500;
  }
  .tile:focus-visible {
    outline-offset: -2px;
  }
</style>
