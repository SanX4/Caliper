<script lang="ts">
  // A form over the page. It is there as long as it is needed.
  import { onMount, type Snippet } from 'svelte';
  import { onPhone } from '../lib/host';
  import { t } from '../lib/i18n.svelte';
  import { sheet } from '../lib/layers.svelte';
  import { leaving } from '../lib/motion';

  let {
    title,
    children,
    onsave,
    onclose,
    ready = true,
    wide = false,
    danger = false,
    save = t('save'),
  }: { title: string; children: Snippet; /** Without one there is nothing to answer, only to close. */ onsave?: () => void; onclose: () => void; ready?: boolean; wide?: boolean; /** What it does is for good. */ danger?: boolean; save?: string } = $props();

  let box: HTMLDialogElement;
  onMount(() => {
    box.showModal();
    const first = box.querySelector<HTMLInputElement>('input, textarea');
    if (!onPhone || first?.value === '') return first?.focus();
    // The keyboard comes when there is something to write, and not before.
    box.tabIndex = -1;
    box.focus();
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={box} {@attach sheet(() => box.close())} out:leaving|global class={{ wide }} aria-label={title} {onclose} onclick={(e) => e.target === box && box.close()} onkeydown={(e) => e.stopPropagation()}>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      if (ready) onsave?.();
    }}
  >
    <h2>{title}</h2>
    <div class="content">{@render children()}</div>
    <div class="buttons">
      <button type="button" class="button" onclick={() => box.close()}>{t('cancel')}</button>
      {#if onsave}<button type="submit" class={['button', 'primary', { danger }]} disabled={!ready}>{save}</button>{/if}
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(420px, calc(100vw - 32px));
    /* As far from the lower edge as from the sides. */
    max-height: calc(100vh - 64px - var(--space-4));
    margin-top: 64px;
  }
  .wide {
    width: min(640px, calc(100vw - 32px));
  }
  form {
    padding: var(--space-5);
  }
  h2 {
    margin-bottom: var(--space-4);
    font-size: var(--size-4);
    font-weight: 600;
    line-height: var(--high-4);
  }
  .content {
    display: grid;
    gap: var(--space-4);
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
    .buttons > :global(.button) {
      flex: 1;
      height: 48px;
    }
  }
</style>
