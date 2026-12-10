//! The migration `0008_organizations` turns the data of a server from before
//! the organizations into one organization (D22), on PostgreSQL. Each test
//! builds a database of its own with the schema up to `0007`, stores data the
//! old way and connects the adapter, which applies the rest.
//!
//! Like the other PostgreSQL tests, these need `CEIBA_TEST_POSTGRES_URL`;
//! without it they are skipped with a notice.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ceiba_identity::application::ports::{AccountRepository, OrganizationRepository};
use ceiba_identity::domain::{OrganizationMember, OrganizationRole, TeamCode, Username};
use ceiba_kernel::{Id, Timestamp};
use ceiba_storage_sql::postgres::PostgresStorage;
use sqlx::{AssertSqlSafe, PgPool};

const URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_URL";

/// The last migration from before the organizations.
const BEFORE_ORGANIZATIONS: i64 = 7;

/// A database of its own, with the schema up to [`BEFORE_ORGANIZATIONS`].
struct OldDatabase {
    admin: PgPool,
    name: String,
    url: String,
    pool: PgPool,
}

impl OldDatabase {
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
        let name = format!("ceiba_conversion_{unique}");
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .unwrap();
        let (server, _database) = admin_url.rsplit_once('/').unwrap();
        let url = format!("{server}/{name}");
        let pool = PgPool::connect(&url).await.unwrap();
        sqlx::migrate!("migrations/postgres")
            .run_to(BEFORE_ORGANIZATIONS, &pool)
            .await
            .unwrap();
        Some(Self {
            admin,
            name,
            url,
            pool,
        })
    }

    /// Stores an account the old way, with its role of the server.
    async fn old_account(&self, username: &str, role: &str, active: bool, at: &str) {
        let id = Id::new_v7(Timestamp::parse_rfc3339(at).unwrap());
        sqlx::query(
            "INSERT INTO account
                 (id, username, email, password_hash, credential_version, server_role, active,
                  created_at, updated_at)
             VALUES ($1::uuid, $2, $3, 'hash', 1, $4, $5, $6::timestamptz, $6::timestamptz)",
        )
        .bind(id.to_string())
        .bind(username)
        .bind(format!("{username}@ejemplo.com"))
        .bind(role)
        .bind(active)
        .bind(at)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn old_team_code(&self, code: &str, at: &str) {
        sqlx::query(
            "INSERT INTO instance_settings (id, team_code, created_at, updated_at)
             VALUES (1, $1, $2::timestamptz, $2::timestamptz)",
        )
        .bind(code)
        .bind(at)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    /// Applies the rest of the migrations, as the adapter does when it
    /// connects.
    async fn convert(&self) -> PostgresStorage {
        PostgresStorage::connect(&self.url).await.unwrap()
    }

    async fn drop(self, storage: Option<PostgresStorage>) {
        if let Some(storage) = storage {
            storage.close().await;
        }
        self.pool.close().await;
        sqlx::query(AssertSqlSafe(format!("DROP DATABASE {}", self.name)))
            .execute(&self.admin)
            .await
            .unwrap();
    }
}

/// The role of each member, by username, in alphabetical order.
async fn roles(
    storage: &PostgresStorage,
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
    let Some(database) = OldDatabase::create().await else {
        return;
    };
    // bea is the oldest admin, but deactivated: the oldest active one, ana,
    // becomes the Owner.
    database
        .old_account("bea", "admin", false, "2026-11-10T08:00:00.000Z")
        .await;
    database
        .old_account("ana", "admin", true, "2026-11-10T09:00:00.000Z")
        .await;
    database
        .old_account("luis", "user", true, "2026-11-10T10:00:00.000Z")
        .await;
    database
        .old_account("marta", "admin", true, "2026-11-10T11:00:00.000Z")
        .await;
    database
        .old_team_code("K7QM-2XRD-9TFA", "2026-11-10T08:00:00.123Z")
        .await;
    // An event stored before: it is never touched.
    sqlx::query(
        "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
         VALUES ('019a6e5c-0000-7000-8000-000000000001', 'AccountRegistered',
                 '{\"username\": \"bea\", \"server_role\": \"admin\"}',
                 '2026-11-10T08:00:00Z', '2026-11-10T08:00:00Z', '2026-11-10T08:00:00Z')",
    )
    .execute(&database.pool)
    .await
    .unwrap();

    let storage = database.convert().await;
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
    let events: Vec<serde_json::Value> =
        sqlx::query_scalar::<_, String>("SELECT payload::text FROM change_event")
            .fetch_all(&database.pool)
            .await
            .unwrap()
            .iter()
            .map(|text| serde_json::from_str(text).unwrap())
            .collect();
    assert_eq!(
        events,
        [serde_json::json!({"username": "bea", "server_role": "admin"})]
    );
    // The role of the server and its settings are gone.
    let gone: bool = sqlx::query_scalar("SELECT to_regclass('instance_settings') IS NULL")
        .fetch_one(&database.pool)
        .await
        .unwrap();
    assert!(gone);
    let has_role: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_name = 'account' AND column_name = 'server_role')",
    )
    .fetch_one(&database.pool)
    .await
    .unwrap();
    assert!(!has_role);

    database.drop(Some(storage)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_active_admin_the_oldest_admin_becomes_the_owner() {
    let Some(database) = OldDatabase::create().await else {
        return;
    };
    database
        .old_account("bea", "admin", false, "2026-11-10T09:00:00.000Z")
        .await;
    database
        .old_account("ana", "admin", false, "2026-11-10T08:00:00.000Z")
        .await;
    database
        .old_account("luis", "user", true, "2026-11-10T07:00:00.000Z")
        .await;
    database
        .old_team_code("K7QM-2XRD-9TFA", "2026-11-10T07:00:00.000Z")
        .await;

    let storage = database.convert().await;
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
    database.drop(Some(storage)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_server_gets_no_organization() {
    let Some(database) = OldDatabase::create().await else {
        return;
    };
    let storage = database.convert().await;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM organization")
        .fetch_one(&database.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    database.drop(Some(storage)).await;
}
