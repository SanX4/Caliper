//! Repeating tasks: their settings, and creating the copy each occurrence gets.

use crate::calendar::weekday;
use crate::cx::*;
use crate::quick_add::{self, Repeat};
use crate::recurrence::{Cycle, MonthlyAnchor, Schedule};
use chrono::{Days, NaiveDate, NaiveTime, TimeDelta};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum RepeatInput {
    /// "every monday", "daily", or the Persian equivalent.
    Phrase(String),
    Fields(RepeatFields),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FallBehind {
    /// Leave missed copies in the list.
    Keep,
    /// Keep only the newest copy, unless an older one was worked on.
    Latest,
    /// Do not create the next copy before the current one is done.
    Wait,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RepeatFields {
    pub cycle: Option<Cycle>,
    pub every: Option<u32>,
    pub weekdays: Option<Vec<String>>,
    /// 1 to 4, or -1 for the last one. Goes with `month_weekday`.
    #[serde(deserialize_with = "patch")]
    pub month_week: Patch<i32>,
    #[serde(deserialize_with = "patch")]
    pub month_weekday: Patch<String>,
    pub month_last_day: Option<bool>,
    pub start: Option<String>,
    #[serde(deserialize_with = "patch")]
    pub until: Patch<String>,
    pub from_completion: Option<bool>,
    pub fall_behind: Option<FallBehind>,
    pub paused: Option<bool>,
    #[serde(deserialize_with = "patch")]
    pub resume_day: Patch<String>,
    /// Days to leave out.
    pub skip: Option<Vec<String>>,
}

impl RepeatInput {
    pub fn from_phrase(r: Repeat) -> Self {
        RepeatInput::Fields(RepeatFields {
            cycle: Some(r.cycle),
            every: Some(r.every),
            weekdays: r.weekdays.map(|m| weekday_names(m).into_iter().map(String::from).collect()),
            ..Default::default()
        })
    }
}

struct Config {
    id: String,
    schedule: Schedule,
    fall_behind: FallBehind,
    paused: bool,
    resume_day: Option<NaiveDate>,
    template: Template,
}

/// What every new copy starts with.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Template {
    pub title: String,
    pub notes: String,
    pub project_id: Option<String>,
    pub section_id: Option<String>,
    pub priority: i64,
    pub estimate_ms: i64,
    pub due_time: Option<String>,
    pub remind_min: Option<i64>,
    pub tags: Vec<String>,
    /// Title and estimate.
    pub subtasks: Vec<(String, i64)>,
}

fn stored_day(text: Option<String>) -> Option<NaiveDate> {
    text.and_then(|t| t.parse().ok())
}

fn cycle_text(c: Cycle) -> &'static str {
    match c {
        Cycle::Daily => "daily",
        Cycle::Weekly => "weekly",
        Cycle::Monthly => "monthly",
        Cycle::Yearly => "yearly",
    }
}

fn from_text<T: serde::de::DeserializeOwned>(text: String, or: T) -> T {
    serde_json::from_value(Value::String(text)).unwrap_or(or)
}

fn load(cx: &Cx, id: &str) -> Result<Option<Config>> {
    let calendar = cx.settings.calendar;
    Ok(cx
        .db
        .prepare_cached(
            "SELECT id, cycle, every, weekdays, month_week, month_weekday, month_last_day, start_day,
                    until_day, last_created_day, from_completion, fall_behind, paused, resume_day,
                    skipped, template
             FROM repeat_cfg WHERE id = ?1 AND deleted_at IS NULL",
        )?
        .query_row([id], |r| {
            let anchor = match (r.get::<_, Option<i32>>(4)?, r.get::<_, Option<u32>>(5)?) {
                (Some(n), Some(weekday)) => MonthlyAnchor::NthWeekday { n, weekday },
                _ if r.get(6)? => MonthlyAnchor::LastDay,
                _ => MonthlyAnchor::StartDay,
            };
            Ok(Config {
                id: r.get(0)?,
                schedule: Schedule {
                    calendar,
                    cycle: from_text(r.get(1)?, Cycle::Daily),
                    every: r.get(2)?,
                    weekdays: r.get(3)?,
                    anchor,
                    start: stored_day(r.get(7)?),
                    until: stored_day(r.get(8)?),
                    last_created: stored_day(r.get(9)?),
                    from_completion: r.get(10)?,
                    skipped: serde_json::from_str(&r.get::<_, String>(14)?).unwrap_or_default(),
                },
                fall_behind: from_text(r.get(11)?, FallBehind::Keep),
                paused: r.get(12)?,
                resume_day: stored_day(r.get(13)?),
                template: serde_json::from_str(&r.get::<_, String>(15)?).unwrap_or_default(),
            })
        })
        .optional()?)
}

