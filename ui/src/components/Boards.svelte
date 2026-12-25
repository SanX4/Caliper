<script module lang="ts">
  /** Stays when the screen is left. */
  const place = $state<{ id: string | null }>({ id: null });
</script>

<script lang="ts">
  import type { Board, Panel, Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import type { Drop } from '../lib/drag';
  import { flow } from '../lib/flow.svelte';
  import { locale, num, t } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import { turnPart } from '../lib/turnPage';
  import BoardEdit from './BoardEdit.svelte';
  import Card from './Card.svelte';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import Segments from './Segments.svelte';

  const list = live<{ boards: Board[] }>(() => ['manage_boards', {}]);
  const boards = $derived(list.value?.boards ?? []);
  const id = $derived(boards.some((b) => b.id === place.id) ? place.id : (boards[0]?.id ?? null));
  const board = live<Board>(() => (id ? ['get_view', { view: 'board', id }] : null));
  const shown = $derived(board.value?.id === id ? board.value : null);
  const cols = $derived(shown ? shown.cols || shown.panels.length : 1);

  let sheet = $state<HTMLElement>();
  flow(
    () => sheet,
    'section, .card, .new',
    () => {
      void shown;
      return [board.about, locale.language];
    },
  );
  const turn = (to: string) => {
    const at = (x: string | null) => boards.findIndex((b) => b.id === x);
    turnPart([sheet], () => (place.id = to), { x: at(to) > at(id) ? 32 : -32 });
  };

  let editing = $state.raw<Board | 'new' | null>(null);

  async function create(board: object) {
    const reply = await app.run<{ ids: string[] }>('manage_boards', { create: [board] });
    if (reply) place.id = reply.ids[0];
  }
  const kanban = () => {
    const doing = t('board.tag.doing');
    return create({
      title: free(t('board.kanban')),
      cols: 3,
      panels: [
        { title: t('board.todo'), without_tags: [doing] },
        { title: t('board.doing'), tags: [doing] },
        { title: t('board.done'), status: 'done' },
      ],
    });
  };
  const matrix = () => {
    const [important, urgent] = [t('board.tag.important'), t('board.tag.urgent')];
    return create({
      title: free(t('board.matrix')),
      cols: 2,
      panels: [
        { title: t('board.urgentImportant'), tags: [important, urgent], status: 'all' },
        { title: t('board.important'), tags: [important], without_tags: [urgent], status: 'all' },
        { title: t('board.urgent'), tags: [urgent], without_tags: [important], status: 'all' },
        { title: t('board.neither'), without_tags: [important, urgent], status: 'all' },
      ],
    });
  };
  /** Two boards cannot have the same name. */
  function free(title: string) {
    let name = title;
    for (let n = 2; boards.some((b) => b.title === name); n++) name = `${title} ${num(n)}`;
    return name;
  }
  const kinds = $derived.by((): MenuItem[] => [
    { label: t('board.kanban'), icon: 'boards', run: kanban },
    { label: t('board.matrix'), icon: 'urgent', run: matrix },
    'line',
    { label: t('board.own'), icon: 'edit', run: () => (editing = 'new') },
  ]);
  const actions = $derived.by((): MenuItem[] => [
    { label: t('edit'), icon: 'edit', run: () => (editing = shown) },
    'line',
    { label: t('task.delete'), icon: 'trash', danger: true, run: () => void app.run('manage_boards', { delete: [id] }) },
  ]);

  /** The task becomes what the panel asks for. */
  function drop(task: Task, d: Drop) {
    const panels = shown!.panels;
    const to = panels[Number(d.to.dataset.drop)];
    if (!to || to.tasks!.some((x) => x.id === task.id)) return;
    board.value = { ...shown!, panels: panels.map((p) => ({ ...p, tasks: p === to ? [task, ...p.tasks!] : p.tasks!.filter((x) => x.id !== task.id) })) };
    const has = new Set(task.tag_ids);
    void app.update(task.id, {
      add_tags: to.tag_ids.filter((g) => !has.has(g)),
      remove_tags: to.without_tag_ids.filter((g) => has.has(g)),
      ...(to.project_id && to.project_id !== task.project_id && { project: to.project_id }),
      ...(to.status !== 'all' && { done: to.status === 'done' }),
    });
  }
  const add = (p: Panel) => app.addTo({ add_tags: p.tag_ids, ...(p.project_id && { project: p.project_id }) });
</script>

{#if list.value && !boards.length}
  <div class="empty">
    <span><Icon name="boards" size={56} /></span>
    <p class="lead">{t('board.none')}</p>
    <p>{t('board.none.body')}</p>
    <div class="choices">
      <button type="button" class="button primary" onclick={kanban}>{t('board.kanban')}</button>
      <button type="button" class="button" onclick={matrix}>{t('board.matrix')}</button>
      <button type="button" class="button" onclick={() => (editing = 'new')}>{t('board.own')}</button>
    </div>
  </div>
{:else if list.value}
  <div class="boards">
    <div class="bar">
      <div class="choose"><Segments tabs label={t('boards')} options={boards.map((b) => [b.id, b.title])} value={id} onchange={turn} /></div>
      <Menu items={actions} label={t('task.more')} class="icon-button"><Icon name="more" /></Menu>
      <Menu items={kinds} label={t('board.new')} class="icon-button new-board" end><Icon name="plus" /></Menu>
    </div>
    <div class="stage">
      <div class="sheet" bind:this={sheet}>
        {#if shown}
          <div class="panels" style:--cols={cols}>
            {#each shown.panels as p, i (i)}
              <section data-drop={i} data-flow={`panel ${i}`} data-slides aria-label={p.title}>
                <header><strong class="cut own-dir">{p.title}</strong><span>{num(p.tasks!.length)}</span></header>
                <div class="cards">
                  {#each p.tasks! as task (task.id)}<Card {task} day dropped={(d) => drop(task, d)} />{/each}
                  {#if p.status !== 'done'}<button type="button" class="new press" onclick={() => add(p)}><Icon name="plus" size={18} />{t('add.label')}</button>{/if}
                </div>
              </section>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if editing}
  <BoardEdit board={editing === 'new' ? null : editing} taken={boards} onclose={() => (editing = null)} onmade={(made) => (place.id = made)} />
{/if}

<style>
  .boards {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding-bottom: var(--space-3);
    padding-inline: var(--space-4) var(--space-2);
  }
  .choose {
    min-width: 0;
    margin-inline-end: var(--space-1);
    overflow-x: auto;
  }
  .choose > :global(.tabs) {
    width: max-content;
    max-width: none;
  }
  .stage {
    flex: 1;
    min-height: 0;
  }
  .sheet {
    height: 100%;
  }
  .panels {
    height: 100%;
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(220px, 1fr));
    grid-auto-rows: minmax(200px, 1fr);
    gap: var(--space-2);
    padding: 0 var(--space-4) var(--space-3);
    overflow: auto;
  }
  section {
    min-width: 0;
    min-height: 0;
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
  .new {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: 32px;
    padding: 0 var(--space-2);
    border-radius: var(--radius);
    font-size: 13px;
    color: var(--text-2);
  }
  .empty {
    text-wrap: balance;
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    padding: 72px var(--space-4);
    text-align: center;
    color: var(--text-2);
  }
  .empty > span {
    color: var(--primary);
  }
  .lead {
    font-size: var(--size-5);
    line-height: var(--high-5);
    color: var(--text);
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
    margin-top: var(--space-4);
    color: var(--text);
  }
  :global([data-phone]) {
    /* One after the other, as wide as the page, and a little of the next. */
    .panels {
      grid-template-columns: none;
      grid-template-rows: 100%;
      grid-auto-flow: column;
      grid-auto-columns: calc(100% - 40px);
      scroll-snap-type: x mandatory;
      scroll-padding-inline: var(--space-4);
      overscroll-behavior-x: contain;
    }
    /* While a card is carried, the page goes on by itself. */
    .panels:has(:global(.carried)) {
      scroll-snap-type: none;
    }
    section {
      scroll-snap-align: start;
    }
    .cards {
      padding-inline-end: var(--space-2);
      scrollbar-gutter: auto;
    }
    .new {
      height: var(--control);
    }
  }
</style>
