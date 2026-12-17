use ceiba_kernel::{StorageHealth, StorageUnavailable};
use sqlx::SqlitePool;

/// A read-only health check of the main SQLite pool (D65).
#[derive(Debug, Clone)]
pub struct SqliteStorageHealth {
    pool: SqlitePool,
}

impl SqliteStorageHealth {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl StorageHealth for SqliteStorageHealth {
    async fn check(&self) -> Result<(), StorageUnavailable> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|error| StorageUnavailable {
                message: error.to_string(),
            })
    }
}
