//! The PostgreSQL repositories honour the contracts of their ports: the same
//! cases the in-memory and SQLite repositories pass.
//!
//! These tests need a PostgreSQL server. Start the one of the repository
//! with `docker compose up -d` and point the tests at it:
//!
//! ```text
//! CEIBA_TEST_POSTGRES_URL=postgres://ceiba:ceiba@localhost:54329/postgres
//! ```
//!
//! Without that variable every test here is skipped with a notice. Each test
//! runs in its own database, created for it and dropped at the end.

#![allow(clippy::unwrap_used)]

use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_identity::testing::password_reset_repository_contract as reset_contract;
use ceiba_identity::testing::session_repository_contract as session_contract;
use ceiba_kernel::{Id, Timestamp};
use ceiba_storage_sql::postgres::PostgresStorage;
use sqlx::{AssertSqlSafe, PgPool};

const URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_URL";

/// A database of its own for one test.
struct TestDatabase {
    admin: PgPool,
    name: String,
    url: String,
    storage: PostgresStorage,
}

impl TestDatabase {
    /// `None` when no PostgreSQL server was configured for the tests.
    async fn create() -> Option<Self> {
        let Ok(admin_url) = std::env::var(URL_VARIABLE) else {
            eprintln!("skipped: set {URL_VARIABLE} to run the PostgreSQL tests");
            return None;
        };
        let admin = PgPool::connect(&admin_url).await.unwrap();

        // The name is generated here, never taken from outside.
        let unique = Id::new_v7(Timestamp::UNIX_EPOCH)
            .to_string()
            .replace('-', "");
        let name = format!("ceiba_test_{unique}");
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .unwrap();

        // Same server and credentials, another database.
        let (server, _database) = admin_url.rsplit_once('/').unwrap();
        let url = format!("{server}/{name}");
        let storage = PostgresStorage::connect(&url).await.unwrap();
        Some(Self {
            admin,
            name,
            url,
            storage,
        })
    }

    /// Reads the stored events with a connection of its own, behind the
    /// adapter's back.
    fn stored_event_ids(&self) -> impl AsyncFn() -> Vec<Id> {
        async || {
            let pool = PgPool::connect(&self.url).await.unwrap();
            let ids: Vec<String> = sqlx::query_scalar("SELECT id::text FROM change_event")
                .fetch_all(&pool)
                .await
                .unwrap();
            pool.close().await;
            ids.iter().map(|id| id.parse().unwrap()).collect()
        }
    }

