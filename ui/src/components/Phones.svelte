<script lang="ts">
  // The part of the settings about phones that have the same tasks.
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { num, productName, t, timeOf, type Key } from '../lib/i18n.svelte';
  import { link, momentText, type Peer } from '../lib/link.svelte';
  import Dialog from './Dialog.svelte';

  link.watch();
  const peers = $derived(link.state?.peers ?? []);
  const invite = $derived(link.state?.invite);
  const asking = $derived(link.state?.asking);
  let leaving = $state<Peer | null>(null);

  let box = $state<HTMLElement>();
  flow(() => box?.parentElement ?? undefined, 'section, .row', () => void peers.length);

  // Nobody can say yes when the question is out of sight.
  $effect(() => () => void (link.state?.invite && link.run('cancel')));

  const about = (p: Peer) =>
    p.live ? t('link.live')
    : p.problem && p.problem !== 'away' ? t(`link.problem.${p.problem}` as Key, { app: productName })
    : p.last_ms ? t('link.last', { when: app.dayText(momentText(p.last_ms)) })
    : t('link.never');
  /** The one at home and that of Tailscale. The port only matters where it is
      not the usual one. */
  const address = $derived(invite?.addresses.filter((a, i) => !i || a.startsWith('100.')).map((a) => a.replace(/:47315$/, '')).join('\u2002'));
</script>

<section bind:this={box}>
  <h2>{t('link.phones')}</h2>
  {#each peers as p (p.id)}
    <div class="row">
      <span class="label"><bdi>{p.name}</bdi><small class={{ live: p.live }}>{about(p)}</small></span>
      <button type="button" class="button" onclick={() => (leaving = p)}>{t('link.remove')}</button>
    </div>
  {/each}
  <div class="row">
    <span class="label">{t('link.add')}<small>{t('link.phones.body')}</small></span>
    <button type="button" class="button connect-phone" onclick={() => link.run('invite')}>{t('link.show')}</button>
  </div>
</section>

{#if asking}
  <Dialog title={t('link.ask', { name: asking })} save={t('link.yes')} onsave={() => link.run('answer', { yes: true })} onclose={() => link.state?.asking && link.run('answer', { yes: false })}>
    <p>{t('link.ask.body')}</p>
  </Dialog>
{:else if invite}
  <Dialog title={t('link.add')} onclose={() => link.state?.invite && link.run('cancel')}>
    <div class="code">
      <svg viewBox={`-3 -3 ${invite.picture.size + 6} ${invite.picture.size + 6}`} role="img" aria-label={t('link.picture')}><path d={invite.picture.path} /></svg>
      <div>
        <p>{t('link.scan', { app: productName })}</p>
        <p>{t('link.type', { app: productName })}</p>
        <strong dir="ltr">{invite.code}</strong>
        <small>{t('link.until', { time: num(timeOf(momentText(invite.until_ms))) })}<br />{t('link.at')} <bdi dir="ltr">{address}</bdi></small>
      </div>
    </div>
    <small>{t('link.firewall', { app: productName })}</small>
  </Dialog>
{/if}

{#if leaving}
  <Dialog title={t('link.remove.title', { name: leaving.name })} save={t('link.remove')} danger onsave={() => (link.run('forget', { id: leaving!.id }), (leaving = null))} onclose={() => (leaving = null)}>
    <p>{t('link.remove.body')}</p>
  </Dialog>
{/if}

<style>
  .live {
    color: var(--success-text);
  }
  .code {
    display: flex;
    gap: var(--space-5);
  }
  /* A camera needs it dark on light, in every theme. */
  svg {
    flex: none;
    width: 176px;
    height: 176px;
    border-radius: var(--radius);
    background: #fff;
    fill: #000;
    shape-rendering: crispEdges;
  }
  .code > div {
    display: grid;
    align-content: space-between;
    gap: var(--space-2);
  }
  strong {
    justify-self: start;
    font: 600 18px/24px 'Cascadia Mono', Consolas, monospace;
    color: var(--text-strong);
    user-select: text;
  }
  bdi {
    user-select: text;
  }
</style>
