//! The server (E13-3, D27): the composition root that wires PostgreSQL, the
//! security adapters and the HTTP API, and runs them.
//!
//! No business logic lives here: only configuration, wiring and process
//! concerns (listening, housekeeping, shutdown). Everything testable is in
//! this library; `main` only reads the environment, builds the runtime and
//! calls [`run`].
//!
//! Layout:
//!
//! - `backup`: the files of the backups and the daily ones (E13-4).
//! - `config`: the environment variables, parsed by one pure function.
//! - `ceiba-wiring`: the shared, engine-generic implementations of the
//!   ports, password hasher and event delivery.
//!
//! The bridges between modules live in `ceiba-integration` (D30) and are
//! re-exported from here.

mod backup;
mod config;

use std::fmt;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use ceiba_email::application::ports::{MailError, Mailer as _};
use ceiba_email::domain::trial;
use ceiba_http::HttpConfig;
use ceiba_identity::application::ports::StorageError;
use ceiba_identity::application::{
    ForgetEndedAccessTokens, ForgetEndedPasswordResets, ForgetEndedSessions,
    ForgetIdleLoginAttempts, ForgetUnusedKnownDevices,
};
use ceiba_identity::domain::LoginThrottlePolicy;
use ceiba_kernel::{Clock as _, SystemClock};
use ceiba_storage_sql::UndoMigrationError;
use ceiba_storage_sql::postgres::{BackupError, PostgresStorage};
use ceiba_wiring::{
    BackupWriter as _, BuiltIn, backup_name, prepare_backup_dir, spawn_daily_backups, spawn_email,
    spawn_github_sync, take_backup,
};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use backup::PostgresBackup;
pub use ceiba_integration::{
    IdentityOrganizationAccess, ORGANIZATION_STANDING, OrganizationStandingReaction,
};
pub use ceiba_wiring::{
    DELIVERY_INTERVAL, DeliveryWaker, ReportingHandler, WebInterface, YieldingPasswordHasher,
};
pub use config::{
    AI_API_URL, ALLOWED_ORIGINS, ATTACHMENTS_MAX_MIB, BACKUP_DIR, BACKUP_KEEP, CLIENT_IP_HEADER,
    ConfigError, DATABASE_URL, DEFAULT_LISTEN, DatabaseUrl, GITHUB_API_URL, GITHUB_SYNC_MINUTES,
    INSECURE_COOKIES, LISTEN, MAIL_FROM, MAX_OWNED_ORGANIZATIONS, MAX_PASSWORD_CHECKS,
    METRICS_TOKEN, MailConfig, PUBLIC_URL, SECRET_KEY, SMTP_URL, ServerConfig, WEB_DIR,
    config_from,
};

/// The server's ports use PostgreSQL, the server's only storage engine (D5).
pub type ServerPorts = ceiba_wiring::Ports<PostgresStorage, BuiltIn>;

/// Starts the shared event delivery on the server's storage; its failures
/// go to the logs (D64).
pub fn spawn_event_delivery(storage: &PostgresStorage, waker: DeliveryWaker) -> JoinHandle<()> {
    ceiba_wiring::spawn_event_delivery(storage, waker)
}

/// The name the server gives itself in its logs (D64).
pub const SERVICE_NAME: &str = "ceiba-server";

/// The limit per account (E1-11, D28). The housekeeping must use the same
/// policy as `LogIn`, since it says when a record is old.
const LOGIN_THROTTLE: LoginThrottlePolicy = LoginThrottlePolicy::standard();

/// How often the idle login attempts are forgotten (D28).
pub const HOUSEKEEPING_INTERVAL: Duration = Duration::from_secs(10 * 60);

/// The adapter's configuration for this server's configuration.
pub fn http_config(config: &ServerConfig) -> HttpConfig {
    let defaults = HttpConfig::default();
    HttpConfig {
        secure_cookies: config.secure_cookies,
        allowed_origins: config.allowed_origins.clone(),
        login_throttle: LOGIN_THROTTLE,
        client_address_header: config.client_ip_header.clone(),
        max_password_checks: config
            .max_password_checks
            .map_or(defaults.max_password_checks, std::num::NonZeroUsize::get),
        metrics_token: config.metrics_token.clone(),
        attachment_bytes_per_organization: config
            .attachment_bytes_per_organization
            .or(defaults.attachment_bytes_per_organization),
        max_owned_organizations: config
            .max_owned_organizations
            .unwrap_or(defaults.max_owned_organizations),
        ..defaults
    }
}

