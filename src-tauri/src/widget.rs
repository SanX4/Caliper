//! A small window that stays on top and shows the task at hand while the main
//! window is out of sight.
//!
//! Drawn by hand instead of with a second WebView, which would take a hundred
//! megabytes to show two lines of text. It never takes the focus. Everything
//! it does can also be done from the app, the tray and the keyboard.

use crate::registry::{self, wide};
use crate::service::Service;
use crate::window;
use caliper_protocol::product::{ID, NAME};
use caliper_protocol::Actor;
use caliper_shell::glance::Glance;
use serde_json::json;
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use tauri::{AppHandle, Manager};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW, GetTextFaceW, InvalidateRect, MonitorFromPoint, SelectObject,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_RIGHT, DT_RTLREADING, DT_SINGLELINE, DT_VCENTER, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WIDTH: i32 = 300;
const HEIGHT: i32 = 60;
const BUTTON: i32 = 48;
/// How far the pointer may slip in a click.
const SLIP: i32 = 4;
const MINUTE: u32 = 60_000;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// What it shows, put together by the service.
#[derive(Clone, PartialEq)]
pub struct View {
    pub glance: Glance,
    pub rtl: bool,
    pub dark: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Check,
    Text,
    Play,
}

struct State {
    view: View,
    hover: Option<Part>,
    /// Where the button went down, and where the window was then.
    down: Option<(POINT, RECT)>,
    moved: bool,
}

thread_local! {
    /// Belongs to the main thread, like the window.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static WINDOW: RefCell<HWND> = const { RefCell::new(null_mut()) };
}
static APP: OnceLock<AppHandle> = OnceLock::new();

/// The colors of the app, out of its style sheet.
mod color {
    use std::sync::LazyLock;

    const TOKENS: &str = include_str!("../../ui/src/styles/tokens.css");
    static SPLIT: LazyLock<(&str, &str)> =
        LazyLock::new(|| TOKENS.split_once("[data-theme='dark']").unwrap_or((TOKENS, "")));

    fn read(value: &str, over: [u8; 3]) -> Option<[u8; 3]> {
        if let Some(hex) = value.strip_prefix('#') {
            let n = u32::from_str_radix(hex, 16).ok()?;
            return Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]);
        }
        let (rgb, alpha) = value.strip_prefix("rgb(")?.strip_suffix(')')?.split_once('/')?;
        let alpha: f32 = alpha.trim().parse().ok()?;
        let rgb: Vec<u8> = rgb.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        let [r, g, b] = rgb[..] else { return None };
        let mix = |a: u8, b: u8| (a as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
        Some([mix(r, over[0]), mix(g, over[1]), mix(b, over[2])])
    }

    /// As Windows wants it, already mixed with what is behind it.
    pub fn get(name: &str, dark: bool, over: Option<u32>) -> u32 {
        let over = over.map_or([0; 3], |c| [c as u8, (c >> 8) as u8, (c >> 16) as u8]);
        let find = |css: &str| {
            let start = css.find(&format!("--{name}: "))? + name.len() + 4;
            read(css[start..].split(';').next()?.trim(), over)
        };
        let [r, g, b] = dark.then(|| find(SPLIT.1)).flatten().or_else(|| find(SPLIT.0)).unwrap_or([128; 3]);
        r as u32 | (g as u32) << 8 | (b as u32) << 16
    }

    #[test]
    fn colors_come_from_the_style_sheet() {
        assert_eq!(get("card", false, None), 0xffffff);
        assert_eq!(get("card", true, None), 0x242424);
        assert_eq!(get("running", true, None), 0x8140ff, "only defined once");
        assert_eq!(get("hover", true, Some(0)), 0x0f0f0f);
        for name in ["card", "text", "text-2", "line", "hover", "running", "brand"] {
            assert_ne!(get(name, true, Some(0)), 0x808080, "{name}");
        }
    }
}

pub fn windows_is_dark() -> bool {
    registry::number(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0)
}

