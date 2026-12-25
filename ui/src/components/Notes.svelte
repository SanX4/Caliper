<script lang="ts">
  import type { Note } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { locale, t } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import Icon from './Icon.svelte';
  import Markdown from './Markdown.svelte';

  const data = live<{ notes: Note[] }>(() => ['manage_notes', {}]);
  let fresh = $state('');
  /** The one being written; news must not overwrite it. */
  let draft = $state<{ id: string; text: string } | null>(null);

  let page = $state<HTMLElement>();
  flow(
    () => page,
    '.note',
    () => {
      void data.value;
      return locale.language;
    },
  );

  async function add() {
    const content = fresh.trim();
    if (!content) return;
    fresh = '';
    if (!(await app.run('manage_notes', { create: [{ content }] }))) fresh = content;
  }
  function save(n: Note) {
    const text = draft?.text.trim();
    draft = null;
    if (text && text !== n.content) void app.run('manage_notes', { update: [{ id: n.id, content: text }] });
  }
</script>

<div class="page" bind:this={page}>
  <div class="note new">
    <textarea
      rows="2"
      dir={fresh ? 'auto' : undefined}
      bind:value={fresh}
      placeholder={t('note.new')}
      aria-label={t('note.new')}
      onblur={add}
      onkeydown={(e) => e.key === 'Enter' && e.ctrlKey && (e.preventDefault(), add())}
    ></textarea>
  </div>
  {#if data.value}
    <div class="notes">
      {#each data.value.notes as n (n.id)}
        <article class={['note', { pinned: n.pinned }]} data-flow={n.id}>
          {#if draft?.id === n.id}<textarea
            rows="1"
            dir="auto"
            aria-label={t('task.notes')}
            value={draft.text}
            {@attach (e) => e.focus()}
            oninput={(e) => (draft = { id: n.id, text: e.currentTarget.value })}
            onblur={() => save(n)}
          ></textarea>
          {:else}<Markdown text={n.content} label={t('task.notes')} onwrite={() => (draft = { id: n.id, text: n.content })} onchange={(content) => app.run('manage_notes', { update: [{ id: n.id, content }] })} />{/if}
          <footer>
            <span class="cut own-dir">{n.project ?? ''}</span>
            <button type="button" class={['icon-button', { on: n.pinned }]} aria-pressed={!!n.pinned} aria-label={t('note.pin')} title={t('note.pin')} onclick={() => app.run('manage_notes', { update: [{ id: n.id, pinned: !n.pinned }] })}><Icon name="pin" size={18} /></button>
            <button type="button" class="icon-button" aria-label={t('task.delete')} title={t('task.delete')} onclick={() => app.run('manage_notes', { delete: [n.id] })}><Icon name="trash" size={18} /></button>
          </footer>
        </article>
      {/each}
    </div>
  {/if}
</div>

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    /* Room for the line around the first note. */
    padding-block: 1px 80px;
    padding-inline: var(--space-4) var(--page-end);
  }
  .notes {
    columns: 260px;
    column-gap: var(--space-3);
  }
  .note {
    break-inside: avoid;
    margin-bottom: var(--space-3);
    padding: var(--space-3) var(--space-4);
    background: var(--card);
    border-radius: var(--radius);
    box-shadow: 0 0 0 1px var(--ring);
    transition: box-shadow var(--smooth) var(--ease);
  }
  .note:focus-within {
    box-shadow: 0 0 0 1px var(--brand);
  }
  textarea {
    display: block;
    width: 100%;
    max-height: 60vh;
    padding: 0;
    resize: none;
    border: 0;
    outline: none;
    background: none;
    field-sizing: content;
  }
  footer {
    display: flex;
    align-items: center;
    /* The icons end where the text does. */
    margin: var(--space-2) calc(-1 * var(--space-2)) calc(-1 * var(--space-1)) 0;
    margin-inline: 0 -7px;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  footer .cut {
    flex: 1;
  }
  footer .icon-button {
    width: 32px;
    height: 32px;
  }
  .on {
    color: var(--brand);
  }
  :global([data-phone]) footer .icon-button {
    width: var(--control);
    height: 40px;
  }
</style>
