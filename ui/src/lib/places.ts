// What can be done with projects, tags and sections, for their menus.
import type { MenuItem } from '../components/Menu.svelte';
import { app } from './app.svelte';
import { t } from './i18n.svelte';

/** Screens that take the whole width and scroll inside of themselves. */
export const FULL = new Set<string>(['planner', 'calendar', 'boards', 'focus']);

/** For the user to choose from. The first two are the defaults. */
export const COLORS = ['#29a1aa', '#a05db1', '#6495ed', '#4caf50', '#8bc34a', '#ffc107', '#ff9800', '#f44336', '#ff4081', '#795548', '#607d8b', '#9e9e9e'];

const project = (change: object) => void app.run('manage_projects', change);

export function projectMenu(id: string): MenuItem[] {
  const p = app.lists.projects.find((x) => x.id === id);
  if (!p) return [];
  return [
    { label: t('edit'), icon: 'edit', run: () => (app.editing = { kind: 'project', id, title: p.title, color: p.color, folder: p.folder_id }) },
    { label: t('section.new'), icon: 'section', run: () => (app.editing = { kind: 'section', project: id }) },
    { label: t(p.hidden ? 'project.unhide' : 'project.hide'), icon: p.hidden ? 'shown' : 'hidden', run: () => project({ update: [{ id, hidden: !p.hidden }] }) },
    { label: t(p.archived ? 'project.unarchive' : 'project.archive'), icon: p.archived ? 'unarchive' : 'archive', run: () => (p.archived ? project({ update: [{ id, archived: false }] }) : void app.archive('project', id, p.title)) },
    'line',
    { label: t('task.delete'), icon: 'trash', danger: true, run: () => project({ delete: [id] }) },
  ];
}

export function folderMenu(id: string): MenuItem[] {
  const f = app.lists.folders.find((x) => x.id === id);
  if (!f) return [];
  return [
    { label: t('edit'), icon: 'edit', run: () => (app.editing = { kind: 'folder', id, title: f.title, folder: f.parent_id }) },
    { label: t('project.new'), icon: 'plus', run: () => (app.editing = { kind: 'project', folder: id }) },
    'line',
    { label: t('task.delete'), icon: 'trash', danger: true, run: () => project({ kind: 'folder', delete: [id] }) },
  ];
}

export function tagMenu(id: string): MenuItem[] {
  const g = app.lists.tags.find((x) => x.id === id);
  if (!g) return [];
  return [
    { label: t('edit'), icon: 'edit', run: () => (app.editing = { kind: 'tag', id, title: g.title, color: g.color }) },
    'line',
    { label: t('task.delete'), icon: 'trash', danger: true, run: () => void app.run('manage_tags', { delete: [id] }) },
  ];
}

export function sectionMenu(id: string): MenuItem[] {
  const s = app.lists.sections.find((x) => x.id === id);
  if (!s) return [];
  return [
    { label: t('edit'), icon: 'edit', run: () => (app.editing = { kind: 'section', id, title: s.title, project: s.project_id }) },
    'line',
    { label: t('task.delete'), icon: 'trash', danger: true, run: () => project({ kind: 'section', delete: [id] }) },
  ];
}
