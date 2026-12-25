//! Records what each request changed, and takes it back.

use crate::cx::{Cx, Error, Result};
use crate::db::columns;
use caliper_protocol::{ActorKind, ApiError};
use rusqlite::types::Value as Sql;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Map, Value};

const KEEP_DAYS: i64 = 60;
const MAX_ITEMS: usize = 50;

pub(crate) struct Row {
    pub table: String,
    pub key: Map<String, Value>,
    /// The key as the database writes it.
    pub key_text: String,
    pub before: Option<Map<String, Value>>,
    pub after: Option<Map<String, Value>>,
}

/// One thing a request touched, in a form people can read.
#[derive(Debug, Clone, Serialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    action: &'static str,
    title: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fields: Vec<String>,
}

pub(crate) fn object(text: &str) -> Map<String, Value> {
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn text(map: &Map<String, Value>) -> String {
    Value::Object(map.clone()).to_string()
}

/// Not worth showing, and no reason to refuse an undo.
fn is_bookkeeping(field: &str) -> bool {
    matches!(field, "updated_at" | "pos" | "today_pos")
}

/// The captured changes, merged so that each row appears once. `all`: also those
/// that cannot be undone.
pub(crate) fn collect(db: &Connection, all: bool) -> rusqlite::Result<Vec<Row>> {
    let mut rows: Vec<Row> = Vec::new();
    let mut index = std::collections::HashMap::new();
    let mut stmt = db.prepare_cached("SELECT tbl, key, before, after FROM change_log WHERE undo OR ?1 ORDER BY id")?;
    let mut found = stmt.query([all])?;
    while let Some(r) = found.next()? {
        let (table, key): (String, String) = (r.get(0)?, r.get(1)?);
        let before: Option<String> = r.get(2)?;
        let after: Option<String> = r.get(3)?;
        let after = after.as_deref().map(object);
        match index.get(&(table.clone(), key.clone())) {
            Some(&i) => {
                let row: &mut Row = &mut rows[i];
                row.after = after;
            }
            None => {
                index.insert((table.clone(), key.clone()), rows.len());
                rows.push(Row {
                    table,
                    key: object(&key),
                    key_text: key,
                    before: before.as_deref().map(object),
                    after,
                });
            }
        }
    }
    rows.retain(|r| r.before != r.after);
    Ok(rows)
}

fn describe(db: &Connection, rows: &[Row]) -> rusqlite::Result<Vec<Item>> {
    let mut items: Vec<Item> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for row in rows {
        // Rows that belong to a task or habit are shown as a change to it.
        let owner = ["task_id", "habit_id"].iter().find_map(|k| {
            let map = row.after.as_ref().or(row.before.as_ref())?;
            Some((k.trim_end_matches("_id"), map.get(*k)?.as_str()?.to_string()))
        });
        let (kind, id, action, title, fields) = match owner {
            Some((kind, id)) => {
                let field = match row.table.as_str() {
                    "task_tag" => "tags",
                    "attachment" => "attachments",
                    _ => "time",
                };
                let title = db
                    .query_row(&format!("SELECT title FROM {kind} WHERE id = ?1"), [&id], |r| r.get(0))
                    .optional()?
                    .unwrap_or_default();
                (kind, id, "updated", title, vec![field.to_string()])
            }
            None => {
                let map = row.after.as_ref().or(row.before.as_ref()).expect("one side is set");
                let get = |k: &str| map.get(k).and_then(Value::as_str);
                let id = get("id").or(get("key")).or(get("day")).unwrap_or_default().to_string();
                let title = get("title").or(get("content")).or(get("key")).or(get("day")).unwrap_or_default();
                let (action, fields) = action(row);
                (row.table.as_str(), id, action, title.chars().take(80).collect(), fields)
            }
        };
        match index.get(&(kind.to_string(), id.clone())) {
            Some(&i) => {
                let item: &mut Item = &mut items[i];
                item.fields.extend(fields.into_iter().filter(|_| item.action == "updated"));
            }
            None => {
                index.insert((kind.to_string(), id.clone()), items.len());
                items.push(Item { kind: kind.into(), id, action, title, fields });
            }
        }
    }
    for item in &mut items {
        item.fields.dedup();
    }
    // Reordering alone is still worth a line, but only when nothing else is.
    if items.iter().any(|i| i.action != "moved") {
        items.retain(|i| i.action != "moved");
    }
    Ok(items)
}

fn action(row: &Row) -> (&'static str, Vec<String>) {
    let (before, after) = match (&row.before, &row.after) {
        (None, _) => return ("created", vec![]),
        (_, None) => return ("removed", vec![]),
        (Some(b), Some(a)) => (b, a),
    };
    let flipped = |k: &str| match (before.get(k), after.get(k)) {
        (Some(Value::Null), Some(v)) if !v.is_null() => Some(true),
        (Some(v), Some(Value::Null)) if !v.is_null() => Some(false),
        _ => None,
    };
    for (field, on, off) in [
        ("deleted_at", "deleted", "restored"),
        ("archived_at", "archived", "unarchived"),
        ("done_at", "completed", "reopened"),
    ] {
        match flipped(field) {
            Some(true) => return (on, vec![]),
            Some(false) => return (off, vec![]),
            None => {}
        }
    }
    let fields: Vec<String> =
        changed(before, after).into_iter().filter(|f| !is_bookkeeping(f)).collect();
    (if fields.is_empty() { "moved" } else { "updated" }, fields)
}

fn changed(before: &Map<String, Value>, after: &Map<String, Value>) -> Vec<String> {
    after.iter().filter(|(k, v)| before.get(*k) != Some(v)).map(|(k, _)| k.clone()).collect()
}

/// Stores the captured changes as one undoable step. Returns its id and a
/// readable list of what changed, or `None` if nothing did.
pub fn commit(
    cx: &Cx,
    method: &str,
    request_key: Option<&str>,
    response: &Value,
    undoes: Option<i64>,
) -> Result<Option<(i64, Value)>> {
    let db = cx.db;
    let rows = collect(db, false)?;
    if rows.is_empty() && request_key.is_none() {
        return Ok(None);
    }
    let items = describe(db, &rows)?;
    let shown = json!({ "count": items.len(), "items": &items[..items.len().min(MAX_ITEMS)] });
    db.execute(
        "INSERT INTO change_set(at, actor_kind, actor_name, method, items, request_key, response, undoes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            cx.now.ms,
            kind_text(cx.actor.kind),
            cx.actor.name,
            method,
            shown.to_string(),
            request_key,
            request_key.map(|_| response.to_string()),
            undoes
        ],
    )?;
    let id = db.last_insert_rowid();
    let mut insert = db.prepare_cached(
        "INSERT INTO change_row(set_id, tbl, key, before, after) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for row in &rows {
        let (mut before, mut after) = (row.before.clone(), row.after.clone());
        if let (Some(b), Some(a)) = (&mut before, &mut after) {
            let fields = changed(b, a);
            b.retain(|k, _| fields.contains(k));
            a.retain(|k, _| fields.contains(k));
        }
        insert.execute(params![
            id,
            row.table,
            text(&row.key),
            before.as_ref().map(text),
            after.as_ref().map(text)
        ])?;
    }
    Ok((!rows.is_empty()).then_some((id, shown)))
}

