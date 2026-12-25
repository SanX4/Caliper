//! What every command gets: the open transaction, the time and the settings,
//! plus helpers for reading input and looking names up.

use crate::calendar::Calendar;
use crate::db::normalize;
use crate::quick_add::{self, Moment};
use crate::settings::Settings;
use caliper_protocol::{Actor, ApiError};
use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use rusqlite::types::ToSql;
use rusqlite::{Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Debug)]
pub enum Error {
    Api(ApiError),
    Db(rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<ApiError> for Error {
    fn from(e: ApiError) -> Self {
        Error::Api(e)
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e)
    }
}
impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        match e {
            Error::Api(e) => e,
            Error::Db(e) => ApiError::new("database", format!("Database error: {e}")),
        }
    }
}

pub fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(ApiError::new("invalid", message).into())
}

pub fn input<T: DeserializeOwned>(params: Value) -> Result<T> {
    let params = if params.is_null() { Value::Object(Default::default()) } else { params };
    serde_json::from_value(params).or_else(|e| invalid(format!("Invalid parameters: {e}")))
}

/// Outer `None`: not given. Inner `None`: null, meaning "clear it".
pub type Patch<T> = Option<Option<T>>;

pub fn patch<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> std::result::Result<Patch<T>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub ms: i64,
    pub local: NaiveDateTime,
}

pub struct Cx<'a> {
    pub db: &'a Connection,
    pub now: Now,
    pub today: NaiveDate,
    pub settings: &'a Settings,
    pub actor: &'a Actor,
    /// The app is not there all the time, as on a phone: the timer goes on
    /// without it, and silence says nothing about whether somebody works.
    pub unattended: bool,
}

/// The day a moment counts for, when days start later than midnight.
pub fn logical_day(local: NaiveDateTime, settings: &Settings) -> NaiveDate {
    (local - TimeDelta::hours(settings.day_start_hour as i64)).date()
}

pub fn day_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

pub fn time_text(time: NaiveTime) -> String {
    time.format("%H:%M").to_string()
}

pub fn join_moment(day: Option<String>, time: Option<String>) -> Option<String> {
    day.map(|d| match time {
        Some(t) => format!("{d}T{t}"),
        None => d,
    })
}

const WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// Sunday = 0.
pub fn weekday_number(name: &str) -> Result<u32> {
    let name = name.trim().to_lowercase();
    match WEEKDAYS.iter().position(|w| name.len() >= 3 && name.starts_with(w)) {
        Some(i) => Ok(i as u32),
        None => Err(ApiError::new("invalid", format!("Unknown weekday '{name}'."))
            .with_options(WEEKDAYS.map(String::from).to_vec())
            .into()),
    }
}

pub fn weekday_mask(names: &[String]) -> Result<u8> {
    names.iter().try_fold(0, |mask, n| Ok(mask | 1 << weekday_number(n)?))
}

pub fn weekday_names(mask: u8) -> Vec<&'static str> {
    (0..7).filter(|i| mask & 1 << i != 0).map(|i| WEEKDAYS[i]).collect()
}

pub fn weekday_text(n: u32) -> &'static str {
    WEEKDAYS[n as usize % 7]
}

impl<'a> Cx<'a> {
    pub fn id(&self) -> Result<String> {
        Ok(self.one("SELECT lower(hex(randomblob(8)))", &[])?)
    }

    pub fn run(&self, sql: &str, params: &[&dyn ToSql]) -> rusqlite::Result<usize> {
        self.db.prepare_cached(sql)?.execute(params)
    }

    pub fn one<T: rusqlite::types::FromSql>(
        &self,
        sql: &str,
        params: &[&dyn ToSql],
    ) -> rusqlite::Result<T> {
        self.db.prepare_cached(sql)?.query_row(params, |r| r.get(0))
    }

    pub fn maybe<T: rusqlite::types::FromSql>(
        &self,
        sql: &str,
        params: &[&dyn ToSql],
    ) -> rusqlite::Result<Option<T>> {
        self.db.prepare_cached(sql)?.query_row(params, |r| r.get(0)).optional()
    }

    pub fn column<T: rusqlite::types::FromSql>(
        &self,
        sql: &str,
        params: &[&dyn ToSql],
    ) -> rusqlite::Result<Vec<T>> {
        self.db.prepare_cached(sql)?.query_map(params, |r| r.get(0))?.collect()
    }

