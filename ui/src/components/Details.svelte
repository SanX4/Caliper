<script lang="ts">
  import { tick } from 'svelte';
  import { app } from '../lib/app.svelte';
  import type { Priority } from '../lib/api';
  import { flow } from '../lib/flow.svelte';
  import { duration, languageList, num, readDuration, t, tn, when, type Key } from '../lib/i18n.svelte';
  import Check from './Check.svelte';
  import DatePicker from './DatePicker.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import Markdown from './Markdown.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import PlayPause from './PlayPause.svelte';
  import RepeatEdit from './RepeatEdit.svelte';

  const task = $derived(app.details!);
  const active = $derived(app.timer.task_id === task.id);
  const spent = $derived(Math.floor(active ? app.elapsed / 60000 : (task.spent_min ?? 0)));
  const done = $derived(app.ticking.has(task.id) ? !task.done : !!task.done);

  // Drafts belong to one task. While one is being edited, news from the
  // database must not overwrite it.
  let title = $state('');
  let notes = $state('');
  let editing = $state<'title' | 'notes' | null>(null);
  let sub = $state('');
  let repeating = $state(false);
  let tag = $state('');
  let badEstimate = $state(false);

  let body = $state<HTMLElement>();
  flow(
    () => body,
    '.items, .items > *, li, .tag',
    () => void [task, notes, editing, badEstimate],
  );

  $effect(() => {
    if (editing !== 'title') title = task.title;
  });
  $effect(() => {
    if (editing !== 'notes') notes = task.notes;
  });

  function saveTitle() {
    editing = null;
    const next = title.trim();
    if (next && next !== task.title) void app.update(task.id, { title: next });
    else title = task.title;
  }
  async function writeNotes() {
    editing = 'notes';
    await tick();
    document.getElementById('notes')?.focus();
  }
  function saveNotes() {
    editing = null;
    if (notes !== task.notes) void app.update(task.id, { notes });
  }
  function saveEstimate(e: Event & { currentTarget: HTMLInputElement }) {
    const input = e.currentTarget;
    const minutes = readDuration(input.value);
    badEstimate = minutes === undefined;
    if (badEstimate) return;
    if (minutes !== (task.estimate_min ?? null)) void app.update(task.id, { estimate_min: minutes });
    input.value = minutes ? duration(minutes) : '';
  }
  async function addSub() {
    const text = sub.trim();
    if (!text) return;
    sub = '';
    if (!(await app.update(task.id, { subtasks: [{ text }] }))) sub = text;
  }

  const LEVELS: [Priority | null, IconName, string?][] = [
    [null, 'none'],
    ['low', 'low', 'var(--primary)'],
    ['medium', 'medium', 'var(--warning)'],
    ['high', 'high', 'var(--danger)'],
  ];
  const level = $derived(LEVELS.find(([p]) => p === task.priority));
  const priorities = $derived.by((): MenuItem[] =>
    LEVELS.map(([p, icon, color]) => ({
      label: p ? t(`priority.${p}` as Key) : t('task.none'),
      icon,
      color,
      checked: (task.priority ?? null) === p,
      run: () => app.update(task.id, { priority: p }),
    })),
  );
  const projects = $derived.by((): MenuItem[] => [
    { label: t('inbox'), icon: 'inbox', color: 'var(--inbox)', checked: !task.project_id, run: () => app.update(task.id, { project: null }) },
    ...app.lists.projects
      .filter((p) => !p.archived)
      .map((p) => ({ label: p.title, icon: 'project' as const, color: app.colorOf(p.id), checked: p.id === task.project_id, run: () => void app.update(task.id, { project: p.id }) })),
  ]);
  const REMIND = [null, 0, 5, 10, 30, 60, 1440];
  const remindText = (m?: number | null) => (m == null ? t('remind.none') : m === 0 ? t('remind.atTime') : m === 1440 ? t('remind.dayBefore') : t('remind.before', { time: duration(m) }));
  const reminders = $derived.by((): MenuItem[] =>
    REMIND.map((m) => ({ label: remindText(m), checked: (task.remind_min ?? null) === m, run: () => app.update(task.id, { remind_min: m }) })),
  );

  type Cycle = 'daily' | 'weekly' | 'monthly' | 'yearly';
  /** Where the week starts on Saturday, Thursday and Friday are free. */
  const workdays = $derived(app.settings.week_start === 6 ? ['sat', 'sun', 'mon', 'tue', 'wed'] : ['mon', 'tue', 'wed', 'thu', 'fri']);
  const onWorkdays = $derived(task.repeat?.cycle === 'weekly' && task.repeat.weekdays?.length === 5 && workdays.every((d) => task.repeat!.weekdays!.includes(d)));
  const repeatText = $derived.by(() => {
    const r = task.repeat;
    if (!r) return '';
    if (onWorkdays && r.every === 1) return t('repeat.workdays');
    const text = tn(`cycle.${r.cycle}`, r.every);
    const on =
      r.cycle === 'weekly' && r.weekdays?.length
        ? languageList(r.weekdays)
        : r.cycle !== 'monthly'
          ? ''
          : r.month_last_day
            ? t('repeat.lastDay')
            : r.month_week && r.month_weekday
              ? t('repeat.nthDay', { nth: t(`nth.${r.month_week}` as Key), weekday: languageList([r.month_weekday]) })
              : '';
    return on ? `${text} (${on})` : text;
  });
  const repeats = $derived.by((): MenuItem[] => [
    { label: t('task.none'), checked: !task.repeat, run: () => app.update(task.id, { repeat: null }) },
    { label: tn('cycle.daily', 1), checked: task.repeat?.cycle === 'daily' && task.repeat.every === 1, run: () => app.update(task.id, { repeat: { cycle: 'daily', every: 1 } }) },
    { label: t('repeat.workdays'), checked: onWorkdays, run: () => app.update(task.id, { repeat: { cycle: 'weekly', every: 1, weekdays: workdays } }) },
    ...(['weekly', 'monthly', 'yearly'] as Cycle[]).map((cycle) => ({
      label: tn(`cycle.${cycle}`, 1),
      checked: task.repeat?.cycle === cycle && task.repeat.every === 1 && !onWorkdays,
      run: () => app.update(task.id, { repeat: { cycle, every: 1 } }),
    })),
    'line',
    ...(task.repeat ? [{ label: t(task.repeat.paused ? 'repeat.goOn' : 'repeat.pause'), icon: task.repeat.paused ? ('play' as const) : ('pause' as const), run: () => app.update(task.id, { repeat: { paused: !task.repeat!.paused } }) }] : []),
    { label: t('repeat.custom'), icon: 'settings', run: () => (repeating = true) },
  ]);

  let link = $state('');
  async function addLink() {
    const path = link.trim().replace(/^"(.*)"$/, '$1');
    if (!path) return;
    link = '';
    if (!(await app.update(task.id, { attachments: [...task.attachments, { path }] }))) link = path;
  }
  const free = $derived(
    app.lists.tags.filter((g) => !task.tag_ids?.includes(g.id) && g.title.toLowerCase().includes(tag.trim().toLowerCase())),
  );
  const addTag = (name: string) => {
    tag = '';
    if (name.trim()) void app.update(task.id, { add_tags: [name.trim()] });
  };
  const blurOnEnter = (e: KeyboardEvent & { currentTarget: HTMLElement }) => {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      e.currentTarget.blur();
    }
  };