pub fn kind_text(kind: ActorKind) -> &'static str {
    match kind {
        ActorKind::User => "user",
        ActorKind::Ai => "ai",
        ActorKind::Cli => "cli",
        ActorKind::System => "system",
    }
}

pub fn earlier_response(db: &Connection, key: &str) -> rusqlite::Result<Option<Value>> {
    let text: Option<Option<String>> = db
        .query_row("SELECT response FROM change_set WHERE request_key = ?1", [key], |r| r.get(0))
        .optional()?;
    Ok(text.map(|t| t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)))
}

fn sql(value: &Value) -> Sql {
    match value {
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Integer(*b as i64),
        Value::Number(n) => match n.as_i64() {
            Some(i) => Sql::Integer(i),
            None => Sql::Real(n.as_f64().unwrap_or_default()),
        },
        Value::String(s) => Sql::Text(s.clone()),
        other => Sql::Text(other.to_string()),
    }
}

fn where_key(key: &Map<String, Value>) -> (String, Vec<Sql>) {
    let parts: Vec<String> = key.keys().map(|k| format!("{k} = ?")).collect();
    (parts.join(" AND "), key.values().map(sql).collect())
}

pub(crate) fn current(db: &Connection, table: &str, key: &Map<String, Value>) -> rusqlite::Result<Option<Map<String, Value>>> {
    let cols: Vec<String> =
        columns(db, table)?.iter().map(|(c, _)| format!("'{c}', {c}")).collect();
    let (cond, values) = where_key(key);
    let sql = format!("SELECT json_object({}) FROM {table} WHERE {cond}", cols.join(", "));
    let row: Option<String> =
        db.query_row(&sql, rusqlite::params_from_iter(values), |r| r.get(0)).optional()?;
    Ok(row.as_deref().map(object))
}

