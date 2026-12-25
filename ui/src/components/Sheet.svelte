<script lang="ts">
  // Comes up from the lower edge over the page, on a phone. It can be pulled
  // down again. Messages and menus still come over it.
  import type { Snippet } from 'svelte';
  import { sheet } from '../lib/layers.svelte';
  import { spring } from '../lib/motion';

  let { open, onclose, label, children }: { open: boolean; onclose: () => void; label: string; children: Snippet } = $props();

  /** What is in it stays until it has gone. */
  let filled = $state(false);
  let up = $state(false);
  $effect(() => {
    if (open) {
      filled = true;
      // Laid out below the edge first, to come up from there.
      const frame = requestAnimationFrame(() => (up = true));
      return () => cancelAnimationFrame(frame);
    }
    up = false;
    const timer = setTimeout(() => (filled = false), spring('open').duration);
    return () => clearTimeout(timer);
  });
</script>

{#if filled}
  <button type="button" class={['behind', { up }]} tabindex="-1" aria-hidden="true" onclick={onclose}></button>
  <div class={['sheet', { up }]} role="dialog" tabindex="-1" aria-modal="true" aria-label={label} {@attach sheet(onclose, () => open)}>
    <i class="handle"></i>
    {@render children()}
  </div>
{/if}

<style>
  .behind {
    position: fixed;
    z-index: 20;
    inset: 0;
    background: var(--scrim);
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--leave) var(--ease);
  }
  .behind.up {
    opacity: 1;
    pointer-events: auto;
  }
  .sheet {
    position: fixed;
    z-index: 21;
    bottom: var(--keyboard, 0px);
    left: max(0px, (100% - 640px) / 2);
    display: flex;
    flex-direction: column;
    width: min(100%, 640px);
    max-height: var(--sheet-high);
    padding-bottom: var(--sheet-end);
    background: var(--sheet);
    border-radius: var(--radius-sheet) var(--radius-sheet) 0 0;
    translate: 0 100%;
    transform-origin: bottom;
    transition:
      translate var(--leave) var(--ease),
      scale var(--leave) var(--ease);
  }
  .sheet.up {
    translate: 0 0;
    transition:
      translate var(--time-open) var(--spring-open),
      scale var(--time-open) var(--spring-open);
  }
</style>
