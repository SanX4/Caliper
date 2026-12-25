<script lang="ts">
  import { onMount, type Component } from 'svelte';
  import { app } from './lib/app.svelte';
  import { flow } from './lib/flow.svelte';
  import { onPhone } from './lib/host';
  import { lay } from './lib/layers.svelte';
  import { t, tn } from './lib/i18n.svelte';
  import { aside } from './lib/motion';
  import { FULL } from './lib/places';
  import Boards from './components/Boards.svelte';
  import Calendar from './components/Calendar.svelte';
  import Computer from './components/Computer.svelte';
  import Connect from './components/Connect.svelte';
  import Details from './components/Details.svelte';
  import EndDay from './components/EndDay.svelte';
  import Focus from './components/Focus.svelte';
  import Habits from './components/Habits.svelte';
  import Header from './components/Header.svelte';
  import Dock from './components/Dock.svelte';
  import Edit from './components/Edit.svelte';
  import Icon from './components/Icon.svelte';
  import List from './components/List.svelte';
  import Notes from './components/Notes.svelte';
  import Palette from './components/Palette.svelte';
  import Planner from './components/Planner.svelte';
  import QuickAdd from './components/QuickAdd.svelte';
  import Settings from './components/Settings.svelte';
  import Sheet from './components/Sheet.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import Steps from './components/Steps.svelte';
  import Stats from './components/Stats.svelte';
  import TaskSheets from './components/TaskSheets.svelte';
  import Toasts from './components/Toasts.svelte';

  const PAGES: Record<string, Component> = {
    planner: Planner,
    calendar: Calendar,
    boards: Boards,
    habits: Habits,
    notes: Notes,
    stats: Stats,
    endday: EndDay,
    focus: Focus,
    settings: Settings,
    connect: onPhone ? Computer : Connect,
  };
  const Page = $derived(PAGES[app.route.view]);

  let list = $state<List>();
  const open = $derived(app.sidebar);
  let main = $state<HTMLElement>();
  flow(() => main, '.bulk', () => void app.selected.size, 24);

  if (onPhone) {
    // The way back leads to today, and before that out of a selection.
    const view = () => document.querySelector<HTMLElement>('.view');
    $effect(() => {
      if (app.route.view !== 'today') return lay({ el: view, page: true, close: () => app.go({ view: 'today' }) });
    });
    const selecting = $derived(app.selected.size > 0);
    $effect(() => {
      if (selecting) return lay({ close: () => (app.selected = new Set()) });
    });
    onMount(() => {
      document.querySelector('.scroll')!.scrollTop = app.top;
    });
  }
  /** A sheet lies over the page. */
  const covered = $derived(onPhone && (app.more || !!app.openId));

  function step(by: number, extend: boolean) {
    const list = app.visible;
    if (!list.length) return;
    const at = list.findIndex((x) => x.id === app.cursor);
    const next = list[Math.max(0, Math.min(list.length - 1, at < 0 ? 0 : at + by))];
    if (extend) {
      if (!app.selected.size && app.cursor) app.pick(app.cursor, 'one');
      app.pick(next.id, 'range');
    } else {
      app.pick(next.id, 'one');
      if (app.openId) app.open(next.id);
    }
    document.querySelector<HTMLElement>(`[data-id="${next.id}"]`)?.focus();
  }

  /** A text that is cut off says all of it under the pointer. */
  const named = new WeakSet<Element>();
  function whole(e: PointerEvent) {
    const text = (e.target as Element).closest?.<HTMLElement>('.cut');
    if (!text || (text.title && !named.has(text)) || text.parentElement?.closest('[title]')) return;
    named.add(text);
    text.title = text.scrollWidth > text.clientWidth ? (text.textContent ?? '') : '';
  }

  // Letters go by their place on the keyboard, so they also work while the
  // Persian layout is on.
  function keys(e: KeyboardEvent) {
    const typing = (e.target as Element).closest?.('input, textarea');
    const ctrl = e.ctrlKey && !e.altKey;
    // What a browser does with these has no place here.
    if (['F3', 'F5', 'F7'].includes(e.key) || (ctrl && ['KeyF', 'KeyG', 'KeyP', 'KeyR'].includes(e.code))) e.preventDefault();
    // A form over the page has the keyboard for itself.
    if (!app.palette && document.querySelector('dialog[open]')) return;
    if (ctrl && (e.code === 'KeyK' || e.code === 'KeyF')) return void (e.preventDefault(), (app.palette = !app.palette));
    if (ctrl && e.code === 'KeyB') return void (e.preventDefault(), app.toggleSidebar());
    if (e.key === 'Escape') {
      if (typing) (typing as HTMLElement).blur();
      else if (app.selected.size) app.selected = new Set();
      else app.close();
      return;
    }
    if (typing) return;
    if (ctrl && e.code === 'KeyZ') {
      e.preventDefault();
      return void (e.shiftKey ? app.redo() : app.undo());
    }
    if (ctrl && e.code === 'KeyY') return void (e.preventDefault(), app.redo());
    if (e.code === 'KeyN' && !ctrl) return void (e.preventDefault(), (app.adding = true));
    if (!app.listing) return;
    if (ctrl && e.code === 'KeyA') return void (e.preventDefault(), (app.selected = new Set(app.visible.map((x) => x.id))));
    const targets = app.targets;
    const ids = targets.map((x) => x.id);
    const onRow = !(e.target as Element).closest?.('button:not([data-id])');
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const by = e.key === 'ArrowDown' ? 1 : -1;
      if (e.altKey && ids.length === 1) list?.shift(ids[0], by);
      else step(by, e.shiftKey);
    } else if (!ctrl && targets.length && onRow) {
      if (e.key === ' ') {
        e.preventDefault();
        void app.setDone(targets, !targets.every((x) => x.done));
      } else if (e.key === 'Enter') {
        e.preventDefault();
        app.open(ids[0]);
      } else if (e.key === 'Delete') {
        void app.remove(ids);
      } else if (e.code === 'KeyT' && ids.length === 1) {
        void app.toggleTimer(ids[0]);
      }
    }
  }
