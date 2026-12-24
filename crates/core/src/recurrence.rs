//! When a repeating task falls due.
//!
//! Follows the original app's `task-repeat-cfg/store/*` functions (MIT, see
//! THIRD-PARTY-LICENSES.txt) and is checked against their output in
//! `tests/golden.rs`. The one addition is that months and years follow the
//! calendar the user chose.

use crate::calendar::{weekday, Calendar};
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cycle {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// What a monthly schedule is tied to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonthlyAnchor {
    /// The start date's day of month.
    #[default]
    StartDay,
    LastDay,
    /// The `n`th weekday (Sunday = 0); -1 means the last one.
    NthWeekday { n: i32, weekday: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub calendar: Calendar,
    pub cycle: Cycle,
    pub every: u32,
    /// Bit 0 is Sunday. Only used by weekly schedules.
    pub weekdays: u8,
    pub anchor: MonthlyAnchor,
    pub start: Option<NaiveDate>,
    /// Inclusive last day an occurrence may fall on.
    pub until: Option<NaiveDate>,
    /// Day of the last created occurrence, or of the last completion.
    pub last_created: Option<NaiveDate>,
    pub from_completion: bool,
    pub skipped: Vec<NaiveDate>,
}

const SCAN_DAYS: u32 = 365 * 2;
const SCAN_MONTHS: u32 = 24;
const SCAN_YEARS: u32 = 10;

fn epoch() -> NaiveDate {
    NaiveDate::default()
}

fn plus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_add_days(Days::new(days)).unwrap_or(NaiveDate::MAX)
}

fn minus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_sub_days(Days::new(days)).unwrap_or(NaiveDate::MIN)
}

impl Schedule {
    fn on_cycle(&self, diff: i64) -> bool {
        diff >= 0 && diff % self.every as i64 == 0
    }

    fn on_weekday(&self, date: NaiveDate) -> bool {
        self.weekdays >> weekday(date) & 1 == 1
    }

    /// After completion the schedule counts from the last completion, unless
    /// the start date was moved past it.
    fn effective_start(&self) -> NaiveDate {
        match (self.from_completion, self.last_created) {
            (true, Some(last)) if self.start.is_none_or(|s| s <= last) => last,
            _ => self.start.unwrap_or(epoch()),
        }
    }

    fn months_between(&self, from: NaiveDate, to: NaiveDate) -> i64 {
        let (fy, fm, _) = self.calendar.ymd(from);
        let (ty, tm, _) = self.calendar.ymd(to);
        (ty - fy) as i64 * 12 + tm as i64 - fm as i64
    }

    fn month_shift(&self, date: NaiveDate, delta: i32, day: u32) -> Option<NaiveDate> {
        let (y, m, _) = self.calendar.ymd(date);
        self.calendar.month_day(y, m, delta, day)
    }

    /// `month`/`day` in the year `delta` years after `date`'s, clamped.
    fn year_shift(&self, date: NaiveDate, delta: i32, month: u32, day: u32) -> Option<NaiveDate> {
        self.calendar.month_day(self.calendar.ymd(date).0 + delta, month, 0, day)
    }

    fn month_repeat_day(&self, start: NaiveDate) -> u32 {
        match self.anchor {
            MonthlyAnchor::LastDay => 31,
            _ => self.calendar.ymd(start).2,
        }
    }

    fn nth_weekday(&self, year: i32, month: u32, n: i32, wanted: u32) -> Option<NaiveDate> {
        if n == -1 {
            let last = self.calendar.month_day(year, month, 0, 31)?;
            Some(minus(last, ((weekday(last) + 7 - wanted) % 7) as u64))
        } else {
            let first = self.calendar.date(year, month, 1)?;
            Some(plus(first, ((wanted + 7 - weekday(first)) % 7) as u64 + (n as u64 - 1) * 7))
        }
    }

    /// Walks months from `from`'s in one direction to the first nth weekday
    /// that `accept` approves. `accept` also gets the first day of that month.
    fn find_nth_weekday(
        &self,
        (n, wanted): (i32, u32),
        from: NaiveDate,
        direction: i32,
        months: u32,
        accept: impl Fn(NaiveDate, NaiveDate) -> bool,
    ) -> Option<NaiveDate> {
        (0..months as i32).find_map(|i| {
            let month = self.month_shift(from, i * direction, 1)?;
            let (y, m, _) = self.calendar.ymd(month);
            self.nth_weekday(y, m, n, wanted).filter(|&d| accept(d, month))
        })
    }

