//! The logs of the server and the desktop (E19-1, E19-4, D64, D65).
//!
//! Both read the level from [`LOG_VARIABLE`] when they start, with the
//! syntax of `RUST_LOG`: an overall level and, if needed, `module=level`
//! pairs separated by commas (`warn,ceiba_http=debug`). Without an overall
//! level the rest stays at `info`, so a list of modules never silences the
//! errors of the others; `off,ceiba_http=debug` shows one module alone.
//! Empty directives and spaces around them are ignored. The filter is
//! `tracing_subscriber::filter::Targets`, which parses that list without
//! regular expressions. Each event is one line on the standard error, with
//! its fields recorded as `Debug`, which escapes line breaks.
//! `CEIBA_LOG_FORMAT` selects this text format or one-line JSON at startup.
//! JSON records keep event fields at the top level and the current span under `span` (D65).

use std::ffi::OsStr;
use std::fmt;
use std::str::FromStr;

use tracing::level_filters::LevelFilter;
use tracing::{Level, Subscriber};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{Layer, Registry};

/// The variable that holds the level of the logs.
pub const LOG_VARIABLE: &str = "CEIBA_LOG";

/// The variable that holds the format of the logs.
pub const LOG_FORMAT_VARIABLE: &str = "CEIBA_LOG_FORMAT";

/// How the logs are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    /// Human-readable text, the default.
    #[default]
    Text,
    /// One JSON object per line, including the current span.
    Json,
}

impl LogFormat {
    /// The format of [`LOG_FORMAT_VARIABLE`] in the environment of the process.
    pub fn from_environment() -> Result<Self, InvalidLogFormat> {
        Self::from_os_value(std::env::var_os(LOG_FORMAT_VARIABLE).as_deref())
    }

    /// The format of the value of [`LOG_FORMAT_VARIABLE`] as the environment holds it.
    /// A value that is not valid Unicode is read lossily, so it fails its own check.
    pub fn from_os_value(value: Option<&OsStr>) -> Result<Self, InvalidLogFormat> {
        Self::from_variable(value.map(OsStr::to_string_lossy).as_deref())
    }

    /// The format of the value of [`LOG_FORMAT_VARIABLE`]. Not set, or empty, is text.
    /// Only `text` and `json` are accepted, ignoring case and surrounding spaces.
    pub fn from_variable(value: Option<&str>) -> Result<Self, InvalidLogFormat> {
        let value = value.map(str::trim).unwrap_or_default();
        if value.is_empty() || value.eq_ignore_ascii_case("text") {
            Ok(Self::Text)
        } else if value.eq_ignore_ascii_case("json") {
            Ok(Self::Json)
        } else {
            Err(InvalidLogFormat {
                value: value.to_owned(),
            })
        }
    }
}

/// The value of [`LOG_FORMAT_VARIABLE`] is not a supported log format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidLogFormat {
    value: String,
}

impl fmt::Display for InvalidLogFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{LOG_FORMAT_VARIABLE}={:?} is not valid: write text or json",
            self.value
        )
    }
}

impl std::error::Error for InvalidLogFormat {}

/// The level when [`LOG_VARIABLE`] is not set.
const DEFAULT_LEVEL: LevelFilter = LevelFilter::INFO;

/// Which logs are written: the overall level and each module's.
#[derive(Debug, Clone)]
pub struct LogFilter {
    targets: Targets,
}

impl LogFilter {
    /// The filter of [`LOG_VARIABLE`] in the environment of the process.
    pub fn from_environment() -> Result<Self, InvalidLogFilter> {
        Self::from_os_value(std::env::var_os(LOG_VARIABLE).as_deref())
    }

    /// The filter of the value of [`LOG_VARIABLE`] as the environment holds
    /// it. A value that is not valid Unicode is read lossily, so it fails
    /// its own check with a clear message instead of passing for unset.
    pub fn from_os_value(value: Option<&OsStr>) -> Result<Self, InvalidLogFilter> {
        Self::from_variable(value.map(OsStr::to_string_lossy).as_deref())
    }

