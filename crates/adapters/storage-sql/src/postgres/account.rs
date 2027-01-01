use ceiba_identity::application::ports::{AccountRepository, SaveOutcome, StorageError};
use ceiba_identity::domain::{Account, AccountId, IdentityEvent, OrganizationMember, Username};
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::{timestamp_from_sql, timestamp_to_sql};
use crate::account_row::{account_from_columns, ensure_memberships_of, may_reset_password};
use crate::error::storage_error;
use crate::event_row::{EventRow, event_row};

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
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// After a unique violation on a new or changed account, whether another
/// account already has its username; if not, it is the email. The username
/// wins when both are, as in the other adapters. Read outside the failed
/// transaction.
pub(super) async fn username_is_taken(
    pool: &PgPool,
    account: &Account,
) -> Result<bool, StorageError> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM account WHERE username = $1 AND id <> $2::uuid)",
    )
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
        .bind(account.password_hash().map(|hash| hash.as_str()))
        .bind(i64::from(account.credential_version()))
        .bind(account.is_active())
        .bind(timestamp_to_sql(account.created_at()))
        .bind(timestamp_to_sql(account.updated_at()))
}

/// Inserts a brand-new account. A unique violation means that its username
/// or its email is taken: see [`username_is_taken`].
pub(super) async fn insert_account(
    transaction: &mut Transaction<'_, Postgres>,
    account: &Account,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(
        "INSERT INTO account
             (id, username, email, password_hash, credential_version, active, created_at,
              updated_at)
         VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, $8)",
    );
    bind_account(query, account)
        .execute(&mut **transaction)
        .await
        .map(|_| ())
}

pub(super) async fn insert_events(
    transaction: &mut Transaction<'_, Postgres>,
    events: &[IdentityEvent],
) -> Result<(), StorageError> {
    for event in events {
        insert_event_row(transaction, event_row(event))
            .await
            .map_err(storage_error)?;
    }
    Ok(())
}

/// Appends one event to `change_event`, whatever module it comes from.
pub(super) async fn insert_event_row(
    transaction: &mut Transaction<'_, Postgres>,
    row: EventRow,
) -> Result<(), sqlx::Error> {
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
    .await?;
    Ok(())
}

/// Locks the account row as its own update does, after the member rows: an
/// account joining another organization (E18-2) holds it for share while it
/// adds the member row, which is not there yet to be locked.
async fn lock_account(
    transaction: &mut Transaction<'_, Postgres>,
    account: &Account,
) -> Result<(), StorageError> {
    sqlx::query("SELECT 1 FROM account WHERE id = $1::uuid FOR NO KEY UPDATE")
        .bind(account.id().as_id().to_string())
        .execute(&mut **transaction)
        .await
        .map_err(storage_error)?;
    Ok(())
}

/// Saves the changes of a stored account with its events, as
/// [`AccountRepository::save`], and commits. Returning before that rolls
/// everything back.
async fn update_account(
    mut transaction: Transaction<'_, Postgres>,
    account: &Account,
    events: &[IdentityEvent],
) -> Result<SaveOutcome, StorageError> {
    // One statement, so check and save are atomic: only the stored
    // account with the same password, or one version behind, is
    // updated. An account that is not stored is never created here. The
    // only other unique column it writes is the email.
    let result = sqlx::query(
        "UPDATE account
         SET email = $2, password_hash = $3, credential_version = $4, active = $5,
             updated_at = $6
         WHERE id = $1::uuid
           AND ((credential_version = $4 AND password_hash IS NOT DISTINCT FROM $3)
                OR credential_version = $4 - 1)",
    )
    .bind(account.id().as_id().to_string())
    .bind(account.email().map(|email| email.as_str()))
    .bind(account.password_hash().map(|hash| hash.as_str()))
    .bind(i64::from(account.credential_version()))
    .bind(account.is_active())
    .bind(timestamp_to_sql(account.updated_at()))
    .execute(&mut *transaction)
    .await;
    match result {
        // The account changed its password after this copy was read, or
        // it is not stored: nothing was updated.
        Ok(result) if result.rows_affected() == 0 => return Ok(SaveOutcome::Stale),
        Ok(_) => {}
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Ok(SaveOutcome::EmailTaken);
        }
        Err(error) => return Err(storage_error(error)),
    }

    insert_events(&mut transaction, events).await?;
    transaction.commit().await.map_err(storage_error)?;
    Ok(SaveOutcome::Saved)
}

