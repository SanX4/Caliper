<script lang="ts">
  import type { Board } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { num, t } from '../lib/i18n.svelte';
  import Dialog from './Dialog.svelte';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';

  let { board, taken, onclose, onmade }: { board: Board | null; taken: Board[]; onclose: () => void; onmade: (id: string) => void } = $props();

  type Draft = { title: string; tags: string[]; without: string[]; project: string | null; status: 'open' | 'done' | 'all' };
  // svelte-ignore state_referenced_locally
  let title = $state(board?.title ?? '');
  // svelte-ignore state_referenced_locally
  let cols = $state(board?.cols ?? 0);
  // svelte-ignore state_referenced_locally
  let panels = $state<Draft[]>(
    board?.panels.map((p) => ({ title: p.title, tags: [...p.tag_ids], without: [...p.without_tag_ids], project: p.project_id ?? null, status: p.status })) ?? [
      { title: t('board.todo'), tags: [], without: [], project: null, status: 'open' },
      { title: t('board.done'), tags: [], without: [], project: null, status: 'done' },
    ],
  );
  let list = $state<HTMLElement>();
  flow(() => list, 'fieldset', () => void [...panels]);
  const used = $derived(taken.some((b) => b.id !== board?.id && b.title.trim().toLowerCase() === title.trim().toLowerCase()));

  const name = (ids: string[]) => ids.map((id) => app.lists.tags.find((g) => g.id === id)?.title).filter((x) => x).join(t('comma'));
  const tags = (list: string[], other: string[]): MenuItem[] =>
    app.lists.tags.map((g) => ({
      label: g.title,
      icon: 'tag',
      color: g.color ?? 'var(--tag)',
      checked: list.includes(g.id),
      run: () => {
        const at = list.indexOf(g.id);
        if (at >= 0) list.splice(at, 1);
        else list.push(g.id);
        // Asking for a tag and against it would show nothing.
        if (at < 0 && other.includes(g.id)) other.splice(other.indexOf(g.id), 1);
      },
    }));
  const projects = (p: Draft): MenuItem[] => [
    { label: t('board.anyProject'), checked: !p.project, run: () => (p.project = null) },
    ...app.lists.projects.filter((x) => !x.archived).map((x) => ({ label: x.title, icon: 'project' as const, color: app.colorOf(x.id), checked: p.project === x.id, run: () => void (p.project = x.id) })),
  ];
  const states = (p: Draft): MenuItem[] => (['open', 'done', 'all'] as const).map((s) => ({ label: t(`board.status.${s}`), checked: p.status === s, run: () => (p.status = s) }));
  function move(i: number, by: number) {
    const [p] = panels.splice(i, 1);
    panels.splice(i + by, 0, p);
  }

  async function save() {
    const data = {
      title: title.trim(),
      cols,
      panels: panels.map((p) => ({ title: p.title.trim() || t('board.panel'), tags: $state.snapshot(p.tags), without_tags: $state.snapshot(p.without), project: p.project, status: p.status })),
    };
    const reply = await app.run<{ ids: string[] }>('manage_boards', board ? { update: [{ id: board.id, ...data }] } : { create: [data] });
    if (!reply) return;
    onmade(reply.ids[0]);
    onclose();
  }
</script>

<Dialog title={t(board ? 'board.edit' : 'board.new')} wide ready={!!title.trim() && !used && panels.length > 0} onsave={save} {onclose}>
  <div>
    <input class="field" bind:value={title} dir={title ? 'auto' : undefined} placeholder={t('name')} aria-label={t('name')} aria-invalid={used} />
    {#if used}<p class="bad" role="alert">{t('edit.taken')}</p>{/if}
  </div>

  <div class="panels" bind:this={list}>
    {#each panels as p, i (p)}
      <fieldset>
        <div class="line">
          <input class="field" bind:value={p.title} dir={p.title ? 'auto' : undefined} placeholder={t('board.panel')} aria-label={t('board.panel')} />
          <button type="button" class="icon-button" disabled={!i} aria-label={t('board.earlier')} title={t('board.earlier')} onclick={() => move(i, -1)}><Icon name="back" /></button>
          <button type="button" class="icon-button" disabled={i === panels.length - 1} aria-label={t('board.later')} title={t('board.later')} onclick={() => move(i, 1)}><Icon name="forward" /></button>
          <button type="button" class="icon-button" disabled={panels.length === 1} aria-label={t('task.delete')} title={t('task.delete')} onclick={() => panels.splice(i, 1)}><Icon name="close" /></button>
        </div>
        <div class="rules">
          <Menu items={states(p)} label={t('board.shows')} class="rule press"><Icon name="check" size={16} />{t(`board.status.${p.status}`)}</Menu>
          <Menu items={tags(p.tags, p.without)} label={t('board.with')} class="rule press"><Icon name="tag" size={16} /><span class="cut">{p.tags.length ? name(p.tags) : t('board.with')}</span></Menu>
          <Menu items={tags(p.without, p.tags)} label={t('board.without')} class="rule press"><Icon name="minus" size={16} /><span class="cut">{p.without.length ? t('board.withoutTags', { tags: name(p.without) }) : t('board.without')}</span></Menu>
          <Menu items={projects(p)} label={t('task.project')} class="rule press"><Icon name="project" size={16} /><span class="cut">{app.lists.projects.find((x) => x.id === p.project)?.title ?? t('board.anyProject')}</span></Menu>
        </div>
      </fieldset>
    {/each}
  </div>

  <div class="line">
    <button type="button" class="button" disabled={panels.length >= 12} onclick={() => panels.push({ title: '', tags: [], without: [], project: null, status: 'open' })}><Icon name="plus" size={18} />{t('board.addPanel')}</button>
    <span class="space"></span>
    <Menu items={[0, 1, 2, 3, 4, 5, 6].map((n) => ({ label: n ? num(n) : t('board.oneRow'), checked: cols === n, run: () => (cols = n) }))} label={t('board.cols')} class="rule press last">{t('board.cols')}: {cols ? num(cols) : t('board.oneRow')}</Menu>
  </div>
</Dialog>

<style>
  .line > :global(.last) {
    margin-inline-end: calc(-1 * var(--bleed));
  }
  .panels {
    display: grid;
    gap: var(--space-2);
  }
  fieldset {
    min-width: 0;
    margin: 0;
    padding: var(--space-2);
    border: 1px solid var(--divider);
    border-radius: var(--radius);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .space {
    flex: 1;
  }
  .rules {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    padding-top: var(--space-2);
  }
  .rules :global(.rule),
  .line :global(.rule) {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 260px;
    height: 32px;
    padding: 0 var(--space-2);
    border-radius: var(--radius-m);
    font-size: 13px;
    color: var(--text-2);
  }
  .rules :global(.rule:hover),
  .line :global(.rule:hover) {
    color: var(--text-strong);
  }
  :global([data-phone]) .rules :global(.rule),
  :global([data-phone]) .line :global(.rule) {
    height: 40px;
  }
  .bad {
    padding-top: var(--space-2);
    font-size: var(--size-1);
    color: var(--danger-text);
  }
</style>
