//! Acceptance tests (BDD) of the application an installer leaves on the
//! computer (E13-6, D92). They need it installed, so without the variables
//! they are skipped with a warning:
//!
//!   CEIBA_TEST_INSTALLED_APP  the program that was installed
//!   CEIBA_TEST_INSTALLERS     the folder with the installers of this system
//!
//! The scenarios of the plugins (E11-5) also need these two:
//!
//!   CEIBA_PLUGINS_URL         the folder of the signed programs, as `file://`
//!   CEIBA_GITHUB_API_URL      a free address of this computer, where these
//!                             tests pretend to be GitHub
//!
//! On macOS and Linux each scenario gets a home of its own. Windows does not
//! let a program change where its data goes, so there they refuse to run if
//! this person already has data of Ceiba.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod plugins;

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ceiba_desktop::plugins::PLUGINS_URL;
use cucumber::{World, given, then, when};
use tempfile::TempDir;

const APP: &str = "CEIBA_TEST_INSTALLED_APP";
const INSTALLERS: &str = "CEIBA_TEST_INSTALLERS";

/// The folder of the data, by the identifier of the application.
const IDENTIFIER: &str = "org.ceibawork.desktop";

/// The first launch of a computer that just installed it is the slowest.
const PATIENCE: Duration = Duration::from_secs(90);

/// What an installer may weigh at most (D4).
const MAX_INSTALLER_BYTES: u64 = 15_000_000;

const INSTALLER_KINDS: [&str; 4] = ["dmg", "exe", "deb", "rpm"];

#[derive(Debug, Default, World)]
struct InstalledWorld {
    installers: Vec<PathBuf>,
    // Before the home, so that it is closed before its data goes.
    running: Option<Running>,
    home: Option<Home>,
    /// The key of the first launch: a new workspace gets another.
    first_key: Option<String>,
    /// The one of the workspace, when a scenario opened it.
    organization: String,
}

/// Where one scenario keeps the data of the application.
#[derive(Debug)]
struct Home {
    folder: TempDir,
}

impl Home {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let data = data_in(folder.path());
        // Before there is a `Home`, which removes the data when it goes.
        assert!(
            !data.exists(),
            "there is already data of Ceiba in {}: these tests would touch it",
            data.display()
        );
        Self { folder }
    }

    fn data(&self) -> PathBuf {
        data_in(self.folder.path())
    }
}

fn data_in(home: &Path) -> PathBuf {
    let folder = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA").unwrap())
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        home.join(".local/share")
    };
    folder.join(IDENTIFIER)
}

