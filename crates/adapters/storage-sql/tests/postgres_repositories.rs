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

use ceiba_ai::testing::connection_store_contract as ai_contract;
use ceiba_email::testing::preference_repository_contract as preference_contract;
use ceiba_github::testing::repository_store_contract as github_contract;
use ceiba_identity::application::ports::LoginAttemptRepository;
use ceiba_identity::domain as identity;
use ceiba_identity::domain::{Account, AttemptDecision, LoginThrottlePolicy, Username};
use ceiba_identity::testing::access_token_repository_contract as token_contract;
use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_identity::testing::event_inbox_contract as inbox_contract;
use ceiba_identity::testing::login_attempt_repository_contract as login_contract;
use ceiba_identity::testing::organization_repository_contract as organization_contract;
use ceiba_identity::testing::password_reset_repository_contract as reset_contract;
use ceiba_identity::testing::session_repository_contract as session_contract;
use ceiba_insights::application::ports::ProjectLog;
use ceiba_insights::domain::{Activity, Happening, ProjectChange, ProjectId as LoggedProject};
use ceiba_insights::testing::project_log_contract as log_contract;
use ceiba_issues::application::ports::{CreateOutcome, IssueRepository, SavedTransition};
use ceiba_issues::domain::{
    AccountId, Creation, Issue, IssueEvent, IssueId, IssueType, NewIssue, OrganizationId,
    Placement, ProjectId, ProjectKey, Status, StatusId,
};
use ceiba_issues::testing::issue_repository_contract as issue_contract;
use ceiba_kernel::testing::write_budget_contract;
use ceiba_kernel::{Id, StorageHealth, Timestamp};
use ceiba_notifications::testing::notification_repository_contract as notification_contract;
use ceiba_planning::testing::sprint_repository_contract as sprint_contract;
use ceiba_planning::testing::version_repository_contract as version_contract;
use ceiba_plugins::testing::plugin_choice_repository_contract as plugin_contract;
use ceiba_projects::domain as projects;
use ceiba_projects::testing::project_repository_contract as project_contract;
use ceiba_search::testing::saved_filter_repository_contract as filter_contract;
use ceiba_storage_sql::postgres::PostgresStorage;
use ceiba_workflow::testing::workflow_repository_contract as workflow_contract;
use sqlx::{AssertSqlSafe, PgPool};

mod project_log;

const URL_VARIABLE: &str = "CEIBA_TEST_POSTGRES_URL";

