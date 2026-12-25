<script lang="ts">
  // One task, one clock. The session itself runs in the backend, so it goes on
  // while the window is closed.
  import type { Focus, FocusMode } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { num, t, type Key } from '../lib/i18n.svelte';
  import { turnPart } from '../lib/turnPage';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import NumberField from './NumberField.svelte';
  import PlayPause from './PlayPause.svelte';
  import Segments from './Segments.svelte';

  const MODES: FocusMode[] = ['pomodoro', 'flowtime', 'countdown'];
  let mode = $state<FocusMode>('pomodoro');
  let minutes = $state(app.settings.focus_min);
  /** Undefined until chosen: then the running task, or the next one. */
  let chosen = $state<string | null>();

  const f = $derived(app.focus);
  const open = $derived([...app.today.tasks, ...app.today.overdue]);
  const taskId = $derived(f.active ? f.task_id : chosen === undefined ? (app.timer.task_id ?? app.next?.id ?? null) : chosen);
  const title = $derived(open.find((x) => x.id === taskId)?.title ?? (taskId && taskId === app.timer.task_id ? app.timer.title : undefined));
  const tasks = $derived.by((): MenuItem[] => [
    { label: t('focus.noTask'), checked: !taskId, run: () => (chosen = null) },
    ...open.slice(0, 12).map((x) => ({ label: x.title, checked: x.id === taskId, run: () => void (chosen = x.id) })),
  ]);

  let now = $state(Date.now());
  $effect(() => {
    if (!f.active || f.paused) return;
    now = Date.now();
    let timer = 0;
    const tick = () => {
      clearInterval(timer);
      now = Date.now();
      // Nobody sees the seconds of a hidden window.
      if (!document.hidden) timer = window.setInterval(() => (now = Date.now()), 1000);
    };
    tick();
    document.addEventListener('visibilitychange', tick);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', tick);
    };
  });

  const elapsed = $derived((f.elapsed_ms ?? 0) + (f.active && !f.paused ? Math.max(0, now - (f.at_ms ?? now)) : 0));
  const length = $derived(f.active ? (f.length_ms ?? 0) : mode === 'flowtime' ? 0 : (minutes || 0) * 60000);
  const over = $derived(f.active && !!length && elapsed >= length);
  const shown = $derived(length ? Math.max(0, length - (f.active ? elapsed : 0)) : elapsed);
  const part = $derived(!f.active ? 0 : length ? Math.min(1, elapsed / length) : 1);
  const clock = $derived.by(() => {
    // Counting down, a started second still counts; counting up it does not.
    const s = length ? Math.ceil(shown / 1000) : Math.floor(shown / 1000);
    const two = (n: number) => String(n).padStart(2, '0');
    const h = Math.floor(s / 3600);
    return num(h ? `${h}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${two(Math.floor(s / 60))}:${two(s % 60)}`);
  });

  const say = $derived(t(!f.active ? 'focus.start' : f.paused ? 'focus.resume' : 'focus.pause'));

  let head = $state<HTMLElement>();
  let foot = $state<HTMLElement>();
  let sweeping = $state(false);
  async function act(action: string, more: object = {}) {
    const reply = await app.run<Focus>('focus', { action, ...more });
    if (!reply) return;
    if (action === 'pause' || action === 'resume') return void (app.focus = reply);
    // The ring runs to its new place, once. After that it goes by the second.
    sweeping = true;
    setTimeout(() => (sweeping = false), 700);
    turnPart([head, foot], () => (app.focus = reply), { y: 8 });
  }
  const start = () => act('start', { mode, ...(mode !== 'flowtime' && { minutes }), ...(taskId && { task: taskId }) });
  function choose(m: FocusMode) {
    mode = m;
    minutes = m === 'pomodoro' ? app.settings.focus_min : minutes;
  }
</script>