    async fn drop(self) {
        self.storage.close().await;
        sqlx::query(AssertSqlSafe(format!("DROP DATABASE {}", self.name)))
            .execute(&self.admin)
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_repository_has_no_accounts() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::an_empty_repository_has_no_accounts(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_username_with_all_its_data() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_saved_account_is_found_by_username_with_all_its_data(&database.storage.accounts())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_first_saves_into_an_empty_repository() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_first_saves_into_an_empty_repository(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_first_refuses_when_an_account_exists() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_first_refuses_when_an_account_exists(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_save_first_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::simultaneous_save_first_saves_exactly_one(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_a_username_taken_by_another_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_refuses_a_username_taken_by_another_account(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_saves_of_one_username_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::simultaneous_saves_of_one_username_save_exactly_one(&database.storage.accounts())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_the_same_account_again_updates_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::saving_the_same_account_again_updates_it(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_password_is_stored_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_changed_password_is_stored_with_its_event(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_read_before_a_password_change_does_not_overwrite_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_copy_read_before_a_password_change_does_not_overwrite_it(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_password_changes_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::simultaneous_password_changes_save_exactly_one(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_events_are_stored_with_the_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::the_events_are_stored_with_the_account(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_save_stores_no_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_refused_save_stores_no_event(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_that_cannot_be_stored_leaves_no_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::an_event_that_cannot_be_stored_leaves_no_account(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connecting_again_applies_no_migration_twice_and_keeps_the_data() {
    use ceiba_identity::application::ports::AccountRepository;

    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_first_saves_into_an_empty_repository(&database.storage.accounts()).await;

    let again = PostgresStorage::connect(&database.url).await.unwrap();
    assert_eq!(again.accounts().count().await.unwrap(), 1);
    again.close().await;

    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_is_stored_with_its_kind_content_and_instants() {
    use ceiba_identity::application::ports::AccountRepository;
    use ceiba_identity::domain::{
        Account, AccountId, Email, PasswordHash, ServerRole, TeamCode, Username,
    };
    use sqlx::Row;

    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let now = Timestamp::parse_rfc3339("2026-11-10T15:00:00.120Z").unwrap();
    let (ana, registered) = Account::register(
        AccountId::new(Id::new_v7(now)),
        Id::new_v7(now),
        Username::new("ana").unwrap(),
        Email::new("ana@ejemplo.com").unwrap(),
        PasswordHash::new("hash-of-ana"),
        ServerRole::Admin,
        now,
    );
    database
        .storage
        .accounts()
        .save_first(
            &ana,
            &TeamCode::parse("K7QM-2XRD-9TFA").unwrap(),
            std::slice::from_ref(&registered),
        )
        .await
        .unwrap();

    // Read as text in UTC whatever the time zone of the session.
    const AS_UTC_TEXT: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;
    let pool = PgPool::connect(&database.url).await.unwrap();
    let event = sqlx::query(AssertSqlSafe(format!(
        "SELECT id::text AS id, kind, payload::text AS payload,
                to_char(occurred_at AT TIME ZONE 'UTC', {AS_UTC_TEXT}) AS occurred_at,
                to_char(created_at AT TIME ZONE 'UTC', {AS_UTC_TEXT}) AS created_at,
                to_char(updated_at AT TIME ZONE 'UTC', {AS_UTC_TEXT}) AS updated_at
         FROM change_event"
    )))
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
            "server_role": "admin",
        })
    );
    for column in ["occurred_at", "created_at", "updated_at"] {
        assert_eq!(event.get::<String, _>(column), "2026-11-10T15:00:00.120Z");
    }

    let account = sqlx::query(AssertSqlSafe(format!(
        "SELECT to_char(created_at AT TIME ZONE 'UTC', {AS_UTC_TEXT}) AS created_at,
                to_char(updated_at AT TIME ZONE 'UTC', {AS_UTC_TEXT}) AS updated_at
         FROM account"
    )))
    .fetch_one(&pool)
    .await
    .unwrap();
    for column in ["created_at", "updated_at"] {
        assert_eq!(account.get::<String, _>(column), "2026-11-10T15:00:00.120Z");
    }

    // The team code is stored as it is shown, so the admin can read it.
    let team_code: String = sqlx::query_scalar("SELECT team_code FROM instance_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(team_code, "K7QM-2XRD-9TFA");
    pool.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn every_account_is_listed() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::every_account_is_listed(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_an_email_taken_by_another_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_refuses_an_email_taken_by_another_account(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_taken_username_is_reported_before_a_taken_email() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_taken_username_is_reported_before_a_taken_email(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_id() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_saved_account_is_found_by_id(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_team_code_is_stored_with_the_first_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::the_team_code_is_stored_with_the_first_account(&database.storage.accounts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_saved_session_is_found_by_token_hash_and_by_id() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::a_saved_session_is_found_by_token_hash_and_by_id(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_unknown_session_is_not_found() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::an_unknown_session_is_not_found(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_sessions_are_listed_by_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::sessions_are_listed_by_account(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_saving_a_session_again_updates_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::saving_a_session_again_updates_it(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_older_copy_never_lowers_the_credential_version() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::an_older_copy_never_lowers_the_credential_version(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_two_sessions_never_share_a_token_hash() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::two_sessions_never_share_a_token_hash(
        &database.storage.sessions(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_the_events_are_stored_with_the_session() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::the_events_are_stored_with_the_session(
        &database.storage.sessions(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_event_that_cannot_be_stored_leaves_the_session_as_it_was() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::an_event_that_cannot_be_stored_leaves_the_session_as_it_was(
        &database.storage.sessions(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_revoked_session_is_never_overwritten_by_an_older_copy() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::a_revoked_session_is_never_overwritten_by_an_older_copy(
        &database.storage.sessions(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_saved_code_is_found_by_token_hash_with_all_its_data() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::a_saved_code_is_found_by_token_hash_with_all_its_data(
        &database.storage.password_resets(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_using_a_code_is_stored_and_final() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::using_a_code_is_stored_and_final(
        &database.storage.password_resets(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_two_codes_never_share_a_token_hash() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::two_codes_never_share_a_token_hash(
        &database.storage.password_resets(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_the_events_are_stored_with_the_code() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::the_events_are_stored_with_the_code(
        &database.storage.password_resets(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}
