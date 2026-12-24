//! Quick-add syntax: `#tag +project @tomorrow 3pm !friday 30m p1 @every monday`
//! and its Persian counterpart.
//!
//! The stages and their order follow the original app's `short-syntax.ts` (MIT,
//! see THIRD-PARTY-LICENSES.txt), including where it is lenient. `tests/golden.rs`
//! checks the English side against the original's own output.

mod english;
mod persian;
mod scan;
mod text;
mod when;

use crate::calendar::{weekday, Calendar};
use crate::recurrence::Cycle;
use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use english::Unit;
use persian::WORDS;
use scan::Scan;
use serde::Serialize;
pub use text::{normalize, Span, TokenKind};
use text::{find, rfind, Tracked, PUNCTUATION};
use when::{Clock, When};

pub struct Context<'a> {
    pub now: NaiveDateTime,
    pub calendar: Calendar,
    pub day_first: bool,
    /// Id and title.
    pub tags: &'a [(String, String)],
    pub projects: &'a [(String, String)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Moment {
    pub date: NaiveDate,
    /// Absent for an all-day date.
    pub time: Option<NaiveTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Repeat {
    pub cycle: Cycle,
    pub every: u32,
    /// Set when the phrase named the days itself. Bit 0 is Sunday.
    pub weekdays: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Parsed {
    pub title: String,
    /// 1 low, 2 medium, 3 high.
    pub priority: Option<u8>,
    pub estimate_ms: Option<i64>,
    pub spent_ms: Option<i64>,
    pub due: Option<Moment>,
    pub deadline: Option<Moment>,
    pub project_id: Option<String>,
    pub tag_ids: Vec<String>,
    pub new_tags: Vec<String>,
    pub repeat: Option<Repeat>,
    pub spans: Vec<Span>,
}

const MON_TO_FRI: u8 = 0b011_1110;
const SAT_TO_WED: u8 = 0b100_1111;

/// Characters that start a token and therefore end the one before.
fn is_special(c: char) -> bool {
    "(+|#@!)".contains(c)
}

pub fn parse(input: &str, context: &Context) -> Parsed {
    let mut t = Tracked::new(input);
    let mut out = Parsed::default();
    let clock =
        Clock { now: context.now, day_first: context.day_first, calendar: context.calendar };
    // Priority goes first, or "@someday p1" would hand its 1 to the date stage.
    let mut changed = priority(&mut t, &mut out);
    changed |= duration(&mut t, &mut out);
    changed |= due(&mut t, &clock, &mut out);
    changed |= deadline(&mut t, &clock, &mut out);
    changed |= project(&mut t, context.projects, &mut out);
    changed |= tags(&mut t, context.tags, &mut out);
    out.title = if changed { t.text() } else { input.to_string() };
    out.spans.sort_by_key(|s| s.start);
    out
}

// ---- priority -------------------------------------------------------------

/// Every `p1`-`p3` is consumed and the last one wins. Upper case is left alone:
/// "Fix P1 incident" is a title.
fn priority(t: &mut Tracked, out: &mut Parsed) -> bool {
    let mut found = false;
    loop {
        let raw = t.raw();
        let edge = |i: usize| raw.get(i).is_none_or(|c| c.is_whitespace());
        let hit = (0..raw.len().saturating_sub(1)).find(|&i| {
            (raw[i] == 'p' || raw[i] == WORDS.priority_letter)
                && (i == 0 || raw[i - 1].is_whitespace())
                && ('1'..='3').contains(&normalize(raw[i + 1]))
                && edge(i + 2)
        });
        let Some(i) = hit else { return found };
        out.priority = Some(4 - normalize(raw[i + 1]).to_digit(10).unwrap_or(3) as u8);
        t.mark(TokenKind::Priority, i, i + 2, &mut out.spans);
        t.remove(i, if i + 2 < raw.len() { i + 3 } else { i + 2 });
        t.trim();
        found = true;
    }
}

// ---- estimate and time spent ------------------------------------------------

/// `1.5h`, `45m`. Returns milliseconds.
fn duration_unit(s: &mut Scan) -> Option<i64> {
    let digits = |s: &mut Scan| {
        let from = s.at;
        while s.peek().is_some_and(|c| c.is_ascii_digit()) {
            s.at += 1;
        }
        s.at > from
    };
    let mut p = *s;
    let from = p.at;
    if !digits(&mut p) {
        return None;
    }
    let mut fraction = p;
    if fraction.eat('.') && digits(&mut fraction) {
        p = fraction;
    }
    let n: f64 = p.text[from..p.at].iter().collect::<String>().parse().ok()?;
    let letter = p.peek()?;
    let short = WORDS.short_units.iter().find(|(c, _)| *c == letter).map(|(_, unit)| *unit);
    let unit = match (letter, short) {
        ('m', _) | (_, Some(Unit::Minute)) => 60_000.0,
        ('h', _) | (_, Some(Unit::Hour)) => 3_600_000.0,
        _ => return None,
    };
    let word_at = p.at;
    // Glued Persian words count too.
    if !p.any(&WORDS.glued_units) {
        p.at = word_at + 1;
    }
    *s = p;
    Some((n * unit).round() as i64)
}

/// A run of units. Returns the end of each one and the running total.
fn duration_units(mut s: Scan) -> Vec<(usize, i64)> {
    let mut ends: Vec<(usize, i64)> = Vec::new();
    loop {
        s.spaces();
        let Some(ms) = duration_unit(&mut s) else { return ends };
        ends.push((s.at, ends.last().map_or(0, |e| e.1) + ms));
    }
}

fn duration(t: &mut Tracked, out: &mut Parsed) -> bool {
    let text = t.norm();
    let n = text.len();
    // A match must be followed by a space or the end. Spaces after it belong to
    // it as long as that still holds.
    let close = |at: usize| -> Option<usize> {
        let run = text[at..].iter().take_while(|c| c.is_whitespace()).count();
        if at + run == n { Some(n) } else { (run > 0).then_some(at + run - 1) }
    };
    let hit = (0..n).find_map(|i| {
        let lead = text[i].is_whitespace();
        if i > 0 && !lead {
            return None;
        }
        let mut s = Scan::new(&text, i + lead as usize);
        s.eat('t');
        if s.peek().is_some_and(char::is_whitespace) {
            return None;
        }
        duration_units(s).iter().rev().find_map(|&(end, first)| {
            let mut slash = Scan::new(&text, end);
            slash.spaces();
            if slash.eat('/') {
                let after = duration_units(slash);
                let planned = after.iter().rev().find_map(|&(e, ms)| {
                    (e == n || text[e].is_whitespace()).then_some((e, Some(ms)))
                });
                let bare = (slash.at == n || text[slash.at].is_whitespace())
                    .then_some((slash.at, None));
                if let Some((e, planned)) = planned.or(bare) {
                    return Some((i, e, Some(first), planned));
                }
            }
            Some((i, close(end)?, None, Some(first)))
        })
    });
    let hit = hit.or_else(|| trailing_persian_duration(&text));
    let Some((start, end, spent, estimate)) = hit else { return false };
    t.mark(TokenKind::Estimate, start, end, &mut out.spans);
    t.remove(start, end);
    t.trim();
    out.spent_ms = spent;
    out.estimate_ms = estimate;
    true
}

type DurationHit = (usize, usize, Option<i64>, Option<i64>);

/// "Read 2 hours", in Persian. Written with a space it only counts at the
/// very end, and not after a trigger, since elsewhere it may be plain text.
fn trailing_persian_duration(text: &[char]) -> Option<DurationHit> {
    let n = text.len();
    (1..n)
        .filter(|&i| text[i - 1].is_whitespace() && !text[i].is_whitespace())
        .find_map(|i| {
            if text[..i].contains(&'@') || text[..i].contains(&'!') {
                return None;
            }
            let mut s = Scan::new(text, i);
            let ms = if s.phrase(&WORDS.half_hour) {
                1_800_000
            } else {
                let count = persian::count(&mut s)? as i64;
                s.spaces();
                match persian::unit_name(&mut s)? {
                    Unit::Minute => count * 60_000,
                    Unit::Hour => {
                        let mut half = s;
                        half.spaces();
                        if half.phrase(&WORDS.and_half) {
                            s = half;
                            count * 3_600_000 + 1_800_000
                        } else {
                            count * 3_600_000
                        }
                    }
                    _ => return None,
                }
            };
            s.spaces();
            (s.at == n).then_some((i - 1, n, None, Some(ms)))
        })
}

// ---- due date, deadline and repetition ----------------------------------------

/// Spans `[trigger][^special]+`.
fn triggers(text: &[char], trigger: char) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i] == trigger {
            let len = text[i + 1..].iter().take_while(|c| !is_special(**c)).count();
            if len > 0 {
                found.push((i, i + 1 + len));
                i += len;
            }
        }
        i += 1;
    }
    found
}

