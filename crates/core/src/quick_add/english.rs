use super::scan::Scan;
use super::when::*;
use crate::calendar::{weekday, Calendar};
use chrono::{NaiveTime, TimeDelta};

pub const WEEKDAYS: [(&str, u32); 17] = [
    ("sunday", 0),
    ("sun", 0),
    ("monday", 1),
    ("mon", 1),
    ("tuesday", 2),
    ("tues", 2),
    ("tue", 2),
    ("wednesday", 3),
    ("wed", 3),
    ("thursday", 4),
    ("thurs", 4),
    ("thur", 4),
    ("thu", 4),
    ("friday", 5),
    ("fri", 5),
    ("saturday", 6),
    ("sat", 6),
];

const MONTHS: [(&str, u32); 24] = [
    ("january", 1),
    ("jan", 1),
    ("february", 2),
    ("feb", 2),
    ("march", 3),
    ("mar", 3),
    ("april", 4),
    ("apr", 4),
    ("may", 5),
    ("june", 6),
    ("jun", 6),
    ("july", 7),
    ("jul", 7),
    ("august", 8),
    ("aug", 8),
    ("september", 9),
    ("sep", 9),
    ("sept", 9),
    ("october", 10),
    ("oct", 10),
    ("november", 11),
    ("nov", 11),
    ("december", 12),
    ("dec", 12),
];

const COUNTS: [(&str, u32); 14] = [
    ("a", 1),
    ("an", 1),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
];

#[derive(Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

const UNITS: [(&str, Unit); 21] = [
    ("m", Unit::Minute),
    ("min", Unit::Minute),
    ("mins", Unit::Minute),
    ("minute", Unit::Minute),
    ("minutes", Unit::Minute),
    ("h", Unit::Hour),
    ("hr", Unit::Hour),
    ("hrs", Unit::Hour),
    ("hour", Unit::Hour),
    ("hours", Unit::Hour),
    ("d", Unit::Day),
    ("day", Unit::Day),
    ("days", Unit::Day),
    ("w", Unit::Week),
    ("week", Unit::Week),
    ("weeks", Unit::Week),
    ("mo", Unit::Month),
    ("month", Unit::Month),
    ("months", Unit::Month),
    ("year", Unit::Year),
    ("years", Unit::Year),
];

pub fn weekday_name(s: &mut Scan) -> Option<u32> {
    let mut probe = *s;
    let word = probe.word();
    let word = word.strip_suffix('s').filter(|w| w.ends_with("day")).unwrap_or(&word);
    let hit = WEEKDAYS.iter().find(|(n, _)| *n == word).filter(|_| probe.at_word_end())?;
    *s = probe;
    Some(hit.1)
}

/// `count` units from now. Shared with the Persian grammar.
pub fn shifted(clock: &Clock, count: i64, unit: Unit, end: usize) -> Option<Part> {
    Some(match unit {
        Unit::Minute => {
            Part::Moment(clock.now.checked_add_signed(TimeDelta::try_minutes(count)?)?, end)
        }
        Unit::Hour => Part::Moment(clock.now.checked_add_signed(TimeDelta::try_hours(count)?)?, end),
        Unit::Day => fixed(clock.plus_days(count), end),
        Unit::Week => fixed(clock.plus_days(count * 7), end),
        Unit::Month => fixed(clock.plus_months(clock.today(), count as i32), end),
        Unit::Year => fixed(clock.plus_months(clock.today(), count as i32 * 12), end),
    })
}

pub fn day(clock: &Clock, text: &[char], at: usize) -> Option<Part> {
    [casual_day, named_weekday, relative, neighbour, month_name, numeric]
        .iter()
        .filter_map(|rule| rule(clock, Scan::new(text, at)))
        .max_by_key(Part::end)
}

