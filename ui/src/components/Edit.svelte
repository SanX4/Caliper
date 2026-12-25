<script lang="ts">
  // Names a new or existing project, tag or section, and gives it a color.
  import { app, type Editing } from '../lib/app.svelte';
  import { t, type Key } from '../lib/i18n.svelte';
  import { COLORS } from '../lib/places';
  import { sheet } from '../lib/layers.svelte';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';

  let box: HTMLDialogElement;
  let input: HTMLInputElement;
  let title = $state('');
  let color = $state('');
  let taken = $state(false);
  let folder = $state<string | null>(null);
  /** The name of a folder to make on the way. */
  let fresh = $state<string | null>(null);
  /** Stays while the dialog fades out. */
  let what = $state.raw<Editing>({ kind: 'project' });

  $effect(() => {
    const e = app.editing;
    if (!e) return void (box.open && box.close());
    what = e;
    title = e.title ?? '';
    color = e.color?.toLowerCase() ?? COLORS[e.kind === 'tag' ? 1 : 0];
    folder = e.folder ?? null;
    fresh = null;
    taken = false;
    box.showModal();
    input.select();
  });

  /** A folder cannot go into itself, at any depth. */
  const inside = (id: string | null | undefined): boolean => {
    if (!id || what.kind !== 'folder' || !what.id) return false;
    return id === what.id || inside(app.lists.folders.find((f) => f.id === id)?.parent_id);
  };
  const folders = $derived.by((): MenuItem[] => [
    { label: t('folder.none'), checked: !folder && fresh === null, run: () => ((folder = null), (fresh = null)) },
    ...app.lists.folders.filter((f) => !inside(f.id)).map((f) => ({ label: f.title, checked: folder === f.id, run: () => ((folder = f.id), (fresh = null)) })),
    'line',
    { label: t('folder.new'), icon: 'plus', run: () => ((folder = null), (fresh = '')) },
  ]);

  async function save(e: Event) {
    e.preventDefault();
    const name = title.trim();
    if (!name) return input.focus();
    const { kind, id, project } = what;
    const others = kind === 'project' ? app.lists.projects : kind === 'tag' ? app.lists.tags : kind === 'folder' ? app.lists.folders : [];
    taken = others.some((x) => x.id !== id && x.title.trim().toLowerCase() === name.toLowerCase());
    if (taken) return input.focus();
    app.editing = null;
    const made = fresh?.trim();
    if (made) {
      const old = app.lists.folders.find((f) => f.title.trim().toLowerCase() === made.toLowerCase());
      folder = old?.id ?? (await app.run<{ ids: string[] }>('manage_projects', { kind: 'folder', create: [{ title: made }] }))?.ids[0] ?? null;
    }
    const fields = { title: name, ...(kind !== 'section' && kind !== 'folder' && { color }), ...(kind === 'project' && { folder }), ...(kind === 'folder' && { parent: folder }) };
    const reply = await app.run<{ ids: string[] }>(kind === 'tag' ? 'manage_tags' : 'manage_projects', {
      ...((kind === 'section' || kind === 'folder') && { kind }),
      ...(id ? { update: [{ id, ...fields }] } : { create: [kind === 'section' ? { ...fields, project } : fields] }),
    });
    if (reply && !id && (kind === 'project' || kind === 'tag')) app.go({ view: kind, id: reply.ids[0] });
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={box} {@attach sheet(() => (app.editing = null))} aria-labelledby="edit-title" onclose={() => (app.editing = null)} onclick={(e) => e.target === box && (app.editing = null)} onkeydown={(e) => e.stopPropagation()}>
  <form onsubmit={save}>
    <h2 id="edit-title">{t(`${what.kind}.${what.id ? 'edit' : 'new'}` as Key)}</h2>
    <input class="field" bind:this={input} bind:value={title} oninput={() => (taken = false)} dir={title ? 'auto' : undefined} placeholder={t('name')} aria-label={t('name')} aria-invalid={taken} autocomplete="off" />
    {#if taken}<p class="bad" role="alert">{t('edit.taken')}</p>{/if}
    {#if (what.kind === 'project' || what.kind === 'folder') && (app.lists.folders.length || what.kind === 'project')}
      <div class="folder">
        <span>{t('folder')}</span>
        {#if fresh !== null}<input class="field" bind:value={fresh} dir={fresh ? 'auto' : undefined} placeholder={t('folder.new')} aria-label={t('folder.new')} autocomplete="off" {@attach (e) => e.focus()} />
        {:else}<Menu items={folders} label={t('folder')} class="pick press" end><span class="cut own-dir">{app.lists.folders.find((f) => f.id === folder)?.title ?? t('folder.none')}</span><Icon name="down" size={18} /></Menu>{/if}
      </div>
    {/if}
    {#if what.kind === 'project' || what.kind === 'tag'}
      <div class="colors" role="radiogroup" aria-label={t('color')}>
        {#each COLORS as c (c)}
          <label><input type="radio" name="color" value={c} bind:group={color} aria-label={c} /><span style:background={c}></span></label>
        {/each}
      </div>
    {/if}
    <div class="buttons">
      <button type="button" class="button" onclick={() => (app.editing = null)}>{t('cancel')}</button>
      <button type="submit" class="button primary" disabled={!title.trim()}>{t('save')}</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(400px, calc(100vw - 32px));
    margin-top: 120px;
    padding: var(--space-5);
  }
  h2 {
    margin-bottom: var(--space-4);
    font-size: var(--size-4);
    font-weight: 600;
    line-height: var(--high-4);
  }
  .bad {
    padding-top: 6px;
    font-size: var(--size-1);
    color: var(--danger-text);
  }
  .folder {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    margin-top: var(--space-4);
  }
  .folder .field {
    width: 220px;
  }
  .folder :global(.pick) {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 220px;
    height: var(--control);
    padding: 0 var(--space-3);
    border: 1px solid var(--divider);
    border-radius: var(--radius-m);
  }
  .colors {
    display: grid;
    grid-template-columns: repeat(6, auto);
    justify-content: space-between;
    gap: var(--space-2);
    /* The first and the last end where the fields do. */
    margin: var(--space-4) -3px 0;
  }
  .colors input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .colors span {
    display: block;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: 3px solid var(--floating);
    box-shadow: 0 0 0 0 var(--floating);
    transition:
      scale var(--time-press) var(--spring-press),
      box-shadow var(--smooth) var(--ease);
  }
  .colors label:hover span {
    scale: 1.08;
  }
  .colors label:active span {
    scale: 0.88;
    transition: scale var(--quick) var(--ease);
  }
  .colors input:checked + span {
    scale: 1.08;
    box-shadow: 0 0 0 2px var(--text);
  }
  .colors input:focus-visible + span {
    box-shadow: 0 0 0 3px var(--brand);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-5);
  }
  :global([data-phone]) {
    form {
      padding: var(--space-2) var(--space-4) var(--space-4);
    }
    .buttons > .button {
      flex: 1;
      height: 48px;
    }
  }
</style>
