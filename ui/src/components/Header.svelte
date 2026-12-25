<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { duration, longDay, t, type Key } from '../lib/i18n.svelte';
  import { onPhone } from '../lib/host';
  import { FULL, projectMenu, tagMenu } from '../lib/places';
  import Icon, { type IconName } from './Icon.svelte';
  import Menu from './Menu.svelte';
  import PlayPause from './PlayPause.svelte';

  const place = $derived.by((): { icon: IconName; title: string; color?: string } => {
    const r = app.route;
    if (r.view === 'project') return { icon: 'project', title: app.lists.projects.find((p) => p.id === r.id)?.title ?? '', color: app.colorOf(r.id) };
    if (r.view === 'tag') return { icon: 'tag', title: app.lists.tags.find((g) => g.id === r.id)?.title ?? '', color: app.lists.tags.find((g) => g.id === r.id)?.color ?? 'var(--tag)' };
    return { icon: onPhone && r.view === 'connect' ? 'computer' : r.view, title: t(onPhone && r.view === 'connect' ? 'connect.computer' : (r.view as Key)), color: 'var(--primary)' };
  });
  const menu = $derived(app.route.view === 'project' ? projectMenu(app.route.id) : app.route.view === 'tag' ? tagMenu(app.route.id) : null);
  const running = $derived(app.timer.running);

  const focusLeft = $derived.by(() => {
    const { active, length_ms, elapsed_ms = 0 } = app.focus;
    return active && length_ms ? duration(Math.max(0, Math.ceil((length_ms - elapsed_ms) / 60000))) : '';
  });

  function toggle() {
    const id = running ? app.timer.task_id : app.next?.id;
    if (id) void app.toggleTimer(id);
  }
</script>

<!-- The title stands over the first edge of what is below it, so in a column it
     moves in with it. -->
<header class={{ wide: FULL.has(app.route.view) }}>
  {#if !onPhone && (!app.sidebar || app.narrow)}
    <button type="button" class="icon-button" aria-label={t('sidebar.toggle')} title={`${t('sidebar.toggle')} (Ctrl+B)`} onclick={() => app.toggleSidebar()}><Icon name="sidebar" /></button>
  {/if}
  <span class="place" style:color={place.color}><Icon name={place.icon} /></span>
  <div class={['names', { dated: app.route.view === 'today' }]}>
    <h1 class="cut own-dir">{place.title}</h1>
    {#if app.route.view === 'today'}<span class="date">{longDay(app.today.day)}</span>{/if}
  </div>

  {#if menu}<Menu items={menu} label={t('task.more')} class="icon-button"><Icon name="more" /></Menu>{/if}

  <div class="actions">
    {#if running}
      <div class="name">
        <button type="button" class="now press" title={app.timer.title} onclick={() => app.open(app.timer.task_id!)}>
          <span class="cut own-dir">{app.timer.title}</span>
          <span class="project" style:color={app.colorOf(app.timer.project_id)}><Icon name={app.timer.project_id ? 'project' : 'inbox'} size={14} /></span>
        </button>
      </div>
    {/if}
    <button
      type="button"
      class={['play', { running }]}
      disabled={!running && !app.next}
      aria-label={t(running ? 'task.stop' : 'task.start')}
      title={t(running ? 'task.stop' : 'task.start')}
      onclick={toggle}><PlayPause playing={running} /></button
    >
    {#if onPhone}<button type="button" class="icon-button" aria-label={t('search')} onclick={() => (app.palette = true)}><Icon name="search" size={24} /></button>
    {:else}<button type="button" class="icon-button new" aria-label={t('add.label')} title={`${t('add.label')} (N)`} onclick={() => (app.adding = true)}><Icon name="plus" size={24} /></button>{/if}
    {#if app.route.view !== 'focus'}
      <button type="button" class={['icon-button', 'focus', { on: app.focus.active }]} aria-label={t('focus')} title={t('focus')} onclick={() => app.go({ view: 'focus' })}>
        <Icon name="focus" />{#if focusLeft}<span>{focusLeft}</span>{/if}
      </button>
    {/if}
  </div>
</header>

<style>
  header {
    position: relative;
    flex: none;
    display: flex;
    align-items: center;
    height: 52px;
    padding-inline: max(var(--space-4), (100% - var(--page)) / 2) var(--space-4);
  }
  .wide {
    padding-inline-start: var(--space-4);
  }
  header > .icon-button:first-child {
    margin-inline: calc(-1 * var(--bleed)) var(--space-1);
  }
  .place {
    flex: none;
    margin-inline-end: var(--space-3);
  }
  /* The name of the screen is read first: the timer makes room for it. A date
     that does not fit wraps out of sight. */
  .names {
    flex: 0 1 auto;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 var(--space-3);
    min-width: 0;
    height: var(--high-4);
    overflow: hidden;
  }
  .dated {
    flex-shrink: 90000;
    min-width: 64px;
  }
  h1 {
    max-width: 100%;
    font-size: var(--size-4);
    font-weight: 600;
    line-height: var(--high-4);
    color: var(--text-strong);
  }
  .date {
    white-space: nowrap;
    color: var(--text-2);
  }
  .actions {
    flex: 0 4000 auto;
    /* The three buttons and the distances between them. */
    min-width: calc(40px + 2 * var(--control) + 2 * var(--space-2) + var(--space-4));
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-inline: auto calc(-1 * var(--bleed));
    padding-inline-start: var(--space-4);
  }
  /* Too narrow to say anything, the name of the task wraps out of sight. */
  .name {
    flex: 0 1 auto;
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    min-width: 0;
    max-width: 300px;
    height: 28px;
    margin-inline-end: calc(-14px - var(--space-2));
    overflow: hidden;
  }
  .name::before {
    content: '';
    width: 1px;
    height: 100%;
  }
  .now {
    flex: 1 1 100px;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    max-width: max-content;
    height: 28px;
    padding-inline: var(--space-3) 22px;
    background: var(--raised);
    border: 1px solid var(--running);
    border-radius: 10px;
    font-size: 13px;
    line-height: 20px;
  }
  .play {
    flex: none;
    position: relative;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: var(--primary);
    color: var(--on-primary);
    box-shadow: var(--shadow-2);
    isolation: isolate;
    transition: scale var(--time-press) var(--spring-press);
  }
  /* The color of a running timer spreads out from the middle. */
  .play::before {
    content: '';
    position: absolute;
    z-index: -1;
    inset: 0;
    border-radius: inherit;
    background: var(--running);
    clip-path: circle(0);
    transition: clip-path var(--time-settle) var(--spring-settle);
  }
  .play:hover {
    scale: 1.06;
  }
  .play:active {
    scale: 0.9;
    transition: scale var(--quick) var(--ease);
  }
  .play.running {
    color: var(--on-running);
  }
  .play.running::before {
    clip-path: circle(51%);
  }
  .play:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .focus.on {
    display: flex;
    align-items: center;
    gap: 6px;
    width: auto;
    padding: 0 8px;
    color: var(--brand);
    white-space: nowrap;
  }
  .new {
    color: var(--brand);
  }
  .new:hover {
    color: var(--brand);
  }
  :global([data-phone]) header {
    height: 60px;
  }
  :global([data-phone]) .actions {
    gap: 0;
  }
  @media (max-width: 520px) {
    .name {
      max-width: 170px;
    }
  }
</style>