/// Makes a row like this one, or removes it. Returns nothing if it was so, and
/// otherwise whether the row is new.
pub(crate) fn put(
    db: &Connection,
    table: &str,
    key: &Map<String, Value>,
    row: Option<&Map<String, Value>>,
) -> rusqlite::Result<Option<bool>> {
    let old = current(db, table, key)?;
    if old.as_ref() == row {
        return Ok(None);
    }
    let (cond, keys) = where_key(key);
    let Some(row) = row else {
        db.prepare_cached(&format!("DELETE FROM {table} WHERE {cond}"))?.execute(rusqlite::params_from_iter(keys))?;
        return Ok(Some(false));
    };
    // Only what this version of the table has.
    let names: Vec<String> = columns(db, table)?.into_iter().map(|(c, _)| c).filter(|c| row.contains_key(c)).collect();
    if let Some(old) = old {
        let names: Vec<&String> = names.iter().filter(|n| old.get(*n) != row.get(*n)).collect();
        if names.is_empty() {
            return Ok(None);
        }
        let sets: Vec<String> = names.iter().map(|n| format!("{n} = ?")).collect();
        db.prepare_cached(&format!("UPDATE {table} SET {} WHERE {cond}", sets.join(", ")))?
            .execute(rusqlite::params_from_iter(names.iter().map(|n| sql(&row[*n])).chain(keys)))?;
        return Ok(Some(false));
    }
    let marks = vec!["?"; names.len()].join(", ");
    db.prepare_cached(&format!("INSERT INTO {table}({}) VALUES ({marks})", names.join(", ")))?
        .execute(rusqlite::params_from_iter(names.iter().map(|n| sql(&row[n]))))?;
    Ok(Some(true))
}

