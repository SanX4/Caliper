// What can be done with a task by a right click, wherever it is shown.
import type { IconName } from '../components/Icon.svelte';
import type { MenuItem, Tile } from '../components/Menu.svelte';
import type { Priority, Task } from './api';
import { app } from './app.svelte';
import { onPhone } from './host';
import { addDays, t, type Key } from './i18n.svelte';

/** `several`: all the tasks a command is for, when more are selected. */
export function taskMenu(task: Task, several: Task[] = [task]): MenuItem[] {
  const done = !!task.done;
  const active = app.timer.task_id === task.id;
  const sections = app.route.view === 'project' && !task.parent_id ? app.lists.sections.filter((s) => s.project_id === task.project_id) : [];
  const ids = several.map((x) => x.id);
  const day = (label: string, icon: IconName, value: string | null): Tile => ({
    label,
    icon,
    checked: !!value && task.due?.slice(0, 10) === value,
    run: () => app.setDay(several, value),
  });
  const level = (value: Priority | null, icon: IconName, color?: string): Tile => ({
    label: t(value ? (`priority.${value}` as Key) : 'task.none'),
    icon,
    color,
    checked: (task.priority ?? null) === value,
    run: () => app.run('update_tasks', { tasks: ids.map((id) => ({ id, priority: value })) }),
  });
  return [
    {
      label: t('task.due'),
      tiles: [
        day(t('today'), 'today', app.today.day),
        day(t('tomorrow'), 'tomorrow', addDays(app.today.day, 1)),
        day(t('nextWeek'), 'nextWeek', addDays(app.today.day, 7)),
        day(t('noDate'), 'clear', null),
      ],
    },
    {
      label: t('task.priority'),
      tiles: [level(null, 'none'), level('low', 'low', 'var(--primary)'), level('medium', 'medium', 'var(--warning)'), level('high', 'high', 'var(--danger)')],
    },
    'line',
    { label: t(active ? 'task.stop' : 'task.start'), icon: active ? 'pause' : 'play', hint: 'T', run: () => app.toggleTimer(task.id) },
    { label: t(done ? 'task.reopen' : 'task.complete'), icon: 'check', hint: t('key.space'), run: () => app.setDone(several, !done) },
    { label: t('task.open'), icon: 'panel', hint: 'Enter', run: () => app.open(task.id) },
    ...(onPhone && app.listing ? [{ label: t('task.select'), icon: 'subtasks' as const, run: () => app.pick(task.id, 'toggle') }] : []),
    ...(app.route.view === 'project' && !task.parent_id && !done
      ? [
          'line' as const,
          ...(sections.length
            ? [
                { heading: t('section') },
                ...[{ id: null, title: t('task.none') }, ...sections].map((s) => ({
                  label: s.title,
                  checked: (task.section_id ?? null) === s.id,
                  run: () => void app.run('update_tasks', { tasks: ids.map((id) => ({ id, section: s.id })) }),
                })),
              ]
            : []),
          {
            label: t(task.backlog ? 'task.fromBacklog' : 'task.toBacklog'),
            icon: 'backlog' as const,
            run: () => void app.run('update_tasks', { tasks: ids.map((id) => ({ id, backlog: !task.backlog })) }),
          },
        ]
      : []),
    'line',
    { label: t('task.delete'), icon: 'trash', hint: 'Del', danger: true, run: () => app.remove(ids) },
  ];
}
