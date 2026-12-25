<script lang="ts">
  import type { Habit } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { onPhone } from '../lib/host';
  import { addDays, dayNumber, duration, languageList, locale, longDay, num, parseDay, t, weekdayShort } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import { hold, tremble } from '../lib/touch';
  import HabitEdit from './HabitEdit.svelte';
  import HeatMap from './HeatMap.svelte';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import PlayPause from './PlayPause.svelte';

  type Data = { habits: Habit[]; watch?: { habit: string; elapsed_ms: number; at_ms: number } };
  const NAMES = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'];

  const data = live<Data>(() => ['manage_habits', {}]);
  const habits = $derived((data.value?.habits ?? []).filter((h) => !h.archived));
  const archived = $derived((data.value?.habits ?? []).filter((h) => h.archived));
  let all = $state(false);
  const watch = $derived(data.value?.watch);
  const days = $derived(Array.from({ length: 7 }, (_, i) => addDays(app.today.day, i - 6)));
  let opened = $state<string | null>(null);
  const year = live<{ id: string; days: Record<string, number> }>(() => (opened ? ['get_habit', { id: opened }] : null));
  let editing = $state.raw<Habit | 'new' | null>(null);
  let list = $state<HTMLElement>();
  flow(
    () => list,
    'li, .year, .old',
    () => {
      void [data.value, opened, year.value, all];
      // Nothing comes in softly when the screen itself does.
      return [!data.value, locale.language].join();
    },
  );

  let now = $state(Date.now());
  $effect(() => {
    if (!watch) return;
    const tick = () => {
      now = Date.now();
    };
    tick();
    // Nobody sees the seconds of a hidden window.
    const timer = setInterval(() => document.hidden || tick(), 1000);
    return () => clearInterval(timer);
  });
  const clock = $derived.by(() => {
    const s = watch ? Math.max(0, Math.floor((watch.elapsed_ms + now - watch.at_ms) / 1000)) : 0;
    return num(`${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`);
  });

  const value = (h: Habit, day: string) => h.last_30_days[day] ?? 0;
  const show = (h: Habit, n: number) => (h.kind === 'time' ? duration(n) : num(Math.round(n)));
  const met = (h: Habit, day: string) => (h.direction === 'avoid' ? value(h, day) < h.goal : value(h, day) >= h.goal);
  const wanted = (h: Habit, day: string) => h.weekdays.includes(NAMES[parseDay(day).getDay()]);
  const log = (h: Habit, day: string, change: { add?: number; value?: number }) => app.run('manage_habits', { log: [{ habit: h.id, day, ...change }] });
  /** One tap on a day: done or not, one more, or five more minutes. */
  const tap = (h: Habit, day: string) => (h.kind === 'count' && h.goal === 1 && h.direction === 'build' ? log(h, day, { value: value(h, day) ? 0 : 1 }) : log(h, day, { add: h.kind === 'time' ? 5 : 1 }));
  /** A right click, or a finger that rests. */
  function less(e: Event, h: Habit, day: string) {
    e.preventDefault();
    if (!value(h, day)) return;
    void log(h, day, { add: h.kind === 'time' ? -5 : -1 });
  }
  const goal = (h: Habit) =>
    `${t(h.direction === 'avoid' ? 'habit.lessThan' : 'habit.goalOf', { n: show(h, h.goal) })}${h.weekdays.length < 7 ? ` (${languageList(h.weekdays)})` : ''}`;
  const actions = (h: Habit): MenuItem[] => [
    { label: t('edit'), icon: 'edit', run: () => (editing = h) },
    { label: t('project.archive'), icon: 'archive', run: () => void app.archive('habit', h.id, h.title) },
    'line',
    { label: t('task.delete'), icon: 'trash', danger: true, run: () => void app.run('manage_habits', { delete: [h.id] }) },
  ];
</script>