/// Whether live rows from elsewhere still hang on a row about to be removed.
fn in_use(db: &Connection, table: &str, id: &str) -> rusqlite::Result<bool> {
    let queries: &[&str] = match table {
        "task" => &[
            "SELECT 1 FROM task WHERE parent_id = ?1",
            "SELECT 1 FROM time_spent WHERE task_id = ?1",
        ],
        "project" => &[
            "SELECT 1 FROM task WHERE project_id = ?1",
            "SELECT 1 FROM note WHERE project_id = ?1",
        ],
        "folder" => &["SELECT 1 FROM project WHERE folder_id = ?1"],
        "section" => &["SELECT 1 FROM task WHERE section_id = ?1"],
        "tag" => &["SELECT 1 FROM task_tag WHERE tag_id = ?1"],
        "repeat_cfg" => &["SELECT 1 FROM task WHERE repeat_id = ?1"],
        "habit" => &["SELECT 1 FROM habit_day WHERE habit_id = ?1"],
        _ => &[],
    };
    for q in queries {
        if db.prepare_cached(q)?.exists([id])? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Which change an undo request means.
pub enum Pick {
    Id(i64),
    /// The newest one by the same kind of actor.
    Latest,
    /// The newest undo that can itself be undone.
    LatestUndo,
}

/// Takes a change back. A field somebody changed again since then keeps its
/// newer value and is reported in `kept`.
pub fn undo(cx: &Cx, pick: Pick) -> Result<(i64, Value)> {
    let db = cx.db;
    let kind = kind_text(cx.actor.kind);
    let target: Option<(i64, Option<i64>, String, Option<i64>)> = {
        let base = "SELECT s.id, s.undoes, s.items, s.undone_by FROM change_set s WHERE";
        let has_rows = "EXISTS(SELECT 1 FROM change_row r WHERE r.set_id = s.id)";
        let read = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
        match pick {
            Pick::Id(id) => db.query_row(&format!("{base} s.id = ?1"), [id], read),
            Pick::Latest => db.query_row(
                &format!("{base} s.actor_kind = ?1 AND s.undoes IS NULL AND s.undone_by IS NULL
                          AND {has_rows} ORDER BY s.id DESC LIMIT 1"),
                [kind],
                read,
            ),
            // Only while nothing new was done since, as in any editor.
            Pick::LatestUndo => db.query_row(
                &format!("{base} s.actor_kind = ?1 AND s.undone_by IS NULL
                          AND EXISTS(SELECT 1 FROM change_set o WHERE o.id = s.undoes AND o.undoes IS NULL)
                          AND NOT EXISTS(SELECT 1 FROM change_set n WHERE n.id > s.id
                                         AND n.actor_kind = ?1 AND n.undoes IS NULL)
                          ORDER BY s.id DESC LIMIT 1"),
                [kind],
                read,
            ),
        }
        .optional()?
    };
    let Some((id, undoes, items, undone_by)) = target else {
        return Err(ApiError::new("nothing_to_undo", "There is nothing to undo.").into());
    };
    if undone_by.is_some() {
        return Err(ApiError::new("already_undone", "This change has already been undone.").into());
    }

    let rows: Vec<Row> = db
        .prepare("SELECT tbl, key, before, after FROM change_row WHERE set_id = ?1 ORDER BY id DESC")?
        .query_map([id], |r| {
            Ok(Row {
                table: r.get(0)?,
                key: object(&r.get::<_, String>(1)?),
                key_text: String::new(),
                before: r.get::<_, Option<String>>(2)?.as_deref().map(object),
                after: r.get::<_, Option<String>>(3)?.as_deref().map(object),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut kept = Vec::new();
    // Removals go last, once nothing restored here points at them any more, and
    // among them tasks go before the projects, tags and rules they refer to.
    let (mut created, others): (Vec<_>, Vec<_>) = rows.iter().partition(|r| r.before.is_none());
    created.sort_by_key(|r| match r.table.as_str() {
        "task_tag" | "attachment" | "time_spent" | "habit_day" => 0,
        "task" => 1,
        _ => 2,
    });
    for row in others.into_iter().chain(created) {
        revert(cx, row, &mut kept)?;
    }
    db.execute("UPDATE change_set SET undone_by = -1 WHERE id = ?1", [id])?;
    if let Some(original) = undoes {
        db.execute("UPDATE change_set SET undone_by = NULL WHERE id = ?1", [original])?;
    }
    let changes: Value = serde_json::from_str(&items).unwrap_or(Value::Null);
    Ok((id, json!({ "undone": { "change_id": id, "changes": changes }, "kept": kept })))
}

fn revert(cx: &Cx, row: &Row, kept: &mut Vec<Value>) -> Result<()> {
    let db = cx.db;
    let table = row.table.as_str();
    let now = current(db, table, &row.key)?;
    let (cond, key) = where_key(&row.key);
    let mut keep = |fields: Vec<String>, reason: &str| {
        let map = now.as_ref().or(row.before.as_ref()).or(row.after.as_ref());
        let title = map.and_then(|m| m.get("title")).cloned().unwrap_or(Value::Null);
        kept.push(json!({ "type": table, "id": row.key.get("id"), "title": title,
                          "fields": fields, "reason": reason }));
    };

    // Time adds up, so take back only this change's share of it.
    if table == "time_spent" {
        let ms = |m: &Option<Map<String, Value>>| {
            m.as_ref().and_then(|m| m.get("ms")).and_then(Value::as_i64).unwrap_or(0)
        };
        let left = (ms(&now) - (ms(&row.after) - ms(&row.before))).max(0);
        return set_time(cx, &row.key, left);
    }

    match (&row.before, &row.after, &now) {
        (None, _, None) => {}
        (None, Some(after), Some(now)) => {
            let id = row.key.get("id").and_then(Value::as_str).unwrap_or_default();
            let edited = changed(after, now).iter().any(|f| !is_bookkeeping(f) && f != "last_created_day");
            if !edited && !in_use(db, table, id)? {
                db.execute(&format!("DELETE FROM {table} WHERE {cond}"), rusqlite::params_from_iter(key))?;
            } else if matches!(table, "project" | "tag" | "folder" | "section" | "habit" | "repeat_cfg") {
                keep(vec![], "in use or changed since");
            } else if now.contains_key("deleted_at") {
                // Somebody worked on it meanwhile: the trash is safer.
                db.execute(
                    &format!("UPDATE {table} SET deleted_at = ? WHERE {cond}"),
                    rusqlite::params_from_iter(std::iter::once(Sql::Integer(cx.now.ms)).chain(key)),
                )?;
            } else {
                keep(vec![], "changed since");
            }
        }
        (Some(before), None, None) => {
            let names: Vec<&str> = before.keys().map(String::as_str).collect();
            let marks = vec!["?"; names.len()].join(", ");
            db.execute(
                &format!("INSERT INTO {table}({}) VALUES ({marks})", names.join(", ")),
                rusqlite::params_from_iter(before.values().map(sql)),
            )?;
        }
        (Some(_), None, Some(_)) => keep(vec![], "exists again"),
        (Some(_), Some(_), None) => keep(vec![], "no longer exists"),
        (Some(before), Some(after), Some(now)) => {
            let (same, newer): (Vec<_>, Vec<_>) =
                before.keys().partition(|f| is_bookkeeping(f) || now.get(*f) == after.get(*f));
            let newer: Vec<String> = newer.into_iter().cloned().collect();
            if !newer.is_empty() {
                keep(newer, "changed since");
            }
            if same.is_empty() {
                return Ok(());
            }
            let sets: Vec<String> = same.iter().map(|f| format!("{f} = ?")).collect();
            let value = |f: &String| match f.as_str() {
                "updated_at" => Sql::Integer(cx.now.ms),
                _ => sql(&before[f]),
            };
            db.execute(
                &format!("UPDATE {table} SET {} WHERE {cond}", sets.join(", ")),
                rusqlite::params_from_iter(same.iter().map(|f| value(f)).chain(key)),
            )?;
        }
        (None, None, _) => return Err(Error::Api(ApiError::new("database", "Damaged history."))),
    }
    Ok(())
}

fn set_time(cx: &Cx, key: &Map<String, Value>, ms: i64) -> Result<()> {
    let (cond, values) = where_key(key);
    if ms == 0 {
        let sql = format!("DELETE FROM time_spent WHERE {cond}");
        cx.db.execute(&sql, rusqlite::params_from_iter(values))?;
    } else {
        cx.db.execute(
            "INSERT INTO time_spent(task_id, day, ms) VALUES (?1, ?2, ?3)
             ON CONFLICT DO UPDATE SET ms = ?3",
            params![sql(&key["task_id"]), sql(&key["day"]), ms],
        )?;
    }
    Ok(())
}

pub fn link_undo(db: &Connection, undone: i64, by: i64) -> rusqlite::Result<()> {
    db.execute("UPDATE change_set SET undone_by = ?2 WHERE id = ?1", [undone, by])?;
    Ok(())
}

pub fn list(cx: &Cx, only_ai: bool, limit: u32) -> Result<Value> {
    let filter = if only_ai { "actor_kind = 'ai'" } else { "actor_kind != 'system'" };
    let sql = format!(
        "SELECT id, at, actor_kind, actor_name, method, items, undone_by IS NOT NULL, undoes
         FROM change_set s WHERE {filter} AND EXISTS(SELECT 1 FROM change_row r WHERE r.set_id = s.id)
         ORDER BY id DESC LIMIT ?1"
    );
    let rows: Vec<Value> = cx
        .db
        .prepare_cached(&sql)?
        .query_map([limit.min(200)], |r| {
            let mut out = json!({
                "change_id": r.get::<_, i64>(0)?,
                "at": crate::cx::local_text(cx, r.get(1)?),
                "by": r.get::<_, String>(3)?,
                "by_kind": r.get::<_, String>(2)?,
                "action": r.get::<_, String>(4)?,
                "changes": serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or(Value::Null),
                "undone": r.get::<_, bool>(6)?,
            });
            if let Some(id) = r.get::<_, Option<i64>>(7)? {
                out["undoes"] = json!(id);
            }
            Ok(out)
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({ "changes": rows }))
}

pub fn prune(db: &Connection, now_ms: i64) -> rusqlite::Result<usize> {
    db.execute("DELETE FROM change_set WHERE at < ?1", [now_ms - KEEP_DAYS * 86_400_000])
}