/// "@example.com" in "max@example.com"
fn is_email_domain(text: &[char]) -> bool {
    let domain: Vec<char> = text[1..]
        .iter()
        .take_while(|c| c.is_alphanumeric() || **c == '-' || **c == '.')
        .copied()
        .collect();
    let domain: String = domain.iter().collect();
    let labels: Vec<&str> = domain.trim_end_matches('.').split('.').collect();
    let last = labels.last().copied().unwrap_or("");
    labels.len() > 1
        && labels.iter().all(|l| !l.is_empty())
        && last.chars().count() >= 2
        && last.chars().all(char::is_alphabetic)
}

fn select(t: &Tracked, trigger: char, is_deadline: bool) -> Option<(usize, Vec<char>)> {
    let text = t.norm();
    triggers(&text, trigger)
        .into_iter()
        .find(|&(start, end)| {
            let glued = start > 0 && text[start - 1] != ' ';
            // "Done!" is no deadline, and an address is no date.
            !(glued && (is_deadline || is_email_domain(&text[start..end])))
        })
        .map(|(start, end)| (start, text[start..end].to_vec()))
}

fn due(t: &mut Tracked, clock: &Clock, out: &mut Parsed) -> bool {
    let Some((start, token)) = select(t, '@', false) else { return false };
    if let Some(phrase) = repeat_phrase(&token) {
        apply_repeat(t, clock, start, &token, phrase, out);
        return true;
    }
    let Some(hit) = moment(t, clock, start, &token, TokenKind::Due, out) else { return false };
    out.due = hit.moment;
    true
}