impl AccountRepository for PostgresAccountRepository {
    async fn find_by_id(&self, id: AccountId) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, username, email, password_hash, credential_version, active,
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
            "SELECT id::text AS id, username, email, password_hash, credential_version, active,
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
        let transaction = self.pool.begin().await.map_err(storage_error)?;
        update_account(transaction, account, events).await
    }

    async fn save_password_reset(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The member rows of the account first and its account row after: the
        // lock order of `actor_unchanged`. A handover of the ownership to
        // this person (E18-5) locks the same member row, so it waits for this
        // transaction, or this one waits for it and reads the new role.
        sqlx::query(
            "SELECT 1 FROM organization_member
             WHERE account_id = $1::uuid
             ORDER BY organization_id
             FOR SHARE",
        )
        .bind(account.id().as_id().to_string())
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        lock_account(&mut transaction, account).await?;
        // Read with everything locked: a membership added while this waited
        // for the account is seen (E18-2).
        let stored: Vec<(String, String, bool, bool)> = sqlx::query_as(
            "SELECT organization_id::text, role, expelled_at IS NOT NULL, left_at IS NOT NULL
             FROM organization_member WHERE account_id = $1::uuid",
        )
        .bind(account.id().as_id().to_string())
        .fetch_all(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if !may_reset_password(&stored, memberships) {
            return Ok(SaveOutcome::Stale);
        }
        update_account(transaction, account, events).await
    }

    async fn save_activation(
        &self,
        account: &Account,
        memberships: &[OrganizationMember],
        events: &[IdentityEvent],
    ) -> Result<SaveOutcome, StorageError> {
        ensure_memberships_of(account, memberships)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The member rows first and the account after, in the same order as
        // `save_password_reset`: a handover of the ownership to this person
        // waits for this transaction, or this one waits for it and finds
        // the revision moved.
        sqlx::query(
            "SELECT 1 FROM organization_member
             WHERE account_id = $1::uuid
             ORDER BY organization_id
             FOR UPDATE",
        )
        .bind(account.id().as_id().to_string())
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        lock_account(&mut transaction, account).await?;
        // Counted with everything locked: joining another organization at
        // that moment (E18-2) is seen here, or waits and finds the account
        // deactivated.
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM organization_member WHERE account_id = $1::uuid",
        )
        .bind(account.id().as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if usize::try_from(count) != Ok(memberships.len()) {
            return Ok(SaveOutcome::Stale);
        }
        for member in memberships {
            let result = sqlx::query(
                "UPDATE organization_member SET revision = $3, updated_at = $4
                 WHERE organization_id = $1::uuid AND account_id = $2::uuid
                   AND revision = $3 - 1",
            )
            .bind(member.organization_id().as_id().to_string())
            .bind(member.account_id().as_id().to_string())
            .bind(i64::from(member.revision()))
            .bind(timestamp_to_sql(member.updated_at()))
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
            if result.rows_affected() == 0 {
                return Ok(SaveOutcome::Stale);
            }
        }
        update_account(transaction, account, events).await
    }

    async fn find_by_ids(&self, ids: &[AccountId]) -> Result<Vec<Account>, StorageError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<String> = ids.iter().map(|id| id.as_id().to_string()).collect();
        let rows = sqlx::query(
            "SELECT id::text AS id, username, email, password_hash, credential_version, active,
                    created_at, updated_at
             FROM account
             WHERE id = ANY($1::uuid[])",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(account_from_row).collect()
    }

    async fn find_local(&self) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, username, email, password_hash, credential_version, active,
                    created_at, updated_at
             FROM account
             WHERE password_hash IS NULL
             ORDER BY created_at, id
             LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(account_from_row).transpose()
    }
}

fn account_from_row(row: &PgRow) -> Result<Account, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let username: String = row.try_get("username").map_err(storage_error)?;
    let email: Option<String> = row.try_get("email").map_err(storage_error)?;
    let password_hash: Option<String> = row.try_get("password_hash").map_err(storage_error)?;
    let credential_version: i64 = row.try_get("credential_version").map_err(storage_error)?;
    let active: bool = row.try_get("active").map_err(storage_error)?;
    let created_at: OffsetDateTime = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: OffsetDateTime = row.try_get("updated_at").map_err(storage_error)?;
    account_from_columns(
        &id,
        &username,
        email.as_deref(),
        password_hash,
        credential_version,
        active,
        timestamp_from_sql(created_at)?,
        timestamp_from_sql(updated_at)?,
    )
}
