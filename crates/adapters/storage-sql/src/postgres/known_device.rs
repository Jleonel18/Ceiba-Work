use ceiba_identity::application::ports::{KnownDeviceRepository, StorageError};
use ceiba_identity::domain::{
    AccountId, AttemptDecision, IdentityEvent, KnownDevice, KnownDeviceId, LoginThrottlePolicy,
    SessionTokenHash,
};
use ceiba_kernel::{IdGenerator, Timestamp};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_events;
use super::{advisory_lock_key, timestamp_from_sql, timestamp_to_sql};
use crate::error::storage_error;
use crate::known_device_row::{
    CounterColumns, counter_to_columns, known_device_from_columns, unused_cutoff,
};

const COLUMNS: &str = "id::text AS id, account_id::text AS account_id, token_hash, failures,
     last_attempt_at, locked_until, created_at, last_used_at";

/// How every transaction of this repository starts: `READ COMMITTED`,
/// whatever the server's default, because the reasoning below depends on
/// each statement seeing what committed before it started, and on a row
/// lock waited for being re-checked against the row as it was left.
const BEGIN: &str = "BEGIN ISOLATION LEVEL READ COMMITTED";

/// The known devices of each account in the `known_device` table of a
/// PostgreSQL database (E1-11), and their events in `change_event`.
///
/// Locks, always taken in this order, each kind at most once per
/// transaction:
///
/// 1. An advisory lock of the account (`save_new`, `forget_all_of`), as
///    the first statement. It serializes what reads all the devices of an
///    account to decide which ones go, so two of those never decide on the
///    same devices: two `save_new` at once cannot both see 20 devices and
///    each keep its own, and a device added at the same time as
///    `forget_all_of` runs wholly before or after it. An advisory lock
///    rather than the account's row: it exists whether or not anything else
///    locks that row, and it never makes the account, session or
///    organization repositories wait (they never take it), nor waits for
///    them.
/// 2. Rows of `known_device`. One row (`register_attempt`, `mark_used`), or
///    several always in the order of their `id` (`save_new` and
///    `forget_all_of` for the account's rows, `forget_unused` for every
///    unused one), with `ORDER BY id FOR UPDATE`, which sorts before it
///    locks.
/// 3. Then only inserts and deletes of rows this transaction already holds,
///    or of rows nobody else can see yet (the new device, the events).
///
/// No deadlock is possible: whoever holds an advisory lock only waits for
/// rows, and whoever holds rows never waits for an advisory lock; those
/// that lock one row wait for nothing after it; those that lock several
/// take them in the same order. Inserting the new device takes a key-share
/// lock on its account's row (the foreign key), which conflicts only with
/// deleting the account or changing its key, which no repository does.
#[derive(Debug, Clone)]
pub struct PostgresKnownDeviceRepository {
    pool: PgPool,
}

impl PostgresKnownDeviceRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn begin(&self) -> Result<Transaction<'static, Postgres>, StorageError> {
        self.pool.begin_with(BEGIN).await.map_err(storage_error)
    }
}

/// Takes the advisory lock of the account until the transaction ends. Must
/// be the first statement of the transaction.
async fn lock_account(
    transaction: &mut Transaction<'_, Postgres>,
    account_id: AccountId,
) -> Result<(), StorageError> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(advisory_lock_key(
            "known_device",
            &account_id.as_id().to_string(),
        ))
        .execute(&mut **transaction)
        .await
        .map_err(storage_error)?;
    Ok(())
}

/// The device with this identifier, locked until the transaction ends.
async fn find_for_update(
    transaction: &mut Transaction<'_, Postgres>,
    device_id: KnownDeviceId,
) -> Result<Option<KnownDevice>, StorageError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM known_device WHERE id = $1::uuid FOR UPDATE"
    )))
    .bind(device_id.as_id().to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(storage_error)?;
    row.as_ref().map(known_device_from_row).transpose()
}

/// Every device of the account but `except`, locked in the order of their
/// identifiers until the transaction ends.
async fn devices_of_for_update(
    transaction: &mut Transaction<'_, Postgres>,
    account_id: AccountId,
    except: Option<KnownDeviceId>,
) -> Result<Vec<KnownDevice>, StorageError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM known_device
         WHERE account_id = $1::uuid AND ($2::uuid IS NULL OR id <> $2::uuid)
         ORDER BY id
         FOR UPDATE"
    )))
    .bind(account_id.as_id().to_string())
    .bind(except.map(|id| id.as_id().to_string()))
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;
    rows.iter().map(known_device_from_row).collect()
}

/// Writes what can change of a stored device: its count and its last use.
async fn update_in(
    transaction: &mut Transaction<'_, Postgres>,
    device: &KnownDevice,
    now: Timestamp,
) -> Result<(), StorageError> {
    let counter = counter_to_columns(device.attempts());
    sqlx::query(
        "UPDATE known_device SET
             failures = $2,
             last_attempt_at = $3,
             locked_until = $4,
             last_used_at = $5,
             updated_at = $6
         WHERE id = $1::uuid",
    )
    .bind(device.id().as_id().to_string())
    .bind(counter.failures)
    .bind(counter.last_attempt_at.map(timestamp_to_sql))
    .bind(counter.locked_until.map(timestamp_to_sql))
    .bind(timestamp_to_sql(device.last_used_at()))
    .bind(timestamp_to_sql(now))
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(())
}