fn deadline(t: &mut Tracked, clock: &Clock, out: &mut Parsed) -> bool {
    let Some((start, token)) = select(t, '!', true) else { return false };
    let Some(hit) = moment(t, clock, start, &token, TokenKind::Deadline, out) else { return false };
    out.deadline = hit.moment.map(|m| if hit.bare_hour { Moment { time: None, ..m } } else { m });
    true
}

struct Hit {
    moment: Option<Moment>,
    /// Just a number, as in "@12".
    bare_hour: bool,
}

/// Resolves and cuts out one dated token. `token` includes its trigger.
fn moment(
    t: &mut Tracked,
    clock: &Clock,
    start: usize,
    token: &[char],
    kind: TokenKind,
    out: &mut Parsed,
) -> Option<Hit> {
    let hit = |date, time| Hit { moment: Some(Moment { date, time }), bare_hour: false };

    if let Some((nth, wanted, end)) = nth_weekday(token) {
        let time = clock_after(clock, token, end);
        let end = time.map_or(end, |w| w.end);
        t.mark(kind, start, start + end, &mut out.spans);
        t.remove_tidy(start, start + end);
        if !(1..=5).contains(&nth) {
            return Some(Hit { moment: None, bare_hour: false });
        }
        let time = time.and_then(|w| w.time);
        let mut date = clock.coming_weekday(wanted);
        if date.and_time(time.unwrap_or(when::noon())) < clock.now {
            date = date + Days::new(7);
        }
        return Some(hit(date + Days::new(7 * (nth as u64 - 1)), time));
    }

    let mut cut = |end: usize| {
        t.mark(kind, start, start + end, &mut out.spans);
        t.remove(start, start + end);
        t.trim();
    };

    if let Some((hour, minute, end)) = h_time(token) {
        let time = when::hm(hour, minute)?;
        let mut s = Scan::new(token, end);
        s.spaces();
        if let Some(day) = clock.match_at(token, s.at).filter(|d| d.time.is_none()) {
            cut(day.end);
            return Some(hit(day.date, Some(time)));
        }
        cut(end);
        let at = clock.next_time(time);
        return Some(hit(at.date(), Some(time)));
    }

    if let Some(found) = clock.find(token) {
        cut(found.end);
        return Some(hit(found.date, found.time));
    }

    let mut s = Scan::new(token, 1);
    s.spaces();
    let hour = s.number(2).filter(|h| *h <= 24 && s.peek().is_none_or(|c| !c.is_alphanumeric()))?;
    cut(s.at);
    let time = when::hm(hour % 24, 0)?;
    let date = if hour == 24 {
        clock.plus_days(1)
    } else {
        clock.next_time(time).date()
    };
    Some(Hit { moment: Some(Moment { date, time: Some(time) }), bare_hour: true })
}

