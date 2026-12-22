//! The logs of each request (E19-1, D64).
//!
//! Every scenario captures the logs of its own requests: its router is
//! wrapped in a layer that runs each request with the scenario's own
//! subscriber, so scenarios that run at the same time never mix their logs.
//! The subscriber records every event with its level, its target, its
//! fields and those of the spans it happened in.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::Request;
use axum::middleware::{self, Next};
use cucumber::{given, then};
use tracing::field::{Field, Visit};
use tracing::instrument::WithSubscriber;
use tracing::span::{Attributes, Id, Record};
use tracing::{Dispatch, Event, Level, Subscriber};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::registry::{LookupSpan, Registry};

use crate::HttpWorld;
use crate::steps::account_named;
use crate::support::STORAGE_FAILURE;

/// One event a request logged.
#[derive(Debug, Clone)]
pub struct LogRecord {
    pub level: Level,
    pub target: String,
    /// Its own fields, `message` included, and those of its spans.
    pub fields: BTreeMap<String, String>,
}

impl LogRecord {
    pub(crate) fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(String::as_str)
    }

    /// Everything it says, to look for a text anywhere in it.
    fn text(&self) -> String {
        format!("{} {} {:?}", self.level, self.target, self.fields)
    }
}

/// The logs of one scenario.
pub type CapturedLogs = Arc<Mutex<Vec<LogRecord>>>;

/// `router`, running each request with a subscriber that keeps in `logs`
/// what `level` lets through (`warn`, `trace`, `info,ceiba_http=debug`).
pub fn capturing(router: Router, logs: &CapturedLogs, level: &str) -> Router {
    let targets: Targets = level.parse().unwrap();
    let capture = Capture {
        logs: Arc::clone(logs),
    };
    let dispatch = Dispatch::new(Registry::default().with(capture.with_filter(targets)));
    router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let dispatch = dispatch.clone();
        async move { next.run(request).with_subscriber(dispatch).await }
    }))
}

struct Capture {
    logs: CapturedLogs,
}

/// The fields of a span, kept in its extensions.
struct SpanFields(BTreeMap<String, String>);

struct FieldVisitor<'a>(&'a mut BTreeMap<String, String>);

impl Visit for FieldVisitor<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().to_owned(), value.to_owned());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0.insert(field.name().to_owned(), format!("{value:?}"));
    }
}

impl<S> Layer<S> for Capture
where
    S: Subscriber + for<'span> LookupSpan<'span>,
{
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let mut fields = BTreeMap::new();
        attributes.record(&mut FieldVisitor(&mut fields));
        if let Some(span) = context.span(id) {
            span.extensions_mut().insert(SpanFields(fields));
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, context: Context<'_, S>) {
        if let Some(span) = context.span(id) {
            let mut extensions = span.extensions_mut();
            if let Some(SpanFields(fields)) = extensions.get_mut::<SpanFields>() {
                values.record(&mut FieldVisitor(fields));
            }
        }
    }

    fn on_event(&self, event: &Event<'_>, context: Context<'_, S>) {
        let mut fields = BTreeMap::new();
        if let Some(scope) = context.event_scope(event) {
            for span in scope.from_root() {
                if let Some(SpanFields(own)) = span.extensions().get::<SpanFields>() {
                    fields.extend(own.clone());
                }
            }
        }
        event.record(&mut FieldVisitor(&mut fields));
        self.logs.lock().unwrap().push(LogRecord {
            level: *event.metadata().level(),
            target: event.metadata().target().to_owned(),
            fields,
        });
    }
}

// ---------------------------------------------------------------------------
// Steps
// ---------------------------------------------------------------------------

pub(crate) fn records(world: &HttpWorld) -> Vec<LogRecord> {
    world.logs.lock().unwrap().clone()
}

/// The line each request leaves: the record that says its status and is
/// not a security event (those say the status too, and come after it).
pub(crate) fn request_lines(world: &HttpWorld) -> Vec<LogRecord> {
    records(world)
        .into_iter()
        .filter(|record| {
            record.field("http.response.status_code").is_some()
                && record.field("event.name").is_none()
        })
        .collect()
}

/// The line of the last request.
pub(crate) fn request_line(world: &HttpWorld) -> LogRecord {
    let lines = request_lines(world);
    lines
        .last()
        .cloned()
        .unwrap_or_else(|| panic!("no request line was logged: {:?}", records(world)))
}

/// The security event named `name` (its `event.name`).
pub(crate) fn security_event(world: &HttpWorld, name: &str) -> LogRecord {
    records(world)
        .into_iter()
        .rev()
        .find(|record| record.field("event.name") == Some(name))
        .unwrap_or_else(|| panic!("{name} was not logged: {:?}", records(world)))
}

fn level(text: &str) -> Level {
    text.parse().unwrap()
}

#[given(expr = "que el nivel de los registros es {string}")]
async fn log_level(world: &mut HttpWorld, level: String) {
    // From here on: what the background logged at another level is
    // forgotten.
    world.logs.lock().unwrap().clear();
    world.log_level = level;
    let config = world.config.clone();
    world.reconfigure(config);
}