<div class={['focus', { resting: f.active && f.phase === 'break' }]}>
  <div class="part">
    <div class="head" bind:this={head}>
      {#if !f.active}
        <Segments label={t('focus')} options={MODES.map((m) => [m, t(`focus.${m}`)])} value={mode} onchange={choose} />
        <p class="hint">{t(`focus.${mode}.hint` as Key)}</p>
      {:else}
        <p class="phase" role="status">{over ? t(f.phase === 'work' ? 'focus.workOver' : 'focus.breakOver') : t(f.phase === 'work' ? 'focus.work' : 'focus.break')}</p>
        <p class="hint">{f.mode === 'pomodoro' ? t('focus.round', { n: (f.rounds ?? 0) + (f.phase === 'work' ? 1 : 0) }) : t(`focus.${f.mode!}`)}</p>
      {/if}
    </div>
  </div>

  <div class="dial">
    <svg viewBox="0 0 240 240" aria-hidden="true">
      <circle class="track" cx="120" cy="120" r="112" />
      <circle class={['done', { sweeping }]} cx="120" cy="120" r="112" pathLength="1" stroke-dasharray={`${part} 1`} />
    </svg>
    <span class="clock figures" dir="ltr" role="timer">{clock}</span>
    {#if !f.active && mode !== 'flowtime'}
      <label>
        <NumberField live width={64} min={1} max={240} value={minutes} label={t('focus.length')} onchange={(n) => (minutes = n)} />
        {t('focus.length')}
      </label>
    {/if}
  </div>

  <div class="part">
    <div class="foot" bind:this={foot}>
      {#if f.active}
        {#if title}<p class="task own-dir">{title}</p>{/if}
      {:else}
        <Menu items={tasks} label={t('task.list')} class="task-choice press"><span class="cut own-dir">{title ?? t('focus.noTask')}</span><Icon name="down" /></Menu>
      {/if}
    </div>
  </div>

  <div class="buttons">
    {#if f.active}
      <button type="button" class="icon-button big" style:--from="44px" aria-label={t('focus.end')} title={t('focus.end')} onclick={() => act('stop')}><Icon name="stop" size={28} /></button>
    {/if}
    {#if over}
      <button type="button" class="button primary" onclick={() => act('next')}>{t(f.phase === 'work' ? 'focus.startBreak' : 'focus.startWork')}</button>
    {:else}
      <button type="button" class="round" disabled={!f.active && mode !== 'flowtime' && !(minutes >= 1 && minutes <= 240)} aria-label={say} title={say} onclick={() => (!f.active ? start() : act(f.paused ? 'resume' : 'pause'))}><PlayPause playing={f.active && !f.paused} size={36} /></button>
    {/if}
    {#if f.active}
      <button type="button" class="icon-button big skip" style:--from="-44px" aria-label={t(f.phase === 'work' ? 'focus.startBreak' : 'focus.startWork')} title={t(f.phase === 'work' ? 'focus.startBreak' : 'focus.startWork')} onclick={() => act('next')}><Icon name="skip" size={28} /></button>
    {/if}
  </div>
</div>

<style>
  .focus {
    --tone: var(--running);
    min-height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-4) var(--space-7);
    text-align: center;
  }
  .resting {
    --tone: var(--primary);
  }
  .part {
    position: relative;
    width: 100%;
  }
  /* The dial stays where it is, whatever stands above and below it. */
  .head,
  .foot {
    display: grid;
    /* A long name is cut off and stays in the middle. */
    grid-template-columns: minmax(0, 1fr);
    justify-items: center;
    align-content: center;
    gap: var(--space-2);
    min-height: calc(var(--control) + var(--space-2) + var(--high-2));
  }
  .foot {
    min-height: 40px;
  }
  .hint {
    color: var(--text-2);
  }
  .phase {
    font-size: var(--size-5);
    font-weight: 600;
    line-height: var(--control);
  }
  .dial {
    position: relative;
    display: grid;
    place-content: center;
    justify-items: center;
    width: 240px;
    height: 240px;
    margin: var(--space-4) 0;
  }
  svg {
    position: absolute;
    inset: 0;
    transform: rotate(-90deg);
    fill: none;
    stroke-width: 8;
  }
  .track {
    stroke: var(--divider);
  }
  .done {
    stroke: var(--tone);
    transition: stroke var(--enter) var(--ease);
  }
  .sweeping {
    transition:
      stroke var(--enter) var(--ease),
      stroke-dasharray var(--time-settle) var(--spring-settle);
  }
  .clock {
    font-size: 52px;
    font-weight: 600;
    line-height: 64px;
    /* Equal widths leave a lot of air around the small zero of Persian. */
    letter-spacing: -0.02em;
  }
  :global([lang='fa']) .clock {
    letter-spacing: -0.09em;
    padding-inline-end: 0.09em;
  }
  /* Below the clock, which stays in the middle. */
  label {
    position: absolute;
    inset: calc(50% + 40px) 0 auto;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    color: var(--text-2);
  }
  label :global(.field) {
    height: 32px;
    padding: 0 var(--space-2);
  }
  .task {
    max-width: 480px;
    font-size: var(--size-4);
    line-height: var(--high-4);
  }
  .focus :global(.task-choice) {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    max-width: min(420px, 100%);
    height: 40px;
    padding-inline: var(--space-4) var(--space-2);
    border-radius: var(--radius);
    font-size: var(--size-3);
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: var(--space-5);
    min-height: 72px;
    margin-top: var(--space-2);
  }
  .round {
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    border-radius: 50%;
    background: var(--tone);
    color: var(--on-running);
    box-shadow: var(--shadow-2);
    transition:
      scale var(--time-press) var(--spring-press),
      background-color var(--enter) var(--ease),
      opacity var(--smooth) var(--ease);
  }
  .round:hover {
    scale: 1.05;
  }
  .round:active {
    scale: 0.93;
    transition: scale var(--quick) var(--ease);
  }
  .round:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .big {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    transition:
      scale var(--time-press) var(--spring-press),
      translate var(--time-open) var(--spring-open),
      opacity var(--smooth) var(--ease);
  }
  /* They come out of the round one. */
  @starting-style {
    .big {
      opacity: 0;
      translate: calc(var(--from) * var(--way, 1)) 0;
      scale: 0.6;
    }
  }
  :global([dir='rtl']) .big {
    --way: -1;
  }
  :global([dir='rtl']) .skip {
    transform: scaleX(-1);
  }
</style>
