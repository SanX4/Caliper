use super::*;
use crate::store::{Clock, Store};
use crate::Now;
use caliper_protocol::Actor;
use chrono::NaiveDateTime;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

struct Device {
    store: Store,
    now: Arc<AtomicI64>,
}

fn ms(text: &str) -> i64 {
    text.parse::<NaiveDateTime>().unwrap().and_utc().timestamp_millis()
}

fn clock(now: &Arc<AtomicI64>, skew: i64) -> Clock {
    let now = now.clone();
    Box::new(move || {
        let ms = now.load(Ordering::SeqCst) + skew;
        Now { ms, local: chrono::DateTime::from_timestamp_millis(ms).unwrap().naive_utc() }
    })
}

fn start() -> Arc<AtomicI64> {
    Arc::new(AtomicI64::new(ms("2026-03-04T09:00:00")))
}

impl Device {
    /// One that is always there, as a computer, or one that is not, as a phone.
    /// `skew`: how wrong its clock is.
    fn new(now: &Arc<AtomicI64>, dir: &std::path::Path, name: &str, phone: bool, skew: i64) -> Self {
        let file = dir.join(format!("{name}.db"));
        let open = if phone { Store::open_unattended } else { Store::open };
        Device { store: open(&file, clock(now, skew)).unwrap(), now: now.clone() }
    }
    fn pass(&self, seconds: i64) {
        self.now.fetch_add(seconds * 1000, Ordering::SeqCst);
    }
    fn by(&mut self, actor: Actor, method: &str, params: Value) -> std::result::Result<Value, ApiError> {
        self.pass(1);
        self.store.call(method, params, &actor, None).map(|r| r.value)
    }
    fn user(&mut self, method: &str, params: Value) -> Value {
        self.by(Actor::user(), method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
    }
    fn add(&mut self, text: &str) -> String {
        let v = self.user("add_tasks", json!({ "tasks": [{ "text": text }] }));
        v["tasks"][0]["id"].as_str().unwrap().to_string()
    }
    fn set(&mut self, id: &str, mut fields: Value) {
        fields["id"] = json!(id);
        self.user("update_tasks", json!({ "tasks": [fields] }));
    }
    fn task(&mut self, id: &str) -> Value {
        self.user("get_task", json!({ "id": id }))
    }
    fn titles(&mut self) -> Vec<String> {
        let mut all: Vec<String> = self.texts("SELECT title FROM task WHERE deleted_at IS NULL");
        all.sort();
        all
    }
    fn texts(&self, sql: &str) -> Vec<String> {
        self.store.db.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    }
    fn count(&self, sql: &str) -> i64 {
        self.store.db.query_row(sql, [], |r| r.get(0)).unwrap()
    }
    /// All that devices have in common.
    fn all(&self) -> BTreeMap<String, Vec<String>> {
        let db = &self.store.db;
        SYNCED
            .iter()
            .map(|table| {
                let cols: Vec<String> =
                    columns(db, table).unwrap().iter().map(|(c, _)| format!("'{c}', {c}")).collect();
                let only = match *table {
                    "setting" => format!("WHERE key IN ('{}')", SHARED.join("', '")),
                    _ => String::new(),
                };
                let mut rows = self.texts(&format!("SELECT json_object({}) FROM {table} {only}", cols.join(", ")));
                rows.sort();
                (table.to_string(), rows)
            })
            .collect()
    }
}

/// One exchange, which breaks off after so many messages.
fn exchange(a: &mut Device, b: &mut Device, messages: usize) {
    a.store.sync_on(true).unwrap();
    b.store.sync_on(false).unwrap();
    let of = |d: &mut Device| d.store.sync_hello(None).unwrap().device;
    let (ida, idb) = (of(a), of(b));
    let (ha, hb) = (a.store.sync_hello(Some(&idb)).unwrap(), b.store.sync_hello(Some(&ida)).unwrap());
    let mut from_a = a.store.sync_begin(&idb, &hb.have).unwrap();
    let mut from_b = b.store.sync_begin(&ida, &ha.have).unwrap();
    let (mut a_done, mut b_done) = (false, false);
    for i in 0..messages {
        a.pass(0);
        if i % 2 == 0 {
            let (batch, upto) = a.store.sync_collect(&idb, from_a).unwrap();
            let batch: Batch = serde_json::from_str(&json!(batch).to_string()).unwrap();
            from_a = upto;
            a_done = batch.is_empty();
            b.store.sync_apply(&ha, &batch).unwrap();
        } else {
            let (batch, upto) = b.store.sync_collect(&ida, from_b).unwrap();
            let batch: Batch = serde_json::from_str(&json!(batch).to_string()).unwrap();
            from_b = upto;
            b_done = batch.is_empty();
            a.store.sync_apply(&hb, &batch).unwrap();
        }
        if a_done && b_done {
            return;
        }
    }
}

fn sync(a: &mut Device, b: &mut Device) {
    exchange(a, b, 2000);
}

fn pair(name: &str) -> (Device, Device, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("caliper-sync-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = start();
    (Device::new(&now, &dir, "pc", false, 0), Device::new(&now, &dir, "phone", true, 0), dir)
}

fn same(a: &Device, b: &Device, what: &str) {
    let (x, y) = (a.all(), b.all());
    for table in SYNCED {
        let only = |p: &Vec<String>, q: &Vec<String>| p.iter().filter(|r| !q.contains(r)).cloned().collect::<Vec<_>>().join("\n  ");
        let (p, q) = (only(&x[table], &y[table]), only(&y[table], &x[table]));
        if p != q {
            let first = x[table].iter().find(|r| !y[table].contains(r)).or(y[table].iter().find(|r| !x[table].contains(r)));
            let id = object(first.unwrap()).get("id").cloned().unwrap_or_default();
            for d in [a, b] {
                let rows = "SELECT json_array(stamps, gone, seq, src) FROM sync_row WHERE key = '";
                println!("{:?}", d.texts(&format!("{rows}{}'", json!({ "id": id }))));
                println!("{:?}", d.texts("SELECT key || value FROM runtime WHERE key LIKE 'sync%'"));
            }
        }
        assert!(p == q, "{what}: {table} differs\n  {p}\nand\n  {q}");
    }
}

#[test]
fn two_lists_become_one() {
    let (mut pc, mut phone, _) = pair("one");
    pc.user("set_settings", json!({ "week_start": 0, "theme": "dark" }));
    phone.user("set_settings", json!({ "week_start": 6, "language": "fa" }));
    pc.user("manage_projects", json!({ "create": [{ "title": "Home" }] }));
    phone.user("manage_projects", json!({ "create": [{ "title": "home" }, { "title": "Trip" }] }));
    pc.add("Fix tap +Home #diy");
    let bulb = phone.add("Change bulb +home #DIY #quick");
    phone.add("Book hotel +Trip");
    for d in [&mut pc, &mut phone] {
        d.user("manage_habits", json!({ "create": [{ "title": "Water" }] }));
        d.user("manage_habits", json!({ "log": [{ "habit": "Water", "add": 2 }] }));
    }
    phone.user("manage_habits", json!({ "log": [{ "habit": "Water", "add": 1 }] }));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "after the first exchange");
    for d in [&mut pc, &mut phone] {
        assert_eq!(d.titles(), ["Book hotel", "Change bulb", "Fix tap"]);
        let lists = d.user("get_lists", json!({}));
        let names = |v: &Value| v.as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(names(&lists["projects"]), ["Home", "Trip"]);
        assert_eq!(names(&lists["tags"]), ["diy", "quick"]);
        assert_eq!(d.task(&bulb)["tags"], json!(["diy", "quick"]));
        assert_eq!(d.task(&bulb)["project"], "Home");
        assert_eq!(d.user("manage_habits", json!({}))["habits"][0]["today"], 3);
        assert_eq!(d.user("get_settings", json!({}))["week_start"], 0, "the computer leads");
    }
    assert_eq!(phone.user("get_settings", json!({}))["language"], "fa", "that is up to each device");
    assert_eq!(phone.user("get_settings", json!({}))["theme"], "system");

    // Nothing more to say.
    let peer = phone.store.sync_hello(None).unwrap().device;
    let have = phone.store.sync_hello(Some(&pc.store.sync_hello(None).unwrap().device)).unwrap().have;
    let since = pc.store.sync_begin(&peer, &have).unwrap();
    assert!(pc.store.sync_collect(&peer, since).unwrap().0.is_empty());
}

#[test]
fn fields_are_merged_one_by_one() {
    let (mut pc, mut phone, _) = pair("fields");
    let id = pc.add("Call Sara @today 10:00");
    sync(&mut pc, &mut phone);
    pc.set(&id, json!({ "title": "Call Sara back", "notes": "old" }));
    phone.set(&id, json!({ "due": "2026-03-06", "notes": "new", "add_tags": ["calls"] }));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "both edited it");
    let t = pc.task(&id);
    assert_eq!((&t["title"], &t["due"], &t["notes"]), (&json!("Call Sara back"), &json!("2026-03-06"), &json!("new")));
    assert_eq!(t["tags"], json!(["calls"]));

