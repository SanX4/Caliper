<script lang="ts">
  // A year of days in weeks; the stronger the color, the more was done.
  import { app } from '../lib/app.svelte';
  import { onPhone } from '../lib/host';
  import { addDays, longDay, monthShort, parseDay, parts, t, weekdayShort } from '../lib/i18n.svelte';

  let { days, full, label, format }: { days: Record<string, number>; /** The amount with the strongest color. */ full: number; label: string; format: (n: number) => string } = $props();

  const WEEKS = 53;
  const GAP = 2;
  const LEAST = onPhone ? 13 : 9;
  /** Room for the names of the days, at least. */
  const NAMES = 32;

  let width = $state(0);
  let box = $state<HTMLElement>();
  const cell = $derived(Math.max(LEAST, Math.min(14, Math.floor((width - NAMES + GAP) / WEEKS) - GAP)));
  /** The names take what whole pixels leave over, so that the map ends where
      the page does. */
  const side = $derived(Math.max(NAMES, width - WEEKS * (cell + GAP) + GAP));
  $effect(() => {
    // Where it does not fit, the last weeks are seen first.
    if (box && width) box.scrollLeft = document.documentElement.dir === 'rtl' ? -box.scrollWidth : box.scrollWidth;
  });

  const first = $derived.by(() => {
    const today = app.today.day;
    const start = addDays(today, -((parseDay(today).getDay() - app.settings.week_start + 7) % 7));
    return addDays(start, -7 * (WEEKS - 1));
  });
  const cells = $derived(Array.from({ length: WEEKS * 7 }, (_, i) => addDays(first, i)).filter((d) => d <= app.today.day));
  const level = (n = 0) => (n <= 0 ? 0 : Math.min(4, Math.max(1, Math.ceil((n / Math.max(full, 1)) * 4))));
  /** A month is named above the week that has its first day. Where names would
      run into each other, every other one is left out. */
  const months = $derived.by(() => {
    const weeks = Array.from({ length: WEEKS - 2 }, (_, w) => ({ w, day: Array.from({ length: 7 }, (_, d) => addDays(first, w * 7 + d)).find((d) => parts(d).day === 1) }));
    const all = weeks.flatMap(({ w, day }) => (day ? [{ w, name: monthShort(day) }] : []));
    const longest = Math.max(...all.map((m) => m.name.length)) * 5.2 + 10;
    const every = Math.ceil(longest / (4 * (cell + GAP)));
    return all.filter((_, i) => i % every === 0);
  });
  const hint = (d: string) => `${longDay(d)}: ${format(days[d] ?? 0)}`;
  let over = $state<string | null>(null);
</script>

<div class="map" bind:clientWidth={width} style:--cell={`${cell}px`} style:--side={`${side}px`}>
  <div class="scroller" bind:this={box}>
    <div class="all">
      <div class="months" aria-hidden="true">{#each months as m (m.w)}<span style:grid-column={m.w + 1}>{m.name}</span>{/each}</div>
      <div class="names" aria-hidden="true">{#each [0, 2, 4] as i (i)}<span style:grid-row={i + 1}>{weekdayShort(addDays(first, i), true)}</span>{/each}</div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="days" role="img" aria-label={label} onpointerover={(e) => (over = (e.target as HTMLElement).dataset.day ?? null)} onpointerleave={() => onPhone || (over = null)}>
        {#each cells as d (d)}<i data-day={d} style:background={`var(--heat-${level(days[d])})`}></i>{/each}
      </div>
    </div>
  </div>
  <div class="foot">
    <span>{over ? hint(over) : ''}</span>
    <span class="scale">{t('stats.less')}{#each [0, 1, 2, 3, 4] as l (l)}<i style:background={`var(--heat-${l})`}></i>{/each}{t('stats.more')}</span>
  </div>
</div>

<style>
  .scroller {
    overflow-x: auto;
    /* A day grows a little under the pointer. */
    margin: 0 -3px;
    padding: 0 3px 3px;
  }
  .all {
    display: grid;
    grid-template-columns: var(--side) max-content;
    row-gap: var(--space-1);
  }
  .months {
    grid-column: 2;
    display: grid;
    grid-template-columns: repeat(53, var(--cell));
    gap: 2px;
    height: var(--high-0);
  }
  .months span {
    width: 0;
    grid-row: 1;
    white-space: nowrap;
  }
  .months span,
  .names span {
    font-size: var(--size-0);
    line-height: var(--high-0);
    color: var(--text-2);
  }
  .names,
  .days {
    display: grid;
    grid-template-rows: repeat(7, var(--cell));
    gap: 2px;
  }
  .names span {
    display: flex;
    align-items: center;
    height: var(--cell);
  }
  .days {
    grid-auto-flow: column;
    grid-auto-columns: var(--cell);
  }
  i {
    display: block;
    width: var(--cell);
    height: var(--cell);
    border-radius: 3px;
  }
  .days i {
    transition: scale var(--time-press) var(--spring-press);
  }
  .days i:hover {
    scale: 1.35;
    transition-duration: var(--quick);
  }
  .foot {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    margin-top: var(--space-1);
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .scale {
    display: flex;
    align-items: center;
    gap: 2px;
    white-space: nowrap;
  }
  .scale i:first-of-type {
    margin-inline-start: var(--space-1);
  }
  .scale i:last-of-type {
    margin-inline-end: var(--space-1);
  }
</style>