</script>

{#snippet date(key: 'due' | 'deadline', icon: IconName)}
  <Menu label={t(`task.${key}`)} class={`item ${key}`} end>
    <Icon name={icon} />
    {#if task[key]}
      <span class={{ late: !task.done && task[key].slice(0, 10) < app.today.day }}>{when(task[key], app.today.day)}</span>
    {:else}<span class="unset">{t(`task.${key}`)}</span>{/if}
    {#snippet content(close)}
      <DatePicker
        value={task[key]}
        onpick={(v) => {
          close();
          void app.update(task.id, { [key]: v });
        }}
      />
    {/snippet}
  </Menu>
{/snippet}

<div class="top">
  <button type="button" class={['icon-button', { active }]} aria-label={t(active ? 'task.stop' : 'task.start')} title={t(active ? 'task.stop' : 'task.start')} onclick={() => app.toggleTimer(task.id)}
    ><PlayPause playing={active} /></button
  >
  <span class="space"></span>
  <button type="button" class="icon-button" aria-label={t('task.delete')} title={t('task.delete')} onclick={() => app.remove([task.id])}><Icon name="trash" /></button>
  <button type="button" class="icon-button" aria-label={t('task.close')} title={`${t('task.close')} (Esc)`} onclick={() => app.close()}><Icon name="close" /></button>
</div>

<div class="body" bind:this={body}>
  <div class="title">
    <Check {done} running={active} onchange={(d) => app.setDone([task], d)} />
    <textarea
      rows="1"
      dir="auto"
      bind:value={title}
      aria-label={t('task.title')}
      onfocus={() => (editing = 'title')}
      onblur={saveTitle}
      onkeydown={blurOnEnter}
    ></textarea>
  </div>

  <!-- svelte-ignore a11y_label_has_associated_control -->
  <svelte:element this={editing === 'notes' || !notes.trim() ? 'label' : 'div'} class="notes">
    <Icon name="note" />
    {#if editing !== 'notes' && notes.trim()}
      <Markdown text={notes} label={t('task.notes')} onwrite={writeNotes} onchange={(text) => app.update(task.id, { notes: text })} />
    {:else}<textarea
      id="notes"
      rows="1"
      dir={notes ? 'auto' : undefined}
      bind:value={notes}
      placeholder={t('task.notes')}
      aria-label={t('task.notes')}
      onfocus={() => (editing = 'notes')}
      onblur={saveNotes}
    ></textarea>{/if}
  </svelte:element>

  <div class="items">
    {#if task.parent_id}
      <button type="button" class="item parent" title={t('task.open')} onclick={() => app.open(task.parent_id!)}>
        <Icon name="subtasks" /><span class="cut own-dir">{task.parent}</span>
      </button>
    {:else}
      <Menu items={projects} label={t('task.project')} class="item" end>
        <span style:color={app.colorOf(task.project_id)}><Icon name={task.project_id ? 'project' : 'inbox'} /></span>
        <span class="cut own-dir">{task.project ?? t('inbox')}</span>
      </Menu>
    {/if}
    <Menu items={priorities} label={t('task.priority')} class="item" end>
      <span style:color={level?.[2] ?? 'var(--text-2)'}><Icon name={level?.[1] ?? 'urgent'} /></span>
      <span class={{ unset: !task.priority }}>{task.priority ? t(`priority.${task.priority}` as Key) : t('task.priority')}</span>
    </Menu>
    <div class="tags">
      <Menu label={t('task.addTag')} class="item" end onopen={() => (tag = '')}>
        <Icon name="tag" />
        {#if !task.tags?.length}<span class="unset">{t('task.tags')}</span>{/if}
        {#snippet content(close)}
          <form
            onsubmit={(e) => {
              e.preventDefault();
              close();
              addTag(tag);
            }}
          >
            <input class="field" dir={tag ? 'auto' : undefined} bind:value={tag} placeholder={t('task.addTag')} aria-label={t('task.addTag')} />
          </form>
          {#each free.slice(0, 8) as g (g.id)}
            <button
              type="button"
              class="choice"
              onclick={() => {
                close();
                addTag(g.id);
              }}><span style:color={g.color ?? 'var(--tag)'}><Icon name="tag" size={18} /></span><span class="cut own-dir">{g.title}</span></button
            >
          {/each}
        {/snippet}
      </Menu>
      {#if task.tags?.length}
        <div class="list">
          {#each task.tags as name, i (name)}
            <button type="button" class="tag press" title={t('task.removeTag')} aria-label={`${t('task.removeTag')}: ${name}`} onclick={() => app.update(task.id, { remove_tags: [task.tag_ids![i]] })}
              ><span class="cut own-dir">{name}</span><Icon name="close" size={14} /></button
            >
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="items">
    {@render date('due', 'event')}
    {#if task.due && task.due.length > 10}
      <Menu items={reminders} label={t('remind')} class="item remind" end>
        <Icon name="remind" /><span class={{ unset: task.remind_min === undefined }}>{remindText(task.remind_min)}</span>
      </Menu>
    {/if}
    {#if !task.parent_id}
      <Menu items={repeats} label={t('task.repeats')} class="item repeat" end>
        <Icon name={task.repeat?.paused ? 'pause' : 'repeat'} /><span class={{ unset: !task.repeat || task.repeat.paused }}>{task.repeat?.paused ? t('repeat.pausedText', { repeat: repeatText }) : repeatText || t('task.repeats')}</span>
      </Menu>
    {/if}
    {@render date('deadline', 'flag')}
    <label class="item">
      <Icon name="estimate" />
      {#if spent || active}<span class="spent" title={t('task.spent')}>{duration(spent)} /</span>{/if}
      <input
        id="estimate"
        value={task.estimate_min ? duration(task.estimate_min) : ''}
        placeholder={t('task.estimate')}
        aria-label={t('task.estimate')}
        title={t('minutes.hint')}
        aria-invalid={badEstimate}
        onchange={saveEstimate}
        onkeydown={blurOnEnter}
        readonly={!!task.subtasks?.some((s) => s.estimate_min)}
      />
    </label>
    {#if badEstimate}<p class="bad">{t('minutes.hint')}</p>{/if}
  </div>

  <div class="items">
    {#each task.attachments as a, i (i)}
      <div class="item link">
        <Icon name="file" />
        <button type="button" class="cut own-dir" title={a.path} onclick={() => app.run('open_path', { path: a.path })}>{a.title}</button>
        <button type="button" class="icon-button" aria-label={t('task.delete')} title={t('task.delete')} onclick={() => app.update(task.id, { attachments: task.attachments.filter((_, n) => n !== i) })}><Icon name="close" size={18} /></button>
      </div>
    {/each}
    <label class="item new-link">
      <Icon name="link" />
      <input dir={link ? 'auto' : undefined} bind:value={link} placeholder={t('task.addLink')} aria-label={t('task.addLink')} spellcheck="false" onkeydown={(e) => e.key === 'Enter' && !e.isComposing && addLink()} onblur={addLink} />
    </label>
  </div>

  {#if !task.parent_id}
    <div class="items">
      {#if task.subtasks?.length}
        <h3>{t('task.subtasks')} <small>{num(`${task.subtasks.filter((s) => s.done).length}/${task.subtasks.length}`)}</small></h3>
        <ul>
          {#each task.subtasks as s (s.id)}
            <li>
              <Check small done={app.ticking.has(s.id) ? !s.done : !!s.done} onchange={(d) => app.setDone([s], d)} />
              <button type="button" class={['own-dir', { done: s.done }]} title={t('task.open')} onclick={() => app.open(s.id)}>{s.title}</button>
              <button type="button" class="icon-button" aria-label={t('task.delete')} title={t('task.delete')} onclick={() => app.remove([s.id])}><Icon name="close" size={18} /></button>
            </li>
          {/each}
        </ul>
      {/if}
      <label class="item new-sub">
        <Icon name="plus" />
        <input dir={sub ? 'auto' : undefined} bind:value={sub} placeholder={t('task.addSubtask')} aria-label={t('task.addSubtask')} onkeydown={(e) => e.key === 'Enter' && !e.isComposing && addSub()} onblur={addSub} />
      </label>
    </div>
  {/if}
</div>

{#if repeating}{#key task.id}<RepeatEdit {task} onclose={() => (repeating = false)} />{/key}{/if}

<style>
  .top {
    flex: none;
    display: flex;
    align-items: center;
    height: 52px;
    padding: 0 var(--bleed);
  }
  .space {
    flex: 1;
  }
  .active {
    color: var(--running);
  }
  /* The same two edges as in the list. All that stands in a box, or gets a
     background, reaches out over them. */
  .body {
    flex: 1;
    overflow-y: auto;
    padding: 0 var(--bleed) var(--space-6);
  }
  textarea,
  .item input {
    display: block;
    width: 100%;
    min-width: 0;
    padding: 0;
    resize: none;
    border: 0;
    outline: none;
    background: none;
    field-sizing: content;
  }
  .title {
    display: flex;
    align-items: flex-start;
    margin-bottom: var(--space-3);
    padding-inline: var(--bleed);
  }
  .title > :global(.check) {
    margin-inline: -10px calc(var(--space-3) - 10px);
  }
  .title textarea {
    padding: calc((40px - var(--high-3)) / 2) 0;
    text-align: -webkit-match-parent;
    font-size: var(--size-3);
    font-weight: 600;
    line-height: var(--high-3);
    box-shadow: 0 1px 0 transparent;
    transition: box-shadow var(--smooth) var(--ease);
  }
  .title textarea:focus {
    box-shadow: 0 1px 0 var(--brand);
  }
  .notes {
    display: flex;
    gap: var(--space-3);
    min-height: 44px;
    margin: 0 0 var(--space-2);
    padding: calc((42px - var(--high-2)) / 2) calc(var(--bleed) - 1px);
    border: 1px solid var(--divider);
    border-radius: var(--radius);
    color: var(--text-2);
  }
  .notes textarea {
    min-height: var(--high-2);
    max-height: 40vh;
    color: var(--text);
  }
  .notes {
    transition:
      background-color var(--smooth) var(--ease),
      border-color var(--smooth) var(--ease);
  }
  .notes:hover {
    background: var(--hover);
  }
  .notes:focus-within {
    background: none;
    border-color: var(--brand);
  }
  .items {
    padding: var(--space-1) 0;
    border-top: 1px solid var(--divider);
  }
  .notes + .items {
    border-top: 0;
  }
  /* Not those of the menus in it. */
  .items :global(.item:not([role])) {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: 40px;
    padding: 0 var(--bleed);
    border-radius: var(--radius);
    transition:
      background-color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .items :global(button.item:not([role]):active) {
    scale: 0.985;
    transition: scale var(--quick) var(--ease);
  }
  .items :global(.item:not([role]) > svg) {
    color: var(--text-2);
  }
  .items :global(.item:not(.still, [role]):hover),
  .items :global(.item[aria-expanded='true']) {
    background: var(--hover);
  }
  label.item:focus-within {
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--brand);
  }
  .item:has([aria-invalid='true']) {
    box-shadow: inset 0 0 0 1px var(--danger);
  }
  .spent {
    flex: none;
    margin-inline-end: calc(-1 * var(--space-2));
  }
  .bad {
    padding: var(--space-1) var(--bleed);
    padding-inline-start: calc(var(--bleed) + var(--indent));
    font-size: var(--size-1);
    color: var(--danger-text);
  }
  .unset {
    color: var(--text-2);
  }
  .late {
    color: var(--danger-text);
  }
  .tags {
    position: relative;
  }
  .list {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    min-height: 40px;
    margin-top: -40px;
    margin-inline: calc(var(--bleed) + var(--indent)) var(--bleed);
    padding-block: 6px;
    pointer-events: none;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    height: 28px;
    padding: 0 10px;
    border-radius: var(--radius-l);
    background: var(--selected);
    font-size: var(--size-1);
    pointer-events: auto;
  }
  .tag :global(svg) {
    color: var(--text-2);
  }
  .tag:hover :global(svg) {
    color: var(--danger-text);
  }
  form {
    padding: var(--space-1) var(--space-4) var(--space-2);
    width: 280px;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: calc(100% - 2 * var(--space-2));
    height: var(--control);
    margin-inline: var(--space-2);
    padding: 0 var(--space-2);
    border-radius: var(--radius-m);
    transition: scale var(--time-press) var(--spring-press);
  }
  .choice:active {
    scale: 0.98;
    transition: scale var(--quick) var(--ease);
  }
  .choice:hover,
  .choice:focus-visible {
    background: var(--hover);
    outline: none;
  }
  h3 {
    padding: var(--space-2) var(--bleed) var(--space-1);
    padding-inline-start: calc(var(--bleed) + var(--indent));
    font-size: var(--size-1);
    font-weight: 600;
    line-height: var(--high-1);
    color: var(--text-2);
  }
  h3 small {
    margin-inline-start: var(--space-2);
    font-size: inherit;
    font-weight: 400;
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 36px;
    padding-inline: 2px;
    border-radius: var(--radius);
  }
  li:hover {
    background: var(--hover);
  }
  li > .own-dir {
    flex: 1;
    min-width: 0;
    align-self: stretch;
    overflow-wrap: anywhere;
  }
  li .done {
    opacity: 0.45;
    text-decoration: line-through;
  }
  .link button:first-of-type {
    flex: 1;
    min-width: 0;
    line-height: 40px;
  }
  li .icon-button,
  .link .icon-button {
    width: 28px;
    height: 28px;
    opacity: 0;
    transition:
      opacity var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  li:hover .icon-button,
  li:focus-within .icon-button,
  .link:hover .icon-button,
  .link:focus-within .icon-button {
    opacity: 1;
  }
  /* Nothing hovers over them on a phone, and a finger needs the room. */
  :global([data-phone]) {
    .top {
      padding-inline: var(--space-2);
    }
    .body {
      padding-inline: var(--space-2);
      overscroll-behavior: contain;
    }
    li,
    .items :global(.item:not([role])) {
      min-height: 48px;
    }
    li .icon-button,
    .link .icon-button {
      width: 44px;
      height: 44px;
      opacity: 0.7;
    }
    form {
      width: auto;
    }
  }
</style>
