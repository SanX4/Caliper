import { readFileSync } from 'node:fs';

// Shared with the test that reads the results.
const lists = JSON.parse(readFileSync(new URL('../../crates/core/tests/fixtures/quick_add_lists.json', import.meta.url), 'utf8'));
const item = ([id, title]) => ({ id, title });
const tags = lists.tags.map(item);
const projects = [...lists.projects.map(item), { id: 'p4', title: 'Old', isArchived: true }].sort((a, b) => a.id.localeCompare(b.id));
const config = { isEnableDue: true, isEnableDeadline: true, isEnableProject: true, isEnableTag: true, isEnablePriority: true };

// Wednesday morning, Friday evening, a month end and a leap day.
const NOWS = ['2026-01-14T10:20:00Z', '2026-07-17T18:05:00Z', '2025-01-31T09:00:00Z', '2028-02-29T23:30:00Z'];

const dates = [
  'today', 'tomorrow', 'tmr', 'tonight', 'yesterday', 'monday', 'wednesday', 'fri', 'next friday', 'next week', 'next month',
  'this friday', 'in 3 days', 'in 2 weeks', 'in 1 month', 'in 2 hours', 'in 30 minutes', 'dec 20', '20 dec', 'december 24', 'Feb 3rd', '3rd of march',
  '2026-12-01', '3/1', '12/25', '3/1/2027', 'jan 5 2027', '5 jan 2027',
];
const times = ['', ' 3pm', ' 15:00', ' at 9:30', ' at 5pm', ' 8am', ' 9:15am'];
const timeOnly = ['3pm', '15:00', '9:30', '8am', '12am', '12pm', '12', '4', '15', '24', '9h', '09h', '14h30', '25h', 'noon', 'midnight', 'at 5pm', '5:45 pm'];
const repeats = [
  'daily', 'weekly', 'monthly', 'yearly', 'annually', 'every day', 'every week', 'every month', 'every year', 'every monday', 'every fri',
  'every wednesday', 'every 15th', 'every 31st', 'every 32nd', 'every weekday', 'every workday', 'every 2 days', 'every 3 weeks', 'every 1 week',
  'every 2 fridays', 'every 0 days', 'every 2 weekdays', 'every 6 months', 'every 2 years', 'every quarter',
];
const misc = [
  'Plain title', 'Buy milk 30m', 'Write report 1h30m', 'Fix 1h/2h', 'Fix 30m/', 'Call 1.5h', 'Read t45m book', 'x 90m p1', 'p2 first', 'mid p3 title', 'p1 p3 both',
  'mp3 player', 'Fix P1 incident', 'task p4', 'p10 thing',
  'Task #home', 'Task #new', 'Task #home #urgent #new', '#5401 issue', 'fix #5401', 'Fun title#blu', 'Focus #Deep Work now', '#deep work', '#Deep thing', 'a #home b #home',
  'Task +Work', 'Task +Work Inbox', '+Work in progress', '+wor', 'Task +somepro', '+Some Pro', '+Some Project Title do the thing', '+Home work on taxes', 'C++ code', 'a+Work', '+Old thing', '+nope',
  'Task +Work #home @tomorrow 3pm 30m p1', 'Plan trip @tomorrow #home +Work 1h', '#home +Work p2 45m title @fri',
  'mail max@example.com today', 'mail max@example.com @tomorrow', 'lunch@12', 'Ping @anna re issue 7', 'Task @15th', 'Done!', 'wow! !tomorrow', 'Pay rent !friday', 'Pay !dec 20 3pm @tomorrow',
  'Pay !5', 'Meet @2monday', 'Meet @1monday', 'Meet @2 mon', 'Meet @4TUE 3pm', 'Meet @9monday', 'Meet @10 fri', 'Meet @2m', 'Task @2monday, then',
  'Water plants @every friday.', 'Standup @every monday and friday', 'Standup @every weekday 6am', 'Gym @every friday 3pm', 'Gym @weekly 6am', 'Gym @monthly 6am', 'Gym @every 15th 8am', 'Gym @yearly 6am',
  'Task @tomorrow @daily', 'Task @some day every year', 'Task @every friday#home',
  'Look https://example.com/a b', '@', '#', '+', '!', '  spaced   out  ', 'Task @25/4 90m', 'Task @someday', 'Review @tomorrow the doc', 'Task @tomorrow evening 1h',
  ...lists.persian_inputs,
];

export const quickAddCases = async (ref) => {
  const inputs = [...misc];
  for (const d of dates) for (const t of times) inputs.push(`Task @${d}${t}`);
  for (const d of timeOnly) inputs.push(`Task @${d}`, `Task !${d}`);
  for (const d of repeats) inputs.push(`Task @${d}`, `Task @${d} 6pm x`);
  const rows = [];
  for (const now of NOWS) {
    for (const input of inputs) {
      const at = new Date(now);
      const res = await ref.shortSyntax({ title: input, tagIds: [] }, config, tags, projects, at, 'combine', true);
      const c = res?.taskChanges ?? {};
      const stamp = (ms) => (ms == null ? undefined : new Date(ms).toISOString().slice(0, 16));
      const rep = res?.repeat;
      rows.push({
        now: now.slice(0, 16), input,
        title: c.title ?? input,
        priority: c.priority, estimate: c.timeEstimate,
        spent: c.timeSpentOnDay && Object.values(c.timeSpentOnDay)[0],
        due: stamp(c.dueWithTime), dueHasTime: c.dueWithTime == null ? undefined : c.hasPlannedTime !== false,
        deadline: stamp(c.deadlineWithTime), deadlineHasTime: c.deadlineWithTime == null ? undefined : !!c.hasDeadlineTime,
        project: res?.projectId, tags: c.tagIds, newTags: res?.newTagTitles?.length ? res.newTagTitles : undefined,
        repeat: rep ? (rep.type === 'PRESET' ? rep.quickSetting : `${rep.repeatCycle}/${rep.repeatEvery}`) : undefined,
        ranges: res?.parsedRanges?.length ? res.parsedRanges.map((x) => `${x.type}:${x.start}-${x.end}`).join(' ') : undefined,
      });
    }
  }
  return rows;
};
