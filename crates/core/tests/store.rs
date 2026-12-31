//! Drives the store the way the UI, the CLI and AIs do: by method name.

use caliper_core::store::Store;
use caliper_core::{Notice, Now};
use caliper_protocol::{Actor, ApiError};
use chrono::NaiveDateTime;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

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
    /// A Wednesday morning.
    fn new() -> Self {
        let now = Arc::new(AtomicI64::new(ms("2026-03-04T09:00:00")));
        App { store: Store::in_memory(clock(&now)).unwrap(), now }
    }
    fn at(&self, text: &str) {
        self.now.store(ms(text), Ordering::SeqCst);
    }
    fn pass(&self, seconds: i64) {
        self.now.fetch_add(seconds * 1000, Ordering::SeqCst);
    }
    fn call(&mut self, actor: Actor, method: &str, params: Value) -> Result<Value, ApiError> {
        self.pass(1);
        self.store.call(method, params, &actor, None).map(|r| r.value)
    }
    fn user(&mut self, method: &str, params: Value) -> Value {
        self.call(Actor::user(), method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
    }
    fn ai(&mut self, method: &str, params: Value) -> Value {
        self.call(Actor::ai("claude"), method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
    }
    fn fails(&mut self, method: &str, params: Value) -> ApiError {
        let before = self.dump();
        let e = self.call(Actor::ai("claude"), method, params).expect_err(method);
        assert_eq!(before, self.dump(), "a failed {method} changed something");
        e
    }
    fn add(&mut self, text: &str) -> String {
        let v = self.user("add_tasks", json!({ "tasks": [{ "text": text }] }));
        v["tasks"][0]["id"].as_str().unwrap().to_string()
    }
    fn task(&mut self, id: &str) -> Value {
        self.user("get_task", json!({ "id": id }))
    }
    fn titles(&mut self, view: Value, key: &str) -> Vec<String> {
        titles(&self.user("get_view", view)[key])
    }
    fn today(&mut self) -> Vec<String> {
        self.titles(json!({ "view": "today" }), "tasks")
    }
    /// Everything a person could see, for comparing before and after.
    fn dump(&mut self) -> Value {
        let mut out = json!({
            "tasks": self.user("search_tasks", json!({ "status": "all", "limit": 1000 })),
            "trash": self.user("search_tasks", json!({ "in_trash": true, "limit": 1000 })),
            "archive": self.user("search_tasks", json!({ "archived": true, "limit": 1000 })),
            "lists": self.user("manage_projects", json!({})),
            "notes": self.user("manage_notes", json!({})),
            "habits": self.user("manage_habits", json!({})),
            "boards": self.user("manage_boards", json!({})),
        });
        let tasks = out["tasks"]["tasks"].as_array().unwrap().clone();
        out["details"] =
            tasks.iter().map(|t| self.task(t["id"].as_str().unwrap())).collect::<Vec<_>>().into();
        out
    }
}

fn titles(list: &Value) -> Vec<String> {
    list.as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().into()).collect()
}

#[test]
fn a_batch_with_everything() {
    let mut app = App::new();
    app.ai("manage_projects", json!({ "create": [{ "title": "Website", "color": "#916b60" }] }));
    app.ai("manage_projects", json!({ "kind": "section",
        "create": [{ "title": "Design", "project": "website" }] }));
    let v = app.ai(
        "add_tasks",
        json!({ "tasks": [{
            "title": "  New   header ", "project": "website", "section": "design",
            "tags": ["ui", "urgent"], "due": "tomorrow 10:00", "deadline": "2026-03-10",
            "estimate_min": 90, "priority": "high", "notes": "**bold**",
            "attachments": [{ "path": "C:\\mock\\header.png" }],
            "subtasks": [{ "title": "Sketch", "estimate_min": 30 }, { "title": "Code" }]
        }]}),
    );
    let t = &v["tasks"][0];
    assert_eq!(t["title"], "New header");
    assert_eq!(t["project"], "Website");
    assert_eq!(t["tags"], json!(["ui", "urgent"]));
    assert_eq!(t["due"], "2026-03-05T10:00");
    assert_eq!(t["remind_min"], 0);
    assert_eq!(t["deadline"], "2026-03-10");
    assert_eq!(t["priority"], "high");
    assert_eq!(t["estimate_min"], 30.0, "the subtasks' estimates win");
    assert_eq!(titles(&t["subtasks"]), ["Sketch", "Code"]);
    assert_eq!(t["subtasks"][0]["project"], "Website");
    let full = app.task(t["id"].as_str().unwrap());
    assert_eq!(full["notes"], "**bold**");
    assert_eq!(full["attachments"], json!([{ "title": "header.png", "path": "C:\\mock\\header.png" }]));
    assert_eq!(app.user("get_overview", json!({}))["lists"]["projects"][0]["open"], 1);
}

