use ceiba_identity::application::ports::{KnownDeviceRepository, StorageError};
use ceiba_identity::domain::{
    AccountId, AttemptDecision, IdentityEvent, KnownDevice, KnownDeviceId, LoginThrottlePolicy,
    SessionTokenHash,
};
use ceiba_kernel::{IdGenerator, Timestamp};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::account::insert_events;
use super::{timestamp_from_text, timestamp_to_text};
use crate::error::storage_error;
use crate::known_device_row::{
    CounterColumns, counter_to_columns, known_device_from_columns, unused_cutoff,
};

const COLUMNS: &str =
    "id, account_id, token_hash, failures, last_attempt_at, locked_until, created_at, last_used_at";

/// The known devices of each account in the `known_device` table of a
/// SQLite database (E1-11), and their events in `change_event`.
///
/// SQLite lets one writer in at a time. Every operation that changes rows
/// starts with `BEGIN IMMEDIATE`, which takes that single write lock before
/// anything is read and holds it to the commit, so the operations happen one
/// after the other, whole: two of them never start from the same row, nor
/// from the same devices of an account. A plain deferred transaction would
/// read first, and two of them could decide on the same stale data before
/// either writes. Leaving a function before `commit` rolls everything back.
#[derive(Debug, Clone)]
pub struct SqliteKnownDeviceRepository {
    pool: SqlitePool,
}

impl SqliteKnownDeviceRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    async fn begin_immediate(&self) -> Result<Transaction<'static, Sqlite>, StorageError> {
        self.pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage_error)
    }
}

/// The device with this identifier, read inside `transaction`.
async fn find_in(
    transaction: &mut Transaction<'_, Sqlite>,
    device_id: KnownDeviceId,
) -> Result<Option<KnownDevice>, StorageError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM known_device WHERE id = ?1"
    )))
    .bind(device_id.as_id().to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(storage_error)?;
    row.as_ref().map(known_device_from_row).transpose()
}

/// Writes what can change of a stored device: its count and its last use.
async fn update_in(
    transaction: &mut Transaction<'_, Sqlite>,
    device: &KnownDevice,
    now: Timestamp,
) -> Result<(), StorageError> {
    let counter = counter_to_columns(device.attempts());
    sqlx::query(
        "UPDATE known_device SET
             failures = ?2,
             last_attempt_at = ?3,
             locked_until = ?4,
             last_used_at = ?5,
             updated_at = ?6
         WHERE id = ?1",
    )
    .bind(device.id().as_id().to_string())
    .bind(counter.failures)
    .bind(counter.last_attempt_at.map(timestamp_to_text))
    .bind(counter.locked_until.map(timestamp_to_text))
    .bind(timestamp_to_text(device.last_used_at()))
    .bind(timestamp_to_text(now))
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(())
}

/// Deletes `devices` and stores an event [`KnownDevice::forget`] at `now`
/// for each one actually deleted. Returns those events.
async fn forget_in<G: IdGenerator>(
    transaction: &mut Transaction<'_, Sqlite>,
    devices: &[&KnownDevice],
    now: Timestamp,
    ids: &G,
) -> Result<Vec<IdentityEvent>, StorageError> {
    let mut events = Vec::new();
    for device in devices {
        let deleted = sqlx::query("DELETE FROM known_device WHERE id = ?1")
            .bind(device.id().as_id().to_string())
            .execute(&mut **transaction)
            .await
            .map_err(storage_error)?;
        if deleted.rows_affected() > 0 {
            events.push(device.forget(ids.generate(), now));
        }
    }
    insert_events(transaction, &events).await?;
    Ok(events)
}