    // Finished on one and thrown away for good on the other, a little earlier.
    let other = pc.add("Old news");
    sync(&mut pc, &mut phone);
    pc.user("delete_tasks", json!({ "ids": [other] }));
    pc.user("empty_trash", json!({}));
    phone.set(&other, json!({ "title": "Not so old" }));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "one threw it away");
    assert_eq!(pc.task(&other)["title"], "Not so old", "an edit after that brings it back");
    phone.user("delete_tasks", json!({ "ids": [other] }));
    phone.user("empty_trash", json!({}));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "gone");
    assert_eq!(pc.titles(), ["Call Sara back"]);
}

#[test]
fn a_wrong_clock_does_not_freeze_things() {
    let (mut pc, _, dir) = pair("clock");
    let now = pc.now.clone();
    let mut phone = Device::new(&now, &dir, "fast", true, 3 * 86_400_000);
    let id = phone.add("From the future");
    sync(&mut pc, &mut phone);
    pc.set(&id, json!({ "title": "Seen now" }));
    sync(&mut pc, &mut phone);
    assert_eq!(phone.task(&id)["title"], "Seen now", "a later change wins, whatever the clocks say");
}

#[test]
fn time_adds_up() {
    let (mut pc, mut phone, _) = pair("time");
    let id = pc.add("Write");
    pc.user("timer", json!({ "action": "log", "task": id, "minutes": 30 }));
    sync(&mut pc, &mut phone);
    pc.user("timer", json!({ "action": "log", "task": id, "minutes": 10 }));
    phone.user("timer", json!({ "action": "log", "task": id, "minutes": 5 }));
    phone.user("timer", json!({ "action": "log", "task": id, "minutes": -20 }));
    sync(&mut pc, &mut phone);
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "time");
    assert_eq!(pc.task(&id)["spent_min"], 25.0);
    // More taken off than one of them had.
    pc.user("timer", json!({ "action": "log", "task": id, "minutes": -25 }));
    phone.user("timer", json!({ "action": "log", "task": id, "minutes": -25 }));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "none left");
    pc.user("timer", json!({ "action": "log", "task": id, "minutes": 7 }));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "begun again");
    assert_eq!(phone.task(&id)["spent_min"], 7.0);
}

