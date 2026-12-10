//! The migration `0008_organizations` turns the data of a server from before
//! the organizations into one organization (D22). Each test builds a database
//! with the schema up to `0007`, stores data the old way and opens it with
//! the adapter, which applies the rest.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::domain::{OrganizationMember, OrganizationRole, TeamCode, Username};
use ceiba_kernel::Timestamp;
use ceiba_storage_sql::sqlite::SqliteStorage;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

/// The last migration from before the organizations.
const BEFORE_ORGANIZATIONS: i64 = 7;

/// A database with the schema up to [`BEFORE_ORGANIZATIONS`].
async fn old_database(path: &Path) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    sqlx::migrate!("migrations/sqlite")
        .run_to(BEFORE_ORGANIZATIONS, &pool)
        .await
        .unwrap();
    pool
}

/// Stores an account the old way, with its role of the server.
async fn old_account(pool: &SqlitePool, username: &str, role: &str, active: bool, at: &str) {
    let id = ceiba_kernel::Id::new_v7(Timestamp::parse_rfc3339(at).unwrap());
    sqlx::query(
        "INSERT INTO account
             (id, username, email, password_hash, credential_version, server_role, active,
              created_at, updated_at)
         VALUES (?1, ?2, ?3, 'hash', 1, ?4, ?5, ?6, ?6)",
    )
    .bind(id.to_string())
    .bind(username)
    .bind(format!("{username}@ejemplo.com"))
    .bind(role)
    .bind(active)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

async fn old_team_code(pool: &SqlitePool, code: &str, at: &str) {
    sqlx::query(
        "INSERT INTO instance_settings (id, team_code, created_at, updated_at)
         VALUES (1, ?1, ?2, ?2)",
    )
    .bind(code)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

/// The role of each member, by username, in alphabetical order.
async fn roles(
    storage: &SqliteStorage,
    members: &[OrganizationMember],
) -> Vec<(String, &'static str)> {
    let accounts = storage.accounts();
    let mut roles = Vec::new();
    for member in members {
        let account = accounts
            .find_by_id(member.account_id())
            .await
            .unwrap()
            .unwrap();
        let role = match member.role() {
            OrganizationRole::Owner => "owner",
            OrganizationRole::Admin => "admin",
            OrganizationRole::Member => "member",
        };
        roles.push((account.username().as_str().to_owned(), role));
    }
    roles.sort();
    roles
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_with_accounts_becomes_one_organization() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let pool = old_database(&path).await;
    // bea is the oldest admin, but deactivated: the oldest active one, ana,
    // becomes the Owner.
    old_account(&pool, "bea", "admin", false, "2026-11-10T08:00:00.000Z").await;
    old_account(&pool, "ana", "admin", true, "2026-11-10T09:00:00.000Z").await;
    old_account(&pool, "luis", "user", true, "2026-11-10T10:00:00.000Z").await;
    old_account(&pool, "marta", "admin", true, "2026-11-10T11:00:00.000Z").await;
    old_team_code(&pool, "K7QM-2XRD-9TFA", "2026-11-10T08:00:00.123Z").await;
    // An event stored before: it is never touched.
    sqlx::query(
        "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
         VALUES ('019a6e5c-0000-7000-8000-000000000001', 'AccountRegistered',
                 '{\"username\":\"bea\",\"server_role\":\"admin\"}',
                 '2026-11-10T08:00:00.000Z', '2026-11-10T08:00:00.000Z',
                 '2026-11-10T08:00:00.000Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    let storage = SqliteStorage::open(&path).await.unwrap();
    let organizations = storage.organizations();
    let organization = organizations
        .find_by_team_code(&TeamCode::parse("K7QM-2XRD-9TFA").unwrap())
        .await
        .unwrap()
        .expect("the server's code belongs to its organization");
    assert_eq!(organization.name().as_str(), "Organización de ana");
    let created_at = Timestamp::parse_rfc3339("2026-11-10T08:00:00.123Z").unwrap();
    assert_eq!(organization.created_at(), created_at);
    assert_eq!(organization.updated_at(), created_at);

    // A UUID v7 whose instant is when the server got its team code.
    let id = organization.id().as_id().to_string();
    assert_eq!(
        id.replace('-', "")[..12],
        format!("{:012x}", created_at.as_unix_millis())
    );
    assert_eq!(&id[14..15], "7");
    assert!("89ab".contains(&id[19..20]), "{id}");

    let members = organizations.list_members(organization.id()).await.unwrap();
    assert_eq!(
        roles(&storage, &members).await,
        [
            ("ana".to_owned(), "owner"),
            ("bea".to_owned(), "admin"),
            ("luis".to_owned(), "member"),
            ("marta".to_owned(), "admin"),
        ]
    );
    let luis = storage
        .accounts()
        .find_by_username(&Username::new("luis").unwrap())
        .await
        .unwrap()
        .unwrap();
    let member = organizations
        .find_member(organization.id(), luis.id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(member.revision(), OrganizationMember::FIRST_REVISION);
    assert_eq!(member.created_at(), luis.created_at());

    // The old event is as it was; the conversion stored none.
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let events: Vec<String> = sqlx::query_scalar("SELECT payload FROM change_event")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(events, [r#"{"username":"bea","server_role":"admin"}"#]);
    // The role of the server and its settings are gone.
    let gone: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE name = 'instance_settings'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(gone, 0);
    let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('account')")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(!columns.contains(&"server_role".to_owned()), "{columns:?}");
    pool.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_active_admin_the_oldest_admin_becomes_the_owner() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    let pool = old_database(&path).await;
    old_account(&pool, "bea", "admin", false, "2026-11-10T09:00:00.000Z").await;
    old_account(&pool, "ana", "admin", false, "2026-11-10T08:00:00.000Z").await;
    old_account(&pool, "luis", "user", true, "2026-11-10T07:00:00.000Z").await;
    old_team_code(&pool, "K7QM-2XRD-9TFA", "2026-11-10T07:00:00.000Z").await;
    pool.close().await;

    let storage = SqliteStorage::open(&path).await.unwrap();
    let organization = storage
        .organizations()
        .find_by_team_code(&TeamCode::parse("K7QM-2XRD-9TFA").unwrap())
        .await
        .unwrap()
        .unwrap();
    let members = storage
        .organizations()
        .list_members(organization.id())
        .await
        .unwrap();
    assert_eq!(
        roles(&storage, &members).await,
        [
            ("ana".to_owned(), "owner"),
            ("bea".to_owned(), "admin"),
            ("luis".to_owned(), "member"),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_server_gets_no_organization() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ceiba.db");
    old_database(&path).await.close().await;

    let storage = SqliteStorage::open(&path).await.unwrap();
    let found = storage
        .organizations()
        .find_by_team_code(&TeamCode::parse("K7QM-2XRD-9TFA").unwrap())
        .await
        .unwrap();
    assert!(found.is_none());
    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM organization")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    pool.close().await;
}
