use ceiba_projects::application::ports::{
    CreateProjectOutcome, DeleteProjectOutcome, ProjectRepository, SaveCodeOutcome,
    SaveDetailsOutcome, SaveMembersOutcome, StorageError,
};
use ceiba_projects::domain::{
    AccountId, Membership, MembershipChange, OrganizationId, OrganizationStanding, Project,
    ProjectCode, ProjectDescription, ProjectEvent, ProjectId, ProjectKey, ProjectRules, Role,
    members_after, removes_an_admin,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::{into_project_error, project_storage_error};
use crate::event_row::project_event_row;
use crate::project_row::{
    ProjectColumns, check_changes_of, check_creator_of, check_membership_of, is_code_conflict,
    is_key_conflict, membership_from_columns, project_from_columns, role_to_text,
    standing_from_columns, template_to_text,
};

/// Projects in the `project` table of a PostgreSQL database, their memberships
/// in `membership` and their events in `change_event`.
#[derive(Debug, Clone)]
pub struct PostgresProjectRepository {
    pool: PgPool,
}

impl PostgresProjectRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

const PROJECT_COLUMNS: &str = "id::text AS id, organization_id::text AS organization_id, key, \
                               name, description, template, parallel_sprints, \
                               delete_with_subtasks, \
                               release_with_open_issues, code, revision, \
                               members_revision, created_at, updated_at";

const MEMBERSHIP_COLUMNS: &str = "project_id::text AS project_id, account_id::text AS account_id, \
                                  role, admission, revision, created_at, updated_at";

async fn insert_membership(
    transaction: &mut Transaction<'_, Postgres>,
    membership: &Membership,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO membership
             (project_id, account_id, role, admission, revision, created_at, updated_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7)",
    )
    .bind(membership.project_id().as_id().to_string())
    .bind(membership.account_id().as_id().to_string())
    .bind(role_to_text(membership.role()))
    .bind(i64::from(membership.admission()))
    .bind(i64::from(membership.revision()))
    .bind(timestamp_to_sql(membership.created_at()))
    .bind(timestamp_to_sql(membership.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    Ok(())
}

async fn update_membership(
    transaction: &mut Transaction<'_, Postgres>,
    membership: &Membership,
) -> Result<(), StorageError> {
    let result = sqlx::query(
        "UPDATE membership SET role = $3, revision = $4, updated_at = $5
         WHERE project_id = $1::uuid AND account_id = $2::uuid",
    )
    .bind(membership.project_id().as_id().to_string())
    .bind(membership.account_id().as_id().to_string())
    .bind(role_to_text(membership.role()))
    .bind(i64::from(membership.revision()))
    .bind(timestamp_to_sql(membership.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    if result.rows_affected() == 0 {
        return Err(project_storage_error(
            "the membership to change is not stored",
        ));
    }
    Ok(())
}

async fn delete_membership(
    transaction: &mut Transaction<'_, Postgres>,
    membership: &Membership,
) -> Result<(), StorageError> {
    let result =
        sqlx::query("DELETE FROM membership WHERE project_id = $1::uuid AND account_id = $2::uuid")
            .bind(membership.project_id().as_id().to_string())
            .bind(membership.account_id().as_id().to_string())
            .execute(&mut **transaction)
            .await
            .map_err(project_storage_error)?;
    if result.rows_affected() == 0 {
        return Err(project_storage_error(
            "the membership to delete is not stored",
        ));
    }
    Ok(())
}

/// Remembers that an admin removed the account of `membership` from its
/// project, so the code does not let it in again (E3-5).
async fn remember_removal(
    transaction: &mut Transaction<'_, Postgres>,
    membership: &Membership,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO project_removal (project_id, account_id) VALUES ($1::uuid, $2::uuid)
         ON CONFLICT (project_id, account_id) DO NOTHING",
    )
    .bind(membership.project_id().as_id().to_string())
    .bind(membership.account_id().as_id().to_string())
    .execute(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    Ok(())
}

/// Forgets that an admin removed the account of `membership` from its
/// project: it was added again (E3-5).
async fn forget_removal(
    transaction: &mut Transaction<'_, Postgres>,
    membership: &Membership,
) -> Result<(), StorageError> {
    sqlx::query(
        "DELETE FROM project_removal WHERE project_id = $1::uuid AND account_id = $2::uuid",
    )
    .bind(membership.project_id().as_id().to_string())
    .bind(membership.account_id().as_id().to_string())
    .execute(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    Ok(())
}

/// This module's copy of whether `account` may work in `organization`
/// (`organization_standing`), or [`OrganizationStanding::outsider`] when it
/// has none.
/// The row read stays locked until the transaction ends, so saving a
/// standing waits for it, or it waits for the standing and reads it: the
/// two never overlap (D25). A missing row locks nothing, but then the
/// decision is a refusal, which a standing saved afterwards cannot undo.
async fn stored_standing(
    transaction: &mut Transaction<'_, Postgres>,
    organization: OrganizationId,
    account: AccountId,
) -> Result<OrganizationStanding, StorageError> {
    let row = sqlx::query(
        "SELECT organization_id::text AS organization_id, account_id::text AS account_id,
                may_work, version, admission
         FROM organization_standing
         WHERE organization_id = $1::uuid AND account_id = $2::uuid
         FOR SHARE",
    )
    .bind(organization.as_id().to_string())
    .bind(account.as_id().to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    match row {
        Some(row) => standing_from_row(&row),
        None => Ok(OrganizationStanding::outsider(organization, account)),
    }
}

/// Records the key of `project` as its own, or answers `false` when it is
/// or was the key of another project of the organization (E2-4). The
/// `project` row already holds the key: every writer takes its two unique
/// indexes in the same order, so two of them never wait for each other.
async fn claim_key(
    transaction: &mut Transaction<'_, Postgres>,
    project: &Project,
) -> Result<bool, StorageError> {
    let claimed = sqlx::query(
        "INSERT INTO project_key (organization_id, key, project_id)
         VALUES ($1::uuid, $2, $3::uuid)
         ON CONFLICT (organization_id, key) DO UPDATE SET project_id = excluded.project_id
         WHERE project_key.project_id = excluded.project_id",
    )
    .bind(project.organization_id().as_id().to_string())
    .bind(project.key().as_str())
    .bind(project.id().as_id().to_string())
    .execute(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    Ok(claimed.rows_affected() == 1)
}

impl ProjectRepository for PostgresProjectRepository {
    async fn save_new(
        &self,
        project: &Project,
        admin: &Membership,
        events: &[ProjectEvent],
    ) -> Result<CreateProjectOutcome, StorageError> {
        check_creator_of(project, admin)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(project_storage_error)?;

        // The unique (organization_id, key) makes check and save one atomic
        // operation: of two inserts with one key, the second waits for the
        // first to commit and then breaks the constraint.
        let inserted = sqlx::query(
            "INSERT INTO project
                 (id, organization_id, key, name, template, revision, members_revision,
                  created_at, updated_at, code)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (organization_id, key) DO NOTHING",
        )
        .bind(project.id().as_id().to_string())
        .bind(project.organization_id().as_id().to_string())
        .bind(project.key().as_str())
        .bind(project.name().as_str())
        .bind(template_to_text(project.template()))
        .bind(i64::from(project.revision()))
        .bind(i64::from(project.members_revision()))
        .bind(timestamp_to_sql(project.created_at()))
        .bind(timestamp_to_sql(project.updated_at()))
        .bind(project.code().symbols())
        .execute(&mut *transaction)
        .await;
        match inserted {
            // The key is checked first (the port says so): a taken key is no
            // error, so a taken code at the same time is not reported.
            Ok(result) if result.rows_affected() == 0 => {
                return Ok(CreateProjectOutcome::KeyTaken);
            }
            Ok(_) => {}
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                drop(transaction);
                // Told by the error itself: the other project may change its
                // code before a second look.
                if is_code_conflict(error.as_ref()) {
                    return Ok(CreateProjectOutcome::CodeTaken);
                }
                if is_key_conflict(error.as_ref()) {
                    return Ok(CreateProjectOutcome::KeyTaken);
                }
                // The same identifier twice is a mistake, not a taken key.
                return Err(project_storage_error(error));
            }
            Err(error) => return Err(project_storage_error(error)),
        }

        // The key may be one another project had (E2-4).
        if !claim_key(&mut transaction, project).await? {
            return Ok(CreateProjectOutcome::KeyTaken);
        }

        // The creator's membership must count under this module's copy of
        // the organization, in the same transaction (D25).
        let standing = stored_standing(
            &mut transaction,
            project.organization_id(),
            admin.account_id(),
        )
        .await?;
        if !admin.is_valid_under(&standing) {
            return Ok(CreateProjectOutcome::NotInOrganization);
        }
        insert_membership(&mut transaction, admin).await?;
        for event in events {
            insert_event_row(&mut transaction, project_event_row(event))
                .await
                .map_err(project_storage_error)?;
        }
        transaction.commit().await.map_err(project_storage_error)?;
        Ok(CreateProjectOutcome::Saved)
    }

    async fn find_by_id(&self, id: ProjectId) -> Result<Option<Project>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {PROJECT_COLUMNS} FROM project WHERE id = $1::uuid"
        )))
        .bind(id.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        row.as_ref().map(project_from_row).transpose()
    }

    async fn find_by_key(
        &self,
        organization: OrganizationId,
        key: &ProjectKey,
    ) -> Result<Option<Project>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {PROJECT_COLUMNS} FROM project
             WHERE id = (SELECT project_id FROM project_key
                         WHERE organization_id = $1::uuid AND key = $2)"
        )))
        .bind(organization.as_id().to_string())
        .bind(key.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        row.as_ref().map(project_from_row).transpose()
    }

    async fn find_by_code(&self, code: &ProjectCode) -> Result<Option<Project>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {PROJECT_COLUMNS} FROM project WHERE code = $1"
        )))
        .bind(code.symbols())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        row.as_ref().map(project_from_row).transpose()
    }

    async fn was_removed_by_admin(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<bool, StorageError> {
        let row = sqlx::query(
            "SELECT 1 AS removed FROM project_removal WHERE project_id = $1::uuid AND account_id = $2::uuid",
        )
        .bind(project.as_id().to_string())
        .bind(account.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        Ok(row.is_some())
    }

    async fn find_membership(
        &self,
        project: ProjectId,
        account: AccountId,
    ) -> Result<Option<Membership>, StorageError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {MEMBERSHIP_COLUMNS} FROM membership WHERE project_id = $1::uuid AND account_id = $2::uuid"
        )))
        .bind(project.as_id().to_string())
        .bind(account.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        row.as_ref().map(membership_from_row).transpose()
    }

    async fn find_memberships(&self, project: ProjectId) -> Result<Vec<Membership>, StorageError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {MEMBERSHIP_COLUMNS} FROM membership WHERE project_id = $1::uuid"
        )))
        .bind(project.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(project_storage_error)?;
        rows.iter().map(membership_from_row).collect()
    }

    async fn find_projects_of_member(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> Result<Vec<(Project, Membership)>, StorageError> {
        let rows = sqlx::query(
            "SELECT project.id::text AS id, project.organization_id::text AS organization_id, project.key, project.name, project.description, project.template, project.parallel_sprints, project.delete_with_subtasks, project.release_with_open_issues, project.code, project.revision, project.members_revision, project.created_at, project.updated_at, membership.project_id::text AS project_id, membership.account_id::text AS account_id, membership.role, membership.admission AS membership_admission, membership.revision AS membership_revision, membership.created_at AS membership_created_at, membership.updated_at AS membership_updated_at
             FROM project
             JOIN membership ON membership.project_id = project.id
             WHERE project.organization_id = $1::uuid AND membership.account_id = $2::uuid",
        )
        .bind(organization.as_id().to_string())
        .bind(account.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(project_storage_error)?;
        rows.iter()
            .map(|row| Ok((project_from_row(row)?, joined_membership(row)?)))
            .collect()
    }

    async fn find_projects_of_organization(
        &self,
        organization: OrganizationId,
    ) -> Result<Vec<(Project, Vec<Membership>)>, StorageError> {
        // One statement, so a project never comes without the members it had;
        // the outer join keeps the ones that have none.
        let rows = sqlx::query(
            "SELECT project.id::text AS id, project.organization_id::text AS organization_id, project.key, project.name, project.description, project.template, project.parallel_sprints, project.delete_with_subtasks, project.release_with_open_issues, project.code, project.revision, project.members_revision, project.created_at, project.updated_at, membership.project_id::text AS project_id, membership.account_id::text AS account_id, membership.role, membership.admission AS membership_admission, membership.revision AS membership_revision, membership.created_at AS membership_created_at, membership.updated_at AS membership_updated_at
             FROM project
             LEFT JOIN membership ON membership.project_id = project.id
             WHERE project.organization_id = $1::uuid
             ORDER BY project.id",
        )
        .bind(organization.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(project_storage_error)?;
        let mut found: Vec<(Project, Vec<Membership>)> = Vec::new();
        for row in &rows {
            let project = project_from_row(row)?;
            if found
                .last()
                .is_none_or(|(last, _)| last.id() != project.id())
            {
                found.push((project, Vec::new()));
            }
            let member: Option<String> =
                row.try_get("account_id").map_err(project_storage_error)?;
            if let Some((_, members)) = found.last_mut()
                && member.is_some()
            {
                members.push(joined_membership(row)?);
            }
        }
        Ok(found)
    }

    async fn save_members(
        &self,
        project: &Project,
        changes: &[MembershipChange],
        events: &[ProjectEvent],
        authority: Option<&Membership>,
    ) -> Result<SaveMembersOutcome, StorageError> {
        check_changes_of(project, changes)?;
        if let Some(authority) = authority {
            check_membership_of(project, authority)?;
        }
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(project_storage_error)?;

        // One statement, so check and save are atomic: of two saves of one
        // members revision, the second waits for the first to commit and
        // then finds no row one revision behind.
        let result = sqlx::query(
            "UPDATE project SET members_revision = $2, updated_at = $3
             WHERE id = $1::uuid AND members_revision = $2 - 1",
        )
        .bind(project.id().as_id().to_string())
        .bind(i64::from(project.members_revision()))
        .bind(timestamp_to_sql(project.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(project_storage_error)?;
        if result.rows_affected() == 0 {
            return Ok(SaveMembersOutcome::Stale);
        }

        // The actor's membership must still count under this module's copy
        // of the organization, in the same transaction (D25): whoever loses
        // access while the change is in flight cannot complete it.
        if let Some(authority) = authority {
            let standing = stored_standing(
                &mut transaction,
                project.organization_id(),
                authority.account_id(),
            )
            .await?;
            if !authority.is_valid_under(&standing) {
                return Ok(SaveMembersOutcome::AuthorityLost);
            }
        }

        // Never leave the project without an admin who counts (D25). The
        // memberships cannot change meanwhile: every change of them takes the
        // project row, which this transaction already holds.
        if removes_an_admin(&[], changes)
            || changes
                .iter()
                .any(|change| matches!(change, MembershipChange::RoleChanged(_)))
        {
            let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
                "SELECT {MEMBERSHIP_COLUMNS} FROM membership WHERE project_id = $1::uuid"
            )))
            .bind(project.id().as_id().to_string())
            .fetch_all(&mut *transaction)
            .await
            .map_err(project_storage_error)?;
            let current = rows
                .iter()
                .map(membership_from_row)
                .collect::<Result<Vec<_>, _>>()?;
            if removes_an_admin(&current, changes) {
                let mut keeps = false;
                for admin in members_after(&current, changes)
                    .iter()
                    .filter(|member| member.role() == Role::Admin)
                {
                    let standing = stored_standing(
                        &mut transaction,
                        project.organization_id(),
                        admin.account_id(),
                    )
                    .await?;
                    if admin.is_valid_under(&standing) {
                        keeps = true;
                        break;
                    }
                }
                if !keeps {
                    return Ok(SaveMembersOutcome::LastAdmin);
                }
            }
        }

        // Each change is checked against this module's copy of the
        // organization, in the same transaction (D25).
        for change in changes {
            let membership = change.membership();
            let standing = stored_standing(
                &mut transaction,
                project.organization_id(),
                membership.account_id(),
            )
            .await?;
            match change {
                MembershipChange::Added(_) if !standing.may_work() => {
                    return Ok(SaveMembersOutcome::NotInOrganization);
                }
                MembershipChange::Added(_) if !membership.is_valid_under(&standing) => {
                    return Ok(SaveMembersOutcome::Stale);
                }
                MembershipChange::Revoked(_) if membership.is_valid_under(&standing) => {
                    return Ok(SaveMembersOutcome::StillValid);
                }
                // Expelled, or readmitted, after the decision: it has to be
                // added again, never given a role (D25).
                MembershipChange::RoleChanged(_) if !membership.is_valid_under(&standing) => {
                    return Ok(SaveMembersOutcome::Stale);
                }
                _ => {}
            }
        }

        for change in changes {
            match change {
                MembershipChange::Added(membership) => {
                    insert_membership(&mut transaction, membership).await?;
                    forget_removal(&mut transaction, membership).await?;
                }
                MembershipChange::RoleChanged(membership) => {
                    update_membership(&mut transaction, membership).await?;
                }
                MembershipChange::Removed(membership) | MembershipChange::Revoked(membership) => {
                    delete_membership(&mut transaction, membership).await?;
                }
                MembershipChange::RemovedByAdmin(membership) => {
                    delete_membership(&mut transaction, membership).await?;
                    remember_removal(&mut transaction, membership).await?;
                }
            }
        }
        for event in events {
            insert_event_row(&mut transaction, project_event_row(event))
                .await
                .map_err(project_storage_error)?;
        }
        transaction.commit().await.map_err(project_storage_error)?;
        Ok(SaveMembersOutcome::Saved)
    }
    async fn save_code(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> Result<SaveCodeOutcome, StorageError> {
        check_membership_of(project, authority)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(project_storage_error)?;

        // One statement, so check and save are atomic: the second of two
        // saves of one members revision finds no row one revision behind.
        let moved = sqlx::query(
            "UPDATE project SET members_revision = $2, updated_at = $3
             WHERE id = $1::uuid AND members_revision = $2 - 1",
        )
        .bind(project.id().as_id().to_string())
        .bind(i64::from(project.members_revision()))
        .bind(timestamp_to_sql(project.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(project_storage_error)?;
        if moved.rows_affected() == 0 {
            return Ok(SaveCodeOutcome::Stale);
        }

        // The actor's membership must still count under this module's copy
        // of the organization, in the same transaction (D25), before a taken
        // code asks for another try: whoever lost access gets nothing more.
        let standing = stored_standing(
            &mut transaction,
            project.organization_id(),
            authority.account_id(),
        )
        .await?;
        if !authority.is_valid_under(&standing) {
            return Ok(SaveCodeOutcome::AuthorityLost);
        }

        // The unique code refuses a code that another project has.
        let updated = sqlx::query("UPDATE project SET code = $2 WHERE id = $1::uuid")
            .bind(project.id().as_id().to_string())
            .bind(project.code().symbols())
            .execute(&mut *transaction)
            .await;
        match updated {
            Ok(_) => {}
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                return Ok(SaveCodeOutcome::CodeTaken);
            }
            Err(error) => return Err(project_storage_error(error)),
        }
        for event in events {
            insert_event_row(&mut transaction, project_event_row(event))
                .await
                .map_err(project_storage_error)?;
        }
        transaction.commit().await.map_err(project_storage_error)?;
        Ok(SaveCodeOutcome::Saved)
    }

    async fn save_details(
        &self,
        project: &Project,
        events: &[ProjectEvent],
        authority: &Membership,
    ) -> Result<SaveDetailsOutcome, StorageError> {
        check_membership_of(project, authority)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(project_storage_error)?;

        // One statement, so check and save are atomic: the second of two
        // saves of one revision finds no row one revision behind.
        let moved = sqlx::query(
            "UPDATE project SET name = $2, description = $3, revision = $4, updated_at = $5,
                 parallel_sprints = $7, delete_with_subtasks = $8,
                 release_with_open_issues = $9
             WHERE id = $1::uuid AND revision = $4 - 1 AND members_revision = $6",
        )
        .bind(project.id().as_id().to_string())
        .bind(project.name().as_str())
        .bind(project.description().map(ProjectDescription::as_str))
        .bind(i64::from(project.revision()))
        .bind(timestamp_to_sql(project.updated_at()))
        .bind(i64::from(project.members_revision()))
        .bind(project.rules().parallel_sprints)
        .bind(project.rules().delete_with_subtasks)
        .bind(project.rules().release_with_open_issues)
        .execute(&mut *transaction)
        .await
        .map_err(project_storage_error)?;
        if moved.rows_affected() == 0 {
            return Ok(SaveDetailsOutcome::Stale);
        }

        // As in `save_code`: whoever lost access gets nothing more, not even
        // whether a key is taken.
        let standing = stored_standing(
            &mut transaction,
            project.organization_id(),
            authority.account_id(),
        )
        .await?;
        if !authority.is_valid_under(&standing) {
            return Ok(SaveDetailsOutcome::AuthorityLost);
        }

        let updated = sqlx::query("UPDATE project SET key = $2 WHERE id = $1::uuid")
            .bind(project.id().as_id().to_string())
            .bind(project.key().as_str())
            .execute(&mut *transaction)
            .await;
        match updated {
            Ok(_) => {}
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                return Ok(SaveDetailsOutcome::KeyTaken);
            }
            Err(error) => return Err(project_storage_error(error)),
        }
        if !claim_key(&mut transaction, project).await? {
            return Ok(SaveDetailsOutcome::KeyTaken);
        }
        for event in events {
            insert_event_row(&mut transaction, project_event_row(event))
                .await
                .map_err(project_storage_error)?;
        }
        transaction.commit().await.map_err(project_storage_error)?;
        Ok(SaveDetailsOutcome::Saved)
    }

    async fn delete(
        &self,
        project: &Project,
        event: &ProjectEvent,
        authority: &Membership,
    ) -> Result<DeleteProjectOutcome, StorageError> {
        check_membership_of(project, authority)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(project_storage_error)?;

        // The row is locked to the end, first of all: no other change of
        // the project or of its members runs meanwhile.
        let found = sqlx::query(
            "WITH locked AS (
                 SELECT id, organization_id, key, name, description, template, created_at
                 FROM project
                 WHERE id = $1::uuid AND revision = $2 AND members_revision = $3
                 FOR UPDATE
             )
             INSERT INTO deleted_project
                 (id, organization_id, key, name, description, template, created_at,
                  deleted_at, deleted_by)
             SELECT id, organization_id, key, name, description, template, created_at,
                    $4, $5::uuid
             FROM locked",
        )
        .bind(project.id().as_id().to_string())
        .bind(i64::from(project.revision()))
        .bind(i64::from(project.members_revision()))
        .bind(timestamp_to_sql(event.occurred_at()))
        .bind(event.actor().as_id().to_string())
        .execute(&mut *transaction)
        .await
        .map_err(project_storage_error)?;
        if found.rows_affected() == 0 {
            return Ok(DeleteProjectOutcome::Stale);
        }
        let standing = stored_standing(
            &mut transaction,
            project.organization_id(),
            authority.account_id(),
        )
        .await?;
        if !authority.is_valid_under(&standing) {
            return Ok(DeleteProjectOutcome::AuthorityLost);
        }

        // What refers to the project first, then the project.
        for statement in [
            "DELETE FROM project_key WHERE project_id = $1::uuid",
            "DELETE FROM project_removal WHERE project_id = $1::uuid",
            "DELETE FROM membership WHERE project_id = $1::uuid",
            "DELETE FROM project WHERE id = $1::uuid",
        ] {
            sqlx::query(statement)
                .bind(project.id().as_id().to_string())
                .execute(&mut *transaction)
                .await
                .map_err(project_storage_error)?;
        }
        insert_event_row(&mut transaction, project_event_row(event))
            .await
            .map_err(project_storage_error)?;
        transaction.commit().await.map_err(project_storage_error)?;
        Ok(DeleteProjectOutcome::Deleted)
    }

    async fn save_standing(&self, standing: &OrganizationStanding) -> Result<(), StorageError> {
        // One statement, so check and save are atomic: a stored standing is
        // only replaced by a greater version.
        sqlx::query(
            "INSERT INTO organization_standing
                 (organization_id, account_id, may_work, version, admission)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5)
             ON CONFLICT (organization_id, account_id) DO UPDATE
             SET may_work = excluded.may_work, version = excluded.version,
                 admission = excluded.admission
             WHERE organization_standing.version < excluded.version",
        )
        .bind(standing.organization_id().as_id().to_string())
        .bind(standing.account_id().as_id().to_string())
        .bind(standing.may_work())
        .bind(i64::from(standing.version()))
        .bind(i64::from(standing.admission()))
        .execute(&self.pool)
        .await
        .map_err(project_storage_error)?;
        Ok(())
    }

    async fn find_standing(
        &self,
        organization: OrganizationId,
        account: AccountId,
    ) -> Result<Option<OrganizationStanding>, StorageError> {
        let row = sqlx::query(
            "SELECT organization_id::text AS organization_id, account_id::text AS account_id,
                    may_work, version, admission
             FROM organization_standing
             WHERE organization_id = $1::uuid AND account_id = $2::uuid",
        )
        .bind(organization.as_id().to_string())
        .bind(account.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        row.as_ref().map(standing_from_row).transpose()
    }
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(project_storage_error)
}

fn integer(row: &PgRow, column: &str) -> Result<i64, StorageError> {
    row.try_get(column).map_err(project_storage_error)
}

fn instant(row: &PgRow, column: &str) -> Result<ceiba_kernel::Timestamp, StorageError> {
    let instant: OffsetDateTime = row.try_get(column).map_err(project_storage_error)?;
    timestamp_from_sql(instant).map_err(into_project_error)
}

fn project_from_row(row: &PgRow) -> Result<Project, StorageError> {
    project_from_columns(ProjectColumns {
        id: &text(row, "id")?,
        organization_id: &text(row, "organization_id")?,
        key: &text(row, "key")?,
        name: &text(row, "name")?,
        description: row.try_get("description").map_err(project_storage_error)?,
        template: &text(row, "template")?,
        rules: ProjectRules {
            parallel_sprints: row
                .try_get("parallel_sprints")
                .map_err(project_storage_error)?,
            delete_with_subtasks: row
                .try_get("delete_with_subtasks")
                .map_err(project_storage_error)?,
            release_with_open_issues: row
                .try_get("release_with_open_issues")
                .map_err(project_storage_error)?,
        },
        code: &text(row, "code")?,
        revision: integer(row, "revision")?,
        members_revision: integer(row, "members_revision")?,
        created_at: instant(row, "created_at")?,
        updated_at: instant(row, "updated_at")?,
    })
}

fn membership_from_row(row: &PgRow) -> Result<Membership, StorageError> {
    membership_from_columns(
        &text(row, "project_id")?,
        &text(row, "account_id")?,
        &text(row, "role")?,
        integer(row, "admission")?,
        integer(row, "revision")?,
        instant(row, "created_at")?,
        instant(row, "updated_at")?,
    )
}

/// The membership of a row that has it next to its project.
fn joined_membership(row: &PgRow) -> Result<Membership, StorageError> {
    membership_from_columns(
        &text(row, "project_id")?,
        &text(row, "account_id")?,
        &text(row, "role")?,
        integer(row, "membership_admission")?,
        integer(row, "membership_revision")?,
        instant(row, "membership_created_at")?,
        instant(row, "membership_updated_at")?,
    )
}

fn standing_from_row(row: &PgRow) -> Result<OrganizationStanding, StorageError> {
    standing_from_columns(
        &text(row, "organization_id")?,
        &text(row, "account_id")?,
        row.try_get("may_work").map_err(project_storage_error)?,
        integer(row, "version")?,
        integer(row, "admission")?,
    )
}