/// The connections of the storage's pool: sqlx's default, which
/// `PostgresStorage::connect` keeps.
const POOL_SIZE: i64 = 10;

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
            .bind(account.password_hash().map(|hash| hash.as_str()))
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
    /// behind the adapter's back: projects refer to both.
    /// Returns their identifiers.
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

    /// Makes a stored account a member of another organization, behind the
    /// adapter's back.
    fn join_another_organization(
        &self,
    ) -> impl AsyncFn(identity::AccountId) -> identity::OrganizationId {
        async |account: identity::AccountId| {
            let pool = PgPool::connect(&self.url).await.unwrap();
            let organization = Id::new_v7(ceiba_kernel::Timestamp::UNIX_EPOCH);
            let now = "2026-11-13T10:00:00.000Z";
            sqlx::query(
                "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
                 VALUES ($1::uuid, 'Otra', 'BBBB-CCCC-DDDD', 1, $2::timestamptz, $2::timestamptz)",
            )
            .bind(organization.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization_member
                     (organization_id, account_id, role, revision, created_at, updated_at)
                 VALUES ($1::uuid, $2::uuid, 'member', 1, $3::timestamptz, $3::timestamptz)",
            )
            .bind(organization.to_string())
            .bind(account.as_id().to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            pool.close().await;
            identity::OrganizationId::new(organization)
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

    /// Stores an issue straight in the database, behind the adapter's back,
    /// with the rank it carries: the exhausted-gap case needs ranks no
    /// creation would give.
    fn store_issue_alone(&self) -> impl Fn(Issue) {
        let url = self.url.clone();
        move |issue: Issue| {
            // The contract seeds from a closure that cannot wait; the row is
            // written on a connection of its own, outside the adapter.
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    let pool = PgPool::connect(&url).await.unwrap();
                    sqlx::query(
                        "INSERT INTO issue
                             (id, project_id, organization_id, number, type, title, status_id,
                              reporter_id, revision, created_at, updated_at, rank)
                         VALUES ($1::uuid, $2::uuid, $3::uuid, $4, 'task', $5, $6::uuid,
                                 $7::uuid, $8, $9::timestamptz, $10::timestamptz, $11)",
                    )
                    .bind(issue.id().as_id().to_string())
                    .bind(issue.project_id().as_id().to_string())
                    .bind(issue.organization_id().as_id().to_string())
                    .bind(i64::from(issue.number().get()))
                    .bind(issue.title().as_str())
                    .bind(issue.status_id().as_id().to_string())
                    .bind(issue.reporter_id().as_id().to_string())
                    .bind(i64::try_from(issue.revision()).unwrap())
                    .bind(issue.created_at().to_string())
                    .bind(issue.updated_at().to_string())
                    .bind(issue.rank().as_str())
                    .execute(&pool)
                    .await
                    .unwrap();
                    pool.close().await;
                })
            })
        }
    }

    /// Starts `race`, calls at the same time, with `table` locked by a
    /// connection of its own until every connection of the storage's pool
    /// is waiting for a lock (of that table or any other), and only then
    /// lets them all go. Without this the pool opens its connections one by
    /// one as calls need them, and the first calls could end before the
    /// last ones start: the race would not be one.
    async fn held_back_until_they_overlap<F: Future>(
        &self,
        table: &str,
        start: impl FnOnce() -> F,
    ) -> F::Output {
        self.held_back_until_waiting(table, POOL_SIZE, start).await
    }

    /// Like [`Self::held_back_until_they_overlap`], but lets them go once
    /// `waiters` connections are waiting for a lock: for races of fewer
    /// calls than the pool has connections.
    async fn held_back_until_waiting<F: Future>(
        &self,
        table: &str,
        waiters: i64,
        start: impl FnOnce() -> F,
    ) -> F::Output {
        let blocker = PgPool::connect(&self.url).await.unwrap();
        let mut lock = blocker.begin().await.unwrap();
        // The name is one of this file's tables, never outside text.
        sqlx::query(AssertSqlSafe(format!(
            "LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"
        )))
        .execute(&mut *lock)
        .await
        .unwrap();
        let watcher = blocker.clone();
        let release = async move {
            let mut waiting = 0;
            for _ in 0..1_000 {
                waiting = sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM pg_stat_activity
                     WHERE datname = current_database() AND wait_event_type = 'Lock'",
                )
                .fetch_one(&watcher)
                .await
                .unwrap();
                if waiting >= waiters {
                    break;
                }
                sqlx::query("SELECT pg_sleep(0.005)")
                    .execute(&watcher)
                    .await
                    .unwrap();
            }
            lock.commit().await.unwrap();
            waiting
        };
        let (output, waiting) = tokio::join!(start(), release);
        assert!(waiting >= waiters, "the calls never overlapped");
        blocker.close().await;
        output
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
async fn organization_founding_with_the_local_account_stores_it_without_email_or_password() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_with_the_local_account_stores_it_without_email_or_password(
        &database.storage.organizations(),
        &database.storage.accounts(),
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
async fn organization_a_renaming_never_undoes_another_change() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_renaming_never_undoes_another_change(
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
async fn project_the_projects_of_an_organization_are_found_with_their_members() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::the_projects_of_an_organization_are_found_with_their_members(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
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
async fn organization_admins_removing_each_other_at_once_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::admins_removing_each_other_at_once_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_appointing_and_expelling_one_member_at_once_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::appointing_and_expelling_one_member_at_once_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_stepping_down_while_being_expelled_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::stepping_down_while_being_expelled_saves_exactly_one(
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

#[tokio::test(flavor = "multi_thread")]
async fn login_attempts_are_counted_and_stored() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::attempts_are_counted_and_stored(&database.storage.login_attempts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_usernames_are_counted_apart() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::usernames_are_counted_apart(&database.storage.login_attempts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_reaching_the_threshold_locks_the_next_attempts() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::reaching_the_threshold_locks_the_next_attempts(
        &database.storage.login_attempts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_each_attempt_more_doubles_the_wait_up_to_the_maximum() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::each_attempt_more_doubles_the_wait_up_to_the_maximum(
        &database.storage.login_attempts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_attempts_while_locked_change_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::attempts_while_locked_change_nothing(&database.storage.login_attempts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_attempts_are_forgotten_after_a_while() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::attempts_are_forgotten_after_a_while(&database.storage.login_attempts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_clearing_forgets_the_record() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::clearing_forgets_the_record(&database.storage.login_attempts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_forgetting_idle_records_deletes_only_those() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::forgetting_idle_records_deletes_only_those(&database.storage.login_attempts())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_a_locked_record_is_never_forgotten() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::a_locked_record_is_never_forgotten(&database.storage.login_attempts()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_attempts_at_the_same_time_are_counted_one_by_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let attempts = database.storage.login_attempts();
    database
        .held_back_until_they_overlap("login_attempt", || {
            login_contract::attempts_at_the_same_time_are_counted_one_by_one(&attempts)
        })
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn login_forgetting_never_deletes_a_record_renewed_at_the_same_time() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    login_contract::forgetting_never_deletes_a_record_renewed_at_the_same_time(
        &database.storage.login_attempts(),
    )
    .await;
    database.drop().await;
}

/// Many usernames, many attempts each and forgetting at the same time, on
/// tasks of their own: each username still answers exactly the threshold
/// of `Allowed`, and nothing fails or waits forever.
#[tokio::test(flavor = "multi_thread")]
async fn login_many_usernames_at_the_same_time_are_each_counted_one_by_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let attempts = database.storage.login_attempts();
    let now = Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap();
    let policy = LoginThrottlePolicy::standard();
    let names: Vec<String> = (0..8).map(|index| format!("rival{index}")).collect();

    let start = || {
        let mut calls = tokio::task::JoinSet::new();
        for round in 0..40 {
            for name in &names {
                let attempts = attempts.clone();
                let username = Username::new(name).unwrap();
                calls.spawn(async move {
                    let decision = attempts.register_attempt(&username, now, policy).await;
                    Some((username, decision.unwrap()))
                });
            }
            if round % 8 == 0 {
                let attempts = attempts.clone();
                calls.spawn(async move {
                    attempts.forget_idle(now, policy).await.unwrap();
                    None
                });
            }
        }
        calls.join_all()
    };
    let decisions = database
        .held_back_until_they_overlap("login_attempt", start)
        .await;

    for name in &names {
        let username = Username::new(name).unwrap();
        let allowed = decisions
            .iter()
            .flatten()
            .filter(|(of, decision)| *of == username && *decision == AttemptDecision::Allowed)
            .count();
        assert_eq!(allowed, 5, "{name}");
        let record = attempts.find(&username).await.unwrap().unwrap();
        assert_eq!(record.failures(), 5, "{name}");
    }
    database.drop().await;
}

/// Idle records renewed while they are being forgotten, many at once and
/// with several forgettings: every renewed record survives.
#[tokio::test(flavor = "multi_thread")]
async fn login_many_records_renewed_while_forgetting_all_survive() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let attempts = database.storage.login_attempts();
    let start = Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap();
    let policy = LoginThrottlePolicy::standard();
    let later = start.saturating_add(policy.forget_after);
    let names: Vec<String> = (0..30).map(|index| format!("vuelve{index}")).collect();
    for name in &names {
        for _ in 0..3 {
            attempts
                .register_attempt(&Username::new(name).unwrap(), start, policy)
                .await
                .unwrap();
        }
    }

    let start = || {
        let mut calls = tokio::task::JoinSet::new();
        for (index, name) in names.iter().enumerate() {
            let renewing = attempts.clone();
            let username = Username::new(name).unwrap();
            calls.spawn(async move {
                let decision = renewing.register_attempt(&username, later, policy).await;
                assert_eq!(decision.unwrap(), AttemptDecision::Allowed);
            });
            if index % 6 == 0 {
                let forgetting = attempts.clone();
                calls.spawn(async move { forgetting.forget_idle(later, policy).await.unwrap() });
            }
        }
        calls.join_all()
    };
    database
        .held_back_until_they_overlap("login_attempt", start)
        .await;

    for name in &names {
        let record = attempts.find(&Username::new(name).unwrap()).await.unwrap();
        let record = record.unwrap_or_else(|| panic!("the renewed record of {name} was deleted"));
        assert_eq!(record.failures(), 1);
        assert_eq!(record.last_attempt_at(), later);
    }
    database.drop().await;
}

/// The known devices of E1-11: the contract of their port, and races forced
/// to overlap for real.
mod device {
    use std::collections::HashSet;

    use ceiba_identity::application::ports::KnownDeviceRepository;
    use ceiba_identity::domain::{
        Account, AccountId, AttemptDecision, Email, IdentityEvent, KnownDevice, KnownDeviceId,
        LoginThrottlePolicy, PasswordHash, SessionTokenHash, Username,
    };
    use ceiba_identity::testing::known_device_repository_contract as contract;
    use ceiba_kernel::{Id, IdGenerator, Timestamp};

    use super::TestDatabase;

    #[tokio::test(flavor = "multi_thread")]
    async fn a_saved_device_is_found_by_its_token_hash() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::a_saved_device_is_found_by_its_token_hash(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn devices_are_listed_by_account() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::devices_are_listed_by_account(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn attempts_are_counted_on_each_device_apart() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::attempts_are_counted_on_each_device_apart(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_attempt_on_a_device_that_is_not_stored_counts_nothing() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::an_attempt_on_a_device_that_is_not_stored_counts_nothing(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn attempts_at_the_same_time_are_counted_one_by_one() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::attempts_at_the_same_time_are_counted_one_by_one(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn marking_a_device_used_starts_its_count_again() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::marking_a_device_used_starts_its_count_again(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn new_devices_at_the_same_time_never_exceed_the_maximum() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::new_devices_at_the_same_time_never_exceed_the_maximum(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn forgetting_every_device_of_an_account() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::forgetting_every_device_of_an_account(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn forgetting_unused_devices_deletes_only_those() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::forgetting_unused_devices_deletes_only_those(
            &database.storage.known_devices(),
            &database.storage.organizations(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn two_devices_never_share_a_token_hash() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::two_devices_never_share_a_token_hash(
            &database.storage.known_devices(),
            &database.storage.organizations(),
            database.stored_event_ids(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_events_are_stored_with_the_device() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::the_events_are_stored_with_the_device(
            &database.storage.known_devices(),
            &database.storage.organizations(),
            database.stored_event_ids(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_least_recently_used_devices_are_forgotten_beyond_the_maximum() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::the_least_recently_used_devices_are_forgotten_beyond_the_maximum(
            &database.storage.known_devices(),
            &database.storage.organizations(),
            database.stored_event_ids(),
        )
        .await;
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn forgetting_the_devices_of_an_account_keeps_the_exception() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        contract::forgetting_the_devices_of_an_account_keeps_the_exception(
            &database.storage.known_devices(),
            &database.storage.organizations(),
            database.stored_event_ids(),
        )
        .await;
        database.drop().await;
    }

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-16T15:00:00.123Z").unwrap()
    }

    /// Fresh identifiers, as the application's generator hands them out.
    struct Ids;

    impl IdGenerator for Ids {
        fn generate(&self) -> Id {
            Id::new_v7(now())
        }
    }

    /// Stores an account behind the adapter's back and returns its id.
    async fn account(database: &TestDatabase, username: &str) -> AccountId {
        let (account, _) = Account::register(
            AccountId::new(Id::new_v7(now())),
            Id::new_v7(now()),
            Username::new(username).unwrap(),
            Email::new(&format!("{username}@ejemplo.com")).unwrap(),
            PasswordHash::new("hash"),
            now(),
        );
        database.store_account_alone()(&account).await;
        account.id()
    }

    fn add(account_id: AccountId, token_hash: &str, at: Timestamp) -> (KnownDevice, IdentityEvent) {
        KnownDevice::add(
            KnownDeviceId::new(Id::new_v7(at)),
            Id::new_v7(at),
            account_id,
            SessionTokenHash::new(token_hash),
            at,
        )
    }

    /// Twenty attempts on one device, all waiting together before any
    /// starts: exactly the threshold of them are allowed.
    #[tokio::test(flavor = "multi_thread")]
    async fn attempts_forced_to_overlap_are_counted_one_by_one() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let devices = database.storage.known_devices();
        let ana = account(&database, "ana").await;
        let (laptop, event) = add(ana, "hash-laptop", now());
        devices.save_new(&laptop, &[event], &Ids).await.unwrap();
        let policy = LoginThrottlePolicy::standard();
        let laptop = laptop.id();

        let start = || {
            let mut calls = tokio::task::JoinSet::new();
            for _ in 0..20 {
                let devices = devices.clone();
                calls.spawn(async move { devices.register_attempt(laptop, now(), policy).await });
            }
            calls.join_all()
        };
        let decisions = database
            .held_back_until_they_overlap("known_device", start)
            .await;

        let allowed = decisions
            .iter()
            .filter(|decision| **decision == Ok(Some(AttemptDecision::Allowed)))
            .count();
        let locked = decisions
            .iter()
            .filter(|decision| matches!(decision, Ok(Some(AttemptDecision::Locked { .. }))))
            .count();
        assert_eq!((allowed, locked), (5, 15), "{decisions:?}");
        let counted = devices
            .find_by_token_hash(&SessionTokenHash::new("hash-laptop"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(counted.attempts().unwrap().failures(), 5);
        database.drop().await;
    }

    /// More new devices of one account than it keeps, all stored at the
    /// same time and waiting together before any starts: the account ends
    /// with exactly the maximum, the most recent ones, and each device
    /// beyond it is forgotten once, with its event.
    #[tokio::test(flavor = "multi_thread")]
    async fn new_devices_forced_to_overlap_never_exceed_the_maximum() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let devices = database.storage.known_devices();
        let ana = account(&database, "ana").await;
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let mut all = Vec::new();
        for index in 0..KnownDevice::MAX_PER_ACCOUNT {
            let at = now().saturating_add(day * u32::try_from(index).unwrap());
            let (device, event) = add(ana, &format!("hash-old-{index}"), at);
            devices.save_new(&device, &[event], &Ids).await.unwrap();
            all.push(device);
        }
        let later = now().saturating_add(day * 40);
        let new: Vec<(KnownDevice, IdentityEvent)> = (0..25)
            .map(|index| add(ana, &format!("hash-new-{index}"), later))
            .collect();
        all.extend(new.iter().map(|(device, _)| device.clone()));

        let start = || {
            let mut calls = tokio::task::JoinSet::new();
            for (device, event) in new.clone() {
                let devices = devices.clone();
                calls.spawn(async move { devices.save_new(&device, &[event], &Ids).await });
            }
            calls.join_all()
        };
        let outcomes = database
            .held_back_until_they_overlap("known_device", start)
            .await;

        let mut forgotten = Vec::new();
        for outcome in outcomes {
            forgotten.extend(outcome.unwrap());
        }
        let listed: HashSet<KnownDeviceId> = devices
            .list_of(ana)
            .await
            .unwrap()
            .iter()
            .map(KnownDevice::id)
            .collect();
        let beyond: HashSet<KnownDeviceId> =
            KnownDevice::beyond_the_maximum(&all).into_iter().collect();
        let expected: HashSet<KnownDeviceId> = all
            .iter()
            .map(KnownDevice::id)
            .filter(|id| !beyond.contains(id))
            .collect();
        assert_eq!(listed.len(), KnownDevice::MAX_PER_ACCOUNT);
        assert_eq!(listed, expected);
        let forgotten_ids: HashSet<KnownDeviceId> = forgotten
            .iter()
            .map(|event| match event {
                IdentityEvent::KnownDeviceForgotten { device_id, .. } => *device_id,
                other => panic!("not a forgotten device: {other:?}"),
            })
            .collect();
        assert_eq!(forgotten.len(), 25, "each device is forgotten once");
        assert_eq!(forgotten_ids, beyond);
        let events = database.stored_event_ids()().await;
        assert_eq!(events.len(), KnownDevice::MAX_PER_ACCOUNT + 25 + 25);
        assert!(forgotten.iter().all(|event| events.contains(&event.id())));
        database.drop().await;
    }

    /// Every operation of the port at once, on several accounts, all
    /// waiting together before any starts: none fails (a deadlock would be
    /// an error), no account ends with more than the maximum, a device is
    /// forgotten at most once, and a device that survives keeps whole what
    /// was done to it.
    #[tokio::test(flavor = "multi_thread")]
    async fn operations_of_every_kind_at_the_same_time_never_fail() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let devices = database.storage.known_devices();
        const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);
        let on = |days: u32| now().saturating_add(DAY * days);
        let policy = LoginThrottlePolicy::standard();
        let mut accounts = Vec::new();
        let mut old = Vec::new();
        for name in ["ana", "luis", "eva"] {
            let account_id = account(&database, name).await;
            for index in 0..20_u32 {
                let (device, event) = add(account_id, &format!("hash-{name}-{index}"), on(index));
                devices.save_new(&device, &[event], &Ids).await.unwrap();
                old.push(device);
            }
            accounts.push(account_id);
        }
        // Unused from this instant on: every old device not used again.
        let unused_at = on(19).saturating_add(KnownDevice::UNUSED_LIFETIME);

        let start = || {
            let mut calls = tokio::task::JoinSet::new();
            for (index, device) in old.iter().enumerate() {
                let devices = devices.clone();
                let id = device.id();
                match index % 20 {
                    0..5 => {
                        calls.spawn(async move {
                            devices.mark_used(id, on(380)).await.map(|()| Vec::new())
                        });
                    }
                    5..10 => {
                        calls.spawn(async move {
                            devices
                                .register_attempt(id, on(380), policy)
                                .await
                                .map(|_| Vec::new())
                        });
                    }
                    _ => {}
                }
            }
            for (number, account_id) in accounts.iter().enumerate() {
                for index in 0..5 {
                    let devices = devices.clone();
                    let (device, event) =
                        add(*account_id, &format!("hash-new-{number}-{index}"), on(400));
                    calls.spawn(async move { devices.save_new(&device, &[event], &Ids).await });
                }
            }
            for _ in 0..3 {
                let devices = devices.clone();
                calls.spawn(
                    async move { devices.forget_unused(unused_at).await.map(|()| Vec::new()) },
                );
            }
            let devices = devices.clone();
            let eva = accounts[2];
            calls.spawn(async move { devices.forget_all_of(eva, None, on(400), &Ids).await });
            calls.join_all()
        };
        let outcomes = database
            .held_back_until_they_overlap("known_device", start)
            .await;

        let mut forgotten = Vec::new();
        for outcome in outcomes {
            forgotten.extend(outcome.unwrap());
        }
        let forgotten_ids: HashSet<KnownDeviceId> = forgotten
            .iter()
            .map(|event| match event {
                IdentityEvent::KnownDeviceForgotten { device_id, .. } => *device_id,
                other => panic!("not a forgotten device: {other:?}"),
            })
            .collect();
        assert_eq!(forgotten_ids.len(), forgotten.len(), "forgotten twice");
        let events = database.stored_event_ids()().await;
        assert!(forgotten.iter().all(|event| events.contains(&event.id())));
        for account_id in &accounts {
            let listed = devices.list_of(*account_id).await.unwrap();
            assert!(
                listed.len() <= KnownDevice::MAX_PER_ACCOUNT,
                "{}",
                listed.len()
            );
            for device in listed {
                assert!(!forgotten_ids.contains(&device.id()));
                // Old devices still stored were used again whole; the rest
                // are new.
                if device.created_at() < on(400) {
                    assert_eq!(device.last_used_at(), on(380));
                    assert_eq!(device.attempts(), None);
                }
            }
        }
        database.drop().await;
    }

    /// The table refuses half a count of attempts, a count out of the range
    /// of the domain, and a device of no account.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_table_refuses_inconsistent_rows() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let ana = account(&database, "ana").await.as_id().to_string();
        let pool = sqlx::PgPool::connect(&database.url).await.unwrap();
        let at = "2026-11-16T15:00:00.123Z";
        let insert = async |account: &str,
                            failures: Option<i64>,
                            last: Option<&str>,
                            locked: Option<&str>| {
            sqlx::query(
                "INSERT INTO known_device
                     (id, account_id, token_hash, failures, last_attempt_at, locked_until,
                      created_at, last_used_at, updated_at)
                 VALUES ($1::uuid, $2::uuid, $3, $4, $5::timestamptz, $6::timestamptz,
                         $7::timestamptz, $7::timestamptz, $7::timestamptz)",
            )
            .bind(Id::new_v7(now()).to_string())
            .bind(account)
            .bind(Id::new_v7(now()).to_string())
            .bind(failures)
            .bind(last)
            .bind(locked)
            .bind(at)
            .execute(&pool)
            .await
        };
        assert!(insert(&ana, None, None, None).await.is_ok());
        assert!(insert(&ana, Some(1), Some(at), None).await.is_ok());
        assert!(insert(&ana, Some(5), Some(at), Some(at)).await.is_ok());
        assert!(
            insert(&ana, Some(4_294_967_295), Some(at), None)
                .await
                .is_ok()
        );
        assert!(insert(&ana, Some(1), None, None).await.is_err());
        assert!(insert(&ana, None, Some(at), None).await.is_err());
        assert!(insert(&ana, None, None, Some(at)).await.is_err());
        assert!(insert(&ana, Some(0), Some(at), None).await.is_err());
        assert!(
            insert(&ana, Some(4_294_967_296), Some(at), None)
                .await
                .is_err()
        );
        let nobody = Id::new_v7(now()).to_string();
        assert!(insert(&nobody, None, None, None).await.is_err());
        pool.close().await;
        database.drop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_an_empty_storage_has_nothing_pending() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::an_empty_storage_has_nothing_pending(&database.storage.event_inbox()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_only_the_requested_kinds_are_pending() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::only_the_requested_kinds_are_pending(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_events_stored_before_any_delivery_are_pending() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::events_stored_before_any_delivery_are_pending(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_the_oldest_events_come_first() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::the_oldest_events_come_first(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_the_limit_is_respected() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::the_limit_is_respected(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_an_acknowledged_event_is_no_longer_pending_for_that_subscriber() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::an_acknowledged_event_is_no_longer_pending_for_that_subscriber(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_an_acknowledged_event_is_still_pending_for_another_subscriber() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::an_acknowledged_event_is_still_pending_for_another_subscriber(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_acknowledging_twice_is_fine() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::acknowledging_twice_is_fine(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_acknowledging_at_the_same_time_is_fine() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::acknowledging_at_the_same_time_is_fine(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_the_decoded_event_equals_the_stored_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::the_decoded_event_equals_the_stored_one(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_a_failure_hides_the_event_until_its_retry_time() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::a_failure_hides_the_event_until_its_retry_time(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_a_waiting_event_does_not_take_a_place_in_the_limit() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::a_waiting_event_does_not_take_a_place_in_the_limit(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_pending_events_report_their_failures() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::pending_events_report_their_failures(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_recording_a_failure_again_replaces_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::recording_a_failure_again_replaces_it(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_acknowledging_clears_the_failure() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::acknowledging_clears_the_failure(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_failures_are_per_subscriber() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::failures_are_per_subscriber(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_events_come_in_order_of_instant_then_identifier() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::events_come_in_order_of_instant_then_identifier(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn inbox_events_come_in_order_of_the_instant_they_are_ready_since() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    inbox_contract::events_come_in_order_of_the_instant_they_are_ready_since(
        &database.storage.organizations(),
        &database.storage.event_inbox(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_project_is_found_by_its_code() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_project_is_found_by_its_code(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_code_taken_in_the_server_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_code_taken_in_the_server_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_code_is_read_back_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_new_code_is_read_back_with_its_event(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_of_two_new_codes_at_once_only_one_is_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::of_two_new_codes_at_once_only_one_is_saved(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_code_another_project_has_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_new_code_another_project_has_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_code_by_an_actor_whose_membership_no_longer_counts_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_new_code_by_an_actor_whose_membership_no_longer_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_removal_by_an_admin_is_remembered_until_added_again() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_removal_by_an_admin_is_remembered_until_added_again(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_taken_key_is_reported_before_a_taken_code() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_taken_key_is_reported_before_a_taken_code(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_new_details_are_read_back_and_the_old_key_stays() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::new_details_are_read_back_and_the_old_key_stays(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_stale_details_are_not_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::stale_details_are_not_saved(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_of_two_projects_that_want_one_key_at_once_only_one_gets_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::of_two_projects_that_want_one_key_at_once_only_one_gets_it(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_deleted_project_is_gone_and_its_keys_are_free() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_deleted_project_is_gone_and_its_keys_are_free(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_deletion_by_an_actor_whose_membership_no_longer_counts_changes_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    project_contract::a_deletion_by_an_actor_whose_membership_no_longer_counts_changes_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

// The workflow repository (E5-1, D37).

#[tokio::test(flavor = "multi_thread")]
async fn workflow_an_unknown_project_has_no_workflow() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::an_unknown_project_has_no_workflow(&database.storage.workflows()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_a_new_workflow_is_found_as_it_was_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::a_new_workflow_is_found_as_it_was_saved(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_a_project_gets_only_one_workflow() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::a_project_gets_only_one_workflow(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_a_change_is_saved_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::a_change_is_saved_with_its_event(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_the_order_and_the_default_done_status_are_kept() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::the_order_and_the_default_done_status_are_kept(
        &database.storage.workflows(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_the_columns_of_the_board_are_kept() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::the_columns_of_the_board_are_kept(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_the_mode_of_the_board_is_kept() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::the_mode_of_the_board_is_kept(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_a_save_from_a_stale_copy_stores_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::a_save_from_a_stale_copy_stores_nothing(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn workflow_of_two_saves_at_the_same_time_only_one_is_stored() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    workflow_contract::of_two_saves_at_the_same_time_only_one_is_stored(
        &database.storage.workflows(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

// The sprint repository (E6-1).

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_unknown_sprint_is_not_found() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_unknown_sprint_is_not_found(&database.storage.sprints()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_a_new_sprint_is_found_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::a_new_sprint_is_found_with_its_event(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_sprints_are_listed_by_creation_time() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::project_sprints_are_listed_by_creation_time(&database.storage.sprints()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_edit_is_saved_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_edit_saves_the_new_revision_with_its_event(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_old_revision_saves_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_old_revision_saves_nothing(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_a_start_saves_the_active_sprint_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::a_start_saves_the_active_sprint_with_its_event(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_old_start_revision_saves_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_old_start_revision_saves_nothing(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_another_active_sprint_prevents_a_start() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::another_active_sprint_prevents_a_start(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_old_start_revision_is_reported_before_another_active_sprint() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_old_start_revision_is_reported_before_another_active_sprint(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_active_sprint_in_another_project_does_not_prevent_a_start() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_active_sprint_in_another_project_does_not_prevent_a_start(
        &database.storage.sprints(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_a_close_saves_the_closed_sprint_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::a_close_saves_the_closed_sprint_with_its_event(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_an_old_close_revision_saves_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::an_old_close_revision_saves_nothing(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_a_close_needs_a_planned_destination() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::a_close_needs_a_planned_destination(
        &database.storage.sprints(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_a_closed_sprint_lets_another_one_start() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::a_closed_sprint_lets_another_one_start(&database.storage.sprints()).await;
    database.drop().await;
}

mod sprint_races {
    use ceiba_kernel::{Id, Timestamp};
    use ceiba_planning::application::ports::{SavedSprintStart, SprintRepository};
    use ceiba_planning::domain::{
        AccountId, OrganizationId, ProjectId, Sprint, SprintAttributes, SprintCreation, SprintId,
    };

    use super::TestDatabase;

    fn new_id() -> Id {
        Id::new_v7(Timestamp::UNIX_EPOCH)
    }

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap()
    }

    fn later() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-21T10:00:00Z").unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn starting_two_sprints_in_one_project_at_once_saves_exactly_one() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let sprints = database.storage.sprints();
        let project_id = ProjectId::new(new_id());
        let organization_id = OrganizationId::new(new_id());
        let actor = AccountId::new(new_id());
        let (first, first_created) = Sprint::create(
            SprintId::new(new_id()),
            organization_id,
            project_id,
            SprintAttributes {
                name: "Sprint 1",
                goal: None,
                start_date: Some("2026-12-01"),
                end_date: Some("2026-12-14"),
            },
            SprintCreation {
                event_id: new_id(),
                actor,
                now: now(),
            },
        )
        .unwrap();
        let (second, second_created) = Sprint::create(
            SprintId::new(new_id()),
            organization_id,
            project_id,
            SprintAttributes {
                name: "Sprint 2",
                goal: None,
                start_date: Some("2026-12-15"),
                end_date: Some("2026-12-28"),
            },
            SprintCreation {
                event_id: new_id(),
                actor,
                now: now(),
            },
        )
        .unwrap();
        sprints.create(first.clone(), first_created).await.unwrap();
        sprints
            .create(second.clone(), second_created)
            .await
            .unwrap();
        let (first_started, first_event) = first.start(new_id(), actor, later()).unwrap();
        let (second_started, second_event) = second.start(new_id(), actor, later()).unwrap();

        let (first_result, second_result) = tokio::join!(
            sprints.start(first_started, first.revision(), false, first_event),
            sprints.start(second_started, second.revision(), false, second_event),
        );
        let first_result = first_result.unwrap();
        let second_result = second_result.unwrap();
        let saved = usize::from(matches!(&first_result, SavedSprintStart::Saved(_)))
            + usize::from(matches!(&second_result, SavedSprintStart::Saved(_)));
        let blocked = usize::from(matches!(
            &first_result,
            SavedSprintStart::AnotherSprintActive
        )) + usize::from(matches!(
            &second_result,
            SavedSprintStart::AnotherSprintActive
        ));
        assert_eq!(saved, 1);
        assert_eq!(blocked, 1);
        database.drop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn sprint_a_parallel_one_starts_beside_an_active_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    sprint_contract::a_parallel_sprint_starts_beside_an_active_one(&database.storage.sprints())
        .await;
    database.drop().await;
}

// The issue repository and the decisions about statuses being removed (E4-1, D40, D42).

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_unknown_issue_is_not_found() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_unknown_issue_is_not_found(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_new_issue_is_found_as_it_was_created() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_new_issue_is_found_as_it_was_created(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_the_parent_is_kept() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::the_parent_is_kept(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_each_project_numbers_its_issues_from_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::each_project_numbers_its_issues_from_one(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_failed_creation_spends_no_number() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_failed_creation_spends_no_number(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_two_creations_at_the_same_time_get_consecutive_numbers() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::two_creations_at_the_same_time_get_consecutive_numbers(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_project_lists_its_issues_by_number() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_project_lists_its_issues_by_number(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_status_with_issues_is_kept_in_the_workflow() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_status_with_issues_is_kept_in_the_workflow(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_retired_status_refuses_every_creation() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_retired_status_refuses_every_creation(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_the_latest_mark_decides() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::the_latest_mark_decides(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_retirement_and_a_creation_at_the_same_time_never_both_win() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_retirement_and_a_creation_at_the_same_time_never_both_win(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

/// The issues of E4-1: races forced to overlap for real on the lock of the
/// project, the row of its counter (D40, D42).
mod issue_races {
    use ceiba_issues::application::ports::{CreateOutcome, IssueRepository, SavedDeletion};
    use ceiba_issues::domain::{
        AccountId, Creation, Issue, IssueDraft, IssueId, IssueType, NewIssue, OrganizationId,
        ProjectId, ProjectKey, RetireAnswer, RetirementMark, Status, StatusId,
    };
    use ceiba_kernel::{Id, Timestamp};

    use super::TestDatabase;

    fn now() -> Timestamp {
        Timestamp::parse_rfc3339("2026-11-20T10:00:00Z").unwrap()
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    fn draft(project: ProjectId, status: &Status, title: &str) -> IssueDraft {
        Issue::create(
            NewIssue {
                id: IssueId::new(new_id()),
                project_id: project,
                organization_id: OrganizationId::new(new_id()),
                project_key: &ProjectKey::new("PC"),
                issue_type: IssueType::Task,
                title,
                description: None,
                parent: None,
                status,
            },
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: now(),
            },
        )
        .unwrap()
    }

    fn status() -> Status {
        Status {
            id: StatusId::new(new_id()),
            name: "Por hacer".to_owned(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn many_creations_at_once_take_every_number_once() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let issues = database.storage.issues();
        let project = ProjectId::new(new_id());
        let status = status();
        let start = || {
            let mut calls = tokio::task::JoinSet::new();
            for index in 0..20 {
                let issues = issues.clone();
                let draft = draft(project, &status, &format!("Tarea {index}"));
                calls.spawn(async move { issues.create(draft, &[]).await.unwrap() });
            }
            calls.join_all()
        };
        let outcomes = database
            .held_back_until_they_overlap("issue_counter", start)
            .await;
        let mut numbers: Vec<u32> = outcomes
            .into_iter()
            .map(|outcome| match outcome {
                CreateOutcome::Created(created) => created.0.number().get(),
                CreateOutcome::StatusRetired => panic!("the status is not retired"),
                CreateOutcome::NotAWriter(_) => panic!("nobody was checked"),
                CreateOutcome::ParentGone => panic!("no parent was given"),
            })
            .collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=20).collect::<Vec<_>>());
        database.drop().await;
    }

    /// A story of `epic`, in its project (D48).
    fn child_of(epic: &Issue, status: &Status) -> IssueDraft {
        Issue::create(
            NewIssue {
                id: IssueId::new(new_id()),
                project_id: epic.project_id(),
                organization_id: epic.organization_id(),
                project_key: &ProjectKey::new("PC"),
                issue_type: IssueType::Story,
                title: "Iniciar sesión",
                description: None,
                parent: Some(epic),
                status,
            },
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: now(),
            },
        )
        .unwrap()
    }

    /// Deletions of an epic and creations of children of it, all waiting
    /// for the lock of the project at once: never both win (D48). Either the
    /// epic is deleted and no child is created, or a child goes in first and
    /// every deletion answers that it has children.
    #[tokio::test(flavor = "multi_thread")]
    async fn deletions_and_new_children_at_once_never_both_win() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let issues = database.storage.issues();
        let status = status();
        let epic_draft = Issue::create(
            NewIssue {
                id: IssueId::new(new_id()),
                project_id: ProjectId::new(new_id()),
                organization_id: OrganizationId::new(new_id()),
                project_key: &ProjectKey::new("PC"),
                issue_type: IssueType::Epic,
                title: "Acceso",
                description: None,
                parent: None,
                status: &status,
            },
            Creation {
                event_id: new_id(),
                actor: AccountId::new(new_id()),
                now: now(),
            },
        )
        .unwrap();
        let CreateOutcome::Created(created) = issues.create(epic_draft, &[]).await.unwrap() else {
            panic!("the epic is created");
        };
        let epic = created.0;
        let start = || {
            let mut calls = tokio::task::JoinSet::new();
            for index in 0..20 {
                let issues = issues.clone();
                if index % 2 == 0 {
                    let draft = child_of(&epic, &status);
                    calls.spawn(async move {
                        let outcome = issues.create(draft, &[]).await.unwrap();
                        (matches!(outcome, CreateOutcome::Created(_)), false)
                    });
                } else {
                    let deletion = epic.delete(Creation {
                        event_id: new_id(),
                        actor: AccountId::new(new_id()),
                        now: now(),
                    });
                    calls.spawn(async move {
                        let saved = issues.delete(deletion, &[]).await.unwrap();
                        (false, matches!(saved, SavedDeletion::Deleted(_)))
                    });
                }
            }
            calls.join_all()
        };
        let outcomes = database
            .held_back_until_they_overlap("issue_counter", start)
            .await;
        let created = outcomes.iter().filter(|(created, _)| *created).count();
        let deleted = outcomes.iter().filter(|(_, deleted)| *deleted).count();
        assert!(deleted <= 1, "the epic was deleted {deleted} times");
        assert!(
            deleted == 0 || created == 0,
            "the epic was deleted and {created} children were created under it"
        );
        database.drop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn retirements_and_creations_at_once_never_both_win() {
        let Some(database) = TestDatabase::create().await else {
            return;
        };
        let issues = database.storage.issues();
        let project = ProjectId::new(new_id());
        let status = status();
        let start = || {
            let mut calls = tokio::task::JoinSet::new();
            for index in 0..20 {
                let issues = issues.clone();
                if index % 2 == 0 {
                    let draft = draft(project, &status, "Tarea");
                    calls.spawn(async move {
                        let outcome = issues.create(draft, &[]).await.unwrap();
                        (matches!(outcome, CreateOutcome::Created(_)), None)
                    });
                } else {
                    let status = status.id;
                    calls.spawn(async move {
                        let answer = issues
                            .retire(project, status, RetirementMark::new(2))
                            .await
                            .unwrap();
                        (false, Some(answer))
                    });
                }
            }
            calls.join_all()
        };
        let outcomes = database
            .held_back_until_they_overlap("issue_counter", start)
            .await;
        let created = outcomes.iter().filter(|(created, _)| *created).count();
        let answers: Vec<RetireAnswer> =
            outcomes.iter().filter_map(|(_, answer)| *answer).collect();
        // One decision for the mark: every request gets the same answer.
        assert!(
            answers.windows(2).all(|pair| pair[0] == pair[1]),
            "{answers:?}"
        );
        match answers[0] {
            RetireAnswer::Retired => assert_eq!(created, 0, "issues created in a retired status"),
            // An issue was stored before the decision, and «has issues»
            // lets every later one in too.
            RetireAnswer::HasIssues => assert_eq!(created, 10, "every creation goes in"),
            RetireAnswer::Superseded => panic!("no other mark was decided"),
        }
        database.drop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_edited_issue_keeps_every_field() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_edited_issue_keeps_every_field(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_edit_from_another_revision_is_stale() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_edit_from_another_revision_is_stale(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_edit_stores_its_events_with_the_issue() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_edit_stores_its_events_with_the_issue(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_creation_by_someone_who_may_not_write_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_creation_by_someone_who_may_not_write_is_refused(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_the_copy_of_the_writers_is_per_project() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::the_copy_of_the_writers_is_per_project(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_edit_by_or_for_someone_who_may_not_write_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_edit_by_or_for_someone_who_may_not_write_is_refused(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_two_refreshes_of_a_project_never_overlap() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::two_refreshes_of_a_project_never_overlap(&database.storage.issues()).await;
    database.drop().await;
}

// Moving an issue (E4-3, D47)

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_is_stored_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_is_stored_with_its_event(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_from_a_status_the_issue_left_is_stale() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_from_a_status_the_issue_left_is_stale(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_to_a_retired_status_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_to_a_retired_status_is_refused(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_and_a_retirement_at_the_same_time_never_both_win() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_and_a_retirement_at_the_same_time_never_both_win(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_by_someone_who_may_not_write_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_by_someone_who_may_not_write_is_refused(&database.storage.issues())
        .await;
    database.drop().await;
}

// Ordering an issue (E5-4, D54)

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_next_to_a_neighbour_seen_in_another_status() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_next_to_a_neighbour_seen_in_another_status(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_after_a_neighbour_sets_an_intermediate_rank() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_after_a_neighbour_sets_an_intermediate_rank(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_before_a_neighbour_sets_an_intermediate_rank() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_before_a_neighbour_sets_an_intermediate_rank(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_reordering_alone_does_not_raise_revision() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::reordering_alone_does_not_raise_revision(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_invalid_neighbour_is_stale_without_changes_or_events() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_invalid_neighbour_is_stale_without_changes_or_events(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_new_issue_is_appended_after_deleted_issues() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_new_issue_is_appended_after_deleted_issues(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_many_new_issues_keep_getting_a_rank() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::many_new_issues_keep_getting_a_rank(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_move_after_a_neighbour_leaves_the_rank_of_a_deleted_issue() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_move_after_a_neighbour_leaves_the_rank_of_a_deleted_issue(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_reordering_inside_a_retired_status_is_not_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_reordering_inside_a_retired_status_is_not_refused(
        &database.storage.issues(),
        database.store_issue_alone(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_exhausted_rank_is_refused_without_changes() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_exhausted_rank_is_refused_without_changes(
        &database.storage.issues(),
        database.store_issue_alone(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

/// Two issues placed after the same neighbour at the same time: both are
/// stored, each with its own rank, and both stay between the neighbour and
/// the issue that followed it (E5-4, D54). The lock of the project makes the
/// second read what the first committed, so the two never take the same gap.
#[tokio::test(flavor = "multi_thread")]
async fn issue_two_moves_after_the_same_neighbour_at_the_same_time_get_distinct_ranks() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let repository = database.storage.issues();
    let project = ProjectId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    let organization = OrganizationId::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    let key = ProjectKey::new("PC");
    let status = Status {
        id: StatusId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
        name: "Por hacer".to_owned(),
    };
    let now = Timestamp::parse_rfc3339("2026-11-27T10:00:00Z").unwrap();
    let draft = |title: &str| {
        Issue::create(
            NewIssue {
                id: IssueId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
                project_id: project,
                organization_id: organization,
                project_key: &key,
                issue_type: IssueType::Task,
                title,
                description: None,
                parent: None,
                status: &status,
            },
            Creation {
                event_id: Id::new_v7(Timestamp::UNIX_EPOCH),
                actor: AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
                now,
            },
        )
        .unwrap()
    };
    let mut created = Vec::new();
    // The neighbour and the issue after it, then the two that move: they
    // start after both, so a placement after the neighbour must fit between
    // it and the next one.
    for title in ["Vecina", "Siguiente", "Primera", "Segunda"] {
        match repository.create(draft(title), &[]).await.unwrap() {
            CreateOutcome::Created(issue) => created.push(issue.0),
            other => panic!("the issue is created: {other:?}"),
        }
    }
    let [neighbour, following, first, second] = created.as_slice() else {
        panic!("four issues were created");
    };
    let later = Timestamp::parse_rfc3339("2026-11-27T11:00:00Z").unwrap();
    let plan = |issue: &Issue| {
        issue
            .transition(
                &status,
                &status,
                Placement::After(neighbour.id()),
                Creation {
                    event_id: Id::new_v7(later),
                    actor: AccountId::new(Id::new_v7(later)),
                    now: later,
                },
                Id::new_v7(later),
            )
            .unwrap()
    };
    let (first_plan, second_plan) = (plan(first), plan(second));

    // The table is held until both moves are waiting for a lock: the two
    // overlap, and it is the lock of the project that puts them in order,
    // not the time they started.
    let (first_result, second_result) = database
        .held_back_until_waiting("issue", 2, || async {
            tokio::join!(
                repository.transition(first_plan, &[]),
                repository.transition(second_plan, &[]),
            )
        })
        .await;

    let SavedTransition::Moved(first_saved) = first_result.unwrap() else {
        panic!("the first move is stored");
    };
    let SavedTransition::Moved(second_saved) = second_result.unwrap() else {
        panic!("the second move is stored");
    };
    let (first_moved, first_events) = *first_saved;
    let (second_moved, second_events) = *second_saved;
    assert_ne!(first_moved.rank(), second_moved.rank());
    for (moved, events) in [
        (&first_moved, &first_events),
        (&second_moved, &second_events),
    ] {
        assert!(moved.rank() > neighbour.rank(), "{:?}", moved.rank());
        assert!(moved.rank() < following.rank(), "{:?}", moved.rank());
        assert_eq!(events.len(), 1);
        assert!(matches!(&events[0], IssueEvent::IssueRanked { .. }));
    }
    // The ranks the moves answered are the ones stored.
    let stored = repository.list(project).await.unwrap();
    for moved in [&first_moved, &second_moved] {
        let Some(found) = stored.iter().find(|issue| issue.id() == moved.id()) else {
            panic!("the moved issue is listed");
        };
        assert_eq!(found.rank(), moved.rank());
        assert_eq!(found.revision(), moved.revision());
    }
    database.drop().await;
}

// Deleting an issue (E4-8, D48)

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_deleted_issue_is_no_longer_seen() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_deleted_issue_is_no_longer_seen(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_deleted_issue_is_neither_edited_nor_moved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_deleted_issue_is_neither_edited_nor_moved(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_issue_with_children_is_not_deleted() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_issue_with_children_is_not_deleted(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_subtasks_are_deleted_with_their_issue() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::subtasks_are_deleted_with_their_issue(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_edit_under_a_deleted_parent_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_edit_under_a_deleted_parent_is_refused(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_blockers_never_wait_in_circle() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::blockers_never_wait_in_circle(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_edit_blocked_by_a_deleted_issue_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_edit_blocked_by_a_deleted_issue_is_refused(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_the_blockers_of_an_issue_are_stored_with_it() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::the_blockers_of_an_issue_are_stored_with_it(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_deletion_and_a_new_child_at_the_same_time_never_both_win() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_deletion_and_a_new_child_at_the_same_time_never_both_win(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_deletion_by_someone_who_may_not_write_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_deletion_by_someone_who_may_not_write_is_refused(&database.storage.issues())
        .await;
    database.drop().await;
}

// Comments (E4-4, D49)

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_comment_is_stored_and_listed_from_the_oldest() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_comment_is_stored_and_listed_from_the_oldest(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_comment_on_a_deleted_issue_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_comment_on_a_deleted_issue_is_refused(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_comment_by_someone_who_may_not_write_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_comment_by_someone_who_may_not_write_is_refused(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_comment_and_a_deletion_at_the_same_time_never_show_a_comment() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_comment_and_a_deletion_at_the_same_time_never_show_a_comment(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

// Attachments (E4-6, D82)

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_file_is_stored_read_and_removed() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_file_is_stored_read_and_removed(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_file_needs_a_writer_and_an_issue_that_is_seen() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_file_needs_a_writer_and_an_issue_that_is_seen(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_the_files_of_an_organization_never_weigh_too_much() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::the_files_of_an_organization_never_weigh_too_much(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_an_issue_never_has_too_many_files() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::an_issue_never_has_too_many_files(&database.storage.issues()).await;
    database.drop().await;
}

// Watching and issue history (E4-7, D50)

#[tokio::test(flavor = "multi_thread")]
async fn issue_watchers_are_idempotent_and_ordered() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::watchers_are_idempotent_and_ordered(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_concurrent_watch_requests_are_idempotent() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::concurrent_watch_requests_are_idempotent(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_unwatch_is_idempotent_and_stores_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::unwatch_is_idempotent_and_stores_its_event(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_watching_or_unwatching_a_deleted_issue_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::watching_or_unwatching_a_deleted_issue_is_refused(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_watch_and_deletion_at_the_same_time_never_show_a_watcher() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_watch_and_deletion_at_the_same_time_never_show_a_watcher(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_history_is_filtered_and_ordered() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::history_is_filtered_and_ordered(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_watch_changes_of_a_pair_never_share_an_instant() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::watch_changes_of_a_pair_never_share_an_instant(&database.storage.issues())
        .await;
    database.drop().await;
}

// The budget of writes of each account (D51).

#[tokio::test(flavor = "multi_thread")]
async fn write_budget_spends_the_budget_and_then_refuses() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    write_budget_contract::spends_the_budget_and_then_refuses(&database.storage.write_budget())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn write_budget_keys_are_apart_and_zero_refuses() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    write_budget_contract::keys_are_apart_and_zero_refuses(&database.storage.write_budget()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn write_budget_skewed_callers_share_one_window() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    write_budget_contract::skewed_callers_share_one_window(&database.storage.write_budget()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn write_budget_writes_at_the_same_time_spend_exactly_the_budget() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    write_budget_contract::writes_at_the_same_time_spend_exactly_the_budget(
        &database.storage.write_budget(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn health_answers_while_the_storage_is_open() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    assert_eq!(database.storage.health().check().await, Ok(()));
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_closing_a_sprint_moves_its_unfinished_issues() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::closing_a_sprint_moves_its_unfinished_issues(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_no_issue_goes_to_a_released_sprint() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::no_issue_goes_to_a_released_sprint(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_edits_racing_a_release_leave_nothing_in_the_closed_sprint() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::edits_racing_a_release_leave_nothing_in_the_closed_sprint(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_release_to_a_closed_sprint_goes_to_the_backlog() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_release_to_a_closed_sprint_goes_to_the_backlog(&database.storage.issues())
        .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_backlog_reordering_ignores_the_status_of_the_neighbour() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_backlog_reordering_ignores_the_status_of_the_neighbour(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_backlog_reordering_next_to_a_planned_issue_is_stale() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_backlog_reordering_next_to_a_planned_issue_is_stale(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_sprint_reordering_stays_inside_its_sprint() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_sprint_reordering_stays_inside_its_sprint(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_sprint_reordering_ignores_the_status_of_the_neighbour() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_sprint_reordering_ignores_the_status_of_the_neighbour(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_backlog_reordering_refuses_neighbours_out_of_the_view() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_backlog_reordering_refuses_neighbours_out_of_the_view(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_backlog_reordering_looks_at_the_sprint_stored() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_backlog_reordering_looks_at_the_sprint_stored(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_reordering_finds_the_neighbour_where_it_is_seen() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_reordering_finds_the_neighbour_where_it_is_seen(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_backlog_reordering_inside_a_retired_status_is_not_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_backlog_reordering_inside_a_retired_status_is_not_refused(
        &database.storage.issues(),
        database.store_issue_alone(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_a_backlog_reordering_with_an_exhausted_rank_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::a_backlog_reordering_with_an_exhausted_rank_is_refused(
        &database.storage.issues(),
        database.store_issue_alone(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_sessions_that_ended_long_ago_are_forgotten() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    session_contract::sessions_that_ended_long_ago_are_forgotten(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_codes_that_ended_long_ago_are_forgotten() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    reset_contract::codes_that_ended_long_ago_are_forgotten(
        &database.storage.password_resets(),
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

// The choice of plugins (E11-4).

#[tokio::test(flavor = "multi_thread")]
async fn plugin_choices_are_saved_one_after_the_other() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, _) = database.organization_with_member()().await;
    let expected = plugin_contract::choices_are_saved_one_after_the_other(
        &database.storage.plugin_choices(),
        ceiba_plugins::domain::OrganizationId::new(organization.as_id()),
        || ceiba_kernel::Id::new_v7(ceiba_kernel::Timestamp::UNIX_EPOCH),
        ceiba_kernel::Timestamp::UNIX_EPOCH,
    )
    .await;
    let mut stored = database.stored_event_ids()().await;
    stored.sort();
    let mut expected = expected;
    expected.sort();
    assert_eq!(stored, expected);
    database.drop().await;
}

/// What makes a plugin keep something of an organization: `1` is a new
/// identifier, `2` an account and `3` the organization.
fn something_of(plugin: ceiba_plugins::domain::Plugin) -> &'static str {
    match plugin {
        ceiba_plugins::domain::Plugin::Notifications => {
            "INSERT INTO notification (id, recipient_id, event_id, organization_id, project_id,
                     issue_id, issue_number, issue_title, actor_name, reason, occurred_at)
                 VALUES ($1::uuid, $2::uuid, (SELECT id FROM change_event LIMIT 1), $3::uuid, $1::uuid,
                     $1::uuid, 1, 'Una', 'ana', 'assigned', '2026-12-23T00:00:00.000000Z')"
        }
        ceiba_plugins::domain::Plugin::Email => {
            "INSERT INTO email_preference (account_id, organization_id, wanted, language)
                 SELECT $2::uuid, $3::uuid, true, 'es' WHERE $1::uuid IS NOT NULL"
        }
        ceiba_plugins::domain::Plugin::GitHub => {
            "INSERT INTO github_repository (id, organization_id, project_id, name, canonical_name,
                     token, connected_by, connected_at, next_sync_at)
                 VALUES ($1::uuid, $3::uuid, $1::uuid, 'a/b', 'a/b', 'sealed', $2::uuid, '2026-12-23T00:00:00.000000Z', '2026-12-23T00:00:00.000000Z')"
        }
        ceiba_plugins::domain::Plugin::Mcp => {
            "INSERT INTO access_token (id, account_id, organization_id, name, access, token_hash,
                     credential_version, created_at, expires_at)
                 VALUES ($1::uuid, $2::uuid, $3::uuid, 'Claude', 'write', $1::text, 1, '2026-12-23T00:00:00.000000Z', '2026-12-23T00:00:00.000000Z')"
        }
        ceiba_plugins::domain::Plugin::Ai => {
            "INSERT INTO ai_connection (organization_id, api_key, model, connected_by, connected_at)
                 SELECT $3::uuid, 'sealed', 'best', $2::uuid, '2026-12-23T00:00:00.000000Z'::timestamptz WHERE $1::uuid IS NOT NULL"
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_data_of_a_plugin_not_in_use_is_erased() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let members = [
        database.organization_with_member()().await,
        database.organization_with_member()().await,
    ];
    let pool = PgPool::connect(&database.url).await.unwrap();
    let without =
        ceiba_plugins::domain::InstalledPlugins::only([ceiba_plugins::domain::Plugin::Ai]).unwrap();
    let expected = plugin_contract::only_the_data_of_a_plugin_not_in_use_is_erased(
        &database.storage.plugin_choices(),
        &database
            .storage
            .clone()
            .with_plugins(without)
            .plugin_choices(),
        members.map(|(organization, _)| {
            ceiba_plugins::domain::OrganizationId::new(organization.as_id())
        }),
        async |organization, plugin| {
            let (_, account) = members
                .iter()
                .find(|(known, _)| known.as_id() == organization.as_id())
                .unwrap();
            sqlx::query(something_of(plugin))
                .bind(Id::new_v7(Timestamp::UNIX_EPOCH).to_string())
                .bind(account.as_id().to_string())
                .bind(organization.as_id().to_string())
                .execute(&pool)
                .await
                .unwrap();
        },
    )
    .await;
    let stored = database.stored_event_ids()().await;
    // With the choice before them.
    assert_eq!(stored.len(), expected.len() + 1);
    assert!(expected.iter().all(|event| stored.contains(event)));
    pool.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_project_turns_its_own_plugins_off() {
    use ceiba_plugins::application::ports::PluginChoiceRepository as _;

    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, account) = database.organization_with_member()().await;
    let organization = ceiba_plugins::domain::OrganizationId::new(organization.as_id());
    let pool = PgPool::connect(&database.url).await.unwrap();
    let projects = [("UNO", "AAAABBBBCCCC"), ("DOS", "DDDDEEEEFFFF")];
    let ids = projects.map(|_| Id::new_v7(Timestamp::UNIX_EPOCH));
    for ((key, code), id) in projects.into_iter().zip(ids) {
        sqlx::query(
            "INSERT INTO project (id, organization_id, key, name, template, code, revision,
                                  members_revision, created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3, $3, 'scrum', $4, 1, 1,
                     '2026-12-23T00:00:00.000000Z', '2026-12-23T00:00:00.000000Z')",
        )
        .bind(id.to_string())
        .bind(organization.as_id().to_string())
        .bind(key)
        .bind(code)
        .execute(&pool)
        .await
        .unwrap();
    }
    let [project, other] = ids.map(ceiba_plugins::domain::ProjectId::new);
    let choices = database.storage.plugin_choices();
    let mut expected =
        plugin_contract::each_project_turns_its_own_off(&choices, organization, [project, other])
            .await;
    let mut stored = database.stored_event_ids()().await;
    stored.sort();
    expected.sort();
    assert_eq!(stored, expected);

    // What it turned off goes with the project, and nothing else is stored
    // for it, nor for the project of another organization.
    sqlx::query("DELETE FROM project WHERE id = $1::uuid")
        .bind(project.as_id().to_string())
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(choices.off_in(project).await.unwrap(), []);
    for (organization_id, project_id) in [
        (organization, project),
        (
            ceiba_plugins::domain::OrganizationId::new(project.as_id()),
            other,
        ),
    ] {
        let turned = ceiba_plugins::domain::ProjectPluginTurned {
            event_id: Id::new_v7(Timestamp::UNIX_EPOCH),
            organization_id,
            project_id,
            plugin: ceiba_plugins::domain::Plugin::GitHub,
            on: false,
            account_id: ceiba_plugins::domain::AccountId::new(account.as_id()),
            occurred_at: Timestamp::UNIX_EPOCH,
        };
        assert_eq!(
            choices.turn(&turned).await.unwrap(),
            ceiba_plugins::application::ports::TurnOutcome::ProjectGone
        );
    }
    assert_eq!(database.stored_event_ids()().await.len(), expected.len());
    pool.close().await;
    database.drop().await;
}

// The notifications (E9-1).

#[tokio::test(flavor = "multi_thread")]
async fn notifications_are_kept_once_read_and_forgotten() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, account) = database.organization_with_member()().await;
    // Three stored events, for the notifications to tell.
    let events = plugin_contract::three_events(
        &database.storage.plugin_choices(),
        ceiba_plugins::domain::OrganizationId::new(organization.as_id()),
    )
    .await;
    notification_contract::notifications_are_kept_once_read_and_forgotten(
        &database.storage.notifications(),
        ceiba_notifications::domain::AccountId::new(account.as_id()),
        ceiba_notifications::domain::OrganizationId::new(organization.as_id()),
        events,
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_not_read_in_time_is_taken_once() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, ana) = database.organization_with_member()().await;
    let (_, luis) = database.organization_with_member()().await;
    let events = plugin_contract::three_events(
        &database.storage.plugin_choices(),
        ceiba_plugins::domain::OrganizationId::new(organization.as_id()),
    )
    .await;
    notification_contract::what_is_not_read_in_time_is_taken_once(
        &database.storage.notifications(),
        [ana, luis].map(|one| ceiba_notifications::domain::AccountId::new(one.as_id())),
        ceiba_notifications::domain::OrganizationId::new(organization.as_id()),
        events,
    )
    .await;
    database.drop().await;
}

// The provider of artificial intelligence (E14-2).

#[tokio::test(flavor = "multi_thread")]
async fn an_organization_has_one_ai_connection_at_most() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, account) = database.organization_with_member()().await;
    let (other, _) = database.organization_with_member()().await;
    let [organization, other] =
        [organization, other].map(|one| ceiba_ai::domain::OrganizationId::new(one.as_id()));
    ai_contract::an_organization_has_one_connection_at_most(
        &database.storage.ai_connections(),
        ceiba_ai::domain::AccountId::new(account.as_id()),
        organization,
        other,
    )
    .await;
    database.drop().await;
}

// What each person prefers of the emails (E15-3).

#[tokio::test(flavor = "multi_thread")]
async fn email_preferences_are_kept_for_each_person() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, ana) = database.organization_with_member()().await;
    let (_, luis) = database.organization_with_member()().await;
    preference_contract::preferences_are_kept_for_each_person(
        &database.storage.email_preferences(),
        [ana, luis].map(|one| ceiba_email::domain::AccountId::new(one.as_id())),
        ceiba_email::domain::OrganizationId::new(organization.as_id()),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_is_found_by_its_hash_and_by_its_id() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    token_contract::a_token_is_found_by_its_hash_and_by_its_id(
        &database.storage.access_tokens(),
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_tokens_of_the_person_there_are_listed() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    token_contract::only_the_tokens_of_the_person_there_are_listed(
        &database.storage.access_tokens(),
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_is_stored_with_its_event_or_not_at_all() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    token_contract::a_token_is_stored_with_its_event_or_not_at_all(
        &database.storage.access_tokens(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_is_revoked_once() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    token_contract::a_token_is_revoked_once(
        &database.storage.access_tokens(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_tokens_ended_long_ago_are_forgotten() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    token_contract::only_tokens_ended_long_ago_are_forgotten(
        &database.storage.access_tokens(),
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

// The repositories of GitHub (E12-1, E12-2).

#[tokio::test(flavor = "multi_thread")]
async fn repositories_are_connected_once_and_disconnected() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, account) = database.organization_with_member()().await;
    let place = github_contract::Place {
        account: ceiba_github::domain::AccountId::new(account.as_id()),
        organization: ceiba_github::domain::OrganizationId::new(organization.as_id()),
    };
    github_contract::repositories_are_connected_once_and_disconnected(
        &database.storage.github(),
        place,
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn links_are_stored_replaced_and_removed() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, account) = database.organization_with_member()().await;
    let place = github_contract::Place {
        account: ceiba_github::domain::AccountId::new(account.as_id()),
        organization: ceiba_github::domain::OrganizationId::new(organization.as_id()),
    };
    github_contract::links_are_stored_replaced_and_removed(&database.storage.github(), place).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_is_taken_once_when_it_is_due() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let (organization, account) = database.organization_with_member()().await;
    let place = github_contract::Place {
        account: ceiba_github::domain::AccountId::new(account.as_id()),
        organization: ceiba_github::domain::OrganizationId::new(organization.as_id()),
    };
    github_contract::a_repository_is_taken_once_when_it_is_due(&database.storage.github(), place)
        .await;
    database.drop().await;
}

// The version repository and the version of the issues (E7-1, D84).

#[tokio::test(flavor = "multi_thread")]
async fn version_a_new_version_is_found() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    version_contract::a_new_version_is_found(&database.storage.versions()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn version_versions_are_listed_by_creation_time() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    version_contract::versions_are_listed_by_creation_time(&database.storage.versions()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn version_a_name_is_taken_once_per_project() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    version_contract::a_name_is_taken_once_per_project(&database.storage.versions()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn version_a_change_is_saved_from_its_revision() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    version_contract::a_change_is_saved_from_its_revision(&database.storage.versions()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn version_events_are_stored_with_their_change() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    version_contract::events_are_stored_with_their_change(
        &database.storage.versions(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_releasing_a_version_moves_its_open_issues() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::releasing_a_version_moves_its_open_issues(
        &database.storage.issues(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_no_issue_goes_to_a_released_version() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::no_issue_goes_to_a_released_version(&database.storage.issues()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_edits_racing_a_release_leave_nothing_open_in_the_released_version() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    issue_contract::edits_racing_a_release_leave_nothing_open_in_the_released_version(
        &database.storage.issues(),
    )
    .await;
    database.drop().await;
}

// The saved filter repository (E8-2).

#[tokio::test(flavor = "multi_thread")]
async fn filter_a_new_filter_is_found_as_it_was_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::a_new_filter_is_found_as_it_was_saved(&database.storage.saved_filters()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filter_own_and_shared_filters_are_listed() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::own_and_shared_filters_are_listed(&database.storage.saved_filters()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filter_a_change_is_saved_from_its_revision() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::a_change_is_saved_from_its_revision(&database.storage.saved_filters()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filter_a_filter_is_deleted_from_its_revision() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::a_filter_is_deleted_from_its_revision(&database.storage.saved_filters()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filter_each_owner_keeps_a_limited_number_in_a_project() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::each_owner_keeps_a_limited_number_in_a_project(
        &database.storage.saved_filters(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filter_two_saves_at_once_do_not_pass_the_limit() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::two_saves_at_once_do_not_pass_the_limit(&database.storage.saved_filters())
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn filter_events_are_stored_with_their_change() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    filter_contract::events_are_stored_with_their_change(
        &database.storage.saved_filters(),
        database.stored_event_ids(),
    )
    .await;
}

// The activity of a project (E10-2, D96) and what its reports count (E10-1,
// D97).

/// The log of the storage, with a connection to write what it reads.
struct PostgresLog<'a> {
    database: &'a TestDatabase,
    writer: PgPool,
}

impl<'a> PostgresLog<'a> {
    async fn of(database: &'a TestDatabase) -> Self {
        let writer = PgPool::connect(&database.url).await.unwrap();
        Self { database, writer }
    }

    async fn write(&self, kind: &str, payload: String, id: Id, at: Timestamp) {
        sqlx::query(
            "INSERT INTO change_event (id, kind, payload, occurred_at, created_at, updated_at)
             VALUES ($1::uuid, $2, $3::jsonb, $4::timestamptz, $4::timestamptz, $4::timestamptz)",
        )
        .bind(id.to_string())
        .bind(kind)
        .bind(payload)
        .bind(at.to_string())
        .execute(&self.writer)
        .await
        .unwrap();
    }
}

impl log_contract::Recorder for PostgresLog<'_> {
    async fn record(&self, project: LoggedProject, entry: &Activity) {
        let (kind, payload) = project_log::row_of(project, entry);
        self.write(kind, payload, entry.id, entry.at).await;
    }

    async fn record_change(&self, project: LoggedProject, change: &ProjectChange) {
        let (kind, payload) = project_log::change_row_of(project, &change.what);
        self.write(kind, payload, Id::new_v7(change.at), change.at)
            .await;
    }
}

impl ProjectLog for PostgresLog<'_> {
    async fn activity(
        &self,
        project: LoggedProject,
        after: Option<Id>,
        limit: usize,
    ) -> Result<Vec<Activity>, ceiba_insights::application::ports::StorageError> {
        self.database
            .storage
            .project_log()
            .activity(project, after, limit)
            .await
    }

    async fn changes(
        &self,
        project: LoggedProject,
    ) -> Result<Vec<ProjectChange>, ceiba_insights::application::ports::StorageError> {
        self.database.storage.project_log().changes(project).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn log_everything_comes_back_newest_first() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::everything_comes_back_newest_first(&log).await;
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_entries_of_one_instant_go_by_identifier() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::entries_of_one_instant_go_by_identifier(&log).await;
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_a_page_starts_after_its_cursor() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::a_page_starts_after_its_cursor(&log).await;
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_each_project_has_its_own() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::each_project_has_its_own(&log).await;
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_a_deleted_issue_leaves_only_its_deletion() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::a_deleted_issue_leaves_only_its_deletion(&log).await;
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_leaves_out_what_is_no_news() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    let project = LoggedProject::new(Id::new_v7(Timestamp::UNIX_EPOCH));
    for kind in project_log::LEFT_OUT {
        let entry = Activity {
            id: Id::new_v7(Timestamp::UNIX_EPOCH),
            actor: ceiba_insights::domain::AccountId::new(Id::new_v7(Timestamp::UNIX_EPOCH)),
            at: Timestamp::UNIX_EPOCH,
            what: Happening::ProjectEdited,
        };
        let (_, payload) = project_log::row_of(project, &entry);
        log.write(kind, payload, entry.id, entry.at).await;
    }
    assert_eq!(log.activity(project, None, 100).await.unwrap(), []);
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_every_change_reads_back_in_order() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::every_change_reads_back_in_order(&log).await;
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn log_each_project_counts_its_own_changes() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    log_contract::each_project_counts_its_own_changes(&log).await;
    log.writer.close().await;
    database.drop().await;
}

/// The change of another field of an issue is not even read.
#[tokio::test(flavor = "multi_thread")]
async fn log_changes_leave_out_what_the_reports_do_not_count() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    let log = PostgresLog::of(&database).await;
    let new_id = || Id::new_v7(Timestamp::UNIX_EPOCH);
    let project = LoggedProject::new(new_id());
    let of = project.as_id();
    for (kind, payload) in [
        (
            "IssueFieldChanged",
            format!(r#"{{"project_id":"{of}","field":"title"}}"#),
        ),
        ("CommentAdded", format!(r#"{{"project_id":"{of}"}}"#)),
    ] {
        log.write(kind, payload, new_id(), Timestamp::UNIX_EPOCH)
            .await;
    }
    assert_eq!(log.changes(project).await.unwrap(), []);
    log.writer.close().await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_offer_of_ownership_is_stored_with_its_event() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_offer_of_ownership_is_stored_with_its_event(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_offer_of_ownership_only_replaces_the_one_it_names() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_offer_of_ownership_only_replaces_the_one_it_names(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_offer_of_ownership_with_a_member_that_changed_is_refused() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_offer_of_ownership_with_a_member_that_changed_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_transfer_of_ownership_ends_once() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_transfer_of_ownership_ends_once(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_handover_of_ownership_changes_both_members() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_handover_of_ownership_changes_both_members(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_handover_of_ownership_that_cannot_be_saved_changes_nothing() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_handover_of_ownership_that_cannot_be_saved_changes_nothing(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_password_change_ends_an_offer_of_ownership() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_password_change_ends_an_offer_of_ownership(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_the_password_of_an_owner_is_not_reset() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::the_password_of_an_owner_is_not_reset(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_accepting_while_the_password_is_reset_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::accepting_while_the_password_is_reset_saves_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_transfer_of_ownership_with_the_wrong_members_is_an_error() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_transfer_of_ownership_with_the_wrong_members_is_an_error(
        &database.storage.organizations(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_offers_of_ownership_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::simultaneous_offers_of_ownership_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_accepting_and_cancelling_a_transfer_at_once_save_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::accepting_and_cancelling_a_transfer_at_once_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_accepting_while_being_expelled_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::accepting_while_being_expelled_saves_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_activation_is_saved_with_every_membership_or_not_at_all() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::an_activation_is_saved_with_every_membership_or_not_at_all(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
        database.join_another_organization(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_accepting_while_the_account_is_deactivated_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::accepting_while_the_account_is_deactivated_saves_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_joining_another_organization_is_saved_whole_or_not_at_all() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::joining_another_organization_is_saved_whole_or_not_at_all(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
        database.join_another_organization(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_joining_twice_at_once_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::joining_twice_at_once_saves_exactly_one(
        &database.storage.organizations(),
        database.join_another_organization(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_password_is_not_reset_after_joining_another_organization() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_password_is_not_reset_after_joining_another_organization(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.join_another_organization(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_who_left_comes_back_over_their_membership() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::who_left_comes_back_over_their_membership(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_of_coming_back_and_another_change_exactly_one_is_saved() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::of_coming_back_and_another_change_exactly_one_is_saved(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_password_is_not_reset_after_leaving() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::a_password_is_not_reset_after_leaving(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.join_another_organization(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_joining_while_the_account_changes_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::joining_while_the_account_changes_saves_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.join_another_organization(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_another_organization_is_saved_whole_or_not_at_all() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_another_organization_is_saved_whole_or_not_at_all(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_never_passes_the_limit() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_never_passes_the_limit(&database.storage.organizations()).await;
    database.drop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_another_while_the_account_changes_saves_exactly_one() {
    let Some(database) = TestDatabase::create().await else {
        return;
    };
    organization_contract::founding_another_while_the_account_changes_saves_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
    database.drop().await;
}
