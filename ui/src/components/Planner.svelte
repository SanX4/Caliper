<script lang="ts">
  // The days next to each other. A task is planned by carrying it to a day.
  import type { RangeView, Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import type { Drop } from '../lib/drag';
  import { flow } from '../lib/flow.svelte';
  import { addDays, duration, locale, num, shortDay, t, timeOf, weekdayLong } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import { turnPart } from '../lib/turnPage';
  import Card from './Card.svelte';
  import Icon from './Icon.svelte';

  const DAYS = 7;
  let first = $state(app.today.day);
  const days = $derived(Array.from({ length: DAYS }, (_, i) => addDays(first, i)));
  const range = live<RangeView>(() => ['get_view', { view: 'range', from: first, to: addDays(first, DAYS - 1) }]);
  const plan = $derived(
    days.map((day) => {
      const tasks = (range.value?.tasks ?? []).filter((x) => x.due!.startsWith(day));
      return {
        day,
        tasks,
        deadlines: (range.value?.deadlines ?? []).filter((x) => x.deadline!.startsWith(day) && !x.due?.startsWith(day)),
        repeats: (range.value?.repeats ?? []).filter((x) => x.day === day),
        left: tasks.reduce((n, x) => n + (x.done ? 0 : Math.max(0, (x.estimate_min ?? 0) - (x.spent_min ?? 0))), 0),
      };
    }),
  );

  let row = $state<HTMLElement>();
  flow(
    () => row,
    '.card, .line',
    () => {
      void [range.value, app.today.overdue];
      return [first, range.about, locale.language];
    },
  );
  const turn = (day: string) => turnPart([row], () => (first = day), { x: day > first ? 32 : -32 });

  function drop(task: Task, d: Drop) {
    const day = d.to.dataset.drop!;
    const { before, after } = d;
    const stays = task.due?.startsWith(day);
    const place = before ? { before } : after ? { after } : null;
    if (stays && !place) return;
    const due = task.due && timeOf(task.due) ? `${day}T${timeOf(task.due)}` : day;
    if (range.value) {
      const others = range.value.tasks.filter((x) => x.id !== task.id);
      const at = before ? others.findIndex((x) => x.id === before) : after ? others.findIndex((x) => x.id === after) + 1 : others.length;
      range.value = { ...range.value, tasks: [...others.slice(0, at), { ...task, due }, ...others.slice(at)] };
    }
    void app.update(task.id, { ...(!stays && { due }), ...(place && { position: { in: 'day', ...place } }) });
  }
</script>

<div class="planner">
  <div class="bar">
    <button type="button" class="icon-button" aria-label={t('week.previous')} title={t('week.previous')} onclick={() => turn(addDays(first, -DAYS))}><Icon name="back" /></button>
    <button type="button" class="button" disabled={first === app.today.day} onclick={() => turn(app.today.day)}>{t('today')}</button>
    <button type="button" class="icon-button" aria-label={t('week.next')} title={t('week.next')} onclick={() => turn(addDays(first, DAYS))}><Icon name="forward" /></button>
  </div>

  <div class="stage">
    <div class="days" bind:this={row}>
      {#if first === app.today.day && app.today.overdue.length}
        <section aria-label={t('overdue')}>
          <header class="late"><strong>{t('overdue')}</strong><span>{num(app.today.overdue.length)}</span></header>
          <div class="cards">{#each app.today.overdue as task (task.id)}<Card {task} day dropped={(d) => drop(task, d)} />{/each}</div>
        </section>
      {/if}
      {#each plan as p (p.day)}
        <section data-drop={p.day} data-ordered class={{ today: p.day === app.today.day }} aria-label={`${weekdayLong(p.day)} ${shortDay(p.day)}`}>
          <header>
            <strong>{p.day === app.today.day ? t('today') : weekdayLong(p.day)}</strong>
            <span>{shortDay(p.day)}</span>
            {#if p.left}<span class="sum">{duration(p.left)}</span>{/if}
          </header>
          <div class="cards">
            {#each p.deadlines as x (x.id)}<button type="button" class="line press due" data-flow={`due ${x.id}`} onclick={() => app.open(x.id)}><Icon name="flag" size={16} /><span class="cut own-dir">{x.title}</span></button>{/each}
            {#each p.tasks as task (task.id)}<Card {task} dropped={(d) => drop(task, d)} />{/each}
            {#each p.repeats as r (r.repeat_id)}<div class="line" data-flow={`next ${r.repeat_id} ${p.day}`} title={t('task.repeats')}><Icon name="repeat" size={16} /><span class="cut own-dir">{r.title}</span>{#if r.time}<span>{num(r.time)}</span>{/if}</div>{/each}
            <button type="button" class="line press new" onclick={() => app.addTo({ due: p.day })}><Icon name="plus" size={18} />{t('add.label')}</button>
          </div>
        </section>
      {/each}
    </div>
  </div>
</div>

<style>
  .planner {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-2) var(--space-3);
  }
  .stage {
    flex: 1;
    min-height: 0;
  }
  .days {
    height: 100%;
    display: flex;
    gap: var(--space-2);
    padding: 0 var(--space-4) var(--space-3);
    overflow-x: auto;
  }
  section {
    flex: 1 0 232px;
    /* However long the words in it are. */
    min-width: 0;
    max-width: 340px;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  header {
    flex: none;
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--line);
  }
  header strong {
    font-weight: 600;
  }
  header span {
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .today header strong {
    color: var(--brand-text);
  }
  .late strong {
    color: var(--danger-text);
  }
  .sum {
    margin-inline-start: auto;
  }
  .cards {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-block: var(--space-2);
    padding-inline-start: var(--space-2);
    /* The room kept for the scroll bar is the distance to the other side. */
    scrollbar-gutter: stable;
    overflow-y: auto;
  }
  .line {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 32px;
    padding: 0 var(--space-2);
    border-radius: var(--radius);
    font-size: 13px;
    color: var(--text-2);
  }
  .due {
    color: var(--warning-text);
  }
  :global([data-phone]) {
    /* One after the other, as wide as the page, and a little of the next. */
    .days {
      scroll-snap-type: x mandatory;
      scroll-padding-inline: var(--space-4);
      overscroll-behavior-x: contain;
    }
    /* While a card is carried, the page goes on by itself. */
    .days:has(:global(.carried)) {
      scroll-snap-type: none;
    }
    section {
      scroll-snap-align: start;
      flex: 0 0 calc(100% - 40px);
      max-width: none;
    }
    .cards {
      padding-inline-end: var(--space-2);
      scrollbar-gutter: auto;
    }
    .bar {
      padding-bottom: var(--space-2);
    }
    .line {
      min-height: var(--control);
    }
  }
</style>