impl KnownDeviceRepository for SqliteKnownDeviceRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<KnownDevice>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM known_device WHERE token_hash = ?1"
        )))
        .bind(token_hash.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(known_device_from_row).transpose()
    }

    async fn register_attempt(
        &self,
        device_id: KnownDeviceId,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<Option<AttemptDecision>, StorageError> {
        let mut transaction = self.begin_immediate().await?;
        let Some(mut device) = find_in(&mut transaction, device_id).await? else {
            return Ok(None);
        };
        // The rule is the domain's; this only stores what it answers.
        let before = device.attempts().copied();
        let decision = device.register_attempt(now, policy);
        if device.attempts().copied() != before {
            update_in(&mut transaction, &device, now).await?;
        }
        transaction.commit().await.map_err(storage_error)?;
        Ok(Some(decision))
    }

    async fn save_new<G: IdGenerator + Sync>(
        &self,
        device: &KnownDevice,
        events: &[IdentityEvent],
        ids: &G,
    ) -> Result<Vec<IdentityEvent>, StorageError> {
        let mut transaction = self.begin_immediate().await?;

        // A taken identifier or token hash, or an event already stored, is
        // a constraint violation: the error rolls everything back.
        let counter = counter_to_columns(device.attempts());
        sqlx::query(
            "INSERT INTO known_device
                 (id, account_id, token_hash, failures, last_attempt_at, locked_until,
                  created_at, last_used_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?7)",
        )
        .bind(device.id().as_id().to_string())
        .bind(device.account_id().as_id().to_string())
        .bind(device.token_hash().as_str())
        .bind(counter.failures)
        .bind(counter.last_attempt_at.map(timestamp_to_text))
        .bind(counter.locked_until.map(timestamp_to_text))
        .bind(timestamp_to_text(device.created_at()))
        .bind(timestamp_to_text(device.last_used_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        insert_events(&mut transaction, events).await?;

        // Which ones go is the domain's rule, over the devices of the
        // account as they are inside this transaction.
        let of_account = devices_of(&mut transaction, device.account_id()).await?;
        let beyond = KnownDevice::beyond_the_maximum(&of_account);
        let forgotten: Vec<&KnownDevice> = of_account
            .iter()
            .filter(|stored| beyond.contains(&stored.id()))
            .collect();
        let forgotten = forget_in(&mut transaction, &forgotten, device.created_at(), ids).await?;

        transaction.commit().await.map_err(storage_error)?;
        Ok(forgotten)
    }

    async fn mark_used(
        &self,
        device_id: KnownDeviceId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let mut transaction = self.begin_immediate().await?;
        // A device no longer stored is not stored again.
        let Some(mut device) = find_in(&mut transaction, device_id).await? else {
            return Ok(());
        };
        device.used_at(now);
        update_in(&mut transaction, &device, now).await?;
        transaction.commit().await.map_err(storage_error)
    }

    async fn forget_all_of<G: IdGenerator + Sync>(
        &self,
        account_id: AccountId,
        except: Option<KnownDeviceId>,
        now: Timestamp,
        ids: &G,
    ) -> Result<Vec<IdentityEvent>, StorageError> {
        let mut transaction = self.begin_immediate().await?;
        let of_account = devices_of(&mut transaction, account_id).await?;
        let forgotten: Vec<&KnownDevice> = of_account
            .iter()
            .filter(|device| Some(device.id()) != except)
            .collect();
        let forgotten = forget_in(&mut transaction, &forgotten, now, ids).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(forgotten)
    }

    async fn list_of(&self, account_id: AccountId) -> Result<Vec<KnownDevice>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM known_device WHERE account_id = ?1"
        )))
        .bind(account_id.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(known_device_from_row).collect()
    }

    async fn forget_unused(&self, now: Timestamp) -> Result<(), StorageError> {
        let Some(cutoff) = unused_cutoff(now) else {
            return Ok(());
        };
        // `KnownDevice::is_valid_at`, row by row (see `unused_cutoff`).
        // Instants are text of fixed width, so they compare as text. One
        // statement takes the single write lock, so a `mark_used` runs
        // wholly before or wholly after it.
        sqlx::query("DELETE FROM known_device WHERE last_used_at <= ?1")
            .bind(timestamp_to_text(cutoff))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }
}

/// Every device of the account, read inside `transaction`.
async fn devices_of(
    transaction: &mut Transaction<'_, Sqlite>,
    account_id: AccountId,
) -> Result<Vec<KnownDevice>, StorageError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM known_device WHERE account_id = ?1"
    )))
    .bind(account_id.as_id().to_string())
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;
    rows.iter().map(known_device_from_row).collect()
}

fn known_device_from_row(row: &SqliteRow) -> Result<KnownDevice, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let instant = |column: &str| {
        row.try_get::<Option<String>, _>(column)
            .map_err(storage_error)?
            .as_deref()
            .map(timestamp_from_text)
            .transpose()
    };
    known_device_from_columns(
        &text("id")?,
        &text("account_id")?,
        text("token_hash")?,
        CounterColumns {
            failures: row.try_get("failures").map_err(storage_error)?,
            last_attempt_at: instant("last_attempt_at")?,
            locked_until: instant("locked_until")?,
        },
        timestamp_from_text(&text("created_at")?)?,
        timestamp_from_text(&text("last_used_at")?)?,
    )
}