<div class="page" bind:this={list}>
  {#if data.value && !habits.length}
    <div class="empty">
      <span><Icon name="habits" size={56} /></span>
      <p class="lead">{t('habit.none')}</p>
      <p>{t('habit.none.body')}</p>
      <button type="button" class="button primary" onclick={() => (editing = 'new')}>{t('habit.new')}</button>
    </div>
  {:else if data.value}
    <div class="head">
      <button type="button" class="button new-habit" onclick={() => (editing = 'new')}><Icon name="plus" size={18} />{t('habit.new')}</button>
      <span class="week" aria-hidden="true">{#each days as d (d)}<span class={{ today: d === app.today.day }}>{weekdayShort(d, true)}<b>{dayNumber(d)}</b></span>{/each}</span>
    </div>
    <ul>
      {#each habits as h (h.id)}
        <li data-flow={h.id}>
          <div class="row">
            <button type="button" class="name" aria-expanded={opened === h.id} onclick={() => (opened = opened === h.id ? null : h.id)}>
              <span class="title own-dir">{h.title}</span>
              <small>{goal(h)}{#if h.streak > 1}<span class="streak"><Icon name="streak" size={14} />{t('habit.streak', { n: h.streak })}</span>{/if}</small>
            </button>
            {#if h.kind === 'time'}
              {#if watch?.habit === h.id}<span class="clock figures" dir="ltr">{clock}</span>{/if}
              <button type="button" class={['icon-button', { on: watch?.habit === h.id }]} aria-label={t(watch?.habit === h.id ? 'habit.stop' : 'habit.start')} title={t(watch?.habit === h.id ? 'habit.stop' : 'habit.start')} onclick={() => app.run('habit_watch', watch?.habit === h.id ? {} : { habit: h.id })}><PlayPause playing={watch?.habit === h.id} /></button>
            {/if}
            <span class="week">
              {#each days as d (d)}
                <button
                  type="button"
                  class={['day press', { met: met(h, d) && (h.direction === 'build' || d < app.today.day), part: value(h, d) > 0 && !met(h, d), off: !wanted(h, d) }]}
                  aria-label={`${h.title}${t('comma')}${longDay(d)}: ${show(h, value(h, d))}`}
                  title={onPhone ? undefined : t('habit.tap')}
                  onclick={() => (tremble('tick'), tap(h, d))}
                  onpointerdown={(e) => e.pointerType === 'touch' && hold(e, e.currentTarget)}
                  oncontextmenu={(e) => less(e, h, d)}
                  >{#if h.kind === 'count' && h.goal === 1 && h.direction === 'build'}{#if value(h, d)}<Icon name="check" />{/if}{:else if value(h, d) >= 0.5}{h.kind === 'time' ? num(Math.round(value(h, d))) : num(value(h, d))}{:else if h.direction === 'avoid' && d < app.today.day}<Icon name="check" />{/if}</button
                >
              {/each}
            </span>
            <Menu items={actions(h)} label={t('task.more')} class="icon-button" end><Icon name="more" /></Menu>
          </div>
          {#if opened === h.id && year.value?.id === h.id}
            <div class="year"><HeatMap days={year.value.days} full={h.goal} label={`${h.title}${t('comma')}${t('stats.year')}`} format={(n) => show(h, n)} /></div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if archived.length}
    <button type="button" class="old" aria-expanded={all} onclick={() => (all = !all)}><i class={{ closed: !all }}><Icon name="down" /></i>{t('habit.archived')}<small>{num(archived.length)}</small></button>
    {#if all}
      <ul>
        {#each archived as h (h.id)}
          <li class="put-away" data-flow={h.id}>
            <span class="cut own-dir">{h.title}</span>
            <button type="button" class="button" onclick={() => app.run('manage_habits', { update: [{ id: h.id, archived: false }] })}><Icon name="unarchive" size={18} />{t('restore')}</button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

{#if editing}<HabitEdit habit={editing === 'new' ? null : editing} taken={data.value?.habits ?? []} onclose={() => (editing = null)} />{/if}

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-block: 0 80px;
    padding-inline: var(--space-4) var(--page-end);
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    /* The names of the days stand over the days, before the menus. */
    padding: 0 calc(var(--control) - var(--bleed) + var(--space-2)) var(--space-2) 0;
    padding-inline: 0 calc(var(--control) - var(--bleed) + var(--space-2));
  }
  .week {
    flex: none;
    display: grid;
    grid-template-columns: repeat(7, var(--control));
    gap: var(--space-1);
  }
  .head .week span {
    display: grid;
    text-align: center;
    font-size: var(--size-0);
    line-height: var(--high-0);
    color: var(--text-2);
  }
  .head b {
    font-size: var(--size-1);
    color: var(--text);
  }
  .head .today b {
    color: var(--brand-text);
  }
  li {
    border-top: 1px solid var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 60px;
    /* The points of the menu end where the lines do. */
    margin-inline-end: calc(-1 * var(--bleed));
  }
  .name {
    flex: 1;
    min-width: 0;
    display: grid;
    margin-inline-start: calc(-1 * var(--bleed));
    padding: var(--space-2) var(--bleed);
    border-radius: var(--radius);
    transition:
      background-color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .name:hover {
    background: var(--hover);
  }
  .name:active {
    scale: 0.985;
    transition: scale var(--quick) var(--ease);
  }
  .title {
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  small {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-3);
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .streak {
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--warning-text);
  }
  .clock {
    font-weight: 600;
  }
  .on {
    color: var(--running);
  }
  .day {
    display: grid;
    place-items: center;
    --give: 0.88;
    overflow: hidden;
    height: var(--control);
    border-radius: var(--radius);
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--field-line);
    font-size: var(--size-1);
    text-align: center;
  }
  .off {
    opacity: 0.4;
  }
  .part {
    box-shadow: inset 0 0 0 1px var(--primary);
  }
  /* The color of a day that is done grows out of its middle. */
  .day::after {
    content: '';
    position: absolute;
    z-index: -2;
    inset: 0;
    border-radius: inherit;
    background: var(--primary);
    opacity: 0;
    scale: 0.4;
    transition:
      opacity var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .met {
    --layer: var(--hover-strong);
    color: var(--on-primary);
    font-weight: 600;
  }
  .met::after {
    opacity: 1;
    scale: 1;
  }
  .year {
    padding: var(--space-1) 0 var(--space-4);
  }
  .old {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: 44px;
    margin-top: var(--space-4);
    font-weight: 600;
    color: var(--text-2);
  }
  .old:hover {
    color: var(--text-strong);
  }
  .old small {
    margin-inline-start: calc(-1 * var(--space-1));
    font-weight: 400;
  }
  i {
    transition: transform var(--time-slide) var(--spring-slide);
  }
  .closed {
    transform: rotate(-90deg);
  }
  :global([dir='rtl']) .closed {
    transform: rotate(90deg);
  }
  .put-away {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: 52px;
    padding-inline-start: var(--indent);
  }
  .empty {
    text-wrap: balance;
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    padding: 72px var(--space-4);
    text-align: center;
    color: var(--text-2);
  }
  .empty > span {
    color: var(--primary);
  }
  .lead {
    font-size: var(--size-5);
    line-height: var(--high-5);
    color: var(--text);
  }
  .empty .button {
    margin-top: var(--space-4);
  }
  @media (max-width: 720px) {
    .row {
      flex-wrap: wrap;
      padding-bottom: var(--space-2);
    }
    .head {
      flex-wrap: wrap;
      gap: var(--space-3);
      padding-inline: 0;
    }
    /* A line of its own, so that the days of all habits stand below each other. */
    .week {
      order: 1;
      flex: 1 0 100%;
    }
  }
  :global([data-phone]) {
    .week {
      grid-template-columns: repeat(7, 1fr);
    }
    /* The days end where the lines do, and only the menu goes further. */
    .row {
      margin-inline-end: 0;
    }
    .row > :global(.icon-button:last-child) {
      margin-inline-end: calc(-1 * var(--bleed));
    }
    .put-away {
      padding-inline-start: 0;
    }
  }
</style>
