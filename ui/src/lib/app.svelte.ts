// What the window shows. The database is the truth: every change, whoever
// makes it, comes back as a "changed" event, and the lists are read again.
import { flushSync, tick } from 'svelte';
import { invoke, listen, onPhone } from './host';
import { rpc, type ApiError, type Backup, type Change, type Focus, type Lists, type Settings, type Task, type TaskDetails, type Timer, type TodayView } from './api';
import { addDays, dayText, locale, longDay, t, tn, when } from './i18n.svelte';
import { tremble } from './touch';
import { turnOver } from './turnOver';
import { turnPage } from './turnPage';
import { widen } from './widen';

type Page = 'planner' | 'calendar' | 'boards' | 'habits' | 'notes' | 'stats' | 'endday' | 'focus' | 'settings' | 'connect';
export type Route = { view: 'today' | 'inbox' | 'upcoming' | Page } | { view: 'project' | 'tag'; id: string };
/** Tasks under one heading. */
export interface Group {
  key: string;
  /** None: the heading is left out. */
  title?: string;
  tasks: Task[];
  /** The order can be changed by hand, in this list. */
  sort?: 'today' | 'project';
  section?: string;
  late?: boolean;
}
/** What the dialog for names and colors is for. No id: a new one. */
export interface Editing {
  kind: 'project' | 'tag' | 'section' | 'folder';
  id?: string;
  title?: string;
  color?: string;
  /** The project a section belongs to. */
  project?: string;
  /** The folder a project or a folder is in. */
  folder?: string | null;
}
/** Screens that are not lists of tasks. */
const PAGES = new Set<Route['view']>(['planner', 'calendar', 'boards', 'habits', 'notes', 'stats', 'endday', 'focus', 'settings', 'connect'] satisfies Page[]);
/** What a new task gets where its text does not say otherwise. */
export type AddBase = { due?: string; project?: string; add_tags?: string[]; notes?: string };
/** `steps`: it leads to the list of what AIs did. */
export type Toast = { id: number; text: string; undo?: number; steps?: boolean; bad?: boolean };

const MINUTE = 60000;

class App {
  settings = $state.raw<Settings>({
    language: 'en', theme: 'system', calendar: 'gregorian', day_first: true, week_start: 1,
    reduce_motion: false, low_memory: false, sidebar_open: true, auto_update: true, widget: false, day_start_hour: 0, remind_at_start: true,
    idle_min: 5, break_after_min: 60, still_busy_min: 120, focus_min: 25, break_min: 5, long_break_min: 15, shortcut_show: null, shortcut_add: null,
  });
  route = $state.raw<Route>({ view: 'today' });
  lists = $state.raw<Lists>({ inbox_open: 0, projects: [], folders: [], sections: [], tags: [] });
  today = $state.raw<TodayView>({ day: dayText(new Date()), overdue: [], tasks: [], done: [], totals: { spent_min: 0, left_min: 0 } });
  /** The tasks of any other screen. Null until they are read. */
  page = $state.raw<Task[] | null>(null);
  /** Headings that are folded up. */
  closed = $state.raw<ReadonlySet<string>>(new Set(['backlog']));
  editing = $state.raw<Editing | null>(null);
  focus = $state.raw<Focus>({ active: false });
  timer = $state.raw<Timer>({ running: false });
  /** Milliseconds on the running task, a new number every minute. */
  elapsed = $state(0);
  details = $state.raw<TaskDetails | null>(null);
  /** The task the details panel is for. */
  openId = $state<string | null>(null);
  selected = $state.raw<ReadonlySet<string>>(new Set());
  /** Where the keyboard is in the list. */
  cursor = $state<string | null>(null);
  /** Where a range starts. Not the cursor: pressing the mouse moves that. */
  #anchor: string | null = null;
  toasts = $state.raw<Toast[]>([]);
  palette = $state(false);
  /** The bar for new tasks is open. */
  adding = $state(false);
  /** What was shared from another app, for the bar to begin with. */
  shared = $state.raw<string | null>(null);
  /** All the screens, projects and tags, on a phone. */
  more = $state(false);
  /** The list of what AIs did, on a phone. */
  steps = $state(false);
  /** The code of a computer, from the camera of the phone. */
  invited = $state.raw<{ code: string; addresses: string[] } | null>(null);
  /** What a finger wants for a task: its menu, or another day. */
  asking = $state.raw<{ task: Task; what: 'menu' | 'day' } | null>(null);
  /** Set when a new task is for a certain place, such as a day of the planner. */
  addBase = $state.raw<AddBase | null>(null);
  /** Changes whenever the data may have; for screens that read their own. */
  version = $state(0);
  /** Too narrow for a sidebar next to the page: there it opens over it. */
  narrow = $state(false);
  #drawer = $state(false);
  failed = $state(false);
  dark = $state(false);

