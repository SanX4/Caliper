//! Connects the store to the window, the pipe and the clock.

use crate::idle::{self, Idle};
use crate::notify::{Away, Notifier};
use crate::system::{self, Shortcuts};
use crate::widget::{self, View};
use crate::words::{digits, word};
use crate::{clients, setup, tray, window};
use caliper_core::settings::{Language, Theme};
use caliper_core::store::{system_clock, Store};
use caliper_core::{Tick, CHECKPOINT_MS};
use caliper_protocol::product::DATABASE;
use caliper_protocol::{Actor, ActorKind, ApiError};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// The clock can jump while the computer sleeps, so never wait longer.
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);
/// How long after the start the first backup may be made.
const BACKUP_AFTER: Duration = Duration::from_secs(60);

pub struct Service {
    app: AppHandle,
    store: Mutex<Store>,
    /// Where the window should go once it has loaded.
    target: Mutex<Option<Value>>,
    /// Wakes the background thread when something has changed.
    wake: mpsc::Sender<()>,
    data_dir: PathBuf,
    notifier: Notifier,
    shortcuts: Option<Shortcuts>,
    idle: Mutex<Idle>,
    /// The task the tray shows.
    in_tray: Mutex<Option<String>>,
    started: Instant,
}

/// In the order the shortcuts are registered in.
const SHORTCUTS: [&str; 2] = ["shortcut_show", "shortcut_add"];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn windows_speaks_persian() -> bool {
    const LANG_PERSIAN: u16 = 0x29;
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == LANG_PERSIAN }
}

impl Service {
    pub fn start(app: AppHandle, data_dir: &Path) -> Result<Arc<Self>, ApiError> {
        let mut store = Store::open(&data_dir.join(DATABASE), system_clock())?;
        if store.is_new() && windows_speaks_persian() {
            let settings = json!({ "language": "fa", "calendar": "jalali", "week_start": 6 });
            store.call("set_settings", settings, &Actor::system(), None)?;
        }
        let (wake, woken) = mpsc::channel();
        let pressed = app.clone();
        // A test must not take shortcuts away from whoever is at the keyboard.
        let shortcuts = (!window::testing()).then(|| {
            Shortcuts::listen(move |i| match i {
                0 => window::toggle(&pressed),
                _ => pressed.state::<Arc<Service>>().go(json!({ "add": true })),
            })
        });
        let service = Arc::new(Service {
            app,
            store: Mutex::new(store),
            target: Mutex::new(None),
            wake,
            data_dir: data_dir.to_path_buf(),
            notifier: Notifier::new(data_dir.to_path_buf()),
            shortcuts,
            idle: Mutex::default(),
            in_tray: Mutex::new(None),
            started: Instant::now(),
        });
        service.set_shortcuts();
        let waker = Mutex::new(service.wake.clone());
        system::on_resume(move || {
            let _ = lock(&waker).send(());
        });
        let waker = Mutex::new(service.wake.clone());
        system::on_clock_change(move || {
            let _ = lock(&waker).send(());
        });
        let background = Arc::downgrade(&service);
        std::thread::spawn(move || {
            let mut wait = Duration::ZERO;
            loop {
                if let Err(mpsc::RecvTimeoutError::Disconnected) = woken.recv_timeout(wait) {
                    return;
                }
                let Some(service) = background.upgrade() else { return };
                wait = service.tick();
            }
        });
        Ok(service)
    }

