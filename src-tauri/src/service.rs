//! Connects the store to the window, the pipe and the clock.

use crate::idle::{self, Idle};
use crate::notify::Notifier;
use crate::system::{self, Shortcuts};
use crate::update::{self, Updates};
use crate::widget::{self, View};
use crate::{clients, setup, tray, window};
use caliper_core::settings::{Language, Theme};
use caliper_core::store::{system_clock, Store};
use caliper_core::{Tick, CHECKPOINT_MS};
use caliper_protocol::product::{DATABASE, TEST_NETWORK_ENV};
use caliper_protocol::{Actor, ActorKind, ApiError};
use caliper_shell::notes::Away;
use caliper_shell::words::word;
use caliper_shell::{arrival, files, glance};
use caliper_sync::{Host, Link, News, Options};
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, PoisonError};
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
    /// The phones that have the same data.
    link: OnceLock<Arc<Link>>,
    updates: Updates,
    started: Instant,
}

/// When the last look for a new version came through.
const LOOKED: &str = "update_looked";
/// The version that was last put in place, or should have been.
const TRIED: &str = "update_tried";
/// The task that was being worked on meanwhile.
const WORKED: &str = "update_worked";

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
    /// `hidden`: Windows has started the app, and nobody waits for a window.
    pub fn start(app: AppHandle, data_dir: &Path, hidden: bool) -> Result<Arc<Self>, ApiError> {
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
            link: OnceLock::new(),
            updates: Updates::new(data_dir),
            started: Instant::now(),
        });
        service.set_shortcuts();
        service.go_on(hidden);
        let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into());
        // Listening for others makes the firewall ask whoever is at the keyboard.
        let local = window::testing() && std::env::var_os(TEST_NETWORK_ENV).is_none();
        let options = Options { name, phone: false, local };
        match Link::new(data_dir, service.clone(), options) {
            Ok(link) => drop(service.link.set(link)),
            Err(e) => eprintln!("no phone can connect: {}", e.message),
        }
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
        self.look_daily();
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

    fn look_daily(self: &Arc<Self>) {
        // A check has no day to wait, but is told when it may expect it.
        if self.started.elapsed() < BACKUP_AFTER && !window::testing() {
            return;
        }
        let looked = self.recall(LOOKED).and_then(|at| at.as_i64());
        if lock(&self.store).settings().auto_update && self.updates.is_due(looked) {
            self.look_for_update();
        }
    }

    fn look_for_update(self: &Arc<Self>) {
        let service = self.clone();
        std::thread::spawn(move || {
            if service.updates.look(&|| service.tell_of_update()) {
                service.remember(LOOKED, &json!(update::now_ms()));
                service.tell_of_update();
            }
        });
    }

    fn update_state(&self) -> Value {
        let mut state = self.updates.state();
        state["looked_ms"] = json!(self.recall(LOOKED));
        state
    }

    fn tell_of_update(&self) {
        let _ = self.app.emit("update", self.update_state());
    }

    /// After an update: with the same task as before. Then sees whether the new
    /// version is what runs now, or one still waits. If nobody looks, that goes in
    /// place: once for each version, or a bad one would come up for ever.
    fn go_on(self: &Arc<Self>, hidden: bool) {
        if let Some(task) = self.recall(WORKED).filter(Value::is_string) {
            let _ = lock(&self.store).call("timer", json!({ "action": "start", "task": task }), &Actor::system(), None);
            self.remember(WORKED, &Value::Null);
        }
        let service = self.clone();
        std::thread::spawn(move || {
            let tried = service.recall(TRIED);
            service.updates.recall(tried.as_ref().and_then(Value::as_str));
            service.tell_of_update();
            let new = service.updates.version().map(Value::from);
            if hidden && service.updates.is_ready() && new != tried && lock(&service.store).settings().auto_update {
                let _ = service.install(true);
            }
        });
    }

    fn install(&self, hidden: bool) -> Result<Value, ApiError> {
        let version = self.updates.version().filter(|_| self.updates.is_ready());
        let version = version.ok_or_else(|| ApiError::new("not_found", "There is no new version here."))?;
        let timer = lock(&self.store).call("timer", json!({}), &Actor::system(), None).map(|r| r.value).unwrap_or_default();
        self.remember(WORKED, if timer["running"] == true && timer["elsewhere"] != true { &timer["task_id"] } else { &Value::Null });
        self.remember(TRIED, &json!(version));
        update::hand_over(&self.data_dir, hidden).map_err(|e| ApiError::new("write", e.to_string()))?;
        Ok(Value::Null)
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
        if let Some(link) = self.link.get() {
            link.part();
        }
    }

    pub fn handle(
        self: &Arc<Self>,
        method: &str,
        params: Value,
        actor: &Actor,
        key: Option<&str>,
    ) -> Result<Value, ApiError> {
        if let Some(link) = self.link.get().filter(|_| actor.kind == ActorKind::User) {
            if let Some(answer) = link.handle(method, &params) {
                return answer.map(with_picture);
            }
        }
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
            "update_state" => return Ok(self.update_state()),
            "update_look" if actor.kind == ActorKind::User => {
                self.look_for_update();
                return Ok(self.update_state());
            }
            "update_install" if actor.kind == ActorKind::User => return self.install(false),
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
            if let Some(link) = self.link.get() {
                link.changed();
            }
            self.update_tray(matches!(method, "set_settings" | "restore_backup"));
            let event = json!({
                "by": actor.name, "by_kind": actor.kind, "action": method,
                "change_id": change.id, "changes": change.items,
            });
            let _ = self.app.emit("changed", event);
        }
        Ok(reply.value)
    }

    fn import(self: &Arc<Self>, params: &Value) -> Result<Value, ApiError> {
        let (method, params) = files::import(Path::new(params["path"].as_str().unwrap_or_default()))?;
        self.handle(method, params, &Actor::user(), None)
    }

    /// Writes the worklog where the user wants it. No path: they changed their mind.
    fn export(&self, params: Value) -> Result<Value, ApiError> {
        let name = files::worklog_name(&params);
        let log = lock(&self.store).call("get_worklog", params, &Actor::user(), None)?.value;
        let path = if window::testing() {
            Some(self.data_dir.join("worklog.csv"))
        } else {
            system::ask_where_to_save(&self.app, &name)
        };
        let Some(path) = path else { return Ok(json!({ "path": null })) };
        std::fs::write(&path, files::worklog_csv(&log, &word(self.language(), "csv.header")))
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
        Some(View {
            glance: glance::look(&mut store),
            rtl: settings.language == Language::Fa,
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

/// The core's part of talking to phones.
impl Host for Service {
    fn with(&self, f: &mut dyn FnMut(&mut Store)) {
        f(&mut lock(&self.store))
    }

    fn addresses(&self) -> Vec<Ipv4Addr> {
        system::addresses()
    }

    fn heard(&self, news: News) {
        match news {
            News::Link => {
                if let Some(link) = self.link.get() {
                    let _ = self.app.emit("link", with_picture(link.state()));
                }
            }
            News::Changed { steps } => {
                let _ = self.wake.send(());
                self.update_tray(false);
                let event = arrival::event(&lock(&self.store), &steps);
                let _ = self.app.emit("changed", event);
            }
        }
    }
}

/// Adds the code for the phone's camera, as the path of a drawing.
fn with_picture(mut state: Value) -> Value {
    let Some(uri) = state["invite"]["uri"].as_str() else { return state };
    let Ok(code) = qrcodegen::QrCode::encode_text(uri, qrcodegen::QrCodeEcc::Medium) else { return state };
    let mut path = String::new();
    for y in 0..code.size() {
        for x in (0..code.size()).filter(|x| code.get_module(*x, y)) {
            path += &format!("M{x} {y}h1v1h-1z");
        }
    }
    state["invite"]["picture"] = json!({ "size": code.size(), "path": path });
    state
}