/// Brings it in line with the settings, the task and the main window. Safe to
/// call from any thread.
pub fn update(app: &AppHandle) {
    let app = app.clone();
    // Not on the caller's thread, which may be the main one or hold the store.
    std::thread::spawn(move || {
        // One at a time, so that the newest state is also shown last.
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(service) = app.try_state::<Arc<Service>>().map(|s| s.inner().clone()) else { return };
        let view = service.widget_view().filter(|_| !window::in_sight(&app));
        let place = service.recall("widget");
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || show(&handle, view, place));
    });
}

fn hwnd() -> HWND {
    WINDOW.with(|w| *w.borrow())
}

fn show(app: &AppHandle, view: Option<View>, place: Option<serde_json::Value>) {
    let window = hwnd();
    let Some(view) = view else {
        if !window.is_null() {
            unsafe { DestroyWindow(window) };
        }
        return;
    };
    let _ = APP.set(app.clone());
    let same = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.view == view));
    if window.is_null() {
        STATE.with(|s| *s.borrow_mut() = Some(State { view, hover: None, down: None, moved: false }));
        let at = place.and_then(|p| Some((p["x"].as_i64()? as i32, p["y"].as_i64()? as i32)));
        create(at);
    } else if !same {
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.view = view;
            }
        });
        dress(window);
        unsafe { InvalidateRect(window, null(), 0) };
    }
}

/// The part of the screen for windows, at a point.
fn work_area(at: POINT) -> RECT {
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut info);
        info.rcWork
    }
}

fn create(at: Option<(i32, i32)>) {
    let class = wide(&format!("{ID}-widget"));
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut kind: WNDCLASSW = std::mem::zeroed();
        kind.lpfnWndProc = Some(answer);
        kind.hInstance = instance;
        kind.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        kind.lpszClassName = class.as_ptr();
        // Fails when it is registered already, which is fine.
        RegisterClassW(&kind);
        // Created where it goes, so that it gets that monitor's scale.
        let (x, y) = at.unwrap_or_else(|| {
            let start = if window::testing() { APP.get().and_then(window::other_monitor).unwrap_or((0, 0)) } else { (0, 0) };
            let area = work_area(POINT { x: start.0, y: start.1 });
            (area.right - 1, area.bottom - 1)
        });
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide(NAME).as_ptr(),
            WS_POPUP,
            x,
            y,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return;
        }
        WINDOW.with(|w| *w.borrow_mut() = window);
        dress(window);
        let scale = |n: i32| n * GetDpiForWindow(window) as i32 / 96;
        let (width, height) = (scale(WIDTH), scale(HEIGHT));
        // Back into sight if that monitor is gone or has changed.
        let area = work_area(POINT { x, y });
        let gap = if at.is_none() { scale(16) } else { 0 };
        let x = x.min(area.right - width - gap).max(area.left);
        let y = y.min(area.bottom - height - gap).max(area.top);
        SetWindowPos(window, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        SetTimer(window, 1, MINUTE, None);
    }
}

/// Corners and border.
fn dress(window: HWND) {
    let dark = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.view.dark));
    let card = color::get("card", dark, None);
    let border = color::get("line", dark, Some(card));
    for (attribute, value) in [(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32), (DWMWA_BORDER_COLOR, border)] {
        unsafe { DwmSetWindowAttribute(window, attribute as u32, (&raw const value).cast(), 4) };
    }
}

fn size(window: HWND) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(window, &mut r) };
    (r.right, r.bottom)
}

fn part_at(window: HWND, x: i32) -> Part {
    let rtl = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.view.rtl));
    let (width, _) = size(window);
    let button = BUTTON * unsafe { GetDpiForWindow(window) } as i32 / 96;
    let from_start = if rtl { width - 1 - x } else { x };
    match from_start {
        n if n < button => Part::Check,
        n if n >= width - button => Part::Play,
        _ => Part::Text,
    }
}

fn set_hover(window: HWND, hover: Option<Part>) {
    let changed = STATE.with(|s| {
        s.borrow_mut().as_mut().is_some_and(|s| std::mem::replace(&mut s.hover, hover) != hover)
    });
    if changed {
        unsafe { InvalidateRect(window, null(), 0) };
    }
}

