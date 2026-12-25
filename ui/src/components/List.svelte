<script lang="ts">
  // Every screen that is a list of tasks under headings.
  import { untrack } from 'svelte';
  import type { Task } from '../lib/api';
  import { app, type Group } from '../lib/app.svelte';
  import { pull } from '../lib/drag';
  import { finish } from '../lib/finish';
  import { flow, putDown } from '../lib/flow.svelte';
  import { sectionMenu } from '../lib/places';
  import { clockTime, dayText, duration, locale, num, t, when, type Key } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import Rows from './Rows.svelte';

  const here = $derived(app.route.view === 'today');
  const ready = $derived(here || !!app.page);
  const left = $derived(
    here
      ? app.today.totals.left_min
      : (app.page ?? []).reduce((sum, x) => sum + (x.done ? 0 : Math.max(0, (x.estimate_min ?? 0) - (x.spent_min ?? 0))), 0),
  );
  const folded = (g: Group) => !!g.title && app.closed.has(g.key);
  const open = $derived(app.groups.some((g) => g.key !== 'done'));
  /** The clock time at which the work left would be finished. */
  let now = $state(Date.now());
  const end = $derived(finish(app.today.tasks, left, now));
  const until = $derived.by(() => {
    const d = new Date(end.at);
    const [day, today] = [dayText(d), dayText(new Date(now))];
    const time = clockTime(d.getHours() * 60 + d.getMinutes());
    return day === today ? num(time) : when(`${day}T${time}`, today);
  });
  $effect(() => {
    if (!here || left <= 0) return;
    let timer = 0;
    // One look at the clock when the time shown is due to change, and none
    // while nobody sees it.
    const look = () => {
      clearTimeout(timer);
      if (document.hidden) return;
      now = Date.now();
      const wait = untrack(() => end.slack);
      timer = window.setTimeout(look, Math.min(wait, 3600000) + 60050 - (now % 60000));
    };
    void app.today;
    look();
    document.addEventListener('visibilitychange', look);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', look);
    };
  });

  // Dragging. The row follows the pointer and the others make room; the order
  // is only changed, once, when it is dropped.
  const ROW = 55;
  let drag = $state<{ id: string; group: string; from: number; to: number; dy: number } | null>(null);
  const dragging = $derived(!!drag);

  // Rows, headings and what is below them glide to their places, whatever the
  // reason. A task that is done goes down to the others that are.
  let lists = $state<HTMLElement>();
  flow(
    () => lists,
    'li, h2, .finish, .empty',
    () => {
      void [app.groups, app.closed, app.today.done, dragging];
      return [app.route, ready, locale.language];
    },
  );

  function grab(e: PointerEvent, group: Group, id: string, from: number) {
    if (e.button !== 0 || (e.target as Element).closest('button')) return;
    const startY = e.clientY;
    const el = e.currentTarget as HTMLElement;
    const { tasks } = group;
    const last = tasks.length - 1;
    const page = el.closest('.scroll')!;
    const scrolled = page.scrollTop;
    let y = startY;
    let frame = 0;
    /** Not far out of the list, which would make the page longer. */
    const follow = () => {
      const dy = Math.max(-(from + 1) * ROW, Math.min((last - from + 1) * ROW, y - startY + page.scrollTop - scrolled));
      drag = { id, group: group.key, from, dy, to: Math.max(0, Math.min(last, from + Math.round(dy / ROW))) };
    };
    const scroll = () => {
      frame = requestAnimationFrame(scroll);
      const { top, bottom } = page.getBoundingClientRect();
      page.scrollTop += pull(y, top, bottom);
    };
    const moved = (m: PointerEvent) => {
      y = m.clientY;
      if (!drag) {
        if (Math.abs(y - startY) < 5) return;
        el.setPointerCapture(e.pointerId);
        page.addEventListener('scroll', follow);
        frame = requestAnimationFrame(scroll);
      }
      follow();
    };
    const stop = async (u: Event) => {
      window.removeEventListener('pointermove', moved);
      window.removeEventListener('pointerup', stop);
      window.removeEventListener('pointercancel', stop);
      window.removeEventListener('keydown', cancel, true);
      page.removeEventListener('scroll', follow);
      cancelAnimationFrame(frame);
      if (!drag) return;
      const { to } = drag;
      // The click that ends a drag must not open the task.
      // It does not always come, and the next real one must get through.
      const swallow = (c: Event) => c.stopPropagation();
      window.addEventListener('click', swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener('click', swallow, true), 50);
      const others = tasks.filter((x) => x.id !== id);
      const stays = u.type !== 'pointerup' || to === from;
      putDown(id, el.closest('li')!.getBoundingClientRect(), () => {
        if (!stays) app.reorder([...others.slice(0, to), tasks[from], ...others.slice(to)]);
        drag = null;
      });
      if (!stays) await place(group, id, others, to);
    };
    const cancel = (k: KeyboardEvent) => k.key === 'Escape' && (k.stopPropagation(), stop(new Event('pointercancel')));
    window.addEventListener('pointermove', moved);
    window.addEventListener('pointerup', stop);
    window.addEventListener('pointercancel', stop);
    window.addEventListener('keydown', cancel, true);
  }

  const place = (group: Group, id: string, others: Task[], to: number) =>
    app.update(id, { position: { in: group.sort, ...(to === 0 ? { before: others[0].id } : { after: others[to - 1].id }) } });

  /** Alt+Up and Alt+Down. */
  export function shift(id: string, by: number) {
    const group = app.groups.find((g) => g.sort && g.tasks.some((x) => x.id === id));
    if (!group) return;
    const to = group.tasks.findIndex((x) => x.id === id) + by;
    if (to < 0 || to >= group.tasks.length) return;
    void place(group, id, group.tasks.filter((x) => x.id !== id), to);
  }

  function shiftOf(group: string, i: number, id: string): string | undefined {
    if (drag?.group !== group) return undefined;
    if (id === drag.id) return `translateY(${drag.dy}px)`;
    if (i > drag.from && i <= drag.to) return `translateY(${-ROW}px)`;
    if (i < drag.from && i >= drag.to) return `translateY(${ROW}px)`;
    return undefined;
  }
