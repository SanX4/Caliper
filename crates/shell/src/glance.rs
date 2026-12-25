//! The task at hand, for a look at it without opening the app.

use crate::words::{digits, word};
use caliper_core::settings::Language;
use caliper_core::store::Store;
use caliper_protocol::Actor;
use serde_json::{json, Value};

/// The task the timer runs for, or else the first one of today.
#[derive(Debug, Clone, PartialEq)]
pub struct Glance {
    /// None: there is nothing left to do.
    pub task: Option<String>,
    pub title: String,
    /// What is left of a stretch of focused work, or else the time so far.
    pub note: String,
    pub running: bool,
}

pub fn look(store: &mut Store) -> Glance {
    let language = store.settings().language;
    let mut ask = |method: &str, params: Value| {
        store.call(method, params, &Actor::system(), None).map(|r| r.value).unwrap_or_default()
    };
    let timer = ask("timer", json!({}));
    let focus = ask("focus", json!({}));
    let running = timer["running"] == true;
    let today = if running { Value::Null } else { ask("get_view", json!({ "view": "today" })) };
    let task = if running { &timer } else { open_today(&today).next().unwrap_or(&Value::Null) };
    let id = task["task_id"].as_str().or(task["id"].as_str()).map(String::from);
    Glance {
        title: match &id {
            Some(_) => task["title"].as_str().unwrap_or_default().into(),
            None => word(language, "day.finished"),
        },
        task: id,
        note: note(language, task, &focus),
        running,
    }
}

/// What is still to do of a "today" view, in the order to do it in.
pub fn open_today(today: &Value) -> impl Iterator<Item = &Value> {
    let part = |name: &str| today[name].as_array().into_iter().flatten();
    part("tasks").chain(part("overdue"))
}

fn note(language: Language, task: &Value, focus: &Value) -> String {
    let left = focus["length_ms"].as_i64().map(|ms| (ms - focus["elapsed_ms"].as_i64().unwrap_or(0)).max(0));
    match left.filter(|_| focus["active"] == true) {
        Some(ms) => {
            let phase = if focus["phase"] == "break" { "focus.break" } else { "focus.work" };
            format!("{}: {}", word(language, phase), length(language, (ms as f64 / 60_000.0).ceil()))
        }
        None => match (task["spent_min"].as_f64(), task["estimate_min"].as_f64()) {
            (spent, Some(all)) => {
                format!("{} / {}", length(language, spent.unwrap_or(0.0)), length(language, all))
            }
            (Some(spent), None) => length(language, spent),
            (None, None) => String::new(),
        },
    }
}

/// "1h 20m", as the window writes it.
pub fn length(language: Language, minutes: f64) -> String {
    let all = minutes.floor() as i64;
    let (h, m) = (all / 60, all % 60);
    let key = match (h, m) {
        (0, _) => "duration.m",
        (_, 0) => "duration.h",
        _ => "duration.hm",
    };
    digits(language, &word(language, key).replace("{h}", &h.to_string()).replace("{m}", &m.to_string()))
}
