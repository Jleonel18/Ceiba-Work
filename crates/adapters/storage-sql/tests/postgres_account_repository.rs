//! The PostgreSQL account repository honours the contract of its port: the
//! same cases the in-memory and SQLite repositories pass.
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
use ceiba_kernel::{Id, Timestamp};
use ceiba_storage_sql::postgres::PostgresStorage;
use sqlx::{AssertSqlSafe, PgPool};

const URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_URL";

/// A database of its own for one test.
struct TestDatabase {
    admin: PgPool,
    name: String,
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
        let storage = PostgresStorage::connect(&format!("{server}/{name}"))
            .await
            .unwrap();
        Some(Self {
            admin,
            name,
            storage,
        })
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
async fn connecting_again_applies_no_migration_twice_and_keeps_the_data() {
    use ceiba_identity::application::ports::AccountRepository;

    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_first_saves_into_an_empty_repository(&database.storage.accounts()).await;

    let (server, _database) = std::env::var(URL_VARIABLE)
        .unwrap()
        .rsplit_once('/')
        .map(|(server, database)| (server.to_owned(), database.to_owned()))
        .unwrap();
    let again = PostgresStorage::connect(&format!("{server}/{}", database.name))
        .await
        .unwrap();
    assert_eq!(again.accounts().count().await.unwrap(), 1);
    again.close().await;

    database.drop().await;
}