#[test]
fn there_is_one_timer() {
    let (mut pc, mut phone, _) = pair("timer");
    let (a, b) = (pc.add("A"), pc.add("B"));
    sync(&mut pc, &mut phone);
    let minutes = |d: &mut Device, id: &str| d.task(id)["spent_min"].as_f64().unwrap_or(0.0).round();

    // Started on the phone, seen and stopped on the computer.
    phone.user("timer", json!({ "action": "start", "task": a }));
    sync(&mut pc, &mut phone);
    pc.pass(30 * 60);
    let seen = pc.user("timer", json!({}));
    assert_eq!((&seen["running"], seen["spent_min"].as_f64().unwrap().round()), (&json!(true), 30.0));
    pc.user("timer", json!({ "action": "stop" }));
    pc.pass(45 * 60);
    // The phone hears of it late.
    sync(&mut pc, &mut phone);
    sync(&mut pc, &mut phone);
    assert_eq!(phone.user("timer", json!({}))["running"], false);
    assert_eq!((minutes(&mut pc, &a), minutes(&mut phone, &a)), (30.0, 30.0));

    // The phone goes on with something else while the computer cannot hear it.
    pc.user("timer", json!({ "action": "start", "task": a }));
    sync(&mut pc, &mut phone);
    for _ in 0..20 {
        pc.pass(60);
        pc.store.checkpoint().unwrap();
    }
    phone.user("timer", json!({ "action": "start", "task": b }));
    for _ in 0..10 {
        pc.pass(60);
        pc.store.checkpoint().unwrap();
    }
    sync(&mut pc, &mut phone);
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "after the switch");
    assert_eq!(pc.user("timer", json!({}))["title"], "B");
    assert_eq!((minutes(&mut pc, &a), minutes(&mut pc, &b)), (50.0, 10.0));

    // Leaving the computer does not stop the one on the phone.
    pc.store.shut_down().unwrap();
    assert_eq!(pc.user("timer", json!({}))["title"], "B");
    pc.store.tick().unwrap();
    sync(&mut pc, &mut phone);
    assert_eq!(phone.user("timer", json!({}))["title"], "B");

    // A focus session is there on both.
    phone.user("focus", json!({ "action": "start", "minutes": 25, "task": a }));
    sync(&mut pc, &mut phone);
    assert_eq!(pc.user("focus", json!({}))["active"], true);
    pc.pass(25 * 60);
    pc.user("focus", json!({ "action": "stop" }));
    sync(&mut pc, &mut phone);
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "after the session");
    assert_eq!(phone.user("focus", json!({}))["active"], false);
    assert_eq!(phone.user("timer", json!({}))["running"], false);
    assert_eq!(minutes(&mut phone, &a), 75.0);
    assert_eq!(phone.user("get_report", json!({}))["focus_min"].as_f64().unwrap().round(), 25.0);
}