</script>

{#snippet figure(label: string, value: string)}
  <span>{label}<strong>{value}</strong></span>
{/snippet}

<div class="page">
  {#if left > 0 || (here && app.today.totals.spent_min > 0)}<div class="status">
    {@render figure(t('status.left'), duration(left))}
    {#if here}
      {@render figure(t('status.worked'), duration(app.today.totals.spent_min))}
      {#if app.today.totals.without_break_min}{@render figure(t('status.withoutBreak'), duration(app.today.totals.without_break_min))}{/if}
      {#if left > 0}{@render figure(t('status.until'), until)}{/if}
    {/if}
  </div>{/if}

  <div data-tasks bind:this={lists}>
    {#if ready && !open}
      <div class="empty">
        <svg viewBox="0 0 96 72" width="96" height="72" aria-hidden="true">
          <path class="sun" d="M28 46a20 20 0 0 1 40 0ZM48 8v10M20.700 18.700l7 7M75.300 18.700l-7 7M10 46h8M78 46h8" />
          <path class="water" d="M8 56h80M22 66h52" />
        </svg>
        <p class="lead">{t(here && app.today.done.length ? 'day.finished' : (`empty.${app.route.view}` as Key))}</p>
        {#if !here || !app.today.done.length}
          {#if here}<p>{t('empty.body')}</p>{/if}
          <button type="button" class="button primary" onclick={() => (app.adding = true)}>{t(here ? 'empty.add' : 'add.label')}</button>
        {/if}
      </div>
    {/if}

    {#each app.groups as g (app.route.view + g.key)}
      <section aria-label={g.title ?? t('task.list')} data-group={g.key}>
        {#if g.title}
          <h2>
            <button type="button" aria-expanded={!folded(g)} onclick={() => app.fold(g.key)}>
              <i class={{ closed: folded(g) }}><Icon name="down" /></i><span class="own-dir">{g.title}</span><small>{num(g.tasks.length)}</small>
            </button>
            {#if g.section}<Menu items={sectionMenu(g.section)} label={t('section')} class="icon-button" end><Icon name="more" /></Menu>{/if}
          </h2>
        {/if}
        {#if !folded(g)}
          {#if g.sort}
            <Rows tasks={g.tasks} held={drag?.group === g.key ? drag.id : null} ongrab={(e, id, i) => grab(e, g, id, i)} offset={(i, id) => shiftOf(g.key, i, id)} />
          {:else}<Rows tasks={g.tasks} />{/if}
        {/if}
      </section>
    {/each}
    {#if here && app.today.done.length}
      <div class="finish">
        <button type="button" class="button" onclick={() => app.run('archive_done')}><Icon name="archive" size={18} />{t('archive.do')}</button>
        <button type="button" class="button" onclick={() => app.go({ view: 'endday' })}><Icon name="endday" size={18} />{t('endday')}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-block: var(--space-1) 80px;
    padding-inline: var(--space-4) var(--page-end);
    container-type: inline-size;
  }
  .status {
    display: flex;
    gap: var(--space-2) var(--space-6);
    margin-bottom: var(--space-3);
    padding-inline-start: var(--indent);
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .status span {
    display: grid;
    white-space: nowrap;
  }
  .status strong {
    font-size: var(--size-2);
    font-weight: 600;
    line-height: var(--high-2);
    color: var(--text);
  }
  /* Four of them stand two by two, where they do not fit into one line. */
  @container (max-width: 480px) {
    .status {
      gap: var(--space-2) var(--space-5);
    }
    .status:has(:nth-child(4)) {
      display: grid;
      grid-template-columns: repeat(2, max-content);
    }
  }
  h2 {
    display: flex;
    align-items: center;
    font: inherit;
    color: var(--text-2);
  }
  section + section h2 {
    margin-top: var(--space-3);
  }
  h2 > button:first-child {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    height: 44px;
    font-weight: 600;
  }
  h2 small {
    margin-inline-start: calc(-1 * var(--space-1));
    font-size: var(--size-1);
    font-weight: 400;
  }
  h2 > button:first-child:hover {
    color: var(--text-strong);
  }
  i {
    transition: transform var(--time-slide) var(--spring-slide);
  }
  .closed {
    transform: rotate(-90deg);
  }
  :global([dir='rtl']) .closed {
    transform: rotate(90deg);
  }
  .finish {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
    padding-top: var(--space-6);
  }
  .empty {
    text-wrap: balance;
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    padding: 56px var(--space-4) 40px;
    text-align: center;
    color: var(--text-2);
  }
  .empty svg {
    margin-bottom: var(--space-2);
    fill: none;
    stroke-width: 4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .sun {
    stroke: var(--warning);
  }
  .water {
    stroke: var(--primary);
  }
  .lead {
    font-size: var(--size-5);
    line-height: var(--high-5);
    color: var(--text);
  }
  .empty .button {
    margin-top: var(--space-4);
  }
</style>