    fn before_end(&self, date: Option<NaiveDate>) -> Option<NaiveDate> {
        date.filter(|&d| self.until.is_none_or(|end| d <= end))
    }

    /// First occurrence on or after the start date.
    pub fn first(&self) -> Option<NaiveDate> {
        let start = self.start.filter(|_| self.every >= 1)?;
        let first = match (self.cycle, self.anchor) {
            (Cycle::Monthly, MonthlyAnchor::NthWeekday { n, weekday }) => {
                self.find_nth_weekday((n, weekday), start, 1, 2, |d, _| d >= start)
            }
            (Cycle::Monthly, MonthlyAnchor::LastDay) => self.month_shift(start, 0, 31),
            (Cycle::Weekly, _) => (0..7).map(|i| plus(start, i)).find(|&d| self.on_weekday(d)),
            _ => Some(start),
        };
        self.before_end(first)
    }

    /// First occurrence after both `from` and the last created one. With
    /// `inclusive`, the first one on or after `from`, whatever was created.
    pub fn next(&self, from: NaiveDate, inclusive: bool) -> Option<NaiveDate> {
        self.before_end(self.next_ignoring_end(from, inclusive))
    }

    fn next_ignoring_end(&self, from: NaiveDate, inclusive: bool) -> Option<NaiveDate> {
        if self.every < 1 {
            return None;
        }
        let start = self.effective_start();
        let floor = if inclusive { from } else { NaiveDate::MIN };
        let last = if inclusive { epoch() } else { self.last_created.unwrap_or(epoch()) };
        let check = if inclusive { from } else { plus(from.max(last), 1) };
        match self.cycle {
            Cycle::Daily => (0..SCAN_DAYS)
                .map(|i| plus(check, i as u64))
                .find(|&d| self.on_cycle((d - start).num_days())),
            Cycle::Weekly => (0..SCAN_DAYS).map(|i| plus(check, i as u64)).find(|&d| {
                self.on_cycle((d - start).num_days().div_euclid(7)) && self.on_weekday(d)
            }),
            Cycle::Monthly => {
                if let MonthlyAnchor::NthWeekday { n, weekday } = self.anchor {
                    return self.find_nth_weekday((n, weekday), check, 1, SCAN_MONTHS, |d, month| {
                        d >= check && self.on_cycle(self.months_between(start, month))
                    });
                }
                let day = self.month_repeat_day(start);
                let skip = i32::from(self.months_between(last, check) == 0);
                (0..SCAN_MONTHS as i32)
                    .filter_map(|i| self.month_shift(check, skip + i, day))
                    .find(|&d| self.on_cycle(self.months_between(start, d)) && d >= floor)
            }
            Cycle::Yearly => {
                let (start_year, month, day) = self.calendar.ymd(start);
                let this_year = self.year_shift(check, 0, month, day)?;
                let skip = i32::from(this_year <= last);
                (0..SCAN_YEARS as i32)
                    .filter_map(|i| self.year_shift(check, skip + i, month, day))
                    .find(|&d| {
                        let years = self.calendar.ymd(d).0 - start_year;
                        self.on_cycle(years as i64) && d >= floor
                    })
            }
        }
    }

