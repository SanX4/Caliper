<script lang="ts">
  // Days near by first, then words ("friday 10:00"), then a month to click in.
  import { rpc } from '../lib/api';
  import { addDays, dayNumber, monthTitle, parseDay, parts, t, timeOf, weekdayName, when } from '../lib/i18n.svelte';
  import { app } from '../lib/app.svelte';
  import { turnPart } from '../lib/turnPage';
  import Icon, { type IconName } from './Icon.svelte';

  let { value, onpick }: { value?: string; onpick: (value: string | null) => void } = $props();

  // svelte-ignore state_referenced_locally
  let shown = $state((value ?? app.today.day).slice(0, 10));
  let text = $state('');
  let read = $state<string | null>(null);
  let wrong = $state(false);

  const days = $derived.by(() => {
    const first = addDays(shown, 1 - parts(shown).day);
    const before = (parseDay(first).getDay() - app.settings.week_start + 7) % 7;
    return Array.from({ length: 42 }, (_, i) => addDays(first, i - before));
  });
  const month = $derived(parts(shown).month);

  let asked = 0;
  async function parse() {
    const mine = ++asked;
    wrong = false;
    if (!text.trim()) return (read = null);
    type Moment = { due?: { date: string; time?: string } };
    const p = await rpc<Moment>('parse_quick_add', { text: 'x @' + text.trim() }).catch(() => ({}) as Moment);
    if (mine !== asked) return;
    read = p.due ? p.due.date + (p.due.time ? 'T' + p.due.time.slice(0, 5) : '') : null;
    return read;
  }
  async function submit(e: Event) {
    e.preventDefault();
    await parse();
    if (read) onpick(read);
    else wrong = !!text.trim();
  }

  /** Changing the day keeps the time. */
  const pick = (day: string) => onpick(value && timeOf(value) ? `${day}T${timeOf(value)}` : day);
  let name = $state<HTMLElement>();
  let grid = $state<HTMLElement>();
  /** The next month comes from where the language goes on. */
  const turn = (by: number) => turnPart([grid, name], () => (shown = addDays(addDays(shown, 1 - parts(shown).day), by > 0 ? 31 : -1)), { x: 28 * by });
</script>

{#snippet tile(icon: IconName, label: string, day: string | null)}
  <button type="button" class={{ press: true, here: day && day === value?.slice(0, 10) }} disabled={!day && !value} onclick={() => (day ? pick(day) : onpick(null))}>
    <Icon name={icon} /><span class="cut">{label}</span>
  </button>
{/snippet}

<div class="picker">
  <div class="quick">
    {@render tile('today', t('today'), app.today.day)}
    {@render tile('tomorrow', t('tomorrow'), addDays(app.today.day, 1))}
    {@render tile('nextWeek', t('nextWeek'), addDays(app.today.day, 7))}
    {@render tile('clear', t('noDate'), null)}
  </div>

  <form onsubmit={submit}>
    <input class="field own-dir" bind:value={text} oninput={parse} placeholder={t('date.placeholder')} aria-label={t('date')} aria-invalid={wrong} />
    {#if wrong}<p class="note bad">{t('date.unreadable')}</p>
    {:else if read}<p class="note">{when(read, app.today.day)}</p>{/if}
  </form>

  <div class="month">
    <div class="stage"><span bind:this={name}>{monthTitle(shown)}</span></div>
    <button type="button" class="icon-button" aria-label={t('date.previous')} onclick={() => turn(-1)}><Icon name="back" /></button>
    <button type="button" class="icon-button" aria-label={t('date.next')} onclick={() => turn(1)}><Icon name="forward" /></button>
  </div>
  <div class="grid">
    {#each days.slice(0, 7) as day (weekdayName(day) + parseDay(day).getDay())}<span class="name">{weekdayName(day)}</span>{/each}
  </div>
  <div class="stage">
    <div class="grid" bind:this={grid}>
      {#each days as day (day)}
        <button
          type="button"
          class={{ other: parts(day).month !== month, today: day === app.today.day, chosen: day === value?.slice(0, 10) }}
          onclick={() => pick(day)}><span>{dayNumber(day)}</span></button
        >
      {/each}
    </div>
  </div>
</div>

<style>
  .picker {
    width: min(360px, calc(100vw - 16px));
    padding: 0 var(--space-2);
  }
  .quick {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-1);
  }
  .quick button {
    display: grid;
    justify-items: center;
    gap: var(--space-1);
    padding: var(--space-2) 2px;
    border-radius: var(--radius);
    font-size: var(--size-1);
    line-height: var(--high-0);
  }
  .quick button:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .quick .cut {
    max-width: 100%;
  }
  .quick .here {
    background: var(--selected);
    color: var(--text-strong);
    font-weight: 500;
  }
  form {
    padding: var(--space-3) var(--space-1) var(--space-2);
  }
  .note {
    padding: 6px 2px 0;
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .bad {
    color: var(--danger-text);
  }
  .month {
    display: flex;
    align-items: center;
    padding-inline-start: var(--space-2);
    font-weight: 600;
  }
  .month .stage {
    flex: 1;
  }
  .month span {
    display: block;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    text-align: center;
  }
  .name {
    font-size: var(--size-1);
    color: var(--text-2);
    line-height: 26px;
  }
  .grid button {
    display: grid;
    place-items: center;
    height: 36px;
  }
  .grid button:focus-visible {
    outline: none;
  }
  .grid button span {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    transition:
      background-color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .grid button:hover span {
    background: var(--hover);
    transition-duration: 0ms, var(--time-press);
  }
  .grid button:active span {
    scale: 0.86;
    transition-duration: 0ms, var(--quick);
  }
  .grid button:focus-visible span {
    outline: 2px solid var(--brand);
  }
  .other {
    color: var(--text-2);
    opacity: 0.6;
  }
  .grid .today span {
    font-weight: 700;
    box-shadow: inset 0 0 0 1px var(--text-2);
  }
  .grid .chosen span {
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 600;
    box-shadow: none;
  }
  :global([data-phone]) {
    .picker {
      width: auto;
      padding: 0 var(--space-3) var(--space-2);
      touch-action: pan-y;
    }
    .grid button {
      height: 44px;
    }
    .grid button span {
      width: 40px;
      height: 40px;
    }
  }
</style>