pub fn describe(cx: &Cx, id: &str) -> Result<Option<Value>> {
    let Some(c) = load(cx, id)? else { return Ok(None) };
    let s = &c.schedule;
    let mut out = json!({
        "cycle": s.cycle, "every": s.every,
        "from_completion": s.from_completion, "fall_behind": c.fall_behind, "paused": c.paused,
        "next": s.next_created(cx.today),
    });
    if s.cycle == Cycle::Weekly {
        out["weekdays"] = json!(weekday_names(s.weekdays));
    }
    match s.anchor {
        MonthlyAnchor::NthWeekday { n, weekday } => {
            out["month_week"] = json!(n);
            out["month_weekday"] = json!(weekday_text(weekday));
        }
        MonthlyAnchor::LastDay => out["month_last_day"] = json!(true),
        MonthlyAnchor::StartDay => {}
    }
    for (name, day) in [("until", s.until), ("resume_day", c.resume_day)] {
        if day.is_some() {
            out[name] = json!(day);
        }
    }
    Ok(Some(out))
}

/// The copies that are still to come between two days, for looking ahead.
pub fn coming(cx: &Cx, from: NaiveDate, to: NaiveDate) -> Result<Vec<Value>> {
    let ids: Vec<String> = cx.column("SELECT id FROM repeat_cfg WHERE deleted_at IS NULL", &[])?;
    let mut out = Vec::new();
    for id in ids {
        let Some(c) = load(cx, &id)? else { continue };
        let created = c.schedule.last_created.map_or(cx.today, |d| d.max(cx.today));
        let mut day = from.max(created + Days::new(1));
        if c.paused {
            // Without a day to go on there is nothing to foresee.
            let Some(resume) = c.resume_day else { continue };
            day = day.max(resume);
        }
        // When the next one comes depends on when this one gets done.
        if c.schedule.from_completion {
            continue;
        }
        while let Some(next) = c.schedule.next(day, true).filter(|d| *d <= to) {
            if !c.schedule.skipped.contains(&next) {
                let t = &c.template;
                out.push(json!({
                    "repeat_id": c.id, "title": t.title, "day": next, "time": t.due_time,
                    "project_id": t.project_id,
                    "estimate_min": (t.estimate_ms > 0).then(|| crate::timer::minutes(t.estimate_ms)),
                }));
            }
            day = next + Days::new(1);
        }
    }
    Ok(out)
}

