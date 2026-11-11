use ceiba_identity::application::ports::{
    AccountRepository, SaveFirstOutcome, SaveOutcome, StorageError,
};
use ceiba_identity::domain::{Account, Username};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::account_row::{account_from_columns, server_role_to_text};
use crate::error::storage_error;

/// Accounts in the `account` table of a SQLite database.
#[derive(Debug, Clone)]
pub struct SqliteAccountRepository {
    pool: SqlitePool,
}

impl SqliteAccountRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl AccountRepository for SqliteAccountRepository {
    async fn count(&self) -> Result<u64, StorageError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account")
            .fetch_one(&self.pool)
            .await
            .map_err(storage_error)?;
        u64::try_from(count).map_err(storage_error)
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, server_role, active
             FROM account
             WHERE username = ?1",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn save(&self, account: &Account) -> Result<SaveOutcome, StorageError> {
        // One statement, so check and save are atomic. A conflict on the
        // identifier is an update of that account; the only other unique
        // column is the username, so a unique violation means it is taken.
        let result = sqlx::query(
            "INSERT INTO account (id, username, password_hash, server_role, active)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET
                 password_hash = excluded.password_hash,
                 server_role = excluded.server_role,
                 active = excluded.active",
        )
        .bind(account.id().as_id().to_string())
        .bind(account.username().as_str())
        .bind(account.password_hash().as_str())
        .bind(server_role_to_text(account.server_role()))
        .bind(account.is_active())
        .execute(&self.pool)
        .await;

        match result {
            Ok(_) => Ok(SaveOutcome::Saved),
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                Ok(SaveOutcome::UsernameTaken)
            }
            Err(error) => Err(storage_error(error)),
        }
    }

    async fn save_first(&self, account: &Account) -> Result<SaveFirstOutcome, StorageError> {
        // One statement, so check and save are atomic: SQLite lets a single
        // writer in at a time, and the second one finds the table non-empty.
        let result = sqlx::query(
            "INSERT INTO account (id, username, password_hash, server_role, active)
             SELECT ?1, ?2, ?3, ?4, ?5
             WHERE NOT EXISTS (SELECT 1 FROM account)",
        )
        .bind(account.id().as_id().to_string())
        .bind(account.username().as_str())
        .bind(account.password_hash().as_str())
        .bind(server_role_to_text(account.server_role()))
        .bind(account.is_active())
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;

        Ok(if result.rows_affected() == 1 {
            SaveFirstOutcome::Saved
        } else {
            SaveFirstOutcome::NotFirst
        })
    }
}

fn account_from_row(row: &SqliteRow) -> Result<Account, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let username: String = row.try_get("username").map_err(storage_error)?;
    let password_hash: String = row.try_get("password_hash").map_err(storage_error)?;
    let server_role: String = row.try_get("server_role").map_err(storage_error)?;
    let active: bool = row.try_get("active").map_err(storage_error)?;
    account_from_columns(&id, &username, password_hash, &server_role, active)
}