#[test]
fn quick_add_text_loses_to_fields_and_beats_defaults() {
    let mut app = App::new();
    app.user("manage_projects", json!({ "create": [{ "title": "Home" }, { "title": "Work" }] }));
    let v = app.user(
        "add_tasks",
        json!({ "tasks": [{ "text": "Fix tap +Home @tomorrow 15m #diy" }, { "text": "Plain" },
                          { "text": "Call +Home", "project": null }],
                "defaults": { "due": "today", "project": "Work" } }),
    );
    let t = &v["tasks"];
    assert_eq!((&t[0]["project"], &t[0]["due"]), (&json!("Home"), &json!("2026-03-05")));
    assert_eq!((&t[0]["estimate_min"], &t[0]["tags"]), (&json!(15.0), &json!(["diy"])));
    assert_eq!((&t[1]["project"], &t[1]["due"]), (&json!("Work"), &json!("2026-03-04")));
    assert!(t[2].get("project").is_none());
}

#[test]
fn persian_text_and_jalali_dates() {
    let data: Value = serde_json::from_str(include_str!("fixtures/persian.json")).unwrap();
    let words = &data["store"];
    let mut app = App::new();
    app.user("set_settings", json!({ "calendar": "jalali", "language": "fa" }));
    let id = app.add(words["quick_add"].as_str().unwrap());
    assert_eq!(app.task(&id)["due"], "2026-03-05");
    let v = app.ai("add_tasks", json!({ "tasks": [{ "title": words["title"], "due": "1405-01-01" }] }));
    assert_eq!(v["tasks"][0]["due"], "2026-03-21");
    // Arabic yeh and kaf typed on another keyboard still match.
    let found = app.ai("search_tasks", json!({ "query": words["title_on_arabic_keyboard"] }));
    assert_eq!(found["total"], 1);
}

#[test]
fn a_failed_batch_changes_nothing() {
    let mut app = App::new();
    let id = app.add("Keep me");
    let e = app.fails("add_tasks", json!({ "tasks": [{ "title": "ok", "tags": ["new"] }, { "title": " " }] }));
    assert!(e.message.starts_with("Task 2:"), "{e}");
    app.fails("update_tasks", json!({ "tasks": [{ "id": id, "title": "changed" }, { "id": "nope" }] }));
    app.fails("update_tasks", json!({ "tasks": [{ "id": id, "colour": "red" }] }));
    app.fails("update_tasks", json!({ "tasks": [{ "id": id, "due": "someday maybe" }] }));
    app.fails("update_tasks", json!({ "tasks": [{ "id": id, "due": "2026-02-30" }] }));
    app.fails("update_tasks", json!({ "tasks": [{ "id": id, "remind_min": 5 }] }));
    app.fails("update_tasks", json!({ "tasks": [{ "id": id, "backlog": true }] }));
    app.fails("add_tasks", json!({ "tasks": [] }));
    app.fails("timer", json!({ "action": "start" }));
    app.fails("manage_tags", json!({ "create": [{ "title": "x", "color": "red" }] }));
    app.fails("drop_everything", json!({}));
}

#[test]
fn names_resolve_or_explain_themselves() {
    let mut app = App::new();
    app.user("manage_projects", json!({ "create": [{ "title": "Site A" }, { "title": "Site B" }] }));
    let e = app.fails("add_tasks", json!({ "tasks": [{ "title": "x", "project": "site" }] }));
    assert_eq!((e.code.as_str(), e.options.len()), ("not_found", 2));
    let e = app.fails("manage_projects", json!({ "create": [{ "title": "site a" }] }));
    assert_eq!(e.code, "exists");
    // Two of the same name can still come about by renaming.
    app.user("manage_projects", json!({ "update": [{ "id": "Site B", "title": "Site A" }] }));
    let e = app.fails("add_tasks", json!({ "tasks": [{ "title": "x", "project": "SITE A" }] }));
    assert_eq!((e.code.as_str(), e.options.len()), ("ambiguous", 2));
    let v = app.ai("add_tasks", json!({ "tasks": [{ "title": "x", "project": "inbox" }] }));
    assert!(v["tasks"][0].get("project").is_none());
}

