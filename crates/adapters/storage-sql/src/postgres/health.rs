use ceiba_kernel::{StorageHealth, StorageUnavailable};
use sqlx::PgPool;

/// A read-only health check of the main PostgreSQL pool (D65).
#[derive(Debug, Clone)]
pub struct PostgresStorageHealth {
    pool: PgPool,
}

impl PostgresStorageHealth {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl StorageHealth for PostgresStorageHealth {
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
