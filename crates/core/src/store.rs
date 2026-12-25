//! The one door to the data. Every request, whoever sends it, is a method name
//! with JSON parameters, and every change runs in a transaction that is
//! recorded for undo.

use crate::cx::{input, invalid, logical_day, Cx, Error, Now, Result};
use crate::history::{self, Pick};
use crate::settings::{self, Settings};
use crate::reminders::{self, Tick};
use crate::backup::{self, Backup, Kind};
use crate::{db, entities, import, quick_add, repeat, sync, tasks, timer, views};
use caliper_protocol::{Actor, ActorKind, ApiError};
use chrono::{Local, NaiveDate, NaiveDateTime};
use rusqlite::{Connection, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub type Clock = Box<dyn Fn() -> Now + Send>;

pub fn system_clock() -> Clock {
    Box::new(|| {
        let now = Local::now();
        Now { ms: now.timestamp_millis(), local: now.naive_local() }
    })
}

pub struct Store {
    pub(crate) db: Connection,
    clock: Clock,
    settings: Settings,
    /// The day repeating tasks were last created for.
    prepared: Option<NaiveDate>,
    /// None for a database in memory.
    path: Option<PathBuf>,
    /// The copy that took the place of a database that could not be read.
    recovered: Option<Backup>,
    /// See [`Cx::unattended`].
    unattended: bool,
}

/// What a request did, for telling the UI.
#[derive(Debug, Clone)]
pub struct Change {
    /// Absent when there is nothing to undo, as with the timer.
    pub id: Option<i64>,
    pub items: Value,
}

#[derive(Debug)]
pub struct Reply {
    pub value: Value,
    pub change: Option<Change>,
}

type Handler = fn(&Cx, Value) -> Result<Value>;

fn reader(method: &str) -> Option<Handler> {
    Some(match method {
        "get_overview" => views::overview,
        "get_view" => views::view,
        "search_tasks" => views::search,
        "get_task" => views::get_task,
        "get_lists" => |cx, _| entities::lists(cx),
        "get_report" => timer::report,
        "get_worklog" => timer::worklog,
        "get_habit" => entities::habit_year,
        "list_ai_changes" => |cx, p| list_changes(cx, p, true),
        "list_changes" => |cx, p| list_changes(cx, p, false),
        "parse_quick_add" => parse_quick_add,
        "resolve_target" => views::resolve_target,
        "get_settings" => |cx, _| Ok(json!(cx.settings)),
        _ => return None,
    })
}

fn writer(method: &str) -> Option<Handler> {
    Some(match method {
        "add_tasks" => tasks::add,
        "update_tasks" => tasks::update,
        "delete_tasks" => tasks::delete,
        "restore_tasks" => tasks::restore,
        "archive_done" => |cx, _| tasks::archive_done(cx),
        "timer" => timer::command,
        "focus" => timer::focus,
        "manage_projects" => entities::projects,
        "manage_tags" => entities::tags,
        "manage_notes" => entities::notes,
        "manage_habits" => entities::habits,
        "manage_boards" => entities::boards,
        _ => return None,
    })
}

/// These both ask and act. Asking must not count as a change: the window reads
/// its data again after every change, this included.
fn only_asks(method: &str, params: &Value) -> bool {
    match method {
        "timer" | "focus" => params.get("action").is_none_or(|action| action == "status"),
        _ if method.starts_with("manage_") => ["create", "update", "delete", "restore", "log"]
            .iter()
            .all(|act| params.get(act).is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))),
        _ => false,
    }
}

