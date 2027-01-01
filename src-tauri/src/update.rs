//! New versions of the app: looks for one, brings it here, and puts it in place
//! when the user says so or when Windows starts.
//!
//! What a release has is in its signed list, see `caliper_shell::updates`. That
//! list, its signature and the file wait in a folder of the data, and all three
//! are checked again before anything is run.

use crate::signature::{holds, Sha256, RELEASE_KEY};
use crate::{setup, web, window};
use caliper_protocol::data_dir;
use caliper_protocol::product::{APP_EXE, DATA_DIR_ENV, NAME, TEST_UPDATES_ENV};
use caliper_shell::updates::{newer, Kind, Offer, LARGEST, LIST, RELEASES, SIGNATURE};
use serde::Serialize;
use serde_json::{json, Value};
use std::fs;
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const NOW: &str = env!("CARGO_PKG_VERSION");
/// In the data directory.
pub const FOLDER: &str = "update";
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// After a look that has failed.
const AGAIN: Duration = Duration::from_secs(2 * 60 * 60);
/// The list and its signature are far smaller.
const SMALL: usize = 64 << 10;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    None,
    Looking,
    Loading,
    Ready,
}

#[derive(Clone)]
struct State {
    step: Step,
    /// The one that is on its way or waits here.
    version: Option<String>,
    percent: u32,
    /// Why the last look or the last try came to nothing: `update.problem.*`.
    problem: Option<&'static str>,
}

pub struct Updates {
    folder: PathBuf,
    kind: Option<Kind>,
    /// Where the releases are, and whose signature counts.
    from: String,
    key: Vec<u8>,
    state: Mutex<State>,
    busy: AtomicBool,
    tried: Mutex<Option<Instant>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn programs() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(PathBuf::from)
}

/// How this copy came here. None: built from the source, which stays as it is.
fn kind_of(programs: &Path) -> Option<Kind> {
    let has = |file| programs.join(file).is_file();
    match (has("portable.txt"), has("unins000.exe")) {
        (true, _) => Some(Kind::Portable),
        (_, true) => Some(Kind::Setup),
        _ => None,
    }
}

fn hash_of(file: &Path) -> io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    let mut file = fs::File::open(file)?;
    let mut piece = vec![0; 64 << 10];
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hash.finish()),
            n => hash.add(&piece[..n]),
        }
    }
}

impl Updates {
    pub fn new(data_dir: &Path) -> Self {
        // The checks have releases of their own, on this computer and nowhere else.
        let test = std::env::var(TEST_UPDATES_ENV).ok().filter(|a| window::testing() && a.starts_with("http://127.0.0.1:"));
        let key = test.as_ref().and_then(|_| fs::read(data_dir.join("release-key.bin")).ok());
        Updates {
            folder: data_dir.join(FOLDER),
            kind: programs().and_then(|dir| kind_of(&dir)).filter(|_| test.is_some() || !window::testing()),
            from: test.unwrap_or_else(|| RELEASES.into()),
            key: key.unwrap_or_else(|| RELEASE_KEY.into()),
            state: Mutex::new(State { step: Step::None, version: None, percent: 0, problem: None }),
            busy: AtomicBool::new(false),
            tried: Mutex::new(None),
        }
    }

    pub fn state(&self) -> Value {
        let state = lock(&self.state);
        json!({
            "can": self.kind.is_some(), "step": state.step, "version": state.version,
            "percent": state.percent, "problem": state.problem, "releases": RELEASES,
        })
    }

    pub fn is_ready(&self) -> bool {
        lock(&self.state).step == Step::Ready
    }

    pub fn version(&self) -> Option<String> {
        lock(&self.state).version.clone()
    }

    /// Whether it is time to look without being asked. `looked_ms`: when the last
    /// look came through.
    pub fn is_due(&self, looked_ms: Option<i64>) -> bool {
        let now = now_ms();
        // Also after a clock that was ahead has been put right.
        let looked = looked_ms.is_some_and(|at| (at..at + DAY_MS).contains(&now));
        let tried = lock(&self.tried).is_some_and(|at| at.elapsed() < AGAIN);
        self.kind.is_some() && !looked && !tried
    }

