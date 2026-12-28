<script lang="ts">
  // A bar over the page for writing new tasks, one after the other. What the
  // text says shows in the chips; what is chosen there wins over the text.
  import { tick } from 'svelte';
  import { rpc, type Item, type Priority, type Span } from '../lib/api';
  import { flow } from '../lib/flow.svelte';
  import { addDays, duration, locale, t, tn, when, type Key } from '../lib/i18n.svelte';
  import { app, type AddBase } from '../lib/app.svelte';
  import { invoke, onPhone } from '../lib/host';
  import { sheet } from '../lib/layers.svelte';
  import DatePicker from './DatePicker.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';

  type Moment = { date: string; time?: string };
  type Cycle = 'daily' | 'weekly' | 'monthly' | 'yearly';
  type Parsed = {
    due?: Moment;
    deadline?: Moment;
    estimate_ms?: number;
    priority?: number;
    project_id?: string;
    repeat?: { cycle: Cycle; every: number };
    spans: Span[];
  };
  /** Set in the chips. Null means none; absent means as the text says. */
  type Own = { due?: string | null; deadline?: string | null; project?: string | null; priority?: Priority | null; estimate_min?: number | null; repeat?: { cycle: Cycle; every: number } | null };

  let box: HTMLDialogElement;
  let input: HTMLInputElement;
  let mirror: HTMLDivElement;
  /** What was being written when the app was left, and whether it was still
      open. Good for once, or a task could be added twice. */
  const draft: { text?: string; own?: Own; open?: boolean } = onPhone ? JSON.parse(localStorage.getItem('draft') ?? '{}') : {};
  localStorage.removeItem('draft');
  if (draft.open) app.adding = true;
  let text = $state(draft.text ?? '');
  let parsed = $state.raw<Parsed | null>(null);
  let focused = $state(false);
  let caret = $state(0);
  let choice = $state(0);
  let dismissed = $state(false);

  let own = $state.raw<Own>(draft.own ?? {});
  let bar = $state<HTMLElement>();

  $effect(() => {
    if (app.adding) {
      if (!box.open) box.showModal();
      input.focus();
      // Without a touch in the page itself, as from the widget, the web view
      // would leave the keyboard away.
      if (onPhone) void invoke('type');
    } else if (box.open) box.close();
  });

  $effect(() => {
    if (app.shared === null) return;
    text = app.shared;
    own = {};
    app.shared = null;
    void tick().then(changed);
  });

  $effect(() => {
    if (!onPhone) return;
    if (text) void changed();
    const leave = () => document.hidden && localStorage.setItem('draft', JSON.stringify({ text, own, open: app.adding && !!text.trim() }));
    document.addEventListener('visibilitychange', leave);
    return () => document.removeEventListener('visibilitychange', leave);
  });

  let asked = 0;
  async function changed() {
    caret = input.selectionStart ?? text.length;
    choice = 0;
    dismissed = false;
    const mine = ++asked;
    const answer = /[#+@!%\d\u06f0-\u06f9]|p\d/i.test(text) ? await rpc<Parsed>('parse_quick_add', { text }).catch(() => null) : null;
    if (mine === asked) parsed = answer;
  }

  /** The text cut at the recognized words, for drawing marks behind them. */
  const marked = $derived.by(() => {
    const out: { text: string; mark: boolean }[] = [];
    let at = 0;
    for (const s of [...(parsed?.spans ?? [])].sort((a, b) => a.start - b.start)) {
      if (s.start < at || s.end > text.length) continue;
      out.push({ text: text.slice(at, s.start), mark: false }, { text: text.slice(s.start, s.end), mark: true });
      at = s.end;
    }
    return [...out, { text: text.slice(at), mark: false }];
  });
  const written = (m?: Moment) => m && m.date + (m.time ? 'T' + m.time.slice(0, 5) : '');
  const of = <T,>(mine: T | null | undefined, said: T | undefined) => (mine === undefined ? said : (mine ?? undefined));
  /** New tasks belong to the screen they are written on. */
  const base = $derived.by((): AddBase => {
    if (app.addBase) return app.addBase;
    const r = app.route;
    if (r.view === 'project') return { project: r.id };
    if (r.view === 'tag') return { add_tags: [r.id] };
    if (r.view === 'inbox') return {};
    if (r.view === 'boards' || r.view === 'notes') return {};
    return { due: r.view === 'upcoming' ? addDays(app.today.day, 1) : app.today.day };
  });
  const due = $derived(of(own.due, written(parsed?.due) ?? base.due));
  const deadline = $derived(of(own.deadline, written(parsed?.deadline)));
  const project = $derived(of(own.project, parsed?.project_id ?? base.project));
  const priority = $derived(of(own.priority, ([undefined, 'low', 'medium', 'high'] as const)[parsed?.priority ?? 0]));
  const estimate = $derived(of(own.estimate_min, parsed?.estimate_ms ? parsed.estimate_ms / 60000 : undefined));
  const repeat = $derived(of(own.repeat, parsed?.repeat ?? undefined));

  flow(() => bar, '.chip', () => (void [due, deadline, project, priority, estimate, repeat], locale.language), 0);

  const set = (more: Own) => (own = { ...own, ...more });
  const projects = $derived.by((): MenuItem[] => [
    { label: t('inbox'), icon: 'inbox', color: 'var(--inbox)', checked: !project, run: () => set({ project: null }) },
    ...app.lists.projects
      .filter((p) => !p.archived)
      .map((p) => ({ label: p.title, icon: 'project' as const, color: app.colorOf(p.id), checked: p.id === project, run: () => void set({ project: p.id }) })),
  ]);
  const priorities = $derived.by((): MenuItem[] =>
    (
      [
        [null, 'none'],
        ['low', 'low', 'var(--primary)'],
        ['medium', 'medium', 'var(--warning)'],
        ['high', 'high', 'var(--danger)'],
      ] as [Priority | null, IconName, string?][]
    ).map(([p, icon, color]) => ({ label: t(p ? (`priority.${p}` as Key) : 'task.none'), icon, color, checked: (priority ?? null) === p, run: () => set({ priority: p }) })),
  );
  const estimates = $derived.by((): MenuItem[] =>
    [null, 15, 30, 45, 60, 90, 120, 240].map((m) => ({ label: m ? duration(m) : t('task.none'), checked: (estimate ?? null) === m, run: () => set({ estimate_min: m }) })),
  );
  const repeats = $derived.by((): MenuItem[] =>
    ([null, 'daily', 'weekly', 'monthly', 'yearly'] as (Cycle | null)[]).map((c) => ({
      label: c ? tn(`cycle.${c}`, 1) : t('task.none'),
      checked: (repeat?.cycle ?? null) === c,
      run: () => set({ repeat: c && { cycle: c, every: 1 } }),
    })),
  );

  /** The "#wo" or "+Web" being typed. */
  const word = $derived(/(?:^|\s)([#+])([^\s#+@]*)$/u.exec(text.slice(0, caret)));
  const matches = $derived.by((): Item[] => {
    if (!word || !focused || dismissed) return [];
    const list = word[1] === '#' ? app.lists.tags : app.lists.projects.filter((p) => !p.archived);
    const typed = word[2].toLowerCase();
    const found = list.filter((i) => i.title.toLowerCase().includes(typed));
    return found.length === 1 && found[0].title.toLowerCase() === typed ? [] : found.slice(0, 6);
  });

  function complete(item: Item) {
    if (!word) return;
    const start = caret - word[2].length;
    text = `${text.slice(0, start)}${item.title} ${text.slice(caret)}`;
    const at = start + item.title.length + 1;
    requestAnimationFrame(() => {
      input.setSelectionRange(at, at);
      void changed();
    });
  }

  async function add() {
    const line = text.trim();
    if (!line) return;
    const chosen = own;
    text = '';
    parsed = null;
    own = {};
    asked++;
    input.focus();
    const reply = await app.run<{ tasks: { id: string }[] }>('add_tasks', {
      tasks: [{ text: line, ...chosen }],
      defaults: base,
    });
    // They belonged to this one alone.
    if (reply && app.addBase?.notes) app.addBase = {};
    // Nothing typed may get lost.
    if (!reply && !text) {
      text = line;
      own = chosen;
    }
  }

  function keys(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.isComposing) return;
    if (matches.length) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        choice = (choice + (e.key === 'ArrowDown' ? 1 : -1) + matches.length) % matches.length;
        return;
      }
      if (e.key === 'Tab' || e.key === 'Enter') {
        e.preventDefault();
        return complete(matches[choice]);
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        return void (dismissed = true);
      }
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      void add();
    }
  }
</script>

{#snippet date(key: 'due' | 'deadline', icon: IconName, value: string | undefined)}
  <Menu label={t(`task.${key}`)} class={value ? 'chip press set' : 'chip press'}>
    <Icon name={icon} size={18} />{value ? when(value, app.today.day) : t(`task.${key}`)}
    {#snippet content(close)}
      <DatePicker
        {value}
        onpick={(v) => {
          close();
          set({ [key]: v });
        }}
      />
    {/snippet}
  </Menu>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={box}
  {@attach sheet(() => (app.adding = false))}
  aria-label={t('add.label')}
  onclose={() => ((app.adding = false), (app.addBase = null))}
  onclick={(e) => e.target === box && (app.adding = false)}
  onkeydown={(e) => e.stopPropagation()}
>
  <div class="add">
    <div class="line">
      <div class="entry">
        <div class="mirror" bind:this={mirror} dir={text ? 'auto' : undefined} aria-hidden="true">{#each marked as m, i (i)}{#if m.mark}<mark>{m.text}</mark>{:else}{m.text}{/if}{/each}</div>
        <input
          bind:this={input}
          bind:value={text}
          dir={text ? 'auto' : undefined}
          placeholder={t('add.placeholder')}
          aria-label={t('add.label')}
          role="combobox"
          aria-expanded={matches.length > 0}
          aria-controls="add-matches"
          autocomplete="off"
          enterkeyhint="send"
          spellcheck="false"
          oninput={changed}
          onkeydown={keys}
          onkeyup={() => (caret = input.selectionStart ?? 0)}
          onscroll={() => (mirror.scrollLeft = input.scrollLeft)}
          onfocus={() => (focused = true)}
          onblur={() => (focused = false)}
        />
      </div>
      <button type="button" class="send press" disabled={!text.trim()} aria-label={t('add.button')} title={`${t('add.button')} (Enter)`} onpointerdown={(e) => e.preventDefault()} onclick={add}><Icon name="send" /></button>
    </div>

    <div class="chips" bind:this={bar}>
      <Menu items={projects} label={t('task.project')} class="chip press set">
        <span style:color={app.colorOf(project)}><Icon name={project ? 'project' : 'inbox'} size={18} /></span>
        <span class="cut own-dir">{app.lists.projects.find((p) => p.id === project)?.title ?? t('inbox')}</span>
      </Menu>
      {@render date('due', 'today', due)}
      {@render date('deadline', 'flag', deadline)}
      <Menu items={priorities} label={t('task.priority')} class={priority ? 'chip press set' : 'chip press'}><Icon name="urgent" size={18} />{t(priority ? (`priority.${priority}` as Key) : 'task.priority')}</Menu>
      <Menu items={estimates} label={t('task.estimate')} class={estimate ? 'chip press set' : 'chip press'}><Icon name="estimate" size={18} />{estimate ? duration(estimate) : t('task.estimate')}</Menu>
      <Menu items={repeats} label={t('task.repeats')} class={repeat ? 'chip press set' : 'chip press'}><Icon name="repeat" size={18} />{repeat ? tn(`cycle.${repeat.cycle}`, repeat.every) : t('task.repeats')}</Menu>
    </div>

    {#if app.addBase?.notes}
      <p class="notes"><Icon name="note" size={18} /><span class="cut own-dir">{app.addBase.notes}</span></p>
    {/if}

    {#if matches.length}
      <ul class="matches" id="add-matches" role="listbox">
        {#each matches as item, i (item.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li role="option" aria-selected={i === choice} onpointerdown={(e) => e.preventDefault()} onclick={() => complete(item)}>
            <span style:color={word?.[1] === '#' ? (item.color ?? 'var(--tag)') : app.colorOf(item.id)}><Icon name={word?.[1] === '#' ? 'tag' : 'project'} size={18} /></span>
            <span class="own-dir cut">{item.title}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(720px, calc(100vw - 32px));
    overflow: visible;
  }
  .add {
    position: relative;
    padding: var(--space-2);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding-inline-start: var(--space-2);
  }
  .entry {
    position: relative;
    flex: 1;
    min-width: 0;
    height: 44px;
  }
  .mirror,
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    padding: 0;
    line-height: 44px;
    font-size: var(--size-3);
    white-space: pre;
    overflow: hidden;
  }
  .mirror {
    color: transparent;
  }
  mark {
    color: transparent;
    background: var(--mark);
    border-radius: var(--radius-s);
    padding-block: 3px;
  }
  input {
    background: none;
    border: 0;
    outline: none;
  }
  input:placeholder-shown {
    text-overflow: ellipsis;
  }
  .send {
    display: grid;
    place-items: center;
    --layer: var(--hover-strong);
    --give: 0.88;
    width: var(--control);
    height: var(--control);
    border-radius: var(--radius);
    background: var(--field);
    color: var(--on-primary);
  }
  /* Its color comes with the first letter. */
  .send::after {
    content: '';
    position: absolute;
    z-index: -2;
    inset: 0;
    border-radius: inherit;
    background: var(--primary);
    transition:
      opacity var(--smooth) var(--ease),
      scale var(--time-open) var(--spring-open);
  }
  .send:disabled {
    color: var(--text-2);
  }
  .send:disabled::after {
    opacity: 0;
    scale: 0.5;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    padding-top: var(--space-1);
  }
  .chips :global(.chip) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 200px;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-m);
    font-size: 13px;
    white-space: nowrap;
    color: var(--text-2);
  }
  .chips :global(.chip.set) {
    color: var(--text-strong);
  }
  .notes {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-2) var(--space-2) 0;
    color: var(--text-2);
    font-size: var(--size-1);
  }
  .matches {
    position: absolute;
    z-index: 5;
    inset-inline-start: var(--space-2);
    top: 54px;
    min-width: 240px;
    max-width: calc(100% - 16px);
    padding: var(--space-2);
    background: var(--floating);
    border-radius: var(--radius-l);
    box-shadow:
      0 0 0 1px var(--ring),
      var(--shadow-3);
    transform-origin: top;
    transition:
      opacity var(--quick) var(--ease),
      scale var(--time-open) var(--spring-open);
  }
  @starting-style {
    .matches {
      opacity: 0;
      scale: 0.94;
    }
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: var(--control);
    padding: 0 var(--space-2);
    border-radius: var(--radius-m);
  }
  li:hover,
  li[aria-selected='true'] {
    background: var(--selected);
  }
  /* Above the keyboard: the line, and what goes with it to be pushed along. */
  :global(:root[data-phone]) {
    dialog {
      overflow: visible;
    }
    /* Seen while the keyboard is still on its way. */
    dialog::after {
      content: '';
      position: absolute;
      top: 100%;
      inset-inline: 0;
      height: 50vh;
      background: inherit;
    }
    .add {
      padding: 0 var(--space-3) var(--space-3);
    }
    .chips {
      flex-wrap: nowrap;
      margin-inline: calc(-1 * var(--space-3));
      padding-inline: var(--space-3);
      overflow-x: auto;
    }
    .chips :global(.chip) {
      flex: none;
      height: 40px;
      padding: 0 14px;
      border-radius: 20px;
      background: var(--field);
      font-size: var(--size-1);
    }
    .send {
      border-radius: 50%;
    }
    .matches {
      position: static;
      max-width: none;
      max-height: 184px;
      margin-top: var(--space-2);
      overflow-y: auto;
      background: var(--field);
      box-shadow: none;
    }
    li {
      height: 44px;
    }
  }
</style>
