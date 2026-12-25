<script lang="ts">
  // On a phone: the computer that has the same tasks, and what the AIs there did.
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { productName, t, type Key } from '../lib/i18n.svelte';
  import { link, momentText, type Peer } from '../lib/link.svelte';
  import Dialog from './Dialog.svelte';
  import Icon from './Icon.svelte';
  import Switch from './Switch.svelte';

  link.watch();
  const peer = $derived(link.state?.peers[0]);
  const joining = $derived(link.state?.joining);
  const problem = $derived(peer ? peer.problem : link.state?.problem);
  let leaving = $state<Peer | null>(null);

  let code = $state('');
  let address = $state('');
  /** The code came from the camera, or from wherever else the link was. */
  let scanned = $state<string[] | null>(null);
  $effect(() => {
    const from = app.invited;
    if (!from) return;
    app.invited = null;
    code = from.code.replace(/(.{4})(?=.)/g, '$1-');
    scanned = from.addresses;
  });
  const ready = $derived(code.replace(/[\s-]/g, '').length === 12);
  const typedAddress = $derived(link.state?.problem === 'away' || !!address);

  let box = $state<HTMLElement>();
  flow(() => box, ':scope > *', () => void [peer?.id, joining, problem, scanned, typedAddress]);

  function join(e: SubmitEvent) {
    e.preventDefault();
    if (ready) void link.run('join', { code, addresses: address.trim() ? [address.trim()] : (scanned ?? []) });
  }
</script>

<div class="page" bind:this={box}>
  {#if peer}
    <div class="row">
      <span class="label"><bdi class="name">{peer.name}</bdi>
        <small class={{ live: peer.live }}>{peer.live ? t('link.live') : peer.last_ms ? t('link.last', { when: app.dayText(momentText(peer.last_ms)) }) : t('link.never')}</small></span>
    </div>
    {#if problem && !peer.live}<p class="problem">{t(`link.problem.${problem}` as Key, { app: productName })}</p>{/if}
    <label class="row">
      <span class="label">{t('link.away')}<small>{t('link.away.hint')}</small></span>
      <Switch checked={link.state?.away} onchange={(b) => link.run('away', { on: b.checked })} />
    </label>
    <button type="button" class="row steps press" onclick={() => (app.steps = true)}>
      <span class="label">{t('steps')}<small>{t('steps.hint')}</small></span><Icon name="forward" />
    </button>
    <div class="row">
      <span class="label"></span>
      <button type="button" class="button" onclick={() => (leaving = peer)}>{t('link.remove')}</button>
    </div>
  {:else if link.state}
    <p class="lead">{t('link.computer.body')}</p>
    {#if joining}
      <p class="wait" role="status">{t(joining === 'looking' ? 'link.looking' : 'link.waiting')}</p>
    {:else}
      {#if problem}<p class="problem" role="alert">{t(`link.problem.${problem}` as Key, { app: productName })}</p>{/if}
      {#if scanned}<p>{t('link.scanned')}</p>
      {:else}
        <ol>
          <li>{t('link.how.1', { app: productName, section: t('link.phones'), button: t('link.show') })}</li>
          <li>{t('link.how.2')}</li>
        </ol>
      {/if}
      <form onsubmit={join}>
        <input class="field" dir="ltr" bind:value={code} aria-label={t('link.code')} placeholder="XXXX-XXXX-XXXX" autocapitalize="characters" autocomplete="off" autocorrect="off" spellcheck="false" maxlength="20" />
        {#if typedAddress}<input class="field" dir="ltr" bind:value={address} aria-label={t('link.address')} placeholder={t('link.address')} autocapitalize="off" autocomplete="off" spellcheck="false" maxlength="40" />{/if}
        <button type="submit" class="button primary" disabled={!ready}>{t('link.yes')}</button>
      </form>
    {/if}
  {/if}
</div>

{#if leaving}
  <Dialog title={t('link.remove.title', { name: leaving.name })} save={t('link.remove')} danger onsave={() => (link.run('forget', { id: leaving!.id }), (leaving = null))} onclose={() => (leaving = null)}>
    <p>{t('link.remove.body')}</p>
  </Dialog>
{/if}

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-block: var(--space-2) 80px;
    padding-inline: var(--space-4) var(--page-end);
  }
  .page > p,
  ol {
    margin: 0 0 var(--space-4);
    color: var(--text-2);
    max-width: 66ch;
  }
  ol {
    padding-inline-start: var(--space-5);
  }
  li + li {
    margin-top: var(--space-2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: 64px;
    padding: var(--space-2) 0;
    text-align: start;
  }
  .row + .row,
  .problem + .row {
    border-top: 1px solid var(--line);
  }
  .label {
    flex: 1;
    display: grid;
  }
  small {
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .name {
    font-weight: 600;
    color: var(--text-strong);
  }
  .steps :global(svg) {
    color: var(--text-2);
  }
  .live {
    color: var(--success-text);
  }
  .page > .problem {
    color: var(--danger-text);
  }
  .page > .wait {
    color: var(--text-strong);
    font-weight: 500;
  }
  form {
    display: grid;
    gap: var(--space-3);
  }
  form .field {
    width: 100%;
    height: 48px;
    text-align: center;
    font-size: var(--size-3);
  }
  form .button {
    height: 48px;
  }
</style>