fn click(part: Part) {
    let Some(view) = STATE.with(|s| s.borrow().as_ref().map(|s| s.view.clone())) else { return };
    let Some(app) = APP.get() else { return };
    let service = app.state::<Arc<Service>>().inner().clone();
    let (method, params) = match (part, view.glance.task) {
        (_, None) => return service.go(json!({ "add": true })),
        (Part::Text, Some(id)) => ("open_app", json!({ "task": id })),
        (Part::Check, Some(id)) => ("update_tasks", json!({ "tasks": [{ "id": id, "done": true }] })),
        (Part::Play, Some(_)) if view.glance.running => ("timer", json!({ "action": "stop" })),
        (Part::Play, Some(id)) => ("timer", json!({ "action": "start", "task": id })),
    };
    std::thread::spawn(move || service.handle(method, params, &Actor::user(), None));
}

fn pointer() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    p
}

unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let x = (l & 0xffff) as i16 as i32;
    match message {
        WM_PAINT => unsafe { paint(window) },
        WM_ERASEBKGND => return 1,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // The minutes go on.
        WM_TIMER | WM_SETTINGCHANGE => {
            if let Some(app) = APP.get() {
                update(app);
            }
        }
        WM_LBUTTONDOWN => {
            let mut at = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe { GetWindowRect(window, &mut at) };
            STATE.with(|s| {
                if let Some(s) = s.borrow_mut().as_mut() {
                    (s.down, s.moved) = (Some((pointer(), at)), false);
                }
            });
            unsafe { SetCapture(window) };
        }
        WM_MOUSEMOVE => {
            let now = pointer();
            let to = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let s = s.as_mut()?;
                let (from, at) = s.down?;
                let (dx, dy) = (now.x - from.x, now.y - from.y);
                s.moved |= dx.abs().max(dy.abs()) > SLIP;
                s.moved.then_some((at.left + dx, at.top + dy))
            });
            match to {
                Some((x, y)) => unsafe {
                    SetWindowPos(window, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                },
                None => {
                    set_hover(window, Some(part_at(window, x)));
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut track) };
                }
            }
        }
        WM_MOUSELEAVE => set_hover(window, None),
        WM_LBUTTONUP => {
            let down = STATE.with(|s| {
                let mut s = s.borrow_mut();
                let s = s.as_mut()?;
                s.down.take().map(|_| s.moved)
            });
            unsafe { ReleaseCapture() };
            match down {
                Some(false) => click(part_at(window, x)),
                Some(true) => remember(window),
                None => {}
            }
        }
        WM_CAPTURECHANGED => STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.down = None;
            }
        }),
        WM_DPICHANGED => {
            let dpi = (w & 0xffff) as i32;
            let (width, height) = (WIDTH * dpi / 96, HEIGHT * dpi / 96);
            unsafe {
                SetWindowPos(window, null_mut(), 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                InvalidateRect(window, null(), 0);
            }
        }
        WM_DESTROY => {
            WINDOW.with(|w| *w.borrow_mut() = null_mut());
            STATE.with(|s| *s.borrow_mut() = None);
        }
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    0
}

fn remember(window: HWND) {
    let mut at = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(window, &mut at) };
    if let Some(app) = APP.get() {
        let service = app.state::<Arc<Service>>().inner().clone();
        std::thread::spawn(move || service.remember("widget", &json!({ "x": at.left, "y": at.top })));
    }
}

/// Whether a text runs from right to left, by its first letter.
fn is_rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| ('\u{590}'..='\u{8ff}').contains(&c) || c >= '\u{fb1d}')
}

unsafe fn paint(window: HWND) {
    let Some((view, hover)) = STATE.with(|s| s.borrow().as_ref().map(|s| (s.view.clone(), s.hover))) else { return };
    unsafe {
        let mut p: PAINTSTRUCT = std::mem::zeroed();
        let screen = BeginPaint(window, &mut p);
        let (width, height) = size(window);
        let dc = CreateCompatibleDC(screen);
        let picture = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(dc, picture);
        draw(dc, width, height, GetDpiForWindow(window) as i32, &view, hover);
        BitBlt(screen, 0, 0, width, height, dc, 0, 0, SRCCOPY);
        SelectObject(dc, before);
        DeleteObject(picture);
        DeleteDC(dc);
        EndPaint(window, &p);
    }
}