fn snapshot(cx: &Cx, task: &str) -> Result<Template> {
    let mut t = cx.db.query_row(
        "SELECT title, notes, project_id, section_id, priority, estimate_ms, due_time, remind_min
         FROM task WHERE id = ?1",
        [task],
        |r| {
            Ok(Template {
                title: r.get(0)?,
                notes: r.get(1)?,
                project_id: r.get(2)?,
                section_id: r.get(3)?,
                priority: r.get(4)?,
                estimate_ms: r.get(5)?,
                due_time: r.get(6)?,
                remind_min: r.get(7)?,
                ..Default::default()
            })
        },
    )?;
    t.tags = cx.column("SELECT tag_id FROM task_tag WHERE task_id = ?1 ORDER BY pos", &[&task])?;
    t.subtasks = cx
        .db
        .prepare_cached(
            "SELECT title, estimate_ms FROM task WHERE parent_id = ?1 AND deleted_at IS NULL ORDER BY pos",
        )?
        .query_map([task], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(t)
}

/// Makes a task repeat, or changes how it does. The task as it is now becomes
/// the template for later copies.
pub fn attach(cx: &Cx, task: &str, repeat: &RepeatInput) -> Result<()> {
    let f = match repeat {
        RepeatInput::Fields(f) => f.clone(),
        RepeatInput::Phrase(phrase) => {
            let read = |text: String| quick_add::parse(&text, &cx.parse_context(&[], &[])).repeat;
            let phrase = phrase.trim().trim_start_matches('@');
            match read(format!("x @{phrase}")).or_else(|| read(format!("x @every {phrase}"))) {
                Some(r) => match RepeatInput::from_phrase(r) {
                    RepeatInput::Fields(f) => f,
                    RepeatInput::Phrase(_) => unreachable!("always fields"),
                },
                None => {
                    return invalid(format!(
                        "Cannot read the repeat rule '{phrase}'. Use words such as 'every monday' or \
                         'every 2 weeks', or an object with 'cycle' and 'every'."
                    ))
                }
            }
        }
    };
    let (parent, old, due): (Option<String>, Option<String>, Option<String>) = cx.db.query_row(
        "SELECT parent_id, repeat_id, due_day FROM task WHERE id = ?1",
        [task],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if parent.is_some() {
        return invalid("Subtasks cannot repeat on their own. Repeat the parent task.");
    }
    let old = match &old {
        Some(id) => load(cx, id)?,
        None => None,
    };
    let schedule_changed =
        f.cycle.is_some() || f.every.is_some() || f.weekdays.is_some() || f.start.is_some();

    let mut s = match &old {
        Some(c) => c.schedule.clone(),
        None => Schedule {
            calendar: cx.settings.calendar,
            cycle: match f.cycle {
                Some(c) => c,
                None => return invalid("'repeat' needs a 'cycle': daily, weekly, monthly or yearly."),
            },
            every: 1,
            weekdays: 0,
            anchor: MonthlyAnchor::StartDay,
            start: None,
            until: None,
            last_created: None,
            from_completion: false,
            skipped: vec![],
        },
    };
    s.cycle = f.cycle.unwrap_or(s.cycle);
    s.every = f.every.unwrap_or(s.every);
    if !(1..=366).contains(&s.every) {
        return invalid("'every' must be between 1 and 366.");
    }
    let due = stored_day(due);
    s.start = match &f.start {
        Some(day) => Some(cx.day(day)?),
        None => s.start.or(due).or(Some(cx.today)),
    };
    let start = s.start.unwrap_or(cx.today);
    if let Some(names) = &f.weekdays {
        s.weekdays = weekday_mask(names)?;
    }
    if s.cycle == Cycle::Weekly && s.weekdays == 0 {
        s.weekdays = 1 << weekday(start);
    }
    if f.month_last_day == Some(true) {
        s.anchor = MonthlyAnchor::LastDay;
    } else if let (Some(Some(n)), Some(Some(day))) = (f.month_week, &f.month_weekday) {
        if !matches!(n, -1 | 1..=4) {
            return invalid("'month_week' must be 1 to 4, or -1 for the last week.");
        }
        s.anchor = MonthlyAnchor::NthWeekday { n, weekday: weekday_number(day)? };
    } else if f.month_last_day == Some(false) || f.month_week == Some(None) {
        s.anchor = MonthlyAnchor::StartDay;
    } else if f.month_week.is_some() || f.month_weekday.is_some() {
        return invalid("'month_week' and 'month_weekday' go together.");
    }
    if let Some(until) = &f.until {
        s.until = until.as_deref().map(|d| cx.day(d)).transpose()?;
    }
    s.from_completion = f.from_completion.unwrap_or(s.from_completion);
    if let Some(days) = &f.skip {
        s.skipped = days.iter().map(|d| cx.day(d)).collect::<Result<_>>()?;
    }
    let everyday = s.cycle == Cycle::Daily && s.every == 1;
    let fall_behind = f.fall_behind.or(old.as_ref().map(|c| c.fall_behind)).unwrap_or(
        // Missing a daily task should not leave a pile of copies.
        if everyday { FallBehind::Latest } else { FallBehind::Keep },
    );
    let paused = f.paused.or(old.as_ref().map(|c| c.paused)).unwrap_or(false);
    let resume = match &f.resume_day {
        Some(day) => day.as_deref().map(|d| cx.day(d)).transpose()?,
        None => old.as_ref().and_then(|c| c.resume_day),
    };

    // This task is the first occurrence.
    if due.is_none() || (schedule_changed && old.is_none()) {
        let first = Schedule { last_created: None, ..s.clone() }.next(start.max(cx.today), true);
        let day = if due.is_some_and(|d| d >= cx.today) && f.weekdays.is_none() { due } else { first };
        if let Some(day) = day.filter(|_| due != day) {
            cx.run(
                "UPDATE task SET due_day = ?2, today_pos = NULL WHERE id = ?1",
                &[&task, &day_text(day)],
            )?;
        }
    }
    let day: Option<String> = cx.one("SELECT due_day FROM task WHERE id = ?1", &[&task])?;
    let last = s.last_created.map(day_text).max(day.clone());
    let (n, on) = match s.anchor {
        MonthlyAnchor::NthWeekday { n, weekday } => (Some(n), Some(weekday)),
        _ => (None, None),
    };
    let template = snapshot(cx, task)?;
    let id = match &old {
        Some(c) => c.id.clone(),
        None => cx.id()?,
    };
    let word = |v: Value| v.as_str().unwrap_or_default().to_string();
    cx.run(
        "INSERT INTO repeat_cfg(id, title, cycle, every, weekdays, month_week, month_weekday,
                month_last_day, start_day, until_day, last_created_day, from_completion, fall_behind,
                paused, resume_day, skipped, template, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
         ON CONFLICT DO UPDATE SET title = ?2, cycle = ?3, every = ?4, weekdays = ?5, month_week = ?6,
                month_weekday = ?7, month_last_day = ?8, start_day = ?9, until_day = ?10,
                last_created_day = ?11, from_completion = ?12, fall_behind = ?13, paused = ?14,
                resume_day = ?15, skipped = ?16, template = ?17",
        &[
            &id,
            &template.title,
            &cycle_text(s.cycle),
            &s.every,
            &s.weekdays,
            &n,
            &on,
            &(s.anchor == MonthlyAnchor::LastDay),
            &day_text(start),
            &s.until.map(day_text),
            &last,
            &s.from_completion,
            &word(json!(fall_behind)),
            &paused,
            &resume.map(day_text),
            &json!(s.skipped).to_string(),
            &json!(template).to_string(),
            &cx.now.ms,
        ],
    )?;
    cx.run(
        "UPDATE task SET repeat_id = ?2, repeat_day = coalesce(repeat_day, due_day) WHERE id = ?1",
        &[&task, &id],
    )?;
    Ok(())
}

/// Ends the repetition. Copies that already exist stay, as ordinary tasks.
pub fn detach(cx: &Cx, task: &str) -> Result<()> {
    let id: Option<String> = cx.one("SELECT repeat_id FROM task WHERE id = ?1", &[&task])?;
    if let Some(id) = id {
        cx.run("UPDATE repeat_cfg SET deleted_at = ?2 WHERE id = ?1", &[&id, &cx.now.ms])?;
        cx.run("UPDATE task SET repeat_id = NULL WHERE repeat_id = ?1", &[&id])?;
    }
    Ok(())
}

fn config_of(cx: &Cx, task: &str) -> Result<Option<Config>> {
    match cx.one::<Option<String>>("SELECT repeat_id FROM task WHERE id = ?1", &[&task])? {
        Some(id) => load(cx, &id),
        None => Ok(None),
    }
}

/// Called when a repeating task was finished.
pub fn completed(cx: &Cx, task: &str) -> Result<()> {
    let Some(c) = config_of(cx, task)? else { return Ok(()) };
    if c.schedule.from_completion {
        let newest: bool = cx.one(
            "SELECT NOT EXISTS(SELECT 1 FROM task a, task b WHERE a.id = ?1 AND b.repeat_id = a.repeat_id
             AND b.deleted_at IS NULL AND b.repeat_day > a.repeat_day)",
            &[&task],
        )?;
        if newest {
            // The next interval counts from today.
            cx.run(
                "UPDATE repeat_cfg SET start_day = ?2, last_created_day = ?2 WHERE id = ?1",
                &[&c.id, &day_text(cx.today)],
            )?;
        }
    } else if c.fall_behind == FallBehind::Wait {
        create_if_due(cx, &c)?;
    }
    Ok(())
}

/// Called when a copy went to the trash: that occurrence must not come back.
pub fn deleted(cx: &Cx, task: &str) -> Result<()> {
    let Some(c) = config_of(cx, task)? else { return Ok(()) };
    let day: Option<String> = cx.one("SELECT repeat_day FROM task WHERE id = ?1", &[&task])?;
    if let Some(day) = stored_day(day).filter(|d| !c.schedule.skipped.contains(d)) {
        let skipped: Vec<_> = c.schedule.skipped.iter().copied().chain([day]).collect();
        cx.run(
            "UPDATE repeat_cfg SET skipped = ?2 WHERE id = ?1",
            &[&c.id, &json!(skipped).to_string()],
        )?;
    }
    Ok(())
}

/// Creates what falls due by today, or has to remind of itself by then. Run at start and when the day changes.
pub fn create_due(cx: &Cx) -> Result<()> {
    let ids: Vec<String> = cx.column("SELECT id FROM repeat_cfg WHERE deleted_at IS NULL", &[])?;
    for id in ids {
        if let Some(c) = load(cx, &id)? {
            create_if_due(cx, &c)?;
        }
    }
    Ok(())
}

fn create_if_due(cx: &Cx, c: &Config) -> Result<()> {
    if c.paused {
        if c.resume_day.is_none_or(|d| d > cx.today) {
            return Ok(());
        }
        cx.run("UPDATE repeat_cfg SET paused = 0, resume_day = NULL WHERE id = ?1", &[&c.id])?;
    }
    let ahead = days_ahead(cx, &c.template);
    if ahead > 0 && c.fall_behind == FallBehind::Latest {
        // Today's copy was made before its day, and left the older ones alone.
        let newest: Option<String> =
            cx.one("SELECT max(repeat_day) FROM task WHERE repeat_id = ?1 AND repeat_day <= ?2", &[&c.id, &day_text(cx.today)])?;
        clear_older(cx, c, newest)?;
    }
    // Day by day, or days without the app would leave out the copy for today.
    let mut schedule = c.schedule.clone();
    for days in 0..=ahead {
        let Some(day) = schedule.newest_due(cx.today + Days::new(days)) else { continue };
        create(cx, c, day)?;
        schedule.last_created = Some(day);
    }
    Ok(())
}

/// How many days before its own a copy has to be there, so that it can remind
/// in time.
fn days_ahead(cx: &Cx, t: &Template) -> u64 {
    let time = t.due_time.as_deref().and_then(|t| NaiveTime::parse_from_str(t, "%H:%M").ok());
    let (Some(time), Some(remind)) = (time, t.remind_min) else { return 0 };
    let due = NaiveDate::default().and_time(time);
    let at = logical_day(due - TimeDelta::minutes(remind), cx.settings);
    (due.date() - at).num_days().max(0) as u64
}

fn create(cx: &Cx, c: &Config, day: NaiveDate) -> Result<()> {
    let open: bool = cx.one(
        "SELECT EXISTS(SELECT 1 FROM task WHERE repeat_id = ?1 AND done_at IS NULL
         AND deleted_at IS NULL AND archived_at IS NULL)",
        &[&c.id],
    )?;
    if open && (c.fall_behind == FallBehind::Wait || c.schedule.from_completion) {
        return Ok(());
    }
    cx.run("UPDATE repeat_cfg SET last_created_day = ?2 WHERE id = ?1", &[&c.id, &day_text(day)])?;
    if c.schedule.skipped.contains(&day) {
        return Ok(());
    }
    if c.fall_behind == FallBehind::Latest && day <= cx.today {
        clear_older(cx, c, Some(day_text(day)))?;
    }
    spawn(cx, c, day)
}

