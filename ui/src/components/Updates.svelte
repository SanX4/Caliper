<script lang="ts">
  // The part of the settings about new versions of the app.
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { onPhone } from '../lib/host';
  import { num, productName, productVersion, t } from '../lib/i18n.svelte';
  import { momentText } from '../lib/link.svelte';
  import { updates } from '../lib/update.svelte';
  import Switch from './Switch.svelte';

  const now = $derived(updates.state);
  const busy = $derived(now?.step === 'looking' || now?.step === 'loading');
  const values = $derived({ app: productName, version: now?.version ?? '' });

  let box = $state<HTMLElement>();
  flow(() => box?.parentElement ?? undefined, 'section, .row', () => void [now?.step, now?.problem]);

  const about = $derived(
    updates.leaving && !onPhone ? t('update.leaving')
    : now?.problem ? t(`update.problem.${now.problem}`)
    : now?.step === 'ready' ? t(onPhone ? 'update.ready.phone' : 'update.ready.hint')
    : now?.step === 'none' && now.looked_ms ? t('update.looked', { when: app.dayText(momentText(now.looked_ms)) })
    : '',
  );
</script>

{#if now?.can}
  <section bind:this={box}>
    <h2>{t('update')}</h2>
    <label class="row">
      <span class="label">{t('update.auto')}<small>{t(onPhone ? 'update.auto.phone' : 'update.auto.hint')}</small></span>
      <Switch checked={app.settings.auto_update} onchange={(box) => app.set({ auto_update: box.checked })} />
    </label>
    <div class={['row state', { two: now.step === 'ready' }]}>
      <span class="label" role="status">
        <span>
          {#if now.step === 'ready'}{t('update.ready', values)}
          {:else if now.step === 'loading'}{t('update.loading', values)} <span class="part">{num(`${now.percent}%`)}</span>
          {:else if now.step === 'looking'}{t('update.looking')}
          {:else}<bdi>{productName} {productVersion}</bdi>{/if}
        </span>
        {#if about}<small class={{ bad: now.problem }}>{about}</small>{/if}
      </span>
      {#if now.step === 'ready' || now.problem === 'failed'}
        <button type="button" class="button" onclick={() => app.openPath(`${now.releases}/tag/v${now.version}`)}>{t('update.new')}</button>
      {/if}
      {#if now.step === 'ready'}
        <button type="button" class="button primary install" disabled={updates.leaving} onclick={() => updates.install()}>{t(onPhone ? 'update.install.phone' : 'update.install')}</button>
      {:else}
        <button type="button" class="button look" disabled={busy} onclick={() => updates.look()}>{t('update.look')}</button>
      {/if}
      {#if now.step === 'loading'}<i class="bar" style:--part={now.percent / 100}></i>{/if}
    </div>
  </section>
{/if}

<style>
  .state {
    position: relative;
    justify-content: flex-end;
  }
  /* Two buttons leave a narrow screen no room for the words beside them. */
  :global([data-phone]) .state.two {
    column-gap: var(--space-3);
    padding-bottom: var(--space-4);
    .label {
      flex-basis: 100%;
      margin-bottom: var(--space-2);
    }
    .button {
      flex: 1;
    }
  }
  .part {
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .bad {
    color: var(--danger-text);
  }
  /* On the line below the row, which it fills. */
  .bar {
    position: absolute;
    inset-inline: 0;
    bottom: 0;
    height: 2px;
    border-radius: 1px;
    background: var(--brand);
    transform: scaleX(var(--part));
    transform-origin: left;
    transition: transform var(--smooth) var(--ease);
  }
  :global([dir='rtl']) .bar {
    transform-origin: right;
  }
</style>
