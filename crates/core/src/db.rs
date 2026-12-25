//! Database: schema, migrations, and the change capture behind undo.

use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OpenFlags, Result};
use std::path::Path;

/// One entry per schema version, applied in order. Never edit a released one.
const MIGRATIONS: [&str; 3] = [r#"
CREATE TABLE folder(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, parent_id TEXT, pos REAL NOT NULL
);
CREATE TABLE project(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, color TEXT, folder_id TEXT, pos REAL NOT NULL,
  hidden INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL,
  archived_at INTEGER, deleted_at INTEGER
);
CREATE TABLE section(
  id TEXT PRIMARY KEY, project_id TEXT NOT NULL, title TEXT NOT NULL, pos REAL NOT NULL
);
CREATE TABLE tag(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, color TEXT, pos REAL NOT NULL,
  created_at INTEGER NOT NULL, deleted_at INTEGER
);
-- Dates and times are local wall-clock values: a task at 10:00 stays at 10:00.
-- A *_time is only set together with its *_day. No project means the inbox.
CREATE TABLE task(
  id TEXT PRIMARY KEY, parent_id TEXT, project_id TEXT, section_id TEXT,
  title TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '',
  done_at INTEGER, done_day TEXT,
  priority INTEGER NOT NULL DEFAULT 0, estimate_ms INTEGER NOT NULL DEFAULT 0,
  due_day TEXT, due_time TEXT, remind_min INTEGER,
  deadline_day TEXT, deadline_time TEXT,
  backlog INTEGER NOT NULL DEFAULT 0, pos REAL NOT NULL, today_pos REAL,
  repeat_id TEXT, repeat_day TEXT,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
  archived_at INTEGER, deleted_at INTEGER
);
CREATE INDEX task_parent ON task(parent_id);
CREATE INDEX task_project ON task(project_id);
CREATE INDEX task_due ON task(due_day);
CREATE INDEX task_done ON task(done_day);
CREATE TABLE task_tag(
  task_id TEXT NOT NULL, tag_id TEXT NOT NULL, pos INTEGER NOT NULL,
  PRIMARY KEY(task_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX task_tag_tag ON task_tag(tag_id);
CREATE TABLE attachment(
  id TEXT PRIMARY KEY, task_id TEXT NOT NULL, title TEXT NOT NULL, path TEXT NOT NULL,
  pos REAL NOT NULL
);
CREATE INDEX attachment_task ON attachment(task_id);
CREATE TABLE time_spent(
  task_id TEXT NOT NULL, day TEXT NOT NULL, ms INTEGER NOT NULL,
  PRIMARY KEY(task_id, day)
) WITHOUT ROWID;
CREATE INDEX time_spent_day ON time_spent(day);
-- `template` holds what every new copy starts with, as JSON.
CREATE TABLE repeat_cfg(
  id TEXT PRIMARY KEY, title TEXT NOT NULL,
  cycle TEXT NOT NULL, every INTEGER NOT NULL DEFAULT 1, weekdays INTEGER NOT NULL DEFAULT 0,
  month_week INTEGER, month_weekday INTEGER, month_last_day INTEGER NOT NULL DEFAULT 0,
  start_day TEXT NOT NULL, until_day TEXT, last_created_day TEXT,
  from_completion INTEGER NOT NULL DEFAULT 0, fall_behind TEXT NOT NULL DEFAULT 'keep',
  paused INTEGER NOT NULL DEFAULT 0, resume_day TEXT,
  skipped TEXT NOT NULL DEFAULT '[]', template TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL, deleted_at INTEGER
);
CREATE TABLE note(
  id TEXT PRIMARY KEY, project_id TEXT, content TEXT NOT NULL,
  pinned INTEGER NOT NULL DEFAULT 0, pos REAL NOT NULL,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER
);
-- kind: count or time. direction: build or avoid.
CREATE TABLE habit(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, kind TEXT NOT NULL, goal INTEGER NOT NULL DEFAULT 1,
  weekdays INTEGER NOT NULL DEFAULT 127, direction TEXT NOT NULL DEFAULT 'build',
  pos REAL NOT NULL, created_at INTEGER NOT NULL, archived_at INTEGER, deleted_at INTEGER
);
CREATE TABLE habit_day(
  habit_id TEXT NOT NULL, day TEXT NOT NULL, value INTEGER NOT NULL,
  PRIMARY KEY(habit_id, day)
) WITHOUT ROWID;
CREATE TABLE board(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, panels TEXT NOT NULL DEFAULT '[]',
  pos REAL NOT NULL, created_at INTEGER NOT NULL, deleted_at INTEGER
);
CREATE TABLE setting(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE focus_session(
  id INTEGER PRIMARY KEY, day TEXT NOT NULL, at INTEGER NOT NULL, mode TEXT NOT NULL,
  ms INTEGER NOT NULL, task_id TEXT
);
CREATE INDEX focus_session_day ON focus_session(day);
-- Running timer and focus session. Kept apart because undo must not touch it.
CREATE TABLE runtime(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

CREATE TABLE change_set(
  id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL,
  actor_kind TEXT NOT NULL, actor_name TEXT NOT NULL,
  method TEXT NOT NULL, items TEXT NOT NULL,
  request_key TEXT UNIQUE, response TEXT,
  undoes INTEGER, undone_by INTEGER
);
CREATE TABLE change_row(
  id INTEGER PRIMARY KEY, set_id INTEGER NOT NULL REFERENCES change_set(id) ON DELETE CASCADE,
  tbl TEXT NOT NULL, key TEXT NOT NULL, before TEXT, after TEXT
);
CREATE INDEX change_row_set ON change_row(set_id);
"#, r#"
-- Panels next to each other; 0 for all of them.
ALTER TABLE board ADD COLUMN cols INTEGER NOT NULL DEFAULT 0;
-- What was written down at the end of a day. mood: 1 to 5.
CREATE TABLE day_log(
  day TEXT PRIMARY KEY, mood INTEGER, note TEXT NOT NULL DEFAULT ''
) WITHOUT ROWID;
"#, r#"
-- For other devices, see sync.rs. Empty until one is connected.
-- stamps: when each field last changed. gone: when the row was deleted.
-- src: the device that has it just like this.
CREATE TABLE sync_row(
  tbl TEXT NOT NULL, key TEXT NOT NULL, stamps TEXT NOT NULL, gone INTEGER NOT NULL,
  seq INTEGER NOT NULL, src TEXT, PRIMARY KEY(tbl, key)
) WITHOUT ROWID;
CREATE INDEX sync_row_seq ON sync_row(seq);
CREATE TABLE sync_set(
  uid TEXT PRIMARY KEY, set_id INTEGER NOT NULL UNIQUE REFERENCES change_set(id) ON DELETE CASCADE,
  stamp INTEGER NOT NULL, undone INTEGER NOT NULL, seq INTEGER NOT NULL, src TEXT
) WITHOUT ROWID;
-- Numbers given one after another would mean different sessions elsewhere.
UPDATE OR IGNORE focus_session SET id = at;
"#];

/// Tables whose changes can be undone.
pub const TRACKED: [&str; 15] = [
    "folder", "project", "section", "tag", "task", "task_tag", "attachment", "time_spent",
    "repeat_cfg", "note", "habit", "habit_day", "board", "setting",
    "day_log",
];

/// Tables that devices have in common.
pub const SYNCED: [&str; 16] = [
    "folder", "project", "section", "tag", "task", "task_tag", "attachment", "time_spent",
    "repeat_cfg", "note", "habit", "habit_day", "board", "setting",
    "day_log", "focus_session",
];

pub const NEWEST: u16 = MIGRATIONS.len() as u16;

pub fn version(db: &Connection) -> Result<u16> {
    db.query_row("PRAGMA user_version", [], |r| r.get(0))
}

/// `outdated` is called before a database of an earlier version is changed.
pub fn open(path: &Path, outdated: impl FnOnce(&Connection)) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags)?;
    if (1..NEWEST).contains(&version(&db)?) {
        outdated(&db);
    }
    prepare(db)
}

pub fn open_in_memory() -> Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut db: Connection) -> Result<Connection> {
    db.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -1024;
         PRAGMA journal_size_limit = 1048576;",
    )?;
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    // Search text: same letters whichever keyboard typed them.
    db.create_scalar_function("norm", 1, flags, |ctx| {
        Ok(normalize(&ctx.get::<String>(0)?))
    })?;
    migrate(&mut db)?;
    capture_changes(&db)?;
    Ok(db)
}

pub fn normalize(text: &str) -> String {
    text.chars().map(crate::quick_add::normalize).collect()
}

fn migrate(db: &mut Connection) -> Result<()> {
    let version = version(db)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version.into()) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
        tx.commit()?;
    }
    Ok(())
}

