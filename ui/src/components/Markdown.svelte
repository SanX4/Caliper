<script lang="ts">
  // A note as it is meant to look. A click on it starts writing.
  import { app } from '../lib/app.svelte';
  import { num } from '../lib/i18n.svelte';
  import { markdown, tick, type Inline } from '../lib/markdown';

  let { text, label, onwrite, onchange }: { text: string; label: string; onwrite: () => void; onchange: (text: string) => void } = $props();
  const blocks = $derived(markdown(text));

  const plain = (parts: Inline[]): string => parts.map((p) => ('text' in p ? p.text : plain(p.parts))).join('');

  function click(e: MouseEvent) {
    // Selecting something to copy is no wish to write.
    if ((e.target as Element).closest('a, input') || !getSelection()?.isCollapsed) return;
    onwrite();
  }
  function keys(e: KeyboardEvent) {
    // The keys that act on the task in the list are not meant here.
    if (e.key !== 'Escape' && !e.ctrlKey) e.stopPropagation();
    if (e.key !== 'Enter' || e.target !== e.currentTarget) return;
    e.preventDefault();
    onwrite();
  }
</script>

{#snippet draw(parts: Inline[])}
  {#each parts as p, i (i)}{#if p.kind === 'text'}{p.text}{:else if p.kind === 'code'}<code>{p.text}</code>{:else if p.kind === 'link'}<a
        href={p.href}
        title={p.href}
        onclick={(e) => {
          e.preventDefault();
          void app.run('open_path', { path: p.href });
        }}>{@render draw(p.parts)}</a
      >{:else if p.kind === 'strong'}<strong>{@render draw(p.parts)}</strong>{:else if p.kind === 'em'}<em>{@render draw(p.parts)}</em>{:else if p.kind === 'del'}<del>{@render draw(p.parts)}</del>{/if}{/each}
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="markdown" role="group" aria-label={label} tabindex="0" onclick={click} onkeydown={keys}>
  {#each blocks as b, i (i)}
    {#if b.kind === 'heading'}<p class={['heading', { big: b.level === 1 }]} role="heading" aria-level={Math.min(6, b.level + 2)} dir="auto">{@render draw(b.parts)}</p>
    {:else if b.kind === 'rule'}<hr />
    {:else if b.kind === 'code'}<pre dir="ltr">{b.text}</pre>
    {:else if b.kind === 'list'}
      <ul dir="auto" style:--digits={Math.max(1, ...b.items.map((x) => String(x.mark ?? '').length))}>
        {#each b.items as item (item.line)}
          <li style:margin-inline-start={`${item.depth * 20}px`} class={{ checked: item.checked }}>
            {#if item.checked !== undefined}<input type="checkbox" checked={item.checked} aria-label={plain(item.parts)} onchange={() => onchange(tick(text, item.line))} />
            {:else}<span class="mark" aria-hidden="true">{item.mark ? `${num(item.mark)}.` : '\u2022'}</span>{/if}
            <span class="words own-dir">{@render draw(item.parts)}</span>
          </li>
        {/each}
      </ul>
    {:else}<p class={b.kind} dir="auto">{#each b.lines as line, n (n)}{#if n}<br />{/if}{@render draw(line)}{/each}</p>{/if}
  {/each}
</div>

<style>
  .markdown {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 8px;
    color: var(--text);
    overflow-wrap: anywhere;
    user-select: text;
    cursor: text;
    border-radius: var(--radius-s);
  }
  .heading {
    font-weight: 600;
  }
  .big {
    font-size: var(--size-3);
  }
  li {
    display: flex;
    gap: 8px;
  }
  li + li {
    margin-top: 4px;
  }
  .words {
    flex: 1;
    min-width: 0;
  }
  /* As wide as the widest of them, so that all the texts begin below each
     other. */
  .mark {
    flex: none;
    min-width: calc(var(--digits) * 1ch + 0.5ch);
    text-align: end;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  .checked .words {
    opacity: 0.45;
    text-decoration: line-through;
  }
  input {
    flex: none;
    width: 15px;
    height: 15px;
    margin: 3px 0 0;
    accent-color: var(--primary);
    cursor: pointer;
    transition: scale var(--time-press) var(--spring-press);
  }
  input:hover {
    scale: 1.12;
  }
  input:active {
    scale: 0.8;
    transition: scale var(--quick) var(--ease);
  }
  .quote {
    padding-inline-start: 12px;
    border-inline-start: 3px solid var(--divider);
    color: var(--text-2);
  }
  a {
    color: var(--brand-text);
    text-decoration: underline;
    cursor: pointer;
  }
  code,
  pre {
    font-family: 'Cascadia Mono', Consolas, monospace;
    font-size: 0.92em;
    background: var(--field);
    border-radius: var(--radius-s);
  }
  code {
    padding: 1px 4px;
  }
  pre {
    margin: 0;
    padding: 8px 10px;
    overflow-x: auto;
  }
  hr {
    width: 100%;
    margin: 0;
    border: 0;
    border-top: 1px solid var(--divider);
  }
</style>
