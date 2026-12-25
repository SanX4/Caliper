<script lang="ts">
  import { tick } from 'svelte';
  import { rpc, type Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { t, when } from '../lib/i18n.svelte';
  import { onPhone } from '../lib/host';
  import { sheet } from '../lib/layers.svelte';
  import { glide } from '../lib/motion';
  import Icon, { type IconName } from './Icon.svelte';

  let { onadd }: { onadd: () => void } = $props();

  /** Nobody presses keys on a phone. */
  const KEYS = /^(N|Ctrl\+.)$/;
  type Entry = { id: string; label: string; icon: IconName; hint?: string; done?: boolean; run: () => void };

  let box: HTMLDialogElement;
  let text = $state('');
  let found = $state.raw<Task[]>([]);
  let at = $state(0);

  $effect(() => {
    if (app.palette) {
      text = '';
      found = [];
      at = 0;
      box.showModal();
    } else if (box.open) box.close();
  });

  let asked = 0;
  async function search() {
    at = 0;
    const mine = ++asked;
    const query = text.trim();
    const reply = query ? await rpc<{ tasks: Task[] }>('search_tasks', { query, status: 'all', limit: 8 }).catch(() => null) : null;
    if (mine === asked) found = reply?.tasks ?? [];
  }

  const places = $derived([
    ...app.lists.projects.map((p): Entry => ({ id: p.id, label: p.title, icon: 'project', hint: t('task.project'), run: () => app.go({ view: 'project', id: p.id }) })),
    ...app.lists.tags.map((g): Entry => ({ id: g.id, label: g.title, icon: 'tag', hint: t('tag'), run: () => app.go({ view: 'tag', id: g.id }) })),
  ]);
  const commands = $derived.by((): Entry[] => {
    const all: Entry[] = [
      { id: 'add', label: t('add.label'), icon: 'plus', hint: 'N', run: onadd },
      { id: 'today', label: t('today'), icon: 'today', run: () => app.go({ view: 'today' }) },
      { id: 'inbox', label: t('inbox'), icon: 'inbox', run: () => app.go({ view: 'inbox' }) },
      { id: 'upcoming', label: t('upcoming'), icon: 'upcoming', run: () => app.go({ view: 'upcoming' }) },
      ...(text.trim() ? places : []),
      { id: 'project', label: t('project.new'), icon: 'project', run: () => (app.editing = { kind: 'project' }) },
      { id: 'tag', label: t('tag.new'), icon: 'tag', run: () => (app.editing = { kind: 'tag' }) },
      { id: 'undo', label: t('undo.last'), icon: 'undo', hint: 'Ctrl+Z', run: () => app.undo() },
      { id: 'redo', label: t('redo'), icon: 'redo', hint: 'Ctrl+Y', run: () => app.redo() },
      { id: 'theme', label: t(app.dark ? 'theme.toLight' : 'theme.toDark'), icon: app.dark ? 'light' : 'dark', run: () => app.set({ theme: app.dark ? 'light' : 'dark' }) },
      ...(onPhone ? [] : [{ id: 'sidebar', label: t('sidebar.toggle'), icon: 'sidebar', hint: 'Ctrl+B', run: () => app.toggleSidebar() } as Entry]),
      ...(['planner', 'calendar', 'boards', 'habits', 'notes', 'stats', 'endday'] as const).map((view): Entry => ({ id: view, label: t(view), icon: view, run: () => app.go({ view }) })),
      { id: 'focus', label: t('focus'), icon: 'focus', run: () => app.go({ view: 'focus' }) },
      { id: 'settings', label: t('settings'), icon: 'settings', run: () => app.go({ view: 'settings' }) },
      { id: 'connect', label: t(onPhone ? 'connect.computer' : 'connect'), icon: onPhone ? 'computer' : 'connect', run: () => app.go({ view: 'connect' }) },
    ];
    if (app.timer.running) all.splice(1, 0, { id: 'stop', label: t('task.stop'), icon: 'pause', run: () => app.toggleTimer(app.timer.task_id!) });
    const q = text.trim().toLowerCase();
    return q ? all.filter((c) => c.label.toLowerCase().includes(q)) : all;
  });
  const tasks = $derived(
    found.map((x): Entry => ({
      id: x.id,
      label: x.title,
      icon: x.done ? 'check' : x.due ? (x.due.startsWith(app.today.day) ? 'today' : 'event') : x.project_id ? 'project' : 'inbox',
      done: x.done,
      hint: x.due && !x.done ? when(x.due, app.today.day) : x.project,
      run: () => app.show(x),
    })),
  );
  const add = $derived.by((): Entry[] =>
    text.trim()
      ? [{ id: 'new', label: t('palette.addTask', { text: text.trim() }), icon: 'plus', run: () => app.run('add_tasks', { tasks: [{ text: text.trim() }], defaults: { due: 'today' } }) }]
      : [],
  );
  const entries = $derived([...tasks, ...commands, ...add]);

  function run(entry?: Entry) {
    if (!entry) return;
    app.palette = false;
    entry.run();
  }
  function keys(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      at = (at + (e.key === 'ArrowDown' ? 1 : -1) + entries.length) % Math.max(entries.length, 1);
      const mark = () => box.querySelector<HTMLElement>('.here');
      const from = mark()?.getBoundingClientRect();
      void tick().then(() => {
        const here = mark();
        if (here && from) glide(here, from);
        here?.parentElement?.scrollIntoView({ block: 'nearest' });
      });
    } else if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      run(entries[at]);
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={box} {@attach sheet(() => (app.palette = false))} aria-label={t('search')} onclose={() => (app.palette = false)} onclick={(e) => e.target === box && (app.palette = false)} onkeydown={keys}>
  <div class="field">
    <Icon name="search" />
    <!-- svelte-ignore a11y_autofocus -->
    <input autofocus dir={text ? 'auto' : undefined} bind:value={text} oninput={search} placeholder={t('palette.placeholder')} aria-label={t('palette.placeholder')} role="combobox" aria-expanded="true" aria-controls="palette-list" />
  </div>
  <ul id="palette-list" role="listbox">
    {#each entries as entry, i (entry.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li role="option" aria-selected={i === at} onpointermove={() => (at = i)} onclick={() => run(entry)}>
        {#if i === at && !onPhone}<i class="here"></i>{/if}
        <Icon name={entry.icon} />
        <span class={['cut own-dir', { done: entry.done }]}>{entry.label}</span>
        {#if entry.hint && !(onPhone && commands.includes(entry) && KEYS.test(entry.hint))}<span class="hint own-dir">{entry.hint}</span>{/if}
      </li>
    {:else}
      <li class="none">{t('palette.empty')}</li>
    {/each}
  </ul>
</dialog>

<style>
  dialog {
    width: min(560px, calc(100vw - 32px));
    overflow: hidden;
  }
  .field {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: auto;
    padding: 0 20px;
    color: var(--text-2);
    background: none;
    border: 0;
    border-bottom: 1px solid var(--divider);
    border-radius: 0;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 56px;
    border: 0;
    outline: none;
    background: none;
    padding: 0;
    font-size: var(--size-3);
    color: var(--text);
  }
  ul {
    max-height: 52vh;
    overflow-y: auto;
    padding: var(--space-2);
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    position: relative;
    isolation: isolate;
    height: 40px;
    padding: 0 var(--space-3);
  }
  /* Glides along with the arrow keys. */
  .here {
    position: absolute;
    z-index: -1;
    inset: 0;
    border-radius: var(--radius-m);
    background: var(--selected);
  }
  li:active .here {
    background: var(--pressed);
  }
  li :global(svg) {
    color: var(--text-2);
  }
  .done {
    opacity: 0.5;
    text-decoration: line-through;
  }
  .hint {
    margin-inline-start: auto;
    flex: none;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .none {
    color: var(--text-2);
  }
  :global([data-phone]) {
    /* What is typed must not move with what is found. */
    dialog {
      height: var(--sheet-high);
    }
    ul {
      max-height: none;
    }
    li {
      height: 48px;
    }
    li:active {
      border-radius: var(--radius-m);
      background: var(--pressed);
    }
  }
</style>