/// The API of the server on `storage`. Every event a use case publishes
/// wakes `waker`, the one [`spawn_event_delivery`] waits on.
///
/// Serve it with `into_make_service_with_connect_info::<SocketAddr>()`, as
/// [`serve`] does: the limit per client address reads the connection's
/// address from there.
///
/// With `interface`, the same router also serves the web interface (D31).
pub fn app(
    storage: &PostgresStorage,
    config: &ServerConfig,
    waker: DeliveryWaker,
    interface: Option<WebInterface>,
) -> Router {
    let api = ceiba_http::router(
        Arc::new(
            ServerPorts::with_github(
                storage,
                waker,
                config.outside.clone(),
                config.github.clone(),
            )
            .sending_email(config.mail.is_some()),
        ),
        http_config(config),
    );
    match interface {
        Some(interface) => api.layer(axum::middleware::from_fn_with_state(
            interface,
            ceiba_wiring::serve_interface,
        )),
        None => api,
    }
}

/// Forgets the idle login attempts, the known devices unused for a year, and
/// the sessions and codes to reset a password that ended 90 days ago (D67),
/// now and every [`HOUSEKEEPING_INTERVAL`] after (D28). A failure is reported and the
/// next run tries again: it never stops the server.
pub fn spawn_housekeeping(storage: &PostgresStorage) -> JoinHandle<()> {
    let attempts = storage.login_attempts();
    let devices = storage.known_devices();
    let sessions = storage.sessions();
    let resets = storage.password_resets();
    let access_tokens = storage.access_tokens();
    tokio::spawn(async move {
        let mut every = tokio::time::interval(HOUSEKEEPING_INTERVAL);
        // After a pause (a suspended machine), one run is enough.
        every.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            let forgotten = ForgetIdleLoginAttempts::new(&attempts, &SystemClock, LOGIN_THROTTLE)
                .execute()
                .await;
            if let Err(error) = forgotten {
                tracing::error!(
                    error.message = %error.message,
                    "forgetting idle login attempts failed"
                );
            }
            // Independent of the attempts: one failing never skips the other.
            if let Err(error) = ForgetUnusedKnownDevices::new(&devices, &SystemClock)
                .execute()
                .await
            {
                tracing::error!(
                    error.message = %error.message,
                    "forgetting unused known devices failed"
                );
            }
            if let Err(error) = ForgetEndedSessions::new(&sessions, &SystemClock)
                .execute()
                .await
            {
                tracing::error!(
                    error.message = %error.message,
                    "forgetting ended sessions failed"
                );
            }
            if let Err(error) = ForgetEndedPasswordResets::new(&resets, &SystemClock)
                .execute()
                .await
            {
                tracing::error!(
                    error.message = %error.message,
                    "forgetting ended password resets failed"
                );
            }
            if let Err(error) = ForgetEndedAccessTokens::new(&access_tokens, &SystemClock)
                .execute()
                .await
            {
                tracing::error!(
                    error.message = %error.message,
                    "forgetting ended access tokens failed"
                );
            }
        }
    })
}