/// A clock time directly after `at`, ignoring anything that names a day.
fn clock_after(clock: &Clock, token: &[char], at: usize) -> Option<When> {
    let mut s = Scan::new(token, at);
    s.spaces();
    clock.match_at(token, s.at).filter(|w| w.time_only)
}

/// "@2monday", "@2 mon": the nth one from today.
fn nth_weekday(token: &[char]) -> Option<(u32, u32, usize)> {
    let mut s = Scan::new(token, 1);
    let n = s.number(2)?;
    if s.spaces() > 0 && !(1..=5).contains(&n) {
        return None;
    }
    let wanted = english::weekday_name(&mut s)?;
    Some((n, wanted, s.at))
}

/// "@9h", "@14h30"
fn h_time(token: &[char]) -> Option<(u32, u32, usize)> {
    let mut s = Scan::new(token, 1);
    let hour = s.number(2)?;
    if !s.eat('h') {
        return None;
    }
    let from = s.at;
    let minute = match s.number(2) {
        Some(m) if s.at - from == 2 => m,
        Some(_) => return None,
        None => 0,
    };
    s.peek().is_none_or(|c| c.is_whitespace() || c == ')' || PUNCTUATION.contains(c)).then_some((
        hour, minute, s.at,
    ))
}

struct RepeatPhrase {
    repeat: Repeat,
    /// The day the first occurrence is tied to.
    weekday: Option<u32>,
    day_of_month: Option<u32>,
    end: usize,
}

/// Matches only right after the trigger: "@some day every year" is not one.
fn repeat_phrase(token: &[char]) -> Option<RepeatPhrase> {
    let phrase = english_repeat(token).or_else(|| persian_repeat(token))?;
    let ok = token.get(phrase.end).is_none_or(|c| c.is_whitespace() || PUNCTUATION.contains(*c));
    ok.then_some(phrase)
}

fn plain(cycle: Cycle, every: u32, end: usize) -> RepeatPhrase {
    let repeat = Repeat { cycle, every, weekdays: None };
    RepeatPhrase { repeat, weekday: None, day_of_month: None, end }
}

fn weekly_on(day: u32, every: u32, end: usize) -> RepeatPhrase {
    let repeat = Repeat { cycle: Cycle::Weekly, every, weekdays: Some(1 << day) };
    RepeatPhrase { repeat, weekday: Some(day), day_of_month: None, end }
}

fn working_days(mask: u8, end: usize) -> RepeatPhrase {
    let repeat = Repeat { cycle: Cycle::Weekly, every: 1, weekdays: Some(mask) };
    RepeatPhrase { repeat, weekday: None, day_of_month: None, end }
}

fn monthly_on(day: u32, end: usize) -> Option<RepeatPhrase> {
    (1..=31)
        .contains(&day)
        .then(|| RepeatPhrase { day_of_month: Some(day), ..plain(Cycle::Monthly, 1, end) })
}

const CYCLE_UNITS: [(&str, Cycle); 8] = [
    ("day", Cycle::Daily),
    ("days", Cycle::Daily),
    ("week", Cycle::Weekly),
    ("weeks", Cycle::Weekly),
    ("month", Cycle::Monthly),
    ("months", Cycle::Monthly),
    ("year", Cycle::Yearly),
    ("years", Cycle::Yearly),
];

