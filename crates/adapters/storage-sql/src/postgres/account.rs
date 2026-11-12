use ceiba_identity::application::ports::{
    AccountRepository, SaveFirstOutcome, SaveOutcome, StorageError,
};
use ceiba_identity::domain::{Account, AccountId, IdentityEvent, TeamCode, Username};
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::{timestamp_from_sql, timestamp_to_sql};
use crate::account_row::{account_from_columns, server_role_to_text};
use crate::error::storage_error;
use crate::event_row::event_row;

type Query<'q> = sqlx::query::Query<'q, Postgres, PgArguments>;

/// Accounts in the `account` table of a PostgreSQL database, and their
/// events in `change_event`.
///
/// Identifiers travel as text and are cast to the native `uuid` type inside
/// the SQL, so the column is a real `uuid` without this crate depending on
/// the UUID library. The same goes for the JSON of the events.
#[derive(Debug, Clone)]
pub struct PostgresAccountRepository {
    pool: PgPool,
}

impl PostgresAccountRepository {
    /// After a unique violation, which of username and email another
    /// account already has. The username wins when both are, as in the
    /// other adapters. Read outside the failed transaction.
    async fn which_is_taken(&self, account: &Account) -> Result<SaveOutcome, StorageError> {
        let username_taken: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM account WHERE username = $1 AND id <> $2::uuid)",
        )
        .bind(account.username().as_str())
        .bind(account.id().as_id().to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(if username_taken {
            SaveOutcome::UsernameTaken
        } else {
            SaveOutcome::EmailTaken
        })
    }

    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Binds the columns of an account, in the order of the `INSERT`s below.
fn bind_account<'q>(query: Query<'q>, account: &'q Account) -> Query<'q> {
    query
        .bind(account.id().as_id().to_string())
        .bind(account.username().as_str())
        .bind(account.email().map(|email| email.as_str()))
        .bind(account.password_hash().as_str())
        .bind(i64::from(account.credential_version()))
        .bind(server_role_to_text(account.server_role()))
        .bind(account.is_active())
        .bind(timestamp_to_sql(account.created_at()))
        .bind(timestamp_to_sql(account.updated_at()))
}

pub(super) async fn insert_events(
    transaction: &mut Transaction<'_, Postgres>,
    events: &[IdentityEvent],
) -> Result<(), StorageError> {
    for event in events {
        let row = event_row(event);
        // An event is written once and never changes, so the three instants
        // are the same.
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES ($1::uuid, $2, $3::jsonb, $4, $4, $4)",
        )
        .bind(row.id)
        .bind(row.kind)
        .bind(row.payload)
        .bind(timestamp_to_sql(row.occurred_at))
        .execute(&mut **transaction)
        .await
        .map_err(storage_error)?;
    }
    Ok(())
}

impl AccountRepository for PostgresAccountRepository {
    async fn count(&self) -> Result<u64, StorageError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account")
            .fetch_one(&self.pool)
            .await
            .map_err(storage_error)?;
        u64::try_from(count).map_err(storage_error)
    }

    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, username, email, password_hash, credential_version, server_role,
                    active,
                    created_at, updated_at
             FROM account
             WHERE id = $1::uuid",
        )
        .bind(id.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn find_by_username(&self, username: &Username) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, username, email, password_hash, credential_version, server_role,
                    active,
                    created_at, updated_at
             FROM account
             WHERE username = $1",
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
        // When two accounts with one username arrive together, the second
        // waits on the unique index until the first commits, then fails.
        let query = sqlx::query(
            "INSERT INTO account
                 (id, username, email, password_hash, credential_version, server_role, active,
                  created_at, updated_at)
             VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (id) DO UPDATE SET
                 email = excluded.email,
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
                drop(transaction);
                return self.which_is_taken(account).await;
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

        // PostgreSQL lets several transactions write at once, and each one
        // would see the table empty. This lock makes every other writer of
        // `account` wait until this transaction ends, so the emptiness check
        // below cannot go stale. Readers are not blocked. Creating the first
        // account happens once per server, so the wait costs nothing.
        sqlx::query("LOCK TABLE account IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;

        let query = sqlx::query(
            "INSERT INTO account
                 (id, username, email, password_hash, credential_version, server_role, active,
                  created_at, updated_at)
             SELECT $1::uuid, $2, $3, $4, $5, $6, $7, $8, $9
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
             VALUES (1, $1, $2, $2)",
        )
        .bind(team_code.to_string())
        .bind(timestamp_to_sql(account.created_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveFirstOutcome::Saved)
    }

    async fn list(&self) -> Result<Vec<Account>, StorageError> {
        let rows = sqlx::query(
            "SELECT id::text AS id, username, email, password_hash, credential_version, server_role,
                    active, created_at, updated_at
             FROM account",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(account_from_row).collect()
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

fn account_from_row(row: &PgRow) -> Result<Account, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let username: String = row.try_get("username").map_err(storage_error)?;
    let email: Option<String> = row.try_get("email").map_err(storage_error)?;
    let password_hash: String = row.try_get("password_hash").map_err(storage_error)?;
    let credential_version: i64 = row.try_get("credential_version").map_err(storage_error)?;
    let server_role: String = row.try_get("server_role").map_err(storage_error)?;
    let active: bool = row.try_get("active").map_err(storage_error)?;
    let created_at: OffsetDateTime = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: OffsetDateTime = row.try_get("updated_at").map_err(storage_error)?;
    account_from_columns(
        &id,
        &username,
        email.as_deref(),
        password_hash,
        credential_version,
        &server_role,
        active,
        timestamp_from_sql(created_at)?,
        timestamp_from_sql(updated_at)?,
    )
}
