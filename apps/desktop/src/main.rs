// On Windows, a program with a window and no console besides it (E13-6). While
// developing, the console shows the logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup_menu;
mod save_file;

use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use axum::Router;
use ceiba_desktop::backups::{OpenError, Workspace};
use ceiba_desktop::navigation::{Navigation, navigation};
use ceiba_desktop::plugins::Programs;
use ceiba_desktop::texts::{Texts, language_of};
use ceiba_desktop::{app::desktop_router, bridge};
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{
    DEFAULT_BACKUP_KEEP, DeliveryWaker, LogFilter, LogFormat, Outside as _, WebInterface,
    install_logs, spawn_daily_backups, spawn_event_delivery, spawn_github_sync,
    spawn_keep_programs,
};
use tauri::webview::NewWindowResponse;
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tokio::task::JoinHandle;

struct DesktopState {
    router: Router,
    storage: Mutex<Option<SqliteStorage>>,
    /// The delivery of the events, GitHub, the programs of the plugins and
    /// the daily backups.
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

/// The name the desktop gives itself in its logs (D64).
const SERVICE_NAME: &str = "ceiba-desktop";

fn main() {
    if let Err(error) = run() {
        eprintln!("ceiba-desktop: failed to start: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    // The logs first, on the standard error, with the level of `CEIBA_LOG`
    // (D64). A wrong level stops the app.
    let filter = LogFilter::from_environment()?;
    let format = LogFormat::from_environment()?;
    install_logs(filter, format)?;
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("ceiba", |context, request, responder| {
            // Registered before the window exists, so it is always there;
            // without it the request is answered, never a panic.
            let Some(state) = context.app_handle().try_state::<DesktopState>() else {
                responder.respond(bridge::unavailable());
                return;
            };
            let router = state.router.clone();
            drop(tauri::async_runtime::spawn(async move {
                let response = bridge::handle(router, request).await;
                responder.respond(response);
            }));
        })
        .setup(|app| {
            let texts = Texts::of(language_of(sys_locale::get_locale().as_deref()));
            if let Err(error) = initialize(app, texts) {
                show_startup_error(app, texts, error);
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(state) = app.try_state::<DesktopState>()
        {
            close_state(&state);
            tracing::info!(service.name = SERVICE_NAME, "stopped");
        }
    });
    Ok(())
}

fn initialize(app: &mut tauri::App, texts: &'static Texts) -> Result<(), Box<dyn Error>> {
    let interface = WebInterface::open(&web_dir(app)?)?;
    let data_dir = app.path().app_data_dir()?;
    create_private_directory(&data_dir)?;
    let workspace = Workspace::new(data_dir);
    let programs = Programs::from_environment(&workspace.plugins())?;
    let storage = tauri::async_runtime::block_on(workspace.open())?;
    backup_menu::install(app.handle(), workspace.clone(), texts)?;
    let github = workspace.github();
    let waker = DeliveryWaker::new();
    let warn = backup_menu::warn_once(app.handle().clone(), texts);
    let tasks = tauri::async_runtime::block_on(async {
        vec![
            spawn_event_delivery(&storage, waker.clone()),
            spawn_github_sync(&storage, github.clone(), programs.github().clone()),
            spawn_keep_programs(&storage, programs.programs().clone()),
            spawn_daily_backups(
                workspace.writer(),
                workspace.backups(),
                DEFAULT_BACKUP_KEEP,
                move |error| warn(texts.reason(error)),
            ),
        ]
    });
    let router = desktop_router(&storage, waker, programs, github, interface);
    if !app.manage(DesktopState {
        router,
        storage: Mutex::new(Some(storage)),
        tasks: Mutex::new(tasks),
    }) {
        return Err(io::Error::other("desktop state was already registered").into());
    }

    let url = format!("{}/", ceiba_desktop::DESKTOP_ORIGIN).parse()?;
    let handle = app.handle().clone();
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::CustomProtocol(url))
        .title("Ceiba Work")
        .inner_size(1280.0, 800.0)
        .min_inner_size(960.0, 640.0)
        .on_navigation(move |url| match navigation(url) {
            Navigation::Stay => true,
            Navigation::Download => {
                save_file::save(&handle, url, texts);
                false
            }
            Navigation::OpenOutside => {
                open_outside(url);
                false
            }
            Navigation::Refuse => false,
        })
        // The links that open apart (E12-2): the window never opens another.
        .on_new_window(|url, _| {
            if navigation(&url) == Navigation::OpenOutside {
                open_outside(&url);
            }
            NewWindowResponse::Deny
        })
        .build()?;
    #[cfg(debug_assertions)]
    if std::env::var_os("CEIBA_DESKTOP_OPEN_DEVTOOLS").is_some() {
        window.open_devtools();
    }
    #[cfg(not(debug_assertions))]
    let _ = window;
    tracing::info!(
        service.name = SERVICE_NAME,
        service.version = env!("CARGO_PKG_VERSION"),
        "started"
    );
    Ok(())
}

fn web_dir(app: &tauri::App) -> Result<PathBuf, io::Error> {
    // A mistake in the variable stops the app instead of quietly serving
    // another interface, as `CEIBA_WEB_DIR` does on the server.
    if let Some(path) = std::env::var_os("CEIBA_DESKTOP_WEB_DIR")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
    {
        if path.is_dir() {
            return Ok(path);
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "CEIBA_DESKTOP_WEB_DIR is not a directory: {}",
                path.display()
            ),
        ));
    }

    if let Ok(resource_dir) = app.path().resource_dir() {
        let path = resource_dir.join("web");
        if path.is_dir() {
            return Ok(path);
        }
    }

    if cfg!(debug_assertions) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/dist");
        if path.is_dir() {
            return Ok(path);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "no web interface directory found (checked CEIBA_DESKTOP_WEB_DIR, <resource_dir>/web, and apps/web/dist in debug builds)",
    ))
}

fn create_private_directory(path: &Path) -> Result<(), io::Error> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn show_startup_error(app: &tauri::App, texts: &'static Texts, error: Box<dyn Error>) {
    let message = error.to_string();
    tracing::error!(error.message = %message, "the desktop could not start");
    if let (Some(error), Ok(data_dir)) =
        (error.downcast_ref::<OpenError>(), app.path().app_data_dir())
    {
        backup_menu::offer_restore(app.handle(), Workspace::new(data_dir), texts, error);
        return;
    }
    let app_handle = app.handle().clone();
    app.dialog()
        .message(message)
        .kind(MessageDialogKind::Error)
        .show(move |_| app_handle.exit(1));
}

/// Opens a web or mail address with the system's browser or mail app,
/// without a shell: the address is one argument of the program.
fn open_outside(url: &Url) {
    open_with_system(OsStr::new(url.as_str()));
}

/// Opens an address or a folder as the system does.
fn open_with_system(what: &OsStr) {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(what);
        command
    };
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler").arg(what);
        command
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(what);
        command
    };
    match command.spawn() {
        // Waited for apart, so it leaves no zombie process behind.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => tracing::error!(
            error.message = %error,
            "opening something outside failed"
        ),
    }
}

fn close_state(state: &DesktopState) {
    for task in std::mem::take(&mut *locked(&state.tasks)) {
        task.abort();
        let _ = tauri::async_runtime::block_on(task);
    }
    let storage = locked(&state.storage).take();
    if let Some(storage) = storage {
        tauri::async_runtime::block_on(storage.close());
    }
}

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}
