use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::Router;
use ceiba_desktop::navigation::{Navigation, navigation};
use ceiba_desktop::{app::desktop_router, bridge};
use ceiba_http::InternalErrorHook;
use ceiba_storage_sql::sqlite::SqliteStorage;
use ceiba_wiring::{DeliveryWaker, WebInterface, spawn_event_delivery};
use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tokio::task::JoinHandle;

struct DesktopState {
    router: Router,
    hook: InternalErrorHook,
    storage: Mutex<Option<SqliteStorage>>,
    delivery: Mutex<Option<DeliveryTask>>,
}

struct DeliveryTask(JoinHandle<()>);

fn main() {
    if let Err(error) = run() {
        eprintln!("ceiba-desktop: failed to start: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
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
            let hook = Arc::clone(&state.hook);
            drop(tauri::async_runtime::spawn(async move {
                // The diagnostic of the probe (D63), only in debug builds.
                #[cfg(debug_assertions)]
                eprintln!(
                    "ceiba-desktop: request Origin: {}",
                    request_origin(&request)
                );
                let response = bridge::handle(router, request, &hook).await;
                responder.respond(response);
            }));
        })
        .setup(|app| {
            if let Err(error) = initialize(app) {
                show_startup_error(app, error);
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event
            && let Some(state) = app.try_state::<DesktopState>()
        {
            close_state(&state);
        }
    });
    Ok(())
}

fn initialize(app: &mut tauri::App) -> Result<(), Box<dyn Error>> {
    let interface = WebInterface::open(&web_dir(app)?)?;
    let data_dir = app.path().app_data_dir()?;
    create_private_directory(&data_dir)?;
    let storage = tauri::async_runtime::block_on(SqliteStorage::open(&data_dir.join("ceiba.db")))
        .map_err(|error| io::Error::other(error.message))?;
    let hook: InternalErrorHook =
        Arc::new(|detail: &str| eprintln!("ceiba-desktop: internal error: {detail}"));
    let waker = DeliveryWaker::new();
    let delivery = tauri::async_runtime::block_on(async {
        DeliveryTask(spawn_event_delivery(
            &storage,
            waker.clone(),
            Arc::clone(&hook),
        ))
    });
    let router = desktop_router(&storage, waker, interface, Arc::clone(&hook));
    let navigation_hook = Arc::clone(&hook);
    if !app.manage(DesktopState {
        router,
        hook,
        storage: Mutex::new(Some(storage)),
        delivery: Mutex::new(Some(delivery)),
    }) {
        return Err(io::Error::other("desktop state was already registered").into());
    }

    let url = format!("{}/", ceiba_desktop::DESKTOP_ORIGIN).parse()?;
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::CustomProtocol(url))
        .inner_size(1280.0, 800.0)
        .min_inner_size(960.0, 640.0)
        .on_navigation(move |url| match navigation(url) {
            Navigation::Stay => true,
            Navigation::OpenOutside => {
                open_outside(url, &navigation_hook);
                false
            }
            Navigation::Refuse => false,
        })
        .build()?;
    #[cfg(debug_assertions)]
    if std::env::var_os("CEIBA_DESKTOP_OPEN_DEVTOOLS").is_some() {
        window.open_devtools();
    }
    #[cfg(not(debug_assertions))]
    let _ = window;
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

fn show_startup_error(app: &tauri::App, error: Box<dyn Error>) {
    let message = error.to_string();
    eprintln!("ceiba-desktop: startup error: {message}");
    let app_handle = app.handle().clone();
    app.dialog()
        .message(message)
        .kind(MessageDialogKind::Error)
        .show(move |_| app_handle.exit(1));
}

/// Opens a web or mail address with the system's browser or mail app,
/// without a shell: the address is one argument of the program.
fn open_outside(url: &Url, on_error: &InternalErrorHook) {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url.as_str());
        command
    };
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler").arg(url.as_str());
        command
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url.as_str());
        command
    };
    match command.spawn() {
        // Waited for apart, so it leaves no zombie process behind.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => on_error(&format!("opening {url}: {error}")),
    }
}

#[cfg(debug_assertions)]
fn request_origin(request: &http::Request<Vec<u8>>) -> String {
    match request.headers().get(http::header::ORIGIN) {
        Some(value) => match value.to_str() {
            Ok(origin) => origin.to_owned(),
            Err(_) => format!("{value:?}"),
        },
        None => "<absent>".to_owned(),
    }
}

fn close_state(state: &DesktopState) {
    if let Some(delivery) = take(&state.delivery) {
        delivery.0.abort();
        let _ = tauri::async_runtime::block_on(delivery.0);
    }
    if let Some(storage) = take(&state.storage) {
        tauri::async_runtime::block_on(storage.close());
    }
}

fn take<T>(value: &Mutex<Option<T>>) -> Option<T> {
    match value.lock() {
        Ok(mut value) => value.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    }
}