#[test]
fn undo_takes_back_every_kind_of_change() {
    let mut app = App::new();
    app.user("manage_projects", json!({ "create": [{ "title": "P" }] }));
    app.user("manage_projects", json!({ "kind": "section", "create": [{ "title": "S", "project": "P" }] }));
    app.user("manage_tags", json!({ "create": [{ "title": "t" }] }));
    app.user("manage_habits", json!({ "create": [{ "title": "Water", "goal": 3 }] }));
    app.user("manage_notes", json!({ "create": [{ "content": "hello" }] }));
    let a = app.add("Alpha +P #t @today 30m");
    let b = app.add("Beta @today");
    let r = app.add("Daily thing @every day");
    app.user("update_tasks", json!({ "tasks": [{ "id": a, "section": "S", "subtasks": [{ "title": "sub" }] }] }));
    let gone = app.add("Old");
    app.user("delete_tasks", json!({ "ids": [gone] }));

    let steps = [
        ("add_tasks", json!({ "tasks": [{ "title": "n", "tags": ["brand-new"], "repeat": "every monday",
                                          "attachments": [{ "path": "x" }], "subtasks": [{ "title": "m" }] }] })),
        ("update_tasks", json!({ "tasks": [{ "id": a, "title": "A2", "notes": "n", "tags": [], "due": null,
                                            "priority": "low", "project": null, "estimate_min": 5 }] })),
        ("update_tasks", json!({ "tasks": [{ "id": a, "done": true }, { "id": b, "archived": true }] })),
        ("update_tasks", json!({ "tasks": [{ "id": b, "parent": a }] })),
        ("update_tasks", json!({ "tasks": [{ "id": r, "repeat": null }] })),
        ("update_tasks", json!({ "tasks": [{ "id": r, "done": true }] })),
        ("update_tasks", json!({ "tasks": [{ "id": r, "position": { "to": "top" } }] })),
        ("delete_tasks", json!({ "ids": [a, r] })),
        ("restore_tasks", json!({ "ids": [gone] })),
        ("timer", json!({ "action": "log", "task": b, "minutes": 25, "day": "yesterday" })),
        ("manage_projects", json!({ "update": [{ "id": "P", "title": "Q", "archived": true }] })),
        ("manage_projects", json!({ "delete": ["P"] })),
        ("manage_projects", json!({ "kind": "section", "delete": ["S"] })),
        ("manage_projects", json!({ "kind": "folder", "create": [{ "title": "F" }] })),
        ("manage_tags", json!({ "delete": ["t"], "create": [{ "title": "z", "color": "#000000" }] })),
        ("manage_habits", json!({ "log": [{ "habit": "water", "add": 2 }] })),
        ("manage_notes", json!({ "create": [{ "content": "two", "pinned": true }] })),
        ("manage_boards", json!({ "create": [{ "title": "K", "panels": [{ "title": "Doing", "tags": ["doing"] }] }] })),
        ("archive_done", json!({})),
    ];
    for (method, params) in steps {
        let before = app.dump();
        app.ai(method, params.clone());
        let after = app.dump();
        if method != "archive_done" {
            assert!(before != after, "{method} {params} did nothing");
        } else {
            continue;
        }
        let undone = app.ai("undo", json!({}));
        assert_eq!(undone["kept"], json!([]), "{method} {params}");
        assert_eq!(before, app.dump(), "undoing {method} {params}");
        app.ai("redo", json!({}));
        assert_eq!(after, app.dump(), "redoing {method} {params}");
        app.ai("undo", json!({}));
        assert_eq!(before, app.dump(), "undoing {method} {params} again");
    }
}

#[test]
fn undo_keeps_what_was_edited_since() {
    let mut app = App::new();
    let id = app.add("Report");
    app.ai("update_tasks", json!({ "tasks": [{ "id": id, "title": "AI title", "priority": "high" }] }));
    app.user("update_tasks", json!({ "tasks": [{ "id": id, "title": "My title" }] }));
    let v = app.ai("undo", json!({}));
    assert_eq!(v["kept"][0]["fields"], json!(["title"]));
    let t = app.task(&id);
    assert_eq!(t["title"], "My title");
    assert!(t.get("priority").is_none());

    // A task somebody has worked on goes to the trash instead of vanishing.
    let v = app.ai("add_tasks", json!({ "tasks": [{ "title": "From AI" }] }));
    let made = v["tasks"][0]["id"].clone();
    app.user("update_tasks", json!({ "tasks": [{ "id": made, "notes": "my notes" }] }));
    app.ai("undo", json!({}));
    let trash = app.user("search_tasks", json!({ "in_trash": true }));
    assert_eq!(trash["tasks"][0]["id"], made);
}

#[test]
fn undo_stays_within_its_own_actor_unless_told() {
    let mut app = App::new();
    app.ai("add_tasks", json!({ "tasks": [{ "title": "by ai", "due": "today" }] }));
    app.user("add_tasks", json!({ "tasks": [{ "title": "by me", "due": "today" }] }));
    app.ai("undo", json!({}));
    assert_eq!(app.today(), ["by me"]);
    assert_eq!(app.fails("undo", json!({})).code, "nothing_to_undo");
    app.ai("add_tasks", json!({ "tasks": [{ "title": "again", "due": "today" }] }));
    let changes = app.user("list_ai_changes", json!({}));
    let last = &changes["changes"][0];
    assert_eq!((&last["by"], &last["changes"]["items"][0]["title"]), (&json!("claude"), &json!("again")));
    app.user("undo", json!({ "change_id": last["change_id"] }));
    assert_eq!(app.today(), ["by me"]);
    let id = last["change_id"].clone();
    assert_eq!(app.fails("undo", json!({ "change_id": id })).code, "already_undone");
}

#[test]
fn a_repeated_request_runs_once() {
    let mut app = App::new();
    let params = json!({ "tasks": [{ "title": "once" }] });
    let ai = Actor::ai("claude");
    let first = app.store.call("add_tasks", params.clone(), &ai, Some("k1")).unwrap();
    let again = app.store.call("add_tasks", params, &ai, Some("k1")).unwrap();
    assert_eq!(first.value, again.value);
    assert!(first.change.is_some() && again.change.is_none());
    assert_eq!(app.user("search_tasks", json!({}))["total"], 1);
}

#[test]
fn ai_cannot_do_what_cannot_be_undone() {
    let mut app = App::new();
    let id = app.add("x");
    app.ai("delete_tasks", json!({ "ids": [id] }));
    assert_eq!(app.fails("empty_trash", json!({})).code, "forbidden");
    assert_eq!(app.fails("set_settings", json!({ "theme": "dark" })).code, "forbidden");
    app.user("empty_trash", json!({}));
    assert_eq!(app.user("search_tasks", json!({ "in_trash": true }))["total"], 0);
}