/// Serves the API on `listener`, with the housekeeping and the delivery of
/// events (D29), what asks GitHub (E12-3) and what sends the emails (E15-2)
/// running beside it, until `shutdown` completes; then lets the requests in
/// flight finish.
///
/// Fails at once if `CEIBA_WEB_DIR` holds no built interface, or if the
/// daily backups (E13-4) cannot be written to `CEIBA_BACKUP_DIR`.
pub async fn serve(
    listener: TcpListener,
    storage: &PostgresStorage,
    config: &ServerConfig,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    let interface = config
        .web_dir
        .as_deref()
        .map(WebInterface::open)
        .transpose()?;
    let backups = match &config.backup_dir {
        Some(dir) => {
            prepare_backup_dir(dir)?;
            Some(spawn_daily_backups(
                PostgresBackup(config.database_url.clone()),
                dir.clone(),
                config.backup_keep,
                |_| {},
            ))
        }
        None => {
            tracing::warn!("no daily backups: {BACKUP_DIR} is not set");
            None
        }
    };
    let housekeeping = spawn_housekeeping(storage);
    let waker = DeliveryWaker::new();
    let delivery = spawn_event_delivery(storage, waker.clone());
    let github = spawn_github_sync(
        storage,
        config.github.clone(),
        config.outside.github.clone(),
    );
    let email = config
        .mail
        .clone()
        .map(|mail| spawn_email(storage, waker.clone(), mail.mailer, mail.public_url));
    let served = axum::serve(
        listener,
        app(storage, config, waker, interface).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await;
    if let Some(backups) = backups {
        backups.abort();
    }
    housekeeping.abort();
    delivery.abort();
    github.abort();
    if let Some(email) = email {
        email.abort();
    }
    served
}

/// Why the server stopped with an error.
#[derive(Debug)]
pub enum ServerError {
    /// Connecting to the database or migrating it failed. The detail comes
    /// from the driver and never holds the URL.
    Database(StorageError),
    Listen {
        address: SocketAddr,
        error: io::Error,
    },
    /// `CEIBA_WEB_DIR` holds no built interface.
    WebDir(io::Error),
    Serve(io::Error),
    /// `undo-migration` changed nothing.
    UndoMigration(UndoMigrationError),
    /// `CEIBA_BACKUP_DIR` cannot be written to.
    BackupDir(io::Error),
    /// `backup` left no backup.
    Backup(BackupError),
    /// `restore` did not restore it.
    Restore(BackupError),
    /// `test-email` without `CEIBA_SMTP_URL`.
    NoMail,
    /// `test-email` sent nothing.
    Mail(MailError),
}

impl fmt::Display for ServerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(
                formatter,
                "cannot open the database of {DATABASE_URL}: {}",
                error.message
            ),
            Self::Listen { address, error } => {
                write!(formatter, "cannot listen on {address}: {error}")
            }
            Self::WebDir(error) => write!(
                formatter,
                "{WEB_DIR} must be the directory of the built web interface \
                 (trunk build --release in apps/web): {error}"
            ),
            Self::Serve(error) => write!(formatter, "the server stopped: {error}"),
            Self::UndoMigration(error) => write!(formatter, "nothing was undone: {error}"),
            Self::BackupDir(error) => write!(
                formatter,
                "{BACKUP_DIR} must be a directory the server can write to: {error}"
            ),
            Self::Backup(error) => write!(formatter, "no backup was made: {error}"),
            Self::Restore(error) => write!(formatter, "the backup was not restored: {error}"),
            Self::NoMail => write!(formatter, "no email was sent: {SMTP_URL} is not set"),
            Self::Mail(MailError::Refused(why)) => {
                write!(formatter, "the mail server refused the email: {why}")
            }
            Self::Mail(MailError::Unavailable(why)) => {
                write!(formatter, "the mail server did not take the email: {why}")
            }
        }
    }
}

impl std::error::Error for ServerError {}

/// What `ceiba-server` was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// No arguments: migrate the database and serve.
    Serve,
    /// `undo-migration <number>`: undo that migration, the latest one
    /// applied, so that the release before it opens the database again
    /// (see “Upgrading and rolling back” in `docs/architecture.md`).
    UndoMigration(i64),
    /// `backup [file]`: back up the database now, while the server works
    /// (E13-4), to a new file; without one, to `CEIBA_BACKUP_DIR`.
    Backup(Option<PathBuf>),
    /// `restore <file>`: restore a backup into an empty database.
    Restore(PathBuf),
    /// `test-email <address>`: send an email there, to see that it can
    /// (E15-1).
    TestEmail(String),
}

/// The command of the arguments after the program name.
pub fn command_from(args: &[String]) -> Result<Command, String> {
    match args {
        [] => Ok(Command::Serve),
        [name, version] if name == "undo-migration" => version
            .parse::<i64>()
            .ok()
            .filter(|version| *version > 0)
            .map(Command::UndoMigration)
            .ok_or_else(|| format!("{version:?} is not the number of a migration")),
        [name] if name == "backup" => Ok(Command::Backup(None)),
        [name, file] if name == "backup" => Ok(Command::Backup(Some(file.into()))),
        [name, file] if name == "restore" => Ok(Command::Restore(file.into())),
        [name, address] if name == "test-email" => Ok(Command::TestEmail(address.clone())),
        _ => Err(
            "usage: ceiba-server [undo-migration <number> | backup [file] | \
             restore <file> | test-email <address>]"
                .to_owned(),
        ),
    }
}

/// Undoes a migration of the database of the configuration, without
/// migrating it first. Every instance of the server must be stopped before.
pub async fn undo_migration(config: &ServerConfig, version: i64) -> Result<(), ServerError> {
    PostgresStorage::undo_migration(config.database_url.expose(), version)
        .await
        .map_err(ServerError::UndoMigration)?;
    // The answer of a command run by hand, not a log: it is written
    // whatever the level of the logs.
    println!("ceiba-server: migration {version} undone");
    tracing::info!(migration = version, "migration undone");
    Ok(())
}

/// Backs up the database of the configuration to `file`, which must not
/// exist, or to a new file of `CEIBA_BACKUP_DIR` that the daily backups
/// never delete.
pub async fn back_up(config: &ServerConfig, file: Option<PathBuf>) -> Result<(), ServerError> {
    let file = match (file, &config.backup_dir) {
        (Some(file), _) => file,
        (None, Some(dir)) => {
            prepare_backup_dir(dir).map_err(ServerError::BackupDir)?;
            dir.join(backup_name(
                "manual",
                PostgresBackup::EXTENSION,
                SystemClock.now(),
            ))
        }
        (None, None) => {
            return Err(ServerError::Backup(BackupError::Io(io::Error::other(
                format!("name a file, or set {BACKUP_DIR}"),
            ))));
        }
    };
    let taken = take_backup(&PostgresBackup(config.database_url.clone()), &file)
        .await
        .map_err(ServerError::Backup)?;
    println!(
        "ceiba-server: backup of {} rows in {}",
        taken.rows,
        file.display()
    );
    Ok(())
}