fn english_repeat(token: &[char]) -> Option<RepeatPhrase> {
    let mut s = Scan::new(token, 1);
    let bare = s.lookup(&[
        ("daily", Cycle::Daily),
        ("weekly", Cycle::Weekly),
        ("monthly", Cycle::Monthly),
        ("yearly", Cycle::Yearly),
        ("annually", Cycle::Yearly),
    ]);
    if let Some(cycle) = bare {
        return Some(plain(cycle, 1, s.at));
    }
    s.one_of(&["every"])?;
    if s.spaces() == 0 {
        return None;
    }
    if let Some(day) = english::weekday_name(&mut s) {
        return Some(weekly_on(day, 1, s.at));
    }
    if s.one_of(&["weekday", "weekdays", "workday", "workdays"]).is_some() {
        return Some(working_days(MON_TO_FRI, s.at));
    }
    if let Some(cycle) = s.lookup(&CYCLE_UNITS) {
        return Some(plain(cycle, 1, s.at));
    }
    let zero = s.peek() == Some('0');
    let n = s.number(3)?;
    if s.one_of(&["st", "nd", "rd", "th"]).is_some() {
        return monthly_on(n, s.at);
    }
    if zero || s.spaces() == 0 {
        return None;
    }
    if let Some(day) = english::weekday_name(&mut s) {
        return Some(weekly_on(day, n, s.at));
    }
    Some(plain(s.lookup(&CYCLE_UNITS)?, n, s.at))
}

fn persian_repeat(token: &[char]) -> Option<RepeatPhrase> {
    let mut s = Scan::new(token, 1);
    let bare = s.lookup(&WORDS.cycles);
    if let Some(cycle) = bare {
        return Some(plain(cycle, 1, s.at));
    }
    if !s.phrase(&WORDS.every) {
        return None;
    }
    s.spaces();
    if s.any(&WORDS.working_days) {
        return Some(working_days(SAT_TO_WED, s.at));
    }
    if let Some(day) = persian::weekday_name(&mut s) {
        return Some(weekly_on(day, 1, s.at));
    }
    let n = persian::count(&mut s);
    if n == Some(0) {
        return None;
    }
    let mut ordinal = s;
    if let Some(day) = n.filter(|_| ordinal.any(&WORDS.ordinal)) {
        let mut month = ordinal;
        month.spaces();
        if month.phrase(&WORDS.month) {
            ordinal = month;
        }
        return monthly_on(day, ordinal.at);
    }
    s.spaces();
    if let Some(day) = n.and_then(|_| persian::weekday_name(&mut s)) {
        return Some(weekly_on(day, n.unwrap_or(1), s.at));
    }
    let cycle = match persian::unit_name(&mut s)? {
        Unit::Day => Cycle::Daily,
        Unit::Week => Cycle::Weekly,
        Unit::Month => Cycle::Monthly,
        Unit::Year => Cycle::Yearly,
        _ => return None,
    };
    Some(plain(cycle, n.unwrap_or(1), s.at))
}

/// Next date with that day of month, today or later. Months without it are
/// skipped, not clamped: the repeat takes its day from the first occurrence.
fn coming_month_day(calendar: Calendar, from: NaiveDate, day: u32) -> Option<NaiveDate> {
    let (year, month, _) = calendar.ymd(from);
    (0..24).find_map(|i| {
        let first = calendar.month_day(year, month, i, 1)?;
        let (y, m, _) = calendar.ymd(first);
        calendar.date(y, m, day).filter(|d| *d >= from)
    })
}

fn apply_repeat(
    t: &mut Tracked,
    clock: &Clock,
    start: usize,
    token: &[char],
    phrase: RepeatPhrase,
    out: &mut Parsed,
) {
    let mut s = Scan::new(token, phrase.end);
    s.spaces();
    // Only a phrase right behind counts. Further on it belongs to the title.
    let after = clock.match_at(token, s.at);
    let end = after.map_or(phrase.end, |w| w.end);
    t.mark(TokenKind::Due, start, start + end, &mut out.spans);
    t.remove_tidy(start, start + end);
    out.repeat = Some(phrase.repeat);

    let time = after.and_then(|w| w.time);
    let time_only = after.is_some_and(|w| w.time_only);
    let today = clock.today();
    let calendar = clock.calendar;
    let named_days = phrase.repeat.weekdays.is_some();
    // "@weekly 6am" repeats on today's weekday, even when 6am has passed.
    let on_weekday = phrase.weekday.or((time_only
        && phrase.repeat.cycle == Cycle::Weekly
        && !named_days)
        .then(|| weekday(today)));
    let on_day = phrase.day_of_month.or((time_only && phrase.repeat.cycle == Cycle::Monthly)
        .then(|| calendar.ymd(today).2));
    let past = |date: NaiveDate| time.is_some_and(|t| date.and_time(t) <= clock.now);

    let date = if let Some(day) = on_weekday {
        let first = clock.coming_weekday(day);
        Some(if past(first) { first + Days::new(7) } else { first })
    } else if let Some(day) = on_day {
        coming_month_day(calendar, today, day).map(|first| {
            if past(first) {
                coming_month_day(calendar, first + Days::new(1), day).unwrap_or(first)
            } else {
                first
            }
        })
    } else if time_only && phrase.repeat.cycle == Cycle::Yearly {
        let (y, m, d) = calendar.ymd(today);
        if past(today) { calendar.month_day(y + 1, m, 0, d) } else { Some(today) }
    } else {
        after.map(|w| {
            let mut date = w.date;
            if let Some(mask) = phrase.repeat.weekdays {
                while mask >> weekday(date) & 1 == 0 {
                    date = date + Days::new(1);
                }
            }
            date
        })
    };
    out.due = date.map(|date| Moment { date, time });
}