/// Left to the person: these cannot be undone, or are their own preferences.
fn user_writer(method: &str) -> Option<Handler> {
    Some(match method {
        "empty_trash" => |cx, _| tasks::empty_trash(cx),
        "snooze" => reminders::snooze,
        "was_away" => reminders::was_away,
        "still_busy" => reminders::answer_busy,
        "log_day" => timer::log_day,
        "habit_watch" => entities::habit_watch,
        "set_settings" => |cx, p| settings::set(cx, input(p)?),
        _ => return None,
    })
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ChangesParams {
    limit: Option<u32>,
}

fn list_changes(cx: &Cx, params: Value, only_ai: bool) -> Result<Value> {
    let p: ChangesParams = input(params)?;
    history::list(cx, only_ai, p.limit.unwrap_or(20))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParseParams {
    text: String,
}

fn parse_quick_add(cx: &Cx, params: Value) -> Result<Value> {
    let p: ParseParams = input(params)?;
    let (tags, projects) = (cx.titles("tag")?, cx.titles("project")?);
    Ok(json!(quick_add::parse(&p.text, &cx.parse_context(&tags, &projects))))
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct UndoParams {
    change_id: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Nothing {}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RestoreParams {
    name: Option<String>,
    file: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportParams {
    text: String,
}

fn only_the_user<T>() -> Result<T> {
    Err(ApiError::new("forbidden", "Only the user can do this, in the app.").into())
}

fn open_file(path: &Path, now: NaiveDateTime) -> Result<Connection> {
    let dir = path.with_file_name(backup::FOLDER);
    Ok(db::open(path, |old| {
        let _ = backup::write(old, &dir, now, Kind::Update);
    })?)
}

fn is_damaged(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase))
}

/// Moves a file that cannot be read aside, and puts the newest copy that can
/// in its place. Without one, the app starts empty.
fn replace_damaged(path: &Path, now: NaiveDateTime) -> Result<Option<Backup>> {
    let failed = |e: std::io::Error| ApiError::new("backup", format!("Cannot replace the damaged database: {e}"));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    std::fs::rename(path, path.with_file_name(format!("{name}.damaged-{}", now.format("%Y%m%d-%H%M%S")))).map_err(failed)?;
    for extra in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(path.with_file_name(format!("{name}{extra}")));
    }
    for (file, backup) in backup::list(&path.with_file_name(backup::FOLDER)) {
        if backup::open(&file).is_ok() {
            std::fs::copy(&file, path).map_err(failed)?;
            return Ok(Some(backup));
        }
    }
    Ok(None)
}

impl Store {
    pub fn open(path: &Path, clock: Clock) -> Result<Self> {
        Self::open_as(path, clock, false)
    }

    /// For an app that is not there all the time, as on a phone. A timer that was
    /// left running goes on.
    pub fn open_unattended(path: &Path, clock: Clock) -> Result<Self> {
        Self::open_as(path, clock, true)
    }

    fn open_as(path: &Path, clock: Clock, unattended: bool) -> Result<Self> {
        let mut recovered = None;
        let db = match open_file(path, clock().local) {
            Err(Error::Db(e)) if is_damaged(&e) => {
                recovered = replace_damaged(path, clock().local)?;
                open_file(path, clock().local)?
            }
            other => other?,
        };
        if recovered.is_some() {
            sync::renew(&db)?;
        }
        let mut store = Self::with(db, clock, unattended)?;
        store.path = Some(path.to_path_buf());
        store.recovered = recovered;
        Ok(store)
    }

    pub fn in_memory(clock: Clock) -> Result<Self> {
        Self::with(db::open_in_memory()?, clock, false)
    }

    fn with(db: Connection, clock: Clock, unattended: bool) -> Result<Self> {
        let settings = settings::load(&db)?;
        let mut store = Store { db, clock, settings, prepared: None, path: None, recovered: None, unattended };
        history::prune(&store.db, (store.clock)().ms)?;
        if !unattended {
            store.write("recover", &Actor::system(), None, |cx| {
                timer::recover(cx).map(|()| (Value::Null, None))
            })?;
        }
        store.new_day()?;
        Ok(store)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Keeps something small that is no setting and no change, such as where a
    /// window was.
    pub fn remember(&self, key: &str, value: &Value) -> Result<()> {
        let sql = "INSERT OR REPLACE INTO runtime VALUES ('app.' || ?1, ?2)";
        self.db.execute(sql, [key, &value.to_string()])?;
        Ok(())
    }

    pub fn recall(&self, key: &str) -> Option<Value> {
        let sql = "SELECT value FROM runtime WHERE key = 'app.' || ?1";
        let text: String = self.db.query_row(sql, [key], |r| r.get(0)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn is_new(&self) -> bool {
        let count = "SELECT (SELECT count(*) FROM setting) + (SELECT count(*) FROM task)";
        self.db.query_row(count, [], |r| r.get::<_, i64>(0)).is_ok_and(|n| n == 0)
    }

    /// Set when the database was damaged and an earlier copy is in use. Told once.
    pub fn take_recovered(&mut self) -> Option<Backup> {
        self.recovered.take()
    }

    /// `key` identifies the request: sending it again returns the first answer
    /// instead of doing the work twice.
    pub fn call(
        &mut self,
        method: &str,
        params: Value,
        actor: &Actor,
        key: Option<&str>,
    ) -> std::result::Result<Reply, ApiError> {
        self.dispatch(method, params, actor, key).map_err(ApiError::from)
    }

    fn dispatch(
        &mut self,
        method: &str,
        params: Value,
        actor: &Actor,
        key: Option<&str>,
    ) -> Result<Reply> {
        self.new_day()?;
        self.catch_up()?;
        let asks = only_asks(method, &params);
        if let Some(read) = reader(method).or_else(|| writer(method).filter(|_| asks)) {
            let now = (self.clock)();
            // One snapshot for all the queries behind one answer.
            let tx = self.db.transaction()?;
            let cx = context(&tx, now, &self.settings, actor, self.unattended);
            return Ok(Reply { value: read(&cx, params)?, change: None });
        }
        if let Some(write) = writer(method) {
            return self.write(method, actor, key, |cx| Ok((write(cx, params)?, None)));
        }
        if let Some(write) = user_writer(method) {
            if !matches!(actor.kind, ActorKind::User | ActorKind::System) {
                return only_the_user();
            }
            return self.write(method, actor, key, |cx| Ok((write(cx, params)?, None)));
        }
        if matches!(method, "list_backups" | "back_up" | "restore_backup" | "import_backup") {
            if actor.kind != ActorKind::User {
                return only_the_user();
            }
            return self.manage_backups(method, params, actor);
        }
        let pick = match method {
            "undo" => match input::<UndoParams>(params)?.change_id {
                Some(id) => Pick::Id(id),
                None => Pick::Latest,
            },
            "redo" => Pick::LatestUndo,
            _ => {
                return Err(
                    ApiError::new("unknown_method", format!("Unknown method: {method}")).into()
                )
            }
        };
        self.write(method, actor, key, |cx| {
            let (id, value) = history::undo(cx, pick)?;
            Ok((value, Some(id)))
        })
    }

    fn backup_dir(&self) -> Result<PathBuf> {
        match self.path.as_deref().and_then(Path::parent) {
            Some(dir) => Ok(dir.join(backup::FOLDER)),
            None => invalid("This database has no backups."),
        }
    }

    pub fn back_up(&mut self, kind: Kind) -> Result<Backup> {
        backup::write(&self.db, &self.backup_dir()?, (self.clock)().local, kind)
    }

    /// Writes a copy of everything into another folder. Returns its name.
    pub fn save_copy(&self, folder: &Path) -> Result<String> {
        Ok(backup::write(&self.db, folder, (self.clock)().local, Kind::Manual)?.name)
    }

    /// Makes the copy of the day. Cheap to call when there is nothing to do.
    pub fn back_up_daily(&mut self) -> Result<bool> {
        let dir = self.backup_dir()?;
        let now = (self.clock)().local;
        let last = backup::list(&dir).into_iter().find(|(_, b)| b.kind == Kind::Daily);
        if last.is_some_and(|(_, b)| b.at.date() == now.date()) || self.is_new() {
            return Ok(false);
        }
        // An unused day must not push a real one out.
        // Time booked by the timer is not among the changes.
        let state = "SELECT coalesce(max(id), 0) || '-' || (SELECT coalesce(sum(ms), 0) FROM time_spent)
                     FROM change_set";
        let state: String = self.db.query_row(state, [], |r| r.get(0))?;
        let saved = "SELECT value FROM runtime WHERE key = 'backed_up'";
        if self.db.query_row(saved, [], |r| r.get::<_, String>(0)).is_ok_and(|v| v == state) {
            return Ok(false);
        }
        self.back_up(Kind::Daily)?;
        self.db.execute("INSERT OR REPLACE INTO runtime VALUES ('backed_up', ?1)", [state])?;
        Ok(true)
    }

    fn manage_backups(&mut self, method: &str, params: Value, actor: &Actor) -> Result<Reply> {
        let answer = |value| Ok(Reply { value, change: None });
        match method {
            "back_up" => {
                input::<Nothing>(params)?;
                self.back_up(Kind::Manual)?;
            }
            "restore_backup" => {
                let p: RestoreParams = input(params)?;
                let file = match (p.name, p.file) {
                    (Some(name), None) => {
                        let all = backup::list(&self.backup_dir()?);
                        let Some((file, _)) = all.into_iter().find(|(_, b)| b.name == name) else {
                            return Err(ApiError::new("not_found", "This backup is no longer there.").into());
                        };
                        file
                    }
                    (None, Some(file)) => file,
                    _ => return invalid("Give either the 'name' of a backup or a 'file'."),
                };
                self.restore(&file)?;
                return Ok(Reply { value: json!({ "restored": true }), change: Some(Change { id: None, items: Value::Null }) });
            }
            "import_backup" => {
                let p: ImportParams = input(params)?;
                let data = import::read(&p.text)?;
                if self.path.is_some() && !self.is_new() {
                    self.back_up(Kind::Import)?;
                }
                return self.write(method, actor, None, |cx| Ok((import::run(cx, &data)?, None)));
            }
            _ => {}
        }
        let dir = self.backup_dir()?;
        let all: Vec<Backup> = backup::list(&dir).into_iter().map(|(_, b)| b).collect();
        answer(json!({ "folder": dir, "backups": all }))
    }

    /// Puts a copy in the place of the present data, which is itself kept as a
    /// backup first.
    fn restore(&mut self, file: &Path) -> Result<()> {
        let from = backup::open(file)?;
        let before = self.back_up(Kind::Restore)?.name;
        backup::copy(&from, &mut self.db)?;
        drop(from);
        // Opened anew: the copy may need migrating, and undo has to watch it.
        let path = self.path.clone().unwrap_or_default();
        self.db = open_file(&path, (self.clock)().local)?;
        self.settings = settings::load(&self.db)?;
        self.prepared = None;
        self.db.execute("DELETE FROM runtime WHERE key IN ('timer', 'timer_end', 'focus')", [])?;
        if sync::survive(&self.db, &self.backup_dir()?.join(before).to_string_lossy())? {
            self.db.execute_batch("BEGIN IMMEDIATE")?;
            let actor = Actor::system();
            let cx = context(&self.db, (self.clock)(), &self.settings, &actor, self.unattended);
            cx.set_runtime("timer_end", Some(&cx.now.ms))?;
            sync::stamp(&cx, false)?;
            self.db.execute_batch("DELETE FROM change_log; COMMIT")?;
        }
        self.new_day()?;
        Ok(())
    }

    /// Runs `f` as one transaction: all of it happens, or none.
    fn write(
        &mut self,
        method: &str,
        actor: &Actor,
        key: Option<&str>,
        f: impl FnOnce(&Cx) -> Result<(Value, Option<i64>)>,
    ) -> Result<Reply> {
        let now = (self.clock)();
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(key) = key {
            if key.len() > 200 {
                return invalid("The request id is too long.");
            }
            if let Some(value) = history::earlier_response(&tx, key)? {
                return Ok(Reply { value, change: None });
            }
        }
        tx.execute_batch("DELETE FROM change_log")?;
        tx.prepare_cached("UPDATE capture SET is_on = 1, others = ?1")?.execute([sync::is_on(&tx)?])?;
        let (value, change) = {
            let cx = context(&tx, now, &self.settings, actor, self.unattended);
            let (value, undoes) = f(&cx)?;
            tx.execute_batch("UPDATE capture SET is_on = 0, others = 0")?;
            let change = history::commit(&cx, method, key, &value, undoes)?;
            if let (Some(undone), Some((by, _))) = (undoes, &change) {
                history::link_undo(&tx, undone, *by)?;
            }
            sync::stamp(&cx, method == "new_day")?;
            tx.execute_batch("DELETE FROM change_log")?;
            (value, change)
        };
        tx.commit()?;
        self.settings = settings::load(&self.db)?;
        let (id, items) = change.map_or((None, Value::Null), |(id, items)| (Some(id), items));
        Ok(Reply { value, change: Some(Change { id, items }) })
    }

    /// Runs `f` for the exchange with other devices.
    fn exchange<T>(&mut self, f: impl FnOnce(&Cx) -> Result<T>) -> std::result::Result<T, ApiError> {
        let mut out = None;
        self.write("sync", &Actor::system(), None, |cx| {
            // None of it is for undoing.
            cx.run("UPDATE capture SET is_on = 0", &[])?;
            out = Some(f(cx)?);
            Ok((Value::Null, None))
        })?;
        Ok(out.expect("f ran"))
    }

    /// Gets ready for other devices. `leads`: where two settings differ, the one
    /// from here holds.
    pub fn sync_on(&mut self, leads: bool) -> std::result::Result<(), ApiError> {
        if sync::is_on(&self.db).map_err(Error::Db)? {
            return Ok(());
        }
        if self.path.is_some() && !self.is_new() {
            self.back_up(Kind::Connect)?;
        }
        self.exchange(|cx| sync::turn_on(cx, leads))
    }

    pub fn sync_hello(&mut self, peer: Option<&str>) -> std::result::Result<sync::Hello, ApiError> {
        self.exchange(|cx| sync::hello(cx, peer))
    }

    /// How far to send from, given what the other device says it has.
    pub fn sync_begin(&mut self, peer: &str, have: &sync::Cursor) -> std::result::Result<i64, ApiError> {
        self.exchange(|cx| sync::begin(cx, peer, have))
    }

    /// What `peer` does not have yet, and where to go on from after that.
    pub fn sync_collect(&mut self, peer: &str, since: i64) -> std::result::Result<(sync::Batch, i64), ApiError> {
        self.new_day()?;
        self.checkpoint()?;
        self.exchange(|cx| sync::collect(cx, peer, since))
    }

    pub fn sync_apply(&mut self, from: &sync::Hello, batch: &sync::Batch) -> std::result::Result<sync::Applied, ApiError> {
        let applied = self.exchange(|cx| sync::apply(cx, from, batch))?;
        if applied.repeats {
            self.prepared = None;
        }
        Ok(applied)
    }

    /// One recorded step, as [`Change`] tells of those made here.
    pub fn sync_step(&self, id: i64) -> Option<(String, Change)> {
        let sql = "SELECT actor_name, items FROM change_set WHERE id = ?1";
        let (name, items): (String, String) = self.db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?))).ok()?;
        Some((name, Change { id: Some(id), items: serde_json::from_str(&items).unwrap_or_default() }))
    }

    /// Time until the day changes, for whoever has to notice it.
    pub fn ms_to_next_day(&self) -> i64 {
        let now = (self.clock)().local - chrono::TimeDelta::hours(self.settings.day_start_hour as i64);
        let midnight = (now.date() + chrono::Days::new(1)).and_time(chrono::NaiveTime::MIN);
        (midnight - now).num_milliseconds()
    }

    /// Creates repeating tasks once a day. Cheap to call when there is nothing
    /// to do. Returns whether anything may have changed.
    pub fn new_day(&mut self) -> Result<bool> {
        let today = logical_day((self.clock)().local, &self.settings);
        if self.prepared == Some(today) {
            return Ok(false);
        }
        self.write("new_day", &Actor::system(), None, |cx| {
            repeat::create_due(cx).map(|()| (Value::Null, None))
        })?;
        self.prepared = Some(today);
        Ok(true)
    }

    /// Where nobody calls [`Self::tick`] every minute, the timer is booked when
    /// somebody asks for something.
    fn catch_up(&mut self) -> Result<()> {
        if self.unattended {
            let actor = Actor::system();
            let cx = context(&self.db, (self.clock)(), &self.settings, &actor, true);
            if timer::is_behind(&cx)? {
                self.checkpoint()?;
            }
        }
        Ok(())
    }

    /// Books the running timer. Returns whether one is running.
    pub fn checkpoint(&mut self) -> Result<bool> {
        let mut running = false;
        self.write("checkpoint", &Actor::system(), None, |cx| {
            running = timer::checkpoint(cx)?;
            Ok((Value::Null, None))
        })?;
        Ok(running)
    }

    /// Books the running timer and collects what the user has to be told. To be
    /// called again after `next_ms`, and after every change.
    pub fn tick(&mut self) -> Result<Tick> {
        let mut tick = Tick::default();
        self.write("tick", &Actor::system(), None, |cx| {
            tick.timer_runs = timer::checkpoint(cx)?;
            reminders::check(cx, &mut tick)?;
            Ok((Value::Null, None))
        })?;
        Ok(tick)
    }

    /// Books and stops the timer. To be called when the app exits.
    pub fn shut_down(&mut self) -> Result<()> {
        self.write("timer", &Actor::system(), None, |cx| {
            timer::leave(cx).map(|()| (Value::Null, None))
        })?;
        self.db.execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE);").map_err(Error::Db)
    }
}

fn context<'a>(db: &'a Connection, now: Now, settings: &'a Settings, actor: &'a Actor, unattended: bool) -> Cx<'a> {
    Cx { db, now, today: logical_day(now.local, settings), settings, actor, unattended }
}
