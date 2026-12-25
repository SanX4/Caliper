<script module lang="ts">
  type Tab = 'overview' | 'worklog' | 'archive' | 'trash';
  type Span = 'week' | 'month' | 'year';
  /** Stays when the screen is left. */
  const place = $state<{ tab: Tab; span: Span; back: number }>({ tab: 'overview', span: 'week', back: 0 });
</script>

<script lang="ts">
  import type { Report, Task, Worklog, WorkEntry } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { addDays, dayNumber, duration, locale, longDay, monthShort, monthTitle, num, parseDay, parts, readDuration, relativeDay, spanTitle, t, tn, weekdayShort, type Key } from '../lib/i18n.svelte';
  import { flow } from '../lib/flow.svelte';
  import { onPhone } from '../lib/host';
  import { live } from '../lib/live.svelte';
  import { turnPart } from '../lib/turnPage';
  import Columns from './Columns.svelte';
  import Dialog from './Dialog.svelte';
  import HeatMap from './HeatMap.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import Segments from './Segments.svelte';

  let width = $state(0);
  const today = $derived(app.today.day);
  const span = $derived.by((): { from: string; to: string; title: string } => {
    if (place.span === 'week') {
      const from = addDays(today, -((parseDay(today).getDay() - app.settings.week_start + 7) % 7) - 7 * place.back);
      return { from, to: addDays(from, 6), title: spanTitle(from, addDays(from, 6)) };
    }
    let from = addDays(today, 1 - parts(today).day);
    for (let i = 0; i < (place.span === 'year' ? 11 : place.back); i++) from = addDays(from, -parts(addDays(from, -1)).day);
    if (place.span === 'year') return { from, to: today, title: t('stats.lastYear') };
    const after = addDays(from, 31);
    return { from, to: addDays(after, -parts(after).day), title: monthTitle(from) };
  });
  const days = $derived.by(() => {
    const out = [];
    for (let d = span.from; d <= span.to; d = addDays(d, 1)) out.push(d);
    return out;
  });

  const counts = $derived(place.tab === 'overview' || place.tab === 'worklog');
  const report = live<Report>(() => (place.tab === 'overview' ? ['get_report', { from: span.from, to: span.to }] : null));
  const log = live<Worklog>(() => (place.tab === 'worklog' ? ['get_worklog', { from: span.from, to: span.to }] : null));
  const heat = live<Report>(() => (place.tab === 'overview' ? ['get_report', { from: addDays(today, -371), to: today }] : null));
  let query = $state('');
  const kept = live<{ total: number; tasks: Task[] }>(() =>
    counts ? null : ['search_tasks', { ...(place.tab === 'archive' ? { archived: true } : { in_trash: true }), query, limit: 200 }],
  );
  /** Until the answer to no words at all is there, the field stays. */
  const searching = $derived(!!query || !!(kept.value && JSON.parse(kept.about)[1].query));

  const spent = $derived(new Map(report.value?.by_day.map((d) => [d.day, d.spent_min])));
  const done = $derived(new Map(report.value?.done_by_day.map((d) => [d.day, d.tasks_done])));
  const hint = (day: string, minutes: number, n: number) => t('stats.column', { day, time: duration(minutes), done: tn('stats.done', n) });
  const columns = $derived.by(() => {
    if (place.span !== 'year')
      return days.map((d) => ({ key: d, label: place.span === 'week' ? weekdayShort(d, width > 0 && width < 540) : dayNumber(d), value: spent.get(d) ?? 0, hint: hint(longDay(d), spent.get(d) ?? 0, done.get(d) ?? 0) }));
    const months: { key: string; label: string; value: number; done: number; title: string }[] = [];
    for (const d of days) {
      if (!months.length || parts(d).day === 1) months.push({ key: d, label: monthShort(d), value: 0, done: 0, title: monthTitle(d) });
      const m = months[months.length - 1];
      m.value += spent.get(d) ?? 0;
      m.done += done.get(d) ?? 0;
    }
    return months.map((m) => ({ ...m, hint: hint(m.title, m.value, m.done) }));
  });
  const projects = $derived(report.value?.by_project.slice(0, 8) ?? []);
  const most = $derived(Math.max(1, ...projects.map((p) => p.spent_min)));
  const heatDays = $derived(Object.fromEntries(heat.value?.by_day.map((d) => [d.day, d.spent_min]) ?? []));
  const busiest = $derived(Math.max(60, ...Object.values(heatDays)));

  const byDay = $derived.by(() => {
    const out = new Map<string, WorkEntry[]>();
    for (const x of log.value?.entries ?? []) out.set(x.day, [...(out.get(x.day) ?? []), x]);
    for (const d of log.value?.days ?? []) if (!out.has(d.day)) out.set(d.day, []);
    return [...out].sort(([a], [b]) => (a < b ? 1 : -1));
  });
  const dayLog = (day: string) => log.value?.days.find((d) => d.day === day);
  function correct(e: Event & { currentTarget: HTMLInputElement }, x: WorkEntry) {
    const minutes = readDuration(e.currentTarget.value);
    if (minutes == null || Math.round(minutes) === Math.round(x.spent_min)) return void (e.currentTarget.value = duration(x.spent_min));
    void app.run('timer', { action: 'log', task: x.task_id, minutes: minutes - x.spent_min, day: x.day });
  }
  async function save() {
    const reply = await app.run<{ path: string | null }>('export_worklog', { from: span.from, to: span.to });
    if (reply?.path) app.say(t('stats.saved', { name: reply.path }));
  }

  const restore = (ids: string[]) => (place.tab === 'trash' ? app.run('restore_tasks', { ids }) : app.run('update_tasks', { tasks: ids.map((id) => ({ id, archived: false })) }));
  let emptying = $state(false);

  const TABS: Tab[] = ['overview', 'worklog', 'archive', 'trash'];
  let sheet = $state<HTMLElement>();
  let name = $state<HTMLElement>();
  flow(
    () => sheet,
    'section, li, .entry, .none',
    () => {
      void [report.value, log.value, kept.value];
      return [place.tab, log.about, locale.language];
    },
  );
  /** The columns go on from where they are, only the name glides. */
  const turn = (by: number) => turnPart(place.tab === 'overview' ? [name] : [name, sheet], () => (place.back += by), { x: -32 * by });

  function go(tab: Tab) {
    turnPart([sheet], () => show(tab), { x: 32 * Math.sign(TABS.indexOf(tab) - TABS.indexOf(place.tab)) });
  }
  function show(tab: Tab) {
    place.tab = tab;
    query = '';
    // The archive's rows must not stand under the trash, where they would be
    // restored in another way.
    kept.value = null;
  }
