use ceiba_identity::application::ports::{AccountRepository, SaveOutcome, StorageError};
use ceiba_identity::domain::{Account, AccountId, IdentityEvent, OrganizationMember, Username};
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::{timestamp_from_text, timestamp_to_text};
use crate::account_row::{account_from_columns, ensure_memberships_of, may_reset_password};
use crate::error::storage_error;
use crate::event_row::{EventRow, event_row};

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
        .bind(account.password_hash().map(|hash| hash.as_str()))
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
        insert_event_row(transaction, event_row(event))
            .await
            .map_err(storage_error)?;
    }
    Ok(())
}

/// Appends one event to `change_event`, whatever module it comes from.
pub(super) async fn insert_event_row(
    transaction: &mut Transaction<'_, Sqlite>,
    row: EventRow,
) -> Result<(), sqlx::Error> {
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
    .await?;
    Ok(())
}

/// Saves the changes of a stored account with its events, as
/// [`AccountRepository::save`], and commits. Returning before that rolls
/// everything back.
async fn update_account(
    mut transaction: Transaction<'_, Sqlite>,
    account: &Account,
    events: &[IdentityEvent],
) -> Result<SaveOutcome, StorageError> {
    // One statement, so check and save are atomic: only the stored
    // account with the same password, or one version behind, is
    // updated. An account that is not stored is never created here. The
    // only other unique column it writes is the email.
    let result = sqlx::query(
        "UPDATE account
         SET email = ?2, password_hash = ?3, credential_version = ?4, active = ?5,
             updated_at = ?6
         WHERE id = ?1
           AND ((credential_version = ?4 AND password_hash IS ?3)
                OR credential_version = ?4 - 1)",
    )
    .bind(account.id().as_id().to_string())
    .bind(account.email().map(|email| email.as_str()))
    .bind(account.password_hash().map(|hash| hash.as_str()))
    .bind(i64::from(account.credential_version()))
    .bind(account.is_active())
    .bind(timestamp_to_text(account.updated_at()))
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
        // A write goes first: it takes SQLite's single write lock, so the
        // person does not become an Owner (E18-5) or join another
        // organization (E18-2) between the check and the
        // save. It changes nothing.
        sqlx::query("UPDATE account SET active = active WHERE id = ?1")
            .bind(account.id().as_id().to_string())
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        let stored: Vec<(String, String, bool, bool)> = sqlx::query_as(
            "SELECT organization_id, role, expelled_at IS NOT NULL, left_at IS NOT NULL
             FROM organization_member WHERE account_id = ?1",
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
        // A write goes first: it takes SQLite's single write lock, so the
        // memberships do not change between the checks and the save. It
        // changes nothing.
        sqlx::query("UPDATE account SET active = active WHERE id = ?1")
            .bind(account.id().as_id().to_string())
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        let stored: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM organization_member WHERE account_id = ?1")
                .bind(account.id().as_id().to_string())
                .fetch_one(&mut *transaction)
                .await
                .map_err(storage_error)?;
        if usize::try_from(stored) != Ok(memberships.len()) {
            return Ok(SaveOutcome::Stale);
        }
        for member in memberships {
            let result = sqlx::query(
                "UPDATE organization_member SET revision = ?3, updated_at = ?4
                 WHERE organization_id = ?1 AND account_id = ?2 AND revision = ?3 - 1",
            )
            .bind(member.organization_id().as_id().to_string())
            .bind(member.account_id().as_id().to_string())
            .bind(i64::from(member.revision()))
            .bind(timestamp_to_text(member.updated_at()))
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

    async fn find_local(&self) -> Result<Option<Account>, StorageError> {
        let row = sqlx::query(
            "SELECT id, username, email, password_hash, credential_version, active, created_at,
                    updated_at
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

fn account_from_row(row: &SqliteRow) -> Result<Account, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let username: String = row.try_get("username").map_err(storage_error)?;
    let email: Option<String> = row.try_get("email").map_err(storage_error)?;
    let password_hash: Option<String> = row.try_get("password_hash").map_err(storage_error)?;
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
