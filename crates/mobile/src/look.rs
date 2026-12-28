//! What Android shows and does for the app while its screens are away: the
//! notifications, the next alarm and the widget. Asked for after every change
//! and whenever Android wakes the app.

use caliper_core::settings::{Language, Settings};
use caliper_core::store::Store;
use caliper_protocol::product::NAME;
use caliper_protocol::{Actor, ApiError};
use caliper_shell::glance::{self, length};
use caliper_shell::notes::{describe, request, Request};
use caliper_shell::words::{digits, word};
use serde::Deserialize;
use serde_json::{json, Value};

/// More do not fit on the widget.
const ROWS: usize = 8;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Params {
    /// The tags of the notifications that can be seen now.
    shown: Vec<String>,
}

fn ask(store: &mut Store, method: &str, params: Value) -> Value {
    store.call(method, params, &Actor::system(), None).map(|r| r.value).unwrap_or_default()
}

pub fn look(store: &mut Store, params: Value) -> Result<Value, ApiError> {
    let p: Params = serde_json::from_value(params).map_err(|e| ApiError::new("invalid", e.to_string()))?;
    let new_day = store.new_day().map_err(ApiError::from)?;
    let tick = store.tick().map_err(ApiError::from)?;
    let settings = store.settings().clone();
    let language = settings.language;
    let say = |key| word(language, key);

    let notes: Vec<Value> = tick
        .notices
        .iter()
        .map(|notice| {
            let note = describe(notice, language);
            json!({
                "tag": note.tag, "title": note.title, "text": note.text, "buttons": note.buttons,
                "go": where_to(&note.click),
            })
        })
        .collect();
    let timer = ask(store, "timer", json!({}));
    let focus = ask(store, "focus", json!({}));
    let over: Vec<&String> = p.shown.iter().filter(|tag| is_over(store, tag, &timer, &focus)).collect();

    let next_day = store.ms_to_next_day().max(0) + 500;
    Ok(json!({
        "notes": notes,
        "over": over,
        "timer": timer_note(language, &timer, &focus),
        // A new day brings new repeating tasks, which may have reminders.
        "next_ms": tick.next_ms.map_or(next_day, |ms| next_day.min(ms.max(0) + 50)),
        // Whether anything would ever ring or be shown.
        "speaks": tick.next_ms.is_some() || timer["running"] == true || focus["active"] == true,
        "new_day": new_day,
        "widget": widget(store, language, &settings, &timer, &focus),
        "words": {
            "reminders": say("settings.reminders"), "timer": say("notify.timer"),
            "add": say("add.label"), "calendar": say("calendar"), "focus": say("focus"),
        },
    }))
}

/// Where a tap leads, given as the UI's own route. Empty: just into the app.
fn where_to(click: &str) -> Value {
    match request(click) {
        Request::Go(target) => target,
        _ => json!({}),
    }
}

/// Whether there is nothing left to tell with a notification.
fn is_over(store: &mut Store, tag: &str, timer: &Value, focus: &Value) -> bool {
    match tag {
        "focus" => focus["finished"] != true,
        "break" | "busy" => timer["running"] != true,
        id => {
            let task = ask(store, "get_task", json!({ "id": id }));
            task.is_null() || task["in_trash"] == true || task["done"] == true || timer["task_id"] == id
        }
    }
}