// ---- project ------------------------------------------------------------------

/// Where a project name must stop: before " #", " @" or a duration.
fn project_candidate(text: &[char]) -> Option<(usize, usize)> {
    let stops = |at: usize| {
        let mut s = Scan::new(text, at);
        if s.spaces() == 0 {
            return false;
        }
        if matches!(s.peek(), Some('#' | '@')) {
            return true;
        }
        s.eat('t');
        let from = s.at;
        while s.peek().is_some_and(|c| c.is_ascii_digit()) {
            s.at += 1;
        }
        s.at > from && (s.eat('m') || s.eat('h')) && s.at_word_end()
    };
    (0..text.len()).filter(|&i| text[i] == '+').find_map(|i| {
        let from = i + 1;
        if text.get(from).is_none_or(|c| c.is_whitespace()) {
            return None;
        }
        let end = (from..text.len()).find(|&k| stops(k)).unwrap_or(text.len());
        (end > from).then_some((i, end))
    })
}

fn project(t: &mut Tracked, projects: &[(String, String)], out: &mut Parsed) -> bool {
    if projects.is_empty() {
        return false;
    }
    let text = t.norm();
    let Some((plus, end)) = project_candidate(&text) else { return false };
    let typed = &text[plus + 1..end];

    let mut squashed = vec!['+'];
    squashed.extend(typed.iter().filter(|c| **c != ' '));
    // "Fun title+blu" is not a project.
    if rfind(&text, &squashed).is_some_and(|i| i > 0 && text[i - 1] != ' ') {
        return false;
    }

    struct Known<'a> {
        id: &'a str,
        words: Vec<String>,
        squashed: String,
        len: usize,
    }
    let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    let mut known: Vec<Known> = projects
        .iter()
        .map(|(id, title)| {
            let norm: String = title.chars().map(normalize).collect();
            let squashed = norm.replace(' ', "");
            Known { id, words: words(&norm), squashed, len: title.chars().count() }
        })
        .collect();
    known.sort_by_key(|k| k.len);
    let longest = known.iter().map(|k| k.words.len()).max().unwrap_or(0);

    let mut word_ends = Vec::new();
    for i in 0..typed.len() {
        if !typed[i].is_whitespace() && typed.get(i + 1).is_none_or(|c| c.is_whitespace()) {
            word_ends.push(i + 1);
        }
    }
    let full = |k: &Known, w: &[String]| k.words == w;
    // Only the last word may be cut short. A single word may also stand for the
    // whole title typed without spaces.
    let partial = |k: &Known, w: &[String]| match w {
        [one] => k.squashed.starts_with(one.as_str()),
        _ => {
            w.len() <= k.words.len()
                && w.iter().zip(&k.words).enumerate().all(|(i, (typed, word))| {
                    if i + 1 == w.len() { word.starts_with(typed.as_str()) } else { word == typed }
                })
        }
    };
    let search = |matches: &dyn Fn(&Known, &[String]) -> bool| {
        word_ends[..word_ends.len().min(longest)].iter().rev().find_map(|&e| {
            let typed_words = words(&typed[..e].iter().collect::<String>());
            known.iter().find(|k| matches(k, &typed_words)).map(|k| (k.id.to_string(), e))
        })
    };
    // A fully typed name wins, so "+Work in progress" stays in "Work" even when
    // "Work Inbox" exists.
    let Some((id, len)) = search(&full).or_else(|| search(&partial)) else { return false };
    let end = plus + 1 + len;
    t.mark(TokenKind::Project, plus, end, &mut out.spans);
    t.remove(plus, end);
    t.trim();
    if let Some(i) = find(&t.raw(), &[' ', ' '], 0) {
        t.remove(i, i + 1);
    }
    out.project_id = Some(id);
    true
}

