//! Reading: task lists, details, search and the overview.

use crate::cx::*;
use crate::tasks::priority_name;
use crate::timer::{self, minutes};
use crate::{entities, reminders, repeat};
use chrono::{Days, NaiveDate};
use rusqlite::types::ToSql;
use rusqlite::Row;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

fn no(b: &bool) -> bool {
    !*b
}

/// A task as the UI and AIs see it. Unset fields are left out.
#[derive(Debug, Clone, Serialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "no")]
    done: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    done_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<String>,
    #[serde(skip_serializing_if = "no")]
    overdue: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    deadline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remind_min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    estimate_min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spent_min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    section_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tag_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent: Option<String>,
    #[serde(skip_serializing_if = "no")]
    has_notes: bool,
    #[serde(skip_serializing_if = "no")]
    repeats: bool,
    #[serde(skip_serializing_if = "no")]
    backlog: bool,
    #[serde(skip_serializing_if = "no")]
    archived: bool,
    #[serde(skip_serializing_if = "no")]
    in_trash: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subtasks: Vec<Task>,
}

const COLUMNS: &str = "t.id, t.title, t.done_at, t.due_day, t.due_time, t.deadline_day,
    t.deadline_time, t.remind_min, t.priority, t.estimate_ms,
    (SELECT sum(ms) FROM time_spent s WHERE s.task_id = t.id),
    t.project_id, (SELECT title FROM project p WHERE p.id = t.project_id), t.section_id,
    (SELECT json_group_array(json_array(id, title)) FROM
       (SELECT g.id, g.title FROM task_tag x JOIN tag g ON g.id = x.tag_id
        WHERE x.task_id = t.id AND g.deleted_at IS NULL ORDER BY x.pos)),
    t.parent_id, (SELECT title FROM task p WHERE p.id = t.parent_id),
    t.notes != '', t.repeat_id IS NOT NULL, t.backlog, t.archived_at IS NOT NULL,
    t.deleted_at IS NOT NULL";

/// Neither in the trash nor archived, and neither is its project.
pub const LIVE: &str = "t.deleted_at IS NULL AND t.archived_at IS NULL AND (t.project_id IS NULL OR
    EXISTS(SELECT 1 FROM project p WHERE p.id = t.project_id AND p.deleted_at IS NULL
           AND p.archived_at IS NULL))";

/// The order of the Today list: arranged by hand first, then by time.
const TODAY_ORDER: &str = "t.today_pos IS NULL, t.today_pos, t.due_time IS NULL, t.due_time, t.pos";

fn read(cx: &Cx, r: &Row) -> rusqlite::Result<Task> {
    let done_at: Option<i64> = r.get(2)?;
    let due_day: Option<String> = r.get(3)?;
    let deadline_day: Option<String> = r.get(5)?;
    let today = day_text(cx.today);
    let late = |day: &Option<String>| day.as_ref().is_some_and(|d| *d < today);
    let ms = |v: Option<i64>| v.filter(|ms| *ms > 0).map(minutes);
    let tags: Vec<(String, String)> =
        serde_json::from_str(&r.get::<_, String>(14)?).unwrap_or_default();
    let (tag_ids, tags) = tags.into_iter().unzip();
    Ok(Task {
        id: r.get(0)?,
        title: r.get(1)?,
        done: done_at.is_some(),
        done_at: done_at.map(|ms| local_text(cx, ms)),
        overdue: done_at.is_none() && (late(&due_day) || late(&deadline_day)),
        due: join_moment(due_day, r.get(4)?),
        deadline: join_moment(deadline_day, r.get(6)?),
        remind_min: r.get(7)?,
        priority: priority_name(r.get(8)?),
        estimate_min: ms(r.get(9)?),
        spent_min: ms(r.get(10)?),
        project_id: r.get(11)?,
        project: r.get(12)?,
        section_id: r.get(13)?,
        tags,
        tag_ids,
        parent_id: r.get(15)?,
        parent: r.get(16)?,
        has_notes: r.get(17)?,
        repeats: r.get(18)?,
        backlog: r.get(19)?,
        archived: r.get(20)?,
        in_trash: r.get(21)?,
        subtasks: vec![],
    })
}