/// The notification that stays while time runs. Android counts in it by itself,
/// up from a moment or down to one.
fn timer_note(language: Language, timer: &Value, focus: &Value) -> Value {
    let say = |key| word(language, key);
    let button = |key: &str, arguments: &str| json!([word(language, key), arguments]);
    let number = |v: &Value| v.as_i64().unwrap_or_default();
    let title = timer["title"].as_str().filter(|_| timer["running"] == true);
    // One that has run out is announced, and waits for an answer there.
    if focus["active"] == true && focus["finished"] != true {
        let paused = focus["paused"] == true;
        let rest = focus["phase"] == "break";
        let phase = say(if rest { "focus.break" } else { "focus.work" });
        let round = say("focus.round").replace("{n}", &digits(language, &(number(&focus["rounds"]) + !rest as i64).to_string()));
        let name = if focus["mode"] == "pomodoro" { format!("{phase} \u{b7} {round}") } else { phase };
        let begun = number(&focus["at_ms"]) - number(&focus["elapsed_ms"]);
        let minutes = focus["remaining_min"].as_f64().map(f64::ceil).or(focus["elapsed_min"].as_f64());
        return json!({
            "title": title.unwrap_or(&name),
            "text": match (paused, title) {
                (true, _) => format!("{}: {}", say("focus.pause"), length(language, minutes.unwrap_or(0.0))),
                (false, Some(_)) => name.clone(),
                (false, None) => String::new(),
            },
            "at": (!paused).then(|| begun + number(&focus["length_ms"])),
            "down": focus["length_ms"].is_i64(),
            "buttons": [
                if paused { button("focus.resume", "resume:") } else { button("focus.pause", "hold:") },
                button(if rest { "focus.startWork" } else { "focus.startBreak" }, "next:"),
                button("focus.end", "stop:"),
            ],
            "go": { "view": "focus" },
        });
    }
    // Of one that runs on the computer nobody would tell when it has stopped.
    if timer["elsewhere"] == true {
        return Value::Null;
    }
    let (Some(title), Some(id)) = (title, timer["task_id"].as_str()) else { return Value::Null };
    let text = timer["estimate_min"].as_f64().map(|all| format!("{}: {}", say("task.estimate"), length(language, all)));
    json!({
        "title": title,
        "text": text.unwrap_or_default(),
        "at": number(&timer["at_ms"]) - number(&timer["spent_ms"]),
        "down": false,
        "buttons": [button("task.stop", "pause:"), button("task.complete", &format!("done:{id}"))],
        "go": { "task": id },
    })
}

