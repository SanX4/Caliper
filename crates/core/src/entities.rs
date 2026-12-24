//! Projects, folders, sections, tags, notes, habits and boards. They all take
//! the same create / update / delete / restore request, described by a table
//! of fields instead of code per kind.

use crate::cx::*;
use crate::timer::{minutes, minutes_to_ms};
use crate::views::LIVE;
use caliper_protocol::ApiError;
use chrono::Days;
use rusqlite::types::{ToSql, Value as Sql};
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{json, Map, Value};

#[derive(Clone, Copy)]
enum Field {
    /// Text that must not be empty.
    Text,
    Color,
    Bool,
    Int(i64, i64),
    OneOf(&'static [&'static str]),
    Weekdays,
    /// Name or id of a row in another table; may be null.
    Ref(&'static str),
    /// A boolean stored as the time it was switched on.
    Stamp,
    Panels,
}

struct Kind {
    table: &'static str,
    fields: &'static [(&'static str, &'static str, Field)],
    /// Fields a new one cannot do without.
    required: &'static [&'static str],
    trash: bool,
}

const PROJECT: Kind = Kind {
    table: "project",
    fields: &[
        ("title", "title", Field::Text),
        ("color", "color", Field::Color),
        ("folder", "folder_id", Field::Ref("folder")),
        ("hidden", "hidden", Field::Bool),
        ("archived", "archived_at", Field::Stamp),
    ],
    required: &["title"],
    trash: true,
};
const FOLDER: Kind = Kind {
    table: "folder",
    fields: &[("title", "title", Field::Text), ("parent", "parent_id", Field::Ref("folder"))],
    required: &["title"],
    trash: false,
};
const SECTION: Kind = Kind {
    table: "section",
    fields: &[("title", "title", Field::Text), ("project", "project_id", Field::Ref("project"))],
    required: &["title", "project"],
    trash: false,
};
const TAG: Kind = Kind {
    table: "tag",
    fields: &[("title", "title", Field::Text), ("color", "color", Field::Color)],
    required: &["title"],
    trash: true,
};
const NOTE: Kind = Kind {
    table: "note",
    fields: &[
        ("content", "content", Field::Text),
        ("project", "project_id", Field::Ref("project")),
        ("pinned", "pinned", Field::Bool),
    ],
    required: &["content"],
    trash: true,
};
const HABIT: Kind = Kind {
    table: "habit",
    fields: &[
        ("title", "title", Field::Text),
        ("kind", "kind", Field::OneOf(&["count", "time"])),
        ("goal", "goal", Field::Int(1, 100_000)),
        ("weekdays", "weekdays", Field::Weekdays),
        ("direction", "direction", Field::OneOf(&["build", "avoid"])),
        ("archived", "archived_at", Field::Stamp),
    ],
    required: &["title"],
    trash: true,
};
const BOARD: Kind = Kind {
    table: "board",
    fields: &[
        ("title", "title", Field::Text),
        ("cols", "cols", Field::Int(0, 6)),
        ("panels", "panels", Field::Panels),
    ],
    required: &["title"],
    trash: true,
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Params {
    /// Projects only: also manages "folder" and "section".
    kind: Option<String>,
    create: Vec<Map<String, Value>>,
    update: Vec<Map<String, Value>>,
    delete: Vec<String>,
    restore: Vec<String>,
    /// Habits only.
    log: Vec<HabitLog>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HabitLog {
    habit: String,
    day: Option<String>,
    /// The day's new total. Minutes for time habits.
    value: Option<f64>,
    /// Added to what the day already has.
    add: Option<f64>,
}

pub fn projects(cx: &Cx, params: Value) -> Result<Value> {
    let p: Params = input(params)?;
    let kind = match p.kind.as_deref() {
        None | Some("project") => &PROJECT,
        Some("folder") => &FOLDER,
        Some("section") => &SECTION,
        Some(other) => {
            return Err(ApiError::new("invalid", format!("Unknown kind '{other}'."))
                .with_options(["project", "folder", "section"].map(String::from).to_vec())
                .into())
        }
    };
    let ids = manage(cx, kind, &p)?;
    let mut out = lists(cx)?;
    out["ids"] = json!(ids);
    Ok(out)
}

pub fn tags(cx: &Cx, params: Value) -> Result<Value> {
    let ids = manage(cx, &TAG, &input(params)?)?;
    Ok(json!({ "ids": ids, "tags": tag_list(cx)? }))
}

pub fn notes(cx: &Cx, params: Value) -> Result<Value> {
    let ids = manage(cx, &NOTE, &input(params)?)?;
    let notes = rows(
        cx,
        "SELECT n.id, n.content, n.pinned, n.project_id, p.title AS project FROM note n
         LEFT JOIN project p ON p.id = n.project_id
         WHERE n.deleted_at IS NULL ORDER BY n.pinned DESC, n.pos",
        &[],
    )?;
    Ok(json!({ "ids": ids, "notes": flags(notes, &["pinned"]) }))
}

pub fn boards(cx: &Cx, params: Value) -> Result<Value> {
    let ids = manage(cx, &BOARD, &input(params)?)?;
    Ok(json!({ "ids": ids, "boards": board_list(cx)? }))
}

pub fn board_list(cx: &Cx) -> Result<Vec<Value>> {
    let mut boards =
        rows(cx, "SELECT id, title, cols, panels FROM board WHERE deleted_at IS NULL ORDER BY pos", &[])?;
    for b in &mut boards {
        b["panels"] = serde_json::from_str(b["panels"].as_str().unwrap_or("[]")).unwrap_or(json!([]));
    }
    Ok(boards)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HabitParams {
    id: String,
}

#[derive(serde::Serialize, Deserialize)]
struct Watch {
    habit: String,
    from: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WatchParams {
    /// None stops the watch.
    habit: Option<String>,
}

/// A stopwatch for habits measured in time. Stopping it logs the time.
pub fn habit_watch(cx: &Cx, params: Value) -> Result<Value> {
    let p: WatchParams = input(params)?;
    if let Some(w) = cx.runtime::<Watch>("habit_watch")? {
        let ms = (cx.now.ms - w.from).max(0);
        // Deleted while it ran, or stopped by mistake at once: nothing to log.
        if ms >= 1000 && cx.find("habit", &w.habit).is_ok() {
            let add = ms as f64 / 60_000.0;
            log_habit(cx, &HabitLog { habit: w.habit, day: None, value: None, add: Some(add) })?;
        }
        cx.set_runtime("habit_watch", None::<&()>)?;
    }
    if let Some(name) = &p.habit {
        let habit = cx.find("habit", name)?;
        if !cx.one::<bool>("SELECT kind = 'time' FROM habit WHERE id = ?1", &[&habit])? {
            return invalid("Only habits measured in time have a stopwatch.");
        }
        cx.set_runtime("habit_watch", Some(&Watch { habit, from: cx.now.ms }))?;
    }
    Ok(Value::Null)
}

/// A year of one habit, for a calendar of it.
pub fn habit_year(cx: &Cx, params: Value) -> Result<Value> {
    let p: HabitParams = input(params)?;
    let id = cx.find("habit", &p.id)?;
    let timed: bool = cx.one("SELECT kind = 'time' FROM habit WHERE id = ?1", &[&id])?;
    let days: Map<String, Value> = cx
        .db
        .prepare_cached("SELECT day, value FROM habit_day WHERE habit_id = ?1 AND day > ?2 AND value > 0")?
        .query_map([&id, &day_text(cx.days_ago(371))], |r| {
            let value: i64 = r.get(1)?;
            Ok((r.get(0)?, if timed { json!(minutes(value)) } else { json!(value) }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({ "id": id, "days": days }))
}

pub fn habits(cx: &Cx, params: Value) -> Result<Value> {
    let p: Params = input(params)?;
    let ids = manage(cx, &HABIT, &p)?;
    for entry in &p.log {
        log_habit(cx, entry)?;
    }
    let watch = cx.runtime::<Watch>("habit_watch")?;
    let mut out = json!({ "ids": ids, "habits": habit_list(cx)? });
    if let Some(w) = watch {
        out["watch"] = json!({ "habit": w.habit, "elapsed_ms": cx.now.ms - w.from, "at_ms": cx.now.ms });
    }
    Ok(out)
}

fn log_habit(cx: &Cx, entry: &HabitLog) -> Result<()> {
    let id = cx.find("habit", &entry.habit)?;
    let day = day_text(entry.day.as_deref().map_or(Ok(cx.today), |d| cx.day(d))?);
    let timed: bool = cx.one("SELECT kind = 'time' FROM habit WHERE id = ?1", &[&id])?;
    let unit = |n: f64| -> Result<i64> {
        let size = if timed { minutes_to_ms(n.abs())? } else { n.abs().round() as i64 };
        Ok(if n < 0.0 { -size } else { size })
    };
    let old: i64 = cx
        .maybe("SELECT value FROM habit_day WHERE habit_id = ?1 AND day = ?2", &[&id, &day])?
        .unwrap_or(0);
    let new = match (entry.value, entry.add) {
        (Some(v), None) => unit(v)?,
        (None, Some(v)) => old + unit(v)?,
        _ => return invalid("A habit entry takes either 'value' or 'add'."),
    };
    cx.run(
        "INSERT INTO habit_day VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET value = ?3",
        &[&id, &day, &new.max(0)],
    )?;
    Ok(())
}

fn habit_list(cx: &Cx) -> Result<Vec<Value>> {
    let mut habits = rows(
        cx,
        "SELECT id, title, kind, goal, weekdays, direction, archived_at IS NOT NULL AS archived
         FROM habit WHERE deleted_at IS NULL ORDER BY pos",
        &[],
    )?;
    let since = day_text(cx.days_ago(365));
    for h in &mut habits {
        let days: Vec<(String, i64)> = cx
            .db
            .prepare_cached("SELECT day, value FROM habit_day WHERE habit_id = ?1 AND day > ?2 ORDER BY day")?
            .query_map([h["id"].as_str().unwrap_or_default(), &since], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let timed = h["kind"] == "time";
        let goal = h["goal"].as_i64().unwrap_or(1) * if timed { 60_000 } else { 1 };
        let mask = h["weekdays"].as_i64().unwrap_or(127) as u8;
        let avoid = h["direction"] == "avoid";
        let value = |day: chrono::NaiveDate| {
            let day = day_text(day);
            days.iter().find(|(d, _)| *d == day).map_or(0, |(_, v)| *v)
        };
        let show = |v: i64| if timed { json!(minutes(v)) } else { json!(v) };
        let started = days.first().and_then(|(d, _)| d.parse().ok()).unwrap_or(cx.today);
        let mut streak = 0;
        for back in 0..365u64 {
            let day = cx.today - Days::new(back);
            if day < started {
                break;
            }
            if mask & 1 << crate::calendar::weekday(day) == 0 {
                continue;
            }
            // For habits to avoid, the goal is the first amount that is too much.
            let met = if avoid { value(day) < goal } else { value(day) >= goal };
            match (met, back) {
                (true, _) => streak += 1,
                (false, 0) if !avoid => {} // Today is not over yet.
                _ => break,
            }
        }
        h["today"] = show(value(cx.today));
        h["streak"] = json!(streak);
        h["weekdays"] = json!(weekday_names(mask));
        let recent = day_text(cx.days_ago(30));
        h["last_30_days"] = days
            .iter()
            .filter(|(d, v)| *d > recent && *v > 0)
            .map(|(d, v)| (d.clone(), show(*v)))
            .collect::<Map<_, _>>()
            .into();
    }
    Ok(flags(habits, &["archived"]))
}

/// Applies the request and returns the ids it touched.
fn manage(cx: &Cx, kind: &Kind, p: &Params) -> Result<Vec<String>> {
    let table = kind.table;
    if table != "habit" && !p.log.is_empty() {
        return invalid("'log' is only for habits.");
    }
    if table != "project" && table != "folder" && table != "section" && p.kind.is_some() {
        return invalid("'kind' is only for manage_projects.");
    }
    let mut ids = Vec::new();
    for item in &p.create {
        ids.push(create(cx, kind, item)?);
    }
    for item in &p.update {
        let name = item.get("id").and_then(Value::as_str);
        let Some(name) = name else { return invalid("An update needs an 'id' (a title works too).") };
        let id = lookup(cx, kind, name)?;
        write(cx, kind, &id, item)?;
        ids.push(id);
    }
    for name in &p.delete {
        let id = lookup(cx, kind, name)?;
        remove(cx, kind, &id)?;
        ids.push(id);
    }
    for name in &p.restore {
        if !kind.trash {
            return invalid(format!("A deleted {table} cannot be restored this way. Use undo."));
        }
        let gone = cx
            .db
            .prepare_cached(&format!(
                "SELECT id, {} FROM {table} WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC",
                name_column(table)
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let id = cx.pick(table, name, gone)?;
        cx.run(&format!("UPDATE {table} SET deleted_at = NULL WHERE id = ?1"), &[&id])?;
        ids.push(id);
    }
    Ok(ids)
}

fn name_column(table: &str) -> &'static str {
    if table == "note" {
        "content"
    } else {
        "title"
    }
}

fn lookup(cx: &Cx, kind: &Kind, name: &str) -> Result<String> {
    if kind.table != "note" {
        return cx.find(kind.table, name);
    }
    match cx.maybe("SELECT id FROM note WHERE id = ?1 AND deleted_at IS NULL", &[&name])? {
        Some(id) => Ok(id),
        None => Err(ApiError::new("not_found", format!("No note with id '{name}'.")).into()),
    }
}

fn create(cx: &Cx, kind: &Kind, item: &Map<String, Value>) -> Result<String> {
    let table = kind.table;
    if item.contains_key("id") {
        return invalid(format!("A new {table} gets its own id. To change one, use 'update'."));
    }
    if let Some(missing) = kind.required.iter().find(|f| !item.contains_key(**f)) {
        return invalid(format!("A new {table} needs '{missing}'."));
    }
    if let (true, Some(title)) = (kind.trash, item.get("title").and_then(Value::as_str)) {
        let key = |s: &str| crate::db::normalize(s.trim()).to_lowercase();
        if let Some((id, _)) = cx.titles(table)?.iter().find(|(_, t)| key(t) == key(title)) {
            return Err(ApiError::new(
                "exists",
                format!("There already is a {table} called '{title}' (id {id})."),
            )
            .into());
        }
    }
    let id = cx.id()?;
    let pos: f64 = cx.one(&format!("SELECT coalesce(max(pos), 0) + 1 FROM {table}"), &[])?;
    let now = cx.now.ms;
    match table {
        "folder" => cx.run("INSERT INTO folder(id, title, pos) VALUES (?1, '', ?2)", &[&id, &pos])?,
        "section" => cx.run(
            "INSERT INTO section(id, project_id, title, pos) VALUES (?1, '', '', ?2)",
            &[&id, &pos],
        )?,
        "note" => cx.run(
            "INSERT INTO note(id, content, pos, created_at, updated_at) VALUES (?1, '', ?2, ?3, ?3)",
            &[&id, &pos, &now],
        )?,
        "habit" => cx.run(
            "INSERT INTO habit(id, title, kind, pos, created_at) VALUES (?1, '', 'count', ?2, ?3)",
            &[&id, &pos, &now],
        )?,
        _ => cx.run(
            &format!("INSERT INTO {table}(id, title, pos, created_at) VALUES (?1, '', ?2, ?3)"),
            &[&id, &pos, &now],
        )?,
    };
    write(cx, kind, &id, item)?;
    Ok(id)
}

fn write(cx: &Cx, kind: &Kind, id: &str, item: &Map<String, Value>) -> Result<()> {
    let table = kind.table;
    for (name, value) in item.iter().filter(|(n, _)| *n != "id") {
        if name == "position" {
            place(cx, table, id, value)?;
            continue;
        }
        let Some((_, column, field)) = kind.fields.iter().find(|(n, ..)| n == name) else {
            let names = kind.fields.iter().map(|(n, ..)| *n).chain(["position"]);
            return Err(ApiError::new("invalid", format!("A {table} has no field '{name}'."))
                .with_options(names.map(String::from).collect())
                .into());
        };
        let value = read(cx, name, *field, value)?;
        cx.run(&format!("UPDATE {table} SET {column} = ?2 WHERE id = ?1"), &[&id, &value])?;
    }
    if table == "note" {
        cx.run("UPDATE note SET updated_at = ?2 WHERE id = ?1", &[&id, &cx.now.ms])?;
    }
    if table == "folder" {
        let looped: bool = cx.one(
            "WITH RECURSIVE up(id, n) AS (
               SELECT parent_id, 1 FROM folder WHERE id = ?1
               UNION ALL SELECT f.parent_id, n + 1 FROM folder f JOIN up ON f.id = up.id WHERE n < 50)
             SELECT EXISTS(SELECT 1 FROM up WHERE id = ?1)",
            &[&id],
        )?;
        if looped {
            return invalid("A folder cannot be inside itself.");
        }
    }
    Ok(())
}

fn read(cx: &Cx, name: &str, field: Field, value: &Value) -> Result<Sql> {
    let wrong = |what: &str| invalid(format!("'{name}' must be {what}."));
    Ok(match (field, value) {
        (Field::Text, Value::String(s)) if !s.trim().is_empty() => Sql::Text(s.trim().into()),
        (Field::Text, _) => return wrong("a text that is not empty"),
        (Field::Color | Field::Ref(_), Value::Null) => Sql::Null,
        (Field::Color, Value::String(s))
            if s.len() == 7
                && s.starts_with('#')
                && s[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            Sql::Text(s.to_uppercase())
        }
        (Field::Color, _) => return wrong("a color such as #916B60, or null"),
        (Field::Bool, Value::Bool(b)) => Sql::Integer(*b as i64),
        (Field::Stamp, Value::Bool(b)) => match b {
            true => Sql::Integer(cx.now.ms),
            false => Sql::Null,
        },
        (Field::Bool | Field::Stamp, _) => return wrong("true or false"),
        (Field::Int(low, high), v) => match v.as_i64().filter(|n| (low..=high).contains(n)) {
            Some(n) => Sql::Integer(n),
            None => return wrong(&format!("a whole number from {low} to {high}")),
        },
        (Field::OneOf(options), v) => match v.as_str().filter(|s| options.contains(s)) {
            Some(s) => Sql::Text(s.into()),
            None => return wrong(&format!("one of: {}", options.join(", "))),
        },
        (Field::Weekdays, v) => {
            let names: Vec<String> = serde_json::from_value(v.clone()).unwrap_or_default();
            if names.is_empty() {
                return wrong("a list of weekdays such as [\"mon\", \"wed\"]");
            }
            Sql::Integer(weekday_mask(&names)? as i64)
        }
        (Field::Ref(table), Value::String(s)) => Sql::Text(cx.find(table, s)?),
        (Field::Ref(table), _) => return wrong(&format!("the title or id of a {table}, or null")),
        (Field::Panels, v) => Sql::Text(panels(cx, v)?.to_string()),
    })
}

/// A board column: which tasks it shows.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Panel {
    title: String,
    /// The task has all of these tags. Dropping a task here adds them.
    #[serde(default)]
    tags: Vec<String>,
    /// The task has none of these tags. Dropping a task here removes them.
    #[serde(default)]
    without_tags: Vec<String>,
    project: Option<String>,
    status: Option<String>,
}

fn panels(cx: &Cx, value: &Value) -> Result<Value> {
    let panels: Vec<Panel> = input(value.clone())?;
    let ids = |names: &[String]| {
        names.iter().map(|n| crate::tasks::tag_id(cx, n)).collect::<Result<Vec<_>>>()
    };
    panels
        .iter()
        .map(|p| {
            let status = p.status.as_deref().unwrap_or("open");
            if !matches!(status, "open" | "done" | "all") {
                return invalid("A panel's 'status' must be one of: open, done, all.");
            }
            Ok(json!({
                "title": p.title.trim(),
                "tag_ids": ids(&p.tags)?,
                "without_tag_ids": ids(&p.without_tags)?,
                "project_id": cx.find_project(p.project.as_deref())?,
                "status": status,
            }))
        })
        .collect::<Result<Vec<_>>>()
        .map(Value::from)
}

/// `position` is an index in the list, starting at 0.
fn place(cx: &Cx, table: &str, id: &str, value: &Value) -> Result<()> {
    let Some(at) = value.as_u64() else {
        return invalid("'position' is a place in the list, starting at 0.");
    };
    let live = if matches!(table, "folder" | "section") { "" } else { "WHERE deleted_at IS NULL" };
    let mut ids: Vec<String> = cx.column(&format!("SELECT id FROM {table} {live} ORDER BY pos"), &[])?;
    ids.retain(|i| i != id);
    ids.insert((at as usize).min(ids.len()), id.to_string());
    for (i, id) in ids.iter().enumerate() {
        cx.run(
            &format!("UPDATE {table} SET pos = ?2 WHERE id = ?1 AND pos != ?2"),
            &[id, &(i as f64 + 1.0)],
        )?;
    }
    Ok(())
}

fn remove(cx: &Cx, kind: &Kind, id: &str) -> Result<()> {
    let table = kind.table;
    if kind.trash {
        cx.run(&format!("UPDATE {table} SET deleted_at = ?2 WHERE id = ?1"), &[&id, &cx.now.ms])?;
        if table == "project" {
            let tasks = cx.column::<String>("SELECT id FROM task WHERE project_id = ?1", &[&id])?;
            crate::timer::stop_if_on(cx, &tasks)?;
        }
        return Ok(());
    }
    // What was inside moves up instead of vanishing.
    match table {
        "folder" => {
            let up: Option<String> = cx.one("SELECT parent_id FROM folder WHERE id = ?1", &[&id])?;
            cx.run("UPDATE folder SET parent_id = ?2 WHERE parent_id = ?1", &[&id, &up])?;
            cx.run("UPDATE project SET folder_id = ?2 WHERE folder_id = ?1", &[&id, &up])?;
        }
        "section" => {
            cx.run("UPDATE task SET section_id = NULL WHERE section_id = ?1", &[&id])?;
        }
        _ => {}
    }
    cx.run(&format!("DELETE FROM {table} WHERE id = ?1"), &[&id])?;
    Ok(())
}

/// Rows as JSON objects keyed by column name. Nulls are left out.
fn rows(cx: &Cx, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Value>> {
    let mut stmt = cx.db.prepare_cached(sql)?;
    let names: Vec<String> = stmt.column_names().map(String::from).collect();
    let rows = stmt.query_map(params, |r| {
        let mut out = Map::new();
        for (i, name) in names.iter().enumerate() {
            let value = match r.get::<_, Sql>(i)? {
                Sql::Null => continue,
                Sql::Integer(n) => json!(n),
                Sql::Real(n) => json!(n),
                Sql::Text(s) => json!(s),
                Sql::Blob(_) => continue,
            };
            out.insert(name.clone(), value);
        }
        Ok(Value::Object(out))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Turns 0/1 columns into booleans, leaving out the false ones.
fn flags(mut rows: Vec<Value>, names: &[&str]) -> Vec<Value> {
    for row in rows.iter_mut().filter_map(Value::as_object_mut) {
        for name in names {
            if row.get(*name).and_then(Value::as_i64) == Some(1) {
                row.insert(name.to_string(), json!(true));
            } else {
                row.remove(*name);
            }
        }
    }
    rows
}

pub fn one(cx: &Cx, table: &str, id: &str) -> Result<Value> {
    let row: Option<Value> = cx
        .db
        .query_row(&format!("SELECT id, title, color FROM {table} WHERE id = ?1"), [id], |r| {
            Ok(json!({ "id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?,
                       "color": r.get::<_, Option<String>>(2)? }))
        })
        .optional()?;
    row.ok_or_else(|| ApiError::new("not_found", format!("No {table} with id '{id}'.")).into())
}

pub fn sections(cx: &Cx, project: &str) -> Result<Vec<Value>> {
    rows(cx, "SELECT id, title FROM section WHERE project_id = ?1 ORDER BY pos", &[&project])
}

fn tag_list(cx: &Cx) -> Result<Vec<Value>> {
    rows(
        cx,
        &format!(
            "SELECT g.id, g.title, g.color,
                    (SELECT count(*) FROM task_tag x JOIN task t ON t.id = x.task_id
                     WHERE x.tag_id = g.id AND t.done_at IS NULL AND {LIVE}) AS open
             FROM tag g WHERE g.deleted_at IS NULL ORDER BY g.pos"
        ),
        &[],
    )
}

/// Everything the sidebar shows, and the names an AI can refer to.
pub fn lists(cx: &Cx) -> Result<Value> {
    let open = format!("t.done_at IS NULL AND t.parent_id IS NULL AND {LIVE}");
    let projects = rows(
        cx,
        &format!(
            "SELECT p.id, p.title, p.color, p.folder_id, p.hidden,
                    p.archived_at IS NOT NULL AS archived,
                    (SELECT count(*) FROM task t WHERE t.project_id = p.id AND {open}) AS open
             FROM project p WHERE p.deleted_at IS NULL ORDER BY p.pos"
        ),
        &[],
    )?;
    let inbox: i64 =
        cx.one(&format!("SELECT count(*) FROM task t WHERE t.project_id IS NULL AND {open}"), &[])?;
    let sections = rows(
        cx,
        "SELECT s.id, s.title, s.project_id FROM section s JOIN project p ON p.id = s.project_id
         WHERE p.deleted_at IS NULL ORDER BY s.pos",
        &[],
    )?;
    Ok(json!({
        "inbox_open": inbox,
        "projects": flags(projects, &["hidden", "archived"]),
        "folders": rows(cx, "SELECT id, title, parent_id FROM folder ORDER BY pos", &[])?,
        "sections": sections,
        "tags": tag_list(cx)?,
    }))
}
