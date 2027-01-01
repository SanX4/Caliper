// Stands in for the app's backend, in memory, so the screens run in a browser.
import type { Change, Settings, Task, TaskDetails } from '../src/lib/api';
import { addDays, dayText } from '../src/lib/i18n.svelte';
import samples from '../../scripts/ui-samples.json';
import words from '../../crates/core/src/quick_add/persian.json';

type Any = Record<string, any>;
type Row = TaskDetails & { subtasks?: Task[] };

const today = dayText(new Date());
const DAYS: Record<string, number> = { today: 0, tomorrow: 1, yesterday: -1, ...Object.fromEntries(words.days.map(([w, d]) => [w, (d as [number, boolean])[0]])) };
const digits = (s: string) => s.replace(/[\u06f0-\u06f9]/g, (d) => String(d.charCodeAt(0) - 0x06f0));
const unit = (name: string) => words.short_units.concat(words.units).filter(([, u]) => u === name).map(([w]) => w).join('|');

function moment(text: string): string | null {
  const plain = digits(text.trim().toLowerCase());
  const word = Object.keys(DAYS).sort((a, b) => b.length - a.length).find((d) => plain.startsWith(d));
  const time = /(\d{1,2}):(\d{2})/.exec(plain);
  if (!word && !time) return null;
  const day = addDays(today, word ? DAYS[word] : 0);
  return time ? `${day}T${time[1].padStart(2, '0')}:${time[2]}` : day;
}

/** A number from 0 to 1 that is always the same for the same `n`. */
const chance = (n: number) => (Math.abs(Math.sin(n * 12.9898) * 43758.5453) % 1);

