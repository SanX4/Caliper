<script lang="ts">
  import type { Habit } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { t, weekdayNames } from '../lib/i18n.svelte';
  import Dialog from './Dialog.svelte';
  import NumberField from './NumberField.svelte';
  import Segments from './Segments.svelte';

  let { habit, taken, onclose }: { habit: Habit | null; taken: Habit[]; onclose: () => void } = $props();

  const NAMES = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];
  // svelte-ignore state_referenced_locally
  const start = habit;
  let title = $state(start?.title ?? '');
  let kind = $state(start?.kind ?? 'count');
  let direction = $state(start?.direction ?? 'build');
  let goal = $state(start?.goal ?? 1);
  let weekdays = $state(start ? [...start.weekdays] : [...NAMES]);
  const names = $derived(weekdayNames());
  const order = $derived(Array.from({ length: 7 }, (_, i) => (i + app.settings.week_start) % 7));
  const used = $derived(taken.some((h) => h.id !== start?.id && h.title.trim().toLowerCase() === title.trim().toLowerCase()));

  function choose(k: Habit['kind']) {
    if (kind !== k) goal = k === 'time' ? 15 : 1;
    kind = k;
  }
  function toggle(d: string) {
    weekdays = weekdays.includes(d) ? weekdays.filter((x) => x !== d) : [...weekdays, d];
  }
  async function save() {
    const data = { title: title.trim(), direction, goal: Math.round(goal), weekdays: $state.snapshot(weekdays), ...(!start && { kind }) };
    if (await app.run('manage_habits', start ? { update: [{ id: start.id, ...data }] } : { create: [data] })) onclose();
  }
</script>

<Dialog title={t(habit ? 'habit.edit' : 'habit.new')} ready={!!title.trim() && !used && goal >= 1 && weekdays.length > 0} onsave={save} {onclose}>
  <div>
    <input class="field" bind:value={title} dir={title ? 'auto' : undefined} placeholder={t('habit.example')} aria-label={t('name')} aria-invalid={used} />
    {#if used}<p class="bad" role="alert">{t('edit.taken')}</p>{/if}
  </div>
  {#if !habit}
    <Segments fill label={t('habit.kind')} options={(['count', 'time'] as const).map((k) => [k, t(`habit.${k}`)])} value={kind} onchange={choose} />
  {/if}
  <Segments fill label={t('habit.direction')} options={(['build', 'avoid'] as const).map((d) => [d, t(`habit.${d}`)])} value={direction} onchange={(d) => (direction = d)} />
  <label>
    <span>{t(direction === 'avoid' ? 'habit.limit' : 'habit.goal')} ({t(kind === 'time' ? 'habit.minutes' : 'habit.times')})</span>
    <NumberField live width={96} min={1} max={100000} value={goal} onchange={(n) => (goal = n)} />
  </label>
  <div class="picks" role="group" aria-label={t('habit.days')}>
    {#each order as d (d)}<button type="button" class="press" aria-pressed={weekdays.includes(NAMES[d])} onclick={() => toggle(NAMES[d])}>{names[d]}</button>{/each}
  </div>
</Dialog>

<style>
  label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .bad {
    padding-top: var(--space-2);
    font-size: var(--size-1);
    color: var(--danger-text);
  }
</style>
