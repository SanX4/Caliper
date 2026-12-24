<script lang="ts">
  import { rpc, type AiClient } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { t } from '../lib/i18n.svelte';

  let clients = $state.raw<AiClient[]>([]);
  let manual = $state<string | null>(null);
  let copied = $state(false);
  let busy = $state<string | null>(null);

  let list = $state<HTMLElement>();
  flow(() => list, 'li, .manual', () => void [manual, clients]);

  void rpc<{ clients: AiClient[] }>('ai_clients').then((r) => (clients = r.clients));

  async function connect(c: AiClient) {
    busy = c.id;
    const reply = await app.run<{ clients: AiClient[] }>('connect_ai', { client: c.id });
    busy = null;
    if (!reply) return;
    clients = reply.clients;
    app.say(t('connect.restart', { name: c.title }));
  }
  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
</script>

<div class="page">
  <p class="lead">{t('connect.body')}</p>
  <ul bind:this={list}>
    {#each clients as c (c.id)}
      <li>
        <div class="line">
          <span class="name">{c.title}</span>
          <button type="button" class="by-hand press" aria-expanded={manual === c.id} onclick={() => ((manual = manual === c.id ? null : c.id), (copied = false))}>{t('connect.manual')}</button>
          {#if c.connected}<span class="state ok">{t('connect.connected')}</span>
          {:else if !c.installed}<span class="state">{t('connect.missing')}</span>
          {:else}<button type="button" class="button primary" disabled={busy === c.id} onclick={() => connect(c)}>{t('connect.add')}</button>{/if}
        </div>
        {#if manual === c.id}
          <div class="manual">
            <p>{t('connect.file', { file: '' })} <bdi class="path">{c.file}</bdi></p>
            <pre dir="ltr">{c.snippet}</pre>
            <button type="button" class="button" onclick={() => copy(c.snippet)}>{t(copied ? 'connect.copied' : 'connect.copy')}</button>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-block: var(--space-2) 80px;
    padding-inline: var(--space-4) var(--page-end);
  }
  .lead {
    margin-bottom: var(--space-4);
    color: var(--text-2);
    max-width: 66ch;
  }
  li {
    border-top: 1px solid var(--line);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 56px;
  }
  .name {
    flex: 1;
    font-weight: 500;
  }
  .by-hand {
    height: var(--control);
    padding: 0 var(--space-3);
    border-radius: var(--radius-m);
    color: var(--text-2);
  }
  .by-hand:hover {
    color: var(--text-strong);
  }
  .state,
  .line .button {
    min-width: 96px;
    text-align: center;
  }
  .state {
    color: var(--text-2);
  }
  .ok {
    color: var(--success-text);
    font-weight: 500;
  }
  .manual {
    padding-bottom: var(--space-5);
    color: var(--text-2);
  }
  .manual .button {
    color: var(--text);
  }
  .path {
    color: var(--text);
    user-select: text;
    word-break: break-all;
  }
  pre {
    margin: var(--space-2) 0 var(--space-3);
    padding: var(--space-3) var(--space-4);
    background: var(--field);
    border: 1px solid var(--field-line);
    border-radius: var(--radius);
    color: var(--text);
    font: 13px/20px 'Cascadia Mono', Consolas, monospace;
    overflow-x: auto;
    user-select: text;
  }
</style>
