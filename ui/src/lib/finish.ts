import type { Task } from './api';

const MINUTE = 60000;
const rest = (x: Task) => Math.max(0, (x.estimate_min ?? 0) - (x.spent_min ?? 0));

/**
 * When today's work would be finished, from `now` on: tasks with a set time
 * stay where they are, and the others fill the time around them. `slack` is
 * how long nothing can be done without this moving.
 */
export function finish(tasks: Task[], leftMin: number, now: number): { at: number; slack: number } {
  const set = tasks
    .filter((x) => !x.done && (x.due?.length ?? 0) > 10)
    .map((x) => {
      // Like the total: subtasks with estimates count instead of their task.
      const parts = (x.subtasks ?? []).filter((s) => s.estimate_min);
      const min = parts.length ? parts.reduce((sum, s) => sum + (s.done ? 0 : rest(s)), 0) : rest(x);
      return { start: new Date(x.due!).getTime(), length: min * MINUTE };
    })
    .sort((a, b) => a.start - b.start);
  let loose = Math.max(0, leftMin * MINUTE - set.reduce((sum, x) => sum + x.length, 0));
  let at = now;
  let slack = 0;
  for (const x of set) {
    const gap = Math.max(0, x.start - at);
    const used = Math.min(gap, loose);
    loose -= used;
    slack += gap - used;
    at += gap + x.length;
  }
  return { at: at + loose, slack };
}
