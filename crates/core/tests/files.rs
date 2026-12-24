//! Backups on disk, and importing the original app's.

use caliper_core::store::Store;
use caliper_core::Now;
use caliper_protocol::{Actor, ApiError};
use chrono::NaiveDateTime;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("caliper-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
    fn db(&self) -> PathBuf {
        self.0.join("caliper.db")
    }
    fn files(&self) -> Vec<String> {
        let dir = std::fs::read_dir(&self.0).unwrap();
        dir.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct App {
    store: Store,
    now: Arc<AtomicI64>,
}

fn ms(text: &str) -> i64 {
    text.parse::<NaiveDateTime>().unwrap().and_utc().timestamp_millis()
}

fn clock(now: &Arc<AtomicI64>) -> caliper_core::store::Clock {
    let now = now.clone();
    Box::new(move || {
        let ms = now.load(Ordering::SeqCst);
        Now { ms, local: chrono::DateTime::from_timestamp_millis(ms).unwrap().naive_utc() }
    })
}

impl App {
    fn open(path: &Path) -> Self {
        let now = Arc::new(AtomicI64::new(ms("2026-03-04T09:00:00")));
        App { store: Store::open(path, clock(&now)).unwrap(), now }
    }
    fn at(&self, text: &str) {
        self.now.store(ms(text), Ordering::SeqCst);
    }
    fn call(&mut self, actor: Actor, method: &str, params: Value) -> Result<Value, ApiError> {
        self.now.fetch_add(1000, Ordering::SeqCst);
        self.store.call(method, params, &actor, None).map(|r| r.value)
    }
    fn user(&mut self, method: &str, params: Value) -> Value {
        self.call(Actor::user(), method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
    }
    fn add(&mut self, text: &str) -> String {
        let v = self.user("add_tasks", json!({ "tasks": [{ "text": text }] }));
        v["tasks"][0]["id"].as_str().unwrap().to_string()
    }
    fn titles(&mut self) -> Vec<String> {
        let v = self.user("search_tasks", json!({ "status": "all", "limit": 1000 }));
        let mut all: Vec<_> =
            v["tasks"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect();
        all.sort();
        all
    }
    fn kinds(&mut self) -> Vec<String> {
        let v = self.user("list_backups", json!({}));
        v["backups"].as_array().unwrap().iter().map(|b| b["kind"].as_str().unwrap().to_string()).collect()
    }
}

#[test]
fn a_copy_a_day_while_there_is_something_new() {
    let folder = Folder::new("daily");
    let mut app = App::open(&folder.db());
    assert!(!app.store.back_up_daily().unwrap(), "nothing to keep yet");
    let id = app.add("One");
    assert!(app.store.back_up_daily().unwrap());
    app.add("Two");
    assert!(!app.store.back_up_daily().unwrap(), "one a day");
    app.at("2026-03-05T09:00:00");
    assert!(app.store.back_up_daily().unwrap());
    app.at("2026-03-06T09:00:00");
    assert!(!app.store.back_up_daily().unwrap(), "nothing new");
    app.user("timer", json!({ "action": "start", "task": id }));
    app.at("2026-03-06T09:01:00");
    app.store.checkpoint().unwrap();
    assert!(app.store.back_up_daily().unwrap(), "time was spent");
    assert_eq!(app.kinds(), ["daily", "daily", "daily"]);
}

#[test]
fn restoring_brings_everything_back_and_can_be_taken_back() {
    let folder = Folder::new("restore");
    let mut app = App::open(&folder.db());
    let id = app.add("Keep #work 30m");
    app.user("set_settings", json!({ "calendar": "jalali" }));
    let made = app.user("back_up", json!({}));
    let name = made["backups"][0]["name"].clone();
    app.user("delete_tasks", json!({ "ids": [id] }));
    app.user("empty_trash", json!({}));
    app.user("set_settings", json!({ "calendar": "gregorian" }));
    app.add("Later");
    assert_eq!(app.titles(), ["Later"]);

    app.user("restore_backup", json!({ "name": name }));
    assert_eq!(app.titles(), ["Keep"]);
    assert_eq!(app.user("get_settings", json!({}))["calendar"], "jalali");
    // Changes are recorded again, so undo works.
    app.add("New");
    app.user("undo", json!({}));
    assert_eq!(app.titles(), ["Keep"]);

    // What was there before is a backup of its own.
    let all = app.user("list_backups", json!({}));
    assert_eq!(all["backups"][0]["kind"], "restore");
    app.user("restore_backup", json!({ "name": all["backups"][0]["name"] }));
    assert_eq!(app.titles(), ["Later"]);
    drop(app);
    assert_eq!(App::open(&folder.db()).titles(), ["Later"], "it is on disk too");
}

#[test]
fn a_file_that_is_no_backup_changes_nothing() {
    let folder = Folder::new("wrong");
    let mut app = App::open(&folder.db());
    app.add("One");
    let file = folder.0.join("other.db");
    std::fs::write(&file, "something else".repeat(100)).unwrap();
    for bad in [json!({ "file": file }), json!({ "name": "../caliper.db" }), json!({})] {
        app.call(Actor::user(), "restore_backup", bad).unwrap_err();
    }
    for bad in ["", "[]", "{}", r#"{"task":{},"project":{}}"#] {
        app.call(Actor::user(), "import_backup", json!({ "text": bad })).unwrap_err();
    }
    assert_eq!(app.titles(), ["One"]);
    assert_eq!(app.kinds(), [""; 0]);
}

#[test]
fn only_the_user_handles_backups() {
    let folder = Folder::new("ai");
    let mut app = App::open(&folder.db());
    app.add("One");
    let cli = Actor { kind: caliper_protocol::ActorKind::Cli, ..Actor::ai("cli") };
    for actor in [Actor::ai("claude"), cli] {
        for method in ["list_backups", "back_up", "restore_backup", "import_backup", "empty_trash"] {
            let e = app.call(actor.clone(), method, json!({})).unwrap_err();
            assert_eq!(e.code, "forbidden", "{method}");
        }
    }
}

#[test]
fn a_damaged_database_is_replaced_by_the_newest_good_copy() {
    let folder = Folder::new("damaged");
    let mut app = App::open(&folder.db());
    app.add("One");
    app.user("back_up", json!({}));
    app.at("2026-03-05T09:00:00");
    app.add("Two");
    app.user("back_up", json!({}));
    drop(app);
    let copies = folder.0.join("backups");
    let mut names: Vec<_> = std::fs::read_dir(&copies).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    std::fs::write(&names[1], "broken").unwrap();
    std::fs::write(folder.db(), "broken too, and long enough to be read as a header".repeat(200)).unwrap();

    let mut app = App::open(&folder.db());
    assert_eq!(app.titles(), ["One"]);
    assert_eq!(app.store.take_recovered().unwrap().name, names[0].file_name().unwrap().to_string_lossy());
    assert!(app.store.take_recovered().is_none());
    assert!(folder.files().iter().any(|f| f.starts_with("caliper.db.damaged-")), "the damaged file is kept");
}

fn original() -> Value {
    serde_json::from_str(include_str!("fixtures/original-backup.json")).unwrap()
}

#[test]
fn imports_the_original_apps_backup() {
    let folder = Folder::new("import");
    let mut app = App::open(&folder.db());
    app.user("manage_projects", json!({ "create": [{ "title": "website" }] }));
    app.add("Mine");
    let before = app.titles();
    let text = original().to_string();
    let done = app.user("import_backup", json!({ "text": text }));
    assert_eq!(
        done["added"],
        json!({ "projects": 1, "folders": 2, "tags": 2, "repeats": 2, "tasks": 8, "archived": 1,
                "sections": 1, "notes": 1, "habits": 2, "boards": 2, "day_notes": 1 })
    );
    assert_eq!(
        done["left_out"],
        json!({ "attachments": 1, "issue_links": 1, "sections": 1, "board_rules": 1 })
    );
    assert_eq!(app.kinds(), ["import"]);

    let t = app.user("get_task", json!({ "id": "t-header" }));
    assert_eq!(t["title"], "New header");
    assert_eq!(t["project"], "website", "the project that was here already");
    assert_eq!(t["section_id"], "sec-design");
    assert_eq!(t["tags"], json!(["ui"]));
    assert_eq!(t["due"], "2026-03-04T14:30");
    assert_eq!(t["remind_min"], 15);
    assert_eq!(t["deadline"], "2026-03-10");
    assert_eq!(t["priority"], "high");
    assert_eq!(t["notes"], "**bold**");
    assert_eq!(t["attachments"], json!([{ "title": "Docs", "path": "https://example.com/a" }]));
    let subs: Vec<_> = t["subtasks"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap()).collect();
    assert_eq!(subs, ["Sketch", "Code"], "in the parent's order");
    // An hour on the parent, 40 minutes of it on its subtasks.
    let day = app.user("get_report", json!({ "from": "2026-03-02", "to": "2026-03-02" }));
    assert_eq!(day["by_day"], json!([{ "day": "2026-03-02", "spent_min": 60.0 }]));

    let v = app.user("get_view", json!({ "view": "today" }));
    let today: Vec<_> = v["tasks"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect();
    assert_eq!(today, ["Second in today", "New header", "Water plants"]);
    let later = app.user("get_task", json!({ "id": "t-later" }));
    assert_eq!((&later["backlog"], &later["project"]), (&json!(true), &json!("Garden")));
    assert_eq!(app.user("get_task", json!({ "id": "t-planned" }))["due"], "2026-03-09");
    let old = app.user("search_tasks", json!({ "archived": true }));
    assert_eq!(old["tasks"][0]["title"], "Long done");

    let repeat = &app.user("get_task", json!({ "id": "t-weekly" }))["repeat"];
    assert_eq!(repeat["weekdays"], json!(["mon", "thu"]));
    let lists = app.user("get_lists", json!({}));
    let garden = lists["projects"].as_array().unwrap().iter().find(|p| p["title"] == "Garden").unwrap();
    assert_eq!(garden["color"], "#29A1AA");
    let habits = app.user("manage_habits", json!({}));
    assert_eq!(habits["habits"][0]["last_30_days"], json!({ "2026-03-03": 25.0 }));
    assert_eq!(habits["habits"][1]["goal"], 8);

    // Twice adds nothing, not even a step to undo.
    let after = app.titles();
    let again = app.user("import_backup", json!({ "text": json!({ "timestamp": 1, "lastUpdate": 1,
        "crossModelVersion": 4.5, "data": original() }).to_string() }));
    assert_eq!(again["added"], json!({}));
    assert_eq!(app.titles(), after);
    app.user("undo", json!({}));
    assert_eq!(app.titles(), before);
    let lists = app.user("get_lists", json!({}));
    assert_eq!(lists["projects"].as_array().unwrap().len(), 1);
}