pub fn columns(db: &Connection, table: &str) -> Result<Vec<(String, bool)>> {
    db.prepare_cached("SELECT name, pk > 0 FROM pragma_table_info(?1)")?
        .query_map([table], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

/// Temporary triggers copy every row change into `change_log`: those that can be
/// undone, and the rest too when other devices have to hear of it. They are built
/// from the schema on each start, so no statement can forget to log itself.
fn capture_changes(db: &Connection) -> Result<()> {
    let mut sql = String::from(
        "CREATE TEMP TABLE change_log(
           id INTEGER PRIMARY KEY, tbl TEXT, key TEXT, before TEXT, after TEXT, undo INTEGER);
         CREATE TEMP TABLE capture(is_on INTEGER, others INTEGER);
         INSERT INTO capture VALUES (0, 0);",
    );
    for table in SYNCED {
        let undo = if TRACKED.contains(&table) { "(SELECT is_on FROM capture)" } else { "0" };
        let cols = columns(db, table)?;
        let object = |row: &str, keys_only: bool| {
            let fields: Vec<String> = cols
                .iter()
                .filter(|(_, pk)| *pk || !keys_only)
                .map(|(c, _)| format!("'{c}', {row}.{c}"))
                .collect();
            format!("json_object({})", fields.join(", "))
        };
        for (event, key_row, before, after) in [
            ("INSERT", "NEW", "NULL".to_string(), object("NEW", false)),
            ("UPDATE", "OLD", object("OLD", false), object("NEW", false)),
            ("DELETE", "OLD", object("OLD", false), "NULL".to_string()),
        ] {
            sql += &format!(
                "CREATE TEMP TRIGGER log_{table}_{event} AFTER {event} ON main.{table}
                 WHEN (SELECT is_on OR others FROM capture) BEGIN
                   INSERT INTO change_log(tbl, key, before, after, undo)
                   VALUES ('{table}', {key}, {before}, {after}, {undo});
                 END;",
                key = object(key_row, true),
            );
        }
    }
    db.execute_batch(&sql)
}
