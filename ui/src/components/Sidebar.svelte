<script lang="ts">
  import { app, type Route } from '../lib/app.svelte';
  import { folderMenu, projectMenu, tagMenu } from '../lib/places';
  import { onPhone } from '../lib/host';
  import type { Folder, Item } from '../lib/api';
  import { flow } from '../lib/flow.svelte';
  import { locale, num, t } from '../lib/i18n.svelte';
  import { updates } from '../lib/update.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';

  /** Hidden and archived projects are listed too. */
  let all = $state(false);
  const more = $derived(app.lists.projects.some((p) => p.archived || p.hidden));
  const projects = $derived(app.lists.projects.filter((p) => all || (!p.archived && !p.hidden)));
  const isHere = (r: Route) => app.route.view === r.view && ('id' in r ? 'id' in app.route && app.route.id === r.id : true);
  let menus = $state<Record<string, Menu>>({});
  /** What is folded up; the window forgets everything else when it goes. */
  const KEY = 'folded';
  let folded = $state<string[]>(JSON.parse(localStorage.getItem(KEY) ?? '[]'));
  function fold(id: string) {
    folded = folded.includes(id) ? folded.filter((x) => x !== id) : [...folded, id];
    localStorage.setItem(KEY, JSON.stringify(folded));
  }

  type Row = { depth: number } & ({ folder: Folder } | { project: Item });
  /** Folders with what is in them, then the projects that are in none. */
  const rows = $derived.by(() => {
    const { folders } = app.lists;
    const known = new Set(folders.map((f) => f.id));
    const out: Row[] = [];
    const walk = (parent: string | null, depth: number) => {
      const here = (id?: string | null) => (id && known.has(id) ? id : null) === parent;
      for (const folder of folders.filter((f) => here(f.parent_id))) {
        out.push({ depth, folder });
        if (!folded.includes(folder.id)) walk(folder.id, depth + 1);
      }
      for (const project of projects.filter((p) => here(p.folder_id))) out.push({ depth, project });
    };
    walk(null, 0);
    return out;
  });
  let lists = $state<HTMLElement>();
  flow(
    () => lists,
    'li, h2, hr',
    () => {
      void [rows, app.lists.tags, folded];
      return locale.language;
    },
  );
</script>

