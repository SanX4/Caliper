//! Keeps two copies of the data the same without a server.
//!
//! Every field remembers when it was last changed. Two copies are brought
//! together field by field, and the newer one wins: a title changed here and a
//! day changed there both stay. Time worked is a sum with a share for each
//! device, so that it adds up. It does not matter in which order, how often or
//! how late changes arrive; `sync/tests.rs` tries that with random ones.
//!
//! None of this is written down before the first device is connected.

use crate::cx::{Cx, Result};
use crate::db::{columns, normalize, SYNCED};
use crate::history::{self, object, Row};
use crate::settings::SHARED;
use crate::timer;
use caliper_protocol::ApiError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Rows sent at a time.
const BATCH: usize = if cfg!(test) { 7 } else { 400 };
/// The mark of a tag, project or habit that has become one with another of the
/// same name, in the place of the time it was deleted.
const SAME_AS: i64 = 1;

/// When something changed: milliseconds in the upper bits, a counter below. Odd
/// ones are from the app itself, which must not win over a person.
type Stamp = i64;
/// By unit, see [`unit`]. "*" stands for all that are not listed.
type Stamps = BTreeMap<String, Stamp>;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct State {
    device: String,
    /// Another one means that this copy was put back to an earlier state, and
    /// what others remember of it no longer holds.
    epoch: String,
    clock: Stamp,
    /// Counts every change here, so that others can ask for those since.
    seq: i64,
}

/// How far a device has read another one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Cursor {
    pub epoch: String,
    pub seq: i64,
    /// Everything there was has arrived once.
    pub whole: bool,
}

/// What two devices tell each other first.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub device: String,
    pub epoch: String,
    /// Of the database. Only equal ones can be brought together.
    pub schema: u16,
    pub have: Cursor,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Sent {
    t: String,
    k: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    g: Stamp,
    s: Stamps,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    v: Option<Map<String, Value>>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// A step an AI took, for seeing it and taking it back elsewhere.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SentSet {
    uid: String,
    stamp: Stamp,
    undone: bool,
    at: i64,
    name: String,
    method: String,
    items: String,
    undoes: Option<String>,
    rows: Vec<(String, String, Option<String>, Option<String>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Register {
    stamp: Stamp,
    value: Value,
    /// Of a running timer: its time is booked up to here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    booked_to: Option<i64>,
}

type Registers = BTreeMap<String, Register>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Batch {
    rows: Vec<Sent>,
    sets: Vec<SentSet>,
    registers: Registers,
    upto: i64,
    pub more: bool,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.sets.is_empty()
    }

    pub fn upto(&self) -> i64 {
        self.upto
    }

    /// Differs when the timer or the focus session does.
    pub fn running(&self) -> Vec<i64> {
        self.registers.values().map(|r| r.stamp).collect()
    }
}

/// What came of a batch.
#[derive(Debug, Default)]
pub struct Applied {
    pub changed: bool,
    pub repeats: bool,
    /// Steps of AIs that were not known here.
    pub sets: Vec<i64>,
}

fn state(db: &Connection) -> rusqlite::Result<Option<State>> {
    let text: Option<String> =
        db.query_row("SELECT value FROM runtime WHERE key = 'sync'", [], |r| r.get(0)).optional()?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
}

fn need(db: &Connection) -> Result<State> {
    state(db)?.ok_or_else(|| ApiError::new("not_connected", "No device is connected.").into())
}

pub fn is_on(db: &Connection) -> rusqlite::Result<bool> {
    db.prepare_cached("SELECT 1 FROM runtime WHERE key = 'sync'")?.exists([])
}

fn next(state: &mut State, now_ms: i64) -> Stamp {
    state.clock = (now_ms << 16).max((state.clock + 2) & !1);
    state.clock
}

/// Fields that only make sense together change together.
fn unit<'a>(table: &str, field: &'a str) -> &'a str {
    match (table, field) {
        ("task", "done_at" | "done_day") => "done",
        ("task", "due_day" | "due_time" | "remind_min") => "due",
        ("task", "deadline_day" | "deadline_time") => "deadline",
        ("task", "parent_id" | "project_id" | "section_id" | "backlog") => "place",
        (
            "repeat_cfg",
            "cycle" | "every" | "weekdays" | "month_week" | "month_weekday" | "month_last_day" | "from_completion",
        ) => "rule",
        ("repeat_cfg", "paused" | "resume_day") => "paused",
        _ => field,
    }
}

/// The units of a table with their fields.
fn units(db: &Connection, table: &str) -> rusqlite::Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (field, _) in columns(db, table)?.into_iter().filter(|(_, key)| !key) {
        out.entry(unit(table, &field).to_string()).or_default().push(field);
    }
    Ok(out)
}

fn stamp_of(stamps: &Stamps, unit: &str) -> Stamp {
    stamps.get(unit).or_else(|| stamps.get("*")).copied().unwrap_or(0)
}

