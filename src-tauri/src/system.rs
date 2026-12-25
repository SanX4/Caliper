//! Shortcuts that work anywhere in Windows, waking up from sleep, opening files
//! and addresses, and where this computer is in its networks.

use caliper_protocol::ApiError;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::Duration;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_APP, WM_HOTKEY,
};

/// Modifiers and virtual key of "Ctrl+Shift+X". At least one of Ctrl and Alt,
/// so that no shortcut takes a letter away from typing.
fn read_shortcut(text: &str) -> Option<(u32, u32)> {
    let mut modifiers = 0;
    let mut key = None;
    for part in text.split('+') {
        match part {
            "Ctrl" => modifiers |= MOD_CONTROL,
            "Alt" => modifiers |= MOD_ALT,
            "Shift" => modifiers |= MOD_SHIFT,
            "Space" if key.is_none() => key = Some(0x20),
            _ if key.is_some() => return None,
            _ => {
                let mut chars = part.chars();
                key = match (chars.next()?, chars.as_str()) {
                    (c @ ('A'..='Z' | '0'..='9'), "") => Some(c as u32),
                    ('F', n) => n.parse().ok().filter(|n| (1..=12).contains(n)).map(|n: u32| 0x6f + n),
                    _ => return None,
                }
            }
        }
    }
    key.filter(|_| modifiers & (MOD_CONTROL | MOD_ALT) != 0).map(|k| (modifiers, k))
}

type Wanted = Vec<Option<String>>;

/// Listens on a thread of its own, since Windows ties shortcuts to threads.
pub struct Shortcuts {
    thread: u32,
    wanted: mpsc::Sender<Wanted>,
    /// Which of the last request could not be had.
    taken: Mutex<mpsc::Receiver<Vec<usize>>>,
}

impl Shortcuts {
    pub fn listen(pressed: impl Fn(usize) + Send + 'static) -> Self {
        let (started, thread) = mpsc::channel();
        let (wanted, requests) = mpsc::channel::<Wanted>();
        let (reply, taken) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut message: MSG = std::mem::zeroed();
            // Creates the queue, so that messages can be posted to it.
            PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            let _ = started.send(GetCurrentThreadId());
            let mut count = 0;
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                match message.message {
                    WM_HOTKEY => pressed(message.wParam),
                    WM_APP => {
                        let Ok(wanted) = requests.try_recv() else { continue };
                        for i in 0..count {
                            UnregisterHotKey(std::ptr::null_mut(), i);
                        }
                        count = wanted.len() as i32;
                        let taken = wanted.iter().enumerate().filter_map(|(i, text)| {
                            let (modifiers, key) = match read_shortcut(text.as_deref()?) {
                                Some(shortcut) => shortcut,
                                None => return Some(i),
                            };
                            let modifiers = modifiers | MOD_NOREPEAT;
                            let ok = RegisterHotKey(std::ptr::null_mut(), i as i32, modifiers, key);
                            (ok == 0).then_some(i)
                        });
                        let _ = reply.send(taken.collect());
                    }
                    _ => {}
                }
            }
        });
        Shortcuts { thread: thread.recv().unwrap_or(0), wanted, taken: Mutex::new(taken) }
    }

    /// Returns the positions of those that another program has already.
    pub fn set(&self, wanted: Wanted) -> Vec<usize> {
        let taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        if self.wanted.send(wanted).is_err() {
            return vec![];
        }
        unsafe { PostThreadMessageW(self.thread, WM_APP, 0, 0) };
        taken.recv_timeout(Duration::from_secs(1)).unwrap_or_default()
    }
}

/// Calls `f` whenever the computer wakes up: waiting threads do not notice how
/// long it slept.
pub fn on_resume(f: impl Fn() + Send + Sync + 'static) {
    use windows_sys::Win32::System::Power::{
        RegisterSuspendResumeNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC};
    type Callback = Box<dyn Fn() + Send + Sync>;
    unsafe extern "system" fn called(context: *const core::ffi::c_void, kind: u32, _: *const core::ffi::c_void) -> u32 {
        if kind == PBT_APMRESUMEAUTOMATIC {
            (*context.cast::<Callback>())();
        }
        0
    }
    // Both live as long as the program.
    let callback: Callback = Box::new(f);
    let context: &'static Callback = Box::leak(Box::new(callback));
    let parameters = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
        Callback: Some(called),
        Context: std::ptr::from_ref(context).cast_mut().cast(),
    }));
    unsafe { RegisterSuspendResumeNotification(std::ptr::from_mut(parameters).cast(), DEVICE_NOTIFY_CALLBACK) };
}