fn widget(store: &mut Store, language: Language, settings: &Settings, timer: &Value, focus: &Value) -> Value {
    let first = glance::look(store);
    let today = ask(store, "get_view", json!({ "view": "today" }));
    let day = today["day"].as_str().unwrap_or_default();
    let yesterday = day
        .parse::<chrono::NaiveDate>()
        .ok()
        .and_then(|d| d.pred_opt())
        .map_or(String::new(), |d| d.to_string());
    let open: Vec<&Value> = glance::open_today(&today).collect();
    let done = today["done"].as_array().map_or(0, Vec::len);
    let of = done + open.len();
    let time = |t: &Value| {
        let due = t["due"].as_str().unwrap_or_default();
        digits(language, due.split_once('T').filter(|(d, _)| *d == day).map_or("", |(_, time)| time))
    };
    let at = open.iter().find(|t| t["id"].as_str() == first.task.as_deref()).map(|t| time(t));
    let note: Vec<String> = [at.unwrap_or_default(), first.note].into_iter().filter(|part| !part.is_empty()).collect();
    let rows: Vec<Value> = open
        .iter()
        .filter(|t| t["id"].as_str() != first.task.as_deref())
        .take(ROWS)
        .map(|t| {
            let due = t["due"].as_str().unwrap_or_default();
            // How the days are called is Android's to say, but for the last one.
            let late = due.get(..10).filter(|d| *d < day);
            json!({ "id": t["id"], "title": t["title"], "time": time(t), "day": late,
                "late": late.map(|d| if d == yesterday { word(language, "yesterday") } else { String::new() }) })
        })
        .collect();
    // While nothing holds it, a stretch of time counts by itself here too.
    let counting = timer_note(language, timer, focus);
    json!({
        "theme": settings.theme, "rtl": language == Language::Fa, "app": NAME,
        "start": word(language, "task.start"), "stop": word(language, "task.stop"),
        "complete": word(language, "task.complete"),
        "day": day, "calendar": settings.calendar, "done": done, "of": of,
        "part": digits(language, &format!("{done}/{of}")),
        "task": first.task, "title": first.title, "note": note.join(" \u{b7} "), "running": first.running,
        "at": counting["at"], "down": counting["down"], "rows": rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use caliper_core::Now;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::Arc;

    const NINE: &str = "2026-03-04T09:00:00";

    struct Phone {
        store: Option<Store>,
        now: Arc<AtomicI64>,
        dir: std::path::PathBuf,
    }

    impl Phone {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("mobile-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let nine = NINE.parse::<chrono::NaiveDateTime>().unwrap().and_utc().timestamp_millis();
            let mut phone = Phone { store: None, now: Arc::new(AtomicI64::new(nine)), dir };
            phone.wake();
            phone
        }

        /// The process ended without a word, and Android starts it again.
        fn wake(&mut self) {
            self.store = None;
            let now = self.now.clone();
            let clock = Box::new(move || {
                let ms = now.load(Ordering::SeqCst);
                Now { ms, local: chrono::DateTime::from_timestamp_millis(ms).unwrap().naive_utc() }
            });
            self.store = Some(Store::open_unattended(&self.dir.join("t.db"), clock).unwrap());
        }

        fn later(&mut self, minutes: i64) {
            self.now.fetch_add(minutes * 60_000, Ordering::SeqCst);
            self.wake();
        }

        fn ask(&mut self, method: &str, params: Value) -> Value {
            self.store.as_mut().unwrap().call(method, params, &Actor::user(), None).unwrap().value
        }

        fn add(&mut self, text: &str) -> String {
            self.ask("add_tasks", json!({ "tasks": [{ "text": text }] }))["tasks"][0]["id"].as_str().unwrap().into()
        }

        fn look(&mut self) -> Value {
            look(self.store.as_mut().unwrap(), json!({})).unwrap()
        }

        fn press(&mut self, button: &str) {
            let Request::Call(method, params) = request(button) else { panic!("{button}") };
            self.ask(method, params);
        }

        fn spent(&mut self, id: &str) -> f64 {
            self.ask("get_task", json!({ "id": id }))["spent_min"].as_f64().unwrap_or(0.0)
        }
    }

    impl Drop for Phone {
        fn drop(&mut self) {
            self.store = None;
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn tags(seen: &Value) -> Vec<&str> {
        seen["notes"].as_array().unwrap().iter().map(|n| n["tag"].as_str().unwrap()).collect()
    }

    #[test]
    fn a_reminder_rings_after_the_app_has_gone() {
        let mut phone = Phone::new("ring");
        let id = phone.add("Call Sam @today 10:00");
        let seen = phone.look();
        assert_eq!((seen["next_ms"].as_i64(), seen["speaks"].as_bool()), (Some(3_600_050), Some(true)));
        phone.later(60);
        let seen = phone.look();
        assert_eq!(tags(&seen), [id.as_str()]);
        assert_eq!(seen["notes"][0]["go"], json!({ "task": id }));
        assert!(tags(&phone.look()).is_empty());

        phone.press(&format!("snooze:{id}"));
        assert_eq!(phone.look()["next_ms"], 600_050);
        phone.later(10);
        assert_eq!(tags(&phone.look()), [id.as_str()]);
        // Nothing to tell any more once it is done.
        let over = |phone: &mut Phone| look(phone.store.as_mut().unwrap(), json!({ "shown": [id] })).unwrap()["over"].clone();
        assert_eq!(over(&mut phone), json!([]));
        phone.press(&format!("done:{id}"));
        assert_eq!(over(&mut phone), json!([id]));
    }

    #[test]
    fn the_timer_goes_on_without_the_app() {
        let mut phone = Phone::new("timer");
        phone.ask("set_settings", json!({ "still_busy_min": 0, "break_after_min": 0 }));
        let id = phone.add("Dig");
        phone.press(&format!("start:{id}"));
        let at = phone.look()["timer"]["at"].clone();
        phone.later(90);
        assert_eq!(phone.look()["timer"]["at"], at);
        assert_eq!(phone.spent(&id), 90.0);
        // Over two midnights.
        phone.later(2 * 24 * 60);
        phone.press("pause:");
        let days = phone.ask("get_task", json!({ "id": id }))["time_by_day"].clone();
        let minutes: Vec<_> = days.as_array().unwrap().iter().map(|d| d["spent_min"].as_f64().unwrap()).collect();
        assert_eq!(minutes.iter().sum::<f64>(), 90.0 + 2.0 * 1440.0, "{days}");
        assert_eq!((minutes.len(), minutes[1]), (3, 1440.0), "{days}");
        assert!(phone.look()["timer"].is_null());
        phone.later(60);
        assert_eq!(phone.spent(&id), 90.0 + 2.0 * 1440.0);
    }

    #[test]
    fn numbers_are_right_without_a_look() {
        let mut phone = Phone::new("numbers");
        let id = phone.add("Dig");
        phone.press(&format!("start:{id}"));
        phone.later(7);
        assert_eq!(phone.ask("get_view", json!({ "view": "today" }))["totals"]["spent_min"], 7.0);
        assert_eq!(phone.ask("timer", json!({}))["spent_ms"], 7 * 60_000);
    }

    #[test]
    fn a_forgotten_timer_is_asked_about() {
        let mut phone = Phone::new("busy");
        phone.ask("set_settings", json!({ "break_after_min": 0 }));
        let id = phone.add("Dig");
        phone.press(&format!("start:{id}"));
        assert_eq!(phone.look()["next_ms"], 2 * 3_600_000 + 50);
        phone.later(120);
        assert_eq!(tags(&phone.look()), ["busy"]);
        assert!(tags(&phone.look()).is_empty());
        phone.later(10);
        phone.press("busy:yes");
        assert_eq!(phone.look()["next_ms"], 2 * 3_600_000 + 50);
        phone.later(119);
        assert!(tags(&phone.look()).is_empty());
        phone.later(1);
        assert_eq!(tags(&phone.look()), ["busy"]);
        // The answer comes an hour late: that hour was no work either.
        phone.later(60);
        phone.press("busy:no");
        assert_eq!(phone.spent(&id), 130.0);
        let seen = phone.look();
        assert!(seen["timer"].is_null() && tags(&seen).is_empty());
    }

    #[test]
    fn breaks_are_suggested_without_a_look_every_minute() {
        let mut phone = Phone::new("break");
        let id = phone.add("Dig");
        phone.press(&format!("start:{id}"));
        assert_eq!(phone.look()["next_ms"], 3_600_050);
        phone.later(60);
        assert_eq!(tags(&phone.look()), ["break"]);
        assert_eq!(phone.look()["next_ms"], 3_600_050);
        // Half an hour off starts the count anew.
        phone.press("pause:");
        phone.look();
        phone.later(30);
        phone.press(&format!("start:{id}"));
        assert_eq!(phone.look()["next_ms"], 3_600_050);
        phone.later(59);
        assert!(tags(&phone.look()).is_empty());
    }

    #[test]
    fn focus_counts_down_and_says_when_it_is_over() {
        let mut phone = Phone::new("focus");
        let id = phone.add("Dig");
        phone.ask("focus", json!({ "action": "start", "task": id }));
        let seen = phone.look();
        assert_eq!((&seen["timer"]["title"], &seen["timer"]["down"]), (&json!("Dig"), &json!(true)));
        assert_eq!(seen["next_ms"], 25 * 60_000 + 50);
        phone.later(5);
        phone.press("hold:");
        let held = phone.look();
        assert!(held["timer"]["at"].is_null() && held["timer"]["text"].as_str().unwrap().contains("20m"), "{held}");
        phone.later(30);
        phone.press("resume:");
        phone.later(20);
        assert_eq!(tags(&phone.look()), ["focus"]);
        phone.press("next:");
        let rest = phone.look();
        assert!(rest["timer"]["title"].as_str().unwrap().starts_with("Break"), "{rest}");
        assert_eq!(phone.spent(&id), 25.0);
        // The app was gone when the break ended: it says so once it can.
        phone.later(6);
        assert_eq!(tags(&phone.look()), ["focus"]);
    }

    #[test]
    fn an_old_backup_brings_no_old_timer() {
        let mut phone = Phone::new("restore");
        let id = phone.add("Dig");
        phone.press(&format!("start:{id}"));
        phone.ask("back_up", json!({}));
        phone.press("pause:");
        let name = phone.ask("list_backups", json!({}))["backups"][0]["name"].clone();
        phone.later(7 * 24 * 60);
        phone.ask("restore_backup", json!({ "name": name }));
        assert_eq!(phone.ask("timer", json!({}))["running"], false);
        assert_eq!(phone.spent(&id), 0.0);
    }

    #[test]
    fn the_widget_has_the_day() {
        let mut phone = Phone::new("widget");
        let first = phone.add("Write @today 9:30");
        phone.add("Read @today 14:00");
        let widget = phone.look()["widget"].clone();
        assert_eq!((&widget["task"], &widget["part"]), (&json!(first), &json!("0/2")));
        assert_eq!(widget["note"], "09:30");
        assert_eq!((&widget["rows"][0]["title"], &widget["rows"][0]["time"]), (&json!("Read"), &json!("14:00")));
        phone.press(&format!("done:{first}"));
        let widget = phone.look()["widget"].clone();
        assert_eq!((&widget["title"], &widget["part"]), (&json!("Read"), &json!("1/2")));

        phone.add("Think @today");
        phone.later(24 * 60);
        phone.add("Rest @today");
        let row = phone.look()["widget"]["rows"][0].clone();
        assert_eq!((&row["late"], &row["day"]), (&json!("Yesterday"), &json!("2026-03-04")));
        phone.later(24 * 60);
        phone.add("Walk @today");
        let widget = phone.look()["widget"].clone();
        assert_eq!((&widget["day"], &widget["calendar"]), (&json!("2026-03-06"), &json!("gregorian")));
        assert_eq!(widget["rows"][0]["late"], "");
    }
}