/// The shortest way to write them, and the only one.
fn shortest(stamps: Stamps) -> Stamps {
    let Some(least) = stamps.values().min().copied() else { return stamps };
    let mut out: Stamps = stamps.into_iter().filter(|(_, s)| *s != least).collect();
    out.insert("*".into(), least);
    out
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Known {
    stamps: Stamps,
    gone: Stamp,
}

fn known(db: &Connection, table: &str, key: &str) -> rusqlite::Result<Option<Known>> {
    db.prepare_cached("SELECT stamps, gone FROM sync_row WHERE tbl = ?1 AND key = ?2")?
        .query_row([table, key], |r| {
            let stamps: String = r.get(0)?;
            Ok(Known { stamps: serde_json::from_str(&stamps).unwrap_or_default(), gone: r.get(1)? })
        })
        .optional()
}

fn keep(db: &Connection, state: &mut State, table: &str, key: &str, known: &Known, from: Option<&str>) -> rusqlite::Result<()> {
    state.seq += 1;
    db.prepare_cached(
        "INSERT INTO sync_row(tbl, key, stamps, gone, seq, src) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT DO UPDATE SET stamps = ?3, gone = ?4, seq = ?5, src = ?6",
    )?
    .execute(params![table, key, json!(known.stamps).to_string(), known.gone, state.seq, from])?;
    Ok(())
}

// Time worked. Its stamps are {device: stamp, "device=": ms}. What was there
// before the first device was connected belongs to no device.

fn share(device: &str) -> String {
    format!("{device}=")
}

fn total(stamps: &Stamps) -> i64 {
    stamps.iter().filter(|(k, _)| k.ends_with('=')).map(|(_, ms)| ms).sum::<i64>().max(0)
}

fn merge_time(a: &Stamps, b: &Stamps) -> Stamps {
    let mut out = a.clone();
    for (device, stamp) in b.iter().filter(|(k, _)| !k.ends_with('=')) {
        let of = share(device);
        let theirs = (*stamp, b.get(&of).copied().unwrap_or(0));
        let ours = out.get(device).map(|s| (*s, a.get(&of).copied().unwrap_or(0)));
        if ours.is_none_or(|ours| theirs > ours) {
            out.insert(device.clone(), theirs.0);
            out.insert(of, theirs.1);
        }
    }
    out
}

// Turning it on

fn random(db: &Connection) -> rusqlite::Result<String> {
    db.query_row("SELECT lower(hex(randomblob(8)))", [], |r| r.get(0))
}

/// Begins to write down what changes. `leads`: where both have a setting from
/// before, the one from here is taken.
pub fn turn_on(cx: &Cx, leads: bool) -> Result<()> {
    let db = cx.db;
    if is_on(db)? {
        return Ok(());
    }
    db.execute_batch("DELETE FROM sync_row; DELETE FROM sync_set;")?;
    db.execute("DELETE FROM runtime WHERE key LIKE 'sync%'", [])?;
    // Told apart from one that was never touched.
    let all = json!(cx.settings);
    for key in SHARED.iter().filter(|_| leads) {
        db.execute("INSERT OR IGNORE INTO setting VALUES (?1, ?2)", [*key, &all[*key].to_string()])?;
    }
    for table in SYNCED {
        let cols = columns(db, table)?;
        let has = |name: &str| cols.iter().any(|(c, _)| c == name);
        let key: Vec<String> =
            cols.iter().filter(|(_, key)| *key).map(|(c, _)| format!("'{c}', {c}")).collect();
        let key = format!("json_object({})", key.join(", "));
        let known: Vec<String> = ["created_at", "updated_at", "archived_at", "deleted_at", "at"]
            .iter()
            .filter(|c| has(c))
            .map(|c| format!("coalesce({c}, 0)"))
            .collect();
        let (stamps, only) = match table {
            "time_spent" => ("json_object('', 0, '=', ms)".to_string(), String::new()),
            "setting" => (
                format!("json_object('*', {})", if leads { 4 } else { 2 }),
                format!("WHERE key IN ('{}')", SHARED.join("', '")),
            ),
            _ => (
                format!("json_object('*', max(0, {}) << 16)", if known.is_empty() { "0".into() } else { known.join(", ") }),
                String::new(),
            ),
        };
        db.execute_batch(&format!(
            "INSERT INTO sync_row(tbl, key, stamps, gone, seq)
             SELECT '{table}', {key}, {stamps}, 0,
                    (SELECT coalesce(max(seq), 0) FROM sync_row) + row_number() OVER ()
             FROM {table} {only}"
        ))?;
    }
    let seq = db.query_row("SELECT coalesce(max(seq), 0) FROM sync_row", [], |r| r.get(0))?;
    db.execute("INSERT INTO runtime SELECT 'sync_sets', coalesce(max(id), 0) FROM change_set", [])?;
    let state = State { device: random(db)?, epoch: random(db)?, clock: cx.now.ms << 16, seq };
    cx.set_runtime("sync", Some(&state))?;
    cx.set_runtime("sync_reg", Some(&registers(cx, &state, &Registers::new(), cx.now.ms << 16)?))
}

/// Forgets all about other devices.
pub fn turn_off(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "DELETE FROM sync_row; DELETE FROM sync_set;
         DELETE FROM runtime WHERE key LIKE 'sync%';",
    )
}

