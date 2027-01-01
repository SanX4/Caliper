#![windows_subsystem = "windows"]

mod clients;
mod idle;
mod ipc;
mod notify;
mod registry;
mod service;
mod setup;
mod signature;
mod system;
mod tray;
mod update;
mod web;
mod widget;
mod window;

use caliper_protocol::pipe::{Client, Server};
use caliper_protocol::{data_dir, Actor, ApiError};
use serde_json::{json, Value};
use service::Service;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, RunEvent, State};

struct Args {
    hidden: bool,
    data_dir: PathBuf,
    task: Option<Task>,
}

/// Something to do for the installer or an update, instead of running the app.
enum Task {
    Quit,
    Update,
    Uninstall { with_data: bool },
}

fn parse_args() -> Args {
    let mut hidden = false;
    let mut dir = None;
    let mut task = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--hidden" {
            hidden = true;
        } else if arg == "--data-dir" {
            dir = args.next().map(PathBuf::from);
        } else if arg == "--quit" {
            task = Some(Task::Quit);
        } else if arg == "--update" {
            task = Some(Task::Update);
        } else if arg == "--uninstall" {
            task = Some(Task::Uninstall { with_data: false });
        } else if arg == "--uninstall-with-data" {
            task = Some(Task::Uninstall { with_data: true });
        }
    }
    Args { hidden, data_dir: data_dir(dir.as_deref()), task }
}

/// The single entry point for the UI. AI and CLI requests reach the same
/// `Service::handle` through the pipe.
#[tauri::command(async)]
fn rpc(service: State<'_, Arc<Service>>, method: &str, params: Value) -> Result<Value, ApiError> {
    service.handle(method, params, &Actor::user(), None)
}

#[tauri::command]
fn ui_ready(window: tauri::WebviewWindow) {
    window::reveal(&window);
}

fn main() {
    let args = parse_args();
    if let Some(task) = args.task {
        let done = match task {
            Task::Quit => setup::quit(&args.data_dir),
            Task::Update => update::install(&args.data_dir, args.hidden),
            Task::Uninstall { with_data } => setup::uninstall(&args.data_dir, with_data),
        };
        std::process::exit(!done as i32);
    }
    let server = match Server::bind(&args.data_dir) {
        Ok(server) => server,
        // Another instance owns the pipe: hand over to it and leave.
        Err(_) if args.hidden => return,
        Err(_) => {
            if let Ok(mut client) = Client::connect(&args.data_dir, Actor::user()) {
                window::allow_foreground(client.server_pid());
                let _ = client.call("open_app", json!({}), None);
            }
            return;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&args.data_dir) {
        eprintln!("cannot create {}: {e}", args.data_dir.display());
        return;
    }

    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![rpc, ui_ready, window::paint_caption])
        .setup(move |app| {
            let handle = app.handle().clone();
            app.manage(window::Lifecycle::new(args.data_dir.join("webview")));
            let service = Service::start(handle.clone(), &args.data_dir, args.hidden)?;
            app.manage(service.clone());
            tray::create(&handle, service.language())?;
            ipc::start(server, service.clone());
            std::thread::spawn(setup::remove_leftovers);
            if !args.hidden {
                window::open(&handle);
            } else {
                widget::update(&handle);
            }
            Ok(())
        })
        .on_window_event(window::on_event)
        .build(tauri::generate_context!())
        .expect("tauri failed to start");

    app.run(|app, event| match event {
        // Destroying the last window must leave the tray process running.
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => app.state::<Arc<Service>>().shut_down(),
        _ => {}
    });
}