/// Copies from before this day go, where nobody touched them since they were
/// created: nothing is lost with them.
fn clear_older(cx: &Cx, c: &Config, day: Option<String>) -> Result<()> {
    cx.run(
        "UPDATE task SET deleted_at = ?2 WHERE done_at IS NULL AND deleted_at IS NULL
         AND EXISTS(SELECT 1 FROM task r WHERE r.id = coalesce(task.parent_id, task.id)
                    AND r.repeat_id = ?1 AND r.repeat_day < ?3)
         AND NOT EXISTS(
           SELECT 1 FROM task f WHERE coalesce(task.parent_id, task.id) IN (f.id, f.parent_id)
           AND (f.updated_at != f.created_at OR f.done_at IS NOT NULL
                OR EXISTS(SELECT 1 FROM time_spent s WHERE s.task_id = f.id)))",
        &[&c.id, &cx.now.ms, &day],
    )?;
    Ok(())
}

/// A copy was given another reminder, or a time where there was none: the later
/// ones get it too. Everything else belongs to the copy alone.
pub fn follow(cx: &Cx, task: &str, reminder: bool) -> Result<()> {
    let Some(mut c) = config_of(cx, task)? else { return Ok(()) };
    let now = snapshot(cx, task)?;
    let first_time = c.template.due_time.is_none() && now.due_time.is_some();
    if first_time {
        c.template.due_time = now.due_time;
    }
    if first_time || reminder && c.template.due_time.is_some() {
        c.template.remind_min = now.remind_min;
        cx.run("UPDATE repeat_cfg SET template = ?2 WHERE id = ?1", &[&c.id, &json!(c.template).to_string()])?;
    }
    Ok(())
}

