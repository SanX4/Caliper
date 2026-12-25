<script lang="ts">
  // The part of the settings about copies of the data, and data from elsewhere.
  import type { Backup } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { onPhone } from '../lib/host';
  import { flow } from '../lib/flow.svelte';
  import { languageList, num, productName, t, tn, type Key } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import Dialog from './Dialog.svelte';

  type Imported = { restored?: true; added?: Record<string, number>; left_out?: Record<string, number> };

  const kept = live<{ folder: string; backups: Backup[] }>(() => ['list_backups', {}]);
  const all = $derived(kept.value?.backups ?? []);
  const at = (b: Backup) => app.dayText(b.at.slice(0, 16));
  const size = (n: number) => num(n < 1e6 ? `${Math.ceil(n / 1e3)} KB` : `${(n / 1e6).toFixed(1)} MB`);

  let restoring = $state<Backup | null>(null);
  let replacing = $state<string | null>(null);
  let busy = $state(false);
  let opened = $state(false);
  let box = $state<HTMLElement>();
  flow(() => box?.parentElement ?? undefined, 'section, .row, li, details > .button', () => void [opened, all]);

  async function backUp() {
    busy = true;
    const now = await app.run<{ folder: string; backups: Backup[] }>('back_up');
    busy = false;
    if (!now) return;
    kept.value = now;
    app.say(t('backup.made'));
  }

  async function restore(name: string) {
    restoring = null;
    if (await app.run('restore_backup', { name })) app.say(t('backup.restored'));
  }

  /** Out of the app: its own folder cannot be seen on a phone. */
  async function copy() {
    if ((await app.run<{ path: string | null }>('copy_backup'))?.path) app.say(t('backup.copied'));
  }

  async function choose() {
    const path = (await app.run<{ path: string | null }>('choose_backup'))?.path;
    if (!path) return;
    if (/\.db$/i.test(path)) replacing = path;
    else await bringIn(path);
  }

  async function bringIn(path: string) {
    replacing = null;
    busy = true;
    const done = await app.run<Imported>('import_file', { path });
    busy = false;
    if (!done) return;
    if (done.restored) return app.say(t('backup.restored'));
    const n = (done.added?.tasks ?? 0) + (done.added?.archived ?? 0);
    app.say(Object.keys(done.added ?? {}).length ? tn('import.done', n) : t('import.nothing'));
    const left = Object.keys(done.left_out ?? {}).map((k) => t(`import.left.${k}` as Key));
    if (left.length) app.say(t('import.leftOut', { what: languageList(left) }), { bad: true });
  }
</script>

<section bind:this={box}>
  <h2>{t('backup')}</h2>
  <div class="row">
    <span class="label">{#if kept.value}{all.length ? t('backup.last', { when: at(all[0]) }) : t('backup.none')}{/if}<small>{t('backup.daily', { app: productName })}</small></span>
    <button type="button" class="button" disabled={busy} onclick={backUp}>{t('backup.now')}</button>
  </div>
  {#if all.length}
    <details open={opened}>
      <summary class="row" onclick={(e) => (e.preventDefault(), (opened = !opened))}>{t('backup.list')}</summary>
      <ul>
        {#each all as b (b.name)}
          <li>
            <span>{at(b)}</span><small>{t(`backup.kind.${b.kind}`)}</small><small dir="ltr">{size(b.size)}</small>
            <button type="button" class="button" onclick={() => (restoring = b)}>{t('restore')}</button>
          </li>
        {/each}
      </ul>
      {#if !onPhone}<button type="button" class="button" onclick={() => app.openPath(kept.value!.folder)}>{t('backup.folder')}</button>{/if}
    </details>
  {/if}
  {#if onPhone}<div class="row">
    <span class="label">{t('backup.copy')}</span>
    <button type="button" class="button" disabled={busy} onclick={copy}>{t('save')}</button>
  </div>{/if}
  <div class="row">
    <span class="label">{t('import')}<small>{t('import.hint', { app: productName })}</small></span>
    <button type="button" class="button" disabled={busy} onclick={choose}>{t('import.choose')}</button>
  </div>
</section>

{#if restoring}
  <Dialog title={t('backup.restore')} save={t('restore')} onsave={() => restore(restoring!.name)} onclose={() => (restoring = null)}>
    <p>{t('backup.restore.body', { when: at(restoring) })}</p>
  </Dialog>
{/if}
{#if replacing}
  <Dialog title={t('backup.restore')} save={t('restore')} onsave={() => bringIn(replacing!)} onclose={() => (replacing = null)}>
    <p>{t('import.db', { app: productName })}</p>
  </Dialog>
{/if}

<style>
  summary {
    cursor: pointer;
    list-style: none;
  }
  summary::before {
    content: '';
    width: 7px;
    height: 7px;
    margin-inline: var(--space-1) calc(-1 * var(--space-2));
    border: solid var(--text-2);
    border-width: 0 1.5px 1.5px 0;
    rotate: 45deg;
    transition:
      rotate var(--time-slide) var(--spring-slide),
      scale var(--time-press) var(--spring-press);
  }
  /* Takes the room that is left, so that the text stays by the arrow. */
  summary:hover::before {
    border-color: var(--text-strong);
    scale: 1.2;
  }
  summary:active::before {
    scale: 0.8;
  }
  summary::after {
    content: '';
    flex: 1;
  }
  details:not([open]) summary::before {
    rotate: -45deg;
  }
  :global([dir='rtl']) details:not([open]) summary::before {
    rotate: 135deg;
  }
  ul {
    max-height: 320px;
    margin: 0 0 var(--space-2);
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
    min-height: 44px;
  }
  li small:first-of-type {
    flex: 1;
  }
  details > .button {
    margin-bottom: var(--space-4);
  }
</style>