    /// What an earlier look has left. Anything else in the folder goes.
    /// `failed`: a version that did not get into place.
    pub fn recall(&self, failed: Option<&str>) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        match self.kept() {
            Some((offer, _)) => {
                let problem = (failed == Some(&offer.version)).then_some("failed");
                *lock(&self.state) = State { step: Step::Ready, version: Some(offer.version), percent: 100, problem };
            }
            None => drop(fs::remove_dir_all(&self.folder)),
        }
        self.busy.store(false, Ordering::SeqCst);
    }

    /// The file that waits, if list, signature and file are as they should be.
    fn kept(&self) -> Option<(Offer, PathBuf)> {
        let list = fs::read(self.folder.join(LIST)).ok()?;
        let signature = fs::read(self.folder.join(SIGNATURE)).ok()?;
        let offer = holds(&self.key, &list, &signature).then(|| newer(std::str::from_utf8(&list).ok()?, self.kind?, NOW))??;
        let file = self.folder.join(&offer.file);
        (hash_of(&file).ok()? == offer.sha256).then_some((offer, file))
    }

    /// Looks, and brings what is new. `tell` hears of every step. True: the look
    /// came through. What already waits goes on doing so until there is a newer one.
    pub fn look(&self, tell: &dyn Fn()) -> bool {
        if self.kind.is_none() || self.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        *lock(&self.tried) = Some(Instant::now());
        let set = |step, version: Option<String>, problem| {
            *lock(&self.state) = State { step, version, percent: 0, problem };
            tell();
        };
        let waits = Some(lock(&self.state).clone()).filter(|s| s.step == Step::Ready);
        if waits.is_none() {
            set(Step::Looking, None, None);
        }
        let found = self.fetch(&|version, percent| {
            let mut state = lock(&self.state);
            let old = std::mem::replace(&mut state.percent, percent);
            let new = state.step != Step::Loading || old != percent;
            state.step = Step::Loading;
            state.version = Some(version.into());
            drop(state);
            if new {
                tell();
            }
        });
        let still = waits.filter(|s| match &found {
            Ok(version) => *version == s.version,
            Err(_) => self.kept().is_some(),
        });
        match (still, &found) {
            (Some(still), _) => *lock(&self.state) = still,
            (None, Ok(Some(version))) => set(Step::Ready, Some(version.clone()), None),
            (None, Ok(None)) => set(Step::None, None, None),
            (None, Err(problem)) => set(Step::None, None, Some(problem)),
        }
        self.busy.store(false, Ordering::SeqCst);
        found.is_ok()
    }

    fn get(&self, path: &str, take: impl FnMut(&[u8], Option<u32>) -> bool) -> Option<()> {
        web::get(&format!("{}/{path}", self.from), &format!("{NAME}/{NOW}"), take)
    }

    fn small(&self, file: &str) -> Option<Vec<u8>> {
        let mut all = vec![];
        self.get(&format!("latest/download/{file}"), |piece, _| {
            all.extend_from_slice(piece);
            all.len() <= SMALL
        })?;
        Some(all)
    }

    fn fetch(&self, on_the_way: &dyn Fn(&str, u32)) -> Result<Option<String>, &'static str> {
        let list = self.small(LIST).ok_or("away")?;
        let text = std::str::from_utf8(&list).map_err(|_| "broken")?;
        let Some(offer) = self.kind.and_then(|kind| newer(text, kind, NOW)) else {
            let _ = fs::remove_dir_all(&self.folder);
            return Ok(None);
        };
        let signature = self.small(SIGNATURE).ok_or("unsigned")?;
        if !holds(&self.key, &list, &signature) {
            return Err("unsigned");
        }
        if self.kept().is_some_and(|(kept, _)| kept == offer) {
            return Ok(Some(offer.version));
        }
        let _ = fs::remove_dir_all(&self.folder);
        fs::create_dir_all(&self.folder).map_err(|_| "write")?;
        on_the_way(&offer.version, 0);
        let file = self.folder.join(&offer.file);
        let mut out = fs::File::create(&file).map_err(|_| "write")?;
        let (mut hash, mut length, mut written) = (Sha256::new(), 0u64, true);
        let came = self.get(&offer.path(), |piece, size| {
            hash.add(piece);
            length += piece.len() as u64;
            written = out.write_all(piece).is_ok();
            if let Some(size) = size {
                on_the_way(&offer.version, (length * 100 / u64::from(size.max(1))).min(100) as u32);
            }
            written && length <= LARGEST
        });
        let done = match came {
            _ if !written => Err("write"),
            None => Err("away"),
            Some(()) if hash.finish() != offer.sha256 => Err("broken"),
            Some(()) => out.sync_all().map_err(|_| "write"),
        };
        drop(out);
        // The list comes last: without it, the file counts for nothing.
        done.and_then(|()| fs::write(self.folder.join(SIGNATURE), &signature).map_err(|_| "write"))
            .and_then(|()| fs::write(self.folder.join(LIST), &list).map_err(|_| "write"))
            .inspect_err(|_| drop(fs::remove_dir_all(&self.folder)))?;
        Ok(Some(offer.version))
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// A second run of this program does the rest, for this one has to end.
/// `hidden`: the window stays away afterwards as well.
pub fn hand_over(data_dir: &Path, hidden: bool) -> io::Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("--update").arg("--data-dir").arg(data_dir).args(hidden.then_some("--hidden"));
    let helper = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // So that the new window comes to the front, as this one was.
    window::allow_foreground(Some(helper.id()));
    Ok(())
}

