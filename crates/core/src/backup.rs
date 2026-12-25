//! Copies of the database in a folder next to it: one a day while there is
//! something new, and one before anything that replaces a lot at once.

use crate::cx::{invalid, Result};
use caliper_protocol::product::ID;
use caliper_protocol::ApiError;
use chrono::{Datelike, NaiveDateTime};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FOLDER: &str = "backups";
const STAMP: &str = "%Y%m%d-%H%M%S";
/// Every day for a week, then one a week, then one a month.
const DAYS: usize = 7;
const WEEKS: usize = 5;
const MONTHS: usize = 12;
/// Of each other kind that is made automatically.
const OTHERS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Daily,
    /// Asked for by the user. Never removed.
    Manual,
    Restore,
    Import,
    Update,
    /// Before the first exchange with another device.
    Connect,
}

const KINDS: [(Kind, &str); 6] = [
    (Kind::Daily, "daily"),
    (Kind::Manual, "manual"),
    (Kind::Restore, "before-restore"),
    (Kind::Import, "before-import"),
    (Kind::Update, "before-update"),
    (Kind::Connect, "before-connect"),
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Backup {
    /// The file's name, which also identifies it.
    pub name: String,
    pub at: NaiveDateTime,
    pub kind: Kind,
    pub size: u64,
}

fn file_name(at: NaiveDateTime, kind: Kind) -> String {
    let word = KINDS.iter().find(|(k, _)| *k == kind).map_or("", |(_, word)| word);
    format!("{ID}-{}-{word}.db", at.format(STAMP))
}

fn read_name(name: &str) -> Option<(NaiveDateTime, Kind)> {
    let rest = name.strip_prefix(ID)?.strip_prefix('-')?.strip_suffix(".db")?;
    let (stamp, word) = rest.split_at_checked(15)?;
    let word = word.strip_prefix('-')?;
    let kind = KINDS.iter().find(|(_, w)| *w == word)?.0;
    Some((NaiveDateTime::parse_from_str(stamp, STAMP).ok()?, kind))
}

/// Newest first. Other files in the folder are left alone.
pub fn list(dir: &Path) -> Vec<(PathBuf, Backup)> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (at, kind) = read_name(&name)?;
            let size = e.metadata().ok()?.len();
            Some((e.path(), Backup { name, at, kind, size }))
        })
        .collect();
    all.sort_by_key(|(_, b)| std::cmp::Reverse(b.at));
    all
}

fn failed(e: impl std::fmt::Display) -> ApiError {
    ApiError::new("backup", format!("The backup failed: {e}"))
}

/// Writes a complete, compact copy.
pub fn write(db: &Connection, dir: &Path, at: NaiveDateTime, kind: Kind) -> Result<Backup> {
    std::fs::create_dir_all(dir).map_err(failed)?;
    let name = file_name(at, kind);
    // Under another name until it is whole.
    let part = dir.join(format!("{name}.part"));
    let _ = std::fs::remove_file(&part);
    db.execute("VACUUM INTO ?1", [part.to_string_lossy()])?;
    let file = dir.join(&name);
    std::fs::rename(&part, &file).map_err(failed)?;
    let size = file.metadata().map_or(0, |m| m.len());
    for old in surplus(&list(dir)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(Backup { name, at, kind, size })
}

fn surplus(all: &[(PathBuf, Backup)]) -> Vec<&Path> {
    let (mut weeks, mut months) = (HashSet::new(), HashSet::new());
    let mut out = Vec::new();
    for (kind, _) in KINDS.iter().filter(|(k, _)| *k != Kind::Manual) {
        for (i, (path, b)) in all.iter().filter(|(_, b)| b.kind == *kind).enumerate() {
            let keep = if b.kind != Kind::Daily {
                i < OTHERS
            } else {
                let week = (b.at.iso_week().year(), b.at.iso_week().week());
                let month = (b.at.year(), b.at.month());
                let new_week = weeks.len() < WEEKS && weeks.insert(week);
                let new_month = months.len() < MONTHS && months.insert(month);
                i < DAYS || new_week || new_month
            };
            if !keep {
                out.push(path.as_path());
            }
        }
    }
    out
}

/// Opens a copy to read from, after making sure that it is one and is whole.
pub fn open(file: &Path) -> Result<Connection> {
    let not_ours = |_| ApiError::new("invalid", "This file is not a backup, or it is damaged.");
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(not_ours)?;
    let check: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).map_err(not_ours)?;
    db.prepare("SELECT id, title, due_day FROM task").map_err(not_ours)?;
    db.prepare("SELECT id, method FROM change_set").map_err(not_ours)?;
    if check != "ok" {
        return invalid("This backup is damaged.");
    }
    let version = crate::db::version(&db)?;
    if version == 0 || version > crate::db::NEWEST {
        return invalid("This backup is from a newer version of the app. Update the app first.");
    }
    Ok(db)
}

/// Replaces everything in `to`, in one step that either happens or does not.
pub fn copy(from: &Connection, to: &mut Connection) -> Result<()> {
    let copy = rusqlite::backup::Backup::new(from, to)?;
    copy.run_to_completion(1000, Duration::from_millis(5), None)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: i64) -> NaiveDateTime {
        chrono::DateTime::from_timestamp(1_750_000_000 + day * 86_400, 0).unwrap().naive_utc()
    }

    #[test]
    fn names_are_read_back() {
        for (kind, _) in KINDS {
            assert_eq!(read_name(&file_name(at(3), kind)), Some((at(3), kind)));
        }
        for other in ["notes.db", "x-20260101-000000-daily.db", ".db", "\u{6f1}.db"] {
            assert_eq!(read_name(other), None);
        }
    }

    #[test]
    fn old_ones_thin_out() {
        let backup = |day, kind| {
            let name = file_name(at(day), kind);
            (PathBuf::from(&name), Backup { name, at: at(day), kind, size: 0 })
        };
        // A copy a day for two years, thinned out every day as it would be.
        let mut kept: Vec<(PathBuf, Backup)> = vec![];
        for day in 0..730 {
            kept.insert(0, backup(day, Kind::Daily));
            let gone: Vec<_> = surplus(&kept).into_iter().map(PathBuf::from).collect();
            kept.retain(|(p, _)| !gone.contains(p));
        }
        let ages: Vec<i64> = kept.iter().map(|(_, b)| (at(729) - b.at).num_days()).collect();
        assert_eq!(ages[..7], [0, 1, 2, 3, 4, 5, 6]);
        assert!((15..=24).contains(&ages.len()), "{ages:?}");
        assert!(ages.iter().any(|a| (21..=35).contains(a)) && ages.last().is_some_and(|a| *a > 300), "{ages:?}");

        let manual: Vec<_> = (0..40).rev().map(|d| backup(d, Kind::Manual)).collect();
        assert!(surplus(&manual).is_empty());
        let imports: Vec<_> = (0..40).rev().map(|d| backup(d, Kind::Import)).collect();
        assert_eq!(surplus(&imports).len(), 35);
    }
}
