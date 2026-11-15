//! The SQLite repositories honour the contracts of their ports: the same
//! cases the in-memory repositories pass in `ceiba-identity`.

#![allow(clippy::unwrap_used)]

use ceiba_identity::domain::Account;
use ceiba_identity::testing::account_repository_contract as contract;
use ceiba_identity::testing::organization_repository_contract as organization_contract;
use ceiba_identity::testing::password_reset_repository_contract as reset_contract;
use ceiba_identity::testing::session_repository_contract as session_contract;
use ceiba_kernel::Id;
use ceiba_projects::domain as projects;
use ceiba_projects::testing::project_repository_contract as project_contract;
use ceiba_storage_sql::sqlite::SqliteStorage;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

/// A fresh database file in a directory that is deleted when dropped.
struct TestDatabase {
    directory: TempDir,
    storage: SqliteStorage,
}

impl TestDatabase {
    async fn create() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let storage = SqliteStorage::open(&directory.path().join("ceiba.db"))
            .await
            .unwrap();
        Self { directory, storage }
    }

    /// Stores an account of no organization straight in the file, behind
    /// the adapter's back: no port makes one.
    fn store_account_alone(&self) -> impl AsyncFn(&Account) {
        let path = self.directory.path().join("ceiba.db");
        async move |account: &Account| {
            let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO account
                     (id, username, email, password_hash, credential_version, active,
                      created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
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

    /// Stores an organization with one member straight in the file, behind
    /// the adapter's back: projects refer to both, and no port founds a
    /// second organization yet (E18). Returns their identifiers.
    fn organization_with_member(
        &self,
    ) -> impl AsyncFn() -> (projects::OrganizationId, projects::AccountId) {
        let path = self.directory.path().join("ceiba.db");
        async move || {
            let organization = Id::new_v7(ceiba_kernel::Timestamp::UNIX_EPOCH);
            let account = Id::new_v7(ceiba_kernel::Timestamp::UNIX_EPOCH);
            let now = "2026-11-13T10:00:00.000Z";
            let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
                .await
                .unwrap();
            // The identifiers double as the unique username, email and code.
            sqlx::query(
                "INSERT INTO account
                     (id, username, email, password_hash, credential_version, active,
                      created_at, updated_at)
                 VALUES (?1, ?1, ?1, 'hash', 1, 1, ?2, ?2)",
            )
            .bind(account.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
                 VALUES (?1, 'Organización', ?1, 1, ?2, ?2)",
            )
            .bind(organization.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization_member
                     (organization_id, account_id, role, revision, created_at, updated_at)
                 VALUES (?1, ?2, 'owner', 1, ?3, ?3)",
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

    /// Stores a new account as a member of `organization` straight
    /// in the file, behind the adapter's back, as the identity module
    /// would. Returns its identifier.
    fn member_of(&self) -> impl AsyncFn(projects::OrganizationId) -> projects::AccountId {
        let path = self.directory.path().join("ceiba.db");
        async move |organization: projects::OrganizationId| {
            let account = Id::new_v7(ceiba_kernel::Timestamp::UNIX_EPOCH);
            let now = "2026-11-13T10:00:00.000Z";
            let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO account
                     (id, username, email, password_hash, credential_version, active,
                      created_at, updated_at)
                 VALUES (?1, ?1, ?1, 'hash', 1, 1, ?2, ?2)",
            )
            .bind(account.to_string())
            .bind(now)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO organization_member
                     (organization_id, account_id, role, revision, created_at, updated_at)
                 VALUES (?1, ?2, 'member', 1, ?3, ?3)",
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

    /// Reads the stored events straight from the file, behind the adapter's
    /// back.
    fn stored_event_ids(&self) -> impl AsyncFn() -> Vec<Id> {
        let path = self.directory.path().join("ceiba.db");
        async move || {
            let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path))
                .await
                .unwrap();
            let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM change_event")
                .fetch_all(&pool)
                .await
                .unwrap();
            pool.close().await;
            ids.iter().map(|id| id.parse().unwrap()).collect()
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_repository_has_no_accounts() {
    let database = TestDatabase::create().await;
    contract::an_empty_repository_has_no_accounts(&database.storage.accounts()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_never_creates_an_account() {
    let database = TestDatabase::create().await;
    contract::save_never_creates_an_account(
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_username_with_all_its_data() {
    let database = TestDatabase::create().await;
    contract::a_saved_account_is_found_by_username_with_all_its_data(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_account_is_found_by_id() {
    let database = TestDatabase::create().await;
    contract::a_saved_account_is_found_by_id(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn accounts_are_found_by_their_ids() {
    let database = TestDatabase::create().await;
    contract::accounts_are_found_by_their_ids(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn save_refuses_an_email_taken_by_another_account() {
    let database = TestDatabase::create().await;
    contract::save_refuses_an_email_taken_by_another_account(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saving_the_same_account_again_updates_it() {
    let database = TestDatabase::create().await;
    contract::saving_the_same_account_again_updates_it(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_password_is_stored_with_its_event() {
    let database = TestDatabase::create().await;
    contract::a_changed_password_is_stored_with_its_event(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_read_before_a_password_change_does_not_overwrite_it() {
    let database = TestDatabase::create().await;
    contract::a_copy_read_before_a_password_change_does_not_overwrite_it(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_password_changes_save_exactly_one() {
    let database = TestDatabase::create().await;
    contract::simultaneous_password_changes_save_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_events_are_stored_with_the_account() {
    let database = TestDatabase::create().await;
    contract::the_events_are_stored_with_the_account(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_save_stores_no_event() {
    let database = TestDatabase::create().await;
    contract::a_refused_save_stores_no_event(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_event_that_cannot_be_stored_leaves_the_account_as_it_was() {
    let database = TestDatabase::create().await;
    contract::an_event_that_cannot_be_stored_leaves_the_account_as_it_was(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_empty_repository_has_no_organization() {
    let database = TestDatabase::create().await;
    organization_contract::an_empty_repository_has_no_organization(
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_registrations_of_one_username_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::simultaneous_registrations_of_one_username_save_exactly_one(
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_memberships_are_found_by_account_and_by_organization() {
    let database = TestDatabase::create().await;
    organization_contract::memberships_are_found_by_account_and_by_organization(
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_member_one_revision_ahead_is_saved_with_its_events() {
    let database = TestDatabase::create().await;
    organization_contract::a_member_one_revision_ahead_is_saved_with_its_events(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_stale_copy_of_a_member_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::a_stale_copy_of_a_member_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_saves_of_one_member_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::simultaneous_saves_of_one_member_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_never_has_two_owners() {
    let database = TestDatabase::create().await;
    organization_contract::an_organization_never_has_two_owners(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_never_loses_its_owner() {
    let database = TestDatabase::create().await;
    organization_contract::an_organization_never_loses_its_owner(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_expelled_member_is_stored_as_expelled() {
    let database = TestDatabase::create().await;
    organization_contract::an_expelled_member_is_stored_as_expelled(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_foundings_with_one_username_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::simultaneous_foundings_with_one_username_save_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_stores_the_account_the_organization_and_its_owner() {
    let database = TestDatabase::create().await;
    organization_contract::founding_stores_the_account_the_organization_and_its_owner(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_refuses_when_an_organization_exists() {
    let database = TestDatabase::create().await;
    organization_contract::founding_refuses_when_an_organization_exists(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_foundings_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::simultaneous_foundings_save_exactly_one(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_founding_refuses_a_taken_username_or_email() {
    let database = TestDatabase::create().await;
    organization_contract::founding_refuses_a_taken_username_or_email(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.store_account_alone(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_registering_a_member_stores_the_account_and_its_membership() {
    let database = TestDatabase::create().await;
    organization_contract::registering_a_member_stores_the_account_and_its_membership(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_register_member_refuses_a_taken_username_or_email() {
    let database = TestDatabase::create().await;
    organization_contract::register_member_refuses_a_taken_username_or_email(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_event_that_cannot_be_stored_leaves_nothing() {
    let database = TestDatabase::create().await;
    organization_contract::an_event_that_cannot_be_stored_leaves_nothing(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_saved_session_is_found_by_token_hash_and_by_id() {
    let database = TestDatabase::create().await;
    session_contract::a_saved_session_is_found_by_token_hash_and_by_id(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_unknown_session_is_not_found() {
    let database = TestDatabase::create().await;
    session_contract::an_unknown_session_is_not_found(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_sessions_are_listed_by_account() {
    let database = TestDatabase::create().await;
    session_contract::sessions_are_listed_by_account(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_saving_a_session_again_updates_it() {
    let database = TestDatabase::create().await;
    session_contract::saving_a_session_again_updates_it(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_older_copy_never_lowers_the_credential_version() {
    let database = TestDatabase::create().await;
    session_contract::an_older_copy_never_lowers_the_credential_version(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_two_sessions_never_share_a_token_hash() {
    let database = TestDatabase::create().await;
    session_contract::two_sessions_never_share_a_token_hash(
        &database.storage.sessions(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_the_events_are_stored_with_the_session() {
    let database = TestDatabase::create().await;
    session_contract::the_events_are_stored_with_the_session(
        &database.storage.sessions(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_an_event_that_cannot_be_stored_leaves_the_session_as_it_was() {
    let database = TestDatabase::create().await;
    session_contract::an_event_that_cannot_be_stored_leaves_the_session_as_it_was(
        &database.storage.sessions(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn session_a_revoked_session_is_never_overwritten_by_an_older_copy() {
    let database = TestDatabase::create().await;
    session_contract::a_revoked_session_is_never_overwritten_by_an_older_copy(
        &database.storage.sessions(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_saved_code_is_found_by_token_hash_with_all_its_data() {
    let database = TestDatabase::create().await;
    reset_contract::a_saved_code_is_found_by_token_hash_with_all_its_data(
        &database.storage.password_resets(),
        &database.storage.organizations(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_using_a_code_is_stored_and_final() {
    let database = TestDatabase::create().await;
    reset_contract::using_a_code_is_stored_and_final(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_two_codes_never_share_a_token_hash() {
    let database = TestDatabase::create().await;
    reset_contract::two_codes_never_share_a_token_hash(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_the_events_are_stored_with_the_code() {
    let database = TestDatabase::create().await;
    reset_contract::the_events_are_stored_with_the_code(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_membership_of_another_account_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::a_membership_of_another_account_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_one_revision_ahead_is_saved_with_its_events() {
    let database = TestDatabase::create().await;
    organization_contract::an_organization_one_revision_ahead_is_saved_with_its_events(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_stale_copy_of_an_organization_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::a_stale_copy_of_an_organization_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_saves_of_one_organization_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::simultaneous_saves_of_one_organization_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_change_by_an_actor_that_changed_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::an_organization_change_by_an_actor_that_changed_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_registration_with_a_replaced_team_code_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::a_registration_with_a_replaced_team_code_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_organization_change_by_a_deactivated_actor_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::an_organization_change_by_a_deactivated_actor_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_an_empty_repository_has_no_projects() {
    let database = TestDatabase::create().await;
    project_contract::an_empty_repository_has_no_projects(&database.storage.projects()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_project_is_read_back_with_its_admin() {
    let database = TestDatabase::create().await;
    project_contract::a_new_project_is_read_back_with_its_admin(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_another_organization_may_have_the_same_key() {
    let database = TestDatabase::create().await;
    project_contract::another_organization_may_have_the_same_key(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_new_project_is_stored_with_its_events() {
    let database = TestDatabase::create().await;
    project_contract::a_new_project_is_stored_with_its_events(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_key_taken_in_the_organization_stores_nothing() {
    let database = TestDatabase::create().await;
    project_contract::a_key_taken_in_the_organization_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_of_two_projects_saved_at_once_with_one_key_only_one_is_saved() {
    let database = TestDatabase::create().await;
    project_contract::of_two_projects_saved_at_once_with_one_key_only_one_is_saved(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_membership_of_another_project_is_an_error() {
    let database = TestDatabase::create().await;
    project_contract::a_membership_of_another_project_is_an_error(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_the_projects_of_a_member_are_found_with_its_membership() {
    let database = TestDatabase::create().await;
    project_contract::the_projects_of_a_member_are_found_with_its_membership(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_the_members_is_read_back() {
    let database = TestDatabase::create().await;
    project_contract::a_change_of_the_members_is_read_back(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_the_members_is_stored_with_its_events() {
    let database = TestDatabase::create().await;
    project_contract::a_change_of_the_members_is_stored_with_its_events(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_the_members_read_before_another_stores_nothing() {
    let database = TestDatabase::create().await;
    project_contract::a_change_of_the_members_read_before_another_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_of_two_changes_of_the_members_at_once_only_one_is_saved() {
    let database = TestDatabase::create().await;
    project_contract::of_two_changes_of_the_members_at_once_only_one_is_saved(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_of_a_membership_of_another_project_is_an_error() {
    let database = TestDatabase::create().await;
    project_contract::a_change_of_a_membership_of_another_project_is_an_error(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_someone_whose_membership_would_not_count_is_not_added() {
    let database = TestDatabase::create().await;
    project_contract::someone_whose_membership_would_not_count_is_not_added(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_membership_is_revoked_only_while_it_does_not_count() {
    let database = TestDatabase::create().await;
    project_contract::a_membership_is_revoked_only_while_it_does_not_count(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_standing_is_kept_only_when_newer() {
    let database = TestDatabase::create().await;
    project_contract::a_standing_is_kept_only_when_newer(
        &database.storage.projects(),
        database.organization_with_member(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_creator_whose_membership_would_not_count_creates_nothing() {
    let database = TestDatabase::create().await;
    project_contract::a_creator_whose_membership_would_not_count_creates_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing() {
    let database = TestDatabase::create().await;
    project_contract::a_change_by_an_actor_whose_membership_no_longer_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_taking_away_the_last_admin_that_counts_stores_nothing() {
    let database = TestDatabase::create().await;
    project_contract::taking_away_the_last_admin_that_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_role_change_is_read_back() {
    let database = TestDatabase::create().await;
    project_contract::a_role_change_is_read_back(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_demoting_the_last_admin_that_counts_stores_nothing() {
    let database = TestDatabase::create().await;
    project_contract::demoting_the_last_admin_that_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_role_change_of_a_membership_that_no_longer_counts_stores_nothing() {
    let database = TestDatabase::create().await;
    project_contract::a_role_change_of_a_membership_that_no_longer_counts_stores_nothing(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_a_project_whose_creator_is_no_admin_is_an_error() {
    let database = TestDatabase::create().await;
    project_contract::a_project_whose_creator_is_no_admin_is_an_error(
        &database.storage.projects(),
        database.organization_with_member(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn project_the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one() {
    let database = TestDatabase::create().await;
    project_contract::the_owner_whose_membership_no_longer_counts_takes_over_with_a_new_one(
        &database.storage.projects(),
        database.organization_with_member(),
        database.member_of(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_member_change_by_an_actor_that_changed_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::a_member_change_by_an_actor_that_changed_is_refused(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_a_member_change_by_a_deactivated_actor_is_refused() {
    let database = TestDatabase::create().await;
    organization_contract::a_member_change_by_a_deactivated_actor_is_refused(
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_an_actor_changing_its_own_membership_is_checked_before_the_change() {
    let database = TestDatabase::create().await;
    organization_contract::an_actor_changing_its_own_membership_is_checked_before_the_change(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_admins_expelling_each_other_at_once_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::admins_expelling_each_other_at_once_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn organization_simultaneous_saves_of_one_member_by_one_actor_save_exactly_one() {
    let database = TestDatabase::create().await;
    organization_contract::simultaneous_saves_of_one_member_by_one_actor_save_exactly_one(
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_code_issued_by_someone_who_changed_is_not_stored() {
    let database = TestDatabase::create().await;
    reset_contract::a_code_issued_by_someone_who_changed_is_not_stored(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_code_is_issued_only_once() {
    let database = TestDatabase::create().await;
    reset_contract::a_code_is_issued_only_once(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        database.stored_event_ids(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn reset_a_code_issued_by_a_deactivated_account_is_not_stored() {
    let database = TestDatabase::create().await;
    reset_contract::a_code_issued_by_a_deactivated_account_is_not_stored(
        &database.storage.password_resets(),
        &database.storage.organizations(),
        &database.storage.accounts(),
        database.stored_event_ids(),
    )
    .await;
}