#[test]
fn today_order_and_moving() {
    let mut app = App::new();
    let ids: Vec<String> = ["a", "b", "c", "d"].iter().map(|t| app.add(&format!("{t} @today"))).collect();
    let place = |app: &mut App, id: &str, position: Value| {
        app.user("update_tasks", json!({ "tasks": [{ "id": id, "position": position }] }));
    };
    place(&mut app, &ids[3], json!({ "in": "today", "before": ids[1] }));
    assert_eq!(app.today(), ["a", "d", "b", "c"]);
    place(&mut app, &ids[0], json!({ "in": "today", "to": "bottom" }));
    assert_eq!(app.today(), ["d", "b", "c", "a"]);
    app.add("e @today");
    place(&mut app, &ids[2], json!({ "in": "today", "to": "top" }));
    assert_eq!(app.today(), ["c", "d", "b", "a", "e"]);
    // Another day has an order of its own, also for what comes from elsewhere.
    let later: Vec<String> = ["x", "y", "z"].iter().map(|t| app.add(&format!("{t} @tomorrow"))).collect();
    let day = app.user("get_task", json!({ "id": later[0] }))["due"].clone();
    let titles = |app: &mut App| app.titles(json!({ "view": "range", "from": day, "to": day }), "tasks");
    place(&mut app, &later[2], json!({ "in": "day", "before": later[0] }));
    assert_eq!(titles(&mut app), ["z", "x", "y"]);
    app.user("update_tasks", json!({ "tasks": [{ "id": ids[1], "due": day, "position": { "in": "day", "after": later[0] } }] }));
    assert_eq!(titles(&mut app), ["z", "x", "b", "y"]);
    app.user("undo", json!({}));
    assert_eq!(titles(&mut app), ["z", "x", "y"]);
    // The inbox keeps its own order.
    assert_eq!(app.titles(json!({ "view": "inbox" }), "tasks"), ["a", "b", "c", "d", "e", "x", "y", "z"]);
    // Squeezing into the same gap over and over must not run out of room.
    for i in 0..80 {
        let (moved, anchor) = if i % 2 == 0 { (&ids[0], &ids[1]) } else { (&ids[1], &ids[0]) };
        place(&mut app, moved, json!({ "after": ids[2] }));
        place(&mut app, anchor, json!({ "after": ids[2] }));
    }
    assert_eq!(app.titles(json!({ "view": "inbox" }), "tasks")[0], "c");
}

#[test]
fn timer_books_time_and_ignores_sleep() {
    let mut app = App::new();
    let id = app.add("Write");
    let start = app.now.load(Ordering::SeqCst);
    app.user("timer", json!({ "action": "start", "task": id }));
    for _ in 0..5 {
        app.pass(60);
        assert!(app.store.checkpoint().unwrap());
    }
    let shown = app.user("timer", json!({}));
    assert!((shown["spent_min"].as_f64().unwrap() - 5.0).abs() < 0.1, "{shown}");
    assert_eq!(shown["project_id"], json!(null), "{shown}");
    let project = app.user("manage_projects", json!({ "create": [{ "title": "Book" }] }))["projects"][0]["id"].clone();
    app.user("update_tasks", json!({ "tasks": [{ "id": id, "project": "Book" }] }));
    assert_eq!(app.user("timer", json!({}))["project_id"], project);
    app.pass(3 * 3600); // Asleep.
    app.store.checkpoint().unwrap();
    app.pass(60);
    app.user("timer", json!({ "action": "stop" }));
    let spent = app.task(&id)["spent_min"].as_f64().unwrap();
    assert!((6.0..6.2).contains(&spent), "{spent}");
    assert!(start < app.now.load(Ordering::SeqCst));
    // Finishing a task stops its timer.
    app.user("timer", json!({ "action": "start", "task": id }));
    app.user("update_tasks", json!({ "tasks": [{ "id": id, "done": true }] }));
    assert_eq!(app.user("timer", json!({}))["running"], false);
}

#[test]
fn timer_splits_at_midnight_and_undo_leaves_it_alone() {
    let mut app = App::new();
    app.at("2026-03-04T23:58:58");
    let id = app.add("Late");
    app.at("2026-03-04T23:58:59");
    app.user("timer", json!({ "action": "start", "task": id }));
    for _ in 0..3 {
        app.pass(60);
        app.store.checkpoint().unwrap();
    }
    app.user("timer", json!({ "action": "stop" }));
    let t = app.task(&id);
    let days: Vec<_> = t["time_by_day"].as_array().unwrap().iter().map(|d| d["day"].clone()).collect();
    assert_eq!(days, ["2026-03-04", "2026-03-05"]);
    // Booked by hand, then undone: only that part goes away.
    let before = t["spent_min"].clone();
    app.ai("timer", json!({ "action": "log", "task": id, "minutes": 10 }));
    app.ai("undo", json!({}));
    assert_eq!(app.task(&id)["spent_min"], before);
}

