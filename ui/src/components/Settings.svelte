<script lang="ts">
  import { rpc, type Settings } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { onPhone } from '../lib/host';
  import { clockTime, languageName, num, productName, productVersion, t, weekdayNames, type Key } from '../lib/i18n.svelte';
  import Backups from './Backups.svelte';
  import Phones from './Phones.svelte';
  import Updates from './Updates.svelte';
  import Ringing from './Ringing.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import NumberField from './NumberField.svelte';
  import Segments from './Segments.svelte';
  import Switch from './Switch.svelte';

  const s = $derived(app.settings);
  const names = $derived(weekdayNames());
  const hour = (h: number) => num(clockTime(h * 60));

  const SOURCE = 'https://github.com/SanX4/Caliper';

  type Length = 'focus_min' | 'break_min' | 'long_break_min' | 'break_after_min' | 'idle_min' | 'still_busy_min';
  type Shortcut = 'shortcut_show' | 'shortcut_add';
  let recording = $state<Shortcut | null>(null);
  let taken = $state<string[]>([]);
  let autostart = $state(false);
  if (!onPhone) void rpc<{ on: boolean }>('autostart').then((r) => (autostart = r.on), () => {});

  const KEYS: [string, Key][] = [
    ['N', 'add.label'],
    ['Ctrl+K', 'key.search'],
    ['Ctrl+B', 'sidebar.toggle'],
    ['Space', 'key.done'],
    ['Enter', 'key.open'],
    ['T', 'key.timer'],
    ['Alt+\u2191\u2193', 'key.move'],
    ['Del', 'key.delete'],
    ['Ctrl+Z', 'undo.last'],
    ['Ctrl+Y', 'redo'],
  ];

  async function startWithWindows(box: HTMLInputElement) {
    autostart = (await app.run<{ on: boolean }>('autostart', { on: box.checked }))?.on ?? autostart;
    // Windows may have refused.
    box.checked = autostart;
  }

  async function record(e: KeyboardEvent, key: Shortcut) {
    if (recording !== key) return;
    if (e.key === 'Tab') return void (recording = null);
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape') return void (recording = null);
    // By the place on the keyboard, whatever the layout.
    const name = /^(?:Key([A-Z])|Digit(\d)|(F\d{1,2})|(Space))$/.exec(e.code)?.slice(1).find((x) => x);
    const clear = e.key === 'Backspace' || e.key === 'Delete';
    if (!clear && !(name && (e.ctrlKey || e.altKey))) return;
    recording = null;
    const value = clear ? null : [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', name].filter((x) => x).join('+');
    taken = (await app.set({ [key]: value }))?.taken ?? [];
  }

</script>

{#snippet choice<K extends 'theme' | 'language' | 'calendar'>(key: K, label: string, options: [Settings[K], string][])}
  <div class="row">
    <span class="label">{label}</span>
    <!-- Languages keep their sides, whichever is on. -->
    <Segments {label} {options} value={s[key]} onchange={(value) => app.set({ [key]: value })} turns={key} dir={key === 'language' ? 'ltr' : undefined} />
  </div>
{/snippet}

{#snippet toggle(key: 'widget' | 'reduce_motion' | 'low_memory' | 'remind_at_start', label: string, hint: string)}
  <label class="row">
    <span class="label">{label}<small>{hint}</small></span>
    <Switch checked={s[key]} onchange={(box) => app.set({ [key]: box.checked })} />
  </label>
{/snippet}

{#snippet length(key: Length, label: string, hint = '')}
  <label class="row">
    <span class="label">{label}{#if hint}<small>{hint}</small>{/if}</span>
    <span class="amount"><NumberField min={hint ? 0 : 1} max={240} width={64} value={s[key]} onchange={(n) => app.set({ [key]: n })} />{t('settings.minutes')}</span>
  </label>
{/snippet}

{#snippet shortcut(key: Shortcut, label: string)}
  <div class="row">
    <span class="label">{label}{#if taken.includes(key)}<small class="bad" role="alert">{t('settings.shortcut.taken')}</small>{:else if recording === key}<small>{t('settings.shortcut.hint')}</small>{/if}</span>
    <button type="button" class={['button', 'keys', { recording: recording === key }]} aria-label={label} onclick={() => (recording = recording === key ? null : key)} onkeydown={(e) => record(e, key)} onblur={() => (recording = null)}>
      {#if recording === key}{t('settings.shortcut.press')}{:else if s[key]}<kbd dir="ltr">{s[key]}</kbd>{:else}{t('settings.shortcut.unset')}{/if}
    </button>
  </div>
{/snippet}

<div class="page">
  <section>
    <h2>{t('settings.general')}</h2>
    {@render choice('theme', t('theme'), [['system', t(onPhone ? 'theme.system.phone' : 'theme.system')], ['light', t('theme.light')], ['dark', t('theme.dark')]])}
    {@render choice('language', t('language'), [['en', languageName('en')], ['fa', languageName('fa')]])}
    {@render choice('calendar', t('calendar'), [['jalali', t('calendar.jalali')], ['gregorian', t('calendar.gregorian')]])}
    <div class="row">
      <span class="label">{t('settings.weekStart')}</span>
      <Menu items={[6, 0, 1].map((d) => ({ label: names[d], checked: s.week_start === d, run: () => app.set({ week_start: d }) }))} label={t('settings.weekStart')} class="button" end>{names[s.week_start]}<Icon name="down" size={18} /></Menu>
    </div>
    <div class="row">
      <span class="label">{t('settings.dayStart')}<small>{t('settings.dayStart.hint')}</small></span>
      <Menu items={[0, 1, 2, 3, 4, 5, 6].map((h) => ({ label: hour(h), checked: s.day_start_hour === h, run: () => app.set({ day_start_hour: h }) }))} label={t('settings.dayStart')} class="button" end>{hour(s.day_start_hour)}<Icon name="down" size={18} /></Menu>
    </div>
    <div class="row">
      <span class="label">{t('settings.dayFirst')}</span>
      <Segments label={t('settings.dayFirst')} options={[[true, t('settings.dayFirst.day')], [false, t('settings.dayFirst.month')]]} value={s.day_first} onchange={(first) => app.set({ day_first: first })} />
    </div>
    {#if !onPhone}<label class="row">
      <span class="label">{t('settings.autostart')}<small>{t('settings.autostart.hint')}</small></span>
      <Switch checked={autostart} onchange={startWithWindows} />
    </label>
    {@render toggle('widget', t('settings.widget'), t('settings.widget.hint'))}{/if}
    {@render toggle('reduce_motion', t('reduceMotion'), t('reduceMotion.hint'))}
    {#if !onPhone}{@render toggle('low_memory', t('lowMemory'), t('lowMemory.hint'))}{/if}
  </section>

  <section>
    <h2>{t('settings.reminders')}</h2>
    {@render toggle('remind_at_start', t('settings.remind'), t('settings.remind.hint'))}
    {@render length('break_after_min', t('settings.breakAfter'), t('settings.breakAfter.hint'))}
    {#if onPhone}{@render length('still_busy_min', t('settings.busy'), t('settings.busy.hint'))}<Ringing />
    {:else}{@render length('idle_min', t('settings.idle'), t('settings.idle.hint'))}{/if}
  </section>

  <section>
    <h2>{t('focus')}</h2>
    {@render length('focus_min', t('settings.focusLength'))}
    {@render length('break_min', t('settings.breakLength'))}
    {@render length('long_break_min', t('settings.longBreak'))}
  </section>

  {#if !onPhone}<Phones />{/if}
  <Backups />

  {#if !onPhone}<section>
    <h2>{t('settings.shortcuts')}</h2>
    {@render shortcut('shortcut_show', t('settings.shortcut.show'))}
    {@render shortcut('shortcut_add', t('settings.shortcut.add'))}
  </section>

  <section>
    <h2>{t('settings.inApp')}</h2>
    {#each KEYS as [keys, label] (keys)}
      <div class="row small"><span class="label">{t(label)}</span><kbd dir="ltr">{keys}</kbd></div>
    {/each}
  </section>{/if}

  <Updates />
  <section>
    <h2>{t('about')}</h2>
    <div class="row">
      <span class="label"><span><bdi>{productName} {productVersion}</bdi></span><small>{t('about.license')}</small></span>
      <button type="button" class="button" onclick={() => app.openPath(SOURCE)}>{t('about.source')}</button>
    </div>
  </section>
</div>

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-bottom: 80px;
    padding-inline: var(--space-4) var(--page-end);
  }
  .page :global(section) {
    padding-top: var(--space-4);
    padding-bottom: var(--space-4);
  }
  .page :global(h2) {
    padding: 0 0 var(--space-2);
    font-size: var(--size-3);
    font-weight: 600;
    line-height: var(--high-3);
    color: var(--text-strong);
  }
  .page :global(.row) {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--space-1) var(--space-5);
    min-height: 56px;
    padding: var(--space-2) 0;
    border-top: 1px solid var(--line);
  }
  .page :global(.small) {
    min-height: 44px;
  }
  .page :global(.label) {
    flex: 1 1 auto;
    display: grid;
  }
  .page :global(small) {
    font-size: var(--size-1);
    line-height: var(--high-1);
    color: var(--text-2);
  }
  .page :global(.label:has(small)) {
    flex-basis: 200px;
  }
  /* What is chosen stays beside what it is about, as long as a word fits. */
  :global([data-phone]) .page :global(.label) {
    flex: 1 1 0;
    min-width: min-content;
  }
  .amount {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-2);
  }
  .amount :global(.field) {
    color: var(--text);
  }
  .bad {
    color: var(--danger-text);
  }
  .keys {
    min-width: 132px;
  }
  .recording {
    border-color: var(--brand);
    color: var(--text-2);
  }
  kbd {
    font: inherit;
    font-size: 13px;
  }
  .small kbd {
    padding: 2px var(--space-2);
    border-radius: var(--radius-s);
    background: var(--field-hover);
    font-size: var(--size-1);
  }
</style>