/// Calls `f` whenever somebody sets the clock or the time zone. Windows only
/// tells windows, so there is one that is never shown.
pub fn on_clock_change(f: impl Fn() + Send + Sync + 'static) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, RegisterClassW, WM_TIMECHANGE, WNDCLASSW,
    };
    static CHANGED: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();
    unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if message == WM_TIMECHANGE {
            if let Some(f) = CHANGED.get() {
                f();
            }
        }
        unsafe { DefWindowProcW(window, message, w, l) }
    }
    let _ = CHANGED.set(Box::new(f));
    std::thread::spawn(|| unsafe {
        let class = crate::registry::wide(concat!(env!("CARGO_PKG_NAME"), "-clock"));
        let mut kind: WNDCLASSW = std::mem::zeroed();
        kind.lpfnWndProc = Some(answer);
        kind.lpszClassName = class.as_ptr();
        RegisterClassW(&kind);
        let none = std::ptr::null_mut();
        CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, none, none, none, std::ptr::null());
        let mut message: MSG = std::mem::zeroed();
        // Runs `answer` for what is sent to the window.
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {}
    });
}

/// Asks for a place for a CSV file. None when the user cancels.
pub fn ask_where_to_save(app: &tauri::AppHandle, name: &str) -> Option<PathBuf> {
    ask_for_file(app, Some(name), "CSV\0*.csv\0", "csv")
}

/// Asks for a backup of this app or of the original.
pub fn ask_for_backup(app: &tauri::AppHandle) -> Option<PathBuf> {
    ask_for_file(app, None, "*.json, *.db\0*.json;*.db\0", "json")
}

/// With a name, a place to save under it; without one, a file that exists.
fn ask_for_file(app: &tauri::AppHandle, save_as: Option<&str>, filter: &str, extension: &str) -> Option<PathBuf> {
    use tauri::Manager;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
        OFN_OVERWRITEPROMPT, OPENFILENAMEW,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut path = [0u16; 1024];
    for (to, from) in path.iter_mut().zip(save_as.unwrap_or_default().encode_utf16().take(200)) {
        *to = from;
    }
    let (filter, extension) = (wide(filter), wide(extension));
    let owner = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map_or(std::ptr::null_mut(), |h| h.0);
    let chosen = unsafe {
        let mut ask: OPENFILENAMEW = std::mem::zeroed();
        ask.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ask.hwndOwner = owner.cast();
        ask.lpstrFilter = filter.as_ptr();
        ask.lpstrFile = path.as_mut_ptr();
        ask.nMaxFile = path.len() as u32;
        ask.lpstrDefExt = extension.as_ptr();
        if save_as.is_some() {
            ask.Flags = OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR;
            GetSaveFileNameW(&mut ask) != 0
        } else {
            ask.Flags = OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
            GetOpenFileNameW(&mut ask) != 0
        }
    };
    let end = path.iter().position(|c| *c == 0).unwrap_or(path.len());
    chosen.then(|| PathBuf::from(String::from_utf16_lossy(&path[..end])))
}

/// Files that are only looked at, read or played. An AI may have attached any
/// other kind, which may run something, so a click only shows where it is.
/// That includes what can hold macros (the old Office files, OpenDocument) or
/// scripts (web pages, SVG).
#[rustfmt::skip]
const HARMLESS: [&str; 41] = [
    "txt", "md", "markdown", "log", "csv", "tsv", "json",
    "pdf", "docx", "xlsx", "pptx", "rtf", "epub",
    "png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif",
    "mp3", "wav", "flac", "ogg", "oga", "opus", "m4a", "aac",
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "mpg", "mpeg",
];

#[derive(Debug, PartialEq)]
enum Way {
    Open,
    ShowInFolder,
}

fn way(path: &str, folder: bool) -> Option<Way> {
    let lower = path.to_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(Way::Open);
    }
    let path = Path::new(path);
    // Only plain local paths: no other protocols, no servers.
    if !path.is_absolute() || path.to_str().is_none_or(|p| p.starts_with(r"\\") || p.starts_with("//")) {
        return None;
    }
    // Windows ignores dots and spaces at the end of a name.
    let name = lower.trim_end_matches(['.', ' ']);
    let extension = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or_default();
    // A folder called "x.{...}" stands for a part of Windows.
    let harmless = if folder { !extension.starts_with('{') } else { HARMLESS.contains(&extension) };
    // A colon further on names a hidden stream inside a file.
    Some(if harmless && !name[2..].contains(':') { Way::Open } else { Way::ShowInFolder })
}

pub fn open_path(path: &str) -> Result<(), ApiError> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let path = path.trim();
    let missing = || ApiError::new("not_found", format!("Cannot open '{path}'."));
    let folder = Path::new(path).is_dir();
    let way = way(path, folder).ok_or_else(missing)?;
    let web = path.to_lowercase().starts_with("http");
    if !web && !Path::new(path).exists() {
        return Err(missing());
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (program, arguments) = match way {
        // With a backslash at the end, never a program "a.exe" beside the folder "a".
        Way::Open if folder => (format!("{}\\", path.trim_end_matches(['\\', '/'])), None),
        Way::Open => (path.to_string(), None),
        // A quote cannot be part of a file name. Explorer wants backslashes.
        Way::ShowInFolder => ("explorer.exe".into(), Some(wide(&format!("/select,\"{}\"", path.replace('/', "\\"))))),
    };
    let arguments = arguments.as_ref().map_or(std::ptr::null(), |a| a.as_ptr());
    let done = unsafe {
        ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(&program).as_ptr(), arguments, std::ptr::null(), SW_SHOWNORMAL)
    };
    if done as usize > 32 {
        Ok(())
    } else {
        Err(missing())
    }
}

