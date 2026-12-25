<script lang="ts">
  // What the AIs did, newest first, each with its way back.
  import type { Change } from '../lib/api';
  import { app, stepText } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';

  type Step = Change & { at: string; undone: boolean; undoes?: number };
  const list = live<{ changes: Step[] }>(() => ['list_ai_changes', { limit: 50 }]);
  // One that was taken back says so itself.
  const steps = $derived(list.value?.changes.filter((s) => !s.undoes && s.changes?.count));
</script>

<div class="steps">
  <h2>{t('steps')}</h2>
  {#if steps?.length === 0}<p>{t('steps.none')}</p>{/if}
  <ul>
    {#each steps ?? [] as s (s.change_id)}
      <li class={{ undone: s.undone }}>
        <span class="what"><span class="own-dir">{stepText(s)}</span><small>{app.dayText(s.at.slice(0, 16))}</small></span>
        {#if s.undone}<small>{t('undone')}</small>
        {:else}<button type="button" class="button" onclick={() => app.undo(s.change_id!)}>{t('undo')}</button>{/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .steps {
    overflow-y: auto;
    padding: 0 var(--space-4) var(--space-4);
  }
  h2 {
    padding-bottom: var(--space-2);
    font-size: var(--size-4);
    font-weight: 600;
    line-height: var(--high-4);
  }
  p {
    color: var(--text-2);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 64px;
    padding: var(--space-2) 0;
  }
  li + li {
    border-top: 1px solid var(--line);
  }
  .what {
    flex: 1;
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .undone .what {
    opacity: 0.6;
  }
  small {
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
</style>