/// After an earlier copy took the place of the data without anybody asking for
/// it. What others have since then comes back from them.
pub fn renew(db: &Connection) -> rusqlite::Result<()> {
    if let Some(mut state) = state(db)? {
        state.epoch = random(db)?;
        db.execute("UPDATE runtime SET value = ?1 WHERE key = 'sync'", [json!(state).to_string()])?;
    }
    Ok(())
}

// Changes made here

/// Marks what the present request has changed. `by_itself`: nobody asked for it.
pub fn stamp(cx: &Cx, by_itself: bool) -> Result<()> {
    let db = cx.db;
    let Some(mut state) = state(db)? else { return Ok(()) };
    let rows = history::collect(db, true)?;
    let before: Registers = cx.runtime("sync_reg")?.unwrap_or_default();
    let changed_sets = sets_to_mark(db)?;
    let mut now = None;
    for row in &rows {
        if row.table == "setting" && !row.key.get("key").and_then(Value::as_str).is_some_and(|k| SHARED.contains(&k)) {
            continue;
        }
        let stamp = *now.get_or_insert_with(|| next(&mut state, cx.now.ms));
        mark(cx, &mut state, row, stamp, by_itself)?;
    }
    for (id, undone) in changed_sets {
        let stamp = *now.get_or_insert_with(|| next(&mut state, cx.now.ms));
        state.seq += 1;
        db.execute(
            "INSERT INTO sync_set(uid, set_id, stamp, undone, seq) VALUES (lower(hex(randomblob(8))), ?1, ?2, ?3, ?4)
             ON CONFLICT(set_id) DO UPDATE SET stamp = ?2, undone = ?3, seq = ?4, src = NULL",
            params![id, stamp, undone, state.seq],
        )?;
    }
    let after = registers(cx, &state, &before, now.unwrap_or((state.clock + 2) & !1).max(cx.now.ms << 16))?;
    if after.iter().any(|(name, r)| before.get(name).is_none_or(|b| b.stamp != r.stamp)) {
        state.clock = after.values().map(|r| r.stamp).fold(state.clock, i64::max);
        cx.set_runtime("sync_reg", Some(&after))?;
        now = Some(state.clock);
    }
    if now.is_some() {
        cx.set_runtime("sync", Some(&state))?;
    }
    Ok(())
}

fn mark(cx: &Cx, state: &mut State, row: &Row, stamp: Stamp, by_itself: bool) -> Result<()> {
    let db = cx.db;
    let table = row.table.as_str();
    let mut now = known(db, table, &row.key_text)?.unwrap_or_default();
    if table == "time_spent" {
        let ms = row.after.as_ref().and_then(|a| a.get("ms")).and_then(Value::as_i64).unwrap_or(0);
        let own = share(&state.device);
        let others: i64 = now.stamps.iter().filter(|(k, _)| k.ends_with('=') && **k != own).map(|(_, ms)| ms).sum();
        now.stamps.insert(own, ms - others);
        now.stamps.insert(state.device.clone(), stamp);
        return Ok(keep(db, state, table, &row.key_text, &now, None)?);
    }
    let Some(after) = &row.after else {
        now = Known { stamps: Stamps::new(), gone: stamp.max(now.gone) };
        return Ok(keep(db, state, table, &row.key_text, &now, None)?);
    };
    // Early on the day before, so that whatever a person did to it is newer.
    let quiet = {
        let day = chrono::NaiveDateTime::from(cx.today).and_utc().timestamp_millis() - 86_400_000;
        (day << 16) | 1
    };
    let mut stamps = Stamps::new();
    for (unit, fields) in units(db, table)? {
        let old = stamp_of(&now.stamps, &unit);
        let same = row.before.as_ref().is_some_and(|b| fields.iter().all(|f| b.get(f) == after.get(f)));
        let new = match by_itself {
            true => quiet.max((old.max(now.gone) | 1) + 2),
            false => stamp,
        };
        stamps.insert(unit, if same { old } else { new });
    }
    if let Some(most) = stamps.values().max() {
        state.clock = state.clock.max(*most);
    }
    now.stamps = shortest(stamps);
    Ok(keep(db, state, table, &row.key_text, &now, None)?)
}

