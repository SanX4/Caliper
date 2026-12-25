<script lang="ts">
  // Minutes side by side, one hue. The exact number shows on hover and focus,
  // and the worklog has all of them as a table. A finger shows it as it goes
  // over the columns; the next touch on the same one opens it.
  import { onPhone } from '../lib/host';
  import { num, t } from '../lib/i18n.svelte';

  type Column = { key: string; label: string; value: number; hint: string };
  let { data, label, onpick }: { data: Column[]; label: string; onpick?: (key: string) => void } = $props();

  const STEPS = [5, 10, 15, 30, 60, 120, 180, 240, 360, 480, 720, 1440, 2880, 6000, 12000, 24000];
  const most = $derived(Math.max(0, ...data.map((d) => d.value)));
  /** Lines at round amounts, at most four of them. */
  const step = $derived(STEPS.find((s) => most / s <= 4) ?? Math.ceil(most / 4));
  const top = $derived(Math.max(step, Math.ceil(most / step) * step));
  const lines = $derived(Array.from({ length: most ? Math.round(top / step) : 0 }, (_, i) => (i + 1) * step));
  let width = $state(0);
  /** Names that would run into each other are left out. */
  const every = $derived.by(() => {
    const name = Math.max(...data.map((d) => d.label.length)) * 7 + 6;
    return Math.max(Math.ceil(data.length / 12), width && Math.ceil((data.length * name) / width));
  });
  let over = $state<string | null>(null);
  let before: string | null = null;
  function follow(e: PointerEvent) {
    if (!onPhone) return;
    if (e.type === 'pointerdown') before = over;
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const part = (e.clientX - box.left) / box.width;
    const i = Math.floor((document.documentElement.dir === 'rtl' ? 1 - part : part) * data.length);
    over = data[Math.max(0, Math.min(data.length - 1, i))]?.key ?? null;
  }
</script>

<div class="chart" role="group" aria-label={label}>
  <div class="plot">
    {#each lines as l (l)}<span class="grid" style:bottom={`${(l / top) * 100}%`}><small>{num(`${Math.floor(l / 60)}:${String(l % 60).padStart(2, '0')}`)}</small></span>{/each}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="columns" onpointerdown={follow} onpointermove={follow}>
      <!-- By place: from one week to another the columns grow and shrink. -->
      {#each data as d, i (i)}
        <!-- svelte-ignore a11y_mouse_events_have_key_events -->
        <button type="button" class="slot" aria-label={d.hint} onclick={() => (!onPhone || before === d.key) && onpick?.(d.key)} onmouseenter={() => onPhone || (over = d.key)} onmouseleave={() => onPhone || (over = null)} onfocus={() => onPhone || (over = d.key)} onblur={() => (over = null)}>
          <span class="bar" style:--empty={d.value > 0 ? `min(100% - 2px, ${(1 - d.value / top) * 100}%)` : '100%'}></span>
          {#if over === d.key && !onPhone}<span class={['tip', { left: i > data.length / 2 }]}>{d.hint}</span>{/if}
        </button>
      {/each}
    </div>
    {#if onPhone && over}<span class="tip above">{data.find((d) => d.key === over)?.hint}</span>{/if}
  </div>
  <div class="names" aria-hidden="true" bind:clientWidth={width}>{#each data as d, i (d.key)}<span>{i % every ? '' : d.label}</span>{/each}</div>
  {#if !most}<p class="none">{t('stats.nothing')}</p>{/if}
</div>

<style>
  .chart {
    position: relative;
  }
  .plot {
    position: relative;
    height: 180px;
    margin-inline-start: 52px;
    border-bottom: 1px solid var(--divider);
  }
  .grid {
    position: absolute;
    inset-inline: 0;
    border-top: 1px solid var(--line);
  }
  .grid small {
    position: absolute;
    top: calc(var(--high-1) / -2);
    inset-inline-end: calc(100% + var(--space-2));
    white-space: nowrap;
    font-size: var(--size-0);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .columns,
  .names {
    display: flex;
    height: 100%;
  }
  .columns {
    touch-action: pan-y;
  }
  .slot {
    position: relative;
    flex: 1 1 0;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    min-width: 0;
    padding: 0 1px;
  }
  .slot::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 4px 4px 0 0;
    background: var(--hover);
    opacity: 0;
    transition: opacity var(--smooth) var(--ease);
  }
  .slot:hover::before,
  .slot:focus-visible::before {
    opacity: 1;
  }
  .slot:focus-visible {
    outline: none;
  }
  .bar {
    width: 100%;
    max-width: 28px;
    height: 100%;
    background: var(--chart);
    clip-path: inset(var(--empty) 0 0 0 round 4px 4px 0 0);
    transition: clip-path var(--time-settle) var(--spring-settle);
  }
  @starting-style {
    .bar {
      clip-path: inset(100% 0 0 0 round 4px 4px 0 0);
    }
    .tip {
      opacity: 0;
      translate: 0 4px;
    }
  }
  .tip {
    position: absolute;
    z-index: 2;
    bottom: calc(100% - 40px);
    inset-inline-start: 50%;
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-m);
    background: var(--snack);
    color: var(--on-snack);
    box-shadow: var(--shadow-2);
    font-size: var(--size-1);
    line-height: var(--high-1);
    white-space: nowrap;
    pointer-events: none;
    transition:
      opacity var(--smooth) var(--ease),
      translate var(--time-open) var(--spring-open);
  }
  /* Across the page, where no side can cut it off. */
  .tip.above {
    bottom: calc(100% - 28px);
    inset-inline: -52px 0;
    width: fit-content;
    max-width: calc(100% + 52px);
    margin-inline: auto;
    white-space: normal;
    text-align: center;
  }
  .tip.left {
    inset-inline: auto 50%;
  }
  .names {
    height: 22px;
    margin-inline-start: 52px;
  }
  .names span {
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    justify-content: center;
    overflow: visible;
    white-space: nowrap;
    font-size: var(--size-0);
    line-height: 22px;
    color: var(--text-2);
  }
  .none {
    position: absolute;
    inset: 70px 0 auto 52px;
    text-align: center;
    color: var(--text-2);
  }
</style>
