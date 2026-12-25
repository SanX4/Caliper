//! The running timer, focus sessions, and time booked by hand.
//!
//! The timer is a start time, not a tick. Time is booked when it stops and at
//! a checkpoint every minute, so a crash loses a minute at most.

use crate::cx::*;
use crate::tasks::existing;
use crate::views;
use chrono::{Days, NaiveDate, NaiveTime, TimeDelta};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// How often the app should call [`checkpoint`] while the timer runs.
pub const CHECKPOINT_MS: i64 = 60_000;
/// A longer silence means the computer slept, and that time is not work.
const SLEPT_MS: i64 = 150_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Running {
    task_id: String,
    started_at: i64,
    /// Booked up to here.
    booked_to: i64,
    /// The device it was started on, which is the one to book it. None: this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Pomodoro,
    Flowtime,
    Countdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Work,
    Break,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Focus {
    mode: Mode,
    phase: Phase,
    task_id: Option<String>,
    started_at: i64,
    /// None when open-ended.
    length_ms: Option<i64>,
    work_ms: i64,
    /// Work phases finished so far.
    rounds: u32,
    paused_at: Option<i64>,
    paused_ms: i64,
    /// The end of this phase was announced.
    #[serde(default)]
    told: bool,
}

pub fn minutes_to_ms(minutes: f64) -> Result<i64> {
    if !(0.0..=1_000_000.0).contains(&minutes) {
        return invalid("Minutes must be zero or more.");
    }
    Ok((minutes * 60_000.0).round() as i64)
}

pub fn minutes(ms: i64) -> f64 {
    (ms as f64 / 600.0).round() / 100.0
}

/// Adds to (or, when negative, takes from) the time booked on a day.
pub fn add_time(cx: &Cx, task: &str, day: NaiveDate, ms: i64) -> Result<()> {
    let day = day_text(day);
    let old: i64 = cx
        .maybe("SELECT ms FROM time_spent WHERE task_id = ?1 AND day = ?2", &[&task, &day])?
        .unwrap_or(0);
    let new = (old + ms).max(0);
    if new == 0 {
        cx.run("DELETE FROM time_spent WHERE task_id = ?1 AND day = ?2", &[&task, &day])?;
    } else {
        cx.run(
            "INSERT INTO time_spent VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET ms = ?3",
            &[&task, &day, &new],
        )?;
    }
    Ok(())
}

/// Adds the time between two moments to a task, or takes it off again, split
/// where a day ended.
fn add_between(cx: &Cx, task: &str, from: i64, to: i64, sign: i64) -> Result<()> {
    let hour = TimeDelta::hours(cx.settings.day_start_hour as i64);
    let (mut end, mut left) = (local_at(cx.now, to), to - from);
    let mut day = logical_day(end, cx.settings);
    while left > 0 {
        let start = day.and_time(NaiveTime::MIN) + hour;
        let part = (end - start).num_milliseconds().clamp(0, left);
        if part > 0 {
            add_time(cx, task, day, sign * part)?;
        }
        left -= part;
        end = start;
        day = day - Days::new(1);
    }
    Ok(())
}

/// Books the time since the last checkpoint.
fn book(cx: &Cx, run: &mut Running, to: i64) -> Result<()> {
    let gap = to - run.booked_to;
    if run.owner.is_none() && gap > 0 && (gap <= SLEPT_MS || cx.unattended) {
        cx.unlogged(|| add_between(cx, &run.task_id, run.booked_to, to, 1))?;
    }
    run.booked_to = to;
    Ok(())
}

/// Returns whether a timer is running that was started here.
pub fn checkpoint(cx: &Cx) -> Result<bool> {
    let Some(mut run) = here(cx)? else { return Ok(false) };
    book(cx, &mut run, cx.now.ms)?;
    cx.set_runtime("timer", Some(&run))?;
    Ok(true)
}

fn here(cx: &Cx) -> Result<Option<Running>> {
    Ok(cx.runtime::<Running>("timer")?.filter(|r| r.owner.is_none()))
}

/// Ends it. Where it was started, its time is good up to `at`.
fn end(cx: &Cx, at: i64) -> Result<()> {
    cx.set_runtime("timer", None::<&()>)?;
    cx.set_runtime("timer_end", Some(&at))
}

/// Whether so much time waits to be booked that numbers would be seen to be old.
pub fn is_behind(cx: &Cx) -> Result<bool> {
    Ok(here(cx)?.is_some_and(|r| cx.now.ms - r.booked_to >= CHECKPOINT_MS))
}

/// The task the timer runs for, and since when, if it was started here.
pub fn running(cx: &Cx) -> Result<Option<(String, i64)>> {
    Ok(here(cx)?.map(|r| (r.task_id, r.started_at)))
}

/// Nobody worked since `from`: that time goes, and so do the timer and the
/// session it may belong to.
pub fn forget_since(cx: &Cx, from: i64) -> Result<()> {
    let own = here(cx)?.is_some();
    if let Some(task) = stop(cx)?.filter(|_| own) {
        cx.unlogged(|| add_between(cx, &task, from, cx.now.ms, -1))?;
    }
    cx.set_runtime("timer_end", Some(&from))?;
    cx.set_runtime("focus", None::<&()>)
}

/// A timer found running at start belongs to a session that ended abruptly.
/// Its time is booked up to the last checkpoint already.
pub fn recover(cx: &Cx) -> Result<()> {
    match here(cx)? {
        Some(run) => end(cx, run.booked_to),
        None => Ok(()),
    }
}

/// Stops it when the app exits, unless it runs on another device.
pub fn leave(cx: &Cx) -> Result<()> {
    if here(cx)?.is_some() {
        stop(cx)?;
    }
    Ok(())
}

// One timer for all devices, see sync.rs. The device that it was started on
// books its time; every device can stop it.

/// The timer as other devices know it.
pub(crate) fn shared(cx: &Cx, device: &str) -> Result<Value> {
    Ok(match cx.runtime::<Running>("timer")? {
        Some(run) => json!({
            "owner": run.owner.as_deref().unwrap_or(device), "started_at": run.started_at, "task_id": run.task_id,
        }),
        None => json!({ "end": cx.runtime::<i64>("timer_end")?.unwrap_or(0) }),
    })
}

pub(crate) fn booked_here(cx: &Cx) -> Result<Option<i64>> {
    Ok(here(cx)?.map(|r| r.booked_to))
}

/// `new`: another device started or stopped it. Otherwise it has only booked.
pub(crate) fn take_shared(cx: &Cx, device: &str, value: &Value, booked_to: Option<i64>, new: bool) -> Result<()> {
    let run: Option<Running> = cx.runtime("timer")?;
    if !new {
        if let (Some(mut run), Some(to)) = (run.filter(|r| r.owner.is_some()), booked_to) {
            run.booked_to = to;
            cx.set_runtime("timer", Some(&run))?;
        }
        return Ok(());
    }
    let started_at = value["started_at"].as_i64();
    let at = started_at.or(value["end"].as_i64()).unwrap_or(cx.now.ms);
    if let Some(mut run) = run.filter(|r| r.owner.is_none()) {
        // It ended when that happened there, which may be long ago.
        let at = at.clamp(run.started_at, cx.now.ms.max(run.started_at));
        if at < run.booked_to {
            cx.unlogged(|| add_between(cx, &run.task_id, at, run.booked_to, -1))?;
        } else {
            book(cx, &mut run, at)?;
        }
    }
    let (Some(started_at), Some(task)) = (started_at, value["task_id"].as_str()) else { return end(cx, at) };
    let owner = value["owner"].as_str().filter(|o| *o != device).map(String::from);
    let booked_to = booked_to.unwrap_or(started_at);
    cx.set_runtime("timer", Some(&Running { task_id: task.into(), started_at, booked_to, owner }))
}

pub(crate) fn shared_focus(cx: &Cx) -> Result<Value> {
    let mut focus = json!(cx.runtime::<Focus>("focus")?);
    if let Some(map) = focus.as_object_mut() {
        map.remove("told");
    }
    Ok(focus)
}

pub(crate) fn take_shared_focus(cx: &Cx, value: &Value) -> Result<()> {
    let focus: Option<Focus> = serde_json::from_value(value.clone()).unwrap_or(None);
    cx.set_runtime("focus", focus.as_ref())
}

fn start(cx: &Cx, task: &str) -> Result<()> {
    if let Some(mut run) = cx.runtime::<Running>("timer")? {
        if run.task_id == task {
            return Ok(());
        }
        book(cx, &mut run, cx.now.ms)?;
    }
    let run = Running { task_id: task.into(), started_at: cx.now.ms, booked_to: cx.now.ms, owner: None };
    cx.set_runtime("timer", Some(&run))
}

fn stop(cx: &Cx) -> Result<Option<String>> {
    let Some(mut run) = cx.runtime::<Running>("timer")? else { return Ok(None) };
    book(cx, &mut run, cx.now.ms)?;
    end(cx, cx.now.ms)?;
    Ok(Some(run.task_id))
}

pub fn stop_if_on(cx: &Cx, tasks: &[String]) -> Result<()> {
    if let Some(run) = cx.runtime::<Running>("timer")? {
        if tasks.contains(&run.task_id) {
            stop(cx)?;
        }
    }
    Ok(())
}

pub fn status(cx: &Cx) -> Result<Value> {
    let Some(run) = cx.runtime::<Running>("timer")? else {
        return Ok(json!({ "running": false }));
    };
    let day = day_text(cx.today);
    let row = cx
        .db
        .prepare_cached(
            "SELECT title, (SELECT coalesce(sum(ms), 0) FROM time_spent WHERE task_id = t.id),
                    (SELECT coalesce(sum(ms), 0) FROM time_spent WHERE task_id = t.id AND day = ?2),
                    estimate_ms, project_id
             FROM task t WHERE id = ?1",
        )?
        .query_row([&run.task_id, &day], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, Option<String>>(4)?))
        })
        .optional()?;
    let Some((title, total, today, estimate, project)) = row else {
        return Ok(json!({ "running": false }));
    };
    let open = cx.now.ms - run.booked_to;
    let open = if run.owner.is_some() || (0..=SLEPT_MS).contains(&open) { open.max(0) } else { 0 };
    let mut out = json!({
        "running": true,
        "task_id": run.task_id,
        "title": title,
        "project_id": project,
        "since": local_text(cx, run.started_at),
        "spent_min": minutes(total + open),
        "spent_today_min": minutes(today + open),
        "estimate_min": (estimate > 0).then(|| minutes(estimate)),
        // For a display that counts on without asking again.
        "at_ms": cx.now.ms,
        "spent_ms": total + open,
    });
    if run.owner.is_some() {
        out["elsewhere"] = json!(true);
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum TimerAction {
    #[default]
    Status,
    Start,
    Stop,
    Log,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct TimerParams {
    action: TimerAction,
    task: Option<String>,
    minutes: Option<f64>,
    day: Option<String>,
}

pub fn command(cx: &Cx, params: Value) -> Result<Value> {
    let p: TimerParams = input(params)?;
    let task = p.task.as_deref().map(|t| existing(cx, t)).transpose()?;
    match (p.action, task) {
        (TimerAction::Status, _) => {}
        (TimerAction::Stop, _) => {
            let stopped = stop(cx)?;
            let mut out = json!({ "running": false });
            if let Some(id) = stopped {
                out["stopped"] = views::by_ids(cx, &[id])?.first().map_or(Value::Null, |t| json!(t));
            }
            return Ok(out);
        }
        (TimerAction::Start, Some(task)) => {
            // Working on a finished task means it was not finished after all.
            cx.run(
                "UPDATE task SET done_at = NULL, done_day = NULL WHERE id = ?1 AND done_at IS NOT NULL",
                &[&task],
            )?;
            start(cx, &task)?;
        }
        (TimerAction::Log, Some(task)) => {
            let Some(min) = p.minutes else {
                return invalid("'log' needs 'minutes'. Use a negative number to take time off.");
            };
            let ms = minutes_to_ms(min.abs())? * if min < 0.0 { -1 } else { 1 };
            let day = p.day.as_deref().map_or(Ok(cx.today), |d| cx.day(d))?;
            add_time(cx, &task, day, ms)?;
            return Ok(json!({ "task": views::by_ids(cx, &[task])?.first() }));
        }
        _ => return invalid("Give the id of the task as 'task'."),
    }
    status(cx)
}

// Focus sessions

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FocusAction {
    #[default]
    Status,
    Start,
    Pause,
    Resume,
    /// On to the break, or from the break back to work.
    Next,
    Stop,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct FocusParams {
    action: FocusAction,
    mode: Option<Mode>,
    minutes: Option<f64>,
    task: Option<String>,
}

const ROUNDS_TO_LONG_BREAK: u32 = 4;

impl Focus {
    fn elapsed(&self, now: i64) -> i64 {
        (self.paused_at.unwrap_or(now) - self.started_at - self.paused_ms).max(0)
    }

    fn json(&self, now: i64) -> Value {
        let elapsed = self.elapsed(now);
        json!({
            "active": true, "mode": self.mode, "phase": self.phase, "task_id": self.task_id,
            "paused": self.paused_at.is_some(), "rounds": self.rounds,
            "elapsed_min": minutes(elapsed),
            "remaining_min": self.length_ms.map(|l| minutes((l - elapsed).max(0))),
            "finished": self.length_ms.is_some_and(|l| elapsed >= l),
            "at_ms": now, "elapsed_ms": elapsed, "length_ms": self.length_ms,
        })
    }
}

/// Writes down a finished stretch of work.
fn record(cx: &Cx, f: &Focus) -> Result<()> {
    let ms = f.length_ms.map_or(f.elapsed(cx.now.ms), |l| f.elapsed(cx.now.ms).min(l));
    if f.phase == Phase::Work && ms >= 60_000 {
        let mode = json!(f.mode);
        cx.run(
            "INSERT OR IGNORE INTO focus_session(id, day, at, mode, ms, task_id) VALUES (?2, ?1, ?2, ?3, ?4, ?5)",
            &[&day_text(cx.today), &cx.now.ms, &mode.as_str().unwrap_or_default(), &ms, &f.task_id],
        )?;
    }
    Ok(())
}

pub fn focus_status(cx: &Cx) -> Result<Value> {
    let f: Option<Focus> = cx.runtime("focus")?;
    Ok(f.map_or(json!({ "active": false }), |f| f.json(cx.now.ms)))
}

pub fn focus(cx: &Cx, params: Value) -> Result<Value> {
    let p: FocusParams = input(params)?;
    let current: Option<Focus> = cx.runtime("focus")?;
    if p.action == FocusAction::Status {
        return focus_status(cx);
    }
    if p.action == FocusAction::Start {
        if let Some(f) = &current {
            record(cx, f)?;
        }
        let mode = p.mode.unwrap_or(Mode::Pomodoro);
        let given = p.minutes.map(minutes_to_ms).transpose()?.filter(|ms| *ms > 0);
        let work_ms = given.unwrap_or(cx.settings.focus_min as i64 * 60_000);
        let task_id = p.task.as_deref().map(|t| existing(cx, t)).transpose()?;
        if let Some(task) = &task_id {
            start(cx, task)?;
        }
        let f = Focus {
            mode,
            phase: Phase::Work,
            task_id,
            started_at: cx.now.ms,
            length_ms: (mode != Mode::Flowtime).then_some(work_ms),
            work_ms,
            rounds: 0,
            paused_at: None,
            paused_ms: 0,
            told: false,
        };
        cx.set_runtime("focus", Some(&f))?;
        return Ok(f.json(cx.now.ms));
    }
    let Some(mut f) = current else { return invalid("No focus session is running.") };
    // The timer follows the session: it only runs while there is work.
    let timer = |on: bool| match (&f.task_id, on) {
        (Some(task), true) => start(cx, task),
        (Some(task), false) => stop_if_on(cx, std::slice::from_ref(task)),
        (None, _) => Ok(()),
    };
    match p.action {
        FocusAction::Stop => {
            record(cx, &f)?;
            timer(false)?;
            cx.set_runtime("focus", None::<&()>)?;
            return Ok(json!({ "active": false }));
        }
        FocusAction::Pause if f.paused_at.is_none() => {
            timer(false)?;
            f.paused_at = Some(cx.now.ms);
        }
        FocusAction::Resume if f.paused_at.is_some() => {
            timer(f.phase == Phase::Work)?;
            f.paused_ms += cx.now.ms - f.paused_at.take().unwrap_or(cx.now.ms);
        }
        FocusAction::Next => {
            let to_break = f.phase == Phase::Work;
            record(cx, &f)?;
            timer(!to_break)?;
            let worked = f.elapsed(cx.now.ms);
            f.rounds += to_break as u32;
            f.length_ms = match (to_break, f.mode) {
                // A fifth of the time worked, as Flowtime suggests.
                (true, Mode::Flowtime) => Some((worked / 5).max(60_000)),
                (true, _) if f.rounds % ROUNDS_TO_LONG_BREAK == 0 => Some(cx.settings.long_break_min as i64 * 60_000),
                (true, _) => Some(cx.settings.break_min as i64 * 60_000),
                (false, Mode::Flowtime) => None,
                (false, _) => Some(f.work_ms),
            };
            f.phase = if to_break { Phase::Break } else { Phase::Work };
            f.started_at = cx.now.ms;
            f.paused_at = None;
            f.paused_ms = 0;
            f.told = false;
        }
        _ => {}
    }
    cx.set_runtime("focus", Some(&f))?;
    Ok(f.json(cx.now.ms))
}

pub fn in_focus(cx: &Cx) -> Result<bool> {
    Ok(cx.runtime::<Focus>("focus")?.is_some())
}

/// Whether a phase has just run out (true: work, false: a break), and otherwise
/// how long until it does.
pub fn focus_end(cx: &Cx) -> Result<(Option<bool>, Option<i64>)> {
    let Some(mut f) = cx.runtime::<Focus>("focus")? else { return Ok((None, None)) };
    let Some(length) = f.length_ms.filter(|_| f.paused_at.is_none() && !f.told) else {
        return Ok((None, None));
    };
    let left = length - f.elapsed(cx.now.ms);
    if left > 0 {
        return Ok((None, Some(left)));
    }
    f.told = true;
    cx.set_runtime("focus", Some(&f))?;
    Ok((Some(f.phase == Phase::Work), None))
}

// Reports

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ReportParams {
    from: Option<String>,
    to: Option<String>,
}

/// The report line by line: how long was worked on what, on which day.
pub fn worklog(cx: &Cx, params: Value) -> Result<Value> {
    let p: ReportParams = input(params)?;
    let to = p.to.as_deref().map_or(Ok(cx.today), |d| cx.day(d))?;
    let from = p.from.as_deref().map_or(Ok(to - Days::new(6)), |d| cx.day(d))?;
    let range = [day_text(from), day_text(to)];
    let entries: Vec<Value> = cx
        .db
        .prepare_cached(
            "SELECT s.day, t.id, t.title, (SELECT title FROM task p WHERE p.id = t.parent_id), t.project_id,
                    (SELECT title FROM project p WHERE p.id = t.project_id), s.ms, t.done_day IS s.day
             FROM time_spent s JOIN task t ON t.id = s.task_id AND t.deleted_at IS NULL
             WHERE s.day BETWEEN ?1 AND ?2 ORDER BY s.day DESC, s.ms DESC LIMIT 5000",
        )?
        .query_map([&range[0], &range[1]], |r| {
            Ok(json!({
                "day": r.get::<_, String>(0)?, "task_id": r.get::<_, String>(1)?, "task": r.get::<_, String>(2)?,
                "parent": r.get::<_, Option<String>>(3)?, "project_id": r.get::<_, Option<String>>(4)?,
                "project": r.get::<_, Option<String>>(5)?, "spent_min": minutes(r.get(6)?),
                "done": r.get::<_, bool>(7)?,
            }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let days: Vec<Value> = cx
        .db
        .prepare_cached("SELECT day, mood, note FROM day_log WHERE day BETWEEN ?1 AND ?2 ORDER BY day DESC")?
        .query_map([&range[0], &range[1]], |r| {
            Ok(json!({ "day": r.get::<_, String>(0)?, "mood": r.get::<_, Option<i64>>(1)?,
                       "note": r.get::<_, String>(2)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({ "entries": entries, "days": days }))
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct DayParams {
    day: Option<String>,
    #[serde(deserialize_with = "patch")]
    mood: Patch<i64>,
    note: Option<String>,
}

/// What somebody wants to remember of a day.
pub fn log_day(cx: &Cx, params: Value) -> Result<Value> {
    let p: DayParams = input(params)?;
    let day = day_text(p.day.as_deref().map_or(Ok(cx.today), |d| cx.day(d))?);
    if p.mood.flatten().is_some_and(|m| !(1..=5).contains(&m)) {
        return invalid("'mood' goes from 1 to 5.");
    }
    if !cx.one::<bool>("SELECT EXISTS(SELECT 1 FROM day_log WHERE day = ?1)", &[&day])? {
        cx.run("INSERT INTO day_log(day) VALUES (?1)", &[&day])?;
    }
    if let Some(mood) = p.mood {
        cx.run("UPDATE day_log SET mood = ?2 WHERE day = ?1", &[&day, &mood])?;
    }
    if let Some(note) = &p.note {
        cx.run("UPDATE day_log SET note = ?2 WHERE day = ?1", &[&day, note])?;
    }
    cx.run("DELETE FROM day_log WHERE day = ?1 AND mood IS NULL AND note = ''", &[&day])?;
    Ok(json!({ "day": day }))
}

pub fn report(cx: &Cx, params: Value) -> Result<Value> {
    let p: ReportParams = input(params)?;
    let to = p.to.as_deref().map_or(Ok(cx.today), |d| cx.day(d))?;
    let from = p.from.as_deref().map_or(Ok(to - Days::new(6)), |d| cx.day(d))?;
    if from > to {
        return invalid("'from' is after 'to'.");
    }
    let range = [day_text(from), day_text(to)];
    let list = |sql: &str, names: [&str; 3]| -> Result<Vec<Value>> {
        Ok(cx
            .db
            .prepare_cached(sql)?
            .query_map([&range[0], &range[1]], |r| {
                let mut row = json!({ names[2]: minutes(r.get(2)?) });
                for (i, name) in names[..2].iter().enumerate().filter(|(_, n)| !n.is_empty()) {
                    row[*name] = json!(r.get::<_, Option<String>>(i)?);
                }
                Ok(row)
            })?
            .collect::<rusqlite::Result<_>>()?)
    };
    let spent = "FROM time_spent s JOIN task t ON t.id = s.task_id AND t.deleted_at IS NULL";
    let days = list(
        &format!("SELECT s.day, NULL, sum(s.ms) {spent} WHERE s.day BETWEEN ?1 AND ?2 GROUP BY 1 ORDER BY 1"),
        ["day", "", "spent_min"],
    )?;
    let projects = list(
        &format!("SELECT p.id, coalesce(p.title, 'Inbox'), sum(s.ms) {spent}
                  LEFT JOIN project p ON p.id = t.project_id
                  WHERE s.day BETWEEN ?1 AND ?2 GROUP BY t.project_id ORDER BY 3 DESC"),
        ["project_id", "project", "spent_min"],
    )?;
    let tasks = list(
        &format!("SELECT t.id, t.title, sum(s.ms) {spent}
                  WHERE s.day BETWEEN ?1 AND ?2 GROUP BY t.id ORDER BY 3 DESC LIMIT 100"),
        ["task_id", "task", "spent_min"],
    )?;
    let focus = list(
        "SELECT day, NULL, sum(ms) FROM focus_session WHERE day BETWEEN ?1 AND ?2 GROUP BY 1 ORDER BY 1",
        ["day", "", "focus_min"],
    )?;
    let done: Vec<Value> = cx
        .db
        .prepare_cached(
            "SELECT done_day, count(*) FROM task WHERE deleted_at IS NULL AND done_day BETWEEN ?1 AND ?2
             GROUP BY 1 ORDER BY 1",
        )?
        .query_map([&range[0], &range[1]], |r| {
            Ok(json!({ "day": r.get::<_, String>(0)?, "tasks_done": r.get::<_, i64>(1)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let total: i64 = cx.one(
        &format!("SELECT coalesce(sum(s.ms), 0) {spent} WHERE s.day BETWEEN ?1 AND ?2"),
        &[&range[0], &range[1]],
    )?;
    let sum = |rows: &[Value], key: &str| rows.iter().filter_map(|r| r[key].as_f64()).sum::<f64>();
    Ok(json!({
        "from": from, "to": to, "spent_min": minutes(total),
        "tasks_done": sum(&done, "tasks_done") as i64,
        "focus_min": sum(&focus, "focus_min"),
        "by_day": days, "done_by_day": done, "focus_by_day": focus,
        "by_project": projects, "by_task": tasks,
    }))
}