    /// The filter of the value of [`LOG_VARIABLE`]. Not set, or empty, is
    /// `info`. Any other value must be a valid list, or the application
    /// does not start.
    pub fn from_variable(value: Option<&str>) -> Result<Self, InvalidLogFilter> {
        let value = value.map(str::trim).unwrap_or_default();
        if value.is_empty() {
            return Ok(Self {
                targets: Targets::new().with_default(DEFAULT_LEVEL),
            });
        }
        let invalid = || InvalidLogFilter {
            value: value.to_owned(),
        };
        // `Targets` alone would take a bare word for a module at `trace`
        // (`ruidoso`), so each directive is checked first: a level, or
        // `module=level` with a module path. A bare level replaces the
        // default, whatever its place in the list.
        let mut targets = Targets::new().with_default(DEFAULT_LEVEL);
        for directive in value
            .split(',')
            .map(str::trim)
            .filter(|directive| !directive.is_empty())
        {
            match directive.split_once('=') {
                None => {
                    targets = targets.with_default(level(directive).ok_or_else(invalid)?);
                }
                Some((module, level_text)) => {
                    let module = module.trim();
                    if !is_module_path(module) {
                        return Err(invalid());
                    }
                    targets = targets.with_target(module, level(level_text).ok_or_else(invalid)?);
                }
            }
        }
        Ok(Self { targets })
    }

    /// Whether an event of `level` from the module `target` is written.
    pub fn enables(&self, target: &str, level: Level) -> bool {
        self.targets.would_enable(target, &level)
    }
}

/// A level as `RUST_LOG` writes it: `off`, `error`, `warn`, `info`,
/// `debug` or `trace`, in any case.
fn level(text: &str) -> Option<LevelFilter> {
    let text = text.trim();
    // `LevelFilter` also reads `0` to `5`, which `CEIBA_LOG` does not
    // document.
    if text.is_empty() || text.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    LevelFilter::from_str(text).ok()
}

/// A Rust module path: `ceiba_http` or `ceiba_http::routes`.
fn is_module_path(text: &str) -> bool {
    !text.is_empty()
        && text.split("::").all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// The value of [`LOG_VARIABLE`] is not a valid list of levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidLogFilter {
    value: String,
}

impl fmt::Display for InvalidLogFilter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{LOG_VARIABLE}={:?} is not valid: write a level (off, error, warn, info, debug or trace) and, if needed, module=level pairs, separated by commas, such as \"warn,ceiba_http=debug\"",
            self.value
        )
    }
}

impl std::error::Error for InvalidLogFilter {}

/// The subscriber that writes the logs `filter` lets through to `writer`,
/// one line per event, without colours.
pub fn log_subscriber<W>(
    filter: LogFilter,
    format: LogFormat,
    writer: W,
) -> impl Subscriber + Send + Sync
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let (text, json) = match format {
        LogFormat::Text => (
            Some(
                tracing_subscriber::fmt::layer()
                    .with_writer(writer)
                    .with_ansi(false)
                    .with_filter(filter.targets),
            ),
            None,
        ),
        LogFormat::Json => (
            None,
            Some(
                tracing_subscriber::fmt::layer()
                    .json()
                    .flatten_event(true)
                    .with_current_span(true)
                    .with_span_list(false)
                    .with_writer(writer)
                    .with_filter(filter.targets),
            ),
        ),
    };
    // Optional layers keep the two formatter branches in one concrete subscriber type.
    Registry::default().with(text).with(json)
}

/// Makes [`log_subscriber`] on the standard error the one of the whole
/// process. Called once, when the application starts.
pub fn install_logs(
    filter: LogFilter,
    format: LogFormat,
) -> Result<(), tracing::subscriber::SetGlobalDefaultError> {
    tracing::subscriber::set_global_default(log_subscriber(filter, format, std::io::stderr))
}
