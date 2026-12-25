<script module lang="ts">
  import { onPhone } from '../lib/host';

  type Mode = 'day' | 'week' | 'month';
  /** Stays when the screen is left. */
  const place = $state<{ mode: Mode; day: string }>({ mode: onPhone ? 'day' : 'week', day: '' });
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import type { Coming, RangeView, Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { carry, type Drop } from '../lib/drag';
  import { flow } from '../lib/flow.svelte';
  import { addDays, clockTime, dayNumber, locale, longDay, monthTitle, num, parseDay, parts, spanTitle, t, timeOf, weekdayShort, type Key } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import { taskMenu } from '../lib/taskMenu';
  import { push, swallowClick } from '../lib/touch';
  import { turnPart } from '../lib/turnPage';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import Segments from './Segments.svelte';

  const ORDER: Mode[] = ['day', 'week', 'month'];
  let width = $state(0);
  /** Too narrow for seven whole names of days. */
  const tight = $derived({ names: width > 0 && width < 680, bar: width > 0 && width < 530 });

  const HOUR = 48;
  const SNAP = 15;
  /** Tasks without an estimate still need room for a line of text. */
  const LEAST = 30;

  const at = $derived(place.day || app.today.day);
  const weekStart = (day: string) => addDays(day, -((parseDay(day).getDay() - app.settings.week_start + 7) % 7));
  const days = $derived.by(() => {
    if (place.mode === 'day') return [at];
    if (place.mode === 'week') return Array.from({ length: 7 }, (_, i) => addDays(weekStart(at), i));
    const first = weekStart(addDays(at, 1 - parts(at).day));
    return Array.from({ length: 42 }, (_, i) => addDays(first, i));
  });
  const range = live<RangeView>(() => ['get_view', { view: 'range', from: days[0], to: days[days.length - 1] }]);

  const minutesOf = (time: string) => Number(time.slice(0, 2)) * 60 + Number(time.slice(3, 5));

  type Block = { key: string; title: string; from: number; length: number; lane: number; lanes: number; task?: Task };
  /** Blocks that overlap stand next to each other. */
  function blocks(day: string): Block[] {
    const v = range.value;
    if (!v) return [];
    const all: Block[] = [
      ...v.tasks.filter((x) => x.due!.startsWith(day) && timeOf(x.due!)).map((x) => ({ key: x.id, title: x.title, from: minutesOf(timeOf(x.due!)), length: x.estimate_min ?? 0, lane: 0, lanes: 1, task: x })),
      ...v.repeats.filter((x) => x.day === day && x.time).map((x) => ({ key: `${x.repeat_id} ${day}`, title: x.title, from: minutesOf(x.time!), length: x.estimate_min ?? 0, lane: 0, lanes: 1 })),
    ].map((b) => ({ ...b, length: Math.max(LEAST, b.length) }));
    all.sort((a, b) => a.from - b.from || b.length - a.length);
    let group: Block[] = [];
    let end = -1;
    const close = () => {
      const lanes = Math.max(0, ...group.map((b) => b.lane)) + 1;
      for (const b of group) b.lanes = lanes;
      group = [];
    };
    for (const b of all) {
      if (b.from >= end) close();
      const busy = new Set(group.filter((o) => o.from + o.length > b.from).map((o) => o.lane));
      while (busy.has(b.lane)) b.lane++;
      group.push(b);
      end = Math.max(end, b.from + b.length);
    }
    close();
    return all;
  }
  const allDay = (day: string): (Task | Coming)[] => {
    const v = range.value;
    if (!v) return [];
    return [...v.tasks.filter((x) => x.due === day), ...v.repeats.filter((x) => x.day === day && !x.time)];
  };
  const ofDay = (day: string): (Task | Coming)[] => {
    const v = range.value;
    if (!v) return [];
    return [...v.tasks.filter((x) => x.due!.startsWith(day)), ...v.repeats.filter((x) => x.day === day)];
  };
  /** A cell of the month has room for three lines. */
  const hidden = (day: string) => (ofDay(day).length > 3 ? ofDay(day).length - 2 : 0);
  const few = (day: string) => ofDay(day).slice(0, hidden(day) ? 2 : 3);
  /** Above the hours there is room for four, unless all were asked for. */
  let whole = $state(false);
  const extra = $derived(Math.max(0, ...days.map((day) => deadlines(day).length + allDay(day).length)) > 4);
  const over = (day: string) => {
    const n = deadlines(day).length + allDay(day).length;
    return !whole && n > 4 ? n - 3 : 0;
  };
  const upTo = <T,>(list: T[], n: number) => (whole || n === Infinity ? list : list.slice(0, Math.max(0, n)));
  const deadlines = (day: string) => (range.value?.deadlines ?? []).filter((x) => x.deadline!.startsWith(day));
  const isTask = (x: Task | Coming): x is Task => 'id' in x;

  function change(task: Task, changes: { due?: string; estimate_min?: number }) {
    if (range.value) range.value = { ...range.value, tasks: range.value.tasks.map((x) => (x.id === task.id ? { ...x, ...changes } : x)) };
    void app.update(task.id, changes);
  }
  const snap = (y: number, column: Element) => Math.max(0, Math.min(1440 - SNAP, Math.round(((y - column.getBoundingClientRect().top) / HOUR) * 60 / SNAP) * SNAP));
  function drop(task: Task, d: Drop) {
    const day = d.to.dataset.drop!;
    const time = d.to.dataset.hours ? clockTime(snap(timeOf(task.due ?? '') ? d.top : d.y, d.to)) : place.mode === 'month' ? timeOf(task.due ?? '') : '';
    const due = time ? `${day}T${time}` : day;
    if (due !== task.due) change(task, { due });
  }
  function write(e: MouseEvent, day: string) {
    if (e.target === e.currentTarget) app.addTo({ due: `${day}T${clockTime(snap(e.clientY, e.currentTarget as Element))}` });
  }

  let stretching = $state<{ id: string; length: number } | null>(null);
  function stretch(e: PointerEvent, b: Block) {
    e.stopPropagation();
    const grip = e.currentTarget as HTMLElement;
    grip.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => (stretching = { id: b.key, length: Math.max(SNAP, Math.round((b.length + ((m.clientY - e.clientY) / HOUR) * 60) / SNAP) * SNAP) });
    const stop = (u: Event) => {
      grip.removeEventListener('pointermove', move);
      grip.removeEventListener('pointerup', stop);
      grip.removeEventListener('pointercancel', stop);
      if (stretching && u.type === 'pointerup') change(b.task!, { estimate_min: stretching.length });
      stretching = null;
      swallowClick();
    };
    grip.addEventListener('pointermove', move);
    grip.addEventListener('pointerup', stop);
    grip.addEventListener('pointercancel', stop);
  }

  let sheet = $state<HTMLElement>();
  flow(
    () => sheet,
    '.block, .chip, .more',
    () => {
      void range.value;
      return [range.about, place.mode, locale.language];
    },
  );
  let name = $state<HTMLElement>();
  const show = (mode: Mode, day: string) => {
    if (mode === place.mode && (day || app.today.day) === at) return;
    const by = mode === place.mode ? { x: (day || app.today.day) > at ? 32 : -32 } : { y: 10 * (ORDER.indexOf(mode) - ORDER.indexOf(place.mode)) };
    turnPart([sheet, name], () => ((place.mode = mode), (place.day = day)), by);
  };
  function turn(by: number) {
    if (place.mode !== 'month') return show(place.mode, addDays(at, by * (place.mode === 'week' ? 7 : 1)));
    const first = addDays(at, 1 - parts(at).day);
    const next = addDays(first, by > 0 ? 31 : -1);
    show('month', addDays(next, 1 - parts(next).day));
  }

  /** A finger turns to what comes before or after. */
  function swipe(e: PointerEvent) {
    const on = document.documentElement.dir === 'rtl' ? 1 : -1;
    if (onPhone && sheet) push(e, sheet, { far: 56, replaced: true, done: (way) => turn(way * on) });
  }

  let now = $state(new Date());
  let grid = $state<HTMLElement>();
  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 60000);
    return () => clearInterval(timer);
  });
  $effect(() => {
    // Start with the working day in view, and all of its first hour's name.
    if (place.mode !== 'month') void tick().then(() => grid && (grid.scrollTop = Math.min(8, new Date().getHours() - 1) * HOUR - 12));
  });
  /** Whole lines only, and the time where it does not take the room of one. */
  const LINE = 17;
  const room = (b: Block) => {
    const minutes = stretching?.id === b.key ? stretching.length : b.length;
    const timed = minutes >= 45;
    const high = (minutes / 60) * HOUR - 2;
    return { high, timed, lines: Math.max(1, Math.floor((high - 2 - (timed ? 14 : 0)) / LINE)) };
  };
  const nowAt = $derived(((now.getHours() * 60 + now.getMinutes()) / 60) * HOUR);

  let menu: Menu;
  let subject = $state.raw<Task | null>(null);
  async function openMenu(e: MouseEvent, task: Task) {
    e.preventDefault();
    e.stopPropagation();
    subject = task;
    await tick();
    menu.openAt(e.clientX, e.clientY);
  }
