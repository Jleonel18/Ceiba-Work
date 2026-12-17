//! Behaviour of the SQLite database file itself.

#![allow(clippy::unwrap_used)]

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::ports::{AccountRepository, FoundingOutcome};
use ceiba_identity::domain::{
    Account, AccountId, Email, IdentityEvent, Organization, OrganizationId, OrganizationName,
    PasswordHash, TeamCode, Username,
};
use ceiba_kernel::{Id, StorageHealth, Timestamp};
use ceiba_storage_sql::sqlite::SqliteStorage;
use std::time::Duration;

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-10T15:00:00.120Z").unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn health_answers_while_the_storage_is_open() {
    let directory = tempfile::tempdir().unwrap();
    let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
        .await
        .unwrap();
    let health = storage.health();

    assert_eq!(health.check().await, Ok(()));
    storage.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn health_fails_once_the_storage_is_closed() {
    let directory = tempfile::tempdir().unwrap();
    let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
        .await
        .unwrap();
    let health = storage.health();
    storage.close().await;

    assert!(health.check().await.is_err());
}

fn ana_registers() -> (Account, IdentityEvent) {
    Account::register(
        AccountId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        Username::new("ana").unwrap(),
        Email::new("ana@ejemplo.com").unwrap(),
        PasswordHash::new("hash-of-ana"),
        now(),
    )
}

fn ana() -> Account {
    ana_registers().0
}

/// Stores ana the way an account is born: founding her organization.
async fn store_ana(storage: &SqliteStorage, ana: &Account) {
    let (organization, owner, _) = Organization::found(
        OrganizationId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        OrganizationName::new("Ceiba").unwrap(),
        TeamCode::parse("K7QM-2XRD-9TFA").unwrap(),
        ana.id(),
        now(),
    );
    let outcome = storage
        .organizations()
        .save_founding(ana, &organization, &owner, &[])
        .await
        .unwrap();
    assert_eq!(outcome, FoundingOutcome::Saved);
}

#[tokio::test(flavor = "multi_thread")]
async fn data_survives_closing_and_reopening_the_database() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let ana = ana();

    let storage = SqliteStorage::open(&path).await.unwrap();
    store_ana(&storage, &ana).await;
    storage.close().await;

    // Reopening applies no migration twice and finds the account.
    let storage = SqliteStorage::open(&path).await.unwrap();
    let found = storage
        .accounts()
        .find_by_username(ana.username())
        .await
        .unwrap();
    assert_eq!(found.map(|account| account.id()), Some(ana.id()));
}

