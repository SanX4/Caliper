//! Which reminders are due, and when to look again.

use crate::cx::*;
use crate::tasks::existing;
use crate::timer;
use crate::views::LIVE;
use chrono::{Days, NaiveDateTime, NaiveTime, TimeDelta};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Older ones, from while the computer was off, are no longer news.
const LATEST: TimeDelta = TimeDelta::hours(12);
/// A reminder comes 30 days ahead at the most.
const AHEAD: Days = Days::new(31);

/// Something to tell the user now.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    Task { id: String, title: String, due: String },
    /// A stretch of focused work is over.
    WorkOver,
    BreakOver,
    /// So many minutes of work without a break.
    TakeBreak(i64),
}

/// What [`crate::store::Store::tick`] found.
#[derive(Debug, Default)]
pub struct Tick {
    pub timer_runs: bool,
    pub notices: Vec<Notice>,
    /// When the next notice is due.
    pub next_ms: Option<i64>,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// Everything up to here was announced. Wall-clock time, like due times.
    to: Option<NaiveDateTime>,
    #[serde(default)]
    snoozed: Vec<Snoozed>,
    #[serde(default)]
    work: Option<Work>,
}

/// Work without a break worth the name, on whatever task.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Work {
    from: i64,
    to: i64,
    /// Breaks suggested so far.
    told: i64,
}

/// Not working for so long is a break.
const BREAK_MS: i64 = 5 * 60_000;

#[derive(Serialize, Deserialize)]
struct Snoozed {
    task: String,
    at: NaiveDateTime,
}

pub fn check(cx: &Cx, tick: &mut Tick) -> Result<()> {
    let now = cx.now.local;
    let mut state: State = cx.runtime("reminders")?.unwrap_or_default();
    let from = state.to.unwrap_or(now).clamp(now - LATEST, now);
    let mut next: Option<NaiveDateTime> = None;
    let mut see = |at: NaiveDateTime| {
        if at > now {
            next = Some(next.map_or(at, |n| n.min(at)));
        }
        at <= now
    };

    let mut rows = cx.db.prepare_cached(&format!(
        "SELECT t.id, t.title, t.due_day, t.due_time, t.remind_min, t.updated_at FROM task t
         WHERE {LIVE} AND t.done_at IS NULL AND t.due_time IS NOT NULL
         AND t.remind_min IS NOT NULL AND t.due_day BETWEEN ?1 AND ?2
         ORDER BY t.due_day, t.due_time"
    ))?;
    let range = [day_text(from.date()), day_text(now.date() + AHEAD)];
    let mut rows = rows.query(rusqlite::params_from_iter(range))?;
    while let Some(r) = rows.next()? {
        let (day, time): (String, String) = (r.get(2)?, r.get(3)?);
        let (Ok(date), Ok(clock)) = (day.parse(), NaiveTime::parse_from_str(&time, "%H:%M")) else {
            continue;
        };
        let at = NaiveDateTime::new(date, clock) - TimeDelta::minutes(r.get(4)?);
        // A task that was given a time already past needs no reminder.
        let written = now - TimeDelta::milliseconds(cx.now.ms - r.get::<_, i64>(5)?);
        if see(at) && at > from && at >= written - TimeDelta::minutes(1) {
            tick.notices.push(Notice::Task { id: r.get(0)?, title: r.get(1)?, due: format!("{day}T{time}") });
        }
    }

    let (over, waiting): (Vec<_>, Vec<_>) = state.snoozed.into_iter().partition(|s| see(s.at));
    for s in over {
        let task: Option<(String, Option<String>, Option<String>)> = {
            use rusqlite::OptionalExtension;
            cx.db
                .prepare_cached(&format!(
                    "SELECT t.title, t.due_day, t.due_time FROM task t WHERE t.id = ?1 AND {LIVE} AND t.done_at IS NULL"
                ))?
                .query_row([&s.task], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()?
        };
        if let Some((title, day, time)) = task {
            let due = join_moment(day, time).unwrap_or_default();
            tick.notices.push(Notice::Task { id: s.task, title, due });
        }
    }
    let ms = cx.now.ms;
    let mut work = state.work.filter(|w| (0..BREAK_MS).contains(&(ms - w.to)));
    if tick.timer_runs {
        let w = work.get_or_insert(Work { from: ms, to: ms, told: 0 });
        w.to = ms;
        let every = cx.settings.break_after_min as i64 * 60_000;
        // A focus session has breaks of its own.
        if every > 0 && (ms - w.from) / every > w.told && !timer::in_focus(cx)? {
            w.told = (ms - w.from) / every;
            tick.notices.push(Notice::TakeBreak((ms - w.from) / 60_000));
        }
    }
    state = State { to: Some(now), snoozed: waiting, work };
    cx.set_runtime("reminders", Some(&state))?;

    let (over, focus) = timer::focus_end(cx)?;
    tick.notices.extend(over.map(|work| if work { Notice::WorkOver } else { Notice::BreakOver }));
    tick.next_ms = [next.map(|n| (n - now).num_milliseconds()), focus].into_iter().flatten().min();
    Ok(())
}

/// Milliseconds of work since the last break.
pub fn without_break(cx: &Cx) -> Result<i64> {
    let state: State = cx.runtime("reminders")?.unwrap_or_default();
    let work = state.work.filter(|w| (0..BREAK_MS).contains(&(cx.now.ms - w.to)));
    let running = timer::status(cx)?["running"] == true;
    Ok(work.map_or(0, |w| if running { cx.now.ms } else { w.to } - w.from))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AwayParams {
    task: String,
    minutes: f64,
}

/// The timer went on while nobody was there: takes that time off again.
pub fn was_away(cx: &Cx, params: Value) -> Result<Value> {
    let p: AwayParams = input(params)?;
    let task = existing(cx, &p.task)?;
    timer::checkpoint(cx)?;
    timer::add_time(cx, &task, cx.today, -timer::minutes_to_ms(p.minutes)?)?;
    let mut state: State = cx.runtime("reminders")?.unwrap_or_default();
    state.work = None;
    cx.set_runtime("reminders", Some(&state))?;
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnoozeParams {
    task: String,
    minutes: u32,
}

/// Reminds of a task again after a while.
pub fn snooze(cx: &Cx, params: Value) -> Result<Value> {
    let p: SnoozeParams = input(params)?;
    let task = existing(cx, &p.task)?;
    if !(1..=1440).contains(&p.minutes) {
        return invalid("'minutes' must be between 1 and 1440.");
    }
    let mut state: State = cx.runtime("reminders")?.unwrap_or_default();
    let at = cx.now.local + TimeDelta::minutes(p.minutes as i64);
    state.snoozed.retain(|s| s.task != task);
    state.snoozed.push(Snoozed { task, at });
    cx.set_runtime("reminders", Some(&state))?;
    Ok(json!({ "at": at.format("%Y-%m-%dT%H:%M").to_string() }))
}