    /// Returns the names of the settings whose shortcut is not to be had.
    fn set_shortcuts(&self) -> Vec<&'static str> {
        let Some(shortcuts) = &self.shortcuts else { return vec![] };
        let settings = lock(&self.store).settings().clone();
        let taken = shortcuts.set(vec![settings.shortcut_show, settings.shortcut_add]);
        taken.into_iter().filter_map(|i| SHORTCUTS.get(i).copied()).collect()
    }

    /// Books running time, notices a new day and reminds. Returns when to come
    /// back.
    fn tick(self: &Arc<Self>) -> Duration {
        let mut store = lock(&self.store);
        let new_day = store.new_day().unwrap_or(false);
        let Tick { timer_runs, notices, next_ms } = store.tick().unwrap_or_default();
        let language = store.settings().language;
        let idle_ms = store.settings().idle_min as i64 * 60_000;
        let next_day = Duration::from_millis(store.ms_to_next_day().max(0) as u64 + 500);
        drop(store);
        self.back_up_daily();
        if new_day {
            let _ = self.app.emit("changed", json!({ "by_kind": "system" }));
        }
        for notice in &notices {
            self.notifier.show(self, notice, language);
        }
        let longest = if timer_runs { Duration::from_millis(CHECKPOINT_MS as u64) } else { LONGEST_WAIT };
        let next = next_ms.map_or(longest, |ms| Duration::from_millis(ms.max(0) as u64 + 50));
        let look = if timer_runs && idle_ms > 0 && !window::testing() {
            self.look_for_idle(idle_ms, language)
        } else {
            lock(&self.idle).forget();
            longest
        };
        next_day.min(longest).min(next).min(look)
    }

    /// Not at the very start, when the user waits for the window.
    fn back_up_daily(&self) {
        if self.started.elapsed() < BACKUP_AFTER {
            return;
        }
        if let Err(e) = lock(&self.store).back_up_daily() {
            eprintln!("no backup today: {}", ApiError::from(e).message);
        }
    }

    fn look_for_idle(self: &Arc<Self>, limit_ms: i64, language: Language) -> Duration {
        let status = lock(&self.store).call("timer", json!({}), &Actor::system(), None);
        let status = status.map(|r| r.value).unwrap_or_default();
        let now = status["at_ms"].as_i64().unwrap_or_default();
        let (wait, back) = lock(&self.idle).look(now, idle::untouched_ms(), limit_ms);
        if let (Some(ms), Some(task)) = (back, status["task_id"].as_str()) {
            let title = status["title"].as_str().unwrap_or_default().to_string();
            let away = Away { task: task.into(), title, minutes: (ms / 60_000).max(1) };
            self.notifier.show_away(self, &away, language);
        }
        wait
    }

    pub fn low_memory(&self) -> bool {
        lock(&self.store).settings().low_memory
    }

    pub fn language(&self) -> Language {
        lock(&self.store).settings().language
    }

    pub fn shut_down(&self) {
        let _ = lock(&self.store).shut_down();
    }

    pub fn handle(
        &self,
        method: &str,
        params: Value,
        actor: &Actor,
        key: Option<&str>,
    ) -> Result<Value, ApiError> {
        match method {
            "open_app" => return self.open(params, actor),
            // Only the installer and the user close it.
            "quit" if actor.kind == ActorKind::User => {
                let app = self.app.clone();
                // After the answer has gone out.
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(100));
                    app.exit(0);
                });
                return Ok(Value::Null);
            }
            // The window asks for this when it starts.
            "take_target" => return Ok(lock(&self.target).take().unwrap_or(Value::Null)),
            "open_path" if actor.kind == ActorKind::User => {
                system::open_path(params["path"].as_str().unwrap_or_default())?;
                return Ok(Value::Null);
            }
            "export_worklog" if actor.kind == ActorKind::User => return self.export(params),
            "ai_clients" => return Ok(json!({ "clients": clients::list() })),
            "connect_ai" if actor.kind == ActorKind::User => {
                clients::connect(params["client"].as_str().unwrap_or_default())?;
                return Ok(json!({ "clients": clients::list() }));
            }
            "autostart" if actor.kind == ActorKind::User => {
                if let Some(on) = params["on"].as_bool() {
                    if !setup::start_with_windows(on) {
                        return Err(ApiError::new("write", "Windows did not accept the change."));
                    }
                }
                return Ok(json!({ "on": setup::starts_with_windows() }));
            }
            // The window asks this once, to say it.
            "take_recovered" if actor.kind == ActorKind::User => {
                return Ok(json!(lock(&self.store).take_recovered()));
            }
            "choose_backup" if actor.kind == ActorKind::User => {
                return Ok(json!({ "path": system::ask_for_backup(&self.app) }));
            }
            "import_file" if actor.kind == ActorKind::User => return self.import(&params),
            _ => {}
        }
        let shortcuts = method == "restore_backup"
            || method == "set_settings" && SHORTCUTS.iter().any(|s| params.get(s).is_some());
        let mut reply = lock(&self.store).call(method, params, actor, key)?;
        if shortcuts {
            reply.value["taken"] = json!(self.set_shortcuts());
        }
        if let Some(change) = &reply.change {
            let _ = self.wake.send(());
            self.update_tray(matches!(method, "set_settings" | "restore_backup"));
            let event = json!({
                "by": actor.name, "by_kind": actor.kind, "action": method,
                "change_id": change.id, "changes": change.items,
            });
            let _ = self.app.emit("changed", event);
        }
        Ok(reply.value)
    }

    /// A database is a copy of this app's own data; anything else has to be the
    /// original's backup.
    fn import(&self, params: &Value) -> Result<Value, ApiError> {
        let path = Path::new(params["path"].as_str().unwrap_or_default());
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("db")) {
            return self.handle("restore_backup", json!({ "file": path }), &Actor::user(), None);
        }
        let text = std::fs::read_to_string(path)
            .map_err(|e| ApiError::new("read", format!("{}: {e}", path.display())))?;
        self.handle("import_backup", json!({ "text": text }), &Actor::user(), None)
    }

    /// Writes the worklog where the user wants it. No path: they changed their mind.
    fn export(&self, params: Value) -> Result<Value, ApiError> {
        let name = format!("{}-{}.csv", params["from"].as_str().unwrap_or("worklog"), params["to"].as_str().unwrap_or(""));
        let log = lock(&self.store).call("get_worklog", params, &Actor::user(), None)?.value;
        let path = if window::testing() {
            Some(self.data_dir.join("worklog.csv"))
        } else {
            system::ask_where_to_save(&self.app, &name)
        };
        let Some(path) = path else { return Ok(json!({ "path": null })) };
        std::fs::write(&path, worklog_csv(&log, &word(self.language(), "csv.header")))
            .map_err(|e| ApiError::new("write", format!("{}: {e}", path.display())))?;
        Ok(json!({ "path": path.to_string_lossy() }))
    }

    /// Null: the widget is off.
    pub fn widget_view(&self) -> Option<View> {
        let mut store = lock(&self.store);
        let settings = store.settings().clone();
        if !settings.widget {
            return None;
        }
        let language = settings.language;
        let mut ask = |method: &str, params: Value| {
            store.call(method, params, &Actor::system(), None).map(|r| r.value).unwrap_or_default()
        };
        let timer = ask("timer", json!({}));
        let focus = ask("focus", json!({}));
        let running = timer["running"] == true;
        let today = if running { Value::Null } else { ask("get_view", json!({ "view": "today" })) };
        let task = if running {
            &timer
        } else {
            let open = today["tasks"].as_array().into_iter().flatten();
            open.chain(today["overdue"].as_array().into_iter().flatten()).next().unwrap_or(&Value::Null)
        };
        let id = task["task_id"].as_str().or(task["id"].as_str()).map(String::from);
        // What is left of a stretch of focused work, or else the time so far.
        let left = focus["length_ms"].as_i64().map(|ms| (ms - focus["elapsed_ms"].as_i64().unwrap_or(0)).max(0));
        let note = match left.filter(|_| focus["active"] == true) {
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
        };
        Some(View {
            title: match &id {
                Some(_) => task["title"].as_str().unwrap_or_default().into(),
                None => word(language, "day.finished"),
            },
            task: id,
            note,
            running,
            rtl: language == Language::Fa,
            dark: match settings.theme {
                Theme::Dark => true,
                Theme::Light => false,
                Theme::System => widget::windows_is_dark(),
            },
        })
    }

    pub fn remember(&self, key: &str, value: &Value) {
        let _ = lock(&self.store).remember(key, value);
    }

    pub fn recall(&self, key: &str) -> Option<Value> {
        lock(&self.store).recall(key)
    }

    fn update_tray(&self, always: bool) {
        widget::update(&self.app);
        let status = lock(&self.store).call("timer", json!({}), &Actor::system(), None);
        let running = status.ok().and_then(|r| r.value["title"].as_str().map(String::from));
        // Not while holding the lock: the tray belongs to the main thread, which
        // may be waiting for it.
        let before = std::mem::replace(&mut *lock(&self.in_tray), running.clone());
        if always || before != running {
            tray::update(&self.app, self.language(), running.as_deref());
        }
    }

    /// Opens the window at a place, given as the UI's own route.
    pub fn go(&self, target: Value) {
        *lock(&self.target) = Some(target);
        let _ = self.app.emit("navigate", json!({}));
        window::open(&self.app);
    }

    fn open(&self, params: Value, actor: &Actor) -> Result<Value, ApiError> {
        let target = lock(&self.store).call("resolve_target", params, actor, None)?.value;
        if target.as_object().is_some_and(|t| !t.is_empty()) {
            // An open window hears the event; a new one asks when it is ready.
            *lock(&self.target) = Some(target.clone());
            let _ = self.app.emit("navigate", json!({}));
        }
        window::open(&self.app);
        Ok(json!({ "opened": true, "at": target }))
    }
}

