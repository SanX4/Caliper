<script lang="ts">
  // A task in a column: of the planner, of a board.
  import type { Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { carry, type Drop } from '../lib/drag';
  import { onPhone } from '../lib/host';
  import { duration, num, t, timeOf } from '../lib/i18n.svelte';
  import { taskMenu } from '../lib/taskMenu';
  import Check from './Check.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';

  let { task, dropped, day = false }: { task: Task; dropped?: (d: Drop) => void; /** Says the day too. */ day?: boolean } = $props();

  const done = $derived(app.ticking.has(task.id) ? !task.done : !!task.done);
  const active = $derived(app.timer.task_id === task.id);
  const time = $derived(task.due ? timeOf(task.due) : '');
  let menu = $state<Menu>();
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['card', { done, active, open: app.openId === task.id }]}
  data-card={task.id}
  data-flow={task.id}
  onpointerdown={(e) => dropped && carry(e, dropped)}
  oncontextmenu={(e) => {
    e.preventDefault();
    if (onPhone) app.asking = { task, what: 'menu' };
    else menu!.openAt(e.clientX, e.clientY);
  }}
>
  <Check small {done} running={active} onchange={(d) => app.setDone([task], d)} />
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="body" role="button" tabindex="0" aria-label={task.title} onclick={() => app.open(task.id)} onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), app.open(task.id))}>
    <span class="title own-dir">{task.title}</span>
    <span class="info">
      {#if task.priority === 'high'}<i class="urgent" title={t('priority.high')}><Icon name="urgent" size={14} /></i>{/if}
      {#if time && !day}<span><Icon name="alarm" size={13} />{num(time)}</span>{/if}
      {#if day && task.due}<span><Icon name="event" size={13} />{app.dayText(task.due)}</span>{/if}
      <span><i style:color={app.colorOf(task.project_id)}><Icon name={task.project_id ? 'project' : 'inbox'} size={13} /></i><span class="cut own-dir">{task.project ?? t('inbox')}</span></span>
      {#if task.estimate_min}<span><Icon name="estimate" size={13} />{duration(task.estimate_min)}</span>{/if}
    </span>
  </div>
  {#if !onPhone}<Menu bind:this={menu} items={taskMenu(task)} label={t('task.more')} wide />{/if}
</div>

<style>
  .card {
    position: relative;
    display: flex;
    align-items: flex-start;
    flex: none;
    padding-block: var(--space-1) var(--space-2);
    padding-inline: 2px var(--space-3);
    background: var(--card);
    border-radius: var(--radius);
    box-shadow: 0 0 0 1px var(--ring);
    isolation: isolate;
    touch-action: none;
    transition: scale var(--time-press) var(--spring-press);
  }
  .card:active:not(:has(button:active)) {
    scale: 0.985;
    transition: scale var(--quick) var(--ease);
  }
  .card::after {
    content: '';
    position: absolute;
    z-index: -1;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--shadow-1);
    opacity: 0;
    transition: opacity var(--smooth) var(--ease);
  }
  .card:hover::after {
    opacity: 1;
  }
  .active {
    background: var(--current);
  }
  .open {
    box-shadow: 0 0 0 2px var(--brand);
  }
  .body {
    flex: 1;
    min-width: 0;
    /* Its first line stands next to the box. */
    padding-top: calc(var(--space-4) - var(--high-2) / 2);
    border-radius: var(--radius-s);
  }
  .title {
    display: block;
    font-weight: 500;
    line-height: var(--high-2);
    overflow-wrap: anywhere;
  }
  .done .body {
    opacity: 0.45;
  }
  .body {
    transition: opacity var(--smooth) var(--ease);
  }
  .done .title {
    text-decoration: line-through;
  }
  .info {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-3);
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .info span {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
  }
  .info .cut {
    display: block;
  }
  .urgent {
    color: var(--urgent);
  }
  :global([data-phone]) {
    .card > :global(.check) {
      width: 40px;
      height: 40px;
    }
    .body {
      padding-top: calc(20px - var(--high-2) / 2);
    }
    .card {
      padding-block: 2px var(--space-2);
    }
  }
</style>