    /// Id and title of every live row, in display order.
    pub fn titles(&self, table: &str) -> rusqlite::Result<Vec<(String, String)>> {
        let live = if matches!(table, "folder" | "section") { "" } else { "WHERE deleted_at IS NULL" };
        self.db
            .prepare_cached(&format!("SELECT id, title FROM {table} {live} ORDER BY pos"))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Finds a row by id or by title. A title that fits several rows, or none,
    /// is an error listing what could have been meant.
    pub fn find(&self, table: &str, text: &str) -> Result<String> {
        self.pick(table, text, self.titles(table)?)
    }

    pub fn pick(&self, table: &str, text: &str, rows: Vec<(String, String)>) -> Result<String> {
        if rows.iter().any(|(id, _)| id == text) {
            return Ok(text.to_string());
        }
        let key = |s: &str| normalize(s.trim().trim_start_matches(['#', '+'])).to_lowercase();
        let wanted = key(text);
        let same: Vec<_> = rows.iter().filter(|(_, title)| key(title) == wanted).collect();
        let named = |(id, title): &(String, String)| format!("{title} (id {id})");
        match same.as_slice() {
            [(id, _)] => Ok(id.clone()),
            [] => {
                let close: Vec<_> = rows.iter().filter(|(_, t)| key(t).contains(&wanted)).collect();
                let options = if close.is_empty() { rows.iter().collect() } else { close };
                Err(ApiError::new("not_found", format!("No {table} called '{text}'."))
                    .with_options(options.into_iter().take(30).map(named).collect())
                    .into())
            }
            many => Err(ApiError::new(
                "ambiguous",
                format!("Several {table}s are called '{text}'. Use the id."),
            )
            .with_options(many.iter().map(|r| named(r)).collect())
            .into()),
        }
    }

    /// `null`, "" and "inbox" stand for no project.
    pub fn find_project(&self, text: Option<&str>) -> Result<Option<String>> {
        match text.map(str::trim) {
            None | Some("") => Ok(None),
            Some(name) => match self.find("project", name) {
                Err(_) if name.eq_ignore_ascii_case("inbox") => Ok(None),
                found => found.map(Some),
            },
        }
    }

    pub fn parse_context<'b>(
        &self,
        tags: &'b [(String, String)],
        projects: &'b [(String, String)],
    ) -> quick_add::Context<'b> {
        quick_add::Context {
            now: self.now.local,
            calendar: self.settings.calendar,
            day_first: self.settings.day_first,
            tags,
            projects,
        }
    }

    /// "2026-03-01", "2026-03-01T10:00", the same with a Jalali year, or words.
    pub fn moment(&self, text: &str) -> Result<Moment> {
        let text = text.trim();
        let (day, time) = match text.split_once(['T', ' ']) {
            Some((d, t)) => (d, Some(t)),
            None => (text, None),
        };
        let numbers: Vec<Option<u32>> = day.split('-').map(|p| p.parse().ok()).collect();
        if let [Some(y), Some(m), Some(d)] = numbers[..] {
            let calendar = if y < 1700 { Calendar::Jalali } else { Calendar::Gregorian };
            let time = match time {
                None => Some(None),
                Some(t) => ["%H:%M", "%H:%M:%S"]
                    .iter()
                    .find_map(|f| NaiveTime::parse_from_str(t.trim(), f).ok())
                    .map(Some),
            };
            if let (Some(date), Some(time)) = (calendar.date(y as i32, m, d), time) {
                return Ok(Moment { date, time });
            }
        } else if let Some(m) = quick_add::read_moment(text, &self.parse_context(&[], &[])) {
            return Ok(m);
        }
        invalid(format!(
            "Cannot read the date '{text}'. Use YYYY-MM-DD, YYYY-MM-DDTHH:MM or words such as 'tomorrow 10:00'."
        ))
    }

    pub fn day(&self, text: &str) -> Result<NaiveDate> {
        Ok(self.moment(text)?.date)
    }

    pub fn days_ago(&self, days: u64) -> NaiveDate {
        self.today - Days::new(days)
    }

    /// Runs `f` without recording its changes for undo.
    pub fn unlogged<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        let was: bool = self.one("SELECT is_on FROM capture", &[])?;
        self.run("UPDATE capture SET is_on = 0", &[])?;
        let out = f();
        self.run("UPDATE capture SET is_on = ?1", &[&was])?;
        out
    }

    pub fn runtime<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let text: Option<String> = self.maybe("SELECT value FROM runtime WHERE key = ?1", &[&key])?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }

    pub fn set_runtime(&self, key: &str, value: Option<&impl serde::Serialize>) -> Result<()> {
        match value {
            None => self.run("DELETE FROM runtime WHERE key = ?1", &[&key])?,
            Some(v) => {
                let text = serde_json::to_string(v).expect("plain data");
                self.run(
                    "INSERT INTO runtime VALUES (?1, ?2) ON CONFLICT DO UPDATE SET value = ?2",
                    &[&key, &text],
                )?
            }
        };
        Ok(())
    }
}

/// A stored instant on the local clock, summer time included.
pub fn local_at(now: Now, ms: i64) -> NaiveDateTime {
    let offset = |ms| {
        let at = chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default();
        at.with_timezone(&chrono::Local).offset().local_minus_utc() as i64
    };
    let away = TimeDelta::milliseconds(ms - now.ms) + TimeDelta::seconds(offset(ms) - offset(now.ms));
    now.local.checked_add_signed(away).unwrap_or(now.local)
}

pub fn local_text(cx: &Cx, ms: i64) -> String {
    let local = local_at(cx.now, ms);
    local.format("%Y-%m-%dT%H:%M").to_string()
}
