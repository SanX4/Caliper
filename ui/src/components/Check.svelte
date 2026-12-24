<script lang="ts">
  import { t } from '../lib/i18n.svelte';

  let {
    done,
    onchange,
    running = false,
    small = false,
  }: { done: boolean; onchange: (done: boolean) => void; /** Its timer is on. */ running?: boolean; small?: boolean } = $props();
</script>

<button
  type="button"
  class={['check', { done, running, small }]}
  role="checkbox"
  aria-checked={done}
  aria-label={t(done ? 'task.reopen' : 'task.complete')}
  title={t(done ? 'task.reopen' : 'task.complete')}
  tabindex="-1"
  onclick={(e) => {
    e.stopPropagation();
    onchange(!done);
  }}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" />
    <polyline points="6,12 10.5,16.5 18,8" />
    <polygon points="10,7 10,17 17,12" />
  </svg>
</button>

<style>
  .check {
    flex: none;
    display: grid;
    place-items: center;
    /* Larger than it looks, so it is easy to hit. */
    width: 40px;
    height: 40px;
    border-radius: var(--radius);
  }
  svg {
    width: 22px;
    height: 22px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .small {
    width: 32px;
    height: 32px;
  }
  .small svg {
    width: 18px;
    height: 18px;
  }
  svg {
    transition: scale var(--time-press) var(--spring-press);
  }
  .check:hover svg {
    scale: 1.08;
  }
  .check:active svg {
    scale: 0.82;
    transition: scale var(--quick) var(--ease);
  }
  rect {
    opacity: 0.3;
    transition: opacity var(--smooth) var(--ease);
  }
  .check:hover rect {
    opacity: 0.6;
  }
  .done rect {
    opacity: 0.5;
  }
  /* Uncovered from its first stroke to its last, as it would be drawn. */
  polyline {
    clip-path: inset(-3px calc(100% + 3px) -3px -3px);
    transition: clip-path var(--enter) var(--ease-in);
  }
  .done polyline {
    clip-path: inset(-3px);
  }
  polygon {
    display: none;
    stroke: none;
    fill: var(--running);
  }
  .running:not(.done, :hover) polygon {
    display: block;
  }
  .check:focus-visible {
    outline-offset: -4px;
  }
</style>
