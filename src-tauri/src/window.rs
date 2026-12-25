//! Main window lifecycle.
//!
//! Closing hides the window and keeps its WebView warm for a short while, so
//! reopening is instant. After that the WebView is destroyed and only this
//! process stays, in the tray.

use caliper_protocol::product;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const LABEL: &str = "main";
const WARM: Duration = Duration::from_secs(60);
/// The first three are wry's own default, which this replaces. Without
/// Graphite, the browser's newer drawing engine, the graphics card does the
/// same work with 25 MB less. The app uses no network, so that needs no process
/// of its own, which saves 7 MB. Measured on 2026-12-24, see docs/DECISIONS.md.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,SkiaGraphite \
    --enable-features=NetworkServiceInProcess2";

pub struct Lifecycle {
    webview_dir: PathBuf,
    /// Bumped on every open and close, so a stale warm timer knows to give up.
    generation: AtomicU64,
    /// How the present WebView was started; it cannot change its mind later.
    low_memory: AtomicBool,
}

impl Lifecycle {
    pub fn new(webview_dir: PathBuf) -> Self {
        Lifecycle { webview_dir, generation: AtomicU64::new(0), low_memory: AtomicBool::new(false) }
    }
}

fn warm_time() -> Duration {
    // Lets the measurement script reach the tray state without a minute's wait.
    std::env::var(product::WARM_SECS_ENV)
        .ok()
        .and_then(|s| s.parse().ok())
        .map_or(WARM, Duration::from_secs)
}

/// Shows the window, creating it if needed. Safe to call from any thread.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    // Creating a WebView from an event handler on the main thread deadlocks on
    // Windows, so always go through another thread.
    std::thread::spawn(move || {
        app.state::<Lifecycle>().generation.fetch_add(1, Ordering::SeqCst);
        if let Some(window) = app.get_webview_window(LABEL) {
            reveal(&window);
        } else if let Err(e) = create(&app) {
            eprintln!("cannot open window: {e}");
        }
    });
}

/// The shortcut: brings the window up, or puts it away when it is in use.
pub fn toggle(app: &AppHandle) {
    match app.get_webview_window(LABEL) {
        Some(window) if window.is_focused().unwrap_or(false) => {
            let _ = window.close();
        }
        _ => open(app),
    }
}

fn wants_low_memory(app: &AppHandle) -> bool {
    app.state::<std::sync::Arc<crate::service::Service>>().low_memory()
}

fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let lifecycle = app.state::<Lifecycle>();
    let dir = lifecycle.webview_dir.clone();
    let low_memory = wants_low_memory(app);
    lifecycle.low_memory.store(low_memory, Ordering::SeqCst);
    // Stays hidden until the UI has painted, see `ui_ready`.
    let mut window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title(product::NAME)
        .inner_size(1100.0, 720.0)
        .min_inner_size(420.0, 480.0)
        .visible(false)
        .data_directory(dir);
    if testing() {
        window = window.focused(false).focusable(false);
    }
    window = window.additional_browser_args(&format!("{BROWSER}{}", if low_memory { " --disable-gpu" } else { "" }));
    let window = window.build()?;
    set_icons(&window);
    put_back(&window);
    if testing() {
        step_aside(&window)?;
    }
    Ok(window)
}

/// Where the window was the last time, in pixels of the screen.
const PLACE: &str = "window";

fn remember_place(window: &tauri::Window) {
    let service = window.app_handle().state::<std::sync::Arc<crate::service::Service>>();
    if window.is_minimized().unwrap_or(true) || !window.is_visible().unwrap_or(false) {
        return;
    }
    let large = window.is_maximized().unwrap_or(false);
    // Large, it still knows how it was before.
    let mut place = service.recall(PLACE).filter(|_| large).unwrap_or_else(|| json!({}));
    if !large {
        let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) else { return };
        place = json!({ "x": at.x, "y": at.y, "width": size.width, "height": size.height });
    }
    place["large"] = json!(large);
    if service.recall(PLACE).as_ref() != Some(&place) {
        service.remember(PLACE, &place);
    }
}

/// To the same place in the same size, as long as a monitor is still there.
fn put_back(window: &WebviewWindow) {
    let service = window.state::<std::sync::Arc<crate::service::Service>>();
    let Some(place) = service.recall(PLACE) else { return };
    let number = |key: &str| place[key].as_i64().and_then(|n| i32::try_from(n).ok());
    if let (Some(x), Some(y), Some(width), Some(height)) = (number("x"), number("y"), number("width"), number("height")) {
        // The middle of the title bar, by which it can be moved.
        let grip = (x + width / 2, y + 16);
        let seen = window.available_monitors().is_ok_and(|all| {
            all.iter().any(|m| {
                let (at, size) = (m.work_area().position, m.work_area().size);
                (at.x..at.x + size.width as i32).contains(&grip.0) && (at.y..at.y + size.height as i32).contains(&grip.1)
            })
        });
        if seen && width > 0 && height > 0 {
            let _ = window.set_position(PhysicalPosition::new(x, y));
            let _ = window.set_size(PhysicalSize::new(width as u32, height as u32));
        }
    }
    if place["large"] == true && !testing() {
        let _ = window.maximize();
    }
}

