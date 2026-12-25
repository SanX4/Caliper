//! The core as the Android app calls it: the functions of `app.caliper.Core`.
//! The screens, alarms and widgets of one process all share one store.

mod look;

use caliper_core::store::{system_clock, Store};
use caliper_protocol::product::DATABASE;
use caliper_protocol::{Actor, ApiError};
use caliper_shell::notes::{request, Request};
use caliper_shell::words::word;
use caliper_shell::files;
use jni::objects::{JClass, JObject, JString};
use jni::sys::{jboolean, jobjectArray, jstring};
use jni::JNIEnv;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn store() -> MutexGuard<'static, Option<Store>> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn open(dir: &str, persian: bool) -> Result<(), ApiError> {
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
    Ok(())
}

/// The answer and, if something has changed, what to tell the screens.
pub fn call(method: &str, params: &str) -> Result<(Value, Option<Value>), ApiError> {
    let mut place = store();
    let store = place.as_mut().ok_or_else(|| ApiError::new("closed", "The database is not open."))?;
    let params: Value = serde_json::from_str(params).map_err(|e| ApiError::new("invalid", e.to_string()))?;
    let (method, params) = match method {
        "take_recovered" => return Ok((json!(store.take_recovered()), None)),
        "look" => return look::look(store, params).map(|seen| (seen, None)),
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
        _ => (method, params),
    };
    let actor = Actor::user();
    let reply = store.call(method, params, &actor, None)?;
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

/// Returns what went wrong as JSON, or null.
#[no_mangle]
pub extern "system" fn Java_app_caliper_Core_open(
    mut env: JNIEnv,
    _: JClass,
    dir: JString,
    persian: jboolean,
) -> jstring {
    let dir = text(&mut env, &dir);
    match open(&dir, persian != 0) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => env.new_string(json!(e).to_string()).map_or(std::ptr::null_mut(), |s| s.into_raw()),
    }
}

/// Returns three texts of JSON, each of which may be null: the answer, the
/// error, and the change for the screens.
#[no_mangle]
pub extern "system" fn Java_app_caliper_Core_call(
    mut env: JNIEnv,
    _: JClass,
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
