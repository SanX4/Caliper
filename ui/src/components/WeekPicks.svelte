<script lang="ts">
  // The days of a week next to each other, equally wide.
  import { app } from '../lib/app.svelte';
  import { t, weekdayNames, weekdayShort } from '../lib/i18n.svelte';

  let { picked, ontoggle }: { picked: string[]; ontoggle: (day: string) => void } = $props();

  const NAMES = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];
  const names = $derived(weekdayNames());
  const order = $derived(Array.from({ length: 7 }, (_, i) => (i + app.settings.week_start) % 7));
</script>

<div class="picks week" role="group" aria-label={t('habit.days')}>
  <!-- The 7th of January 2024 was a Sunday. -->
  {#each order as d (d)}<button type="button" class="press" aria-pressed={picked.includes(NAMES[d])} aria-label={names[d]} title={names[d]} onclick={() => ontoggle(NAMES[d])}>{weekdayShort(`2024-01-${String(d + 7).padStart(2, '0')}`, true)}</button>{/each}
</div>

<style>
  .week {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
  }
  .week button {
    height: var(--control);
    padding: 0;
    text-align: center;
  }
</style>