</script>

<svelte:window
  onkeydown={keys}
  onpointerover={whole} oncontextmenu={(e) => !(e.target as Element).closest('input, textarea') && e.preventDefault()} />

<div class={['app', { open }]}>
  {#if !onPhone}<aside class="side" inert={!open}><Sidebar /></aside>{/if}
  <!-- Only seen where the sidebar covers the page. -->
  <button type="button" class="scrim" tabindex="-1" aria-label={t('sidebar.toggle')} onclick={() => app.toggleSidebar()}></button>

  <main bind:this={main} inert={covered}>
    <Header />
    <div class="view">
      <div class={['scroll', { full: FULL.has(app.route.view) }]}>
        {#if app.failed}
          <div class="message">
            <p>{t('error.connection')}</p>
            <button type="button" class="button" onclick={() => app.refresh()}>{t('retry')}</button>
          </div>
        {:else if Page}
          <Page />
        {:else}
          <List bind:this={list} />
        {/if}
      </div>
    </div>

    {#if app.selected.size}
      <div class="bulk">
        <span>{tn('selected', app.selected.size)}</span>
        <button type="button" class="icon-button" aria-label={t('task.complete')} title={t('task.complete')} onclick={() => app.setDone(app.targets, true)}><Icon name="check" /></button>
        <button type="button" class="icon-button" aria-label={t('task.moveToday')} title={t('task.moveToday')} onclick={() => app.moveTo(app.targets, 0)}><Icon name="today" /></button>
        <button type="button" class="icon-button" aria-label={t('task.moveTomorrow')} title={t('task.moveTomorrow')} onclick={() => app.moveTo(app.targets, 1)}><Icon name="tomorrow" /></button>
        <button type="button" class="icon-button" aria-label={t('task.delete')} title={t('task.delete')} onclick={() => app.remove([...app.selected])}><Icon name="trash" /></button>
        <button type="button" class="icon-button" aria-label={t('selected.clear')} title={t('selected.clear')} onclick={() => (app.selected = new Set())}><Icon name="close" /></button>
      </div>
    {/if}
    {#if onPhone}<Dock />{:else}<Toasts />{/if}
  </main>

  {#if onPhone}
    <Toasts />
    <Sheet open={app.more} label={t('task.more')} onclose={() => (app.more = false)}><Sidebar /></Sheet>
    <Sheet open={!!app.openId && !!app.details} label={app.details?.title ?? ''} onclose={() => app.close()}>
      {#if app.details}{#key app.details.id}<Details />{/key}{/if}
    </Sheet>
    <Sheet open={app.steps} label={t('steps')} onclose={() => (app.steps = false)}><Steps /></Sheet>
  {:else if app.openId}
    <aside class="details" transition:aside onintrostart={(e) => e.currentTarget.classList.remove('gone')} onoutrostart={(e) => e.currentTarget.classList.add('gone')}>
      {#if app.details}{#key app.details.id}<Details />{/key}{/if}
    </aside>
  {/if}
</div>

{#if onPhone}<TaskSheets />{/if}
<QuickAdd />
<Edit />
<Palette onadd={() => (app.adding = true)} />

<style>
  .app {
    position: relative;
    display: flex;
    height: 100%;
    overflow: clip;
  }
  /* Panels slide over the page, which moves with them, see lib/widen.ts. */
  .side {
    position: relative;
    z-index: 1;
    flex: none;
    width: 0;
    visibility: hidden;
    transform: translateX(-260px);
    transition:
      transform var(--time-open) var(--spring-open),
      visibility var(--time-open);
  }
  :global([dir='rtl']) .side {
    transform: translateX(260px);
  }
  .open .side,
  :global([dir='rtl']) .open .side {
    width: 260px;
    visibility: visible;
    transform: none;
  }
  .open .side {
    transition:
      transform var(--time-open) var(--spring-open),
      visibility 0ms;
  }
  .scrim {
    display: none;
  }
  main {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  /* Screens glide in here, and nothing of them shows outside. */
  .view {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: clip;
  }
  .scroll {
    height: 100%;
    /* A row that is carried is a little wider than the page. */
    overflow: hidden auto;
    scrollbar-gutter: stable;
  }
  .full {
    scrollbar-gutter: auto;
  }
  .details {
    position: relative;
    z-index: 1;
    flex: none;
    display: flex;
    flex-direction: column;
    width: 320px;
    background: var(--bg);
    border-inline-start: 1px solid var(--line);
  }
  /* Another task comes in as softly as another screen. */
  .details > :global(.body) {
    transition:
      opacity var(--smooth) var(--ease),
      translate var(--time-open) var(--spring-open);
  }
  @starting-style {
    .details > :global(.body) {
      opacity: 0;
      translate: 0 8px;
    }
  }
  .details:global(.gone) {
    position: absolute;
    inset-block: 0;
    inset-inline-end: 0;
    pointer-events: none;
  }
  .message {
    max-width: 420px;
    margin: 20vh auto 0;
    padding: 0 24px;
    text-align: center;
    text-wrap: balance;
    color: var(--text-2);
  }
  .message .button {
    margin-top: 16px;
    color: var(--text);
  }
  .bulk {
    position: absolute;
    z-index: 4;
    bottom: 16px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: var(--space-1);
    height: 52px;
    padding: 0 var(--space-2);
    padding-inline-start: var(--space-4);
    background: var(--floating);
    border-radius: var(--radius-l);
    box-shadow:
      0 0 0 1px var(--ring),
      var(--shadow-3);
    white-space: nowrap;
  }
  .bulk span {
    margin-inline-end: var(--space-3);
  }

  :global([data-phone]) .bulk {
    bottom: calc(var(--dock) + var(--space-3));
  }
  @media (max-width: 1000px) {
    .details {
      position: absolute;
      z-index: 6;
      inset-block: 0;
      inset-inline-end: 0;
      width: min(340px, 100%);
      box-shadow: var(--shadow-5);
    }
  }
  @media (max-width: 720px) {
    .side {
      position: absolute;
      z-index: 9;
      inset-block: 0;
      inset-inline-start: 0;
    }
    .scrim {
      display: block;
      position: absolute;
      z-index: 8;
      inset: 0;
      background: var(--scrim);
      opacity: 0;
      pointer-events: none;
      transition: opacity var(--enter) var(--ease);
    }
    .open .scrim {
      opacity: 1;
      pointer-events: auto;
    }
  }
</style>
