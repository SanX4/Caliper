//! Persian date and time phrases, with Jalali months.

use super::english::{shifted, Unit};
use super::scan::Scan;
use super::when::*;
use crate::calendar::Calendar;
use crate::recurrence::Cycle;
use chrono::TimeDelta;
use serde::Deserialize;
use std::sync::LazyLock;

type Table<T> = Vec<(String, T)>;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Half {
    Morning,
    Noon,
    Evening,
    Night,
}

/// The words themselves are data, in `persian.json`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    /// From Sunday, 0.
    weekdays: Table<u32>,
    /// Jalali.
    months: Table<u32>,
    counts: Table<u32>,
    units: Table<Unit>,
    /// "next", in its many spoken forms.
    next: Vec<String>,
    /// Days from today, and whether the evening is meant.
    days: Table<(i64, bool)>,
    evening: Vec<String>,
    morning: Vec<String>,
    /// What may stand before a weekday.
    this: Vec<String>,
    half: String,
    /// Endings, as in "15th".
    pub ordinal: Vec<String>,
    /// May follow the name of a month.
    pub month: String,
    /// In minutes since midnight.
    clock_times: Table<u32>,
    /// Introduces a time.
    hour: String,
    /// "and a half", "and a quarter", in minutes.
    fractions: Table<u32>,
    halves: Table<Half>,
    /// One letter after a number.
    pub short_units: Vec<(char, Unit)>,
    /// Whole words that may follow a number without a space.
    pub glued_units: Vec<String>,
    pub half_hour: String,
    pub and_half: String,
    pub cycles: Table<Cycle>,
    pub every: String,
    pub working_days: Vec<String>,
    /// Joins a day and a time.
    pub at: Vec<String>,
    /// What P1 starts with on a Persian keyboard.
    pub priority_letter: char,
}

pub static WORDS: LazyLock<Words> =
    LazyLock::new(|| serde_json::from_str(include_str!("persian.json")).expect("checked by tests"));

pub fn weekday_name(s: &mut Scan) -> Option<u32> {
    s.lookup(&WORDS.weekdays)
}

pub fn unit_name(s: &mut Scan) -> Option<Unit> {
    s.lookup(&WORDS.units)
}

pub fn count(s: &mut Scan) -> Option<u32> {
    s.number(3).or_else(|| s.lookup(&WORDS.counts))
}

pub fn day(clock: &Clock, text: &[char], at: usize) -> Option<Part> {
    [casual_day, named_weekday, relative, month_name]
        .iter()
        .filter_map(|rule| rule(clock, Scan::new(text, at)))
        .max_by_key(Part::end)
}

fn casual_day(clock: &Clock, mut s: Scan) -> Option<Part> {
    let (offset, mut evening) = s.lookup(&WORDS.days)?;
    let mut probe = s;
    probe.spaces();
    if probe.any(&WORDS.evening) {
        evening = true;
        s = probe;
    } else if probe.any(&WORDS.morning) {
        s = probe;
    }
    Some(Part::Day(DayPart {
        date: clock.plus_days(offset),
        kind: DateKind::Fixed,
        calendar: Calendar::Gregorian,
        evening,
        end: s.at,
    }))
}

fn named_weekday(clock: &Clock, mut s: Scan) -> Option<Part> {
    if s.any(&WORDS.this) {
        s.spaces();
    }
    let coming = clock.coming_weekday(weekday_name(&mut s)?);
    let mut probe = s;
    probe.spaces();
    if probe.any(&WORDS.next) {
        // Said on that very weekday, or any other day, it is the one after next.
        let date = coming + chrono::Days::new(7);
        return Some(fixed(date, probe.at));
    }
    Some(weekday_part(coming, s.at))
}

/// "in 3 days", "next week", "in half an hour"
fn relative(clock: &Clock, mut s: Scan) -> Option<Part> {
    let mut half = false;
    let mut n = 1;
    if s.phrase(&WORDS.half) {
        half = true;
        s.spaces();
    } else if let Some(c) = count(&mut s) {
        n = c as i64;
        s.spaces();
    }
    let unit = unit_name(&mut s)?;
    s.spaces();
    if !s.any(&WORDS.next) {
        return None;
    }
    if half {
        return (unit == Unit::Hour)
            .then(|| Part::Moment(clock.now + TimeDelta::minutes(30), s.at));
    }
    shifted(clock, n, unit, s.at)
}

/// "15 Dey", "15th of Dey 1405"
fn month_name(clock: &Clock, mut s: Scan) -> Option<Part> {
    let day = s.number(2).filter(|d| (1..=31).contains(d))?;
    s.any(&WORDS.ordinal);
    s.spaces();
    let month = s.lookup(&WORDS.months)?;
    let mut probe = s;
    probe.spaces();
    if probe.phrase(&WORDS.month) {
        s = probe;
    }
    let mut probe = s;
    probe.spaces();
    let from = probe.at;
    if let Some(year) = probe.number(4).filter(|_| probe.at - from == 4 && probe.at_word_end()) {
        return Some(fixed(Calendar::Jalali.date(year as i32, month, day)?, probe.at));
    }
    // 1403 is a leap year, so 30 Esfand passes.
    Calendar::Jalali.date(1403, month, day)?;
    day_month(clock, Calendar::Jalali, month, day, s.at)
}

/// "at 10", "10:30 in the morning", "half past 5 in the evening", "noon"
pub fn time(text: &[char], at: usize) -> Option<TimePart> {
    let mut s = Scan::new(text, at);
    if let Some(minutes) = s.lookup(&WORDS.clock_times) {
        let time = hm(minutes / 60, minutes % 60)?;
        return Some(TimePart { time, certain_half: true, bare: false, end: s.at });
    }
    let introduced = s.phrase(&WORDS.hour);
    s.spaces();
    let hour =
        s.number(2).or_else(|| if introduced { s.lookup(&WORDS.counts) } else { None })?;
    let mut minute = 0;
    let mut colon = false;
    let mut probe = s;
    if probe.eat(':') {
        let from = probe.at;
        minute = probe.number(2).filter(|m| *m < 60 && probe.at - from == 2)?;
        colon = true;
        s = probe;
    } else {
        probe.spaces();
        if let Some(extra) = probe.lookup(&WORDS.fractions) {
            minute = extra;
            s = probe;
        }
    }
    let mut probe = s;
    probe.spaces();
    let half = probe.lookup(&WORDS.halves);
    if half.is_some() {
        s = probe;
    } else if !introduced && !colon {
        return None;
    }
    if !s.at_word_end() || hour > 24 {
        return None;
    }
    let hour = match (half, hour) {
        (Some(Half::Morning), 12) => 0,
        // 1 at night is after midnight, and so is 12.
        (Some(Half::Night), 0..=3) => hour,
        (Some(Half::Night), 12) => 0,
        // 11 at noon is still before it.
        (Some(Half::Noon), 11) => 11,
        (Some(Half::Noon | Half::Evening | Half::Night), 0..=11) => hour + 12,
        _ => hour % 24,
    };
    Some(TimePart {
        time: hm(hour, minute)?,
        certain_half: half.is_some() || hour > 12,
        bare: false,
        end: s.at,
    })
}