// ---- tags ---------------------------------------------------------------------

fn tags(t: &mut Tracked, known: &[(String, String)], out: &mut Parsed) -> bool {
    let mut found = false;
    let norm_title = |s: &str| s.chars().map(normalize).collect::<Vec<char>>();

    // Titles with spaces cannot be read off the text, so they are matched
    // literally first, longest first.
    let mut spaced: Vec<(&str, Vec<char>)> = known
        .iter()
        .filter(|(_, title)| title.trim().contains(char::is_whitespace))
        .map(|(id, title)| (id.as_str(), norm_title(title)))
        .collect();
    spaced.sort_by_key(|(_, title)| std::cmp::Reverse(title.len()));
    let mut from = 0;
    while let Some(i) = find(&t.norm(), &['#'], from) {
        let text = t.norm();
        let edge = |i: usize| text.get(i).is_none_or(|c| c.is_whitespace());
        let hit = spaced.iter().find(|(_, title)| {
            (i == 0 || text[i - 1].is_whitespace())
                && text[i + 1..].starts_with(title)
                && edge(i + 1 + title.len())
        });
        if let Some((id, title)) = hit {
            let end = i + 1 + title.len();
            t.mark(TokenKind::Tag, i, end, &mut out.spans);
            t.remove(i, end);
            if !out.tag_ids.iter().any(|t| t == id) {
                out.tag_ids.push(id.to_string());
            }
            found = true;
            from = i;
        } else {
            from = i + 1;
        }
    }

    let raw = t.raw();
    let trimmed_lead = raw.iter().take_while(|c| c.is_whitespace()).count();
    let mut names: Vec<Vec<char>> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] != '#' {
            i += 1;
            continue;
        }
        let len = raw[i + 1..].iter().take_while(|c| !is_special(**c) && !c.is_whitespace()).count();
        if len > 0 {
            let token = &raw[i..i + 1 + len];
            let last = rfind(&raw, token).unwrap_or(i);
            // "Fun title#blu" is not a tag, nor is a number that opens the
            // title, like "#5401 issue".
            let glued = last > 0 && raw[last - 1] != ' ';
            let numeric = token[1..].iter().all(char::is_ascii_digit);
            if !glued && !(numeric && last <= trimmed_lead) {
                names.push(token.to_vec());
            }
        }
        i += 1 + len;
    }
    for token in &names {
        let title: String = token[1..].iter().collect();
        let norm = norm_title(&title);
        match known.iter().find(|(_, k)| norm_title(k) == norm) {
            Some((id, _)) if out.tag_ids.contains(id) => {}
            Some((id, _)) => out.tag_ids.push(id.clone()),
            None if out.new_tags.contains(&title) => {}
            None => out.new_tags.push(title),
        }
    }
    for token in &names {
        if let Some(start) = find(&t.raw(), token, 0) {
            t.mark(TokenKind::Tag, start, start + token.len(), &mut out.spans);
            t.remove(start, start + token.len());
        }
    }
    if found || !names.is_empty() {
        t.trim();
        return true;
    }
    false
}

/// Reads a text that is a date or time phrase and nothing else.
pub fn read_moment(input: &str, context: &Context) -> Option<Moment> {
    let mut t = Tracked::new(input);
    t.trim();
    let text = t.norm();
    let clock =
        Clock { now: context.now, day_first: context.day_first, calendar: context.calendar };
    let when = clock.match_at(&text, 0).filter(|w| w.end == text.len())?;
    Some(Moment { date: when.date, time: when.time })
}

/// Whether a moment has passed, counting an all-day date until its day is over.
pub fn is_past(m: &Moment, now: NaiveDateTime) -> bool {
    match m.time {
        Some(t) => m.date.and_time(t) < now,
        None => m.date < now.date(),
    }
}

#[cfg(test)]
mod tests;
