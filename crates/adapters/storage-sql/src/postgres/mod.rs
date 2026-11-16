//! PostgreSQL: the storage of the server, self-hosted or in the cloud.

mod account;
mod login_attempt;
mod organization;
mod password_reset;
mod project;
mod session;

use ceiba_identity::application::ports::StorageError;
use ceiba_kernel::Timestamp;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;
use time::OffsetDateTime;

pub use account::PostgresAccountRepository;
pub use login_attempt::PostgresLoginAttemptRepository;
pub use organization::PostgresOrganizationRepository;
pub use password_reset::PostgresPasswordResetRepository;
pub use project::PostgresProjectRepository;
pub use session::PostgresSessionRepository;

use crate::error::storage_error;

/// Versioned migrations of the PostgreSQL dialect, embedded in the binary.
static MIGRATOR: Migrator = sqlx::migrate!("migrations/postgres");

/// A pool of connections to a PostgreSQL database with its schema up to date.
#[derive(Debug, Clone)]
pub struct PostgresStorage {
    pool: PgPool,
}

impl PostgresStorage {
    /// Connects to the database of a `postgres://` URL and applies the
    /// pending migrations. It refuses a database whose schema is newer than
    /// the one this version knows.
    pub async fn connect(url: &str) -> Result<Self, StorageError> {
        let pool = PgPoolOptions::new()
            .connect(url)
            .await
            .map_err(storage_error)?;
        MIGRATOR.run(&pool).await.map_err(storage_error)?;
        Ok(Self { pool })
    }

    pub fn accounts(&self) -> PostgresAccountRepository {
        PostgresAccountRepository::new(self.pool.clone())
    }

    /// The login attempts of each username (E1-11). They belong to
    /// usernames, not accounts, so they refer to nothing else.
    pub fn login_attempts(&self) -> PostgresLoginAttemptRepository {
        PostgresLoginAttemptRepository::new(self.pool.clone())
    }

    /// The organizations and members of the same database as
    /// [`Self::accounts`]: founding and registering store accounts too.
    pub fn organizations(&self) -> PostgresOrganizationRepository {
        PostgresOrganizationRepository::new(self.pool.clone())
    }

    pub fn password_resets(&self) -> PostgresPasswordResetRepository {
        PostgresPasswordResetRepository::new(self.pool.clone())
    }

    /// The projects and memberships of the same database as
    /// [`Self::organizations`], whose organizations and accounts they refer
    /// to.
    pub fn projects(&self) -> PostgresProjectRepository {
        PostgresProjectRepository::new(self.pool.clone())
    }

    pub fn sessions(&self) -> PostgresSessionRepository {
        PostgresSessionRepository::new(self.pool.clone())
    }

    /// Closes every connection. Dropping the storage closes them too, but in
    /// the background; this waits until it is done.
    pub async fn close(self) {
        self.pool.close().await;
    }
}

/// Instants are stored in `timestamptz` columns, which hold an absolute
/// instant whatever the time zone of the server or the session.
fn timestamp_to_sql(timestamp: Timestamp) -> OffsetDateTime {
    OffsetDateTime::from(timestamp.as_utc_date_time())
}

fn timestamp_from_sql(instant: OffsetDateTime) -> Result<Timestamp, StorageError> {
    let millis = instant.unix_timestamp_nanos().div_euclid(1_000_000);
    let millis = i64::try_from(millis).map_err(storage_error)?;
    Timestamp::from_unix_millis(millis)
        .map_err(|_| storage_error(format!("stored instant {instant} is out of range")))
}
