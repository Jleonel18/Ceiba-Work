//! Acceptance tests (BDD) of the shared composition root: the level and format
//! of the logs of the server and the desktop (E19-1, E19-4, D64, D65), and
//! the wait of event delivery after its storage fails (E13-3, D66).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod delivery;

use std::ffi::OsString;
use std::io;
use std::sync::{Arc, Mutex};

use ceiba_wiring::{
    InvalidLogFilter, InvalidLogFormat, LOG_FORMAT_VARIABLE, LOG_VARIABLE, LogFilter, LogFormat,
    log_subscriber,
};
use cucumber::{World, given, then, when};
use serde_json::Value;
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

/// State shared by the steps of one scenario.
#[derive(Debug, Default, World)]
pub struct WiringWorld {
    /// The value of `CEIBA_LOG`, or `None` when it is not set.
    variable: Option<OsString>,
    /// The value of `CEIBA_LOG_FORMAT`, or `None` when it is not set.
    format_variable: Option<OsString>,
    /// What preparing the logs gave.
    filter: Option<Result<LogFilter, InvalidLogFilter>>,
    /// What preparing the log format gave.
    prepared_format: Option<Result<LogFormat, InvalidLogFormat>>,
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

fn prepared_format(world: &WiringWorld) -> &Result<LogFormat, InvalidLogFormat> {
    world
        .prepared_format
        .as_ref()
        .expect("the scenario did not prepare the log format")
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

#[given("que CEIBA_LOG_FORMAT no está definida")]
async fn format_variable_unset(world: &mut WiringWorld) {
    world.format_variable = None;
}

#[given(expr = "que CEIBA_LOG_FORMAT vale {string}")]
async fn format_variable_set(world: &mut WiringWorld, value: String) {
    world.format_variable = Some(value.into());
}

#[given("que CEIBA_LOG_FORMAT trae bytes que no son UTF-8")]
async fn format_variable_not_unicode(world: &mut WiringWorld) {
    world.format_variable = Some(not_unicode());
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

#[when("el servidor prepara el formato de sus registros")]
async fn prepare_format(world: &mut WiringWorld) {
    world.prepared_format = Some(LogFormat::from_os_value(world.format_variable.as_deref()));
}

#[when("el servidor registra un aviso con un campo de Debug que trae un salto de línea")]
async fn log_with_line_break(world: &mut WiringWorld) {
    let filter = LogFilter::from_os_value(world.variable.as_deref()).unwrap();
    let format = LogFormat::from_os_value(world.format_variable.as_deref()).unwrap();
    let subscriber = log_subscriber(filter, format, world.output.clone());
    // What came from a request goes in a field, recorded with `Debug`,
    // never inside the text of the message (D64).
    let value = "ana\nERROR forged line";
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!(target: "ceiba_http", value = ?value, "a warning");
    });
}

#[when(
    expr = "el servidor registra algo dentro del span de una petición con el identificador {string}"
)]
async fn log_in_request_span(world: &mut WiringWorld, id: String) {
    let filter = LogFilter::from_os_value(world.variable.as_deref()).unwrap();
    let format = LogFormat::from_os_value(world.format_variable.as_deref()).unwrap();
    let subscriber = log_subscriber(filter, format, world.output.clone());
    tracing::subscriber::with_default(subscriber, || {
        let span = tracing::error_span!("request", trace_id = %id);
        let _entered = span.enter();
        tracing::info!(target: "ceiba_http", "request handled");
    });
}

#[when("el servidor registra un info y un aviso")]
async fn log_info_and_warning(world: &mut WiringWorld) {
    let filter = LogFilter::from_os_value(world.variable.as_deref()).unwrap();
    let format = LogFormat::from_os_value(world.format_variable.as_deref()).unwrap();
    let subscriber = log_subscriber(filter, format, world.output.clone());
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(target: "ceiba_http", "an info event");
        tracing::warn!(target: "ceiba_http", "a warning");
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
    if variable == LOG_VARIABLE {
        match prepared(world) {
            Ok(_) => panic!("{:?} was accepted", world.variable),
            Err(error) => {
                let message = error.to_string();
                assert!(message.contains(&variable), "{message:?}");
            }
        }
    } else if variable == LOG_FORMAT_VARIABLE {
        match prepared_format(world) {
            Ok(_) => panic!("{:?} was accepted", world.format_variable),
            Err(error) => {
                let message = error.to_string();
                assert!(message.contains(&variable), "{message:?}");
            }
        }
    } else {
        panic!("unexpected variable {variable:?}");
    }
}

#[then(expr = "el formato es {string}")]
async fn format_is(world: &mut WiringWorld, expected: String) {
    let format = prepared_format(world)
        .as_ref()
        .unwrap_or_else(|error| panic!("the log format was rejected: {error}"));
    let actual = match format {
        LogFormat::Text => "texto",
        LogFormat::Json => "json",
    };
    assert_eq!(actual, expected);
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

#[then(expr = "esa línea es un objeto JSON con {string} igual a {string}")]
async fn json_line_field_equals(world: &mut WiringWorld, field: String, expected: String) {
    let text = world.output.text();
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json[field].as_str(), Some(expected.as_str()), "{text}");
}

#[then(expr = "ese objeto tiene {string}, {string} y {string}")]
async fn json_line_has_fields(
    world: &mut WiringWorld,
    first: String,
    second: String,
    third: String,
) {
    let text = world.output.text();
    let json: Value = serde_json::from_str(&text).unwrap();
    for field in [first, second, third] {
        assert!(json.get(&field).is_some(), "{text}");
    }
}

#[then("el campo del aviso conserva el salto de línea dentro del texto JSON")]
async fn json_line_keeps_debug_line_break(world: &mut WiringWorld) {
    let text = world.output.text();
    let json: Value = serde_json::from_str(&text).unwrap();
    let value = json["value"]
        .as_str()
        .expect("value should be a JSON string");
    assert!(
        value.contains("\\nERROR forged line"),
        "the Debug field should preserve its escaped line break: {value:?}"
    );
}

#[then(expr = "esa línea es un objeto JSON cuyo {string} tiene {string} igual a {string}")]
async fn json_line_span_field_equals(
    world: &mut WiringWorld,
    span_name: String,
    field: String,
    expected: String,
) {
    let text = world.output.text();
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        json[span_name][field].as_str(),
        Some(expected.as_str()),
        "{text}"
    );
}

#[tokio::main]
async fn main() {
    WiringWorld::cucumber()
        // A step without a definition is a failure, not a silent skip.
        .fail_on_skipped()
        .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features"))
        .await;
}