/// Steps of AIs that are new, or were taken back or done again.
fn sets_to_mark(db: &Connection) -> rusqlite::Result<Vec<(i64, bool)>> {
    db.prepare_cached(
        "SELECT s.id, s.undone_by IS NOT NULL FROM change_set s LEFT JOIN sync_set y ON y.set_id = s.id
         WHERE s.actor_kind = 'ai' AND CASE WHEN y.uid IS NULL
           THEN s.id > (SELECT coalesce(max(CAST(value AS INTEGER)), 0) FROM runtime WHERE key = 'sync_sets')
                AND EXISTS(SELECT 1 FROM change_row r WHERE r.set_id = s.id)
           ELSE y.undone != (s.undone_by IS NOT NULL) END",
    )?
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

/// The running timer and the focus session: there is one of each for all
/// devices. A changed one gets a new stamp.
fn registers(cx: &Cx, state: &State, before: &Registers, stamp: Stamp) -> Result<Registers> {
    let mut out = Registers::new();
    for (name, value) in [("timer", timer::shared(cx, &state.device)?), ("focus", timer::shared_focus(cx)?)] {
        let old = before.get(name).filter(|r| r.value == value);
        out.insert(name.into(), Register { stamp: old.map_or(stamp, |r| r.stamp), value, booked_to: None });
    }
    Ok(out)
}

// Talking to another device

pub fn hello(cx: &Cx, peer: Option<&str>) -> Result<Hello> {
    let state = need(cx.db)?;
    let have = match peer {
        Some(peer) => cx.runtime(&cursor(peer))?.unwrap_or_default(),
        None => Cursor::default(),
    };
    Ok(Hello { device: state.device, epoch: state.epoch, schema: crate::db::NEWEST, have })
}

fn cursor(peer: &str) -> String {
    format!("sync_from.{peer}")
}

/// How far to send from, given what the other one says it has.
pub fn begin(cx: &Cx, peer: &str, have: &Cursor) -> Result<i64> {
    let state = need(cx.db)?;
    if have.epoch == state.epoch && have.seq <= state.seq {
        return Ok(have.seq);
    }
    // It knows nothing, not even what once came from it.
    cx.run("UPDATE sync_row SET src = NULL WHERE src = ?1", &[&peer])?;
    cx.run("UPDATE sync_set SET src = NULL WHERE src = ?1", &[&peer])?;
    Ok(0)
}

/// What has changed since, for `peer`. Also returns where to go on from.
pub fn collect(cx: &Cx, peer: &str, since: i64) -> Result<(Batch, i64)> {
    let db = cx.db;
    let state = need(db)?;
    let mut rows = Vec::new();
    let mut upto = since;
    let mut stmt = db.prepare_cached(
        "SELECT tbl, key, stamps, gone, seq FROM sync_row WHERE seq > ?1 AND src IS NOT ?2 ORDER BY seq LIMIT ?3",
    )?;
    let mut found = stmt.query(params![since, peer, BATCH as i64])?;
    while let Some(r) = found.next()? {
        let (t, k, s): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        upto = r.get(4)?;
        let v = match t.as_str() {
            "time_spent" => None,
            _ => history::current(db, &t, &object(&k))?,
        };
        rows.push(Sent { t, k, g: r.get(3)?, s: serde_json::from_str(&s).unwrap_or_default(), v });
    }
    let more = rows.len() == BATCH;
    if !more {
        upto = state.seq;
    }
    let sets = sets_between(db, peer, since, upto)?;
    let mut registers: Registers = Registers::new();
    if !more {
        registers = cx.runtime("sync_reg")?.unwrap_or_default();
        if let Some(timer) = registers.get_mut("timer") {
            timer.booked_to = timer::booked_here(cx)?;
        }
    }
    Ok((Batch { rows, sets, registers, upto, more }, upto))
}

fn sets_between(db: &Connection, peer: &str, since: i64, upto: i64) -> Result<Vec<SentSet>> {
    let mut stmt = db.prepare_cached(
        "SELECT s.id, y.uid, y.stamp, y.undone, s.at, s.actor_name, s.method, s.items,
                (SELECT o.uid FROM sync_set o WHERE o.set_id = s.undoes)
         FROM sync_set y JOIN change_set s ON s.id = y.set_id
         WHERE y.seq > ?1 AND y.seq <= ?2 AND y.src IS NOT ?3 ORDER BY y.seq",
    )?;
    let mut sets: Vec<(i64, SentSet)> = stmt
        .query_map(params![since, upto, peer], |r| {
            let set = SentSet {
                uid: r.get(1)?, stamp: r.get(2)?, undone: r.get(3)?, at: r.get(4)?, name: r.get(5)?,
                method: r.get(6)?, items: r.get(7)?, undoes: r.get(8)?, rows: vec![],
            };
            Ok((r.get(0)?, set))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut rows = db.prepare_cached("SELECT tbl, key, before, after FROM change_row WHERE set_id = ?1 ORDER BY id")?;
    for (id, set) in &mut sets {
        set.rows = rows
            .query_map([*id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(sets.into_iter().map(|(_, set)| set).collect())
}

/// Takes in what another device sent. The caller stamps what this changes on
/// top of it, such as references that no longer lead anywhere.
pub fn apply(cx: &Cx, from: &Hello, batch: &Batch) -> Result<Applied> {
    let db = cx.db;
    let peer = from.device.as_str();
    if from.schema != crate::db::NEWEST {
        return Err(ApiError::new("other_version", "The two apps are not of the same version.").into());
    }
    let mut state = need(db)?;
    let mut have: Cursor = cx.runtime(&cursor(peer))?.unwrap_or_default();
    if have.epoch != from.epoch {
        have = Cursor { epoch: from.epoch.clone(), ..Default::default() };
    }
    let mut out = Applied::default();
    db.execute_batch("CREATE TEMP TABLE IF NOT EXISTS sync_news(tbl TEXT, id TEXT, is_new INTEGER, PRIMARY KEY(tbl, id)) WITHOUT ROWID")?;
    for sent in &batch.rows {
        check(db, &sent.t, &sent.k)?;
        let most = sent.s.iter().filter(|(k, _)| !k.ends_with('=')).map(|(_, s)| *s).max().unwrap_or(0);
        state.clock = state.clock.max(most).max(sent.g);
        out.changed |= take(db, &mut state, peer, sent)?;
        out.repeats |= sent.t == "repeat_cfg";
    }
    for set in &batch.sets {
        for (table, key, _, _) in &set.rows {
            check(db, table, key)?;
        }
        state.clock = state.clock.max(set.stamp);
        if let Some(id) = take_set(db, &mut state, peer, set)? {
            out.sets.push(id);
        }
        out.changed = true;
    }
    // All of the above came with stamps of its own.
    db.execute("DELETE FROM change_log", [])?;

    let mut own: Registers = cx.runtime("sync_reg")?.unwrap_or_default();
    for (name, theirs) in &batch.registers {
        state.clock = state.clock.max(theirs.stamp);
        let ours = own.get(name);
        // Not every build of the app keeps fields in the same order.
        let sorted = |v: &Value| v.as_object().map(|m| json!(m.iter().collect::<BTreeMap<_, _>>()).to_string());
        let new = match ours {
            Some(ours) if ours.stamp == theirs.stamp && ours.value == theirs.value => false,
            Some(ours) if (ours.stamp, sorted(&ours.value)) > (theirs.stamp, sorted(&theirs.value)) => continue,
            _ => true,
        };
        match name.as_str() {
            "timer" => timer::take_shared(cx, &state.device, &theirs.value, theirs.booked_to, new)?,
            "focus" if new => timer::take_shared_focus(cx, &theirs.value)?,
            _ => {}
        }
        out.changed |= new;
        own.insert(name.clone(), Register { booked_to: None, ..theirs.clone() });
    }
    cx.set_runtime("sync_reg", Some(&own))?;
    cx.set_runtime("sync", Some(&state))?;

    if !batch.more {
        if out.changed || !batch.rows.is_empty() {
            mend(cx, !have.whole)?;
        }
        db.execute_batch("DELETE FROM sync_news")?;
        have.whole = true;
    }
    have.seq = batch.upto;
    cx.set_runtime(&cursor(peer), Some(&have))?;
    Ok(out)
}

/// The names in what another device sent become part of statements.
fn check(db: &Connection, table: &str, key: &str) -> Result<()> {
    let key = object(key);
    let known = SYNCED.contains(&table) && {
        let cols = columns(db, table)?;
        let of: Vec<&str> = cols.iter().filter(|(_, key)| *key).map(|(c, _)| c.as_str()).collect();
        key.len() == of.len() && of.iter().all(|c| key.contains_key(*c))
    };
    let own = table == "setting" && !key.get("key").and_then(Value::as_str).is_some_and(|k| SHARED.contains(&k));
    if !known || own {
        return Err(ApiError::new("invalid", format!("'{table}' cannot be taken from another device.")).into());
    }
    Ok(())
}

/// Whether this copy has changed by it.
fn take(db: &Connection, state: &mut State, peer: &str, sent: &Sent) -> Result<bool> {
    let table = sent.t.as_str();
    let key = object(&sent.k);
    let ours = known(db, table, &sent.k)?;
    let old = ours.clone().unwrap_or_default();
    let (new, row) = if table == "time_spent" {
        let new = Known { stamps: merge_time(&old.stamps, &sent.s), gone: 0 };
        let ms = total(&new.stamps);
        let mut row = key.clone();
        row.insert("ms".into(), json!(ms));
        (new, (ms > 0).then_some(row))
    } else {
        merge(db, table, &old, history::current(db, table, &key)?, sent)?
    };
    let as_sent = new.stamps == sent.s && new.gone == sent.g && (table == "time_spent" || row == sent.v);
    let changed = history::put(db, table, &key, row.as_ref())?;
    if changed.is_some() || ours.as_ref() != Some(&new) {
        keep(db, state, table, &sent.k, &new, as_sent.then_some(peer))?;
    }
    if let (true, Some(id)) = (changed.is_some(), key.get("id").and_then(Value::as_str)) {
        db.prepare_cached("INSERT OR IGNORE INTO sync_news VALUES (?1, ?2, ?3)")?
            .execute(params![table, id, changed == Some(true)])?;
    }
    Ok(changed.is_some())
}

fn merge(
    db: &Connection,
    table: &str,
    old: &Known,
    ours: Option<Map<String, Value>>,
    sent: &Sent,
) -> Result<(Known, Option<Map<String, Value>>)> {
    let gone = old.gone.max(sent.g);
    let most = |stamps: &Stamps| stamps.values().max().copied().unwrap_or(0);
    let dead = Known { stamps: Stamps::new(), gone };
    let ours = ours.filter(|_| most(&old.stamps) > gone || gone == 0);
    let theirs = sent.v.as_ref().filter(|_| most(&sent.s) > gone || gone == 0);
    Ok(match (ours, theirs) {
        (None, None) => (dead, None),
        (Some(ours), None) => (Known { stamps: old.stamps.clone(), gone }, Some(ours)),
        (None, Some(theirs)) => (Known { stamps: sent.s.clone(), gone }, Some(theirs.clone())),
        (Some(ours), Some(theirs)) => {
            let mut row = ours;
            let mut stamps = Stamps::new();
            for (unit, fields) in units(db, table)? {
                let (a, b) = (stamp_of(&old.stamps, &unit), stamp_of(&sent.s, &unit));
                let text = |row: &Map<String, Value>| json!(fields.iter().map(|f| row.get(f)).collect::<Vec<_>>()).to_string();
                if (b, text(theirs)) > (a, text(&row)) {
                    for f in &fields {
                        row.insert(f.clone(), theirs.get(f).cloned().unwrap_or(Value::Null));
                    }
                }
                stamps.insert(unit, a.max(b));
            }
            (Known { stamps: shortest(stamps), gone }, Some(row))
        }
    })
}

/// Returns its number here if it was not known.
fn take_set(db: &Connection, state: &mut State, peer: &str, set: &SentSet) -> Result<Option<i64>> {
    let ours: Option<(i64, Stamp)> = db
        .query_row("SELECT set_id, stamp FROM sync_set WHERE uid = ?1", [&set.uid], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let (id, new) = match ours {
        Some((_, stamp)) if stamp >= set.stamp => return Ok(None),
        Some((id, _)) => (id, false),
        None => {
            db.execute(
                "INSERT INTO change_set(at, actor_kind, actor_name, method, items, undoes) VALUES
                 (?1, 'ai', ?2, ?3, ?4, (SELECT set_id FROM sync_set WHERE uid = ?5))",
                params![set.at, set.name, set.method, set.items, set.undoes],
            )?;
            let id = db.last_insert_rowid();
            for (table, key, before, after) in &set.rows {
                db.prepare_cached("INSERT INTO change_row(set_id, tbl, key, before, after) VALUES (?1, ?2, ?3, ?4, ?5)")?
                    .execute(params![id, table, key, before, after])?;
            }
            (id, true)
        }
    };
    db.execute(
        "UPDATE change_set SET undone_by = CASE WHEN ?2 THEN coalesce(undone_by, -1) END WHERE id = ?1",
        params![id, set.undone],
    )?;
    state.seq += 1;
    db.execute(
        "INSERT INTO sync_set(uid, set_id, stamp, undone, seq, src) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(uid) DO UPDATE SET stamp = ?3, undone = ?4, seq = ?5, src = ?6",
        params![set.uid, id, set.stamp, set.undone, state.seq, peer],
    )?;
    Ok(new.then_some(id))
}

// What no single device could have done

/// Two sound copies can make one that is not: a task moved below one that was
/// itself moved below another, a tag that both made. Every device comes to the
/// same end here by itself.
fn mend(cx: &Cx, first: bool) -> Result<()> {
    let db = cx.db;
    one_of_each(cx)?;
    if !first {
        // Added there while the project was thrown away here: nobody meant that.
        db.execute_batch(
            "UPDATE task SET project_id = NULL, section_id = NULL, backlog = 0
             WHERE id IN (SELECT id FROM sync_news WHERE tbl = 'task' AND is_new)
             AND deleted_at IS NULL AND done_at IS NULL
             AND project_id IN (SELECT id FROM project WHERE deleted_at > 1)
             AND project_id NOT IN (SELECT id FROM sync_news WHERE tbl = 'project')",
        )?;
    }
    // The app clears away copies of a repeating task that nobody touched. If
    // somebody did, elsewhere, it comes back.
    let family: Vec<(String, String)> = db
        .prepare_cached(
            "SELECT m.id, y.stamps FROM task t JOIN task m ON m.id = t.id OR m.parent_id = t.id
             JOIN sync_row y ON y.tbl = 'task' AND y.key = json_object('id', m.id)
             WHERE t.deleted_at IS NOT NULL AND t.repeat_day IS NOT NULL AND m.deleted_at IS NOT NULL
             AND EXISTS(SELECT 1 FROM task f WHERE (f.id = t.id OR f.parent_id = t.id)
                 AND f.id IN (SELECT id FROM sync_news WHERE tbl = 'task'))
             AND EXISTS(SELECT 1 FROM task f WHERE (f.id = t.id OR f.parent_id = t.id)
                 AND (f.updated_at != f.created_at OR f.done_at IS NOT NULL OR f.deleted_at IS NULL
                      OR EXISTS(SELECT 1 FROM time_spent s WHERE s.task_id = f.id)))",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, stamps) in family {
        let stamps: Stamps = serde_json::from_str(&stamps).unwrap_or_default();
        if stamp_of(&stamps, "deleted_at") & 1 == 1 {
            cx.run("UPDATE task SET deleted_at = NULL WHERE id = ?1", &[&id])?;
        }
    }
    db.execute_batch(
        "UPDATE task SET parent_id = NULL WHERE parent_id IS NOT NULL AND
           NOT EXISTS(SELECT 1 FROM task p WHERE p.id = task.parent_id);
         UPDATE task SET parent_id = NULL WHERE id IN (
           SELECT c.id FROM task c JOIN task p ON p.id = c.parent_id WHERE p.parent_id IS NOT NULL);
         UPDATE task SET deleted_at = (SELECT p.deleted_at FROM task p WHERE p.id = task.parent_id)
           WHERE deleted_at IS NULL AND parent_id IN (SELECT id FROM task WHERE deleted_at IS NOT NULL);
         UPDATE task SET section_id = NULL,
                project_id = (SELECT p.project_id FROM task p WHERE p.id = task.parent_id)
           WHERE parent_id IS NOT NULL
           AND project_id IS NOT (SELECT p.project_id FROM task p WHERE p.id = task.parent_id);
         UPDATE task SET section_id = NULL WHERE section_id IS NOT NULL AND
           NOT EXISTS(SELECT 1 FROM section s WHERE s.id = task.section_id AND s.project_id IS task.project_id);
         UPDATE task SET repeat_id = NULL WHERE repeat_id IS NOT NULL AND
           (parent_id IS NOT NULL OR
            NOT EXISTS(SELECT 1 FROM repeat_cfg r WHERE r.id = task.repeat_id AND r.deleted_at IS NULL));
         UPDATE project SET folder_id = NULL WHERE folder_id IS NOT NULL AND
           NOT EXISTS(SELECT 1 FROM folder f WHERE f.id = project.folder_id);
         UPDATE folder SET parent_id = NULL WHERE parent_id IS NOT NULL AND
           NOT EXISTS(SELECT 1 FROM folder f WHERE f.id = folder.parent_id);
         WITH RECURSIVE up(id, at, n) AS (
             SELECT id, parent_id, 1 FROM folder WHERE parent_id IS NOT NULL
             UNION ALL SELECT up.id, f.parent_id, n + 1 FROM up JOIN folder f ON f.id = up.at
                       WHERE f.parent_id IS NOT NULL AND n < 50)
         UPDATE folder SET parent_id = NULL WHERE id IN (SELECT id FROM up WHERE at = id);",
    )?;
    Ok(())
}

/// Both had a tag "home": from now on it is one. Only for what has just come
/// together, since one device may have two of a name on purpose.
fn one_of_each(cx: &Cx) -> Result<()> {
    let db = cx.db;
    for table in ["project", "tag", "habit"] {
        let kind = if table == "habit" { "kind" } else { "''" };
        let here = if table == "tag" { "" } else { "AND x.archived_at IS NULL" };
        let rows: Vec<(String, String, bool)> = db
            .prepare_cached(&format!(
                "SELECT x.id, {kind} || ':' || x.title, n.is_new IS 1 FROM {table} x
                 LEFT JOIN sync_news n ON n.tbl = '{table}' AND n.id = x.id
                 WHERE x.deleted_at IS NULL {here} ORDER BY x.created_at, x.id"
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut first: BTreeMap<String, (String, bool)> = BTreeMap::new();
        for (id, title, is_new) in rows {
            let name = normalize(title.trim()).to_lowercase();
            match first.get(&name) {
                Some((_, was_new)) if is_new || *was_new => {
                    cx.run(&format!("UPDATE {table} SET deleted_at = ?2 WHERE id = ?1"), &[&id, &SAME_AS])?;
                }
                Some(_) => {}
                None => {
                    first.insert(name, (id, is_new));
                }
            }
        }
        // Whatever leads to one that is no longer, also from a device that has
        // yet to hear of it.
        let away: Vec<(String, String)> = db
            .prepare_cached(&format!(
                "SELECT x.id, {kind} || ':' || x.title FROM {table} x WHERE x.deleted_at = ?1"
            ))?
            .query_map([SAME_AS], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (old, title) in away {
            if let Some((new, _)) = first.get(&normalize(title.trim()).to_lowercase()) {
                lead_to(cx, table, &old, new)?;
            }
        }
    }
    Ok(())
}

fn lead_to(cx: &Cx, table: &str, old: &str, new: &str) -> Result<()> {
    let both: [&dyn rusqlite::types::ToSql; 2] = [&old, &new];
    match table {
        "project" => {
            for of in ["task", "section", "note"] {
                cx.run(&format!("UPDATE {of} SET project_id = ?2 WHERE project_id = ?1"), &both)?;
            }
        }
        "tag" => {
            cx.run(
                "INSERT OR IGNORE INTO task_tag SELECT task_id, ?2, pos FROM task_tag WHERE tag_id = ?1",
                &both,
            )?;
            cx.run("DELETE FROM task_tag WHERE tag_id = ?1", &[&old])?;
        }
        _ => {
            cx.run(
                "INSERT INTO habit_day SELECT ?2, day, value FROM habit_day WHERE habit_id = ?1
                 ON CONFLICT DO UPDATE SET value = max(value, excluded.value) WHERE excluded.value > value",
                &both,
            )?;
            cx.run("DELETE FROM habit_day WHERE habit_id = ?1", &[&old])?;
        }
    }
    for (of, column) in [("board", "panels"), ("repeat_cfg", "template")] {
        cx.run(
            &format!("UPDATE {of} SET {column} = replace({column}, ?1, ?2) WHERE instr({column}, ?1)"),
            &both,
        )?;
    }
    Ok(())
}

// Putting back an earlier copy

/// Everything about other devices, from the data that a copy is to replace.
pub fn survive(db: &Connection, before: &str) -> rusqlite::Result<bool> {
    db.execute("ATTACH ?1 AS old", [before])?;
    let done = compare(db);
    let detached = db.execute_batch("DETACH old");
    let on = done?;
    detached.map(|()| on)
}

/// To other devices, putting back a copy is one large change like any other.
fn compare(db: &Connection) -> rusqlite::Result<bool> {
    turn_off(db)?;
    if !db.prepare("SELECT 1 FROM old.runtime WHERE key = 'sync'")?.exists([])? {
        return Ok(false);
    }
    db.execute_batch(
        "BEGIN IMMEDIATE;
         INSERT INTO sync_row SELECT * FROM old.sync_row;
         INSERT INTO runtime SELECT * FROM old.runtime WHERE key LIKE 'sync%';
         INSERT INTO sync_set SELECT y.* FROM old.sync_set y JOIN old.change_set o ON o.id = y.set_id
           JOIN main.change_set s ON s.id = o.id AND s.at = o.at AND s.items = o.items;
         UPDATE runtime SET value = (SELECT coalesce(max(id), 0) FROM change_set) WHERE key = 'sync_sets';
         DELETE FROM change_log;",
    )?;
    for table in SYNCED {
        let cols = columns(db, table)?;
        let object = |row: &str, keys: bool| {
            let fields: Vec<String> =
                cols.iter().filter(|(_, k)| *k || !keys).map(|(c, _)| format!("'{c}', {row}.{c}")).collect();
            format!("json_object({})", fields.join(", "))
        };
        let on: Vec<String> = cols.iter().filter(|(_, k)| *k).map(|(c, _)| format!("a.{c} = b.{c}")).collect();
        let (on, key) = (on.join(" AND "), &cols.iter().find(|(_, k)| *k).expect("a key").0);
        db.execute_batch(&format!(
            "INSERT INTO change_log(tbl, key, before, after, undo)
               SELECT '{table}', {}, {}, NULL, 0 FROM old.{table} a LEFT JOIN main.{table} b ON {on} WHERE b.{key} IS NULL;
             INSERT INTO change_log(tbl, key, before, after, undo)
               SELECT '{table}', {}, CASE WHEN a.{key} IS NOT NULL THEN {} END, {}, 0
               FROM main.{table} b LEFT JOIN old.{table} a ON {on}
               WHERE a.{key} IS NULL OR {} != {};",
            object("a", true), object("a", false),
            object("b", true), object("a", false), object("b", false),
            object("a", false), object("b", false),
        ))?;
    }
    db.execute_batch("COMMIT")?;
    Ok(true)
}

#[cfg(test)]
mod tests;