/// What that second run does: puts the new version in place and starts it. When
/// that fails the old one is started again.
pub fn install(data: &Path, hidden: bool) -> bool {
    let updates = Updates::new(data);
    let Some(programs) = programs() else { return false };
    let done = match updates.kept() {
        Some((_, file)) if updates.kind == Some(Kind::Portable) => unpack(&file, &updates.folder.join("new"), &programs, data),
        Some((_, file)) => run_setup(&file, &programs, data),
        None => return false,
    };
    if let Err(e) = &done {
        eprintln!("not updated: {e}");
    }
    let mut app = Command::new(programs.join(APP_EXE));
    if data != data_dir(None) {
        app.arg("--data-dir").arg(data);
    }
    if let Ok(app) = app.args(hidden.then_some("--hidden")).spawn() {
        window::allow_foreground(Some(app.id()));
    }
    done.is_ok()
}

/// It closes the app itself, and puts everything back if it cannot go on.
fn run_setup(file: &Path, programs: &Path, data: &Path) -> io::Result<()> {
    let mut folder = std::ffi::OsString::from("/DIR=");
    folder.push(programs);
    let status = Command::new(file)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
        .arg(folder)
        .env(DATA_DIR_ENV, data)
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("setup: {status}")));
    }
    Ok(())
}

fn unpack(file: &Path, new: &Path, programs: &Path, data: &Path) -> io::Result<()> {
    let _ = fs::remove_dir_all(new);
    fs::create_dir_all(new)?;
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
    // By its place next to the folder: tar only understands the letters of the
    // language Windows is set to.
    let status = Command::new(windows.join(r"System32\tar.exe"))
        .arg("-xf")
        .arg(Path::new("..").join(file.file_name().unwrap_or_default()))
        .current_dir(new)
        .creation_flags(CREATE_NO_WINDOW)
        .status()?;
    // All of it is in one folder.
    let from = fs::read_dir(new)?.flatten().map(|e| e.path()).find(|p| p.join(APP_EXE).is_file());
    let from = from.filter(|_| status.success()).ok_or_else(|| io::Error::other("the archive cannot be read"))?;
    replace(&from, programs, || match setup::quit(data) {
        true => Ok(()),
        false => Err(io::Error::other("the app is still running")),
    })?;
    // An AI may have opened the old one again meanwhile.
    setup::quit(data);
    Ok(())
}