/// Loads tasks with their subtasks. A parent's time includes its subtasks'.
fn select(cx: &Cx, rest: &str, params: &[&dyn ToSql]) -> Result<Vec<Task>> {
    let mut tasks: Vec<Task> = cx
        .db
        .prepare_cached(&format!("SELECT {COLUMNS} FROM task t {rest}"))?
        .query_map(params, |r| read(cx, r))?
        .collect::<rusqlite::Result<_>>()?;
    let ids: Vec<&String> = tasks.iter().filter(|t| t.parent_id.is_none()).map(|t| &t.id).collect();
    if ids.is_empty() {
        return Ok(tasks);
    }
    let mut subs: HashMap<String, Vec<Task>> = HashMap::new();
    let sql = format!(
        "SELECT {COLUMNS} FROM task t WHERE t.parent_id IN (SELECT value FROM json_each(?1))
         AND (t.deleted_at IS NULL OR t.deleted_at =
              (SELECT p.deleted_at FROM task p WHERE p.id = t.parent_id)) ORDER BY t.pos"
    );
    for sub in cx.db.prepare_cached(&sql)?.query_map([json!(ids).to_string()], |r| read(cx, r))? {
        let sub = sub?;
        subs.entry(sub.parent_id.clone().unwrap_or_default()).or_default().push(sub);
    }
    for task in &mut tasks {
        let Some(subs) = subs.remove(&task.id) else { continue };
        let sum = |f: fn(&Task) -> Option<f64>| {
            Some(subs.iter().filter_map(f).sum::<f64>()).filter(|n| *n > 0.0)
        };
        if let Some(n) = sum(|t| t.spent_min) {
            task.spent_min = Some(task.spent_min.unwrap_or(0.0) + n);
        }
        task.estimate_min = sum(|t| t.estimate_min).or(task.estimate_min);
        task.subtasks = subs;
    }
    Ok(tasks)
}

/// In the order of `ids`.
pub fn by_ids(cx: &Cx, ids: &[String]) -> Result<Vec<Task>> {
    let ids = json!(ids).to_string();
    select(cx, "JOIN json_each(?1) j ON j.value = t.id ORDER BY j.key", &[&ids])
}