</script>

{#snippet tile(icon: IconName, label: string, value: string)}
  <div class="tile"><span><Icon name={icon} size={18} />{label}</span><strong>{value}</strong></div>
{/snippet}

<div class="page" bind:clientWidth={width}>
  <div class="bar">
    <Segments tabs label={t('stats')} options={TABS.map((x) => [x, t(`stats.${x}` as Key)])} value={place.tab} onchange={go} />
    {#if counts}
      <Segments label={t('stats.span')} options={(['week', 'month', 'year'] as const).map((x) => [x, t(`stats.${x}` as Key)])} value={place.span} onchange={(x) => ((place.span = x), (place.back = 0))} />
      <div class="move">
        {#if place.span !== 'year'}<button type="button" class="icon-button" aria-label={t('back')} title={t('back')} onclick={() => turn(1)}><Icon name="back" /></button>{/if}
        <div class="stage"><strong bind:this={name}>{span.title}</strong></div>
        {#if place.span !== 'year'}<button type="button" class="icon-button" disabled={!place.back} aria-label={t('forward')} title={t('forward')} onclick={() => turn(-1)}><Icon name="forward" /></button>{/if}
      </div>
    {/if}
  </div>

  <div class="stage">
    <div bind:this={sheet}>
      {#if place.tab === 'overview' && report.value}
        <div class="tiles">
          {@render tile('worked', t('stats.time'), duration(report.value.spent_min))}
          {@render tile('check', t('stats.tasks'), num(report.value.tasks_done))}
          {@render tile('focus', t('focus'), duration(report.value.focus_min))}
          {@render tile('event', t('stats.average'), duration(report.value.spent_min / Math.max(1, report.value.by_day.length)))}
        </div>
        <section>
          <h2>{t('stats.timeSpent')}</h2>
          <Columns data={columns} label={t('stats.timeSpent')} onpick={() => go('worklog')} />
        </section>
        {#if projects.length}
          <section>
            <h2>{t('stats.byProject')}</h2>
            <ul class="bars">
              {#each projects as p (p.project_id ?? '')}
                <li><span class="cut own-dir">{p.project_id ? p.project : t('inbox')}</span><i><b style:--rest={`min(100% - 3px, ${(1 - p.spent_min / most) * 100}%)`}></b></i><span>{duration(p.spent_min)}</span></li>
              {/each}
            </ul>
          </section>
        {/if}
        <section>
          <h2>{t('stats.lastYear')}</h2>
          <HeatMap days={heatDays} full={busiest} label={t('stats.lastYear')} format={duration} />
        </section>
      {:else if place.tab === 'worklog' && log.value}
        {#if byDay.length}
          {#if !onPhone}<div class="tools"><button type="button" class="button" onclick={save}><Icon name="download" size={18} />{t('stats.export')}</button></div>{/if}
        {:else}<p class="none">{t('stats.nothing')}</p>{/if}
        {#each byDay as [day, entries] (day)}
          <section class="day">
            <h2><span>{longDay(day)}</span><span>{duration(entries.reduce((n, x) => n + x.spent_min, 0))}</span></h2>
            {#if dayLog(day)}<p class="written">{#if dayLog(day)?.mood}<Icon name={`mood${dayLog(day)?.mood}` as IconName} size={18} />{/if}<span class="own-dir">{dayLog(day)?.note}</span></p>{/if}
            {#each entries as x (x.task_id)}
              <div class="entry" data-flow={x.task_id + x.day}>
                <button type="button" class={['cut', 'own-dir', { done: x.done }]} onclick={() => app.open(x.task_id)}>{x.task}</button>
                <span class="cut own-dir">{x.parent ?? x.project ?? t('inbox')}</span>
                <input class="field" value={duration(x.spent_min)} aria-label={`${t('task.spent')}: ${x.task}`} title={t('minutes.hint')} onchange={(e) => correct(e, x)} />
              </div>
            {/each}
          </section>
        {/each}
      {:else if !counts}
        {#if searching || kept.value?.total}<div class="tools">
          <input class="field" bind:value={query} dir={query ? 'auto' : undefined} placeholder={t('search')} aria-label={t('search')} />
          <!-- While searching, not all that would go is in sight. -->
          {#if place.tab === 'trash' && !query}<button type="button" class="button" onclick={() => (emptying = true)}><Icon name="trash" size={18} />{t('trash.empty')}</button>{/if}
        </div>{/if}
        {#each kept.value?.tasks ?? [] as x (x.id)}
          <div class="entry" data-flow={x.id}>
            <span class={['cut', 'own-dir', { done: x.done }]}>{x.title}</span>
            <span class="cut own-dir">{x.project ?? t('inbox')}{x.done_at ? `${t('comma')}${relativeDay(x.done_at, today)}` : ''}</span>
            <button type="button" class="button" onclick={() => restore([x.id])}><Icon name={place.tab === 'trash' ? 'restore' : 'unarchive'} size={18} />{t('restore')}</button>
          </div>
        {:else}
          {#if kept.value}<p class="none">{t(query ? 'palette.empty' : (`${place.tab}.none` as Key))}</p>{/if}
        {/each}
      {/if}
    </div>
  </div>
</div>

{#if emptying}
  <Dialog title={t('trash.empty')} danger save={t('trash.empty.do')} onsave={() => ((emptying = false), void app.run('empty_trash'))} onclose={() => (emptying = false)}>
    <p>{tn('trash.empty.body', kept.value?.total ?? 0)}</p>
  </Dialog>
{/if}

<style>
  .page {
    max-width: calc(var(--page) + var(--space-4) + var(--page-end));
    margin-inline: auto;
    padding-block: 0 80px;
    container-type: inline-size;
    padding-inline: var(--space-4) var(--page-end);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    padding-bottom: var(--space-4);
  }
  .move {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    margin-inline: auto calc(-1 * var(--bleed));
  }
  .move strong {
    display: block;
    font-weight: 600;
    white-space: nowrap;
  }
  /* Room for the lines around the tiles. */
  .page > .stage {
    overflow-clip-margin: 1px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: var(--space-2);
  }
  .tile {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
    padding: var(--space-3) var(--space-4);
    background: var(--card);
    border-radius: var(--radius);
    box-shadow: 0 0 0 1px var(--ring);
  }
  .tile span {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .tile strong {
    font-size: var(--size-5);
    font-weight: 600;
    line-height: var(--high-5);
    font-variant-numeric: normal;
    white-space: nowrap;
  }
  /* Hours and minutes are longer in Persian. */
  :global([lang='fa']) .tile strong {
    font-size: var(--size-4);
  }
  /* Two and two instead of three and one. */
  @container (max-width: 620px) {
    .tiles {
      grid-template-columns: 1fr 1fr;
    }
  }
  section {
    margin-top: var(--space-6);
  }
  h2 {
    margin-bottom: var(--space-3);
    font-size: var(--size-2);
    font-weight: 600;
  }
  .bars {
    display: grid;
    gap: var(--space-2);
  }
  .bars li {
    display: grid;
    grid-template-columns: minmax(0, 140px) 1fr max-content;
    align-items: center;
    gap: var(--space-3);
  }
  .bars i {
    display: block;
    height: 12px;
  }
  .bars b {
    display: block;
    height: 100%;
    background: var(--chart);
    clip-path: inset(0 var(--rest) 0 0 round 0 4px 4px 0);
    transition: clip-path var(--time-settle) var(--spring-settle);
  }
  :global([dir='rtl']) .bars b {
    clip-path: inset(0 0 0 var(--rest) round 4px 0 0 4px);
  }
  .bars li > span:last-child {
    min-width: 72px;
    text-align: end;
    color: var(--text-2);
  }
  .tools {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    padding-bottom: var(--space-2);
  }
  .tools .field {
    flex: 1;
    height: var(--control);
  }
  .day {
    margin-top: var(--space-3);
  }
  .day h2 {
    display: flex;
    justify-content: space-between;
    margin: 0;
    padding: var(--space-3) 0 var(--space-2);
  }
  .written {
    display: flex;
    gap: var(--space-2);
    padding-bottom: var(--space-2);
    color: var(--text-2);
    white-space: pre-wrap;
  }
  .entry {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 180px) auto;
    align-items: center;
    gap: var(--space-3);
    min-height: 44px;
    border-top: 1px solid var(--line);
  }
  /* The project goes below the title. */
  @container (max-width: 480px) {
    .entry {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 0 var(--space-3);
      padding-block: var(--space-1);
    }
    .entry > :nth-child(2) {
      grid-area: 2 / 1;
    }
    .entry > :last-child {
      grid-area: 1 / 2 / 3;
    }
  }
  .entry button.cut {
    justify-self: start;
    max-width: 100%;
    transition:
      color var(--smooth) var(--ease),
      scale var(--time-press) var(--spring-press);
    transform-origin: 0 50%;
  }
  :global([dir='rtl']) .entry button.cut {
    transform-origin: 100% 50%;
  }
  .entry button.cut:active {
    scale: 0.98;
  }
  .entry > .cut:nth-child(2) {
    font-size: var(--size-1);
    color: var(--text-2);
  }
  .entry .field {
    width: 144px;
    height: 32px;
    /* Its text ends where the lines do. */
    margin-inline-end: calc(-1 * var(--bleed));
    padding-inline: var(--space-2) calc(var(--bleed) - 1px);
    text-align: end;
    background: none;
    border-color: transparent;
  }
  .entry .field:hover,
  .entry .field:focus {
    background: var(--field);
  }
  .entry .field:focus {
    border-color: var(--brand);
  }
  button.cut:hover {
    color: var(--brand-text);
  }
  .done {
    text-decoration: line-through;
    text-decoration-color: var(--text-2);
  }
  :global([data-phone]) {
    .move:not(:has(button)) {
      margin-inline-end: 0;
    }
    .entry .field {
      width: 156px;
      height: 40px;
    }
    .entry button.cut {
      min-height: 40px;
    }
    .tile {
      padding: var(--space-3);
    }
    .tile strong {
      font-size: 18px;
    }
  }
  .none {
    padding: var(--space-7) 0;
    text-align: center;
    color: var(--text-2);
  }
</style>