#[test]
fn repeating_tasks_come_once() {
    let (mut pc, mut phone, _) = pair("repeat");
    let id = pc.add("Water plants @every day");
    pc.user("add_tasks", json!({ "tasks": [{ "text": "Report @every day", "subtasks": [{ "title": "Numbers" }] }] }));
    sync(&mut pc, &mut phone);
    phone.set(&id, json!({ "done": true }));
    // Both make the copies of the next days while apart.
    for _ in 0..3 {
        pc.pass(86_400);
        phone.user("get_view", json!({ "view": "today" }));
    }
    let today = phone.texts("SELECT id FROM task WHERE title = 'Water plants' AND due_day = '2026-03-07'");
    phone.set(&today[0], json!({ "done": true }));
    pc.user("get_view", json!({ "view": "today" }));
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "after three days");
    assert_eq!(pc.count("SELECT count(*) FROM task WHERE title = 'Water plants' AND due_day = '2026-03-07'"), 1);
    assert_eq!(pc.task(&today[0])["done"], true, "what was done on the phone stays done");

    // A copy that one of them cleared away was worked on by the other.
    let last = pc.texts("SELECT id FROM task WHERE title = 'Report' AND deleted_at IS NULL AND due_day = '2026-03-07'");
    let numbers = phone.texts(&format!("SELECT id FROM task WHERE parent_id = '{}'", last[0]));
    phone.set(&numbers[0], json!({ "done": true }));
    pc.pass(86_400);
    pc.user("get_view", json!({ "view": "today" }));
    assert_eq!(pc.texts("SELECT id FROM task WHERE title = 'Report' AND deleted_at IS NULL").len(), 1);
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "after a day more");
    assert!(pc.texts("SELECT id FROM task WHERE title = 'Report' AND deleted_at IS NULL").contains(&last[0]));
    assert_eq!(pc.task(&numbers[0])["done"], true);
}

#[test]
fn what_an_ai_did_can_be_taken_back_elsewhere() {
    let (mut pc, mut phone, _) = pair("ai");
    let id = pc.add("Plan the week");
    sync(&mut pc, &mut phone);
    let ai = || Actor::ai("claude");
    pc.by(ai(), "update_tasks", json!({ "tasks": [{ "id": id, "title": "Plan it all" }] })).unwrap();
    pc.by(ai(), "add_tasks", json!({ "tasks": [{ "text": "Buy a planner" }] })).unwrap();
    sync(&mut pc, &mut phone);
    assert_eq!(phone.titles(), ["Buy a planner", "Plan it all"]);
    let list = phone.user("list_ai_changes", json!({}));
    let steps = list["changes"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!((&steps[0]["by"], &steps[0]["action"]), (&json!("claude"), &json!("add_tasks")));
    for step in steps {
        phone.user("undo", json!({ "change_id": step["change_id"] }));
    }
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "taken back");
    assert_eq!(pc.titles(), ["Plan the week"]);
    let list = pc.user("list_ai_changes", json!({}));
    assert!(list["changes"].as_array().unwrap().iter().all(|c| c["undone"] == true), "{list}");
    // The phone's own undo is about the phone.
    assert!(pc.by(Actor::user(), "undo", json!({ "change_id": list["changes"][0]["change_id"] })).is_err());
}

