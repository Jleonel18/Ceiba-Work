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

use ceiba_identity::domain::Account;
use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_identity::testing::organization_repository_contract as organization_contract;
use ceiba_identity::testing::password_reset_repository_contract as reset_contract;
use ceiba_identity::testing::session_repository_contract as session_contract;
use ceiba_kernel::{Id, Timestamp};
use ceiba_projects::domain as projects;
use ceiba_projects::testing::project_repository_contract as project_contract;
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

    /// Stores an account of no organization with a connection of its own,
    /// behind the adapter's back: no port makes one.
    fn store_account_alone(&self) -> impl AsyncFn(&Account) {
        async |account: &Account| {
            let pool = PgPool::connect(&self.url).await.unwrap();
            sqlx::query(
                "INSERT INTO account
                     (id, username, email, password_hash, credential_version, active,
                      created_at, updated_at)
                 VALUES ($1::uuid, $2, $3, $4, $5, $6, $7::timestamptz, $8::timestamptz)",
            )
            .bind(account.id().as_id().to_string())
            .bind(account.username().as_str())
            .bind(account.email().map(|email| email.as_str()))
            .bind(account.password_hash().as_str())
            .bind(i64::from(account.credential_version()))
            .bind(account.is_active())
            .bind(account.created_at().to_string())
            .bind(account.updated_at().to_string())
            .execute(&pool)
            .await
            .unwrap();
            pool.close().await;
        }
    }

    /// Stores an organization with one member with a connection of its own,
    /// behind the adapter's back: projects refer to both, and no port founds
    /// a second organization yet (E18). Returns their identifiers.
    fn organization_with_member(
        &self,
    ) -> impl AsyncFn() -> (projects::OrganizationId, projects::AccountId) {
        async || {
            let organization = Id::new_v7(Timestamp::UNIX_EPOCH);
            let account = Id::new_v7(Timestamp::UNIX_EPOCH);
            let now = "2026-11-13T10:00:00.000Z";
            let pool = PgPool::connect(&self.url).await.unwrap();
            // The identifiers double as the unique username, email and code.
            sqlx::query(
                "INSERT INTO account
                     (id, username, email, password_hash, credential_version, active,
                      created_at, updated_at)
                 VALUES ($1::uuid, $1, $1, 'hash', 1, true, $2::timestamptz, $2::timestamptz)",
            )
            .bind(account.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
                 VALUES ($1::uuid, 'Organización', $1, 1, $2::timestamptz, $2::timestamptz)",
            )
            .bind(organization.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization_member
                     (organization_id, account_id, role, revision, created_at, updated_at)
                 VALUES ($1::uuid, $2::uuid, 'owner', 1, $3::timestamptz, $3::timestamptz)",
            )
            .bind(organization.to_string())
            .bind(account.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            pool.close().await;
            (
                projects::OrganizationId::new(organization),
                projects::AccountId::new(account),
            )
        }
    }

    /// Stores a new account as a member of `organization` with a
    /// connection of its own, behind the adapter's back, as the identity
    /// module would. Returns its identifier.
    fn member_of(&self) -> impl AsyncFn(projects::OrganizationId) -> projects::AccountId {
        async |organization: projects::OrganizationId| {
            let account = Id::new_v7(Timestamp::UNIX_EPOCH);
            let now = "2026-11-13T10:00:00.000Z";
            let pool = PgPool::connect(&self.url).await.unwrap();
            sqlx::query(
                "INSERT INTO account
                     (id, username, email, password_hash, credential_version, active,
                      created_at, updated_at)
                 VALUES ($1::uuid, $1, $1, 'hash', 1, true, $2::timestamptz, $2::timestamptz)",
            )
            .bind(account.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization_member
                     (organization_id, account_id, role, revision, created_at, updated_at)
                 VALUES ($1::uuid, $2::uuid, 'member', 1, $3::timestamptz, $3::timestamptz)",
            )
            .bind(organization.as_id().to_string())
            .bind(account.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            pool.close().await;
            projects::AccountId::new(account)
        }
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
async fn save_never_creates_an_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_never_creates_an_account(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_username_with_all_its_data() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_saved_account_is_found_by_username_with_all_its_data(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_id() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_saved_account_is_found_by_id(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn accounts_are_found_by_their_ids() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::accounts_are_found_by_their_ids(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_an_email_taken_by_another_account() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::save_refuses_an_email_taken_by_another_account(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_the_same_account_again_updates_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::saving_the_same_account_again_updates_it(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_password_is_stored_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::a_changed_password_is_stored_with_its_event(
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_that_cannot_be_stored_leaves_the_account_as_it_was() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    contract::an_event_that_cannot_be_stored_leaves_the_account_as_it_was(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_empty_repository_has_no_organization() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_empty_repository_has_no_organization(
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_registrations_of_one_username_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_registrations_of_one_username_save_exactly_one(
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_memberships_are_found_by_account_and_by_organization() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::memberships_are_found_by_account_and_by_organization(
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_member_one_revision_ahead_is_saved_with_its_events() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_member_one_revision_ahead_is_saved_with_its_events(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_stale_copy_of_a_member_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_stale_copy_of_a_member_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_saves_of_one_member_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_saves_of_one_member_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_never_has_two_owners() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_organization_never_has_two_owners(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_never_loses_its_owner() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_organization_never_loses_its_owner(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_expelled_member_is_stored_as_expelled() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_expelled_member_is_stored_as_expelled(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_foundings_with_one_username_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_foundings_with_one_username_save_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_stores_the_account_the_organization_and_its_owner() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_stores_the_account_the_organization_and_its_owner(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_refuses_when_an_organization_exists() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_refuses_when_an_organization_exists(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_foundings_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_foundings_save_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_refuses_a_taken_username_or_email() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_refuses_a_taken_username_or_email(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.store_account_alone(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_registering_a_member_stores_the_account_and_its_membership() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::registering_a_member_stores_the_account_and_its_membership(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_register_member_refuses_a_taken_username_or_email() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::register_member_refuses_a_taken_username_or_email(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_event_that_cannot_be_stored_leaves_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_event_that_cannot_be_stored_leaves_nothing(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connecting_again_applies_no_migration_twice_and_keeps_the_data() {
    use ceiba_identity::application::ports::OrganizationRepository;
    use ceiba_identity::domain::TeamCode;

    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_stores_the_account_the_organization_and_its_owner(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;

    let again = PostgresStorage::connect(&database.url).await.unwrap();
    let found = again
        .organizations()
        .find_by_team_code(&TeamCode::parse("K7QM-2XRD-9TFA").unwrap())
        .await
        .unwrap();
    assert!(found.is_some());
    again.close().await;

    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_is_stored_with_its_kind_content_and_instants() {
    use ceiba_identity::application::ports::OrganizationRepository;
    use ceiba_identity::domain::{
        Account, AccountId, Email, Organization, OrganizationId, OrganizationName, PasswordHash,
        TeamCode, Username,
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
        now,
    );
    let (organization, owner, _) = Organization::found(
        OrganizationId::new(Id::new_v7(now)),
        Id::new_v7(now),
        OrganizationName::new("Ceiba").unwrap(),
        TeamCode::parse("K7QM-2XRD-9TFA").unwrap(),
        ana.id(),
        now,
    );
    database
        .storage
        .organizations()
        .save_founding(
            &ana,
            &organization,
            &owner,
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

    // The team code is stored as it is shown, so the Owner can read it.
    let team_code: String = sqlx::query_scalar("SELECT team_code FROM organization")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(team_code, "K7QM-2XRD-9TFA");
    pool.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_saved_session_is_found_by_token_hash_and_by_id() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::a_saved_session_is_found_by_token_hash_and_by_id(
        &database.storage.sessions(),
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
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
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_membership_of_another_account_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_membership_of_another_account_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_one_revision_ahead_is_saved_with_its_events() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_organization_one_revision_ahead_is_saved_with_its_events(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_stale_copy_of_an_organization_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_stale_copy_of_an_organization_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_saves_of_one_organization_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_saves_of_one_organization_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_change_by_an_actor_that_changed_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_organization_change_by_an_actor_that_changed_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_registration_with_a_replaced_team_code_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_registration_with_a_replaced_team_code_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_change_by_a_deactivated_actor_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_organization_change_by_a_deactivated_actor_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_an_empty_repository_has_no_projects() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::an_empty_repository_has_no_projects(&database.storage.projects()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_project_is_read_back_with_its_admin() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_new_project_is_read_back_with_its_admin(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_another_organization_may_have_the_same_key() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::another_organization_may_have_the_same_key(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_project_is_stored_with_its_events() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_new_project_is_stored_with_its_events(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_key_taken_in_the_organization_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_key_taken_in_the_organization_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_of_two_projects_saved_at_once_with_one_key_only_one_is_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::of_two_projects_saved_at_once_with_one_key_only_one_is_saved(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_membership_of_another_project_is_an_error() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_membership_of_another_project_is_an_error(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_the_projects_of_a_member_are_found_with_its_membership() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::the_projects_of_a_member_are_found_with_its_membership(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_the_members_is_read_back() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_change_of_the_members_is_read_back(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_the_members_is_stored_with_its_events() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_change_of_the_members_is_stored_with_its_events(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_the_members_read_before_another_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_change_of_the_members_read_before_another_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_of_two_changes_of_the_members_at_once_only_one_is_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::of_two_changes_of_the_members_at_once_only_one_is_saved(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_a_membership_of_another_project_is_an_error() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_change_of_a_membership_of_another_project_is_an_error(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_someone_whose_membership_would_not_count_is_not_added() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::someone_whose_membership_would_not_count_is_not_added(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_membership_is_revoked_only_while_it_does_not_count() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_membership_is_revoked_only_while_it_does_not_count(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_standing_is_kept_only_when_newer() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_standing_is_kept_only_when_newer(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_creator_whose_membership_would_not_count_creates_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_creator_whose_membership_would_not_count_creates_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_taking_away_the_last_admin_that_counts_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::taking_away_the_last_admin_that_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_role_change_is_read_back() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_role_change_is_read_back(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_demoting_the_last_admin_that_counts_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::demoting_the_last_admin_that_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_role_change_of_a_membership_that_no_longer_counts_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_role_change_of_a_membership_that_no_longer_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_project_whose_creator_is_no_admin_is_an_error() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_project_whose_creator_is_no_admin_is_an_error(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_member_change_by_an_actor_that_changed_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_member_change_by_an_actor_that_changed_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_member_change_by_a_deactivated_actor_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_member_change_by_a_deactivated_actor_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_actor_changing_its_own_membership_is_checked_before_the_change() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_actor_changing_its_own_membership_is_checked_before_the_change(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_admins_expelling_each_other_at_once_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::admins_expelling_each_other_at_once_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_saves_of_one_member_by_one_actor_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_saves_of_one_member_by_one_actor_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_code_issued_by_someone_who_changed_is_not_stored() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::a_code_issued_by_someone_who_changed_is_not_stored(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_code_is_issued_only_once() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::a_code_is_issued_only_once(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_code_issued_by_a_deactivated_account_is_not_stored() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::a_code_issued_by_a_deactivated_account_is_not_stored(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}
