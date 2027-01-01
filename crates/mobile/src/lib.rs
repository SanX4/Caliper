//! The core as the Android app calls it: the functions of `app.caliper.Core`.
//! The screens, alarms and widgets of one process all share one store.

mod look;

use caliper_core::store::{system_clock, Store};
use caliper_protocol::product::DATABASE;
use caliper_protocol::{Actor, ApiError};
use caliper_shell::notes::{request, Request};
use caliper_shell::words::word;
use caliper_shell::updates::{newer, Kind, LARGEST, LIST, RELEASES};
use caliper_shell::{arrival, files};
use caliper_sync::{Host, Link, News, Options};
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jobjectArray, jstring};
use jni::{JNIEnv, JavaVM};
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

static STORE: Mutex<Option<Store>> = Mutex::new(None);
/// The computer that has the same data.
static LINK: OnceLock<Arc<Link>> = OnceLock::new();
/// Hears what happens without having been asked for: an event and its JSON.
pub static EAR: OnceLock<Ear> = OnceLock::new();
type Ear = Box<dyn Fn(&str, &str) + Send + Sync>;

fn store() -> MutexGuard<'static, Option<Store>> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Phone;

impl Host for Phone {
    fn with(&self, f: &mut dyn FnMut(&mut Store)) {
        if let Some(store) = store().as_mut() {
            f(store);
        }
    }

    /// Nobody calls a phone.
    fn addresses(&self) -> Vec<Ipv4Addr> {
        vec![]
    }

    fn heard(&self, news: News) {
        let (event, value) = match news {
            News::Link => ("link", LINK.get().map(|link| link.state())),
            News::Changed { steps } => ("changed", store().as_ref().map(|store| arrival::event(store, &steps))),
        };
        if let (Some(ear), Some(value)) = (EAR.get(), value) {
            ear(event, &value.to_string());
        }
    }
}

/// `name`: what the phone is called, for the computer to show.
pub fn open(dir: &str, persian: bool, name: &str) -> Result<(), ApiError> {
    let mut place = store();
    if place.is_some() {
        return Ok(());
    }
    let mut new = Store::open_unattended(&Path::new(dir).join(DATABASE), system_clock())?;
    if new.is_new() && persian {
        let settings = json!({ "language": "fa", "calendar": "jalali", "week_start": 6 });
        new.call("set_settings", settings, &Actor::system(), None)?;
    }
    *place = Some(new);
    drop(place);
    // On a computer it is a test, see examples/desk.rs.
    let options = Options { name: name.into(), phone: true, local: cfg!(not(target_os = "android")) };
    if let Ok(link) = Link::new(Path::new(dir), Arc::new(Phone), options) {
        let _ = LINK.set(link);
    }
    Ok(())
}

/// What is about the computer, and must not hold the store while it waits.
fn call_link(link: &Arc<Link>, method: &str, params: &str) -> Option<Result<Value, ApiError>> {
    match method {
        "link_open" => link.open(),
        "link_close" => link.close(),
        // Takes as long as the computer does.
        "link_once" => return Some(Ok(json!(link.once()))),
        _ => return link.handle(method, &serde_json::from_str(params).unwrap_or_default()),
    }
    Some(Ok(Value::Null))
}

/// What a list of a release has for this phone: Updates.kt does the rest.
fn newer_version(params: &str) -> Result<Value, ApiError> {
    let params: Value = serde_json::from_str(params).map_err(|e| ApiError::new("invalid", e.to_string()))?;
    let text = |key: &str| params[key].as_str().unwrap_or_default();
    let offer = newer(text("list"), Kind::Phone, text("now"));
    Ok(json!({
        "releases": RELEASES, "list": format!("latest/download/{LIST}"), "largest": LARGEST,
        "offer": offer.map(|o| json!({
            "version": o.version, "path": o.path(), "file": o.file,
            "sha256": o.sha256.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        })),
    }))
}