/// Where other devices can reach this computer: first in the networks that lead
/// anywhere, such as the one at home, then in ones like Tailscale, and last in
/// those that may only be between this computer and a virtual one.
pub fn addresses() -> Vec<Ipv4Addr> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    // Of u64, as what is written there has pointers in it.
    let mut room = vec![0u64; 4096];
    let mut found = Vec::new();
    unsafe {
        for _ in 0..3 {
            let mut size = (room.len() * 8) as u32;
            let first = room.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            match GetAdaptersAddresses(AF_INET as u32, flags, std::ptr::null(), first, &mut size) {
                0 => {
                    let mut adapter = first.cast_const();
                    while let Some(a) = adapter.as_ref() {
                        adapter = a.Next;
                        if a.OperStatus != IfOperStatusUp {
                            continue;
                        }
                        let mut address = a.FirstUnicastAddress;
                        while let Some(u) = address.as_ref() {
                            address = u.Next;
                            let at = &*u.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                            let ip = Ipv4Addr::from(u32::from_be(at.sin_addr.S_un.S_addr));
                            if !ip.is_loopback() && !ip.is_link_local() {
                                let rank = match (ip.is_private(), a.FirstGatewayAddress.is_null()) {
                                    (true, false) => 0,
                                    (false, _) => 1,
                                    (true, true) => 2,
                                };
                                found.push((rank, ip));
                            }
                        }
                    }
                    break;
                }
                // It says how much it needs.
                _ => room = vec![0; size as usize / 8 + 1],
            }
        }
    }
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, ip)| ip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_read() {
        assert_eq!(read_shortcut("Ctrl+Shift+X"), Some((MOD_CONTROL | MOD_SHIFT, 0x58)));
        assert_eq!(read_shortcut("Alt+F4"), Some((MOD_ALT, 0x73)));
        assert_eq!(read_shortcut("Ctrl+Alt+Space"), Some((MOD_CONTROL | MOD_ALT, 0x20)));
        for wrong in ["", "X", "Shift+X", "Ctrl", "Ctrl+", "Ctrl+X+Y", "Ctrl+F13", "Ctrl+x"] {
            assert_eq!(read_shortcut(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn attachments_do_not_run_programs() {
        assert_eq!(way("https://example.com/a.exe", false), Some(Way::Open));
        for file in ["plan.pdf", "PLAN.PDF", "a.docx", "a.txt", "a.md", "a.jpeg", "a.mp3", "a.mkv", "a.exe.txt"] {
            assert_eq!(way(&format!(r"C:\notes\{file}"), false), Some(Way::Open), "{file}");
        }
        for folder in [r"C:\", r"C:\notes", r"C:\notes\", r"C:\notes 1.2", r"C:\a.exe"] {
            assert_eq!(way(folder, true), Some(Way::Open), "{folder}");
        }
        for program in ["a.EXE", "a.bat. ", "a.pdf.lnk", "a.txt:b.exe", "a.exe:b.txt", "a.pdf::$DATA", "a", "a.", "a.unknown"] {
            assert_eq!(way(&format!(r"C:\{program}"), false), Some(Way::ShowInFolder), "{program}");
        }
        assert_eq!(way(r"C:\a.{21ec2020-3aea-1069-a2dd-08002b30309d}", true), Some(Way::ShowInFolder));
        #[rustfmt::skip]
        let kinds = [
            "exe", "com", "scr", "pif", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "ws",
            "wsc", "sct", "msi", "msp", "msc", "msix", "appx", "appinstaller", "application", "appref-ms", "hta",
            "chm", "cpl", "jar", "py", "pyw", "lnk", "url", "reg", "inf", "scf", "settingcontent-ms", "diagcab",
            "library-ms", "search-ms", "xll", "iso", "img", "vhd", "vhdx", "zip", "html", "svg",
            "doc", "docm", "dotm", "xls", "xlsm", "xlsb", "xltm", "xlam", "ppt", "pptm", "ppsm", "odt", "ods",
        ];
        for kind in kinds {
            assert_eq!(way(&format!(r"C:\a.{kind}"), false), Some(Way::ShowInFolder), "{kind}");
        }
        for other in ["file:///c:/a.exe", "ms-settings:", r"\\server\share\a.pdf", "notes.txt", "calc", ""] {
            assert_eq!(way(other, false), None, "{other}");
        }
    }

    #[test]
    fn a_computer_knows_where_it_is() {
        let found = addresses();
        assert!(found.iter().all(|ip| !ip.is_loopback() && !ip.is_unspecified()));
    }
}