#[then(expr = "la línea de la petición es de nivel {string}")]
async fn request_line_level(world: &mut HttpWorld, expected: String) {
    let line = request_line(world);
    assert_eq!(line.level, level(&expected), "{line:?}");
}

#[then(expr = "la línea de la petición dice {string} {string}")]
async fn request_line_says(world: &mut HttpWorld, name: String, value: String) {
    let line = request_line(world);
    assert_eq!(line.field(&name), Some(value.as_str()), "{line:?}");
}

#[then(expr = "la línea de la petición no dice {string}")]
async fn request_line_lacks(world: &mut HttpWorld, name: String) {
    let line = request_line(world);
    assert_eq!(line.field(&name), None, "{line:?}");
}

#[then(expr = "la línea de la petición dice la cuenta de {string}")]
async fn request_line_names_account(world: &mut HttpWorld, username: String) {
    let account_id = account_named(world, &username)
        .await
        .id()
        .as_id()
        .to_string();
    let line = request_line(world);
    assert_eq!(line.field("user.id"), Some(account_id.as_str()), "{line:?}");
}

#[then("la línea de la petición dice cuánto tardó")]
async fn request_line_duration(world: &mut HttpWorld) {
    let line = request_line(world);
    let seconds: f64 = line
        .field("http.server.request.duration")
        .unwrap_or_else(|| panic!("no duration: {line:?}"))
        .parse()
        .unwrap();
    assert!(seconds >= 0.0, "{line:?}");
}

#[then("no se registra ninguna línea de petición")]
async fn no_request_line(world: &mut HttpWorld) {
    let lines = request_lines(world);
    assert!(lines.is_empty(), "{lines:?}");
}

#[then(expr = "no se registra nada de nivel {string}")]
async fn nothing_at_level(world: &mut HttpWorld, expected: String) {
    let expected = level(&expected);
    let found: Vec<_> = records(world)
        .into_iter()
        .filter(|record| record.level == expected)
        .collect();
    assert!(found.is_empty(), "{found:?}");
}

#[then(expr = "un registro de nivel {string} trae el mensaje del fallo del almacenamiento")]
async fn failure_detail_logged(world: &mut HttpWorld, expected: String) {
    let expected = level(&expected);
    let all = records(world);
    assert!(
        all.iter()
            .any(|record| record.level == expected && record.text().contains(STORAGE_FAILURE)),
        "{all:?}"
    );
}

#[then(expr = "se registra el aviso {string}")]
async fn warning_logged(world: &mut HttpWorld, name: String) {
    let event = security_event(world, &name);
    assert_eq!(event.level, Level::WARN, "{event:?}");
}

#[then(expr = "el aviso {string} dice {string} {string}")]
async fn warning_says(world: &mut HttpWorld, name: String, field: String, value: String) {
    let event = security_event(world, &name);
    assert_eq!(event.field(&field), Some(value.as_str()), "{event:?}");
}

#[then(expr = "el aviso {string} dice la cuenta de {string}")]
async fn warning_names_account(world: &mut HttpWorld, name: String, username: String) {
    let account_id = account_named(world, &username)
        .await
        .id()
        .as_id()
        .to_string();
    let event = security_event(world, &name);
    assert_eq!(
        event.field("user.id"),
        Some(account_id.as_str()),
        "{event:?}"
    );
}

#[then(expr = "ningún registro contiene {string}")]
async fn no_record_contains(world: &mut HttpWorld, text: String) {
    assert_no_record_contains(world, &text);
}

#[then(
    "ningún registro contiene una contraseña, un email, el código del equipo, un token de sesión ni el código de un solo uso"
)]
async fn no_secrets(world: &mut HttpWorld) {
    let mut secrets: Vec<String> = vec![
        "Clave-de-Prueba".into(),
        "Otra-Clave-2".into(),
        "Clave-Equivocada".into(),
        "@ejemplo.com".into(),
        "K7QM-2XRD-9TFA".into(),
        "K7QM2XRD9TFA".into(),
    ];
    for browser in world.browsers.values() {
        secrets.extend(browser.token.clone());
        secrets.extend(browser.device.as_ref().map(|device| device.value.clone()));
    }
    let code = world
        .reset_code
        .clone()
        .expect("the scenario did not get a one-time code");
    secrets.push(code);
    assert!(
        !records(world).is_empty(),
        "nothing was logged, so this proves nothing"
    );
    for secret in &secrets {
        assert_no_record_contains(world, secret);
    }
}

/// Whether a record says `text` anywhere.
pub fn any_record_contains(world: &HttpWorld, text: &str) -> bool {
    records(world)
        .iter()
        .any(|record| record.text().contains(text))
}

fn assert_no_record_contains(world: &HttpWorld, text: &str) {
    for record in records(world) {
        assert!(!record.text().contains(text), "{text:?} in {record:?}");
    }
}
