use ceiba_projects::application::ports::{CreateProjectOutcome, ProjectRepository, StorageError};
use ceiba_projects::domain::{
    AccountId, Membership, OrganizationId, Project, ProjectEvent, ProjectId, ProjectKey,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::{into_project_error, project_storage_error};
use crate::event_row::project_event_row;
use crate::project_row::{
    ProjectColumns, check_membership_of, membership_from_columns, project_from_columns,
    role_to_text, template_to_text,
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
                               name, template, next_issue_number, revision, created_at, \
                               updated_at";

const MEMBERSHIP_COLUMNS: &str = "project_id::text AS project_id, account_id::text AS account_id, \
                                  role, revision, created_at, updated_at";

async fn insert_membership(
    transaction: &mut Transaction<'_, Postgres>,
    membership: &Membership,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO membership (project_id, account_id, role, revision, created_at, updated_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6)",
    )
    .bind(membership.project_id().as_id().to_string())
    .bind(membership.account_id().as_id().to_string())
    .bind(role_to_text(membership.role()))
    .bind(i64::from(membership.revision()))
    .bind(timestamp_to_sql(membership.created_at()))
    .bind(timestamp_to_sql(membership.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(project_storage_error)?;
    Ok(())
}

impl ProjectRepository for PostgresProjectRepository {
    async fn save_new(
        &self,
        project: &Project,
        admin: &Membership,
        events: &[ProjectEvent],
    ) -> Result<CreateProjectOutcome, StorageError> {
        check_membership_of(project, admin)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(project_storage_error)?;

        // The unique (organization_id, key) makes check and save one atomic
        // operation: of two inserts with one key, the second waits for the
        // first to commit and then breaks the constraint.
        let inserted = sqlx::query(
            "INSERT INTO project
                 (id, organization_id, key, name, template, next_issue_number, revision,
                  created_at, updated_at)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(project.id().as_id().to_string())
        .bind(project.organization_id().as_id().to_string())
        .bind(project.key().as_str())
        .bind(project.name().as_str())
        .bind(template_to_text(project.template()))
        .bind(i64::from(project.next_issue_number()))
        .bind(i64::from(project.revision()))
        .bind(timestamp_to_sql(project.created_at()))
        .bind(timestamp_to_sql(project.updated_at()))
        .execute(&mut *transaction)
        .await;
        match inserted {
            Ok(_) => {}
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                drop(transaction);
                // The same identifier twice is a mistake, not a taken key.
                let found = self
                    .find_by_key(project.organization_id(), project.key())
                    .await?;
                return if found.is_some() {
                    Ok(CreateProjectOutcome::KeyTaken)
                } else {
                    Err(project_storage_error(error))
                };
            }
            Err(error) => return Err(project_storage_error(error)),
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
            "SELECT {PROJECT_COLUMNS} FROM project WHERE organization_id = $1::uuid AND key = $2"
        )))
        .bind(organization.as_id().to_string())
        .bind(key.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(project_storage_error)?;
        row.as_ref().map(project_from_row).transpose()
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
            "SELECT project.id::text AS id, project.organization_id::text AS organization_id, project.key, project.name, project.template, project.next_issue_number, project.revision, project.created_at, project.updated_at, membership.project_id::text AS project_id, membership.account_id::text AS account_id, membership.role, membership.revision AS membership_revision, membership.created_at AS membership_created_at, membership.updated_at AS membership_updated_at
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
            .map(|row| {
                let membership = membership_from_columns(
                    &text(row, "project_id")?,
                    &text(row, "account_id")?,
                    &text(row, "role")?,
                    integer(row, "membership_revision")?,
                    instant(row, "membership_created_at")?,
                    instant(row, "membership_updated_at")?,
                )?;
                Ok((project_from_row(row)?, membership))
            })
            .collect()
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
        template: &text(row, "template")?,
        next_issue_number: integer(row, "next_issue_number")?,
        revision: integer(row, "revision")?,
        created_at: instant(row, "created_at")?,
        updated_at: instant(row, "updated_at")?,
    })
}

fn membership_from_row(row: &PgRow) -> Result<Membership, StorageError> {
    membership_from_columns(
        &text(row, "project_id")?,
        &text(row, "account_id")?,
        &text(row, "role")?,
        integer(row, "revision")?,
        instant(row, "created_at")?,
        instant(row, "updated_at")?,
    )
}
