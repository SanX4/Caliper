<script lang="ts">
  // Whether the phone lets reminders ring, and the way to where that is set.
  import { app } from '../lib/app.svelte';
  import { productName, t, type Key } from '../lib/i18n.svelte';

  type State = Record<'quiet' | 'inexact' | 'held', boolean>;
  let phone = $state.raw<State | null>(null);
  const look = async () => (phone = await app.run<State>('phone_state'));

  $effect(() => {
    void look();
    // Back from the settings of the phone.
    const back = () => document.hidden || void look();
    document.addEventListener('visibilitychange', back);
    return () => document.removeEventListener('visibilitychange', back);
  });

  // The first of them hides the others: one thing at a time.
  const wrong = $derived(phone && (['quiet', 'inexact', 'held'] as const).find((x) => phone![x]));
  const of = $derived(wrong ?? 'late');
</script>

{#if phone}
  <div class="row">
    <span class={['label', { bad: wrong }]}>{t(`settings.${of}` as Key, { app: productName })}<small>{t(`settings.${of}.hint` as Key, { app: productName })}</small></span>
    <button type="button" class="button" onclick={() => app.run('phone_settings', { of })}>{t(wrong === 'quiet' ? 'settings.quiet.fix' : 'settings.late.fix')}</button>
  </div>
{/if}

<style>
  .bad {
    color: var(--danger-text);
  }
</style>
