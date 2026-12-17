//! Acceptance tests (BDD) of the shared composition root: the level and the
//! shape of the logs of the server and the desktop (E19-1, D64), and the
//! wait of event delivery after its storage fails (E13-3, D66).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod delivery;

use std::ffi::OsString;
use std::io;
use std::sync::{Arc, Mutex};

use ceiba_wiring::{InvalidLogFilter, LOG_VARIABLE, LogFilter, log_subscriber};
use cucumber::{World, given, then, when};
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

/// State shared by the steps of one scenario.
#[derive(Debug, Default, World)]
pub struct WiringWorld {
    /// The value of `CEIBA_LOG`, or `None` when it is not set.
    variable: Option<OsString>,
    /// What preparing the logs gave.
    filter: Option<Result<LogFilter, InvalidLogFilter>>,
    /// Everything the logs wrote.
    output: SharedBuffer,
    /// The scenarios of the wait of event delivery (E13-3, D66).
    delivery: delivery::DeliveryScene,
}

/// A writer the scenario reads afterwards.
#[derive(Debug, Default, Clone)]
struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl SharedBuffer {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl io::Write for SharedBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'writer> MakeWriter<'writer> for SharedBuffer {
    type Writer = SharedBuffer;

    fn make_writer(&'writer self) -> Self::Writer {
        self.clone()
    }
}

fn level(text: &str) -> Level {
    text.parse().unwrap()
}

fn prepared(world: &WiringWorld) -> &Result<LogFilter, InvalidLogFilter> {
    world
        .filter
        .as_ref()
        .expect("the scenario did not prepare the logs")
}

fn filter(world: &WiringWorld) -> &LogFilter {
    prepared(world)
        .as_ref()
        .unwrap_or_else(|error| panic!("the logs were not prepared: {error}"))
}

#[given("que CEIBA_LOG no está definida")]
async fn variable_unset(world: &mut WiringWorld) {
    world.variable = None;
}

#[given(expr = "que CEIBA_LOG vale {string}")]
async fn variable_set(world: &mut WiringWorld, value: String) {
    world.variable = Some(value.into());
}

#[given("que CEIBA_LOG trae bytes que no son UTF-8")]
async fn variable_not_unicode(world: &mut WiringWorld) {
    world.variable = Some(not_unicode());
}

/// `warn` followed by a byte (or a code unit) that is not Unicode.
#[cfg(unix)]
fn not_unicode() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(b"warn\xff".to_vec())
}

#[cfg(windows)]
fn not_unicode() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&[0x77, 0x61, 0x72, 0x6e, 0xD800])
}

#[when("el servidor prepara sus registros")]
async fn prepare(world: &mut WiringWorld) {
    world.filter = Some(LogFilter::from_os_value(world.variable.as_deref()));
}

#[when("el servidor registra un aviso con un campo de Debug que trae un salto de línea")]
async fn log_with_line_break(world: &mut WiringWorld) {
    let filter = LogFilter::from_os_value(world.variable.as_deref()).unwrap();
    let subscriber = log_subscriber(filter, world.output.clone());
    // What came from a request goes in a field, recorded with `Debug`,
    // never inside the text of the message (D64).
    let value = "ana\nERROR forged line";
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!(target: "ceiba_http", value = ?value, "a warning");
    });
}

#[then(expr = "se registra lo de nivel {string} de {string}")]
async fn is_logged(world: &mut WiringWorld, level_text: String, target: String) {
    assert!(
        filter(world).enables(&target, level(&level_text)),
        "{level_text} of {target} is not logged"
    );
}

#[then(expr = "no se registra lo de nivel {string} de {string}")]
async fn is_not_logged(world: &mut WiringWorld, level_text: String, target: String) {
    assert!(
        !filter(world).enables(&target, level(&level_text)),
        "{level_text} of {target} is logged"
    );
}

#[then(expr = "no arranca, con un error que nombra la variable {string}")]
async fn does_not_start(world: &mut WiringWorld, variable: String) {
    assert_eq!(variable, LOG_VARIABLE);
    match prepared(world) {
        Ok(_) => panic!("{:?} was accepted", world.variable),
        Err(error) => {
            let message = error.to_string();
            assert!(message.contains(&variable), "{message:?}");
        }
    }
}

#[then("la salida tiene una sola línea")]
async fn one_line(world: &mut WiringWorld) {
    let text = world.output.text();
    assert_eq!(text.lines().count(), 1, "{text:?}");
}

#[then(expr = "esa línea dice el nivel {string}")]
async fn line_level(world: &mut WiringWorld, level_text: String) {
    let text = world.output.text();
    assert!(text.contains(&level_text), "{text:?}");
}

#[tokio::main]
async fn main() {
    WiringWorld::cucumber()
        // A step without a definition is a failure, not a silent skip.
        .fail_on_skipped()
        .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features"))
        .await;
}