/// The icons of Windows 11, or those of Windows 10, which have the same numbers.
fn icons(dc: HDC) -> &'static str {
    const NEW: &str = "Segoe Fluent Icons";
    static FACE: OnceLock<&str> = OnceLock::new();
    FACE.get_or_init(|| unsafe {
        let font = CreateFontW(0, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, 0, 0, wide(NEW).as_ptr());
        let before = SelectObject(dc, font);
        let mut name = [0u16; 64];
        let n = GetTextFaceW(dc, name.len() as i32, name.as_mut_ptr());
        SelectObject(dc, before);
        DeleteObject(font);
        let name = String::from_utf16_lossy(&name[..n.max(0) as usize]);
        if name.trim_end_matches('\0') == NEW { NEW } else { "Segoe MDL2 Assets" }
    })
}

unsafe fn draw(dc: HDC, width: i32, height: i32, dpi: i32, view: &View, hover: Option<Part>) {
    let scale = |n: i32| n * dpi / 96;
    let card = color::get("card", view.dark, None);
    let tone = |name| color::get(name, view.dark, Some(card));
    // Mirrors a span for languages that run the other way.
    let span = |from: i32, to: i32, top: i32, bottom: i32| match view.rtl {
        true => RECT { left: width - to, right: width - from, top, bottom },
        false => RECT { left: from, right: to, top, bottom },
    };
    let fill = |r: RECT, color: u32| unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, &r, brush);
        DeleteObject(brush);
    };
    let text = |text: &str, mut r: RECT, color: u32, (font, points, weight): (&str, i32, i32), how: u32| unsafe {
        let font = CreateFontW(
            -scale(points), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0,
            wide(font).as_ptr(),
        );
        let before = SelectObject(dc, font);
        SetTextColor(dc, color);
        let letters = wide(text);
        DrawTextW(dc, letters.as_ptr(), -1, &mut r, how | DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER);
        SelectObject(dc, before);
        DeleteObject(font);
    };
    unsafe { SetBkMode(dc, TRANSPARENT as i32) };
    fill(RECT { left: 0, top: 0, right: width, bottom: height }, card);
    if view.glance.running {
        fill(span(0, scale(3), 0, height), tone("running"));
    }
    let button = scale(BUTTON);
    let (check, play) = (span(0, button, 0, height), span(width - button, width, 0, height));
    for (part, r) in [(Part::Check, check), (Part::Play, play)] {
        if hover == Some(part) && view.glance.task.is_some() {
            let inset = (height - scale(36)) / 2;
            let middle = (r.left + r.right) / 2;
            let half = scale(18);
            fill(RECT { left: middle - half, right: middle + half, top: inset, bottom: height - inset }, tone("hover"));
        }
    }
    if view.glance.task.is_some() {
        // The box of the app, which gets its tick, and the usual two for the timer.
        let tick = if hover == Some(Part::Check) { "\u{e73a}" } else { "\u{e739}" };
        text(tick, check, tone("text-2"), (icons(dc), 18, 400), DT_CENTER);
        let (glyph, color) = if view.glance.running { ("\u{f8ae}", "running") } else { ("\u{f5b0}", "brand") };
        text(glyph, play, tone(color), (icons(dc), 18, 400), DT_CENTER);
    }
    let side = if view.rtl { DT_RIGHT } else { DT_LEFT } | DT_END_ELLIPSIS;
    let reading = |t: &str| if is_rtl(t) { DT_RTLREADING } else { 0 };
    let (from, to) = if view.glance.task.is_some() { (button, width - button) } else { (scale(16), width - scale(16)) };
    let middle = height / 2;
    let title_bottom = if view.glance.note.is_empty() { height } else { middle + scale(1) };
    let title_top = if view.glance.note.is_empty() { 0 } else { scale(9) };
    text(&view.glance.title, span(from, to, title_top, title_bottom), tone("text"), ("Segoe UI", 14, 600), side | reading(&view.glance.title));
    if !view.glance.note.is_empty() {
        text(&view.glance.note, span(from, to, middle, height - scale(8)), tone("text-2"), ("Segoe UI", 12, 400), side | reading(&view.glance.note));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_is_that_of_the_first_letter() {
        assert!(is_rtl("12 \u{645}\u{646}"));
        assert!(!is_rtl("12 call \u{645}\u{646}"));
        assert!(!is_rtl("12:30"));
    }
}