  /** Tasks being ticked off: shown as done before the database says so. */
  ticking = $state.raw<ReadonlySet<string>>(new Set());

  #clock = 0;
  #refreshing: Promise<void> | null = null;
  #again = false;
  #toastId = 0;
  /** The name of what is on its way into the archive. */
  #putAway: string | null = null;
  /** Shows the new screen, once it has its tasks. */
  #filled?: () => void;

  async start() {
    const narrow = matchMedia('(max-width: 720px)');
    this.narrow = narrow.matches;
    narrow.addEventListener('change', () => {
      this.narrow = narrow.matches;
      this.#drawer = false;
    });
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => this.applySettings());
    matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', () => this.applySettings());
    document.addEventListener('visibilitychange', () => {
      this.#runClock();
      if (!document.hidden) void this.refresh();
      else if (onPhone) this.#leave();
    });
    if (onPhone) this.#comeBack();
    await listen<Change>('changed', (change) => this.#onChange(change));
    await listen('navigate', () => this.#takeTarget());
    await this.#readSettings();
    await this.refresh();
    if (this.#wasOpen) this.open(this.#wasOpen);
    await this.#takeTarget();
    const recovered = await rpc<Backup | null>('take_recovered').catch(() => null);
    if (recovered) this.say(t('backup.recovered', { when: this.dayText(recovered.at) }), { bad: true });
  }

  /** The app ends soon after it is left, see MainActivity.kt. For an hour it
      comes back as it was. */
  #leave() {
    const top = document.querySelector('.scroll')?.scrollTop ?? 0;
    localStorage.setItem('place', JSON.stringify({ at: Date.now(), route: this.route, open: this.openId, calendar: this.calendar, top }));
  }
  #wasOpen: string | null = null;
  /** What the calendar shows. Stays when it is left; no day means today. */
  calendar = $state<{ mode: 'day' | 'week' | 'month'; day: string }>({ mode: onPhone ? 'day' : 'week', day: '' });
  /** How far the screen was scrolled. */
  top = 0;
  #comeBack() {
    const was = JSON.parse(localStorage.getItem('place') ?? 'null') as { at: number; route: Route; open: string | null; calendar: App['calendar']; top: number } | null;
    // Good for once: ended in any other way, the app must not go back to it.
    localStorage.removeItem('place');
    if (!was || Date.now() - was.at > 60 * MINUTE) return;
    this.route = was.route;
    this.#wasOpen = was.open;
    Object.assign(this.calendar, was.calendar);
    this.top = was.top;
  }

