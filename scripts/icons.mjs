// Turns the icons the app uses into vector paths, so that the font with its
// thousands of icons does not have to ship. The font is Material Symbols
// Outlined, Apache 2.0, the one the original app uses.
//
//   npm i harfbuzzjs fontverter   (somewhere outside the repository)
//   node scripts/icons.mjs <that folder>/node_modules <material-symbols-outlined.woff2>
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const NAMES = {
  today: 'wb_sunny',
  inbox: 'inbox',
  upcoming: 'edit_calendar',
  project: 'list_alt',
  tag: 'label',
  plus: 'add',
  check: 'check',
  close: 'close',
  search: 'search',
  sidebar: 'menu',
  down: 'expand_more',
  forward: 'chevron_right',
  back: 'chevron_left',
  undo: 'undo',
  redo: 'redo',
  trash: 'delete_forever',
  repeat: 'repeat',
  note: 'chat',
  clock: 'schedule',
  alarm: 'alarm',
  urgent: 'priority_high',
  flag: 'flag',
  settings: 'settings',
  connect: 'smart_toy',
  computer: 'computer',
  file: 'attach_file',
  play: 'play_arrow',
  pause: 'pause',
  panel: 'dock_to_left',
  estimate: 'hourglass_empty',
  worked: 'timelapse',
  timer: 'timer',
  send: 'send',
  subtasks: 'list',
  event: 'event',
  tomorrow: 'wb_twilight',
  nextWeek: 'next_week',
  clear: 'event_busy',
  none: 'remove',
  low: 'keyboard_arrow_down',
  medium: 'keyboard_arrow_up',
  high: 'keyboard_double_arrow_up',
  light: 'light_mode',
  dark: 'dark_mode',
  system: 'contrast',
  more: 'more_vert',
  edit: 'edit',
  archive: 'archive',
  unarchive: 'unarchive',
  shown: 'visibility',
  hidden: 'visibility_off',
  section: 'playlist_add',
  backlog: 'inventory_2',
  focus: 'center_focus_strong',
  skip: 'skip_next',
  stop: 'stop',
  remind: 'notifications',
  link: 'link',
  planner: 'calendar_view_week',
  calendar: 'calendar_month',
  boards: 'view_kanban',
  habits: 'routine',
  notes: 'sticky_note_2',
  stats: 'bar_chart',
  endday: 'done_all',
  pin: 'keep',
  minus: 'remove',
  restore: 'restore_from_trash',
  download: 'download',
  streak: 'local_fire_department',
  mood1: 'sentiment_very_dissatisfied',
  mood2: 'sentiment_dissatisfied',
  mood3: 'sentiment_neutral',
  mood4: 'sentiment_satisfied',
  mood5: 'sentiment_very_satisfied',
};

const [modules, source] = process.argv.slice(2).map((x) => resolve(x));
const hb = await import(pathToFileURL(join(modules, 'harfbuzzjs/dist/index.mjs')));
const { convert } = createRequire(join(modules, 'x.js'))('fontverter');
const face = new hb.Face(new hb.Blob(await convert(readFileSync(source), 'truetype')), 0);
const font = new hb.Font(face);
const scale = 24 / face.upem;
const FILLED = new Set(['play', 'pause', 'skip', 'stop']);

const paths = {};
for (const [key, name] of Object.entries(NAMES)) {
  font.setVariations([new hb.Variation('FILL', FILLED.has(key) ? 1 : 0)]);
  const buffer = new hb.Buffer();
  buffer.addText(name);
  buffer.guessSegmentProperties();
  hb.shape(font, buffer);
  const glyphs = buffer.getGlyphInfosAndPositions();
  if (glyphs.length !== 1) throw new Error(`the font has no icon ${name}`);
  // Into a box of 24 by 24, with y pointing down.
  paths[key] = font.glyphToPath(glyphs[0].codepoint).replace(/([MLQC])([^MLQCZ]*)/g, (_, command, numbers) => {
    const at = numbers.split(/[ ,]+/).filter(Boolean).map((n, i) => +(i % 2 ? 24 - n * scale : n * scale).toFixed(2));
    return command + at.join(' ');
  });
}
const target = resolve(import.meta.dirname, '../ui/src/assets/icons.json');
writeFileSync(target, JSON.stringify(paths, null, 2) + '\n');
console.log(`${Object.keys(paths).length} icons, ${(JSON.stringify(paths).length / 1024).toFixed(1)} KB`);