#[tokio::test(flavor = "multi_thread")]
async fn writer_questions_answer_while_a_write_holds_the_lock_and_the_main_pool_is_full() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let storage = SqliteStorage::open(&path).await.unwrap();
    let ana = ana();
    store_ana(&storage, &ana).await;

    // A write holds SQLite's single write lock, as a refresh of the copy
    // of the writers does while it asks (D46)...
    let main = storage.main_pool_for_testing();
    let mut transaction = main.begin_with("BEGIN IMMEDIATE").await.unwrap();
    // ...and every other connection of the main pool is taken, as by saves
    // waiting for that lock. Only a pool of its own can answer now.
    let mut taken = Vec::new();
    for _ in 1..main.options().get_max_connections() {
        taken.push(main.acquire().await.unwrap());
    }
    sqlx::query("UPDATE account SET email = ?1 WHERE username = ?2")
        .bind("uncommitted@example.com")
        .bind(ana.username().as_str())
        .execute(&mut *transaction)
        .await
        .unwrap();

    let account = tokio::time::timeout(
        Duration::from_secs(1),
        storage
            .for_writer_questions()
            .accounts()
            .find_by_username(ana.username()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(account.map(|account| account.id()), Some(ana.id()));

    drop(taken);
    transaction.rollback().await.unwrap();
    storage.close().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_database_file_is_private_to_its_owner() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let storage = SqliteStorage::open(&path).await.unwrap();
    store_ana(&storage, &ana()).await;

    for entry in std::fs::read_dir(directory.path()).unwrap() {
        let entry = entry.unwrap();
        let mode = entry.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{:?}", entry.file_name());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opening_fails_when_the_folder_does_not_exist() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing").join("ceiba.db");
    assert!(SqliteStorage::open(&path).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_with_a_newer_schema_is_refused() {
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    SqliteStorage::open(&path).await.unwrap().close().await;

    // Pretend a newer version of the app already migrated this database.
    let pool = SqlitePoolOptions::new()
        .connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99990101000000, 'from the future', 1, x'00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    assert!(SqliteStorage::open(&path).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_is_stored_with_its_kind_content_and_instants() {
    use sqlx::Row;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let storage = SqliteStorage::open(&path).await.unwrap();
    let (ana, registered) = ana_registers();
    let (organization, owner, _) = Organization::found(
        OrganizationId::new(Id::new_v7(now())),
        Id::new_v7(now()),
        OrganizationName::new("Ceiba").unwrap(),
        TeamCode::parse("K7QM-2XRD-9TFA").unwrap(),
        ana.id(),
        now(),
    );
    storage
        .organizations()
        .save_founding(
            &ana,
            &organization,
            &owner,
            std::slice::from_ref(&registered),
        )
        .await
        .unwrap();
    storage.close().await;

    let pool = SqlitePoolOptions::new()
        .connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let event = sqlx::query(
        "SELECT id, kind, payload, occurred_at, created_at, updated_at FROM change_event",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(event.get::<String, _>("id"), registered.id().to_string());
    assert_eq!(event.get::<String, _>("kind"), "AccountRegistered");
    let payload: serde_json::Value =
        serde_json::from_str(&event.get::<String, _>("payload")).unwrap();
    assert_eq!(
        payload,
        serde_json::json!({
            "account_id": ana.id().as_id().to_string(),
            "username": "ana",
        })
    );
    // Instants are text in UTC, always with milliseconds, so they sort.
    for column in ["occurred_at", "created_at", "updated_at"] {
        assert_eq!(event.get::<String, _>(column), "2026-11-10T15:00:00.120Z");
    }

    let account = sqlx::query("SELECT created_at, updated_at FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    for column in ["created_at", "updated_at"] {
        assert_eq!(account.get::<String, _>(column), "2026-11-10T15:00:00.120Z");
    }

    // The team code is stored as it is shown, so the Owner can read it.
    let team_code: String = sqlx::query_scalar("SELECT team_code FROM organization")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(team_code, "K7QM-2XRD-9TFA");
    pool.close().await;
}

/// The login attempts arrive with migration 13 on a database already in
/// use: its data stays, and attempts are counted from then on.
#[tokio::test(flavor = "multi_thread")]
async fn the_login_attempts_migration_applies_on_a_database_with_data() {
    use ceiba_identity::application::ports::LoginAttemptRepository;
    use ceiba_identity::domain::{AttemptDecision, LoginThrottlePolicy};
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let ana = ana();

    // A database of the previous version, with an account in it.
    let pool = SqlitePoolOptions::new()
        .connect_with(
            SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::migrate!("migrations/sqlite")
        .run_to(12, &pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO account
             (id, username, email, password_hash, credential_version, active,
              created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(ana.id().as_id().to_string())
    .bind(ana.username().as_str())
    .bind(ana.email().map(|email| email.as_str()))
    .bind(ana.password_hash().map(|hash| hash.as_str()))
    .bind(i64::from(ana.credential_version()))
    .bind(ana.is_active())
    .bind("2026-11-10T15:00:00.120Z")
    .bind("2026-11-10T15:00:00.120Z")
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    let storage = SqliteStorage::open(&path).await.unwrap();
    let found = storage
        .accounts()
        .find_by_username(ana.username())
        .await
        .unwrap();
    assert_eq!(found.map(|account| account.id()), Some(ana.id()));

    let attempts = storage.login_attempts();
    let decision = attempts
        .register_attempt(ana.username(), now(), LoginThrottlePolicy::standard())
        .await
        .unwrap();
    assert_eq!(decision, AttemptDecision::Allowed);
    let record = attempts.find(ana.username()).await.unwrap().unwrap();
    assert_eq!(record.failures(), 1);
}
