<script lang="ts">
  import type { Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { duration, num, relativeDay, t, timeOf, when } from '../lib/i18n.svelte';
  import { onPhone } from '../lib/host';
  import { taskMenu } from '../lib/taskMenu';
  import { hold, push } from '../lib/touch';
  import Check from './Check.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import PlayPause from './PlayPause.svelte';

  let { task, ongrab }: { task: Task; ongrab?: (e: PointerEvent, row: HTMLElement) => void } = $props();

  const done = $derived(app.ticking.has(task.id) ? !task.done : !!task.done);
  const active = $derived(app.timer.task_id === task.id);
  const chosen = $derived(app.selected.has(task.id) || app.openId === task.id);
  const current = $derived(app.cursor === task.id);
  const subs = $derived(task.subtasks ?? []);
  const late = $derived(!done && !!task.due && task.due.slice(0, 10) < app.today.day);
  const spent = $derived(active ? app.elapsed / 60000 : (task.spent_min ?? 0));
  /** On other screens than these two, the day has to be said. */
  const dated = $derived(app.route.view === 'today' || app.route.view === 'upcoming');
  /** The screen says already where its tasks are. */
  const home = $derived(app.route.view === 'inbox' || app.route.view === 'project');
  const dueNow = $derived(task.due?.slice(0, 10) === app.today.day);
  const deadline = $derived(task.deadline?.slice(0, 10) ?? '');

  let row: HTMLDivElement;
  let menu = $state<Menu>();
  /** Pushed to a side: which one, and whether that would do something. */
  let pushed = $state.raw<{ start: boolean; counts: boolean } | null>(null);
  $effect(() => {
    // Follow the keyboard, but never take the focus out of a text field.
    if (current && document.activeElement?.closest('[data-tasks]')) row.focus({ preventScroll: false });
  });

  /** A command goes for all selected tasks when this is one of them. */
  const several = $derived(app.selected.has(task.id) ? app.visible.filter((x) => app.selected.has(x.id)) : [task]);
  const items = $derived(taskMenu(task, several));

  function click(e: MouseEvent) {
    // Once tasks are being selected, a finger goes on with it.
    if (onPhone && app.selected.size) return app.pick(task.id, 'toggle');
    app.pick(task.id, e.shiftKey ? 'range' : e.ctrlKey ? 'toggle' : 'one');
    if (!e.shiftKey && !e.ctrlKey) app.open(task.id);
  }
  function openMenu(e: MouseEvent) {
    e.preventDefault();
    if (!app.selected.has(task.id)) app.pick(task.id, 'one');
    if (onPhone) app.asking = { task, what: 'menu' };
    else menu!.openAt(e.clientX, e.clientY);
  }
  /** A finger pushes it: to where the text goes on it is done, the other way
      it gets another day. */
  function press(e: PointerEvent) {
    if (!onPhone) return ongrab?.(e, row);
    const button = (e.target as Element).closest('button');
    if (!button) hold(e, row, ongrab && (() => ongrab(e, row)));
    const start = (way: number) => way > 0 === (document.documentElement.dir !== 'rtl');
    push(e, row, {
      on: (way, counts) => (pushed = way ? { start: start(way), counts } : null),
      done: (way) => {
        if (start(way)) void app.setDone(several, !done);
        else app.asking = { task, what: 'day' };
      },
    });
  }
  const act = (e: MouseEvent, run: () => void) => {
    e.stopPropagation();
    run();
  };
</script>

{#if pushed}<div class={['under', { counts: pushed.counts, start: pushed.start }]}><span><Icon name={pushed.start ? (done ? 'undo' : 'check') : 'event'} size={24} /></span></div>{/if}
<!-- Its keys are handled for the whole list, in App.svelte. -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  bind:this={row}
  class={['row', { chosen, done, active, pushed }]}
  role="button"
  tabindex={current || (!app.cursor && app.visible[0]?.id === task.id) ? 0 : -1}
  aria-pressed={chosen}
  aria-label={task.title}
  aria-haspopup="menu"
  aria-keyshortcuts="Space Enter T Delete"
  data-id={task.id}
  onclick={click}
  oncontextmenu={openMenu}
  onfocus={(e) => e.target === row && (app.cursor = task.id)}
  onpointerdown={press}
>
  <Check {done} running={active} onchange={(d) => app.setDone([task], d)} />

  <span class="text">
    <span class="title cut own-dir">{task.title}</span>
    <span class="where">
      {#if late}
        <span class="late" title={t('overdue')}><Icon name="event" size={14} />{relativeDay(task.due!, app.today.day)}</span>
      {:else if task.due && !dated && !done}
        <span class="when" title={when(task.due, app.today.day)}><Icon name={dueNow ? 'today' : 'event'} size={14} />{when(task.due, app.today.day)}</span>
      {:else if task.due && timeOf(task.due)}
        <span class="when" title={when(task.due, app.today.day)}><Icon name="alarm" size={14} />{num(timeOf(task.due))}</span>
      {/if}
      {#if deadline}
        <span class={{ late: !done && deadline < app.today.day, soon: !done && deadline === app.today.day }} title={t('task.deadlineShort', { date: when(task.deadline!, app.today.day) })}
          ><Icon name="flag" size={14} />{relativeDay(deadline, app.today.day)}</span
        >
      {/if}
      {#if task.parent}
        <span><Icon name="subtasks" size={14} /><span class="cut own-dir">{task.parent}</span></span>
      {:else if !home}
        <span><i style:color={app.colorOf(task.project_id)}><Icon name={task.project_id ? 'project' : 'inbox'} size={14} /></i><span class="cut own-dir">{task.project ?? t('inbox')}</span></span>
      {/if}
      {#each task.tags ?? [] as name (name)}<span><i class="tag"><Icon name="tag" size={14} /></i><span class="cut own-dir">{name}</span></span>{/each}
      {#if subs.length}<span title={t('task.subtasks')}><Icon name="subtasks" size={14} />{num(`${subs.filter((s) => s.done).length}/${subs.length}`)}</span>{/if}
      {#if task.has_notes}<span title={t('task.notes')}><Icon name="note" size={14} /></span>{/if}
      {#if task.repeats}<span title={t('task.repeats')}><Icon name="repeat" size={14} /></span>{/if}
    </span>
  </span>

  {#if task.priority === 'high'}<span class="urgent" title={`${t('task.priority')}: ${t('priority.high')}`}><Icon name="urgent" /></span>{/if}

  <span class="end">
    <span class="time">
      {#if spent >= 1 || active}<span>{duration(Math.floor(spent))}</span>{/if}
      {#if task.estimate_min && !(done && spent >= 1)}<span>{duration(task.estimate_min)}</span>{/if}
    </span>
    <span class="actions">
      <button type="button" class="icon-button" tabindex="-1" aria-label={t(active ? 'task.stop' : 'task.start')} title={t(active ? 'task.stop' : 'task.start')} onclick={(e) => act(e, () => app.toggleTimer(task.id))}
        ><PlayPause playing={active} /></button
      >
      <button type="button" class="icon-button" tabindex="-1" aria-label={t('task.open')} title={t('task.open')} onclick={(e) => act(e, () => (app.pick(task.id, 'one'), app.open(task.id)))}><Icon name="panel" /></button>
    </span>
  </span>

  {#if task.estimate_min && spent > 0 && !done}
    <span class="progress" style:--rest={`${Math.max(0, 100 - (spent / task.estimate_min) * 100)}%`}></span>
  {/if}
  {#if !onPhone}<Menu bind:this={menu} {items} label={t('task.more')} wide />{/if}
</div>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    height: var(--row);
    padding-inline: var(--bleed);
    border-radius: var(--radius-m);
    transition: background-color var(--quick) var(--ease);
  }
  .row.active:not(.done) {
    background: var(--current);
    box-shadow: var(--shadow-1);
  }
  .row.chosen:not(.active) {
    background: var(--selected);
  }
  .row:focus-visible {
    outline-offset: -2px;
  }
  /* The box that is seen stands on the edge of the icons, and its title on that
     of the texts. */
  .row > :global(.check) {
    margin-inline: -10px calc(var(--space-3) - 10px);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    padding-inline-end: var(--space-3);
    transition: opacity var(--smooth) var(--ease);
  }
  .title {
    justify-self: start;
    max-width: 100%;
    font-weight: 500;
    line-height: var(--high-2);
  }
  .done .text,
  .done .time,
  .done > :global(.check) {
    opacity: 0.45;
  }
  .done .title {
    text-decoration: line-through;
  }
  /* What does not fit wraps out of sight. The distance between two of them is
     so much larger than that to its icon that each icon belongs to one word. */
  .where {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
    height: var(--high-1);
    overflow: hidden;
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  /* The title stands in the middle then. */
  .where:not(:has(*)) {
    display: none;
  }
  .where > span {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    max-width: 100%;
    min-width: 0;
    white-space: nowrap;
  }
  .tag {
    color: var(--tag);
  }
  .when {
    color: var(--text);
  }
  .where > .late {
    color: var(--danger-text);
  }
  .soon {
    color: var(--warning-text);
  }
  .urgent {
    flex: none;
    margin-inline-end: var(--space-2);
    color: var(--urgent);
  }
  .done .urgent {
    opacity: 0.45;
  }
  .end {
    flex: none;
    display: grid;
    align-items: center;
    justify-items: end;
    min-width: max(var(--lengths), 2 * var(--control));
  }
  .end > * {
    grid-area: 1 / 1;
  }
  /* Spent over estimated, as in a fraction. */
  .time {
    display: grid;
    text-align: end;
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .time span + span {
    border-top: 1px solid var(--divider);
  }
  .active .time {
    color: var(--text);
  }
  /* The last icon, not its button, stands on the edge. */
  .actions {
    display: flex;
    margin-inline-end: -8px;
    visibility: hidden;
    opacity: 0;
    translate: calc(var(--way, 1) * 6px) 0;
    transition:
      opacity var(--quick) var(--ease),
      translate var(--time-open) var(--spring-open),
      visibility var(--quick);
  }
  :global([dir='rtl']) .actions {
    --way: -1;
  }
  .time {
    transition: opacity var(--quick) var(--ease);
  }
  .row:hover .actions {
    visibility: visible;
    opacity: 1;
    translate: 0 0;
  }
  .row:hover .time {
    opacity: 0;
  }
  .progress {
    position: absolute;
    bottom: 0;
    inset-inline: var(--bleed);
    height: 3px;
    background: var(--running);
    clip-path: inset(0 var(--rest) 0 0 round 2px);
    transition: clip-path var(--time-settle) var(--spring-settle);
  }
  :global([dir='rtl']) .progress {
    clip-path: inset(0 0 0 var(--rest) round 2px);
  }
  /* On a phone these are in the menu, and a finger needs the room. */
  :global([data-phone]) .row {
    touch-action: pan-y;
  }
  :global([data-phone]) .actions {
    display: none;
  }
  :global([data-phone]) .row > :global(.check) {
    width: 48px;
    height: 48px;
    margin-inline: -14px calc(var(--space-3) - 14px);
  }
  .row.pushed {
    z-index: 1;
    border-radius: 0;
  }
  .row.pushed:not(.active, .chosen) {
    background: var(--bg);
  }
  /* What looks out behind a row that is pushed aside. */
  .under {
    position: absolute;
    inset: 1px 0 0;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding-inline: 24px;
    background: var(--field);
    color: var(--text-2);
    transition: background-color var(--smooth) var(--ease);
  }
  .under.start {
    justify-content: flex-start;
  }
  .under.counts {
    background: var(--primary);
    color: var(--on-primary);
  }
  .under span {
    scale: 0.8;
    transition: scale var(--time-press) var(--spring-press);
  }
  .under.counts span {
    scale: 1.15;
  }
  @container (max-width: 480px) {
    :global([data-phone]) .end {
      min-width: 0;
    }
    .end {
      min-width: calc(2 * var(--control));
    }
  }
</style>
