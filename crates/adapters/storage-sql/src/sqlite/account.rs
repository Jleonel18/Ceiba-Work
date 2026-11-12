use ceiba_identity::application::ports::{
    AccountRepository, SaveFirstOutcome, SaveOutcome, StorageError,
};
use ceiba_identity::domain::{Account, AccountId, IdentityEvent, TeamCode, Username};
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::{timestamp_from_text, timestamp_to_text};
use crate::account_row::{account_from_columns, server_role_to_text};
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

/// Binds the columns of an account, in the order of the `INSERT`s below.
fn bind_account<'q>(query: Query<'q>, account: &'q Account) -> Query<'q> {
    query
        .bind(account.id().as_id().to_string())
        .bind(account.username().as_str())
        .bind(account.password_hash().as_str())
        .bind(i64::from(account.credential_version()))
        .bind(server_role_to_text(account.server_role()))
        .bind(account.is_active())
        .bind(timestamp_to_text(account.created_at()))
        .bind(timestamp_to_text(account.updated_at()))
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
    async fn count(&self) -> Result<u64, StorageError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account")
            .fetch_one(&self.pool)
            .await
            .map_err(storage_error)?;
        u64::try_from(count).map_err(storage_error)
    }

    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, credential_version, server_role, active,
                    created_at, updated_at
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
            "SELECT id, username, password_hash, credential_version, server_role, active,
                    created_at, updated_at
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
        // identifier is an update of that account; the only other unique
        // column is the username, so a unique violation means it is taken.
        let query = sqlx::query(
            "INSERT INTO account
                 (id, username, password_hash, credential_version, server_role, active,
                  created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET
                 password_hash = excluded.password_hash,
                 credential_version = excluded.credential_version,
                 server_role = excluded.server_role,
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
                return Ok(SaveOutcome::UsernameTaken);
            }
            Err(error) => return Err(storage_error(error)),
        }

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveOutcome::Saved)
    }

    async fn save_first(
        &self,
        account: &Account,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<SaveFirstOutcome, StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        // One statement, so check and save are atomic: SQLite lets a single
        // writer in at a time, and the second one finds the table non-empty.
        let query = sqlx::query(
            "INSERT INTO account
                 (id, username, password_hash, credential_version, server_role, active,
                  created_at, updated_at)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8
             WHERE NOT EXISTS (SELECT 1 FROM account)",
        );
        let result = bind_account(query, account)
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        if result.rows_affected() == 0 {
            return Ok(SaveFirstOutcome::NotFirst);
        }

        // The single row of settings is born with the first account.
        sqlx::query(
            "INSERT INTO instance_settings (id, team_code, created_at, updated_at)
             VALUES (1, ?1, ?2, ?2)",
        )
        .bind(team_code.to_string())
        .bind(timestamp_to_text(account.created_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveFirstOutcome::Saved)
    }

    async fn team_code(&self) -> Result<Option<TeamCode>, StorageError> {
        let stored: Option<String> =
            sqlx::query_scalar("SELECT team_code FROM instance_settings WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(storage_error)?;
        stored
            .map(|text| {
                TeamCode::parse(&text).map_err(|_| storage_error("stored team code is not valid"))
            })
            .transpose()
    }
}

fn account_from_row(row: &SqliteRow) -> Result<Account, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let username: String = row.try_get("username").map_err(storage_error)?;
    let password_hash: String = row.try_get("password_hash").map_err(storage_error)?;
    let credential_version: i64 = row.try_get("credential_version").map_err(storage_error)?;
    let server_role: String = row.try_get("server_role").map_err(storage_error)?;
    let active: bool = row.try_get("active").map_err(storage_error)?;
    let created_at: String = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: String = row.try_get("updated_at").map_err(storage_error)?;
    account_from_columns(
        &id,
        &username,
        password_hash,
        credential_version,
        &server_role,
        active,
        timestamp_from_text(&created_at)?,
        timestamp_from_text(&updated_at)?,
    )
}