    /// Newest occurrence on or before `today` that has not been created yet.
    pub fn newest_due(&self, today: NaiveDate) -> Option<NaiveDate> {
        if self.every < 1 {
            return None;
        }
        let today = self.until.map_or(today, |end| today.min(end));
        let start = self.effective_start();
        let last = self.last_created.unwrap_or(epoch());
        if start > today {
            return None;
        }
        let every = self.every;
        match self.cycle {
            Cycle::Daily => (0..=every as u64)
                .map(|i| minus(today, i))
                .take_while(|&d| d > last && d >= start)
                .find(|&d| self.on_cycle((d - start).num_days())),
            Cycle::Weekly => (0..=every as u64 * 7)
                .map(|i| minus(today, i))
                .take_while(|&d| d > last && d >= start)
                .find(|&d| self.on_cycle((d - start).num_days() / 7) && self.on_weekday(d)),
            Cycle::Monthly => {
                if let MonthlyAnchor::NthWeekday { n, weekday } = self.anchor {
                    return self.find_nth_weekday((n, weekday), today, -1, every + 1, |d, month| {
                        d <= today && d > last && self.on_cycle(self.months_between(start, month))
                    });
                }
                let day = self.month_repeat_day(start);
                let skip = i32::from(self.month_shift(today, 0, day)? > today);
                (0..every as i32)
                    .filter_map(|i| self.month_shift(today, -skip - i, day))
                    .take_while(|&d| d > last && self.months_between(start, d) >= 0)
                    .find(|&d| self.on_cycle(self.months_between(start, d)))
            }
            Cycle::Yearly => {
                let (start_year, month, day) = self.calendar.ymd(start);
                let skip = i32::from(self.year_shift(today, 0, month, day)? > today);
                (0..every as i32)
                    .filter_map(|i| self.year_shift(today, -skip - i, month, day))
                    .map(|d| (d, (self.calendar.ymd(d).0 - start_year) as i64))
                    .take_while(|&(d, years)| d > last && years >= 0)
                    .find(|&(_, years)| self.on_cycle(years))
                    .map(|(d, _)| d)
            }
        }
    }

    /// Next occurrence that will really be created: passes over skipped days.
    pub fn next_created(&self, from: NaiveDate) -> Option<NaiveDate> {
        let mut next = self.next(from, false);
        // Pinned, or a completion-based schedule would restart at the skipped day.
        let mut pinned = Schedule {
            start: Some(self.effective_start()),
            from_completion: false,
            ..self.clone()
        };
        for _ in 0..self.skipped.len() {
            match next {
                Some(day) if self.skipped.contains(&day) => {
                    pinned.last_created = Some(day);
                    next = pinned.next(day, false);
                }
                _ => break,
            }
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jalali(y: i32, m: u32, d: u32) -> NaiveDate {
        Calendar::Jalali.date(y, m, d).unwrap()
    }

    fn schedule(cycle: Cycle, start: NaiveDate) -> Schedule {
        Schedule {
            calendar: Calendar::Jalali,
            cycle,
            every: 1,
            weekdays: 0,
            anchor: MonthlyAnchor::StartDay,
            start: Some(start),
            until: None,
            last_created: None,
            from_completion: false,
            skipped: vec![],
        }
    }

    fn run(s: &Schedule, from: NaiveDate, n: usize) -> Vec<(i32, u32, u32)> {
        let mut from = from;
        (0..n)
            .map(|_| {
                let next = s.next(from, true).unwrap();
                from = plus(next, 1);
                Calendar::Jalali.ymd(next)
            })
            .collect()
    }

    #[test]
    fn jalali_month_end_clamps_and_recovers() {
        let start = jalali(1404, 6, 31);
        let s = schedule(Cycle::Monthly, start);
        assert_eq!(
            run(&s, start, 8),
            [
                (1404, 6, 31),
                (1404, 7, 30),
                (1404, 8, 30),
                (1404, 9, 30),
                (1404, 10, 30),
                (1404, 11, 30),
                (1404, 12, 29),
                (1405, 1, 31)
            ]
        );
    }

    #[test]
    fn jalali_leap_day_repeats_yearly() {
        let start = jalali(1403, 12, 30);
        let s = schedule(Cycle::Yearly, start);
        assert_eq!(
            run(&s, start, 6),
            [
                (1403, 12, 30),
                (1404, 12, 29),
                (1405, 12, 29),
                (1406, 12, 29),
                (1407, 12, 29),
                (1408, 12, 30)
            ]
        );
    }

    #[test]
    fn jalali_last_saturday_of_month() {
        let start = jalali(1405, 1, 1);
        let mut s = schedule(Cycle::Monthly, start);
        s.anchor = MonthlyAnchor::NthWeekday { n: -1, weekday: 6 };
        for (y, m, d) in run(&s, start, 12) {
            assert_eq!(weekday(jalali(y, m, d)), 6);
            assert!(d + 7 > Calendar::Jalali.days_in_month(y, m));
        }
    }
}