#[test]
fn references_stay_sound() {
    let (mut pc, mut phone, _) = pair("sound");
    let ids: Vec<String> = ["A", "B", "C"].iter().map(|t| pc.add(t)).collect();
    pc.user("manage_projects", json!({ "create": [{ "title": "P" }, { "title": "Q" }] }));
    pc.user("manage_projects", json!({ "kind": "folder", "create": [{ "title": "F" }, { "title": "G" }] }));
    pc.user("manage_projects", json!({ "kind": "section", "create": [{ "title": "S", "project": "P" }] }));
    sync(&mut pc, &mut phone);
    pc.set(&ids[0], json!({ "parent": ids[1] }));
    phone.set(&ids[1], json!({ "parent": ids[2] }));
    pc.user("manage_projects", json!({ "kind": "folder", "update": [{ "id": "F", "parent": "G" }] }));
    phone.user("manage_projects", json!({ "kind": "folder", "update": [{ "id": "G", "parent": "F" }] }));
    pc.user("manage_projects", json!({ "delete": ["Q"] }));
    let kept = phone.add("Late idea +Q");
    pc.user("manage_projects", json!({ "kind": "section", "delete": ["S"] }));
    phone.user("add_tasks", json!({ "tasks": [{ "title": "In S", "project": "P", "section": "S" }] }));
    sync(&mut pc, &mut phone);
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "sound");
    sound(&pc);
    assert!(phone.task(&kept).get("project").is_none(), "it is in the inbox");
    assert_eq!(pc.count("SELECT count(*) FROM folder"), 2);
}