</script>

{#snippet chip(x: Task | Coming)}
  {#if isTask(x)}
    <div
      class={['chip', { done: x.done }]}
      style:--tone={app.colorOf(x.project_id)}
      role="button"
      tabindex="0"
      data-block={x.id}
      data-flow={x.id}
      onpointerdown={(e) => carry(e, (d) => drop(x, d))}
      onclick={(e) => (e.stopPropagation(), app.open(x.id))}
      onkeydown={(e) => e.key === 'Enter' && app.open(x.id)}
      oncontextmenu={(e) => openMenu(e, x)}
    >
      {#if place.mode === 'month' && timeOf(x.due!)}<b>{num(timeOf(x.due!))}</b>{/if}<span class="cut own-dir">{x.title}</span>
    </div>
  {:else}
    <div class="chip coming" data-flow={`${x.repeat_id} ${x.day}`} title={t('task.repeats')}><Icon name="repeat" size={12} /><span class="cut own-dir">{x.title}</span></div>
  {/if}
{/snippet}

<div class={['calendar', { tight: tight.bar }]} bind:clientWidth={width}>
  <div class="bar">
    <button type="button" class="icon-button" aria-label={t('back')} title={t('back')} onclick={() => turn(-1)}><Icon name="back" /></button>
    <button type="button" class="button" onclick={() => show(place.mode, '')}>{t('today')}</button>
    <button type="button" class="icon-button" aria-label={t('forward')} title={t('forward')} onclick={() => turn(1)}><Icon name="forward" /></button>
    <div class="stage title"><strong class="cut" bind:this={name}>{place.mode === 'day' ? longDay(at) : place.mode === 'month' ? monthTitle(at) : spanTitle(days[0], days[6])}</strong></div>
    <Segments fill={tight.bar} label={t('calendar.view')} options={ORDER.map((m) => [m, t(`calendar.${m}` as Key)])} value={place.mode} onchange={(m) => show(m, place.day)} />
  </div>

  {#if onPhone && place.mode === 'day'}
    <!-- The week the day is in, to go from one to another. -->
    <div class="days">
      {#each Array.from({ length: 7 }, (_, i) => addDays(weekStart(at), i)) as day (day)}
        <button type="button" class={['press', { today: day === app.today.day }]} aria-label={longDay(day)} aria-pressed={day === at} onclick={() => show('day', day)}>{weekdayShort(day, true)}<b>{dayNumber(day)}</b></button>
      {/each}
    </div>
  {/if}

  <div class="stage">
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="sheet" bind:this={sheet} onpointerdown={swipe}>
      {#if place.mode === 'month'}
        <div class="month">
          {#each days.slice(0, 7) as day (day)}<span class="name" data-slides>{weekdayShort(day, tight.names)}</span>{/each}
          {#each days as day (day)}
            <div class={['cell', { other: parts(day).month !== parts(at).month, today: day === app.today.day }]} data-drop={day} data-slides>
              <button type="button" class="number press" aria-label={longDay(day)} onclick={() => show('day', day)}>{dayNumber(day)}</button>
              {#each few(day) as x (isTask(x) ? x.id : x.repeat_id)}{@render chip(x)}{/each}
              {#if hidden(day)}<button type="button" class="more press" title={t('calendar.more', { n: hidden(day) })} data-flow={`more ${day}`} onclick={() => show('day', day)}>{#if tight.bar}<bdi dir="ltr">+{num(hidden(day))}</bdi>{:else}{t('calendar.more', { n: hidden(day) })}{/if}</button>{/if}
            </div>
          {/each}
        </div>
      {:else}
        <div class="hours" bind:this={grid} style:--days={days.length}>
          <div class="top">
            <span class="fold">{#if whole && extra}<button type="button" class="icon-button" aria-label={t('calendar.fewer')} title={t('calendar.fewer')} onclick={() => (whole = false)}><Icon name="down" size={18} /></button>{/if}</span>
            {#each days as day (day)}
              <div class={['head', { today: day === app.today.day }]} data-drop={day} data-slides>
                <button type="button" class="press name-of-day" onclick={() => show('day', day)}>{weekdayShort(day, tight.names)} <b>{dayNumber(day)}</b></button>
                {#each upTo(deadlines(day), over(day) ? 3 : 4) as x (x.id)}<button type="button" class="chip deadline" data-flow={`due ${x.id}`} title={t('task.deadline')} onclick={() => app.open(x.id)}><Icon name="flag" size={12} /><span class="cut own-dir">{x.title}</span></button>{/each}
                {#each upTo(allDay(day), (over(day) ? 3 : 4) - deadlines(day).length) as x (isTask(x) ? x.id : x.repeat_id)}{@render chip(x)}{/each}
                {#if over(day)}<button type="button" class="more press" data-flow={`more ${day}`} onclick={() => (whole = true)}>{#if tight.bar}<bdi dir="ltr">+{num(over(day))}</bdi>{:else}{t('calendar.more', { n: over(day) })}{/if}</button>{/if}
              </div>
            {/each}
          </div>
          <div class="grid">
            <div class="clock" aria-hidden="true">{#each Array.from({ length: 24 }, (_, h) => h) as h (h)}<span>{h ? num(clockTime(h * 60)) : ''}</span>{/each}</div>
            {#each days as day (day)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div class="column" data-drop={day} data-hours="1" data-slides onclick={(e) => write(e, day)}>
                {#if day === app.today.day}<i class="now" style:top={`${nowAt}px`}></i><i class="now dot" style:top={`${nowAt}px`}></i>{/if}
                {#each blocks(day) as b (b.key)}
                  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                  <div
                    class={['block', { coming: !b.task, done: b.task?.done, active: b.task && app.timer.task_id === b.task.id }]}
                    style:--tone={app.colorOf(b.task?.project_id)}
                    style:top={`${(b.from / 60) * HOUR}px`}
                    style:height={`${room(b).high}px`}
                    style:--lines={room(b).lines}
                    style:inset-inline-start={`${(b.lane / b.lanes) * 100}%`}
                    style:width={`calc(${100 / b.lanes}% - 3px)`}
                    role={b.task ? 'button' : undefined}
                    tabindex={b.task ? 0 : undefined}
                    data-block={b.key}
                    data-flow={b.key}
                    title={`${num(clockTime(b.from))} ${b.title}`}
                    onpointerdown={(e) => b.task && carry(e, (d) => drop(b.task!, d))}
                    onclick={() => b.task && app.open(b.task.id)}
                    onkeydown={(e) => e.key === 'Enter' && b.task && app.open(b.task.id)}
                    oncontextmenu={(e) => b.task && openMenu(e, b.task)}
                  >
                    <span class="own-dir">{b.title}</span>
                    {#if room(b).timed}<small>{num(clockTime(b.from))}</small>{/if}
                    {#if b.task && !b.task.done}<i class="grip" title={t('task.estimate')} onpointerdown={(e) => stretch(e, b)}></i>{/if}
                  </div>
                {/each}
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </div>
  <Menu bind:this={menu} items={subject ? taskMenu(subject) : []} label={t('task.more')} wide />
</div>

<style>
  .calendar {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .bar {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
    padding-bottom: var(--space-3);
    padding-inline: var(--space-2) var(--space-4);
  }
  .title {
    flex: 1;
    padding-inline: var(--space-2);
  }
  /* The choices get a line of their own. */
  .tight .title {
    flex-basis: calc(100% - 180px);
  }
  .tight .bar {
    padding-inline-end: var(--space-2);
  }
  .tight .bar > :global(.tabs) {
    flex: 1;
    margin: var(--space-1) var(--space-2) 0;
  }
  .bar strong {
    display: block;
    font-size: var(--size-3);
    line-height: var(--high-3);
    font-weight: 600;
  }
  .sheet {
    height: 100%;
  }
  .calendar > .stage {
    flex: 1;
    min-height: 0;
  }
  .hours {
    height: 100%;
    overflow-y: auto;
    /* The tasks above the hours come later, and must not push them on. */
    overflow-anchor: none;
    border-top: 1px solid var(--line);
  }
  .top,
  .grid {
    display: grid;
    grid-template-columns: 52px repeat(var(--days), minmax(0, 1fr));
  }
  .top {
    position: sticky;
    z-index: 3;
    top: 0;
    background: var(--bg);
    border-bottom: 1px solid var(--line);
  }
  .head {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    max-height: 40vh;
    overflow-y: auto;
    padding: var(--space-1) 3px;
    border-inline-start: 1px solid var(--line);
  }
  .fold {
    display: grid;
    align-content: end;
    justify-items: center;
  }
  .fold :global(svg) {
    rotate: 180deg;
  }
  .head > button:first-child {
    padding: 2px 0;
    font-size: 13px;
    text-align: center;
    white-space: nowrap;
    color: var(--text-2);
    border-radius: var(--radius-s);
  }
  .head b {
    font-weight: 600;
    color: var(--text);
  }
  .today b {
    color: var(--brand-text);
  }
  .clock span {
    display: block;
    height: 48px;
    margin-top: calc(var(--high-0) / -2);
    margin-bottom: calc(var(--high-0) / 2);
    padding-inline-end: var(--space-2);
    text-align: end;
    font-size: var(--size-0);
    line-height: var(--high-0);
    color: var(--text-2);
  }
  .column {
    position: relative;
    height: 1152px;
    border-inline-start: 1px solid var(--line);
    background: repeating-linear-gradient(var(--line) 0 1px, transparent 1px 48px);
  }
  .column:global(.drop) {
    background: var(--drop);
  }
  /* The line goes behind the tasks, so that it crosses none of their words. */
  .now {
    position: absolute;
    /* As far as the blocks, behind which it would look out otherwise. */
    inset-inline: 0 4px;
    height: 2px;
    background: var(--running);
    pointer-events: none;
  }
  .dot {
    z-index: 2;
    inset-inline: -4px auto;
    width: 8px;
    height: 8px;
    margin-top: -3px;
    border-radius: 50%;
  }
  .block {
    position: absolute;
    overflow: hidden;
    margin: 1px;
    padding: 1px 6px;
    background: var(--card);
    border-radius: var(--radius-s);
    border-inline-start: 3px solid var(--tone);
    box-shadow: 0 0 0 1px var(--ring);
    font-size: var(--size-1);
    line-height: 17px;
    touch-action: none;
  }
  .block,
  .chip {
    transition: scale var(--time-press) var(--spring-press);
  }
  [role='button']:active:not(:has(.grip:active)),
  .deadline:active {
    scale: 0.97;
    transition: scale var(--quick) var(--ease);
  }
  .block:hover {
    z-index: 1;
    box-shadow:
      0 0 0 1px var(--ring),
      var(--shadow-2);
  }
  /* So that a word that is too long loses its end and not its beginning. */
  .block .own-dir {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: var(--lines);
    line-clamp: var(--lines);
    overflow: hidden;
  }
  .block small {
    display: block;
    font-size: var(--size-0);
    line-height: 14px;
    color: var(--text-2);
  }
  /* No room for a time that is not cut off. */
  .block {
    container-type: inline-size;
  }
  @container (max-width: 36px) {
    .block small {
      display: none;
    }
  }
  .block.active {
    background: var(--current);
  }
  .grip {
    position: absolute;
    inset-inline: 0;
    bottom: 0;
    height: 7px;
    cursor: ns-resize;
  }
  .chip {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    height: 20px;
    padding: 0 6px;
    background: var(--card);
    border-radius: var(--radius-s);
    border-inline-start: 3px solid var(--tone);
    box-shadow: 0 0 0 1px var(--ring);
    font-size: var(--size-1);
    line-height: 20px;
    touch-action: none;
  }
  .chip b {
    font-weight: 500;
    color: var(--text-2);
  }
  .deadline {
    color: var(--warning-text);
    border-inline-start: 0;
  }
  .done {
    opacity: 0.45;
    text-decoration: line-through;
  }
  .coming {
    padding-inline-start: 9px;
    background: none;
    border-inline-start: 0;
    box-shadow: none;
    color: var(--text-2);
    outline: 1px dashed var(--divider);
    outline-offset: -1px;
  }
  .month {
    height: 100%;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    grid-template-rows: auto repeat(6, minmax(94px, 1fr));
    overflow-y: auto;
    border-top: 1px solid var(--line);
  }
  .name {
    /* Over the numbers of the days. */
    padding: var(--space-1) 9px;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .cell {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 2px 3px;
    overflow: hidden;
    border-top: 1px solid var(--line);
    border-inline-end: 1px solid var(--line);
  }
  /* The last of a week stands at the edge of the window. */
  .cell:nth-child(7n) {
    border-inline-end: 0;
  }
  .number {
    align-self: flex-start;
    min-width: 24px;
    height: 22px;
    padding: 0 6px;
    border-radius: 11px;
    text-align: center;
    font-size: var(--size-1);
    line-height: 22px;
  }
  .cell.today .number {
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 600;
  }
  .other .number {
    opacity: 0.5;
  }
  .more {
    align-self: flex-start;
    padding: 0 6px;
    border-radius: var(--radius-s);
    font-size: var(--size-0);
    line-height: var(--high-0);
    color: var(--text-2);
  }
  .more:hover {
    color: var(--text-strong);
  }
  .days {
    flex: none;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    padding: 0 var(--space-2) var(--space-2);
  }
  .days button {
    display: grid;
    justify-items: center;
    gap: var(--space-1);
    padding: var(--space-1) 0;
    border-radius: var(--radius-l);
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .days b {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    font-size: var(--size-2);
    font-weight: 500;
    color: var(--text);
    transition:
      background-color var(--smooth) var(--ease),
      color var(--smooth) var(--ease);
  }
  .days .today b {
    font-weight: 700;
    color: var(--brand-text);
  }
  .days [aria-pressed='true'] b {
    background: var(--primary);
    color: var(--on-primary);
  }
  :global([data-phone]) {
    .bar {
      gap: 0;
      padding-bottom: var(--space-2);
      padding-inline: var(--space-4) var(--space-2);
    }
    .title {
      order: -1;
      flex: 1 1 100px;
      padding: 0;
    }
    .bar > .button {
      height: 36px;
      padding-inline: var(--space-3);
      border-radius: 18px;
    }
    .bar > :global(.tabs) {
      margin-top: var(--space-1);
      margin-inline: 0 var(--space-2);
    }
    .hours,
    .month {
      touch-action: pan-y;
    }
    .top:not(:has(.head + .head)) .name-of-day {
      display: none;
    }
    .block {
      padding: 2px 8px;
    }
    /* Large enough for a finger, and seen. */
    .hours:not(:has(.head + .head)) .grip {
      height: 16px;
      touch-action: none;
    }
    .hours:not(:has(.head + .head)) .grip::after {
      content: '';
      position: absolute;
      bottom: 4px;
      left: calc(50% - 12px);
      width: 24px;
      height: 3px;
      border-radius: 2px;
      background: var(--thumb);
    }
    .hours:has(.head + .head) .grip {
      display: none;
    }
    .hours:not(:has(.head + .head)) .chip {
      height: 32px;
      line-height: 32px;
    }
  }
</style>
