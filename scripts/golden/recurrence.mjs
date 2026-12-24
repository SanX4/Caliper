// Small seeded generator, so the fixture only changes when the inputs do.
const rng = (seed) => () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const DAYS = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];
const iso = (d) => d && d.toISOString().slice(0, 10);
const noon = (s) => new Date(s + 'T12:00:00Z');
const addDays = (s, n) => iso(new Date(noon(s).getTime() + n * 86400000));

export const recurrenceCases = (ref) => {
  const r = rng(20260101);
  const pick = (a) => a[Math.floor(r() * a.length)];
  const int = (lo, hi) => lo + Math.floor(r() * (hi - lo + 1));
  // Month ends and leap days are where these functions differ from naive code.
  const starts = ['2024-02-29', '2024-01-31', '2023-12-31', '2025-01-30', '2025-02-28', '2026-03-31', '2024-08-31'];
  const rows = [];
  for (let i = 0; i < 2400; i++) {
    const cycle = pick(['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY']);
    const startDate = r() < 0.35 ? pick(starts) : addDays('2023-06-01', int(0, 1200));
    const cfg = { repeatCycle: cycle, repeatEvery: r() < 0.5 ? 1 : int(2, 6), startDate };
    if (cycle === 'WEEKLY') DAYS.forEach((d) => { if (r() < 0.35) cfg[d] = true; });
    if (cycle === 'MONTHLY') {
      const k = r();
      if (k < 0.3) { cfg.monthlyWeekOfMonth = pick([1, 2, 3, 4, -1]); cfg.monthlyWeekday = int(0, 6); }
      else if (k < 0.45) cfg.monthlyLastDay = true;
    }
    const from = addDays(startDate, r() < 0.15 ? -int(1, 60) : int(0, cycle === 'YEARLY' ? 2500 : 500));
    if (r() < 0.6) cfg.lastTaskCreationDay = addDays(from, -int(0, cycle === 'DAILY' ? 6 : 70));
    if (r() < 0.2) cfg.repeatUntilDay = addDays(from, int(-40, 90));
    if (r() < 0.2) cfg.repeatFromCompletionDate = true;
    const inclusive = r() < 0.3;
    const base = { lastTaskCreation: 0, id: 'x', ...cfg };
    const next = ref.getNextRepeatOccurrence(base, noon(from), { inclusive });
    if (next && r() < 0.2) {
      const second = ref.getNextRepeatOccurrence({ ...base, lastTaskCreationDay: iso(next) }, next);
      cfg.deletedInstanceDates = [iso(next), ...(second && r() < 0.5 ? [iso(second)] : [])];
      base.deletedInstanceDates = cfg.deletedInstanceDates;
    }
    rows.push({
      cfg, from, inclusive,
      next: iso(next) ?? null,
      newest: iso(ref.getNewestPossibleDueDate(base, noon(from))) ?? null,
      first: iso(ref.getFirstRepeatOccurrence(base)) ?? null,
      created: iso(ref.getNextCreatedOccurrence(base, noon(from))) ?? null,
    });
  }
  return rows;
};
