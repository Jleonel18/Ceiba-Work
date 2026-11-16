use ceiba_identity::application::ports::{LoginAttemptRepository, StorageError};
use ceiba_identity::domain::{AttemptDecision, LoginAttempts, LoginThrottlePolicy, Username};
use ceiba_kernel::Timestamp;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use time::OffsetDateTime;

use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::storage_error;
use crate::login_attempt_row::{failures_to_column, forget_cutoff, login_attempts_from_columns};

/// The login attempts of each username in the `login_attempt` table of a
/// PostgreSQL database (E1-11).
///
/// Every transaction here is `READ COMMITTED`, whatever the server's
/// default, because the reasoning below depends on each statement seeing
/// what committed before it started.
///
/// - `register_attempt` takes a transaction-scoped advisory lock on its
///   username before reading. A `SELECT ... FOR UPDATE` alone would not do:
///   when no row exists yet there is nothing to lock, and the first attempts
///   on a username would all start from no record. The advisory lock exists
///   whether or not the row does. Once it holds it, the read is a new
///   statement and sees whatever the previous holder committed. It then
///   locks the row too (`FOR UPDATE`), so `clear` and `forget_idle`, which do
///   not take advisory locks, wait for it instead of deleting a row it is
///   about to rewrite, and it writes with an upsert.
/// - `forget_idle` takes one advisory lock of its own, in the two-key space,
///   which never overlaps the one-key space of the usernames, so two of them
///   never delete the same rows in different orders.
///
/// No deadlock is possible: no transaction takes more than one advisory
/// lock, and each takes it first, before any row. `register_attempt` locks
/// at most one row, its own username's, and after that it only writes that
/// row, so it never waits for anybody while holding a row lock.
/// `forget_idle` and `clear` may wait for those row locks, but nobody waits
/// for them while holding something they want.
#[derive(Debug, Clone)]
pub struct PostgresLoginAttemptRepository {
    pool: PgPool,
}

impl PostgresLoginAttemptRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// How every transaction of this repository starts.
const BEGIN: &str = "BEGIN ISOLATION LEVEL READ COMMITTED";

/// The two keys of the advisory lock that `forget_idle` takes: "ceib" and
/// "fgt" in ASCII, so they are recognisable in `pg_locks`.
const FORGET_LOCK: (i32, i32) = (0x6365_6962, 0x0066_6774);

/// The key of the advisory lock of a username: a 64-bit FNV-1a hash of its
/// bytes, behind a prefix of this table.
///
/// Written here rather than taken from `std`, whose hasher may change
/// between versions of Rust and is seeded per process: two servers on the
/// same database must compute the same key. Two usernames with the same key
/// only wait for each other; they still read and write their own rows.
fn username_lock_key(username: &Username) -> i64 {
    let hash = fnv1a(b"login_attempt:".iter().chain(username.as_str().as_bytes()));
    // The same 64 bits, read as the signed integer PostgreSQL takes.
    i64::from_be_bytes(hash.to_be_bytes())
}

