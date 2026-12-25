<script lang="ts">
  import type { Worklog } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { flow } from '../lib/flow.svelte';
  import { duration, locale, num, t, type Key } from '../lib/i18n.svelte';
  import { live } from '../lib/live.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  const v = $derived(app.today);
  const log = live<Worklog>(() => ['get_worklog', { from: v.day, to: v.day }]);
  const written = $derived(log.value?.days[0]);
  const open = $derived([...v.overdue, ...v.tasks]);
  const spent = $derived(new Map(log.value?.entries.map((x) => [x.task_id, x.spent_min])));
  let note = $state('');
  let writing = false;
  let page = $state<HTMLElement>();
  flow(
    () => page,
    'section, li, .finish',
    () => {
      void [v, log.value];
      return locale.language;
    },
  );
  $effect(() => {
    const saved = written?.note ?? '';
    if (!writing) note = saved;
  });
  const mood = (n: number) => app.run('log_day', { mood: written?.mood === n ? null : n });
  function saveNote() {
    writing = false;
    if (note.trim() !== (written?.note ?? '')) void app.run('log_day', { note: note.trim() });
  }
  async function finish() {
    if (app.timer.running) await app.run('timer', { action: 'stop' });
    if (v.done.length) await app.run('archive_done');
    app.go({ view: 'today' });
  }
</script>

<div class="page" bind:this={page}>
  <div class="tiles">
    <div><strong>{num(v.done.length)}</strong><span>{t('endday.done')}</span></div>
    <div><strong>{duration(v.totals.spent_min)}</strong><span>{t('status.worked')}</span></div>
    <div><strong>{num(open.length)}</strong><span>{t('endday.left')}</span></div>
  </div>

  <section>
    <h2>{t('endday.how')}</h2>
    <div class="moods" role="radiogroup" aria-label={t('endday.how')}>
      {#each [1, 2, 3, 4, 5] as n (n)}<button type="button" class="press" role="radio" aria-checked={written?.mood === n} aria-label={t(`mood.${n}` as Key)} title={t(`mood.${n}` as Key)} onclick={() => mood(n)}><Icon name={`mood${n}` as IconName} size={32} /></button>{/each}
    </div>
    <textarea class="field" rows="3" dir={note ? 'auto' : undefined} bind:value={note} placeholder={t('endday.note')} aria-label={t('endday.note')} onfocus={() => (writing = true)} onblur={saveNote}></textarea>
  </section>

  {#if open.length}
    <section>
      <h2>{t('endday.left')}<button type="button" class="button" onclick={() => app.moveTo(open, 1)}><Icon name="tomorrow" size={18} />{t('endday.allTomorrow')}</button></h2>
      <ul>
        {#each open as x (x.id)}
          <li data-flow={x.id}>
            <span class="cut own-dir">{x.title}</span>
            <button type="button" class="icon-button" aria-label={`${t('task.moveTomorrow')}: ${x.title}`} title={t('task.moveTomorrow')} onclick={() => app.moveTo([x], 1)}><Icon name="tomorrow" /></button>
            <button type="button" class="icon-button" aria-label={`${t('task.complete')}: ${x.title}`} title={t('task.complete')} onclick={() => app.setDone([x], true)}><Icon name="check" /></button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if v.done.length}
    <section>
      <h2>{t('done')}</h2>
      <ul>
        {#each v.done as x (x.id)}<li data-flow={x.id}><Icon name="check" size={18} /><span class="cut own-dir">{x.title}</span>{#if spent.get(x.id)}<span class="time">{duration(spent.get(x.id)!)}</span>{/if}</li>{/each}
      </ul>
    </section>
  {/if}

  <div class="finish">
    <button type="button" class="button primary" onclick={finish}><Icon name="endday" size={18} />{t('endday.finish')}</button>
    {#if v.done.length || app.timer.running}<p>{t('endday.finish.hint')}</p>{/if}
  </div>
</div>

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-block: var(--space-2) 80px;
    padding-inline: var(--space-4) var(--page-end);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    text-align: center;
  }
  .tiles div {
    display: grid;
  }
  .tiles strong {
    font-size: var(--size-5);
    font-weight: 600;
    line-height: var(--high-5);
  }
  .tiles span,
  .time,
  .finish p {
    font-size: var(--size-1);
    color: var(--text-2);
  }
  section {
    margin-top: var(--space-6);
  }
  h2 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--control);
    margin-bottom: var(--space-2);
    font-size: var(--size-2);
    font-weight: 600;
  }
  .moods {
    display: flex;
    justify-content: center;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }
  .moods button {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    color: var(--text-2);
    --give: 0.88;
  }
  .moods button:hover {
    color: var(--text-strong);
  }
  .moods button::after {
    content: '';
    position: absolute;
    z-index: -2;
    inset: 0;
    border-radius: inherit;
    background: var(--primary);
    opacity: 0;
    scale: 0.5;
    transition:
      opacity var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
  }
  .moods [aria-checked='true'] {
    --layer: var(--hover-strong);
    color: var(--on-primary) !important;
  }
  .moods [aria-checked='true']::after {
    opacity: 1;
    scale: 1;
  }
  textarea {
    height: auto;
    padding: var(--space-2) var(--space-3);
    resize: none;
    field-sizing: content;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 44px;
    border-top: 1px solid var(--line);
  }
  li .cut {
    flex: 1;
  }
  li .icon-button:last-child {
    margin-inline-end: calc(-1 * var(--bleed));
  }
  .finish {
    display: grid;
    justify-items: center;
    gap: var(--space-2);
    margin-top: var(--space-6);
  }
</style>
