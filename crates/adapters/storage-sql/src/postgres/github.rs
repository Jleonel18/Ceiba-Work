use ceiba_github::application::ports::{RepositoryStore, StorageError, SyncResult};
use ceiba_github::domain::{
    Link, ProjectId, Repository, RepositoryConnected, RepositoryDisconnected, RepositoryId,
    RepositoryName,
};
use ceiba_kernel::Timestamp;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

use super::account::insert_event_row;
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::github_storage_error;
use crate::event_row::{github_connected_event_row, github_disconnected_event_row};
use crate::github_row::{
    LinkColumns, RepositoryColumns, link_from_columns, pull_columns, repository_from_columns,
};

const REPOSITORY_COLUMNS: &str = "id::text, organization_id::text, project_id::text, name, token,
    connected_by::text, connected_at, synced_at, problem";

/// The repositories of GitHub and what of them names an issue, in the
/// `github_repository` and `github_link` tables of a PostgreSQL database, and
/// their events in `change_event` (E12-1, E12-2).
#[derive(Debug, Clone)]
pub struct PostgresGitHubStore {
    pool: PgPool,
}

impl PostgresGitHubStore {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn instant(row: &PgRow, column: &str) -> Result<Option<Timestamp>, StorageError> {
    let value: Option<_> = row.try_get(column).map_err(github_storage_error)?;
    value
        .map(|value| timestamp_from_sql(value).map_err(|error| github_storage_error(error.message)))
        .transpose()
}

fn text(row: &PgRow, column: &str) -> Result<String, StorageError> {
    row.try_get(column).map_err(github_storage_error)
}

fn optional(row: &PgRow, column: &str) -> Result<Option<String>, StorageError> {
    row.try_get(column).map_err(github_storage_error)
}

fn repository(row: &PgRow) -> Result<Repository, StorageError> {
    repository_from_columns(RepositoryColumns {
        id: text(row, "id")?,
        organization_id: text(row, "organization_id")?,
        project_id: text(row, "project_id")?,
        name: text(row, "name")?,
        token: text(row, "token")?,
        connected_by: text(row, "connected_by")?,
        connected_at: instant(row, "connected_at")?,
        synced_at: instant(row, "synced_at")?,
        problem: optional(row, "problem")?,
    })
}

fn link(row: &PgRow) -> Result<Link, StorageError> {
    link_from_columns(LinkColumns {
        kind: text(row, "kind")?,
        external_id: text(row, "external_id")?,
        issue_number: row.try_get("issue_number").map_err(github_storage_error)?,
        title: text(row, "title")?,
        url: text(row, "url")?,
        author: optional(row, "author")?,
        updated_at: instant(row, "updated_at")?,
        state: optional(row, "state")?,
        checks: optional(row, "checks")?,
        review: optional(row, "review")?,
    })
}

impl RepositoryStore for PostgresGitHubStore {
    async fn connect(&self, event: &RepositoryConnected) -> Result<Repository, StorageError> {
        let new = &event.repository;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(github_storage_error)?;
        // The constraint makes it one repository, whoever connects it.
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO github_repository
                 (id, organization_id, project_id, name, canonical_name, token, connected_by,
                  connected_at, next_sync_at)
             VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7::uuid, $8, $9)
             ON CONFLICT (project_id, canonical_name) DO UPDATE
             SET name = excluded.name, token = excluded.token,
                 connected_by = excluded.connected_by, connected_at = excluded.connected_at,
                 problem = NULL, next_sync_at = excluded.next_sync_at
             RETURNING {REPOSITORY_COLUMNS}"
        )))
        .bind(new.id.as_id().to_string())
        .bind(new.organization_id.as_id().to_string())
        .bind(new.project_id.as_id().to_string())
        .bind(new.name.to_string())
        .bind(new.name.canonical())
        .bind(new.token.as_str())
        .bind(new.connected_by.as_id().to_string())
        .bind(timestamp_to_sql(new.connected_at))
        .bind(timestamp_to_sql(event.occurred_at))
        .fetch_one(&mut *transaction)
        .await
        .map_err(github_storage_error)?;
        let stored = repository(&row)?;
        insert_event_row(
            &mut transaction,
            github_connected_event_row(event, stored.id),
        )
        .await
        .map_err(github_storage_error)?;
        transaction.commit().await.map_err(github_storage_error)?;
        Ok(stored)
    }

    async fn disconnect(&self, event: &RepositoryDisconnected) -> Result<bool, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(github_storage_error)?;
        // Its links go with it (`ON DELETE CASCADE`).
        let deleted = sqlx::query("DELETE FROM github_repository WHERE id = $1::uuid")
            .bind(event.repository.id.as_id().to_string())
            .execute(&mut *transaction)
            .await
            .map_err(github_storage_error)?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        insert_event_row(&mut transaction, github_disconnected_event_row(event))
            .await
            .map_err(github_storage_error)?;
        transaction.commit().await.map_err(github_storage_error)?;
        Ok(true)
    }

    async fn forget(&self, id: RepositoryId) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM github_repository WHERE id = $1::uuid")
            .bind(id.as_id().to_string())
            .execute(&self.pool)
            .await
            .map_err(github_storage_error)?;
        Ok(())
    }

    async fn of_project(&self, project: ProjectId) -> Result<Vec<Repository>, StorageError> {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {REPOSITORY_COLUMNS} FROM github_repository
             WHERE project_id = $1::uuid"
        )))
        .bind(project.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(github_storage_error)?
        .iter()
        .map(repository)
        .collect::<Result<Vec<_>, _>>()
        .map(|mut found| {
            // Here, so that the collation of the database does not matter.
            found.sort_by_key(|repository| repository.name.canonical());
            found
        })
    }

    async fn take_due(
        &self,
        now: Timestamp,
        until: Timestamp,
    ) -> Result<Option<Repository>, StorageError> {
        // One statement, so only one gets each.
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE github_repository SET next_sync_at = $2
             WHERE id = (SELECT id FROM github_repository
                         WHERE next_sync_at <= $1
                         ORDER BY next_sync_at
                         LIMIT 1 FOR UPDATE SKIP LOCKED)
             RETURNING {REPOSITORY_COLUMNS}"
        )))
        .bind(timestamp_to_sql(now))
        .bind(timestamp_to_sql(until))
        .fetch_optional(&self.pool)
        .await
        .map_err(github_storage_error)?
        .as_ref()
        .map(repository)
        .transpose()
    }

    async fn take(
        &self,
        id: RepositoryId,
        until: Timestamp,
    ) -> Result<Option<Repository>, StorageError> {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE github_repository SET next_sync_at = $2 WHERE id = $1::uuid
             RETURNING {REPOSITORY_COLUMNS}"
        )))
        .bind(id.as_id().to_string())
        .bind(timestamp_to_sql(until))
        .fetch_optional(&self.pool)
        .await
        .map_err(github_storage_error)?
        .as_ref()
        .map(repository)
        .transpose()
    }

    async fn links(&self, id: RepositoryId) -> Result<Vec<Link>, StorageError> {
        sqlx::query("SELECT * FROM github_link WHERE repository_id = $1::uuid")
            .bind(id.as_id().to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(github_storage_error)?
            .iter()
            .map(link)
            .collect()
    }

    async fn finish_sync(
        &self,
        repository: &Repository,
        result: &SyncResult,
    ) -> Result<bool, StorageError> {
        let id = repository.id.as_id().to_string();
        let mut transaction = self.pool.begin().await.map_err(github_storage_error)?;
        // First, so that whoever disconnects it or changes its token waits.
        let updated = sqlx::query(
            "UPDATE github_repository
             SET synced_at = COALESCE($1, synced_at), problem = $2, next_sync_at = $3
             WHERE id = $4::uuid AND token = $5",
        )
        .bind(result.synced_at.map(timestamp_to_sql))
        .bind(result.problem.map(|problem| problem.id()))
        .bind(timestamp_to_sql(result.next_sync_at))
        .bind(&id)
        .bind(repository.token.as_str())
        .execute(&mut *transaction)
        .await
        .map_err(github_storage_error)?;
        if updated.rows_affected() == 0 {
            return Ok(false);
        }
        for key in &result.gone {
            sqlx::query(
                "DELETE FROM github_link
                 WHERE repository_id = $1::uuid AND issue_number = $2 AND kind = $3
                   AND external_id = $4",
            )
            .bind(&id)
            .bind(i64::from(key.issue_number))
            .bind(key.kind)
            .bind(&key.external_id)
            .execute(&mut *transaction)
            .await
            .map_err(github_storage_error)?;
        }
        for link in &result.changed {
            let (state, checks, review) = pull_columns(link.kind);
            sqlx::query(
                "INSERT INTO github_link
                     (repository_id, issue_number, kind, external_id, title, url, author,
                      updated_at, state, checks, review)
                 VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                 ON CONFLICT (repository_id, issue_number, kind, external_id) DO UPDATE
                 SET title = excluded.title, url = excluded.url, author = excluded.author,
                     updated_at = excluded.updated_at, state = excluded.state,
                     checks = excluded.checks, review = excluded.review",
            )
            .bind(&id)
            .bind(i64::from(link.issue_number))
            .bind(link.kind.id())
            .bind(&link.external_id)
            .bind(&link.title)
            .bind(&link.url)
            .bind(&link.author)
            .bind(link.updated_at.map(timestamp_to_sql))
            .bind(state)
            .bind(checks)
            .bind(review)
            .execute(&mut *transaction)
            .await
            .map_err(github_storage_error)?;
        }
        transaction.commit().await.map_err(github_storage_error)?;
        Ok(true)
    }

    async fn links_of_issue(
        &self,
        project: ProjectId,
        issue_number: u32,
    ) -> Result<Vec<(RepositoryName, Link)>, StorageError> {
        sqlx::query(
            "SELECT r.name, l.*
             FROM github_repository r
             JOIN github_link l ON l.repository_id = r.id
             WHERE r.project_id = $1::uuid AND l.issue_number = $2",
        )
        .bind(project.as_id().to_string())
        .bind(i64::from(issue_number))
        .fetch_all(&self.pool)
        .await
        .map_err(github_storage_error)?
        .iter()
        .map(|row| {
            let name = text(row, "name")?;
            let name = RepositoryName::parse(&name).ok_or_else(|| {
                github_storage_error("a stored name of a repository is not valid")
            })?;
            Ok((name, link(row)?))
        })
        .collect()
    }
}
