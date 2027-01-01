//! What the installer asks of the programs, and starting with Windows.

use crate::{notify, registry, update, window};
use caliper_protocol::pipe::Client;
use caliper_protocol::product::{CLI, DATABASE, ID, NAME};
use caliper_protocol::Actor;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};

const PATIENCE: Duration = Duration::from_secs(10);

fn run_key() -> String {
    // Tests must not change what starts with somebody's Windows.
    if window::testing() {
        return format!("Software\\{ID}-test");
    }
    r"Software\Microsoft\Windows\CurrentVersion\Run".into()
}

fn command() -> String {
    format!("\"{}\" --hidden", std::env::current_exe().unwrap_or_default().display())
}

pub fn starts_with_windows() -> bool {
    registry::get(&run_key(), NAME).is_some_and(|c| c.eq_ignore_ascii_case(&command()))
}

pub fn start_with_windows(on: bool) -> bool {
    if on {
        return registry::set(&run_key(), NAME, &command());
    }
    registry::remove(&run_key(), NAME);
    if window::testing() {
        registry::remove_key(&run_key());
    }
    true
}

struct Process(HANDLE);

impl Process {
    fn open(pid: u32, rights: u32) -> Option<Self> {
        let handle = unsafe { OpenProcess(rights, 0, pid) };
        (!handle.is_null()).then_some(Process(handle))
    }
    fn ends_within(&self, time: Duration) -> bool {
        unsafe { WaitForSingleObject(self.0, time.as_millis() as u32) == WAIT_OBJECT_0 }
    }
    fn path(&self) -> Option<PathBuf> {
        let mut text = [0u16; 1024];
        let mut length = text.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, text.as_mut_ptr(), &mut length) };
        (ok != 0).then(|| PathBuf::from(String::from_utf16_lossy(&text[..length as usize])))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// Asks the running app to leave. False: it is still there.
pub fn quit(data_dir: &Path) -> bool {
    let Ok(mut client) = Client::connect(data_dir, Actor::user()) else { return true };
    let running = client.server_pid().and_then(|pid| Process::open(pid, PROCESS_SYNCHRONIZE));
    matches!(client.call("quit", json!({}), None), Ok(Ok(_)))
        && running.is_none_or(|p| p.ends_within(PATIENCE))
}

/// Programs of this folder that AI apps keep running. Their file may have been
/// moved aside by an update, so only the start of the name counts.
fn stop_clients() {
    use windows_sys::Win32::System::ProcessStatus::EnumProcesses;
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) else { return };
    let mut pids = [0u32; 8192];
    let mut size = 0;
    unsafe { EnumProcesses(pids.as_mut_ptr(), size_of_val(&pids) as u32, &mut size) };
    for pid in &pids[..size as usize / 4] {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE;
        let Some(process) = Process::open(*pid, rights) else { continue };
        let ours = process.path().is_some_and(|p| {
            p.parent().is_some_and(|d| d.as_os_str().eq_ignore_ascii_case(&dir)) && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(CLI))
        });
        if ours {
            unsafe { TerminateProcess(process.0, 0) };
            process.ends_within(PATIENCE);
        }
    }
}

/// Takes away what the app has left outside its folder. The data stays unless
/// the user wants it gone.
pub fn uninstall(data_dir: &Path, with_data: bool) -> bool {
    if !quit(data_dir) {
        return false;
    }
    stop_clients();
    if starts_with_windows() {
        start_with_windows(false);
    }
    if !window::testing() {
        notify::unregister();
    }
    if with_data {
        remove_data(data_dir);
    }
    true
}

/// Only what the app itself has put there: the folder can be any.
fn remove_data(dir: &Path) {
    for extra in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.join(format!("{DATABASE}{extra}")));
    }
    for file in ["icon.png", "worklog.csv", "notified.jsonl"] {
        let _ = std::fs::remove_file(dir.join(file));
    }
    // The browser processes end a moment after the app and hold their files.
    let webview = dir.join("webview");
    for _ in 0..50 {
        if std::fs::remove_dir_all(&webview).is_ok() || !webview.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_dir_all(dir.join(update::FOLDER));
    for (file, _) in caliper_core::backup::list(&dir.join(caliper_core::backup::FOLDER)) {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_dir(dir.join(caliper_core::backup::FOLDER));
    // Goes only when it is empty.
    let _ = std::fs::remove_dir(dir);
}

/// Programs that an update had to move aside because they were running.
pub fn remove_leftovers() {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) else { return };
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(ID) && name.contains(".exe.old") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
