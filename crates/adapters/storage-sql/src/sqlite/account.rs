use ceiba_identity::application::ports::{AccountRepository, SaveOutcome, StorageError};
use ceiba_identity::domain::{Account, AccountId, IdentityEvent, Username};
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::{timestamp_from_text, timestamp_to_text};
use crate::account_row::account_from_columns;
use crate::error::storage_error;
use crate::event_row::event_row;

type Query<'q> = sqlx::query::Query<'q, Sqlite, SqliteArguments>;

/// Accounts in the `account` table of a SQLite database, and their events in
/// `change_event`.
#[derive(Debug, Clone)]
pub struct SqliteAccountRepository {
    pool: SqlitePool,
}

impl SqliteAccountRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// After a unique violation on a new or changed account, whether another
/// account already has its username; if not, it is the email. The username
/// wins when both are, as in the other adapters. Read outside the failed
/// transaction.
pub(super) async fn username_is_taken(
    pool: &SqlitePool,
    account: &Account,
) -> Result<bool, StorageError> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM account WHERE username = ?1 AND id <> ?2)")
        .bind(account.username().as_str())
        .bind(account.id().as_id().to_string())
        .fetch_one(pool)
        .await
        .map_err(storage_error)
}

/// Binds the columns of an account, in the order of the statements below:
/// id, username, email, password_hash, credential_version, active,
/// created_at, updated_at.
fn bind_account<'q>(query: Query<'q>, account: &'q Account) -> Query<'q> {
    query
        .bind(account.id().as_id().to_string())
        .bind(account.username().as_str())
        .bind(account.email().map(|email| email.as_str()))
        .bind(account.password_hash().as_str())
        .bind(i64::from(account.credential_version()))
        .bind(account.is_active())
        .bind(timestamp_to_text(account.created_at()))
        .bind(timestamp_to_text(account.updated_at()))
}

/// Inserts a brand-new account. A unique violation means that its username
/// or its email is taken: see [`username_is_taken`].
pub(super) async fn insert_account(
    transaction: &mut Transaction<'_, Sqlite>,
    account: &Account,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(
        "INSERT INTO account
             (id, username, email, password_hash, credential_version, active, created_at,
              updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    );
    bind_account(query, account)
        .execute(&mut **transaction)
        .await
        .map(|_| ())
}

pub(super) async fn insert_events(
    transaction: &mut Transaction<'_, Sqlite>,
    events: &[IdentityEvent],
) -> Result<(), StorageError> {
    for event in events {
        let row = event_row(event);
        let occurred_at = timestamp_to_text(row.occurred_at);
        // An event is written once and never changes, so the three instants
        // are the same.
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4, ?4)",
        )
        .bind(row.id)
        .bind(row.kind)
        .bind(row.payload)
        .bind(occurred_at)
        .execute(&mut **transaction)
        .await
        .map_err(storage_error)?;
    }
    Ok(())
}

impl AccountRepository for SqliteAccountRepository {
    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id, username, email, password_hash, credential_version, active, created_at,
                    updated_at
             FROM account
             WHERE id = ?1",
        )
        .bind(id.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id, username, email, password_hash, credential_version, active, created_at,
                    updated_at
             FROM account
             WHERE username = ?1",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn save(
        &self,
        account: &Account,
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        // One statement, so check and save are atomic. A conflict on the
        // identifier is an update of that account; the other unique columns
        // are the username and the email, so a unique violation means one of
        // them is taken.
        let query = sqlx::query(
            "INSERT INTO account
                 (id, username, email, password_hash, credential_version, active, created_at,
                  updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET
                 email = excluded.email,
                 password_hash = excluded.password_hash,
                 credential_version = excluded.credential_version,
                 active = excluded.active,
                 updated_at = excluded.updated_at
             WHERE (account.credential_version = excluded.credential_version
                    AND account.password_hash = excluded.password_hash)
                OR account.credential_version = excluded.credential_version - 1",
        );
        match bind_account(query, account)
            .execute(&mut *transaction)
            .await
        {
            // The account exists but changed its password after this copy
            // was read: the update did not apply.
            Ok(result) if result.rows_affected() == 0 => return Ok(SaveOutcome::Stale),
            Ok(_) => {}
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                drop(transaction);
                return Ok(if username_is_taken(&self.pool, account).await? {
                    SaveOutcome::UsernameTaken
                } else {
                    SaveOutcome::EmailTaken
                });
            }
            Err(error) => return Err(storage_error(error)),
        }

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveOutcome::Saved)
    }

    async fn find_by_ids(&self, ids: &[AccountId]) -> Result<Vec<Account>, StorageError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        // The identifiers travel as one JSON array, so the statement has a
        // single parameter whatever their number.
        let ids: Vec<String> = ids.iter().map(|id| id.as_id().to_string()).collect();
        let rows = sqlx::query(
            "SELECT id, username, email, password_hash, credential_version, active, created_at,
                    updated_at
             FROM account
             WHERE id IN (SELECT value FROM json_each(?1))",
        )
        .bind(serde_json::Value::from(ids).to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(account_from_row).collect()
    }
}

fn account_from_row(row: &SqliteRow) -> Result<Account, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let username: String = row.try_get("username").map_err(storage_error)?;
    let email: Option<String> = row.try_get("email").map_err(storage_error)?;
    let password_hash: String = row.try_get("password_hash").map_err(storage_error)?;
    let credential_version: i64 = row.try_get("credential_version").map_err(storage_error)?;
    let active: bool = row.try_get("active").map_err(storage_error)?;
    let created_at: String = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: String = row.try_get("updated_at").map_err(storage_error)?;
    account_from_columns(
        &id,
        &username,
        email.as_deref(),
        password_hash,
        credential_version,
        active,
        timestamp_from_text(&created_at)?,
        timestamp_from_text(&updated_at)?,
    )
}