/// The icon of the program in the two sizes Windows shows for a window. Tauri
/// would have the largest one scaled down, but the small ones have a drawing of
/// their own.
fn set_icons(window: &WebviewWindow) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON,
        SM_CXSMICON, WM_SETICON,
    };
    /// By size. Windows does not take them back by itself.
    static LOADED: Mutex<BTreeMap<i32, isize>> = Mutex::new(BTreeMap::new());
    let Ok(hwnd) = window.hwnd() else { return };
    for (which, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
        unsafe {
            let size = GetSystemMetricsForDpi(metric, GetDpiForWindow(hwnd.0 as _));
            // The number the build gives the icon.
            let load = || LoadImageW(GetModuleHandleW(null()), IDI_APPLICATION, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            let icon = {
                let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
                *loaded.entry(size).or_insert_with(|| load() as isize)
            };
            if icon != 0 {
                SendMessageW(hwnd.0 as _, WM_SETICON, which as usize, icon);
            }
        }
    }
}

/// Set by the test scripts, so that they do not get in the way of whoever is
/// using the computer.
pub fn testing() -> bool {
    std::env::var_os(product::TEST_WINDOW_ENV).is_some()
}

/// The corner of a monitor that is not the main one, if there is one.
pub fn other_monitor(app: &AppHandle) -> Option<(i32, i32)> {
    let main = app.primary_monitor().ok()?.map(|m| *m.position());
    let monitors = app.available_monitors().ok()?;
    let other = monitors.iter().find(|m| Some(*m.position()) != main)?.work_area().position;
    Some((other.x, other.y))
}

/// Whether somebody can see the main window.
pub fn in_sight(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

/// To another monitor, if there is one.
fn step_aside(window: &WebviewWindow) -> tauri::Result<()> {
    if let Some((x, y)) = other_monitor(window.app_handle()) {
        window.set_position(PhysicalPosition::new(x + 40, y + 40))?;
    }
    Ok(())
}

pub fn reveal(window: &WebviewWindow) {
    show(window);
    crate::widget::update(window.app_handle());
}

fn show(window: &WebviewWindow) {
    if testing() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
        if let Ok(hwnd) = window.hwnd() {
            unsafe { ShowWindow(hwnd.0 as _, SW_SHOWNOACTIVATE) };
        }
        return;
    }
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn on_event(window: &tauri::Window, event: &WindowEvent) {
    // Also comes when it is minimized or brought back.
    if let WindowEvent::Resized(_) = event {
        crate::widget::update(window.app_handle());
    }
    // Before it can be quit from the tray, the focus goes there.
    if let (WindowEvent::Focused(false), LABEL) = (event, window.label()) {
        remember_place(window);
    }
    if let WindowEvent::ScaleFactorChanged { .. } = event {
        if let Some(window) = window.app_handle().get_webview_window(LABEL) {
            set_icons(&window);
        }
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        if window.label() != LABEL {
            return;
        }
        api.prevent_close();
        remember_place(window);
        let _ = window.hide();
        let app = window.app_handle().clone();
        crate::widget::update(&app);
        let generation = app.state::<Lifecycle>().generation.fetch_add(1, Ordering::SeqCst) + 1;
        // A WebView started the other way is not worth keeping.
        let stale = app.state::<Lifecycle>().low_memory.load(Ordering::SeqCst)
            != wants_low_memory(&app);
        std::thread::spawn(move || {
            std::thread::sleep(if stale { Duration::ZERO } else { warm_time() });
            if app.state::<Lifecycle>().generation.load(Ordering::SeqCst) == generation {
                if let Some(window) = app.get_webview_window(LABEL) {
                    let _ = window.destroy();
                }
            }
        });
    }
}

/// Passes our right to take the foreground on to the running instance.
pub fn allow_foreground(pid: Option<u32>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    if let Some(pid) = pid {
        unsafe { AllowSetForegroundWindow(pid) };
    }
}

fn colorref(css: &str) -> Option<u32> {
    let rgb = u32::from_str_radix(css.strip_prefix('#')?, 16).ok().filter(|_| css.len() == 7)?;
    Some(rgb >> 16 | rgb & 0xff00 | (rgb & 0xff) << 16)
}

/// Gives the native title bar the colors of the theme. The colors come from
/// the UI, so that they are defined in one place only.
#[tauri::command]
pub fn paint_caption(window: WebviewWindow, background: &str, text: &str, dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    let (Ok(hwnd), Some(back), Some(front)) =
        (window.hwnd(), colorref(background), colorref(text))
    else {
        return;
    };
    for (attribute, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32),
        (DWMWA_CAPTION_COLOR, back),
        (DWMWA_BORDER_COLOR, back),
        (DWMWA_TEXT_COLOR, front),
    ] {
        unsafe {
            DwmSetWindowAttribute(hwnd.0 as _, attribute as u32, (&raw const value).cast(), 4);
        }
    }
}