fn casual_day(clock: &Clock, mut s: Scan) -> Option<Part> {
    let word = s.one_of(&["today", "tonight", "tomorrow", "tmr", "tmrw", "yesterday"])?;
    let offset = match word {
        "today" | "tonight" => 0,
        "yesterday" => -1,
        _ => 1,
    };
    let mut evening = word == "tonight";
    let mut probe = s;
    probe.spaces();
    if let Some(part) = probe.one_of(&["morning", "afternoon", "evening", "night"]) {
        evening = part != "morning";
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
    if s.one_of(&["on"]).is_some() {
        s.spaces();
    }
    let modifier = s.one_of(&["next", "this", "last", "past"]);
    s.spaces();
    let wanted = weekday_name(&mut s)? as i64;
    let today = weekday(clock.today()) as i64;
    let ahead = (wanted + 7 - today) % 7;
    Some(match modifier {
        Some("next") => {
            // A weekday still to come this week means the one in the week after.
            let days = match today {
                0 => if wanted == 0 { 7 } else { wanted },
                6 => match wanted {
                    6 => 7,
                    0 => 8,
                    w => 1 + w,
                },
                _ if wanted < today && wanted != 0 => ahead,
                _ => ahead + 7,
            };
            fixed(clock.plus_days(days), s.at)
        }
        Some("last" | "past") => fixed(clock.plus_days(if ahead == 0 { -7 } else { ahead - 7 }), s.at),
        _ => weekday_part(clock.plus_days(ahead), s.at),
    })
}

/// "in 3 days", "2 weeks from now". The leading "in" is optional.
fn relative(clock: &Clock, mut s: Scan) -> Option<Part> {
    if s.one_of(&["in", "within", "for"]).is_some() {
        s.spaces();
    }
    let count = s.number(4).or_else(|| s.lookup(&COUNTS))? as i64;
    s.spaces();
    let unit = s.lookup(&UNITS)?;
    let mut sign = 1;
    let mut probe = s;
    probe.spaces();
    if probe.phrase("from now") || probe.one_of(&["later", "ago"]).is_some_and(|w| {
        sign = if w == "ago" { -1 } else { 1 };
        true
    }) {
        s = probe;
    }
    shifted(clock, count * sign, unit, s.at)
}

/// "next week", "last month"
fn neighbour(clock: &Clock, mut s: Scan) -> Option<Part> {
    let count = match s.one_of(&["next", "last", "past", "this"])? {
        "next" => 1,
        "this" => 0,
        _ => -1,
    };
    s.spaces();
    let unit = match s.one_of(&["week", "month", "year"])? {
        "week" => Unit::Week,
        "month" => Unit::Month,
        _ => Unit::Year,
    };
    shifted(clock, count, unit, s.at)
}

fn ordinal_day(s: &mut Scan) -> Option<u32> {
    let day = s.number(2).filter(|d| (1..=31).contains(d))?;
    s.one_of(&["st", "nd", "rd", "th"]);
    s.at_word_end().then_some(day)
}

fn year(s: &mut Scan) -> Option<i32> {
    let mut probe = *s;
    probe.spaces();
    probe.eat(',');
    probe.spaces();
    let from = probe.at;
    let y = probe.number(4)?;
    if probe.at - from != 4 || !probe.at_word_end() || probe.peek() == Some(':') {
        return None;
    }
    *s = probe;
    Some(y as i32)
}

fn month_name(clock: &Clock, mut s: Scan) -> Option<Part> {
    let leading_day = ordinal_day(&mut s);
    if leading_day.is_some() {
        s.spaces();
        if s.one_of(&["of"]).is_some() {
            s.spaces();
        }
    }
    let named_at = s.at;
    let month = s.lookup(&MONTHS)?;
    let name_len = s.at - named_at;
    s.eat('.');
    let day = leading_day.or_else(|| {
        let mut probe = s;
        probe.spaces();
        let day = ordinal_day(&mut probe).filter(|_| probe.peek() != Some(':'))?;
        s = probe;
        Some(day)
    });
    // A lone "mar" or "sep" is more likely part of the title.
    if day.is_none() && name_len <= 3 && month != 5 {
        return None;
    }
    let day = day.unwrap_or(1);
    match year(&mut s) {
        Some(y) => Some(fixed(Calendar::Gregorian.date(y, month, day)?, s.at)),
        None => day_month(clock, Calendar::Gregorian, month, day, s.at),
    }
}

/// 2026-12-01, 1405/10/15, 3/1, 25.4.2027
fn numeric(clock: &Clock, mut s: Scan) -> Option<Part> {
    let from = s.at;
    let first = s.number(4)?;
    let first_len = s.at - from;
    let separator = s.peek().filter(|c| "/.-".contains(*c))?;
    s.at += 1;
    let second = s.number(2)?;
    let mut probe = s;
    let third = probe.eat(separator).then(|| probe.number(4)).flatten();
    if third.is_some() {
        s = probe;
    }
    if !s.at_word_end() || s.peek() == Some('/') {
        return None;
    }
    if first_len == 4 {
        let calendar =
            if (1300..1500).contains(&first) { Calendar::Jalali } else { Calendar::Gregorian };
        return Some(fixed(calendar.date(first as i32, second, third?)?, s.at));
    }
    if first_len > 2 || (third.is_none() && separator != '/') {
        return None;
    }
    // In Jalali order the month comes first, as in 1405/10/15.
    let jalali = clock.calendar == Calendar::Jalali;
    let (mut month, mut day) =
        if clock.day_first && !jalali { (second, first) } else { (first, second) };
    if month > 12 {
        std::mem::swap(&mut month, &mut day);
    }
    match third {
        Some(y) => Some(fixed(Calendar::Gregorian.date(full_year(y), month, day)?, s.at)),
        None => {
            clock.calendar.date(if jalali { 1403 } else { 2024 }, month, day)?;
            day_month(clock, clock.calendar, month, day, s.at)
        }
    }
}

pub fn time(text: &[char], at: usize) -> Option<TimePart> {
    let mut s = Scan::new(text, at);
    let introduced = s.one_of(&["at", "from"]).is_some();
    s.spaces();
    if let Some(time) = s.lookup(&[
        ("noon", hm(12, 0)?),
        ("midday", hm(12, 0)?),
        ("midnight", NaiveTime::default()),
    ]) {
        return Some(TimePart { time, certain_half: true, bare: false, end: s.at });
    }
    let first = clock_time(&mut s)?;
    let mut result = first;
    // The end of a range is consumed but not used: "3pm - 5pm".
    let mut probe = s;
    probe.spaces();
    let linked = probe.eat('-') || probe.eat('–') || probe.one_of(&["to", "until", "till"]).is_some();
    if linked {
        probe.spaces();
        if let Some(last) = clock_time(&mut probe) {
            if !(first.bare && last.bare) {
                result.end = last.end;
                result.bare = false;
                if !first.certain_half && last.time > noon() && last.certain_half {
                    result.time = first.time + TimeDelta::hours(12);
                }
            }
        }
    }
    result.bare &= !introduced;
    Some(result)
}

/// 9, 9:30, 9.30, 3pm, 5:45 p.m.
fn clock_time(s: &mut Scan) -> Option<TimePart> {
    let mut probe = *s;
    let from = probe.at;
    let hour = probe.number(2)?;
    let single = probe.at - from == 1;
    let mut minute = None;
    let mut colon = false;
    let mut m = probe;
    if m.eat(':') || m.eat('.') {
        colon = probe.peek() == Some(':');
        let digits_at = m.at;
        if let Some(n) = m.number(2) {
            if m.at - digits_at == 1 || n > 59 {
                return None;
            }
            minute = Some(n);
            probe = m;
        }
    }
    let mut half = None;
    let mut h = probe;
    h.spaces();
    if let Some(w) = h.one_of(&["am", "pm", "a", "p"]) {
        half = Some(w.starts_with('p'));
        probe = h;
    }
    if !probe.at_word_end() || probe.peek() == Some('/') || probe.peek() == Some(':') {
        return None;
    }
    let hour = match half {
        Some(_) if hour > 12 || hour == 0 => return None,
        Some(pm) => hour % 12 + if pm { 12 } else { 0 },
        None if hour > 24 => return None,
        // A lone digit is a count or a list number, not an hour.
        None if single && minute.is_none() => return None,
        None => hour % 24,
    };
    *s = probe;
    Some(TimePart {
        time: hm(hour, minute.unwrap_or(0))?,
        certain_half: half.is_some() || hour > 12,
        bare: half.is_none() && !colon,
        end: probe.at,
    })
}
