use ceiba_email::application::ports::{PreferenceRepository, StorageError};
use ceiba_email::domain::{AccountId, OrganizationId, Preference};
use sqlx::SqlitePool;

use crate::error::email_storage_error;

/// What each person prefers of the emails, in the `email_preference` table
/// of a SQLite database (E15-3).
#[derive(Debug, Clone)]
pub struct SqlitePreferenceRepository {
    pool: SqlitePool,
}

impl SqlitePreferenceRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

impl PreferenceRepository for SqlitePreferenceRepository {
    async fn find(
        &self,
        account: AccountId,
        organization: OrganizationId,
    ) -> Result<Option<Preference>, StorageError> {
        let stored: Option<(bool, String)> = sqlx::query_as(
            "SELECT wanted, language FROM email_preference
             WHERE account_id = ?1 AND organization_id = ?2",
        )
        .bind(account.as_id().to_string())
        .bind(organization.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(email_storage_error)?;
        let Some((wanted, language)) = stored else {
            return Ok(None);
        };
        let language = language.parse().map_err(|_| {
            email_storage_error(format!("stored language {language:?} is not valid"))
        })?;
        Ok(Some(Preference { wanted, language }))
    }

    async fn save(
        &self,
        account: AccountId,
        organization: OrganizationId,
        preference: Preference,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO email_preference (account_id, organization_id, wanted, language)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account_id, organization_id)
             DO UPDATE SET wanted = excluded.wanted, language = excluded.language",
        )
        .bind(account.as_id().to_string())
        .bind(organization.as_id().to_string())
        .bind(preference.wanted)
        .bind(preference.language.as_tag())
        .execute(&self.pool)
        .await
        .map_err(email_storage_error)?;
        Ok(())
    }
}
