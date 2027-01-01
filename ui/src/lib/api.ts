import { invoke } from './host';

export type Priority = 'low' | 'medium' | 'high';

/** Unset fields are absent. */
export interface Task {
  id: string;
  title: string;
  done?: true;
  done_at?: string;
  due?: string;
  overdue?: true;
  deadline?: string;
  /** Minutes before the due time. */
  remind_min?: number;
  priority?: Priority;
  estimate_min?: number;
  spent_min?: number;
  project?: string;
  project_id?: string;
  tags?: string[];
  tag_ids?: string[];
  parent_id?: string;
  parent?: string;
  has_notes?: true;
  section_id?: string;
  backlog?: true;
  repeats?: true;
  subtasks?: Task[];
}

export interface Repeat {
  cycle: 'daily' | 'weekly' | 'monthly' | 'yearly';
  every: number;
  weekdays?: string[];
  /** 1 to 4, or -1 for the last one, of that weekday in the month. */
  month_week?: number;
  month_weekday?: string;
  month_last_day?: boolean;
  from_completion: boolean;
  fall_behind: 'keep' | 'latest' | 'wait';
  until?: string;
  paused: boolean;
  resume_day?: string;
  next?: string;
}

export interface TaskDetails extends Task {
  notes: string;
  attachments: { title: string; path: string }[];
  repeat?: Repeat;
}

export interface Item {
  id: string;
  title: string;
  color?: string;
  open: number;
  hidden?: true;
  archived?: true;
  folder_id?: string | null;
}

export interface Folder {
  id: string;
  title: string;
  parent_id?: string | null;
}

export interface Section {
  id: string;
  title: string;
  project_id: string;
}

export interface Lists {
  inbox_open: number;
  projects: Item[];
  folders: Folder[];
  sections: Section[];
  tags: Item[];
}

export interface TodayView {
  day: string;
  overdue: Task[];
  tasks: Task[];
  done: Task[];
  totals: { spent_min: number; left_min: number; without_break_min?: number };
}

/** A copy of a repeating task that does not exist yet. */
export interface Coming {
  repeat_id: string;
  title: string;
  day: string;
  time?: string | null;
  estimate_min?: number | null;
  project_id?: string | null;
}

export interface RangeView {
  day: string;
  tasks: Task[];
  deadlines: Task[];
  repeats: Coming[];
}

export interface Panel {
  title: string;
  tag_ids: string[];
  without_tag_ids: string[];
  project_id?: string | null;
  status: 'open' | 'done' | 'all';
  tasks?: Task[];
}

export interface Board {
  id: string;
  title: string;
  cols: number;
  panels: Panel[];
}

export interface Habit {
  id: string;
  title: string;
  kind: 'count' | 'time';
  goal: number;
  weekdays: string[];
  direction: 'build' | 'avoid';
  archived?: true;
  today: number;
  streak: number;
  last_30_days: Record<string, number>;
}

export interface WorkEntry {
  day: string;
  task_id: string;
  task: string;
  parent?: string | null;
  project_id?: string | null;
  project?: string | null;
  spent_min: number;
  done: boolean;
}

export interface Worklog {
  entries: WorkEntry[];
  days: { day: string; mood: number | null; note: string }[];
}

export interface Report {
  spent_min: number;
  tasks_done: number;
  focus_min: number;
  by_day: { day: string; spent_min: number }[];
  done_by_day: { day: string; tasks_done: number }[];
  by_project: { project_id: string | null; project: string; spent_min: number }[];
}

export interface Note {
  id: string;
  content: string;
  pinned?: true;
  project_id?: string;
  project?: string;
}

export interface Timer {
  running: boolean;
  task_id?: string;
  title?: string;
  project_id?: string;
  at_ms?: number;
  spent_ms?: number;
}

export type FocusMode = 'pomodoro' | 'flowtime' | 'countdown';
export interface Focus {
  active: boolean;
  mode?: FocusMode;
  phase?: 'work' | 'break';
  task_id?: string | null;
  paused?: boolean;
  rounds?: number;
  at_ms?: number;
  elapsed_ms?: number;
  length_ms?: number | null;
}

export interface Settings {
  language: 'en' | 'fa';
  theme: 'system' | 'light' | 'dark';
  calendar: 'gregorian' | 'jalali';
  day_first: boolean;
  week_start: number;
  reduce_motion: boolean;
  low_memory: boolean;
  sidebar_open: boolean;
  auto_update: boolean;
  widget: boolean;
  day_start_hour: number;
  remind_at_start: boolean;
  idle_min: number;
  break_after_min: number;
  still_busy_min: number;
  focus_min: number;
  break_min: number;
  long_break_min: number;
  shortcut_show: string | null;
  shortcut_add: string | null;
}

export interface Backup {
  name: string;
  at: string;
  kind: 'daily' | 'manual' | 'restore' | 'import' | 'update' | 'connect';
  size: number;
}

export interface Change {
  by?: string;
  by_kind: 'user' | 'ai' | 'cli' | 'system' | 'device';
  /** From another device: what AIs did there. `count` is that of them all. */
  steps?: Change[];
  count?: number;
  action?: string;
  change_id?: number | null;
  changes?: { count: number; items: { type: string; id: string; action: string; title: string }[] } | null;
}

export interface Span {
  kind: string;
  start: number;
  end: number;
}

export interface AiClient {
  id: string;
  title: string;
  file: string;
  installed: boolean;
  connected: boolean;
  snippet: string;
}

export interface ApiError {
  code: string;
  message: string;
  options?: string[];
}

export const rpc = <T>(method: string, params: object = {}) => invoke<T>('rpc', { method, params });