/// The 64-bit FNV-1a hash of `bytes`.
fn fnv1a<'a>(bytes: impl Iterator<Item = &'a u8>) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.fold(OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

impl LoginAttemptRepository for PostgresLoginAttemptRepository {
    async fn register_attempt(
        &self,
        username: &Username,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<AttemptDecision, StorageError> {
        // Leaving this function before `commit` rolls everything back and
        // releases the locks.
        let mut transaction = self.pool.begin_with(BEGIN).await.map_err(storage_error)?;

        // The first statement, so it is the only advisory lock and it is
        // taken before any row.
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(username_lock_key(username))
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;

        let row = sqlx::query(
            "SELECT username, failures, last_attempt_at, locked_until
             FROM login_attempt
             WHERE username = $1
             FOR UPDATE",
        )
        .bind(username.as_str())
        .fetch_optional(&mut *transaction)
        .await
        .map_err(storage_error)?;
        let previous = row.as_ref().map(login_attempts_from_row).transpose()?;

        // The rule is the domain's; this only stores what it answers.
        let (decision, record) = LoginAttempts::register(previous.as_ref(), username, now, policy);
        if let Some(record) = record {
            // An upsert, so it holds whether or not the row exists: with the
            // advisory lock nobody else inserts this username meanwhile, and
            // a row that existed is locked and cannot be deleted under it.
            sqlx::query(
                "INSERT INTO login_attempt
                     (username, failures, last_attempt_at, locked_until, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $5)
                 ON CONFLICT (username) DO UPDATE SET
                     failures = excluded.failures,
                     last_attempt_at = excluded.last_attempt_at,
                     locked_until = excluded.locked_until,
                     updated_at = excluded.updated_at",
            )
            .bind(record.username().as_str())
            .bind(failures_to_column(record.failures()))
            .bind(timestamp_to_sql(record.last_attempt_at()))
            .bind(record.locked_until().map(timestamp_to_sql))
            .bind(timestamp_to_sql(now))
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        }

        transaction.commit().await.map_err(storage_error)?;
        Ok(decision)
    }

    async fn clear(&self, username: &Username) -> Result<(), StorageError> {
        // One statement. If a `register_attempt` holds the row, it waits and
        // deletes what that one stored; if the row is not there yet, the
        // attempt comes after the clearing.
        sqlx::query("DELETE FROM login_attempt WHERE username = $1")
            .bind(username.as_str())
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn forget_idle(
        &self,
        now: Timestamp,
        policy: LoginThrottlePolicy,
    ) -> Result<(), StorageError> {
        let Some(cutoff) = forget_cutoff(now, policy) else {
            return Ok(());
        };
        let mut transaction = self.pool.begin_with(BEGIN).await.map_err(storage_error)?;
        sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
            .bind(FORGET_LOCK.0)
            .bind(FORGET_LOCK.1)
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;

        // `LoginAttempts::is_idle`, row by row: not locked at `now` and the
        // last attempt `forget_after` ago or more (see `forget_cutoff`).
        //
        // A `register_attempt` at the same time is seen whole or not at all.
        // A row it inserts after this statement started is not in its
        // snapshot, so it is not deleted. A row it has locked makes this
        // statement wait; under READ COMMITTED, once it commits, the
        // condition is checked again against the row it left, so a renewed
        // record, no longer idle, is kept. If this statement locks the row
        // first, the attempt waits, finds no row and starts the count again,
        // which is what it would do with the idle record anyway.
        sqlx::query(
            "DELETE FROM login_attempt
             WHERE (locked_until IS NULL OR locked_until <= $1)
               AND last_attempt_at <= $2",
        )
        .bind(timestamp_to_sql(now))
        .bind(timestamp_to_sql(cutoff))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        transaction.commit().await.map_err(storage_error)
    }

    async fn find(&self, username: &Username) -> Result<Option<LoginAttempts>, StorageError> {
        let row = sqlx::query(
            "SELECT username, failures, last_attempt_at, locked_until
             FROM login_attempt
             WHERE username = $1",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(login_attempts_from_row).transpose()
    }
}

fn login_attempts_from_row(row: &PgRow) -> Result<LoginAttempts, StorageError> {
    let locked_until = row
        .try_get::<Option<OffsetDateTime>, _>("locked_until")
        .map_err(storage_error)?
        .map(timestamp_from_sql)
        .transpose()?;
    login_attempts_from_columns(
        &row.try_get::<String, _>("username")
            .map_err(storage_error)?,
        row.try_get("failures").map_err(storage_error)?,
        row.try_get::<OffsetDateTime, _>("last_attempt_at")
            .map_err(storage_error)
            .and_then(timestamp_from_sql)?,
        locked_until,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_hash_is_fnv1a() {
        // Test vectors of the FNV-1a specification.
        assert_eq!(fnv1a(b"".iter()), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a".iter()), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn the_lock_key_is_stable_and_tells_usernames_apart() {
        // A fixed value: a change here would let two versions of the server
        // on one database lock different keys for the same username.
        let ana = Username::new("ana").unwrap();
        assert_eq!(username_lock_key(&ana), -5_628_077_173_721_434_316);
        let luis = Username::new("luis").unwrap();
        assert_ne!(username_lock_key(&ana), username_lock_key(&luis));
    }
}