/// The answer and, if something has changed, what to tell the screens.
pub fn call(method: &str, params: &str) -> Result<(Value, Option<Value>), ApiError> {
    if method == "newer_version" {
        return newer_version(params).map(|value| (value, None));
    }
    if let Some(answer) = LINK.get().and_then(|link| call_link(link, method, params)) {
        return answer.map(|value| (value, None));
    }
    let mut place = store();
    let store = place.as_mut().ok_or_else(|| ApiError::new("closed", "The database is not open."))?;
    let params: Value = serde_json::from_str(params).map_err(|e| ApiError::new("invalid", e.to_string()))?;
    let mut actor = Actor::user();
    let (method, params) = match method {
        "take_recovered" => return Ok((json!(store.take_recovered()), None)),
        "look" => {
            let mut seen = look::look(store, params)?;
            seen["away"] = json!(LINK.get().is_some_and(|link| link.wants_away()));
            return Ok((seen, None));
        }
        "back_up_daily" => return Ok((json!(store.back_up_daily().map_err(ApiError::from)?), None)),
        "worklog_csv" => {
            let name = files::worklog_name(&params);
            let log = store.call("get_worklog", params, &Actor::user(), None)?.value;
            let header = word(store.settings().language, "csv.header");
            return Ok((json!({ "name": name, "text": files::worklog_csv(&log, &header) }), None));
        }
        "save_copy" => {
            let folder = Path::new(params["folder"].as_str().unwrap_or_default());
            return Ok((json!({ "name": store.save_copy(folder).map_err(ApiError::from)? }), None));
        }
        "import_file" => files::import(Path::new(params["path"].as_str().unwrap_or_default()))?,
        // A button of a notification, the widget or the tile.
        "act" => match request(params["arguments"].as_str().unwrap_or_default()) {
            Request::Call(method, params) => (method, params),
            _ => return Ok((Value::Null, None)),
        },
        // The assistant of the phone, which can add and nothing else.
        "assist" => {
            actor = Actor::ai("assistant");
            ("add_tasks", params)
        }
        _ => (method, params),
    };
    let reply = store.call(method, params, &actor, None)?;
    if let Some(link) = LINK.get().filter(|_| reply.change.is_some()) {
        link.changed();
    }
    let event = reply.change.map(|change| {
        json!({
            "by": actor.name, "by_kind": actor.kind, "action": method,
            "change_id": change.id, "changes": change.items,
        })
    });
    Ok((reply.value, event))
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

/// Calls `Core.heard` from a thread that Java does not know.
fn tell(vm: &JavaVM, class: &GlobalRef, event: &str, value: &str) {
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let (Ok(event), Ok(value)) = (env.new_string(event), env.new_string(value)) else { return };
    let class = JClass::from(unsafe { JObject::from_raw(class.as_raw()) });
    let args = [JValue::Object(&event), JValue::Object(&value)];
    if env.call_static_method(class, "heard", "(Ljava/lang/String;Ljava/lang/String;)V", &args).is_err() {
        let _ = env.exception_clear();
    }
}

/// Returns what went wrong as JSON, or null.
#[no_mangle]
pub extern "system" fn Java_app_caliper_Core_open(
    mut env: JNIEnv,
    core: JObject,
    dir: JString,
    persian: jboolean,
    name: JString,
) -> jstring {
    let (dir, name) = (text(&mut env, &dir), text(&mut env, &name));
    // `Core` is an object of Kotlin, so this is that object and not its class.
    let class = env.get_object_class(&core).and_then(|class| env.new_global_ref(class));
    if let (Ok(vm), Ok(class)) = (env.get_java_vm(), class) {
        let _ = EAR.set(Box::new(move |event, value| tell(&vm, &class, event, value)));
    }
    match open(&dir, persian != 0, &name) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => env.new_string(json!(e).to_string()).map_or(std::ptr::null_mut(), |s| s.into_raw()),
    }
}

/// Returns three texts of JSON, each of which may be null: the answer, the
/// error, and the change for the screens.
#[no_mangle]
pub extern "system" fn Java_app_caliper_Core_call(
    mut env: JNIEnv,
    _: JObject,
    method: JString,
    params: JString,
) -> jobjectArray {
    let (method, params) = (text(&mut env, &method), text(&mut env, &params));
    let out = match call(&method, &params) {
        Ok((value, event)) => [Some(value.to_string()), None, event.map(|e| e.to_string())],
        Err(e) => [None, Some(json!(e).to_string()), None],
    };
    let Ok(array) = env.new_object_array(3, "java/lang/String", JObject::null()) else {
        return std::ptr::null_mut();
    };
    for (i, s) in out.into_iter().enumerate() {
        let Some(s) = s else { continue };
        let Ok(s) = env.new_string(s) else { return std::ptr::null_mut() };
        if env.set_object_array_element(&array, i as i32, s).is_err() {
            return std::ptr::null_mut();
        }
    }
    array.into_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(method: &str, params: Value) -> Value {
        call(method, &params.to_string()).unwrap_or_else(|e| panic!("{method}: {}", e.message)).0
    }

    #[test]
    fn a_release_is_read_for_the_phone() {
        let list = format!("{}  Caliper-0.5.0-android-arm64.apk\n", "0f".repeat(32));
        let offer = |now: &str| ask("newer_version", json!({ "list": list, "now": now }))["offer"].clone();
        assert_eq!(offer("0.4.0")["path"], "download/v0.5.0/Caliper-0.5.0-android-arm64.apk");
        assert_eq!(offer("0.4.0")["sha256"], "0f".repeat(32));
        assert!(offer("0.5.0").is_null());
        assert_eq!(ask("newer_version", json!({}))["list"], "latest/download/SHA256SUMS.txt");
    }

    #[test]
    fn the_assistant_adds_and_that_can_be_undone() {
        let dir = std::env::temp_dir().join(format!("caliper-assist-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        open(dir.to_str().unwrap(), false, "test").unwrap();

        let task = json!({ "tasks": [{ "title": "Plan the launch", "due": "2030-01-02T10:00", "estimate_min": 45 }] });
        let (added, change) = call("assist", &task.to_string()).unwrap();
        assert_eq!(added["tasks"][0]["title"], "Plan the launch");
        assert_eq!(added["tasks"][0]["due"], "2030-01-02T10:00");
        let change = change.unwrap();
        assert_eq!((&change["by_kind"], &change["by"]), (&json!("ai"), &json!("assistant")));

        // It cannot say a date that Caliper does not know, and nothing is added then.
        let wrong = json!({ "tasks": [{ "title": "Lost", "due": "someday" }] });
        assert_eq!(call("assist", &wrong.to_string()).unwrap_err().code, "invalid");
        let found = |text: &str| ask("search_tasks", json!({ "query": text }))["tasks"].as_array().unwrap().len();
        assert_eq!((found("launch"), found("Lost")), (1, 0));

        ask("undo", json!({ "change_id": change["change_id"] }));
        assert_eq!(found("launch"), 0);
    }
}
