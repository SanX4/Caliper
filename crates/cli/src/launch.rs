//! Starts the desktop app when it is not running.

use caliper_protocol::pipe::Client;
use caliper_protocol::product::{APP_EXE, DATA_DIR_ENV, NAME};
use caliper_protocol::{data_dir, Actor};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const START_TIMEOUT: Duration = Duration::from_secs(20);

fn app_exe() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?.with_file_name(APP_EXE);
    if exe.is_file() {
        Ok(exe)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{NAME} is not installed next to this tool ({})", exe.display()),
        ))
    }
}

fn connect(actor: &Actor) -> io::Result<Client> {
    Client::connect(&data_dir(None), actor.clone())
}

/// Connects to the app, starting it first if needed.
pub fn connect_or_start(actor: &Actor) -> io::Result<Client> {
    match connect(actor) {
        Ok(c) => return Ok(c),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let exe = app_exe()?;
    let mut args = Vec::new();
    // Explorer does not pass our environment on, so hand the override over.
    if std::env::var_os(DATA_DIR_ENV).is_some() {
        args.push("--data-dir".to_string());
        args.push(format!("\"{}\"", data_dir(None).display()));
    }
    let args = args.join(" ");
    if start_from_explorer(&exe, &args).is_err() {
        start_directly(&exe, &args)?;
    }
    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        match connect(actor) {
            Ok(c) => return Ok(c),
            Err(e) if Instant::now() >= deadline => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("{NAME} did not start in time: {e}"),
                ));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

/// Asks the desktop shell to start the app, so it becomes a child of Explorer.
///
/// An AI client may live in an MSIX container or a job object. A direct child
/// would inherit both, and would die together with the client.
fn start_from_explorer(exe: &Path, args: &str) -> windows::core::Result<()> {
    use windows::core::{Interface, BSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IDispatch, IServiceProvider, CLSCTX_LOCAL_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows, SID_STopLevelBrowser,
        ShellWindows, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut hwnd = 0;
        let empty = VARIANT::default();
        let desktop =
            windows.FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let provider: IServiceProvider = desktop.cast()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
        let view = browser.QueryActiveShellView()?;
        let background: IDispatch = view.GetItemObject(SVGIO_BACKGROUND)?;
        let folder_view: IShellFolderViewDual = background.cast()?;
        let shell: IShellDispatch2 = folder_view.Application()?.cast()?;
        let dir = exe.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
        shell.ShellExecute(
            &BSTR::from(exe.to_string_lossy().as_ref()),
            &VARIANT::from(args),
            &VARIANT::from(dir.as_str()),
            &VARIANT::from("open"),
            &VARIANT::from(1i32),
        )
    }
}

fn start_directly(exe: &Path, args: &str) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const DETACHED_PROCESS: u32 = 0x8;
    Command::new(exe)
        .raw_arg(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS)
        .spawn()
        .map(|_| ())
}
