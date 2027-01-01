<script lang="ts">
  // The way around on a phone: the screens used most, a new task in the middle,
  // and all the rest behind the last one.
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { still } from '../lib/motion';
  import { updates } from '../lib/update.svelte';
  import Icon from './Icon.svelte';

  const HERE = ['today', 'calendar', 'habits'] as const;
  /** The place in the bar, where the third is the button for new tasks. */
  const at = $derived.by(() => {
    const i = (HERE as readonly string[]).indexOf(app.route.view);
    return i < 0 ? 4 : i < 2 ? i : 3;
  });

  function go(view: (typeof HERE)[number]) {
    if (app.route.view !== view) return app.go({ view });
    // Pressed again, it goes back to where the screen starts.
    document.querySelector('.scroll')?.scrollTo({ top: 0, behavior: still() ? 'instant' : 'smooth' });
  }
</script>

{#snippet screen(view: (typeof HERE)[number])}
  <button type="button" class="link" aria-current={app.route.view === view ? 'page' : undefined} onclick={() => go(view)}>
    <span><Icon name={view} size={24} /></span>{t(view)}
  </button>
{/snippet}

<nav class="dock" style:--at={at}>
  <i class="pill"></i>
  {@render screen('today')}
  {@render screen('calendar')}
  <button type="button" class="new" aria-label={t('add.label')} onclick={() => (app.adding = true)}><span><Icon name="plus" size={28} /></span></button>
  {@render screen('habits')}
  <button type="button" class="link" aria-current={at === 4 ? 'page' : undefined} aria-haspopup="dialog" onclick={() => (app.more = true)}>
    <span class={{ news: updates.ready }}><Icon name="sidebar" size={24} /></span>{t('task.more')}
  </button>
</nav>

<style>
  .dock {
    position: relative;
    z-index: 5;
    flex: none;
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    height: var(--dock);
    padding-inline: var(--space-2);
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
  :global([data-keyboard]) .dock {
    visibility: hidden;
  }
  :global([data-typing]) .dock {
    display: none;
  }
  button {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 2px;
    min-width: 0;
    font-size: var(--size-0);
    line-height: var(--high-0);
    white-space: nowrap;
    color: var(--text-2);
    transition: color var(--smooth) var(--ease);
  }
  span {
    display: grid;
    place-items: center;
    height: 32px;
    transition: scale var(--time-press) var(--spring-press);
  }
  button:active span {
    scale: 0.86;
    transition: scale var(--quick) var(--ease);
  }
  .link[aria-current] {
    font-weight: 600;
    color: var(--text-strong);
  }
  .link[aria-current] span {
    color: var(--brand-text);
  }
  /* It stands behind the icon of the screen that is open. */
  .pill {
    /* It may lie over the button it marks. */
    pointer-events: none;
    position: absolute;
    inset-block-start: calc((var(--dock) - 1px - 34px - var(--high-0)) / 2);
    inset-inline-start: var(--space-2);
    width: calc((100% - 2 * var(--space-2)) / 5);
    height: 32px;
    translate: calc(var(--way, 1) * var(--at) * 100%) 0;
    transition: translate var(--time-slide) var(--spring-slide);
  }
  :global([dir='rtl']) .pill {
    --way: -1;
  }
  .pill::before {
    content: '';
    position: absolute;
    inset-block: 0;
    left: calc(50% - 28px);
    width: 56px;
    border-radius: 16px;
    background: var(--nav-here);
  }
  /* A new version of the app waits there. */
  .news {
    position: relative;
  }
  .news::after {
    content: '';
    position: absolute;
    inset-block-start: 5px;
    inset-inline-end: -4px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--brand);
    transition: scale var(--time-slide) var(--spring-slide);
    @starting-style {
      scale: 0;
    }
  }
  .new span {
    width: 52px;
    height: 44px;
    border-radius: 16px;
    background: var(--primary);
    color: var(--on-primary);
    box-shadow: var(--shadow-1);
  }
</style>