fn sound(d: &Device) {
    for (what, sql) in [
        ("a parent is missing or nested", "SELECT count(*) FROM task t WHERE parent_id IS NOT NULL AND
            NOT EXISTS(SELECT 1 FROM task p WHERE p.id = t.parent_id AND p.parent_id IS NULL)"),
        ("a live subtask of a deleted task", "SELECT count(*) FROM task t JOIN task p ON p.id = t.parent_id
            WHERE t.deleted_at IS NULL AND p.deleted_at IS NOT NULL"),
        ("a section of another project", "SELECT count(*) FROM task t WHERE section_id IS NOT NULL AND
            NOT EXISTS(SELECT 1 FROM section s WHERE s.id = t.section_id AND s.project_id IS t.project_id)"),
        ("a time without a day", "SELECT count(*) FROM task WHERE due_time IS NOT NULL AND due_day IS NULL"),
        ("folders in a circle", "WITH RECURSIVE up(id, at, n) AS (SELECT id, parent_id, 1 FROM folder
            UNION ALL SELECT up.id, f.parent_id, n + 1 FROM up JOIN folder f ON f.id = up.at WHERE n < 60)
            SELECT count(*) FROM up WHERE at = id"),
        ("done without a day", "SELECT count(*) FROM task WHERE (done_at IS NULL) != (done_day IS NULL)"),
    ] {
        assert_eq!(d.count(sql), 0, "{what}");
    }
}

#[test]
fn an_earlier_copy_counts_as_a_change() {
    let (mut pc, mut phone, _) = pair("restore");
    let id = pc.add("Keep me");
    pc.user("timer", json!({ "action": "log", "task": id, "minutes": 5 }));
    sync(&mut pc, &mut phone);
    let name = pc.user("back_up", json!({}))["backups"][0]["name"].clone();
    pc.pass(60);
    pc.set(&id, json!({ "title": "Spoiled" }));
    pc.user("timer", json!({ "action": "log", "task": id, "minutes": 50 }));
    pc.add("Rubbish");
    sync(&mut pc, &mut phone);
    let own = phone.add("Mine");
    pc.user("restore_backup", json!({ "name": name }));
    sync(&mut pc, &mut phone);
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "put back");
    assert_eq!(phone.titles(), ["Keep me", "Mine"]);
    assert_eq!(phone.task(&id)["spent_min"], 5.0);
    assert_eq!(pc.task(&own)["title"], "Mine");
}

#[test]
fn a_damaged_copy_is_filled_up_again() {
    let (mut pc, mut phone, dir) = pair("damaged");
    pc.add("One");
    pc.user("back_up", json!({}));
    sync(&mut pc, &mut phone);
    pc.user("back_up", json!({}));
    pc.pass(5);
    let two = pc.add("Two");
    sync(&mut pc, &mut phone);
    phone.set(&two, json!({ "title": "Two and a half" }));
    let now = pc.now.clone();
    drop(pc);
    std::fs::write(dir.join("pc.db"), "not a database at all").unwrap();
    for extra in ["pc.db-wal", "pc.db-shm"] {
        let _ = std::fs::remove_file(dir.join(extra));
    }
    let mut pc = Device::new(&now, &dir, "pc", false, 0);
    assert_eq!(pc.titles(), ["One"]);
    pc.add("Three");
    sync(&mut pc, &mut phone);
    same(&pc, &phone, "filled up");
    assert_eq!(phone.titles(), ["One", "Three", "Two and a half"]);
}

/// Only the part that had become a task of its own is here, as after a link that
/// broke off. Then this device makes the copy of that day itself.
#[test]
fn a_day_can_come_again_for_half_a_copy() {
    let (mut pc, phone, dir) = pair("half");
    pc.user("add_tasks", json!({ "tasks": [{ "text": "Water @every day", "subtasks": [{ "title": "Ferns" }] }] }));
    let [ferns, water] = ["Ferns", "Water"].map(|t| pc.texts(&format!("SELECT id FROM task WHERE title = '{t}'"))[0].clone());
    // Those of the second day are made by the app.
    drop(pc);
    let now = phone.now.clone();
    now.fetch_add(86_400_000, Ordering::SeqCst);
    let mut pc = Device::new(&now, &dir, "pc", false, 0);
    pc.store.new_day().unwrap();
    let new = |d: &Device, t: &str, old: &str| d.texts(&format!("SELECT id FROM task WHERE title = '{t}' AND id != '{old}'"))[0].clone();
    let (ferns, water) = (new(&pc, "Ferns", &ferns), new(&pc, "Water", &water));
    pc.set(&ferns, json!({ "parent": null }));
    pc.user("delete_tasks", json!({ "ids": [water] }));
    pc.user("empty_trash", json!({}));
    pc.store.db.execute("UPDATE repeat_cfg SET last_created_day = '2026-03-04', skipped = '[]'", []).unwrap();
    drop(pc);
    let mut pc = Device::new(&now, &dir, "pc", false, 0);
    pc.store.new_day().unwrap();
    assert_eq!(pc.texts(&format!("SELECT id FROM task WHERE id = '{water}'")), [water.as_str()]);
    assert_eq!(pc.user("get_task", json!({ "id": ferns }))["parent_id"], Value::Null);
}

/// Numbers that look random and are the same each time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
    fn pick(&mut self, from: &[String]) -> String {
        from.get(self.roll(from.len().max(1))).cloned().unwrap_or_default()
    }
}

/// Something a person or an AI may do. What makes no sense is refused.
fn act(d: &mut Device, dice: &mut Dice, n: usize) {
    let tasks = d.texts("SELECT id FROM task ORDER BY id");
    let (one, two) = (dice.pick(&tasks), dice.pick(&tasks));
    let name = format!("N{}", dice.roll(5));
    let day = format!("2026-03-{:02}", 1 + dice.roll(20));
    let actor = if dice.roll(4) == 0 { Actor::ai("claude") } else { Actor::user() };
    let edit = |fields: Value| ("update_tasks", json!({ "tasks": [fields] }));
    let (method, params) = match dice.roll(34) {
        0..=3 => ("add_tasks", json!({ "tasks": [{ "text": format!("T{n} +{name} #{name}") }] })),
        4 => ("add_tasks", json!({ "tasks": [{ "text": format!("R{n} @every day"), "subtasks": [{ "title": "s" }] }] })),
        5 => edit(json!({ "id": one, "title": format!("E{n}") })),
        6 => edit(json!({ "id": one, "due": format!("{day}T10:00") })),
        7 => edit(json!({ "id": one, "due": null })),
        8 => edit(json!({ "id": one, "done": dice.roll(3) > 0 })),
        9 => edit(json!({ "id": one, "parent": two })),
        10 => edit(json!({ "id": one, "parent": null })),
        11 => edit(json!({ "id": one, "project": name })),
        12 => edit(json!({ "id": one, "add_tags": [name] })),
        13 => edit(json!({ "id": one, "remove_tags": [name] })),
        14 => edit(json!({ "id": one, "position": { "list": "project", "to": "top" } })),
        15 => edit(json!({ "id": one, "repeat": null })),
        16 => edit(json!({ "id": one, "repeat": "every 2 days" })),
        17 => ("delete_tasks", json!({ "ids": [one] })),
        18 => ("restore_tasks", json!({ "ids": [one] })),
        19 if dice.roll(4) == 0 => ("empty_trash", json!({})),
        20 => ("timer", json!({ "action": "start", "task": one })),
        21 => ("timer", json!({ "action": "stop" })),
        22 => ("timer", json!({ "action": "log", "task": one, "minutes": dice.roll(60) as i64 - 20, "day": day })),
        23 => ("manage_projects", json!({ "create": [{ "title": name }] })),
        24 => ("manage_projects", json!({ "delete": [name] })),
        25 => ("manage_projects", json!({ "kind": "section", "create": [{ "title": format!("S{n}"), "project": name }] })),
        26 => ("manage_projects", json!({ "kind": "folder", "create": [{ "title": format!("F{}", n % 7) }] })),
        27 => ("manage_projects", json!({ "kind": "folder", "update": [{ "id": format!("F{}", dice.roll(7)), "parent": format!("F{}", dice.roll(7)) }] })),
        28 => ("manage_habits", json!({ "create": [{ "title": name }] })),
        29 => ("manage_habits", json!({ "log": [{ "habit": name, "add": 1, "day": day }] })),
        30 => ("manage_notes", json!({ "create": [{ "content": format!("note {n}") }] })),
        31 => ("manage_tags", json!({ "delete": [name] })),
        32 => ("set_settings", json!({ "focus_min": 10 + dice.roll(50) })),
        _ => ("undo", json!({})),
    };
    let _ = d.by(actor, method, params);
}

/// Three devices, apart most of the time, whose exchanges break off anywhere.
fn random(seed: u64) {
    let dir = std::env::temp_dir().join(format!("caliper-sync-random-{seed}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let now = start();
    let mut dice = Dice(seed * 0x9e37_79b9 + 1);
    let mut all = [
        Device::new(&now, &dir, "pc", false, 0),
        Device::new(&now, &dir, "phone", true, 90_000),
        Device::new(&now, &dir, "tablet", true, -40_000),
    ];
    let mut made: Vec<String> = vec![];
    for n in 0..240 {
        let i = dice.roll(3);
        act(&mut all[i], &mut dice, n);
        now.fetch_add(dice.roll(3_000_000) as i64, Ordering::SeqCst);
        if dice.roll(9) == 0 {
            let messages = if dice.roll(2) == 0 { dice.roll(8) } else { 2000 };
            let i = 1 + dice.roll(2);
            let (pc, others) = all.split_at_mut(1);
            exchange(&mut pc[0], &mut others[i - 1], messages);
        }
        if n % 40 == 0 {
            made.extend(all.iter().flat_map(|d| d.texts("SELECT id FROM task WHERE EXISTS(SELECT 1 FROM sync_row)")));
        }
    }
    // Everything has reached everyone after a few rounds, and then stays.
    for _ in 0..4 {
        let (pc, others) = all.split_at_mut(1);
        for other in others {
            sync(&mut pc[0], other);
        }
    }
    let what = format!("seed {seed}");
    same(&all[0], &all[1], &what);
    same(&all[0], &all[2], &what);
    all.iter().for_each(sound);
    let running: Vec<Value> = all.iter_mut().map(|d| d.user("timer", json!({}))["task_id"].clone()).collect();
    assert!(running.windows(2).all(|w| w[0] == w[1]), "{what}: {running:?}");
    // A task is only gone if somebody emptied the trash.
    for id in made {
        let key = json!({ "id": id }).to_string();
        let there = "SELECT count(*) FROM task WHERE id = ?1";
        let gone = "SELECT count(*) FROM sync_row WHERE tbl = 'task' AND key = ?1 AND gone > 0";
        let db = &all[0].store.db;
        let count = |sql, x: &str| db.query_row(sql, [x], |r| r.get::<_, i64>(0)).unwrap();
        assert!(count(there, &id) + count(gone, &key) > 0, "{what}: {id} got lost");
    }
    drop(all);
    let _ = std::fs::remove_dir_all(&dir);
}

/// With more of them: CALIPER_SEEDS=200 cargo test -p caliper-core random_changes
#[test]
fn random_changes_end_the_same() {
    let each = std::env::var("CALIPER_SEEDS").map_or(8, |n| n.parse::<u64>().unwrap() / 4);
    std::thread::scope(|s| {
        for t in 0..4 {
            s.spawn(move || (0..each).for_each(|i| random(1 + t + 4 * i)));
        }
    });
}