pub fn day_ids(cx: &Cx, day: &str) -> Result<Vec<String>> {
    Ok(cx.column(
        &format!("SELECT t.id FROM task t WHERE {LIVE} AND t.due_day = ?1 ORDER BY {TODAY_ORDER}"),
        &[&day],
    )?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetParams {
    id: String,
}

pub fn get_task(cx: &Cx, params: Value) -> Result<Value> {
    let p: GetParams = input(params)?;
    let Some(task) = by_ids(cx, std::slice::from_ref(&p.id))?.pop() else {
        return Err(caliper_protocol::ApiError::new(
            "not_found",
            format!("No task with id '{}'. Use search_tasks to find the id.", p.id),
        )
        .into());
    };
    let (notes, repeat_id, created): (String, Option<String>, i64) = cx.db.query_row(
        "SELECT notes, repeat_id, created_at FROM task WHERE id = ?1",
        [&p.id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut out = json!(task);
    out["notes"] = json!(notes);
    out["created_at"] = json!(local_text(cx, created));
    if let Some(id) = repeat_id {
        out["repeat"] = json!(repeat::describe(cx, &id)?);
    }
    let rows = |sql: &str, names: [&str; 2]| -> Result<Vec<Value>> {
        Ok(cx
            .db
            .prepare_cached(sql)?
            .query_map([&p.id], |r| {
                let second = match r.get_ref(1)? {
                    rusqlite::types::ValueRef::Integer(ms) => json!(minutes(ms)),
                    v => json!(v.as_str()?),
                };
                Ok(json!({ names[0]: r.get::<_, String>(0)?, names[1]: second }))
            })?
            .collect::<rusqlite::Result<_>>()?)
    };
    out["attachments"] = json!(rows(
        "SELECT title, path FROM attachment WHERE task_id = ?1 ORDER BY pos",
        ["title", "path"]
    )?);
    out["time_by_day"] = json!(rows(
        "SELECT day, sum(ms) FROM time_spent WHERE task_id IN
         (SELECT id FROM task WHERE id = ?1 OR parent_id = ?1) GROUP BY day ORDER BY day",
        ["day", "spent_min"]
    )?);
    Ok(out)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    #[default]
    Open,
    Done,
    All,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SearchParams {
    query: Option<String>,
    project: Option<String>,
    tags: Vec<String>,
    status: Status,
    due_from: Option<String>,
    due_to: Option<String>,
    no_due: bool,
    overdue: bool,
    in_trash: bool,
    archived: bool,
    limit: Option<u32>,
    offset: u32,
}

pub fn search(cx: &Cx, params: Value) -> Result<Value> {
    let p: SearchParams = input(params)?;
    let mut cond = vec![match (p.in_trash, p.archived) {
        // Subtasks that went with their parent are listed under it.
        (true, _) => "t.deleted_at IS NOT NULL AND NOT EXISTS(SELECT 1 FROM task p
                      WHERE p.id = t.parent_id AND p.deleted_at = t.deleted_at)"
            .to_string(),
        (_, true) => "t.deleted_at IS NULL AND t.archived_at IS NOT NULL AND t.parent_id IS NULL".into(),
        _ => LIVE.to_string(),
    }];
    let mut values: Vec<String> = Vec::new();
    let mut add = |sql: &str, value: String| {
        values.push(value);
        sql.replace('$', &format!("?{}", values.len()))
    };
    for word in p.query.as_deref().unwrap_or_default().split_whitespace() {
        let word = crate::db::normalize(word).to_lowercase();
        cond.push(add("(instr(norm(t.title), $) OR instr(norm(t.notes), $))", word));
    }
    if let Some(project) = &p.project {
        match cx.find_project(Some(project))? {
            Some(id) => cond.push(add("t.project_id = $", id)),
            None => cond.push("t.project_id IS NULL".into()),
        }
    }
    for tag in &p.tags {
        let id = cx.find("tag", tag)?;
        cond.push(add("EXISTS(SELECT 1 FROM task_tag x WHERE x.task_id = t.id AND x.tag_id = $)", id));
    }
    for (day, sql) in [(&p.due_from, "t.due_day >= $"), (&p.due_to, "t.due_day <= $")] {
        if let Some(day) = day {
            cond.push(add(sql, day_text(cx.day(day)?)));
        }
    }
    if p.no_due {
        cond.push("t.due_day IS NULL".into());
    }
    if p.overdue {
        cond.push(add("(t.due_day < $ OR t.deadline_day < $)", day_text(cx.today)));
    }
    if !p.in_trash && !p.archived {
        match p.status {
            Status::Open => cond.push("t.done_at IS NULL".into()),
            Status::Done => cond.push("t.done_at IS NOT NULL".into()),
            Status::All => {}
        }
    }
    let cond = cond.join(" AND ");
    let refs: Vec<&dyn ToSql> = values.iter().map(|v| v as &dyn ToSql).collect();
    let total: i64 = cx.one(&format!("SELECT count(*) FROM task t WHERE {cond}"), &refs)?;
    let order = match (p.in_trash, p.archived || p.status == Status::Done) {
        (true, _) => "t.deleted_at DESC",
        (_, true) => "t.done_at DESC",
        _ => "t.due_day IS NULL, t.due_day, t.due_time, t.pos",
    };
    let limit = p.limit.unwrap_or(50).clamp(1, 1000);
    let tasks =
        select(cx, &format!("WHERE {cond} ORDER BY {order} LIMIT {limit} OFFSET {}", p.offset), &refs)?;
    Ok(json!({ "total": total, "tasks": tasks }))
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum View {
    Today,
    Inbox,
    Project,
    Tag,
    Upcoming,
    /// All days from one to another.
    Range,
    Board,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewParams {
    view: View,
    id: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

/// One screen of the UI.
pub fn view(cx: &Cx, params: Value) -> Result<Value> {
    let p: ViewParams = input(params)?;
    let today = day_text(cx.today);
    let need_id = || match &p.id {
        Some(id) => Ok(id.clone()),
        None => invalid("This view needs an 'id'."),
    };
    let top = "t.parent_id IS NULL";
    Ok(match p.view {
        View::Today => {
            // A subtask is listed on its own only when its parent is not here.
            let parent_not = |c: &str| {
                format!("NOT EXISTS(SELECT 1 FROM task p WHERE p.id = t.parent_id AND p.done_at IS NULL
                         AND p.deleted_at IS NULL AND p.due_day {c} ?1)")
            };
            json!({
                "day": today,
                "overdue": select(cx, &format!("WHERE {LIVE} AND t.done_at IS NULL AND t.due_day < ?1
                    AND {} ORDER BY t.due_day, t.due_time, t.pos", parent_not("<")), &[&today])?,
                "tasks": select(cx, &format!("WHERE {LIVE} AND t.done_at IS NULL AND t.due_day = ?1
                    AND {} ORDER BY {TODAY_ORDER}", parent_not("=")), &[&today])?,
                "done": select(cx, &format!("WHERE {LIVE} AND t.done_day = ?1 AND
                    (t.parent_id IS NULL OR NOT EXISTS(SELECT 1 FROM task p WHERE p.id = t.parent_id
                     AND (p.done_day = ?1 OR p.due_day = ?1)))
                    ORDER BY t.done_at DESC"), &[&today])?,
                "totals": totals(cx)?,
            })
        }
        View::Inbox => json!({
            "tasks": select(cx, &format!("WHERE {LIVE} AND {top} AND t.project_id IS NULL
                ORDER BY t.done_at IS NOT NULL, t.pos"), &[])?,
        }),
        View::Project => {
            let id = need_id()?;
            json!({
                "project": entities::one(cx, "project", &id)?,
                "sections": entities::sections(cx, &id)?,
                "tasks": select(cx, &format!("WHERE t.deleted_at IS NULL AND t.archived_at IS NULL AND {top}
                    AND t.project_id = ?1 ORDER BY t.done_at IS NOT NULL, t.pos"), &[&id])?,
            })
        }
        View::Tag => {
            let id = need_id()?;
            json!({
                "tag": entities::one(cx, "tag", &id)?,
                "tasks": select(cx, &format!("WHERE {LIVE} AND EXISTS(SELECT 1 FROM task_tag x
                    WHERE x.task_id = t.id AND x.tag_id = ?1) ORDER BY t.done_at IS NOT NULL, t.pos"), &[&id])?,
            })
        }
        View::Range => {
            let (Some(from), Some(to)) = (&p.from, &p.to) else {
                return invalid("This view needs 'from' and 'to'.");
            };
            let (from, to) = (cx.day(from)?, cx.day(to)?);
            if to < from || (to - from).num_days() > 100 {
                return invalid("Give at most 100 days, the first one first.");
            }
            let range: [&dyn ToSql; 2] = [&day_text(from), &day_text(to)];
            json!({
                "day": today,
                "tasks": select(cx, &format!("WHERE {LIVE} AND t.due_day BETWEEN ?1 AND ?2
                    ORDER BY t.due_day, t.done_at IS NOT NULL, {TODAY_ORDER} LIMIT 2000"), &range)?,
                "deadlines": select(cx, &format!("WHERE {LIVE} AND t.done_at IS NULL
                    AND t.deadline_day BETWEEN ?1 AND ?2 ORDER BY t.deadline_day, t.deadline_time LIMIT 500"), &range)?,
                "repeats": repeat::coming(cx, from, to)?,
            })
        }
        View::Board => board(cx, &need_id()?)?,
        View::Upcoming => json!({
            "tasks": select(cx, &format!("WHERE {LIVE} AND t.done_at IS NULL AND t.due_day > ?1
                ORDER BY t.due_day, t.due_time IS NULL, t.due_time, t.pos LIMIT 1000"), &[&today])?,
        }),
    })
}

/// A board with the tasks its panels ask for.
fn board(cx: &Cx, id: &str) -> Result<Value> {
    let Some(mut board) = entities::board_list(cx)?.into_iter().find(|b| b["id"] == id) else {
        return Err(caliper_protocol::ApiError::new("not_found", format!("No board with id '{id}'.")).into());
    };
    for panel in board["panels"].as_array_mut().into_iter().flatten() {
        let (tags, without) = (panel["tag_ids"].to_string(), panel["without_tag_ids"].to_string());
        let project = panel["project_id"].as_str().map(String::from);
        let (done, order) = match panel["status"].as_str() {
            Some("done") => ("t.done_at IS NOT NULL", "t.done_at DESC"),
            Some("all") => ("1", "t.done_at IS NOT NULL, t.pos"),
            _ => ("t.done_at IS NULL", "t.pos"),
        };
        panel["tasks"] = json!(select(
            cx,
            &format!(
                "WHERE {LIVE} AND t.parent_id IS NULL AND NOT t.backlog AND {done}
                 AND (?3 IS NULL OR t.project_id = ?3)
                 AND NOT EXISTS(SELECT 1 FROM json_each(?1) j WHERE NOT EXISTS(
                     SELECT 1 FROM task_tag x WHERE x.task_id = t.id AND x.tag_id = j.value))
                 AND NOT EXISTS(SELECT 1 FROM task_tag x JOIN json_each(?2) j ON j.value = x.tag_id
                                WHERE x.task_id = t.id)
                 ORDER BY {order} LIMIT 200"
            ),
            &[&tags, &without, &project],
        )?);
    }
    Ok(board)
}

/// Work left and work done today.
fn totals(cx: &Cx) -> Result<Value> {
    let today = day_text(cx.today);
    let spent: i64 = cx.one("SELECT coalesce(sum(ms), 0) FROM time_spent WHERE day = ?1", &[&today])?;
    // Each task counts itself or, when they have estimates, its subtasks.
    let left: i64 = cx.one(
        &format!(
            "WITH leaf AS (
               SELECT s.id, s.estimate_ms FROM task s JOIN task t ON t.id = s.parent_id
               WHERE {LIVE} AND t.due_day = ?1 AND s.done_at IS NULL AND s.deleted_at IS NULL
               UNION
               SELECT t.id, t.estimate_ms FROM task t WHERE {LIVE} AND t.due_day = ?1 AND t.done_at IS NULL
               AND NOT EXISTS(SELECT 1 FROM task s WHERE s.parent_id = t.id AND s.deleted_at IS NULL
                              AND s.estimate_ms > 0))
             SELECT coalesce(sum(max(0, estimate_ms - coalesce(
               (SELECT sum(ms) FROM time_spent x WHERE x.task_id = leaf.id), 0))), 0) FROM leaf"
        ),
        &[&today],
    )?;
    Ok(json!({
        "spent_min": minutes(spent), "left_min": minutes(left),
        "without_break_min": minutes(reminders::without_break(cx)?),
    }))
}

pub fn overview(cx: &Cx, params: Value) -> Result<Value> {
    let _: Empty = input(params)?;
    const SHOWN: usize = 50;
    let mut v = view(cx, json!({ "view": "today" }))?;
    let mut take = |key: &str| {
        let mut list = v[key].take();
        let n = list.as_array().map_or(0, Vec::len);
        if let Some(list) = list.as_array_mut() {
            list.truncate(SHOWN);
        }
        (n, list)
    };
    let ((due_n, due), (late_n, late), (done_n, _)) = (take("tasks"), take("overdue"), take("done"));
    let soon = day_text(cx.today + Days::new(7));
    Ok(json!({
        "now": cx.now.local.format("%Y-%m-%dT%H:%M").to_string(),
        "weekday": weekday_text(crate::calendar::weekday(cx.today)),
        "date_jalali": jalali_text(cx.today),
        "timer": timer::status(cx)?,
        "focus": timer::focus_status(cx)?,
        "today": due, "today_count": due_n,
        "overdue": late, "overdue_count": late_n,
        "done_today_count": done_n,
        "totals": v["totals"],
        "deadlines_in_7_days": select(cx, &format!("WHERE {LIVE} AND t.done_at IS NULL
            AND t.deadline_day <= ?1 ORDER BY t.deadline_day LIMIT 20"), &[&soon])?,
        "lists": entities::lists(cx)?,
    }))
}

fn jalali_text(day: NaiveDate) -> String {
    let (y, m, d) = crate::calendar::Calendar::Jalali.ymd(day);
    format!("{y:04}-{m:02}-{d:02}")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct TargetParams {
    view: Option<String>,
    project: Option<String>,
    tag: Option<String>,
    task: Option<String>,
}

const SCREENS: [&str; 9] =
    ["today", "inbox", "upcoming", "planner", "calendar", "boards", "habits", "stats", "focus"];

/// Turns the names in an `open_app` request into a place in the UI.
pub fn resolve_target(cx: &Cx, params: Value) -> Result<Value> {
    let p: TargetParams = input(params)?;
    let mut out = match (&p.view, &p.project, &p.tag) {
        (None, None, None) => json!({}),
        (Some(v), None, None) if SCREENS.contains(&v.as_str()) => json!({ "view": v }),
        (Some(v), None, None) => {
            return Err(caliper_protocol::ApiError::new("invalid", format!("Unknown view '{v}'."))
                .with_options(SCREENS.map(String::from).to_vec())
                .into())
        }
        (None, Some(name), None) => match cx.find_project(Some(name))? {
            Some(id) => json!({ "view": "project", "id": id }),
            None => json!({ "view": "inbox" }),
        },
        (None, None, Some(name)) => json!({ "view": "tag", "id": cx.find("tag", name)? }),
        _ => return invalid("Give only one of 'view', 'project' and 'tag'."),
    };
    if let Some(task) = &p.task {
        out["task"] = json!(crate::tasks::existing(cx, task)?);
    }
    Ok(out)
}