impl Drop for Home {
    /// Only Windows keeps them out of the temporary folder: what is there was
    /// created by the scenario, which checked before that there was nothing.
    fn drop(&mut self) {
        if cfg!(windows) {
            for _ in 0..20 {
                if !self.data().exists() || fs::remove_dir_all(self.data()).is_ok() {
                    return;
                }
                // The webview takes a moment to let its files go.
                thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

/// The application, open, and what it writes in its logs.
#[derive(Debug)]
struct Running {
    child: Child,
    logs: Arc<Mutex<String>>,
}

impl Running {
    fn open(home: &Home) -> Self {
        let mut child = Command::new(program())
            .env("HOME", home.folder.path())
            .env_remove("XDG_DATA_HOME")
            .env_remove("CEIBA_DESKTOP_WEB_DIR")
            .env_remove("CEIBA_LOG")
            .env_remove("CEIBA_LOG_FORMAT")
            .stderr(Stdio::piped())
            .spawn()
            .expect("the installed application starts");
        let logs = Arc::new(Mutex::new(String::new()));
        let written = Arc::clone(&logs);
        let errors = BufReader::new(child.stderr.take().unwrap());
        thread::spawn(move || {
            for line in errors.lines().map_while(Result::ok) {
                let mut logs = written.lock().unwrap();
                logs.push_str(&line);
                logs.push('\n');
            }
        });
        Self { child, logs }
    }

    fn wait_for(&mut self, text: &str) {
        let start = Instant::now();
        loop {
            let logs = self.logs.lock().unwrap().clone();
            if logs.contains(text) {
                return;
            }
            let ended = self.child.try_wait().unwrap();
            assert!(
                ended.is_none() && start.elapsed() < PATIENCE,
                "`{text}` is not in the logs (ended: {ended:?}):\n{logs}"
            );
            thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn program() -> OsString {
    std::env::var_os(APP).unwrap()
}

#[given("los instaladores de este sistema")]
fn the_installers(world: &mut InstalledWorld) {
    let folder = PathBuf::from(std::env::var_os(INSTALLERS).unwrap());
    world.installers = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| is_installer(path))
        .collect();
    assert!(
        !world.installers.is_empty(),
        "there is no installer in {}",
        folder.display()
    );
}

fn is_installer(path: &Path) -> bool {
    path.extension()
        .is_some_and(|kind| INSTALLER_KINDS.iter().any(|known| kind == *known))
}

#[then("ninguno pesa más de 15 MB")]
fn none_weighs_too_much(world: &mut InstalledWorld) {
    for installer in &world.installers {
        let bytes = fs::metadata(installer).unwrap().len();
        println!("{}: {bytes} bytes", installer.display());
        assert!(
            bytes <= MAX_INSTALLER_BYTES,
            "{} weighs {bytes} bytes",
            installer.display()
        );
    }
}

#[given("la aplicación instalada, que nadie ha abierto")]
fn installed_and_never_opened(world: &mut InstalledWorld) {
    assert!(Path::new(&program()).is_file(), "it is not installed");
    world.home = Some(Home::new());
}

#[when("se abre")]
fn it_opens(world: &mut InstalledWorld) {
    world.running = Some(Running::open(world.home.as_ref().unwrap()));
}

/// The interface asks for the plugins to draw its first screen, so the
/// window loaded it and it reached the API.
#[when("la ventana muestra la interfaz")]
#[then("la ventana muestra la interfaz")]
fn the_window_shows_the_interface(world: &mut InstalledWorld) {
    let running = world.running.as_mut().unwrap();
    running.wait_for("http.route=\"/api/v1/plugins\" http.response.status_code=200");
    world.first_key.get_or_insert_with(|| {
        fs::read_to_string(world.home.as_ref().unwrap().data().join("ceiba.key")).unwrap()
    });
}

#[when("se cierra")]
fn it_closes(world: &mut InstalledWorld) {
    world.running = None;
}

#[then("es la versión que se publica")]
fn it_is_the_version_released(world: &mut InstalledWorld) {
    let version = env!("CARGO_PKG_VERSION");
    let running = world.running.as_mut().unwrap();
    running.wait_for(&format!("service.version=\"{version}\""));
}

#[then("los datos quedan en la carpeta de la persona")]
fn the_data_is_in_the_folder_of_the_person(world: &mut InstalledWorld) {
    let database = world.home.as_ref().unwrap().data().join("ceiba.db");
    assert!(database.is_file(), "{} is not there", database.display());
}

#[then("los datos son los de la primera vez")]
fn the_data_is_the_same(world: &mut InstalledWorld) {
    let key = world.home.as_ref().unwrap().data().join("ceiba.key");
    assert_eq!(Some(fs::read_to_string(key).unwrap()), world.first_key);
}

/// Windows reads it from the program itself: the subsystem of its header.
#[then("es un programa de ventana, no de consola")]
fn it_is_a_program_with_a_window(_: &mut InstalledWorld) {
    const WINDOW: u16 = 2;
    let bytes = fs::read(program()).unwrap();
    let header = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&bytes[header..header + 4], b"PE\0\0");
    let subsystem = header + 0x5c;
    let subsystem = u16::from_le_bytes(bytes[subsystem..subsystem + 2].try_into().unwrap());
    assert_eq!(subsystem, WINDOW);
}

#[tokio::main]
async fn main() {
    if std::env::var_os(APP).is_none() || std::env::var_os(INSTALLERS).is_none() {
        eprintln!("skipped: {APP} and {INSTALLERS} are not set, so there is nothing installed");
        return;
    }
    let plugins =
        std::env::var_os(PLUGINS_URL).is_some() && std::env::var_os(plugins::GITHUB).is_some();
    if plugins {
        plugins::pretend_to_be_github();
    } else {
        eprintln!("the scenarios of the plugins are skipped: there is no {PLUGINS_URL}");
    }
    InstalledWorld::cucumber()
        // One at a time: on Windows they share the folder of the data.
        .max_concurrent_scenarios(1)
        .fail_on_skipped()
        .filter_run_and_exit("tests/features", move |feature, _, scenario| {
            (plugins || !feature.tags.iter().any(|tag| tag == "E11-5"))
                && (cfg!(windows) || !scenario.tags.iter().any(|tag| tag == "windows"))
        })
        .await;
}