  async #readSettings() {
    try {
      this.settings = await rpc<Settings>('get_settings');
    } catch {
      this.failed = true;
    }
    this.applySettings();
  }

  /** Another language or theme changes everything at once, and the window goes
      over to it softly. */
  applySettings() {
    const root = document.documentElement;
    const s = this.settings;
    const dark = s.theme === 'dark' || (s.theme === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
    const turns = !root.dataset.theme ? [] : [root.lang !== s.language && 'language', this.dark !== dark && 'theme'].filter((x) => x !== false);
    if (!turns.length || this.lessMotion || document.hidden) return this.#paint(dark);
    turnOver(turns, () => flushSync(() => this.#paint(dark)));
  }

  #paint(dark: boolean) {
    const s = this.settings;
    locale.language = s.language;
    locale.calendar = s.calendar;
    const root = document.documentElement;
    this.dark = dark;
    root.lang = s.language;
    root.dir = s.language === 'fa' ? 'rtl' : 'ltr';
    root.dataset.theme = this.dark ? 'dark' : 'light';
    root.dataset.motion = s.reduce_motion || matchMedia('(prefers-reduced-motion: reduce)').matches ? 'less' : 'full';
    const style = getComputedStyle(root);
    void invoke('paint_caption', {
      background: style.getPropertyValue('--bg').trim(),
      text: style.getPropertyValue('--text').trim(),
      dark: this.dark,
    });
  }

  async set(changes: Partial<Settings>) {
    this.settings = { ...this.settings, ...changes };
    this.applySettings();
    const saved = await this.run<{ taken?: string[] }>('set_settings', changes);
    // What is on the screen must not differ from what is kept.
    if (!saved) await this.#readSettings();
    return saved;
  }

  get sidebar() {
    return this.narrow ? this.#drawer : this.settings.sidebar_open;
  }

  toggleSidebar() {
    if (this.narrow) this.#drawer = !this.#drawer;
    else widen(() => void this.set({ sidebar_open: !this.settings.sidebar_open }));
  }

  get lessMotion() {
    return document.documentElement.dataset.motion === 'less';
  }

  // Reading

  refresh(): Promise<void> {
    if (this.#refreshing) {
      this.#again = true;
      return this.#refreshing;
    }
    return (this.#refreshing = this.#read().finally(() => {
      this.#refreshing = null;
      if (this.#again) {
        this.#again = false;
        void this.refresh();
      }
    }));
  }

  async #read() {
    try {
      if (this.failed) {
        this.settings = await rpc<Settings>('get_settings');
        this.applySettings();
      }
      const route = this.route;
      const [today, lists, timer, focus, page] = await Promise.all([
        rpc<TodayView>('get_view', { view: 'today' }),
        rpc<Lists & { ids: string[] }>('get_lists'),
        rpc<Timer>('timer', { action: 'status' }),
        rpc<Focus>('focus', { action: 'status' }),
        route.view === 'today' || PAGES.has(route.view) ? null : rpc<{ tasks: Task[] }>('get_view', route),
      ]);
      this.today = today;
      this.lists = lists;
      this.version++;
      this.timer = timer;
      this.focus = focus;
      if (route === this.route) {
        this.page = page?.tasks ?? null;
        if (page) void tick().then(() => route === this.route && this.#fill());
        const list = route.view === 'project' ? lists.projects : route.view === 'tag' ? lists.tags : null;
        // It was deleted while it was on the screen.
        if (list && !list.some((x) => 'id' in route && x.id === route.id)) this.go({ view: 'today' });
      }
      this.ticking = new Set();
      const ids = new Set(this.visible.map((x) => x.id));
      if (![...this.selected].every((id) => ids.has(id))) this.selected = new Set([...this.selected].filter((id) => ids.has(id)));
      this.#runClock();
      this.failed = false;
      if (this.openId) await this.#readDetails(this.openId);
    } catch {
      this.failed = true;
    }
  }

  async #readDetails(id: string) {
    try {
      const details = await rpc<TaskDetails & { in_trash?: true }>('get_task', { id });
      if (this.openId === id) {
        if (details.in_trash) this.close();
        else this.details = details;
      }
    } catch {
      if (this.openId === id) this.close();
    }
  }

  #runClock() {
    clearTimeout(this.#clock);
    const { running, spent_ms = 0, at_ms = 0 } = this.timer;
    this.elapsed = running ? spent_ms + Date.now() - at_ms : 0;
    // Times are shown in minutes, so one reading a minute is enough. None for a
    // window nobody sees.
    if ((running || (this.focus.active && !this.focus.paused)) && !document.hidden)
      this.#clock = window.setTimeout(() => this.refresh(), MINUTE - (this.elapsed % MINUTE) + 50);
  }

  // Changing

  /** Sends a request; a failure becomes a message instead of an exception. */
  async run<T>(method: string, params: object = {}): Promise<T | null> {
    try {
      return await rpc<T>(method, params);
    } catch (e) {
      const error = e as Partial<ApiError>;
      if (error.code === 'nothing_to_undo') this.say(t(method === 'redo' ? 'nothingToRedo' : 'nothingToUndo'));
      else this.say(t('error.generic', { message: error.message ?? String(e) }), { bad: true });
      this.ticking = new Set();
      return null;
    }
  }

  /** A link, or a file. The files of a task are on the computer. */
  openPath(path: string) {
    if (onPhone && !/^(https?|mailto|tel):/i.test(path)) return this.say(t('attach.elsewhere'));
    void this.run('open_path', { path });
  }

  update = (id: string, changes: object) => this.run('update_tasks', { tasks: [{ id, ...changes }] });

  async setDone(tasks: Task[], done: boolean) {
    if (done) tremble('done');
    this.ticking = new Set([...this.ticking, ...tasks.map((x) => x.id)]);
    // Long enough to see the tick being drawn before the row moves.
    if (done && !this.lessMotion) await new Promise((r) => setTimeout(r, 260));
    await this.run('update_tasks', { tasks: tasks.map((x) => ({ id: x.id, done })) });
  }

  toggleTimer = (id: string) =>
    this.run('timer', this.timer.task_id === id ? { action: 'stop' } : { action: 'start', task: id });

  /** What the play button is for: the task at hand, or the first one open. */
  get next(): Task | undefined {
    const open = (this.listing ? this.visible : this.today.tasks).filter((x) => !x.done);
    return open.find((x) => x.id === (this.openId ?? this.cursor)) ?? open[0];
  }

  async remove(ids: string[]) {
    if (ids.length) await this.run('delete_tasks', { ids });
  }

  addTo(base: AddBase) {
    this.addBase = base;
    this.adding = true;
  }

  moveTo = (tasks: Task[], days: number) => this.setDay(tasks, addDays(this.today.day, days));

  /** Another day keeps the time. */
  setDay = (tasks: Task[], day: string | null) =>
    this.run('update_tasks', { tasks: tasks.map(({ id, due }) => ({ id, due: day && day + (due?.slice(10) ?? '') })) });

  async undo(change?: number) {
    const reply = await this.run<{ undone: { change_id: number }; kept: unknown[] }>('undo', change ? { change_id: change } : {});
    if (!reply) return;
    // Nothing is left of what its message offers.
    this.toasts = this.toasts.filter((x) => x.undo !== reply.undone.change_id);
    this.say(t(reply.kept.length ? 'undone.kept' : 'undone'));
  }

  async redo() {
    if (await this.run('redo')) this.say(t('redone'));
  }

  /** Out of sight, with the way back. */
  archive(kind: 'project' | 'habit', id: string, title: string) {
    this.#putAway = title;
    return this.run(`manage_${kind}s`, { update: [{ id, archived: true }] });
  }

  /** "Tomorrow 10:00", seen from today. */
  dayText = (due: string) => when(due, this.today.day);

  colorOf = (project?: string) =>
    project ? (this.lists.projects.find((p) => p.id === project)?.color ?? 'var(--project)') : 'var(--inbox)';

  // Selecting

  get listing() {
    return !PAGES.has(this.route.view);
  }

  /** What the screen shows, heading by heading. */
  groups: Group[] = $derived.by(() => {
    const r = this.route;
    if (!this.listing) return [];
    if (r.view === 'today') {
      const { overdue, tasks, done } = this.today;
      return [
        { key: 'overdue', title: t('overdue'), tasks: overdue, late: true },
        { key: 'today', title: overdue.length ? t('today') : undefined, tasks, sort: 'today' as const },
        { key: 'done', title: t('done'), tasks: done },
      ].filter((g) => g.tasks.length);
    }
    const all = this.page ?? [];
    if (r.view === 'upcoming') {
      const tomorrow = addDays(this.today.day, 1);
      return [...new Set(all.map((x) => x.due!.slice(0, 10)))].map((day) => ({
        key: day,
        title: day === tomorrow ? t('day.tomorrow', { date: longDay(day) }) : longDay(day),
        tasks: all.filter((x) => x.due!.startsWith(day)),
      }));
    }
    const open = all.filter((x) => !x.done);
    const sort = r.view === 'tag' ? undefined : ('project' as const);
    const sections = r.view === 'project' ? this.lists.sections.filter((s) => s.project_id === r.id) : [];
    const known = new Set(sections.map((s) => s.id));
    return [
      { key: 'open', tasks: open.filter((x) => !(sort && x.backlog) && !known.has(x.section_id ?? '')), sort },
      // Empty sections stay, so that something can be put in them.
      ...sections.map((s) => ({ key: s.id, title: s.title, section: s.id, tasks: open.filter((x) => x.section_id === s.id && !x.backlog), sort })),
      { key: 'backlog', title: t('backlog'), tasks: sort ? open.filter((x) => x.backlog) : [], sort },
      { key: 'done', title: t('done'), tasks: all.filter((x) => x.done) },
    ].filter((g) => g.tasks.length || 'section' in g);
  });

  fold(key: string) {
    const next = new Set(this.closed);
    if (!next.delete(key)) next.add(key);
    this.closed = next;
  }

  /** Shows a new order at once; the database confirms it a moment later. */
  reorder(tasks: Task[]) {
    const ids = new Set(tasks.map((x) => x.id));
    let i = 0;
    const put = (list: Task[]) => list.map((x) => (ids.has(x.id) ? tasks[i++] : x));
    if (this.route.view === 'today') this.today = { ...this.today, tasks: put(this.today.tasks) };
    else if (this.page) this.page = put(this.page);
  }

  /** Every row on the screen, from top to bottom. */
  visible: Task[] = $derived(this.groups.filter((g) => !g.title || !this.closed.has(g.key)).flatMap((g) => g.tasks));

  open(id: string) {
    this.cursor = id;
    if (this.openId === id) return;
    // A sheet that is there already shows the old task until it has the new one.
    if (!onPhone || !this.openId) this.details = null;
    if (this.openId) this.openId = id;
    else widen(() => (this.openId = id));
    void this.#readDetails(id);
  }

  close() {
    if (this.openId) widen(() => this.#shut());
  }

  #shut() {
    this.openId = null;
    // The sheet is still seen on its way down.
    if (!onPhone) this.details = null;
  }

  pick(id: string, how: 'one' | 'toggle' | 'range') {
    if (how === 'one') {
      this.selected = new Set();
    } else if (how === 'toggle') {
      // The task that is open looks selected, so it counts as such.
      const next = new Set(this.selected.size || !this.openId ? this.selected : [this.openId]);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      this.selected = next;
    } else {
      const ids = this.visible.map((x) => x.id);
      const start = ids.indexOf(this.#anchor ?? '');
      const [a, b] = [start < 0 ? ids.indexOf(id) : start, ids.indexOf(id)].sort((x, y) => x - y);
      this.selected = new Set(ids.slice(a, b + 1));
    }
    if (how !== 'range') this.#anchor = id;
    this.cursor = id;
  }

  /** What a command applies to: the selection, or the row the keyboard is on. */
  get targets(): Task[] {
    return this.visible.filter((x) => (this.selected.size ? this.selected.has(x.id) : x.id === this.cursor));
  }

  go(route: Route) {
    const same = JSON.stringify(route) === JSON.stringify(this.route);
    const turn = same ? null : turnPage();
    this.route = route;
    this.page = null;
    this.#filled = turn?.filled;
    void this.refresh();
    this.selected = new Set();
    this.#drawer = false;
    this.more = false;
    this.#shut();
    void tick().then(() => {
      if (route !== this.route) return;
      turn?.there();
      // The other lists come in with their tasks.
      if (!this.listing || route.view === 'today') this.#fill();
    });
  }

  #fill() {
    this.#filled?.();
    this.#filled = undefined;
  }

  /** Goes to a screen that has the task, and opens it. */
  show(task: Task) {
    const here = task.due?.slice(0, 10) === this.today.day && !task.done;
    this.go(here ? { view: 'today' } : task.project_id ? { view: 'project', id: task.project_id } : { view: 'inbox' });
    this.open(task.id);
  }

  // Messages

  say(text: string, more: Omit<Toast, 'id' | 'text'> = {}) {
    const toast = { id: ++this.#toastId, text, ...more };
    // Only messages that offer something are worth keeping next to a new one.
    this.toasts = [...this.toasts.filter((x) => x.undo || x.steps || x.bad).slice(-2), toast];
    setTimeout(() => this.dismiss(toast.id), more.undo || more.steps || more.bad ? 9000 : 3500);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((x) => x.id !== id);
  }

  #onChange(change: Change): void {
    if (change.action === 'restore_backup') {
      this.close();
      void this.#readSettings();
    }
    void this.refresh();
    if (change.steps) {
      // Some settings belong to both devices.
      void this.#readSettings();
      return this.#onSteps(change.steps, change.count ?? 0);
    }
    const items = change.changes?.items ?? [];
    const n = change.changes?.count ?? 0;
    if (!change.change_id || !n || change.action === 'undo' || change.action === 'redo') return;
    const undo = change.change_id;
    const title = items[0].title;
    if (change.by_kind === 'user') {
      if (change.action === 'delete_tasks') this.say(tn('you.deleted', n, { title }), { undo });
      else if (change.action === 'archive_done') this.say(tn('you.archived', n), { undo });
      else if (change.action?.startsWith('manage_')) {
        const gone = items.find((i) => i.action === 'deleted');
        if (gone) this.say(t('you.removed', { title: gone.title }), { undo });
        else if (this.#putAway !== null) this.say(t('you.put.away', { title: this.#putAway }), { undo });
        this.#putAway = null;
      }
      return;
    }
    this.say(stepText(change), { undo });
  }

  /** AIs did something on the computer. Often much of it arrives at once. */
  #onSteps(steps: Change[], count: number): void {
    if (count === 1 && steps.length) return this.#onChange({ ...steps[0], action: undefined });
    const names = new Set(steps.map((s) => s.by));
    if (count) this.say(t('ai.did', { name: names.size === 1 ? readableName(steps[0].by ?? '') : t('ai'), what: tn('ai.mixed', count) }), { steps: true });
  }

  async #takeTarget() {
    const target = await rpc<{ view?: string; code?: string; addresses?: string; id?: string; task?: string; add?: boolean; text?: string; notes?: string } | null>('take_target').catch(() => null);
    if (!target) return;
    if (target.code) this.invited = { code: target.code, addresses: (target.addresses ?? '').split(',').filter(Boolean) };
    if (target.view) this.go({ view: target.view, id: target.id } as Route);
    if (target.task) this.open(target.task);
    if (!target.add) return;
    // Not for today: what comes from elsewhere is looked at later.
    if (target.text) this.addBase = target.notes ? { notes: target.notes } : {};
    this.shared = target.text ?? null;
    this.adding = true;
  }
}

/** "claude-code" is a program's name; people know it as "Claude Code". */
const readableName = (name: string) => name.replace(/[-_]/g, ' ').replace(/\b[a-z]/g, (c) => c.toUpperCase());

/** "Claude added 3 items" */
export function stepText(change: Change): string {
  const { items = [], count = 0 } = change.changes ?? {};
  const actions = new Set(items.map((i) => i.action));
  const known = ['created', 'updated', 'completed', 'deleted'].find((a) => actions.size === 1 && actions.has(a));
  const what = known || count === 1 ? tn(`ai.${known ?? 'updated'}`, count, { title: items[0]?.title }) : tn('ai.mixed', count);
  return t('ai.did', { name: change.by_kind === 'cli' ? t('commandLine') : readableName(change.by ?? ''), what });
}

export const app = new App();