/** Only the common forms. The real one knows many more. */
function parse(text: string) {
  const spans: { kind: string; start: number; end: number }[] = [];
  const found: { due?: string; minutes?: number; tags: string[]; project?: string } = { tags: [] };
  const cut = (kind: string, m: RegExpExecArray) => {
    const lead = /^\s*/.exec(m[0])![0].length;
    spans.push({ kind, start: m.index + lead, end: m.index + m[0].trimEnd().length });
  };
  const day = new RegExp(`@\\s?(?:(?:${Object.keys(DAYS).sort((a, b) => b.length - a.length).join('|')})(?:\\s+[\\d\\u06f0-\\u06f9]{1,2}:[\\d\\u06f0-\\u06f9]{2})?|[\\d\\u06f0-\\u06f9]{1,2}:[\\d\\u06f0-\\u06f9]{2})`, 'iu').exec(text);
  if (day) (found.due = moment(day[0].slice(1)) ?? undefined), cut('due', day);
  const long = new RegExp(`(?:^|\\s)([\\d\\u06f0-\\u06f9]+)\\s?(?:(m|${unit('minute')})|(h|${unit('hour')}))(?=\\s|$)`, 'iu').exec(text);
  if (long) (found.minutes = Number(digits(long[1])) * (long[3] ? 60 : 1)), cut('estimate', long);
  for (const m of text.matchAll(/(?:^|\s)([#+])([^\s#+@]+)/gu)) {
    if (m[1] === '#') found.tags.push(m[2]);
    else found.project = m[2];
    cut(m[1], m);
  }
  let title = text;
  for (const s of [...spans].sort((a, b) => b.start - a.start)) title = title.slice(0, s.start) + title.slice(s.end);
  return { ...found, title: title.replace(/\s+/g, ' ').trim() || text, spans };
}

export function startBackend(first: Partial<Settings>) {
  let settings: Settings = { language: 'fa', theme: 'dark', calendar: 'jalali', day_first: true, week_start: 6, reduce_motion: false, low_memory: false, sidebar_open: true, auto_update: true, widget: false, day_start_hour: 0, remind_at_start: true, idle_min: 5, break_after_min: 60, still_busy_min: 120, focus_min: 25, break_min: 5, long_break_min: 15, shortcut_show: 'Ctrl+Shift+X', shortcut_add: null, ...first };
  let rows: Row[] = [];
  let projects: string[] = [];
  let boards: Any[] = [];
  let habits: Any[] = [];
  let watch: Any | undefined;
  let notes: Any[] = [];
  let focus: Any = { active: false };
  let written: Any[] = [];
  let timer = { id: '', from: 0 };
  let last = 0;
  const past: string[] = [];
  const listeners = new Map<string, ((e: unknown) => void)[]>();

  function fill() {
    const set = samples[settings.language] as Any;
    projects = [...set.projects];
    last = 0;
    rows = set.tasks.map((x: Any, i: number): Row => {
      const due = moment(x.due)!;
      return {
        id: `t${++last}`, title: x.title, due, notes: x.notes ?? '', attachments: [], tags: x.tags ?? [], tag_ids: x.tags ?? [],
        project: x.project, project_id: x.project, priority: x.priority ?? ([undefined, 'medium', undefined, 'low'] as const)[i],
        estimate_min: x.estimate_min, spent_min: x.done ? x.estimate_min : i === 0 ? 35 : i === 2 ? 17 : 0,
        done: x.done, repeats: x.repeat && true, repeat: x.repeat, has_notes: x.notes && true,
        subtasks: x.subtasks?.map((s: Any, n: number) => ({ id: `t${++last}`, title: s.title, done: n === 0 || undefined })),
      };
    });
    timer = { id: rows[2].id, from: Date.now() - 17 * 60000 - 24000 };
    for (const x of set.later) {
      const due = addDays(today, x.day) + (x.time ? `T${x.time}` : '');
      const deadline = x.deadline && addDays(today, x.deadline);
      rows.push({ id: `t${++last}`, title: x.title, due, deadline, notes: '', attachments: [], tags: [], tag_ids: [], project: x.project, project_id: x.project, priority: x.priority, estimate_min: x.estimate_min, spent_min: 0 } as Row);
    }
    const panel = (title: string, status: string, more: Any = {}) => ({ title, status, tag_ids: [], without_tag_ids: [], ...more });
    const [[work, a], [matrix, b]] = Object.entries(set.boards) as [string, string[]][];
    const [doing, urgent] = [rows[0].tags![0], rows[1].tags![0]];
    boards = [
      { id: 'b1', title: work, cols: 3, panels: [panel(a[0], 'open', { without_tag_ids: [doing] }), panel(a[1], 'open', { tag_ids: [doing] }), panel(a[2], 'done')] },
      { id: 'b2', title: matrix, cols: 2, panels: [panel(b[0], 'all', { tag_ids: [doing, urgent] }), panel(b[1], 'all', { tag_ids: [doing], without_tag_ids: [urgent] }), panel(b[2], 'all', { tag_ids: [urgent], without_tag_ids: [doing] }), panel(b[3], 'all', { without_tag_ids: [doing, urgent] })] },
    ];
    habits = set.habits.map((h: Any, n: number) => {
      const days: Record<string, number> = {};
      for (let i = 0; i < 360; i++) if (chance(i * 7 + n) > 0.3) days[addDays(today, -i)] = Math.round(h.goal * (0.4 + chance(i + n * 31)));
      return { id: `h${n}`, direction: 'build', weekdays: ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'], streak: 3 * n, days, ...h };
    });
    watch = undefined;
    notes = set.notes.map((content: string, n: number) => ({ id: `n${n}`, content, pinned: n === 0 || undefined, project: n === 2 ? projects[0] : undefined }));
    focus = { active: false };
    written = [{ day: addDays(today, -1), mood: 4, note: set.notes[1] }];
  }
  fill();

  /** Work on a day of the past, always the same. */
  const worked = (day: string) => {
    const n = Math.round((Date.parse(today) - Date.parse(day)) / 864e5);
    return n < 0 || n > 300 || chance(n) < 0.25 ? 0 : Math.round(chance(n + 900) * 320);
  };
  const daysOf = (from: string, to: string) => {
    const out = [];
    for (let d = from; d <= to; d = addDays(d, 1)) out.push(d);
    return out;
  };
  /** Ids of what was made or changed, as the real one answers. */
  function manage(list: Any[], p: Any, prefix: string, make: (x: Any) => Any = (x) => x) {
    remember();
    const ids: string[] = [];
    for (const x of p.create ?? []) list.push({ id: `${prefix}${++last}`, ...make(x) }), ids.push(list[list.length - 1].id);
    for (const { id, ...x } of p.update ?? []) Object.assign(list.find((y) => y.id === id)!, make(x)), ids.push(id);
    for (const id of p.delete ?? []) list.splice(list.findIndex((y) => y.id === id), 1);
    changed('manage');
    return { ids };
  }
  const fits = (x: Row, p: Any) =>
    (p.status === 'all' || !!x.done === (p.status === 'done')) && p.tag_ids.every((g: string) => x.tags?.includes(g)) && !p.without_tag_ids.some((g: string) => x.tags?.includes(g)) && (!p.project_id || p.project_id === x.project);

  const all = () => rows.flatMap((x) => [x, ...((x.subtasks ?? []) as Row[])]);
  const find = (id: string) => all().find((x) => x.id === id)!;
  const stopTimer = () => {
    if (timer.id && find(timer.id)) find(timer.id).spent_min = (Date.now() - timer.from) / 60000;
    timer.id = '';
  };
  const spent = (x: Row) => (x.id === timer.id ? (Date.now() - timer.from) / 60000 : (x.spent_min ?? 0));

  function emit(name: string, payload: unknown) {
    for (const f of listeners.get(name) ?? []) f({ event: name, id: 0, payload });
  }
  function changed(action: string, items: { id: string; action: string; title: string }[] = [], by?: string) {
    const change: Change = { by, by_kind: by ? 'ai' : 'user', action, change_id: past.length, changes: { count: items.length, items: items.map((i) => ({ type: 'task', ...i })) } };
    queueMicrotask(() => emit('changed', change));
  }
  const remember = () => past.push(JSON.stringify({ rows, projects, timer, boards, habits, notes }));

  function add(list: Any[], base: Any = {}) {
    const made = list.map((x) => {
      const p = parse(x.text);
      p.project = x.project ?? p.project ?? base.project;
      p.tags = [...p.tags, ...(base.add_tags ?? [])];
      if (p.project && !projects.includes(p.project)) projects.push(p.project);
      return { id: `t${++last}`, title: p.title, due: x.due ?? p.due ?? base.due, deadline: x.deadline, priority: x.priority, estimate_min: x.estimate_min ?? p.minutes, tags: p.tags, tag_ids: p.tags, project: p.project, project_id: p.project, notes: '', attachments: [] } as Row;
    });
    rows.push(...made);
    return made;
  }

  function update(x: Row, c: Any) {
    for (const key of ['title', 'notes', 'priority', 'estimate_min', 'due', 'deadline'] as const) if (key in c) (x as Any)[key] = c[key] ?? undefined;
    if ('project' in c) x.project = x.project_id = c.project ?? undefined;
    if ('done' in c) {
      if (c.done && timer.id === x.id) stopTimer();
      x.done = c.done || undefined;
      x.done_at = c.done ? new Date().toISOString() : undefined;
    }
    if (c.add_tags) x.tags = x.tag_ids = [...new Set([...(x.tags ?? []), ...c.add_tags])];
    if (c.remove_tags) x.tags = x.tag_ids = x.tags!.filter((g) => !c.remove_tags.includes(g));
    if (c.subtasks) x.subtasks = [...(x.subtasks ?? []), ...c.subtasks.map((s: Any) => ({ id: `t${++last}`, title: s.text }))];
    if (c.position) {
      rows = rows.filter((r) => r !== x);
      rows.splice(c.position.to === 'top' ? 0 : rows.findIndex((r) => r.id === c.position.after) + 1, 0, x);
    }
    x.has_notes = x.notes ? true : undefined;
  }

  const methods: Record<string, (p: Any) => unknown> = {
    get_settings: () => settings,
    set_settings: (p) => ((settings = { ...settings, ...p }), settings),
    take_target: () => null,
    get_view: ({ view, id, from, to }) => {
      if (view === 'range') {
        const within = (d?: string) => d && d.slice(0, 10) >= from && d.slice(0, 10) <= to;
        const again = rows.filter((x) => x.repeat).flatMap((x) => [7, 14, 21, 28].map((n) => ({ repeat_id: x.id, title: x.title, day: addDays(x.due!.slice(0, 10), n) })));
        return { day: today, tasks: rows.filter((x) => within(x.due)), deadlines: rows.filter((x) => within(x.deadline)), repeats: again.filter((x) => within(x.day)) };
      }
      if (view === 'board') {
        const b = boards.find((x) => x.id === id)!;
        return { ...b, panels: b.panels.map((p: Any) => ({ ...p, tasks: rows.filter((x) => fits(x, p)) })) };
      }
      const list = (test: (x: Row) => unknown) => ({ tasks: rows.filter(test).map((x) => ({ ...x, spent_min: spent(x) })) });
      if (view === 'inbox') return list((x) => !x.project);
      if (view === 'project') return list((x) => x.project === id);
      if (view === 'tag') return list((x) => x.tags?.includes(id));
      if (view === 'upcoming') return list((x) => !x.done && x.due! > today + 'U');
      const seen = rows.map((x) => ({ ...x, spent_min: spent(x), overdue: x.due! < today && !x.done ? true : undefined }));
      const mine = seen.filter((x) => !x.done && x.due?.slice(0, 10) === today);
      return {
        day: today, overdue: seen.filter((x) => x.overdue), tasks: mine, done: seen.filter((x) => x.done),
        totals: { spent_min: 0, left_min: mine.reduce((n, x) => n + Math.max(0, (x.estimate_min ?? 0) - x.spent_min!), 0) },
      };
    },
    get_lists: () => {
      const open = rows.filter((x) => !x.done);
      const tags = [...new Set(rows.flatMap((x) => x.tags ?? []))];
      return {
        inbox_open: open.filter((x) => !x.project).length,
        projects: projects.map((title) => ({ id: title, title, open: open.filter((x) => x.project === title).length })),
        folders: [],
        sections: [],
        tags: tags.map((title) => ({ id: title, title, open: open.filter((x) => x.tags?.includes(title)).length })),
      };
    },
    get_task: ({ id }) => {
      const x = find(id);
      if (!x) throw { code: 'not_found', message: 'There is no such task.' };
      return { ...x, spent_min: spent(x), attachments: x.attachments ?? [], notes: x.notes ?? '' };
    },
    search_tasks: ({ query, archived, in_trash }) => {
      const tasks = rows.filter((x) => (archived || in_trash ? x.done : true) && x.title.toLowerCase().includes(query.toLowerCase()));
      return { total: tasks.length, tasks };
    },
    timer: ({ action, task }) => {
      if (action === 'start') {
        stopTimer();
        timer = { id: task, from: Date.now() - (find(task).spent_min ?? 0) * 60000 };
      } else if (action === 'stop') stopTimer();
      if (action !== 'status') changed('timer');
      return timer.id ? { running: true, task_id: timer.id, title: find(timer.id).title, at_ms: Date.now(), spent_ms: Date.now() - timer.from } : { running: false };
    },
    parse_quick_add: ({ text }) => {
      const p = parse(text);
      return { spans: p.spans, estimate_ms: p.minutes && p.minutes * 60000, due: p.due && { date: p.due.slice(0, 10), time: p.due.slice(11) || undefined } };
    },
    add_tasks: ({ tasks, defaults }) => {
      remember();
      const made = add(tasks, defaults);
      changed('add_tasks', made.map((x) => ({ id: x.id, action: 'created', title: x.title })));
      return { tasks: made };
    },
    update_tasks: ({ tasks }) => {
      remember();
      for (const c of tasks) update(find(c.id), c);
      changed('update_tasks', tasks.map((c: Any) => ({ id: c.id, action: 'updated', title: find(c.id).title })));
      return {};
    },
    delete_tasks: ({ ids }) => {
      remember();
      const gone = ids.map(find);
      if (ids.includes(timer.id)) stopTimer();
      rows = rows.filter((x) => !ids.includes(x.id));
      for (const x of rows) if (x.subtasks) x.subtasks = x.subtasks.filter((s) => !ids.includes(s.id));
      changed('delete_tasks', gone.map((x: Row) => ({ id: x.id, action: 'deleted', title: x.title })));
      return {};
    },
    undo: () => {
      const before = past.pop();
      if (!before) throw { code: 'nothing_to_undo', message: '' };
      ({ rows, projects, timer, boards, habits, notes } = JSON.parse(before));
      changed('undo');
      return { kept: [] };
    },
    redo: () => ({}),
    manage_projects: (p) => {
      remember();
      for (const c of p.create ?? []) projects.push(c.title);
      projects = projects.filter((x) => !p.delete?.includes(x));
      changed('manage_projects');
      return { ids: [p.create?.[0]?.title] };
    },
    focus: ({ action, mode, minutes, task }) => {
      if (action === 'start') focus = { active: true, mode, phase: 'work', task_id: task, rounds: 0, elapsed_ms: 0, at_ms: Date.now(), length_ms: minutes ? minutes * 60000 : null };
      if (action === 'pause') focus = { ...focus, paused: true, elapsed_ms: focus.elapsed_ms + Date.now() - focus.at_ms };
      if (action === 'resume') focus = { ...focus, paused: false, at_ms: Date.now() };
      if (action === 'next') focus = { ...focus, phase: focus.phase === 'work' ? 'break' : 'work', rounds: focus.rounds + (focus.phase === 'work' ? 1 : 0), paused: false, elapsed_ms: 0, at_ms: Date.now(), length_ms: 300000 };
      if (action === 'stop') focus = { active: false };
      return focus;
    },
    manage_boards: (p) => {
      if (!p.create && !p.update && !p.delete) return { boards };
      return manage(boards, p, 'b', ({ panels, ...x }) => ({ ...x, ...(panels && { panels: panels.map(({ tags = [], without_tags = [], project, status = 'open', title }: Any) => ({ title, status, project_id: project, tag_ids: tags, without_tag_ids: without_tags })) }) }));
    },
    manage_habits: (p) => {
      if (p.log) {
        remember();
        for (const { habit, day, add: more, value } of p.log) {
          const { days } = habits.find((h) => h.id === habit)!;
          days[day] = Math.max(0, value ?? (days[day] ?? 0) + more);
        }
        changed('log');
        return {};
      }
      if (p.create || p.update || p.delete) return manage(habits, p, 'h', (x) => (p.create ? { kind: 'count', direction: 'build', streak: 0, days: {}, ...x } : x));
      return { habits: habits.map((h) => ({ ...h, today: h.days[today] ?? 0, last_30_days: h.days })), watch };
    },
    get_habit: ({ id }) => ({ id, days: habits.find((h) => h.id === id)!.days }),
    habit_watch: ({ habit }) => {
      watch = habit && { habit, elapsed_ms: 0, at_ms: Date.now() };
      changed('habit_watch');
      return {};
    },
    manage_notes: (p) => (p.create || p.update || p.delete ? manage(notes, p, 'n') : { notes: [...notes].sort((a, b) => (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0)) }),
    get_report: ({ from, to }) => {
      const days = daysOf(from, to).filter(worked);
      const spent = days.reduce((n, d) => n + worked(d), 0);
      return {
        spent_min: spent, tasks_done: days.length * 3, focus_min: Math.round(spent * 0.6),
        by_day: days.map((day) => ({ day, spent_min: worked(day) })),
        done_by_day: days.map((day) => ({ day, tasks_done: 3 })),
        by_project: [...projects.map((x, i) => ({ project_id: x, project: x, spent_min: spent * [0.6, 0.3][i]! })), { project_id: null, project: '', spent_min: spent * 0.1 }],
      };
    },
    get_worklog: ({ from, to }) => ({
      entries: daysOf(from, to).flatMap((day) => (worked(day) ? rows.slice(0, 3).map((x, i) => ({ day, task_id: x.id, task: x.title, project_id: x.project, project: x.project, spent_min: worked(day) * [0.5, 0.3, 0.2][i], done: i === 1 })) : [])),
      days: written.filter((d) => d.day >= from && d.day <= to),
    }),
    log_day: (p) => {
      const day = written.find((d) => d.day === today) ?? { day: today, mood: null, note: '' };
      written = [...written.filter((d) => d !== day), { ...day, ...p }];
      changed('log_day');
      return {};
    },
    ai_clients: () => ({
      clients: ['Claude Code', 'Claude Desktop', 'Codex', 'Cursor'].map((title, i) => ({ id: title, title, installed: i < 3, connected: i === 0, file: 'C:\\Users\\you\\.config\\mcp.json', snippet: '{\n  "mcpServers": {\n    "caliper": { "command": "caliper-cli.exe", "args": ["mcp"] }\n  }\n}' })),
    }),
    autostart: (p) => ({ on: !!p.on }),
    list_backups: () => ({ folder: '', backups: [0, 1, 2].map((i) => ({ name: `${i}.db`, at: `${addDays(today, -i)}T09:12:00`, kind: i === 1 ? 'manual' : 'daily', size: 412000 + i })) }),
  };

  let callbacks = 0;
  const calls = new Map<number, (e: unknown) => void>();
  (window as Any).__TAURI_INTERNALS__ = {
    transformCallback: (f: (e: unknown) => void) => (calls.set(++callbacks, f), callbacks),
    invoke: async (command: string, args: Any) => {
      if (command === 'plugin:event|listen') {
        listeners.set(args.event, [...(listeners.get(args.event) ?? []), calls.get(args.handler)!]);
        return args.handler;
      }
      if (command !== 'rpc') return null;
      return structuredClone(await methods[args.method](args.params));
    },
  };

  return {
    clear() {
      stopTimer();
      rows = [];
      boards = [];
      habits = [];
      notes = [];
    },
    long: () => (samples[settings.language] as Any).long as string,
    /** What the window shows when an AI adds a task. */
    asAi(text: string) {
      remember();
      const made = add([{ text }], { due: today });
      changed('add_tasks', made.map((x) => ({ id: x.id, action: 'created', title: x.title })), 'claude-code');
    },
  };
}
