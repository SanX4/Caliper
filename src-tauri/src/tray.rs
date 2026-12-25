use crate::service::Service;
use caliper_core::settings::Language;
use caliper_protocol::product::NAME;
use caliper_protocol::Actor;
use caliper_shell::words::word;
use serde_json::json;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{include_image, AppHandle, Manager, Wry};

fn menu(app: &AppHandle, language: Language, running: Option<&str>) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, key: &str| MenuItem::with_id(app, id, word(language, key), true, None::<&str>);
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[&item("open", "tray.open")?, &item("add", "add.label")?, &line()?])?;
    if running.is_some() {
        menu.append_items(&[&item("stop", "task.stop")?, &line()?])?;
    }
    menu.append(&item("quit", "tray.quit")?)?;
    Ok(menu)
}

/// Drawn for each of the sizes Windows uses here, from 100% to 300%.
fn icon() -> Image<'static> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) } as u32;
    let all = [
        include_image!("icons/tray-16.png"),
        include_image!("icons/tray-20.png"),
        include_image!("icons/tray-24.png"),
        include_image!("icons/tray-32.png"),
        include_image!("icons/tray-40.png"),
        include_image!("icons/tray-48.png"),
    ];
    let largest = all.len() - 1;
    let i = all.iter().position(|i| i.width() >= size).unwrap_or(largest);
    all[i].clone()
}

/// Follows the language and the running task.
pub fn update(app: &AppHandle, language: Language, running: Option<&str>) {
    let Some(tray) = app.tray_by_id("main") else { return };
    if let Ok(menu) = menu(app, language, running) {
        let _ = tray.set_menu(Some(menu));
    }
    // Windows cuts tooltips at 127 characters.
    let tip = running.map_or(NAME.into(), |t| format!("{NAME}: {}", t.chars().take(80).collect::<String>()));
    let _ = tray.set_tooltip(Some(tip));
}

pub fn create(app: &AppHandle, language: Language) -> tauri::Result<()> {
    let menu = menu(app, language, None)?;
    let tray = TrayIconBuilder::with_id("main")
        .icon(icon())
        .tooltip(NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => crate::window::open(app),
            "add" => app.state::<Arc<Service>>().go(json!({ "add": true })),
            "stop" => {
                let service = app.state::<Arc<Service>>().inner().clone();
                std::thread::spawn(move || service.handle("timer", json!({ "action": "stop" }), &Actor::user(), None));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::window::open(tray.app_handle());
            }
        });
    tray.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use caliper_protocol::product;

    /// Tauri, Cargo and the scripts take the name from their own files.
    #[test]
    fn product_names_agree() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["productName"], product::NAME);
        assert_eq!(config["identifier"].as_str().unwrap().split('.').nth(1), Some(product::ID));
        assert_eq!(env!("CARGO_PKG_NAME"), product::ID);
        assert_eq!(config["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(product::DATA_DIR_ENV, format!("{}_DATA_DIR", product::ID.to_uppercase()));
        let cli = include_str!("../../crates/cli/Cargo.toml");
        assert!(cli.contains(&format!("name = \"{}\"", product::CLI)));
    }
}
