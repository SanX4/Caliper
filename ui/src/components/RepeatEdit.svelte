<script lang="ts">
  // Everything a repeating task can do.
  import type { Repeat, TaskDetails } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { dayNumber, parts, t, tn, weekdayNames, when, type Key } from '../lib/i18n.svelte';
  import DatePicker from './DatePicker.svelte';
  import Dialog from './Dialog.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import NumberField from './NumberField.svelte';
  import Segments from './Segments.svelte';
  import Switch from './Switch.svelte';

  let { task, onclose }: { task: TaskDetails; onclose: () => void } = $props();

  const NAMES = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];
  // svelte-ignore state_referenced_locally
  const old: Partial<Repeat> = task.repeat ?? {};
  // svelte-ignore state_referenced_locally
  const day = (task.due ?? app.today.day).slice(0, 10);
  const weekday = NAMES[new Date(`${day}T12:00`).getDay()];
  const week = Math.ceil(parts(day).day / 7);
  const nth = { week: old.month_week ?? (week > 4 ? -1 : week), weekday: old.month_weekday ?? weekday };

  let cycle = $state(old.cycle ?? 'weekly');
  let every = $state(old.every ?? 1);
  let weekdays = $state(old.weekdays?.length ? [...old.weekdays] : [weekday]);
  let anchor = $state<'day' | 'last' | 'nth'>(old.month_last_day ? 'last' : old.month_week ? 'nth' : 'day');
  let fromDone = $state(old.from_completion ?? false);
  let behind = $state(old.fall_behind ?? 'latest');
  let until = $state<string | null>(old.until ?? null);
  let paused = $state(old.paused ?? false);
  let resume = $state<string | null>(old.resume_day ?? null);

  const names = $derived(weekdayNames());
  const order = $derived(Array.from({ length: 7 }, (_, i) => (i + app.settings.week_start) % 7));
  const anchors = $derived([
    ['day', t('repeat.onDay', { n: dayNumber(day) })],
    ['last', t('repeat.lastDay')],
    ['nth', t('repeat.nthDay', { nth: t(`nth.${nth.week}` as Key), weekday: names[NAMES.indexOf(nth.weekday)] })],
  ] as const);

  async function save() {
    const repeat = {
      cycle,
      every,
      ...(cycle === 'weekly' && { weekdays: $state.snapshot(weekdays) }),
      ...(cycle === 'monthly' && (anchor === 'nth' ? { month_week: nth.week, month_weekday: nth.weekday } : { month_last_day: anchor === 'last' })),
      from_completion: fromDone,
      fall_behind: behind,
      until,
      paused,
      resume_day: paused ? resume : null,
    };
    if (await app.update(task.id, { repeat })) onclose();
  }
</script>

{#snippet date(value: string | null, label: string, none: string, pick: (day: string | null) => void)}
  <Menu {label} class="choice press" end>
    <Icon name="event" size={18} />{value ? when(value, app.today.day) : none}
    {#snippet content(close)}
      <DatePicker
        value={value ?? undefined}
        onpick={(v) => {
          close();
          pick(v && v.slice(0, 10));
        }}
      />
    {/snippet}
  </Menu>
{/snippet}

<Dialog title={t('task.repeats')} ready={every >= 1 && (cycle !== 'weekly' || weekdays.length > 0)} onsave={save} {onclose}>
  <Segments fill label={t('task.repeats')} options={(['daily', 'weekly', 'monthly', 'yearly'] as const).map((c) => [c, t(`repeat.${c}`)])} value={cycle} onchange={(c) => (cycle = c)} />
  <label class="line">
    <span>{t('repeat.every')}<small>{Number.isNaN(every) ? '' : tn(`cycle.${cycle}`, every)}</small></span>
    <NumberField live min={1} max={366} value={every} onchange={(n) => (every = n)} />
  </label>
  {#if cycle === 'weekly'}
    <div class="picks" role="group" aria-label={t('habit.days')}>
      {#each order as d (d)}<button
          type="button"
          class="press"
          aria-pressed={weekdays.includes(NAMES[d])}
          onclick={() => (weekdays = weekdays.includes(NAMES[d]) ? weekdays.filter((x) => x !== NAMES[d]) : [...weekdays, NAMES[d]])}>{names[d]}</button
        >{/each}
    </div>
  {:else if cycle === 'monthly'}
    <div class="picks" role="radiogroup" aria-label={t('repeat.monthly')}>
      {#each anchors as [a, label] (a)}<button type="button" class="press" role="radio" aria-checked={anchor === a} onclick={() => (anchor = a)}>{label}</button>{/each}
    </div>
  {/if}
  <label class="line">
    <span>{t('repeat.fromDone')}<small>{t('repeat.fromDone.hint')}</small></span>
    <Switch bind:checked={fromDone} />
  </label>
  {#if !fromDone}
    <div class="line">
      <span>{t('repeat.behind')}</span>
      <Menu class="choice press" end label={t('repeat.behind')} items={(['latest', 'keep', 'wait'] as const).map((b) => ({ label: t(`repeat.behind.${b}`), checked: behind === b, run: () => (behind = b) }))}
        >{t(`repeat.behind.${behind}`)}<Icon name="down" size={18} /></Menu
      >
    </div>
  {/if}
  <div class="line">
    <span>{t('repeat.until')}</span>
    {@render date(until, t('repeat.until'), t('repeat.forever'), (d) => (until = d))}
  </div>
  {#if task.repeat}
    <label class="line">
      <span>{t('repeat.paused')}<small>{t('repeat.paused.hint')}</small></span>
      <Switch bind:checked={paused} />
    </label>
    {#if paused}
      <div class="line">
        <span>{t('repeat.resume')}</span>
        {@render date(resume, t('repeat.resume'), t('repeat.byHand'), (d) => (resume = d))}
      </div>
    {/if}
  {/if}
</Dialog>

<style>
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 40px;
  }
  .line > span {
    min-width: 0;
  }
  small {
    display: block;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .line :global(.choice) {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 60%;
    min-height: var(--control);
    padding: 0 var(--space-3);
    border: 1px solid var(--divider);
    border-radius: var(--radius-m);
    text-align: start;
  }
</style>
