//! PostgreSQL: the storage of the server, self-hosted or in the cloud.

mod account;

use ceiba_identity::application::ports::StorageError;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;

pub use account::PostgresAccountRepository;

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

    /// Closes every connection. Dropping the storage closes them too, but in
    /// the background; this waits until it is done.
    pub async fn close(self) {
        self.pool.close().await;
    }
}