#[test]
fn a_crash_loses_a_minute_at_most() {
    let dir = std::env::temp_dir().join(format!("store-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("crash.db");
    let _ = std::fs::remove_file(&path);
    let now = Arc::new(AtomicI64::new(ms("2026-03-04T09:00:00")));
    let mut app = App { store: Store::open(&path, clock(&now)).unwrap(), now: now.clone() };
    let id = app.add("Work");
    app.user("timer", json!({ "action": "start", "task": id }));
    app.pass(60);
    app.store.checkpoint().unwrap();
    app.pass(30);
    drop(app); // No shutdown.
    now.fetch_add(3_600_000, Ordering::SeqCst);
    let mut app = App { store: Store::open(&path, clock(&now)).unwrap(), now };
    assert_eq!(app.user("timer", json!({}))["running"], false);
    assert_eq!(app.task(&id)["spent_min"], 1.0);
    drop(app);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn repeating_tasks() {
    let mut app = App::new();
    let v = app.ai("add_tasks", json!({ "tasks": [
        { "title": "Stand-up", "repeat": "every day", "tags": ["work"], "subtasks": [{ "title": "notes" }] },
        { "title": "Rent", "due": "2026-03-04", "repeat": { "cycle": "weekly", "weekdays": ["wed"] } },
        { "title": "Water plants", "due": "today", "repeat": { "cycle": "daily", "every": 3, "from_completion": true } },
        { "title": "Read", "due": "today", "repeat": { "cycle": "daily", "fall_behind": "wait" } }
    ]}));
    let ids: Vec<String> =
        v["tasks"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().into()).collect();
    assert_eq!(app.today(), ["Stand-up", "Rent", "Water plants", "Read"]);
    let overdue = |app: &mut App| app.titles(json!({ "view": "today" }), "overdue");

    // Untouched daily copies are replaced; the others stay as they are.
    app.at("2026-03-06T08:00:00");
    assert_eq!(app.today(), ["Stand-up"]);
    assert_eq!(overdue(&mut app), ["Rent", "Water plants", "Read"]);
    let today = app.user("get_view", json!({ "view": "today" }));
    let copy = &today["tasks"][0];
    assert_eq!((&copy["tags"], titles(&copy["subtasks"])), (&json!(["work"]), vec!["notes".to_string()]));

    // Finishing what waits brings today's copy at once.
    app.user("update_tasks", json!({ "tasks": [{ "id": ids[3], "done": true }, { "id": ids[2], "done": true }] }));
    assert_eq!(app.today(), ["Stand-up", "Read"]);
    // Three days after completion, not after the due date.
    app.at("2026-03-08T08:00:00");
    assert!(!app.today().contains(&"Water plants".to_string()));
    app.at("2026-03-09T08:00:00");
    assert!(app.today().contains(&"Water plants".to_string()));
    app.at("2026-03-11T08:00:00");
    assert!(app.today().contains(&"Rent".to_string()));

    // A deleted copy does not return, and an ended repetition creates nothing.
    let rent = app.user("search_tasks", json!({ "query": "rent", "due_from": "today" }));
    let rent = rent["tasks"][0]["id"].clone();
    app.user("delete_tasks", json!({ "ids": [rent] }));
    app.user("update_tasks", json!({ "tasks": [{ "id": ids[1], "repeat": null }] }));
    app.at("2026-03-18T08:00:00");
    assert!(!app.today().contains(&"Rent".to_string()));
}

#[test]
fn views_reports_habits_and_focus() {
    let mut app = App::new();
    let old = app.add("Late thing");
    app.user("update_tasks", json!({ "tasks": [{ "id": old, "due": "2026-03-01" }] }));
    let a = app.add("Now @today 1h");
    app.add("Later @2026-03-09");
    app.ai("timer", json!({ "action": "log", "task": a, "minutes": 20 }));
    let v = app.ai("get_overview", json!({}));
    assert_eq!((&v["today_count"], &v["overdue_count"]), (&json!(1), &json!(1)));
    assert_eq!(v["totals"], json!({ "spent_min": 20.0, "left_min": 40.0, "without_break_min": 0.0 }));
    assert_eq!(v["date_jalali"], "1404-12-13");
    assert_eq!(titles(&app.user("get_view", json!({ "view": "upcoming" }))["tasks"]), ["Later"]);

    app.user("update_tasks", json!({ "tasks": [{ "id": a, "done": true }] }));
    let r = app.ai("get_report", json!({ "from": "2026-03-01" }));
    assert_eq!((&r["spent_min"], &r["tasks_done"]), (&json!(20.0), &json!(1)));
    assert_eq!(r["by_project"][0]["project"], "Inbox");

    app.ai("manage_habits", json!({ "create": [{ "title": "Run", "kind": "time", "goal": 20 }],
        "log": [{ "habit": "Run", "value": 30 }, { "habit": "Run", "value": 25, "day": "yesterday" },
                { "habit": "Run", "value": 5, "day": "2026-03-02" }] }));
    let h = app.ai("manage_habits", json!({}));
    assert_eq!((&h["habits"][0]["streak"], &h["habits"][0]["today"]), (&json!(2), &json!(30.0)));

    let f = app.ai("focus", json!({ "action": "start", "minutes": 10, "task": old }));
    assert_eq!(f["remaining_min"], 10.0);
    app.pass(60);
    app.ai("focus", json!({ "action": "pause" }));
    assert_eq!(app.ai("timer", json!({}))["running"], false);
    app.pass(600);
    let f = app.ai("focus", json!({ "action": "resume" }));
    assert!((f["elapsed_min"].as_f64().unwrap() - 1.0).abs() < 0.1, "{f}");
    let f = app.ai("focus", json!({ "action": "next" }));
    assert_eq!((&f["phase"], &f["remaining_min"]), (&json!("break"), &json!(5.0)));
    app.ai("focus", json!({ "action": "stop" }));
    assert!(app.ai("get_report", json!({}))["focus_min"].as_f64().unwrap() >= 1.0);
}

#[test]
fn trash_brings_subtasks_back() {
    let mut app = App::new();
    let v = app.user("add_tasks", json!({ "tasks": [{ "title": "P", "subtasks": [{ "title": "x" }, { "title": "y" }] }] }));
    let (p, x) = (v["tasks"][0]["id"].clone(), v["tasks"][0]["subtasks"][0]["id"].clone());
    app.user("delete_tasks", json!({ "ids": [x] }));
    app.user("delete_tasks", json!({ "ids": [p] }));
    let trash = app.user("search_tasks", json!({ "in_trash": true }));
    assert_eq!(trash["total"], 2);
    let v = app.user("restore_tasks", json!({ "ids": [p] }));
    assert_eq!(titles(&v["tasks"][0]["subtasks"]), ["y"], "x was deleted earlier, on its own");
}

#[test]
fn five_thousand_tasks_stay_quick() {
    let mut app = App::new();
    for batch in 0..10 {
        let tasks: Vec<Value> = (0..500)
            .map(|i| json!({ "title": format!("Task {batch}-{i}"), "due": if i % 50 == 0 { "today" } else { "2026-04-01" },
                             "tags": ["t"] }))
            .collect();
        app.user("add_tasks", json!({ "tasks": tasks }));
    }
    let t = std::time::Instant::now();
    for _ in 0..10 {
        assert_eq!(app.today().len(), 100);
        app.user("search_tasks", json!({ "query": "task 9-499" }));
        app.user("get_overview", json!({}));
    }
    let each = t.elapsed().as_millis() / 30;
    assert!(each < 150, "{each} ms per read in a debug build");
}

#[test]
fn listing_is_not_a_change() {
    let mut app = App::new();
    for method in ["manage_projects", "manage_tags", "manage_notes", "manage_habits", "manage_boards"] {
        for params in [json!({}), json!({ "create": [], "update": [], "delete": [], "restore": [] })] {
            let reply = app.store.call(method, params, &Actor::user(), None).unwrap();
            assert!(reply.change.is_none(), "{method} was only asked");
        }
        let made = json!({ "create": [{ "title": "Something new" }] });
        let made = if method == "manage_notes" { json!({ "create": [{ "content": "Something new" }] }) } else { made };
        assert!(app.store.call(method, made, &Actor::user(), None).unwrap().change.is_some(), "{method} made something");
    }
}

#[test]
fn asking_for_the_timer_is_not_a_change() {
    let mut app = App::new();
    let id = app.add("Write");
    let mut changed = |method: &str, params: Value| {
        app.store.call(method, params, &Actor::user(), None).unwrap().change.is_some()
    };
    for method in ["timer", "focus"] {
        assert!(!changed(method, json!({})));
        assert!(!changed(method, json!({ "action": "status" })));
    }
    // Not undoable, yet a change that the window has to hear about.
    assert!(changed("timer", json!({ "action": "start", "task": id })));
}

fn reminded(app: &mut App) -> Vec<String> {
    let name = |n: Notice| match n {
        Notice::Task { title, .. } => title,
        other => format!("{other:?}"),
    };
    app.store.tick().unwrap().notices.into_iter().map(name).collect()
}

#[test]
fn tasks_remind_of_themselves_once() {
    let mut app = App::new();
    let call = app.add("Call Sam @today 10:00");
    let early = app.add("Leave @today 11:00");
    app.user("update_tasks", json!({ "tasks": [{ "id": early, "remind_min": 30 }] }));
    let tick = app.store.tick().unwrap();
    assert!(tick.notices.is_empty());
    assert!((3_590_000..3_600_000).contains(&tick.next_ms.unwrap()), "{tick:?}");
    app.at("2026-03-04T10:00:00");
    assert_eq!(reminded(&mut app), ["Call Sam"]);
    assert_eq!(reminded(&mut app), [""; 0]);

    app.user("snooze", json!({ "task": call, "minutes": 10 }));
    app.at("2026-03-04T10:09:00");
    assert_eq!(reminded(&mut app), [""; 0]);
    // Asleep in between: both come late, but they come.
    app.at("2026-03-04T10:45:00");
    assert_eq!(reminded(&mut app), ["Leave", "Call Sam"]);
}

/// When reminders come, for an app that is on at these hours of every day.
fn rings(app: &mut App, from: &str, to: &str, hours: &[u32]) -> Vec<String> {
    let mut out = vec![];
    let mut day: chrono::NaiveDate = from.parse().unwrap();
    while day < to.parse().unwrap() {
        for h in hours {
            app.at(&format!("{day}T{h:02}:00:00"));
            app.store.new_day().unwrap();
            out.extend(reminded(app).iter().map(|title| format!("{title} {day} {h}")));
        }
        day = day + chrono::Days::new(1);
    }
    out
}

#[test]
fn repeating_tasks_remind_the_day_before() {
    let day_before = |id: &str| json!({ "tasks": [{ "id": id, "remind_min": 1440 }] });
    let yearly = |id: &str| json!({ "tasks": [{ "id": id, "repeat": { "cycle": "yearly" } }] });
    let every_year = ["Ali 2026-08-05 10", "Ali 2027-08-05 10", "Ali 2028-08-05 10"];
    // Whatever comes first, the reminder or the repetition.
    for first in [true, false] {
        let mut app = App::new();
        app.user("set_settings", json!({ "calendar": "gregorian" }));
        let id = app.add("Ali @2026-08-06 10:00");
        let steps = [day_before(&id), yearly(&id)];
        for i in if first { [0, 1] } else { [1, 0] } {
            app.user("update_tasks", steps[i].clone());
        }
        assert_eq!(rings(&mut app, "2026-03-04", "2029-03-01", &[0, 9, 10, 11]), every_year);
    }

    // A time given later is for the later ones too.
    let mut app = App::new();
    app.user("set_settings", json!({ "calendar": "gregorian" }));
    let id = app.add("Ali @every year aug 6");
    app.user("update_tasks", json!({ "tasks": [{ "id": id, "due": "2026-08-06T10:00" }] }));
    app.user("update_tasks", day_before(&id));
    assert_eq!(rings(&mut app, "2026-03-04", "2029-03-01", &[0, 9, 10, 11]), every_year);
    // Another time for one of them is for that one.
    let open = app.user("search_tasks", json!({ "query": "ali", "due_from": "2028-08-01" }))["tasks"][0]["id"].clone();
    app.user("update_tasks", json!({ "tasks": [{ "id": open, "due": "2028-08-06T12:00" }] }));
    assert_eq!(rings(&mut app, "2029-03-01", "2029-09-01", &[0, 9, 10, 11]), ["Ali 2029-08-05 10"]);
}

#[test]
fn copies_made_early_leave_those_of_today() {
    for (behind, open) in [("latest", 1), ("keep", 5)] {
        let mut app = App::new();
        let id = app.add("Pills @today 10:00");
        app.user("update_tasks", json!({ "tasks": [{ "id": id, "remind_min": 1440 }] }));
        app.user("update_tasks", json!({ "tasks": [{ "id": id, "repeat": { "cycle": "daily", "fall_behind": behind } }] }));
        // The first one was touched, so it stays.
        app.user("update_tasks", json!({ "tasks": [{ "id": id, "done": true }] }));
        let seen = rings(&mut app, "2026-03-05", "2026-03-10", &[0, 10]);
        assert_eq!(seen.len(), 5, "{seen:?}");
        assert_eq!(app.today(), ["Pills"], "{behind}");
        let all = app.user("search_tasks", json!({ "query": "pills", "status": "open" }))["tasks"].as_array().unwrap().len();
        assert_eq!(all, open + 1, "{behind}: up to today, and tomorrow's");
    }
    // After days without the app there is one for today, not only for tomorrow.
    let mut app = App::new();
    let id = app.add("Pills @today 10:00");
    app.user("update_tasks", json!({ "tasks": [{ "id": id, "remind_min": 1440, "repeat": "every day" }] }));
    app.at("2026-03-09T08:00:00");
    app.store.new_day().unwrap();
    assert_eq!(app.today(), ["Pills"]);
}

#[test]
fn a_copy_reminds_when_the_computer_comes_on_late() {
    let mut app = App::new();
    app.user("set_settings", json!({ "calendar": "gregorian" }));
    app.add("Ali @every year aug 6 10:00");
    // Off overnight, and on at eleven.
    assert_eq!(rings(&mut app, "2026-08-01", "2027-09-01", &[11, 20]), ["Ali 2026-08-06 11", "Ali 2027-08-06 11"]);
}

#[test]
fn no_reminders_nobody_needs() {
    let mut app = App::new();
    app.store.tick().unwrap();
    app.pass(600);
    app.add("Already past @today 9:05");
    let done = app.add("Done in time @today 9:30");
    app.user("update_tasks", json!({ "tasks": [{ "id": done, "done": true }] }));
    app.at("2026-03-04T09:31:00");
    assert_eq!(reminded(&mut app), [""; 0]);

    app.user("set_settings", json!({ "remind_at_start": false }));
    app.add("Quiet @today 10:00");
    app.at("2026-03-04T10:01:00");
    assert_eq!(reminded(&mut app), [""; 0]);

    // The computer was off for a day and a half.
    app.user("set_settings", json!({ "remind_at_start": true }));
    app.add("Yesterday's news @today 12:00");
    app.at("2026-03-05T22:00:00");
    assert_eq!(reminded(&mut app), [""; 0]);
}

#[test]
fn focus_announces_the_end_of_each_phase() {
    let mut app = App::new();
    app.user("set_settings", json!({ "focus_min": 20, "break_min": 3 }));
    app.user("focus", json!({ "action": "start" }));
    assert!(app.store.tick().unwrap().next_ms.unwrap() <= 20 * 60_000);
    app.pass(20 * 60);
    assert_eq!(reminded(&mut app), ["WorkOver"]);
    assert_eq!(reminded(&mut app), [""; 0]);
    assert_eq!(app.user("focus", json!({ "action": "next" }))["length_ms"], 180_000);
    app.pass(60);
    app.user("focus", json!({ "action": "pause" }));
    app.pass(600);
    assert_eq!(reminded(&mut app), [""; 0]);
    app.user("focus", json!({ "action": "resume" }));
    app.pass(121);
    assert_eq!(reminded(&mut app), ["BreakOver"]);
}

#[test]
fn a_range_of_days_shows_what_is_still_to_come() {
    let mut app = App::new();
    app.add("Standup @every monday 9:30 15m");
    app.add("Fixed @2026-03-10");
    let paid = app.add("Pay");
    app.user("update_tasks", json!({ "tasks": [{ "id": paid, "deadline": "2026-03-11" }] }));
    let v = app.user("get_view", json!({ "view": "range", "from": "2026-03-05", "to": "2026-03-24" }));
    assert_eq!(titles(&v["deadlines"]), ["Pay"]);
    assert!(titles(&v["tasks"]).contains(&"Fixed".to_string()));
    let coming: Vec<_> = v["repeats"].as_array().unwrap().iter().map(|r| r["day"].as_str().unwrap()).collect();
    let made: Vec<_> = v["tasks"].as_array().unwrap().iter().filter(|t| t["title"] == "Standup").collect();
    // Each Monday once, whether its copy exists by now or not.
    assert_eq!(coming.len() + made.len(), 3, "{v}");
    assert_eq!(coming.last(), Some(&"2026-03-23"));
    assert_eq!(v["repeats"][0]["time"], "09:30");
    app.fails("get_view", json!({ "view": "range", "from": "2026-03-05", "to": "2027-03-05" }));
}

#[test]
fn boards_show_what_their_panels_ask_for() {
    let mut app = App::new();
    let a = app.add("Write #doing");
    app.add("Plan");
    let c = app.add("Ship");
    app.user("update_tasks", json!({ "tasks": [{ "id": c, "done": true }] }));
    let b = app.ai("manage_boards", json!({ "create": [{ "title": "Kanban", "cols": 3, "panels": [
        { "title": "To do", "without_tags": ["doing"] }, { "title": "Doing", "tags": ["doing"] },
        { "title": "Done", "status": "done" }] }] }));
    let id = b["ids"][0].as_str().unwrap().to_string();
    let show = |app: &mut App| -> Vec<Vec<String>> {
        let v = app.user("get_view", json!({ "view": "board", "id": id }));
        v["panels"].as_array().unwrap().iter().map(|p| titles(&p["tasks"])).collect()
    };
    assert_eq!(show(&mut app), [vec!["Plan"], vec!["Write"], vec!["Ship"]]);
    app.user("update_tasks", json!({ "tasks": [{ "id": a, "remove_tags": ["doing"] }] }));
    assert_eq!(show(&mut app), [vec!["Write", "Plan"], vec![], vec!["Ship"]]);
}

#[test]
fn breaks_are_suggested_and_idle_time_can_go() {
    let mut app = App::new();
    let id = app.add("Dig");
    app.user("timer", json!({ "action": "start", "task": id }));
    let mut suggested = vec![];
    for minute in 1..=125 {
        app.pass(60);
        if reminded(&mut app).iter().any(|n| n.starts_with("TakeBreak")) {
            suggested.push(minute);
        }
    }
    assert_eq!(suggested.len(), 2, "{suggested:?}");
    assert!((59..=61).contains(&suggested[0]) && (119..=121).contains(&suggested[1]), "{suggested:?}");
    let totals = |app: &mut App| app.user("get_view", json!({ "view": "today" }))["totals"].clone();
    assert!(totals(&mut app)["without_break_min"].as_f64().unwrap() > 120.0);
    let before = app.task(&id)["spent_min"].as_f64().unwrap();
    app.user("was_away", json!({ "task": id, "minutes": 30 }));
    let after = app.task(&id)["spent_min"].as_f64().unwrap();
    assert!((before - after - 30.0).abs() < 0.2, "{before} {after}");
    assert_eq!(totals(&mut app)["without_break_min"], 0.0);
}

#[test]
fn days_are_written_down() {
    let mut app = App::new();
    let id = app.add("Dig");
    app.user("timer", json!({ "action": "log", "task": id, "minutes": 30 }));
    app.user("log_day", json!({ "mood": 4, "note": "Good" }));
    let log = app.user("get_worklog", json!({}));
    assert_eq!((&log["entries"][0]["task"], &log["entries"][0]["spent_min"]), (&json!("Dig"), &json!(30.0)));
    assert_eq!(log["days"], json!([{ "day": "2026-03-04", "mood": 4, "note": "Good" }]));
    app.user("undo", json!({}));
    assert_eq!(app.user("get_worklog", json!({}))["days"], json!([]));
    app.fails("log_day", json!({ "mood": 9 }));
    app.user("manage_habits", json!({ "create": [{ "title": "Run" }], "log": [{ "habit": "Run", "add": 1 }] }));
    assert_eq!(app.user("get_habit", json!({ "id": "Run" }))["days"], json!({ "2026-03-04": 1 }));

    app.user("manage_habits", json!({ "create": [{ "title": "Read", "kind": "time", "goal": 10 }] }));
    app.user("habit_watch", json!({ "habit": "Read" }));
    app.pass(12 * 60);
    assert_eq!(app.user("manage_habits", json!({}))["watch"]["elapsed_ms"], 721_000);
    app.user("habit_watch", json!({}));
    let read = app.user("manage_habits", json!({}));
    assert!((read["habits"][1]["today"].as_f64().unwrap() - 12.0).abs() < 0.1 && read["watch"].is_null());
}