/// Puts the files of one folder in the place of those in another: all of them, or
/// none. A program that runs can be renamed; `setup::remove_leftovers` takes it
/// away later. `before`: the last thing before the first file is touched.
fn replace(from: &Path, to: &Path, before: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let names: Vec<String> = fs::read_dir(from)?
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        // It marks the folder, and is there already.
        .filter(|name| name != "portable.txt")
        .collect();
    let stamp = now_ms();
    let place = |name: &str| to.join(name);
    let aside = |name: &str| to.join(format!("{name}.old{stamp}"));
    let beside = |name: &str| to.join(format!("{name}.new"));
    // Beside the old ones first, so that a full disk shows now.
    let mut done = names.iter().try_for_each(|n| fs::copy(from.join(n), beside(n)).map(|_| ())).and_then(|()| before());
    let mut moved = vec![];
    if done.is_ok() {
        done = names.iter().try_for_each(|name| {
            if place(name).exists() {
                fs::rename(place(name), aside(name))?;
            }
            moved.push(name);
            fs::rename(beside(name), place(name))
        });
    }
    if done.is_err() {
        for name in moved {
            if aside(name).exists() {
                let _ = fs::remove_file(place(name));
                let _ = fs::rename(aside(name), place(name));
            }
        }
    }
    for name in &names {
        let _ = fs::remove_file(beside(name));
        let _ = fs::remove_file(aside(name));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("caliper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (folder, text) in [("new", "new"), ("old", "old")] {
            fs::create_dir_all(dir.join(folder)).unwrap();
            for file in ["a.exe", "b.exe", "portable.txt"] {
                fs::write(dir.join(folder).join(file), text).unwrap();
            }
        }
        (dir.join("new"), dir.join("old"))
    }

    fn contents(dir: &Path) -> Vec<(String, String)> {
        let mut all: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| (e.file_name().into_string().unwrap(), fs::read_to_string(e.path()).unwrap_or_default()))
            .collect();
        all.sort();
        all
    }

    fn list(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn the_files_of_a_portable_copy_change_places() {
        let (from, to) = folders("swap");
        fs::write(from.join("c.txt"), "added").unwrap();
        fs::write(to.join("mine.txt"), "mine").unwrap();
        replace(&from, &to, || Ok(())).unwrap();
        let after = [("a.exe", "new"), ("b.exe", "new"), ("c.txt", "added"), ("mine.txt", "mine"), ("portable.txt", "old")];
        assert_eq!(contents(&to), list(&after));
    }

    #[test]
    fn all_of_them_or_none() {
        let before = [("a.exe", "old"), ("b.exe", "old"), ("portable.txt", "old")];
        let (from, to) = folders("refused");
        assert!(replace(&from, &to, || Err(io::ErrorKind::Other.into())).is_err());
        assert_eq!(contents(&to), list(&before));

        // One that nobody may rename: open, and shared with no one.
        use std::os::windows::fs::OpenOptionsExt;
        for stuck in ["a.exe", "b.exe"] {
            let held = fs::OpenOptions::new().read(true).share_mode(0).open(to.join(stuck)).unwrap();
            assert!(replace(&from, &to, || Ok(())).is_err());
            drop(held);
            assert_eq!(contents(&to), list(&before), "{stuck}");
        }
    }

    #[test]
    fn a_copy_knows_how_it_came() {
        let (_, to) = folders("kind");
        assert_eq!(kind_of(&to), Some(Kind::Portable));
        fs::remove_file(to.join("portable.txt")).unwrap();
        assert_eq!(kind_of(&to), None);
        fs::write(to.join("unins000.exe"), "").unwrap();
        assert_eq!(kind_of(&to), Some(Kind::Setup));
    }
}