/// Deletes `devices`, already locked by this transaction, and stores an
/// event [`KnownDevice::forget`] at `now` for each one actually deleted.
/// Returns those events.
async fn forget_in<G: IdGenerator>(
    transaction: &mut Transaction<'_, Postgres>,
    devices: &[&KnownDevice],
    now: Timestamp,
    ids: &G,
) -> Result<Vec<IdentityEvent>, StorageError> {
    if devices.is_empty() {
        return Ok(Vec::new());
    }
    let to_delete: Vec<String> = devices
        .iter()
        .map(|device| device.id().as_id().to_string())
        .collect();
    let deleted: Vec<String> = sqlx::query_scalar(
        "DELETE FROM known_device WHERE id = ANY($1::uuid[]) RETURNING id::text",
    )
    .bind(to_delete)
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;
    let events: Vec<IdentityEvent> = devices
        .iter()
        .filter(|device| deleted.contains(&device.id().as_id().to_string()))
        .map(|device| device.forget(ids.generate(), now))
        .collect();
    insert_events(transaction, &events).await?;
    Ok(events)
}

impl KnownDeviceRepository for PostgresKnownDeviceRepository {
    async fn find_by_token_hash(
        &self,
        token_hash: &SessionTokenHash,
    ) -> Result<Option<KnownDevice>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM known_device WHERE token_hash = $1"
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
        // Leaving this function before `commit` rolls everything back and
        // releases the lock.
        let mut transaction = self.begin().await?;
        // The row exists already, so locking it is enough: a call that
        // waited for it reads it, in a new statement, as the previous one
        // left it.
        let Some(mut device) = find_for_update(&mut transaction, device_id).await? else {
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
        let mut transaction = self.begin().await?;
        lock_account(&mut transaction, device.account_id()).await?;

        // A taken identifier or token hash, or an event already stored, is
        // a constraint violation: the error rolls everything back.
        let counter = counter_to_columns(device.attempts());
        sqlx::query(
            "INSERT INTO known_device
                 (id, account_id, token_hash, failures, last_attempt_at, locked_until,
                  created_at, last_used_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $7)",
        )
        .bind(device.id().as_id().to_string())
        .bind(device.account_id().as_id().to_string())
        .bind(device.token_hash().as_str())
        .bind(counter.failures)
        .bind(counter.last_attempt_at.map(timestamp_to_sql))
        .bind(counter.locked_until.map(timestamp_to_sql))
        .bind(timestamp_to_sql(device.created_at()))
        .bind(timestamp_to_sql(device.last_used_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        insert_events(&mut transaction, events).await?;

        // Which ones go is the domain's rule, over the devices of the
        // account as they are now: locked, so a `mark_used` at the same
        // time is seen whole or waits until this one ends.
        let of_account = devices_of_for_update(&mut transaction, device.account_id(), None).await?;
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
        let mut transaction = self.begin().await?;
        // A device no longer stored is not stored again.
        let Some(mut device) = find_for_update(&mut transaction, device_id).await? else {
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
        let mut transaction = self.begin().await?;
        lock_account(&mut transaction, account_id).await?;
        // A row deleted meanwhile by `forget_unused` is not returned once
        // its lock is released, so it gets no event here.
        let of_account = devices_of_for_update(&mut transaction, account_id, except).await?;
        let forgotten: Vec<&KnownDevice> = of_account.iter().collect();
        let forgotten = forget_in(&mut transaction, &forgotten, now, ids).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(forgotten)
    }

    async fn list_of(&self, account_id: AccountId) -> Result<Vec<KnownDevice>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM known_device WHERE account_id = $1::uuid"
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
        let mut transaction = self.begin().await?;
        // `KnownDevice::is_valid_at`, row by row (see `unused_cutoff`). The
        // rows are locked in the order of their identifiers, as everywhere
        // in this repository. A `mark_used` at the same time is seen whole
        // or not at all: if it holds a row, this waits and, under READ
        // COMMITTED, checks the condition again on the row it left, so a
        // device it kept valid is not locked nor deleted; if this locks the
        // row first, `mark_used` waits and then finds no row.
        sqlx::query(
            "WITH unused AS (
                 SELECT id FROM known_device
                 WHERE last_used_at <= $1
                 ORDER BY id
                 FOR UPDATE
             )
             DELETE FROM known_device WHERE id IN (SELECT id FROM unused)",
        )
        .bind(timestamp_to_sql(cutoff))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        transaction.commit().await.map_err(storage_error)
    }
}

fn known_device_from_row(row: &PgRow) -> Result<KnownDevice, StorageError> {
    let text = |column: &str| row.try_get::<String, _>(column).map_err(storage_error);
    let instant = |column: &str| {
        row.try_get::<OffsetDateTime, _>(column)
            .map_err(storage_error)
            .and_then(timestamp_from_sql)
    };
    let optional_instant = |column: &str| {
        row.try_get::<Option<OffsetDateTime>, _>(column)
            .map_err(storage_error)?
            .map(timestamp_from_sql)
            .transpose()
    };
    known_device_from_columns(
        &text("id")?,
        &text("account_id")?,
        text("token_hash")?,
        CounterColumns {
            failures: row.try_get("failures").map_err(storage_error)?,
            last_attempt_at: optional_instant("last_attempt_at")?,
            locked_until: optional_instant("locked_until")?,
        },
        instant("created_at")?,
        instant("last_used_at")?,
    )
}