/// Every device makes the copy of a day by itself, and it has to be the same one.
fn id_of(repeat: &str, day: NaiveDate, subtask: Option<usize>) -> String {
    let name = format!("{repeat} {day} {}", subtask.map_or(0, |i| i + 1));
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    // The last letters should tell on all of it.
    let hash = (hash ^ hash >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    format!("{:016x}", hash ^ hash >> 29)
}

fn spawn(cx: &Cx, c: &Config, day: NaiveDate) -> Result<()> {
    let t = &c.template;
    let id = id_of(&c.id, day, None);
    let pos: f64 = cx.one("SELECT coalesce(max(pos), 0) + 1 FROM task", &[])?;
    let made = cx.run(
        "INSERT OR IGNORE INTO task(id, title, notes, project_id, section_id, priority, estimate_ms, due_day,
                due_time, remind_min, repeat_id, repeat_day, pos, created_at, updated_at)
         VALUES (?1, ?2, ?3, (SELECT id FROM project WHERE id = ?4 AND deleted_at IS NULL),
                 (SELECT id FROM section WHERE id = ?5), ?6, ?7, ?8, ?9, ?10, ?11, ?8, ?12, ?13, ?13)",
        &[
            &id, &t.title, &t.notes, &t.project_id, &t.section_id, &t.priority, &t.estimate_ms,
            &day_text(day), &t.due_time, &t.remind_min, &c.id, &pos, &cx.now.ms,
        ],
    )?;
    if made == 0 {
        return Ok(());
    }
    for (i, tag) in t.tags.iter().enumerate() {
        cx.run(
            "INSERT OR IGNORE INTO task_tag SELECT ?1, id, ?3 FROM tag WHERE id = ?2 AND deleted_at IS NULL",
            &[&id, tag, &(i as i64)],
        )?;
    }
    // One may have outlived the copy it was made for, as a task of its own.
    for (i, (title, estimate)) in t.subtasks.iter().enumerate() {
        cx.run(
            "INSERT OR IGNORE INTO task(id, parent_id, project_id, title, estimate_ms, pos, created_at, updated_at)
             SELECT ?1, id, project_id, ?3, ?4, ?5, ?6, ?6 FROM task WHERE id = ?2",
            &[&id_of(&c.id, day, Some(i)), &id, title, estimate, &(pos + 1.0 + i as f64), &cx.now.ms],
        )?;
    }
    Ok(())
}
