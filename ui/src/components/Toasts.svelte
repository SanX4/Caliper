<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { t } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';

  let box = $state<HTMLElement>();
  flow(() => box, '.toast', () => void [app.toasts, app.selected.size], 24);
</script>

<div bind:this={box} class={['toasts', { raised: app.selected.size }]} role="status">
  {#each app.toasts as toast (toast.id)}
    <div class={['toast', { bad: toast.bad }]}>
      {#if toast.bad}<Icon name="urgent" />{/if}
      <span class="text" title={toast.text}>{toast.text}</span>
      {#if toast.undo}
        <button
          type="button"
          class="undo press"
          onclick={() => {
            app.dismiss(toast.id);
            void app.undo(toast.undo);
          }}>{t('undo')}</button
        >
      {/if}
      {#if toast.steps}
        <button type="button" class="undo press" onclick={() => (app.dismiss(toast.id), (app.steps = true))}>{t('steps.show')}</button>
      {/if}
      <button type="button" class="x press" aria-label={t('close')} onclick={() => app.dismiss(toast.id)}><Icon name="close" size={18} /></button>
    </div>
  {/each}
</div>

<style>
  /* In the middle of the page, as the bar for the selected tasks. */
  .toasts {
    position: absolute;
    z-index: 20;
    bottom: var(--space-4);
    inset-inline: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    pointer-events: none;
  }
  /* Clear of the bar for the selected tasks. */
  .raised {
    bottom: 80px;
  }
  :global([data-phone]) .toasts {
    z-index: 40;
    bottom: calc(var(--dock) + var(--inset-bottom, 0px) + var(--space-3));
  }
  :global([data-phone]) .raised {
    bottom: calc(var(--dock) + var(--inset-bottom, 0px) + 76px);
  }
  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    max-width: min(560px, calc(100% - 2 * var(--space-4)));
    min-height: 48px;
    padding: 6px var(--space-2);
    padding-inline-start: var(--space-4);
    border-radius: var(--radius-l);
    background: var(--snack);
    color: var(--on-snack);
    box-shadow: var(--shadow-3);
    pointer-events: auto;
  }
  .bad > :global(svg) {
    color: var(--danger);
    margin-inline-start: -4px;
  }
  .text {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
  .undo,
  .x {
    flex: none;
    --layer: var(--snack-hover);
    display: grid;
    place-items: center;
    height: var(--control);
    min-width: var(--control);
    border-radius: var(--radius-m);
    white-space: nowrap;
  }
  .undo {
    margin-inline-start: var(--space-2);
    padding: 0 var(--space-3);
    font-weight: 500;
    color: var(--snack-action);
  }
</style>
