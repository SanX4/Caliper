//! Finds a date or time phrase in text. Replaces the original's chrono-node.

use super::{english, persian};
use crate::calendar::{weekday, Calendar};
use chrono::{Days, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};

pub struct Clock {
    pub now: NaiveDateTime,
    /// 3/1 means the 3rd of January rather than March 1st.
    pub day_first: bool,
    pub calendar: Calendar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateKind {
    /// Taken as is.
    Fixed,
    /// Moves on a week when already past.
    Weekday,
    /// Moves on a year when already past.
    DayMonth,
}

/// The day half of a phrase, before it is combined with a time.
#[derive(Debug, Clone, Copy)]
pub struct DayPart {
    pub date: NaiveDate,
    pub kind: DateKind,
    pub calendar: Calendar,
    /// "tonight": an hour given as 9 then means 21.
    pub evening: bool,
    pub end: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct TimePart {
    pub time: NaiveTime,
    /// AM or PM was said, or the hour leaves no doubt.
    pub certain_half: bool,
    /// Just digits. Counts only next to a day.
    pub bare: bool,
    pub end: usize,
}

#[derive(Debug, Clone, Copy)]
pub enum Part {
    Day(DayPart),
    /// "in 2 hours"
    Moment(NaiveDateTime, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct When {
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
    /// Only a clock time was given; `date` is its next occurrence.
    pub time_only: bool,
    pub start: usize,
    pub end: usize,
}

pub fn noon() -> NaiveTime {
    NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default()
}

pub fn hm(hour: u32, minute: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(hour, minute, 0)
}

impl Clock {
    pub fn today(&self) -> NaiveDate {
        self.now.date()
    }

    pub fn plus_days(&self, days: i64) -> NaiveDate {
        self.today().checked_add_signed(TimeDelta::days(days)).unwrap_or(self.today())
    }

    pub fn plus_months(&self, date: NaiveDate, months: i32) -> NaiveDate {
        let (y, m, d) = self.calendar.ymd(date);
        self.calendar.month_day(y, m, months, d).unwrap_or(date)
    }

    /// The day `wanted` falls on next, today included.
    pub fn coming_weekday(&self, wanted: u32) -> NaiveDate {
        self.plus_days(((wanted + 7 - weekday(self.today())) % 7) as i64)
    }

    /// Next time the clock shows `time`.
    pub fn next_time(&self, time: NaiveTime) -> NaiveDateTime {
        let at = self.today().and_time(time);
        if at <= self.now {
            at + Days::new(1)
        } else {
            at
        }
    }

    fn settle(&self, day: DayPart, time: Option<TimePart>, start: usize) -> When {
        let clock = time.map(|t| {
            if day.evening && !t.certain_half && t.time.hour() < 12 {
                t.time + TimeDelta::hours(12)
            } else {
                t.time
            }
        });
        let mut date = day.date;
        let past = |d: NaiveDate| d.and_time(clock.unwrap_or(noon())) < self.now;
        match day.kind {
            DateKind::Fixed => {}
            DateKind::Weekday => {
                if past(date) {
                    date = date + Days::new(7);
                }
            }
            DateKind::DayMonth => {
                if past(date) {
                    date = match day.calendar {
                        Calendar::Gregorian => date + Months::new(12),
                        Calendar::Jalali => {
                            let (y, m, d) = Calendar::Jalali.ymd(date);
                            Calendar::Jalali.month_day(y + 1, m, 0, d).unwrap_or(date)
                        }
                    };
                }
            }
        }
        let end = time.map_or(0, |t| t.end).max(day.end);
        When { date, time: clock, time_only: false, start, end }
    }

    fn part_at(&self, text: &[char], at: usize) -> Option<Part> {
        let longest = |a: Option<Part>, b: Option<Part>| match (a, b) {
            (Some(a), Some(b)) => Some(if b.end() > a.end() { b } else { a }),
            (a, b) => a.or(b),
        };
        longest(english::day(self, text, at), persian::day(self, text, at))
    }

    fn time_at(&self, text: &[char], at: usize) -> Option<TimePart> {
        match (english::time(text, at), persian::time(text, at)) {
            (Some(a), Some(b)) => Some(if b.end > a.end { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    /// A phrase starting exactly at `at`.
    pub fn match_at(&self, text: &[char], at: usize) -> Option<When> {
        let day_first = match self.part_at(text, at) {
            Some(Part::Moment(moment, end)) => Some(When {
                date: moment.date(),
                time: Some(moment.time()),
                time_only: false,
                start: at,
                end,
            }),
            Some(Part::Day(day)) => {
                let time = joints(text, day.end).find_map(|next| self.time_at(text, next));
                Some(self.settle(day, time, at))
            }
            None => None,
        };
        let time_first = self.time_at(text, at).and_then(|time| {
            let day = joints(text, time.end).find_map(|next| match self.part_at(text, next) {
                Some(Part::Day(day)) => Some(day),
                _ => None,
            });
            if let Some(day) = day {
                return Some(self.settle(day, Some(time), at));
            }
            if time.bare {
                return None;
            }
            let mut date = self.today();
            if date.and_time(time.time) < self.now {
                date = date + Days::new(1);
            }
            Some(When { date, time: Some(time.time), time_only: true, start: at, end: time.end })
        });
        match (day_first, time_first) {
            (Some(a), Some(b)) => Some(if b.end > a.end { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    /// The first phrase anywhere in `text`.
    pub fn find(&self, text: &[char]) -> Option<When> {
        (0..text.len())
            .filter(|&i| !text[i].is_whitespace())
            .filter(|&i| i == 0 || !super::scan::is_word(text[i - 1]))
            .find_map(|i| self.match_at(text, i))
    }
}

impl Part {
    pub fn end(&self) -> usize {
        match self {
            Part::Day(d) => d.end,
            Part::Moment(_, end) => *end,
        }
    }
}

/// Where the other half may start: after spaces, or after one joining word.
fn joints(text: &[char], end: usize) -> impl Iterator<Item = usize> + '_ {
    let mut s = super::scan::Scan::new(text, end);
    let spaced = s.spaces() > 0;
    let direct = s.at;
    let mut joined = None;
    if s.peek().is_some_and(|c| ",-\u{60c}".contains(c)) {
        s.at += 1;
        s.spaces();
        joined = Some(s.at);
    } else if spaced
        && (s.one_of(&["at", "on", "of", "after", "before"]).is_some()
            || s.any(&super::persian::WORDS.at))
    {
        s.spaces();
        joined = Some(s.at);
    }
    spaced.then_some(direct).into_iter().chain(joined)
}

pub fn fixed(date: NaiveDate, end: usize) -> Part {
    Part::Day(DayPart {
        date,
        kind: DateKind::Fixed,
        calendar: Calendar::Gregorian,
        evening: false,
        end,
    })
}

/// A day and month without a year. Starts from this year.
pub fn day_month(clock: &Clock, calendar: Calendar, month: u32, day: u32, end: usize) -> Option<Part> {
    let year = calendar.ymd(clock.today()).0;
    let date = calendar.date(year, month, day).or_else(|| calendar.date(year + 1, month, day))?;
    Some(Part::Day(DayPart { date, kind: DateKind::DayMonth, calendar, evening: false, end }))
}

pub fn weekday_part(date: NaiveDate, end: usize) -> Part {
    Part::Day(DayPart {
        date,
        kind: DateKind::Weekday,
        calendar: Calendar::Gregorian,
        evening: false,
        end,
    })
}

/// Two-digit years are read as 20xx.
pub fn full_year(year: u32) -> i32 {
    if year < 100 { 2000 + year as i32 } else { year as i32 }
}