/// "1h 20m", as the window writes it.
fn length(language: Language, minutes: f64) -> String {
    let all = minutes.floor() as i64;
    let (h, m) = (all / 60, all % 60);
    let key = match (h, m) {
        (0, _) => "duration.m",
        (_, 0) => "duration.h",
        _ => "duration.hm",
    };
    digits(language, &word(language, key).replace("{h}", &h.to_string()).replace("{m}", &m.to_string()))
}

/// Starts with a mark that tells Excel the text is Unicode.
fn worklog_csv(log: &Value, header: &str) -> String {
    let cell = |v: &Value| {
        let text = v.as_str().unwrap_or_default();
        // A spreadsheet would run a title that starts like a formula.
        let safe = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
        format!("\"{safe}{}\"", text.replace('"', "\"\""))
    };
    let mut out = format!("\u{feff}{header}\r\n");
    for e in log["entries"].as_array().into_iter().flatten() {
        let minutes = e["spent_min"].as_f64().unwrap_or_default();
        let day = e["day"].as_str().unwrap_or_default();
        out += &format!("{day},{},{},{minutes}\r\n", cell(&e["project"]), cell(&e["task"]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_is_safe_to_open() {
        let log = json!({ "entries": [
            { "day": "2026-03-04", "project": null, "task": "Say \"hi\", twice", "spent_min": 12.5 },
            { "day": "2026-03-03", "project": "Home", "task": "=HYPERLINK(1)", "spent_min": 3.0 },
        ] });
        let lines: Vec<_> = worklog_csv(&log, "a,b,c,d").lines().map(String::from).collect();
        assert_eq!(lines[1], "2026-03-04,\"\",\"Say \"\"hi\"\", twice\",12.5");
        assert_eq!(lines[2], "2026-03-03,\"Home\",\"'=HYPERLINK(1)\",3");
    }
}