{#snippet link(route: Route, icon: IconName, label: string, count = 0, color?: string, items?: MenuItem[], faded = false, depth = 0)}
  <li
    class={{ faded }}
    style:padding-inline-start={depth ? `${depth * 16}px` : undefined}
    oncontextmenu={(e) => {
      e.preventDefault();
      if ('id' in route) menus[route.id]?.openAt(e.clientX, e.clientY);
    }}
  >
    <button type="button" class="link" aria-current={isHere(route) ? 'page' : undefined} onclick={() => app.go(route)}>
      {#if isHere(route)}<i class="here"></i>{/if}
      <span class="icon" style:color><Icon name={icon} /></span>
      <span class="cut own-dir">{label}</span>
      {#if count}<span class="count">{num(count)}</span>{/if}
    </button>
    {#if items && 'id' in route}<Menu bind:this={menus[route.id]} {items} label={label} />{/if}
  </li>
{/snippet}

{#snippet heading(key: 'projects' | 'tags')}
  <h2>
    <button type="button" class="link" aria-expanded={!folded.includes(key)} onclick={() => fold(key)}>
      <span class={['icon', 'turn', { closed: folded.includes(key) }]}><Icon name="down" /></span>
      {t(key)}
    </button>
    {#if key === 'projects' && more}
      <button type="button" class="icon-button" aria-pressed={all} aria-label={t('project.all')} title={t('project.all')} onclick={() => (all = !all)}><Icon name={all ? 'shown' : 'hidden'} size={18} /></button>
    {/if}
    <button
      type="button"
      class={`icon-button new-${key}`}
      aria-label={t(key === 'projects' ? 'project.new' : 'tag.new')}
      title={t(key === 'projects' ? 'project.new' : 'tag.new')}
      onclick={() => (app.editing = { kind: key === 'projects' ? 'project' : 'tag' })}><Icon name="plus" size={18} /></button
    >
  </h2>
{/snippet}

<nav>
  {#if !onPhone}<button type="button" class="collapse press" aria-label={t('sidebar.toggle')} title={`${t('sidebar.toggle')} (Ctrl+B)`} onclick={() => app.toggleSidebar()}><Icon name="back" /></button>{/if}

  <div class="lists" bind:this={lists}>
    <ul class="places">
      {@render link({ view: 'today' }, 'today', t('today'), app.today.tasks.length + app.today.overdue.length)}
      {@render link({ view: 'inbox' }, 'inbox', t('inbox'), app.lists.inbox_open)}
      {@render link({ view: 'upcoming' }, 'upcoming', t('upcoming'))}
    </ul>
    <hr />
    <ul class="places">
      {#each ['planner', 'calendar', 'boards', 'habits', 'notes', 'stats'] as const as view (view)}{@render link({ view }, view, t(view))}{/each}
    </ul>
    <hr />
    {@render heading('projects')}
    {#if !folded.includes('projects')}
      <ul>
        {#each rows as row ('folder' in row ? row.folder.id : row.project.id)}
          {#if 'folder' in row}
            {const f = $derived(row.folder)}
            <li
              style:padding-inline-start={row.depth ? `${row.depth * 16}px` : undefined}
              oncontextmenu={(e) => {
                e.preventDefault();
                menus[f.id]?.openAt(e.clientX, e.clientY);
              }}
            >
              <button type="button" class="link folder" aria-expanded={!folded.includes(f.id)} onclick={() => fold(f.id)}>
                <span class={['icon', 'turn', { closed: folded.includes(f.id) }]}><Icon name="down" /></span>
                <span class="cut own-dir">{f.title}</span>
              </button>
              <Menu bind:this={menus[f.id]} items={folderMenu(f.id)} label={f.title} />
            </li>
          {:else}
            {const p = $derived(row.project)}
            {@render link({ view: 'project', id: p.id }, 'project', p.title, p.open, app.colorOf(p.id), projectMenu(p.id), p.hidden || p.archived, row.depth)}
          {/if}
        {/each}
      </ul>
    {/if}
    <hr />
    {@render heading('tags')}
    {#if !folded.includes('tags')}
      <ul>
        {#each app.lists.tags as g (g.id)}{@render link({ view: 'tag', id: g.id }, 'tag', g.title, g.open, g.color ?? 'var(--tag)', tagMenu(g.id))}{/each}
      </ul>
    {/if}
  </div>

  {#if updates.ready}
    <div class="new-version">
      <button type="button" class="link" disabled={updates.leaving} onclick={() => updates.install()}>
        <span class="icon"><Icon name="download" /></span><span class="cut">{t('update.to', { version: updates.ready })}</span>
      </button>
    </div>
  {/if}
  <div class="bottom">
    <button type="button" class="link search" title="Ctrl+K" onclick={() => (app.palette = true)}>
      <span class="icon"><Icon name="search" /></span><span class="cut">{t('search')}</span>
    </button>
    <button type="button" class="link connect" aria-current={app.route.view === 'connect' ? 'page' : undefined} onclick={() => app.go({ view: 'connect' })}>
      {#if app.route.view === 'connect'}<i class="here"></i>{/if}
      <span class="icon"><Icon name={onPhone ? 'computer' : 'connect'} /></span><span class="cut">{t(onPhone ? 'connect.computer' : 'connect')}</span>
    </button>
    <button type="button" class="link settings" aria-current={app.route.view === 'settings' ? 'page' : undefined} onclick={() => app.go({ view: 'settings' })}>
      {#if app.route.view === 'settings'}<i class="here"></i>{/if}
      <span class="icon"><Icon name="settings" /></span><span class="cut">{t('settings')}</span>
    </button>
  </div>
</nav>

<style>
  nav {
    position: relative;
    display: flex;
    flex-direction: column;
    width: 260px;
    height: 100%;
    background: var(--bg);
    border-inline-end: 1px solid var(--line);
  }
  /* Over the column of the other buttons and of the numbers. */
  .collapse {
    flex: none;
    align-self: flex-end;
    display: grid;
    place-items: center;
    width: var(--control);
    height: var(--control);
    margin: var(--space-2);
    border: 1px solid var(--divider);
    border-radius: var(--radius);
    color: var(--text-2);
  }
  .collapse:hover {
    color: var(--text-strong);
  }
  :global([dir='rtl']) .collapse {
    transform: scaleX(-1);
  }
  :global([dir='rtl']) .collapse :global(.flip) {
    transform: none;
  }
  .lists {
    flex: 1;
    overflow-y: auto;
    /* The room kept for the scroll bar is the distance to the other side. */
    scrollbar-gutter: stable;
    padding-bottom: var(--space-4);
    padding-inline-start: var(--space-2);
  }
  h2 {
    display: flex;
    align-items: center;
    font: inherit;
  }
  h2 .link {
    flex: 1;
    width: auto;
  }
  .faded {
    opacity: 0.5;
  }
  hr {
    margin: var(--space-2) 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
  .link {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    width: 100%;
    height: 36px;
    padding-inline: 12px;
    border-radius: var(--radius-m);
    color: var(--text);
    transition:
      background-color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .link:active {
    scale: 0.975;
    transition: scale var(--quick) var(--ease);
  }
  .link:hover {
    background: var(--nav-hover);
  }
  .link[aria-current] {
    background: none;
    color: var(--text-strong);
  }
  /* Glides from entry to entry, see lib/turnPage.ts. */
  .here {
    position: absolute;
    z-index: -1;
    inset: 0;
    border-radius: inherit;
    background: var(--nav-here);
    pointer-events: none;
  }
  button:focus-visible {
    outline-offset: -2px;
  }
  .icon {
    flex: none;
    width: var(--icon);
    margin-inline-end: var(--space-3);
    color: var(--text-2);
  }
  /* The chosen place, unless its icon has the color of a project or tag. */
  .link[aria-current] .icon:not([style]) {
    color: var(--text-strong);
  }
  .turn {
    transition: transform var(--time-slide) var(--spring-slide);
  }
  .closed {
    transform: rotate(-90deg);
  }
  :global([dir='rtl']) .closed {
    transform: rotate(90deg);
  }
  /* Below the middle of the buttons of the headings. */
  .count {
    flex: none;
    min-width: var(--control);
    margin-inline: auto calc(-1 * var(--space-3));
    text-align: center;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  /* On a phone it is a sheet, with the screens next to each other. */
  :global([data-phone]) {
    nav {
      width: 100%;
      height: auto;
      min-height: 0;
      background: none;
      border: 0;
    }
    .lists {
      padding-inline: var(--space-3);
    }
    .places {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: var(--space-2);
    }
    .places + hr {
      margin: 0;
      padding-top: var(--space-2);
      border: 0;
    }
    .places:last-of-type + hr {
      padding-top: var(--space-3);
    }
    .places .link {
      flex-direction: column;
      justify-content: center;
      gap: var(--space-1);
      height: 72px;
      padding-inline: var(--space-1);
      border-radius: var(--radius-l);
      background: var(--field);
      font-size: var(--size-1);
      line-height: var(--high-1);
    }
    .places .icon {
      margin: 0;
    }
    .places .count {
      position: absolute;
      top: 6px;
      inset-inline-end: 10px;
      min-width: 0;
      margin: 0;
    }
    .link {
      height: 48px;
    }
    .bottom {
      display: flex;
    }
    .bottom .link {
      padding-inline: var(--space-2);
      justify-content: center;
    }
    .bottom .icon {
      margin-inline-end: var(--space-2);
    }
  }
  .new-version {
    padding: 0 var(--space-2) var(--space-2);
  }
  .new-version .link {
    border: 1px solid var(--divider);
    color: var(--text-strong);
    transition:
      background-color var(--smooth) var(--ease),
      opacity var(--enter) var(--ease),
      translate var(--time-slide) var(--spring-slide),
      scale var(--time-press) var(--spring-press);
    @starting-style {
      opacity: 0;
      translate: 0 var(--space-3);
    }
  }
  .new-version .icon {
    color: var(--brand-text);
  }
  .bottom {
    padding: var(--space-2);
    border-top: 1px solid var(--line);
  }
</style>