/// Restores the backup of `file` into the database of the configuration,
/// which must be empty.
pub async fn restore(config: &ServerConfig, file: &Path) -> Result<(), ServerError> {
    let restored = backup::restore(&config.database_url, file)
        .await
        .map_err(ServerError::Restore)?;
    println!(
        "ceiba-server: {} rows restored from {}",
        restored.rows,
        file.display()
    );
    Ok(())
}

/// Sends an email to `address` with the mail server of the configuration.
pub async fn test_email(config: &ServerConfig, address: &str) -> Result<(), ServerError> {
    let mail = config.mail.as_ref().ok_or(ServerError::NoMail)?;
    mail.mailer
        .send(&trial(address, &mail.public_url))
        .await
        .map_err(ServerError::Mail)?;
    println!("ceiba-server: the mail server took the email");
    Ok(())
}

/// Connects to the database (applying its pending migrations), listens and
/// serves until Ctrl-C or, on Unix, SIGTERM.
///
/// Must run on a multi-threaded runtime: see [`YieldingPasswordHasher`].
pub async fn run(config: ServerConfig) -> Result<(), ServerError> {
    // Before anything else: a wrong directory is a mistake to fix now.
    if let Some(dir) = &config.web_dir {
        WebInterface::open(dir).map_err(ServerError::WebDir)?;
    }
    if let Some(dir) = &config.backup_dir {
        prepare_backup_dir(dir).map_err(ServerError::BackupDir)?;
    }
    let storage = PostgresStorage::connect(config.database_url.expose())
        .await
        .map_err(ServerError::Database)?
        .with_plugins(config.plugins.clone());
    let listener = TcpListener::bind(config.listen)
        .await
        .map_err(|error| ServerError::Listen {
            address: config.listen,
            error,
        })?;
    let address = listener.local_addr().map_err(ServerError::Serve)?;
    tracing::info!(
        service.name = SERVICE_NAME,
        service.version = env!("CARGO_PKG_VERSION"),
        server.address = %address,
        web_dir = config.web_dir.as_ref().map(|dir| tracing::field::debug(dir.display())),
        "listening"
    );
    let served = serve(listener, &storage, &config, shutdown_signal()).await;
    storage.close().await;
    served.map_err(ServerError::Serve)?;
    tracing::info!(service.name = SERVICE_NAME, "stopped");
    Ok(())
}

/// Completes on Ctrl-C or, on Unix, SIGTERM (what `docker stop` and
/// systemd send). A signal that cannot be listened to is reported and
/// ignored, so the other one still works.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(error.message = %error, "cannot listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => {
                terminate.recv().await;
            }
            Err(error) => {
                tracing::error!(error.message = %error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn no_arguments_serve() {
        assert_eq!(command_from(&args(&[])), Ok(Command::Serve));
    }

    #[test]
    fn undo_migration_takes_its_number() {
        assert_eq!(
            command_from(&args(&["undo-migration", "21"])),
            Ok(Command::UndoMigration(21))
        );
        assert_eq!(
            command_from(&args(&["undo-migration", "0021"])),
            Ok(Command::UndoMigration(21))
        );
    }

    #[test]
    fn backup_and_restore_take_their_file() {
        assert_eq!(command_from(&args(&["backup"])), Ok(Command::Backup(None)));
        assert_eq!(
            command_from(&args(&["backup", "a.gz"])),
            Ok(Command::Backup(Some("a.gz".into())))
        );
        assert_eq!(
            command_from(&args(&["restore", "a.gz"])),
            Ok(Command::Restore("a.gz".into()))
        );
    }

    #[test]
    fn test_email_takes_an_address() {
        assert_eq!(
            command_from(&args(&["test-email", "ana@example.com"])),
            Ok(Command::TestEmail("ana@example.com".to_owned()))
        );
        assert!(command_from(&args(&["test-email"])).is_err());
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(command_from(&args(&["restore"])).is_err());
        assert!(command_from(&args(&["undo-migration"])).is_err());
        assert!(command_from(&args(&["undo-migration", "x"])).is_err());
        assert!(command_from(&args(&["undo-migration", "0"])).is_err());
        assert!(command_from(&args(&["serve"])).is_err());
    }
}
