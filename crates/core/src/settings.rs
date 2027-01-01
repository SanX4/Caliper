//! User preferences. Stored one row per key, so undo works per preference.

use crate::calendar::Calendar;
use crate::cx::{invalid, Cx, Result};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Fa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// The same on all devices of a person: what days, dates and work mean to them.
/// The others are about the device itself.
pub const SHARED: [&str; 9] = [
    "calendar", "day_first", "week_start", "day_start_hour", "remind_at_start", "break_after_min", "focus_min",
    "break_min", "long_break_min",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub calendar: Calendar,
    /// 3/1 means the 3rd of January.
    pub day_first: bool,
    /// Sunday = 0.
    pub week_start: u8,
    /// Work after midnight still counts for the day before until this hour.
    pub day_start_hour: u8,
    pub reduce_motion: bool,
    /// Draws the window without the graphics card: less memory, more CPU.
    pub low_memory: bool,
    pub sidebar_open: bool,
    /// Looks for a new version once a day and brings it. Off: only when asked to.
    pub auto_update: bool,
    /// A small window with the task at hand while the main one is away.
    pub widget: bool,
    /// A task that is given a time gets a reminder for it.
    pub remind_at_start: bool,
    /// Asks what to do with the time when nobody touched the computer for this
    /// many minutes. 0: never. The same goes for the next one.
    pub idle_min: u32,
    /// Reminds of a break after this much work without one.
    pub break_after_min: u32,
    /// Asks whether the timer is still right after this long, where nothing
    /// tells whether somebody is there. 0: never.
    pub still_busy_min: u32,
    /// Lengths in minutes.
    pub focus_min: u32,
    pub break_min: u32,
    pub long_break_min: u32,
    /// Work from anywhere in Windows, such as "Ctrl+Shift+X". Null: none.
    pub shortcut_show: Option<String>,
    pub shortcut_add: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::En,
            theme: Theme::System,
            calendar: Calendar::Gregorian,
            day_first: true,
            week_start: 1,
            day_start_hour: 0,
            reduce_motion: false,
            low_memory: false,
            sidebar_open: true,
            auto_update: true,
            widget: false,
            remind_at_start: true,
            idle_min: 5,
            break_after_min: 60,
            still_busy_min: 120,
            focus_min: 25,
            break_min: 5,
            long_break_min: 15,
            shortcut_show: Some("Ctrl+Shift+X".into()),
            shortcut_add: None,
        }
    }
}

pub fn load(db: &Connection) -> rusqlite::Result<Settings> {
    let mut all = serde_json::to_value(Settings::default()).expect("plain data");
    let mut stmt = db.prepare_cached("SELECT key, value FROM setting")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (key, text) = row?;
        let Ok(value) = serde_json::from_str::<Value>(&text) else { continue };
        // One unreadable value must not take the others down with it.
        let mut next = all.clone();
        next[&key] = value;
        if serde_json::from_value::<Settings>(next.clone()).is_ok() {
            all = next;
        }
    }
    Ok(serde_json::from_value(all).expect("checked above"))
}

pub fn set(cx: &Cx, changes: Map<String, Value>) -> Result<Value> {
    let mut all = serde_json::to_value(cx.settings).expect("plain data");
    for (key, value) in &changes {
        all[key] = value.clone();
    }
    let new: Settings = match serde_json::from_value(all.clone()) {
        Ok(new) => new,
        Err(e) => return invalid(format!("Invalid setting: {e}")),
    };
    let lengths = [new.focus_min, new.break_min, new.long_break_min];
    if new.week_start > 6 || new.day_start_hour > 23 || lengths.iter().any(|m| !(1..=240).contains(m))
        || new.idle_min.max(new.break_after_min).max(new.still_busy_min) > 600
    {
        return invalid("Setting out of range.");
    }
    for (key, value) in changes {
        cx.run(
            "INSERT INTO setting VALUES (?1, ?2) ON CONFLICT DO UPDATE SET value = ?2",
            &[&key, &value.to_string()],
        )?;
    }
    Ok(all)
}
