use ceiba_identity::application::ports::{
    FoundingOutcome, OrganizationRepository, RegisterMemberOutcome, SaveMemberOutcome,
    SaveOrganizationOutcome, StorageError,
};
use ceiba_identity::domain::{
    Account, AccountId, IdentityEvent, Organization, OrganizationId, OrganizationMember, TeamCode,
};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::account::{insert_account, insert_events, username_is_taken};
use super::{timestamp_from_sql, timestamp_to_sql};
use crate::error::storage_error;
use crate::organization_row::{
    check_belongs, member_from_columns, organization_from_columns, role_to_text,
};

/// Organizations in the `organization` table of a PostgreSQL database, their
/// members in `organization_member` and their events in `change_event`. The
/// accounts born with a membership go to `account`, in the same transaction.
#[derive(Debug, Clone)]
pub struct PostgresOrganizationRepository {
    pool: PgPool,
}

impl PostgresOrganizationRepository {
    pub(super) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Which unique value of a new account is taken, after a unique violation.
enum Taken {
    Username,
    Email,
}

/// Inserts a brand-new account in the transaction. On a unique violation the
/// transaction is dropped (rolled back) and the answer says what is taken.
async fn insert_new_account<'c>(
    pool: &PgPool,
    mut transaction: Transaction<'c, Postgres>,
    account: &Account,
) -> Result<Result<Transaction<'c, Postgres>, Taken>, StorageError> {
    match insert_account(&mut transaction, account).await {
        Ok(()) => Ok(Ok(transaction)),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            drop(transaction);
            Ok(Err(if username_is_taken(pool, account).await? {
                Taken::Username
            } else {
                Taken::Email
            }))
        }
        Err(error) => Err(storage_error(error)),
    }
}

async fn insert_member(
    transaction: &mut Transaction<'_, Postgres>,
    member: &OrganizationMember,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO organization_member
             (organization_id, account_id, role, revision, admission_revision, created_at,
              updated_at)
         VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7)",
    )
    .bind(member.organization_id().as_id().to_string())
    .bind(member.account_id().as_id().to_string())
    .bind(role_to_text(member.role()))
    .bind(i64::from(member.revision()))
    .bind(i64::from(member.admission_revision()))
    .bind(timestamp_to_sql(member.created_at()))
    .bind(timestamp_to_sql(member.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(())
}

/// Whether the organization still has the team code the account was
/// admitted with. The row is locked for share until the transaction ends:
/// a regeneration waits for the member to be saved, and a registration
/// that waited for a regeneration finds the new code.
async fn still_has_team_code(
    transaction: &mut Transaction<'_, Postgres>,
    organization_id: OrganizationId,
    team_code: &TeamCode,
) -> Result<bool, StorageError> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT true FROM organization WHERE id = $1::uuid AND team_code = $2 FOR SHARE",
    )
    .bind(organization_id.as_id().to_string())
    .bind(team_code.to_string())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(found.is_some())
}

/// Whether `actor`, the membership a change was authorized with, is still
/// the stored one: at the same revision, not expelled, and with its account
/// active. Both rows stay locked for share until the transaction ends: an
/// expulsion, a change of role or a deactivation waits for the change, and
/// one that committed first fails the check.
///
/// Lock order. Every path that locks rows of `organization_member` and of
/// `account` takes them in this order: the member rows first, ordered by
/// account id when there are several ([`lock_members`]); then the account
/// rows; then the `organization` row. A path that waits for a row never
/// holds one that comes later in the order, so no two of them wait for each
/// other.
pub(super) async fn actor_unchanged(
    transaction: &mut Transaction<'_, Postgres>,
    actor: &OrganizationMember,
) -> Result<bool, StorageError> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT true FROM organization_member
         JOIN account ON account.id = organization_member.account_id
         WHERE organization_member.organization_id = $1::uuid
           AND organization_member.account_id = $2::uuid
           AND organization_member.revision = $3
           AND organization_member.expelled_at IS NULL
           AND account.active
         FOR SHARE",
    )
    .bind(actor.organization_id().as_id().to_string())
    .bind(actor.account_id().as_id().to_string())
    .bind(i64::from(actor.revision()))
    .fetch_optional(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(found.is_some())
}

/// Locks, for update, the rows of these members of the organization, in
/// the order of their account ids, whatever the order given: two changes
/// that each touch the other's actor (two Admins expelling each other) take
/// the same rows in the same order, so one waits for the other instead of
/// both waiting forever. PostgreSQL locks the rows after sorting them.
async fn lock_members(
    transaction: &mut Transaction<'_, Postgres>,
    organization_id: OrganizationId,
    accounts: &[AccountId],
) -> Result<(), StorageError> {
    let accounts: Vec<String> = accounts.iter().map(|id| id.as_id().to_string()).collect();
    sqlx::query(
        "SELECT 1 FROM organization_member
         WHERE organization_id = $1::uuid AND account_id = ANY($2::uuid[])
         ORDER BY account_id
         FOR UPDATE",
    )
    .bind(organization_id.as_id().to_string())
    .bind(accounts)
    .fetch_all(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(())
}

impl OrganizationRepository for PostgresOrganizationRepository {
    async fn save_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<FoundingOutcome, StorageError> {
        check_belongs(account, owner, Some(organization.id()))?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        // PostgreSQL lets several transactions write at once, and each one
        // would see the table empty. This lock makes every other founding
        // wait until this transaction ends, so the emptiness check below
        // cannot go stale. Readers are not blocked. It goes first, so a
        // server that has an organization answers that before anything about
        // the account.
        sqlx::query("LOCK TABLE organization IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        let result = sqlx::query(
            "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
             SELECT $1::uuid, $2, $3, $6, $4, $5
             WHERE NOT EXISTS (SELECT 1 FROM organization)",
        )
        .bind(organization.id().as_id().to_string())
        .bind(organization.name().as_str())
        .bind(organization.team_code().to_string())
        .bind(timestamp_to_sql(organization.created_at()))
        .bind(timestamp_to_sql(organization.updated_at()))
        .bind(i64::from(organization.revision()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if result.rows_affected() == 0 {
            return Ok(FoundingOutcome::NotFirst);
        }

        let mut transaction = match insert_new_account(&self.pool, transaction, account).await? {
            Ok(transaction) => transaction,
            Err(Taken::Username) => return Ok(FoundingOutcome::UsernameTaken),
            Err(Taken::Email) => return Ok(FoundingOutcome::EmailTaken),
        };
        insert_member(&mut transaction, owner).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(FoundingOutcome::Saved)
    }

    async fn register_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<RegisterMemberOutcome, StorageError> {
        check_belongs(account, member, None)?;
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The team code goes first, so nothing else is revealed without it.
        if !still_has_team_code(&mut transaction, member.organization_id(), team_code).await? {
            drop(transaction);
            return if self.find_by_id(member.organization_id()).await?.is_some() {
                Ok(RegisterMemberOutcome::TeamCodeReplaced)
            } else {
                Err(storage_error("the organization is not stored"))
            };
        }
        let mut transaction = match insert_new_account(&self.pool, transaction, account).await? {
            Ok(transaction) => transaction,
            Err(Taken::Username) => return Ok(RegisterMemberOutcome::UsernameTaken),
            Err(Taken::Email) => return Ok(RegisterMemberOutcome::EmailTaken),
        };
        insert_member(&mut transaction, member).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(RegisterMemberOutcome::Saved)
    }

    async fn has_any(&self) -> Result<bool, StorageError> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM organization)")
            .fetch_one(&self.pool)
            .await
            .map_err(storage_error)
    }

    async fn find_by_id(&self, id: OrganizationId) -> Result<Option<Organization>, StorageError> {
        let row = sqlx::query(
            "SELECT id::text AS id, name, team_code, revision, created_at, updated_at
             FROM organization
             WHERE id = $1::uuid",
        )
        .bind(id.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(organization_from_row).transpose()
    }

    async fn save_organization(
        &self,
        organization: &Organization,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<SaveOrganizationOutcome, StorageError> {
        if actor.organization_id() != organization.id() {
            return Err(storage_error(
                "the actor is a member of another organization",
            ));
        }
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The actor's membership and account first, then the organization:
        // the lock order of `actor_unchanged`.
        if !actor_unchanged(&mut transaction, actor).await? {
            return Ok(SaveOrganizationOutcome::Stale);
        }
        // One statement, so check and save are atomic: only the stored
        // organization one revision behind is updated. Of two updates of
        // one organization, the second waits for the first to commit and
        // then finds the revision moved. A team code another organization
        // has breaks the unique constraint and is an error.
        let result = sqlx::query(
            "UPDATE organization
             SET name = $2, team_code = $3, revision = $4, updated_at = $5
             WHERE id = $1::uuid AND revision = $4 - 1",
        )
        .bind(organization.id().as_id().to_string())
        .bind(organization.name().as_str())
        .bind(organization.team_code().to_string())
        .bind(i64::from(organization.revision()))
        .bind(timestamp_to_sql(organization.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if result.rows_affected() == 0 {
            return Ok(SaveOrganizationOutcome::Stale);
        }
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveOrganizationOutcome::Saved)
    }

    async fn find_by_team_code(
        &self,
        team_code: &TeamCode,
    ) -> Result<Option<Organization>, StorageError> {
        // Stored as it is shown, the same way whatever the person typed.
        let row = sqlx::query(
            "SELECT id::text AS id, name, team_code, revision, created_at, updated_at
             FROM organization
             WHERE team_code = $1",
        )
        .bind(team_code.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(organization_from_row).transpose()
    }

    async fn find_member(
        &self,
        organization_id: OrganizationId,
        account_id: AccountId,
    ) -> Result<Option<OrganizationMember>, StorageError> {
        let row = sqlx::query(
            "SELECT organization_id::text AS organization_id, account_id::text AS account_id,
                    role, expelled_at, revision, admission_revision, created_at, updated_at
             FROM organization_member
             WHERE organization_id = $1::uuid AND account_id = $2::uuid",
        )
        .bind(organization_id.as_id().to_string())
        .bind(account_id.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(member_from_row).transpose()
    }

    async fn list_members(
        &self,
        organization_id: OrganizationId,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        let rows = sqlx::query(
            "SELECT organization_id::text AS organization_id, account_id::text AS account_id,
                    role, expelled_at, revision, admission_revision, created_at, updated_at
             FROM organization_member
             WHERE organization_id = $1::uuid",
        )
        .bind(organization_id.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(member_from_row).collect()
    }

    async fn memberships_of(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<OrganizationMember>, StorageError> {
        let rows = sqlx::query(
            "SELECT organization_id::text AS organization_id, account_id::text AS account_id,
                    role, expelled_at, revision, admission_revision, created_at, updated_at
             FROM organization_member
             WHERE account_id = $1::uuid",
        )
        .bind(account_id.as_id().to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        rows.iter().map(member_from_row).collect()
    }

    async fn save_member(
        &self,
        member: &OrganizationMember,
        actor: Option<&OrganizationMember>,
        events: &[IdentityEvent],
    ) -> Result<SaveMemberOutcome, StorageError> {
        if actor.is_some_and(|actor| actor.organization_id() != member.organization_id()) {
            return Err(storage_error(
                "the actor is a member of another organization",
            ));
        }
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;

        if let Some(actor) = actor {
            // The member's row and the actor's, locked for update in the
            // order of their account ids, and then the actor's account (the
            // lock order of `actor_unchanged`). Once they are locked nothing
            // changes them until the end, so the check below holds for the
            // update. The actor is checked as it is before this change, also
            // when it is the member itself.
            lock_members(
                &mut transaction,
                member.organization_id(),
                &[member.account_id(), actor.account_id()],
            )
            .await?;
            if !actor_unchanged(&mut transaction, actor).await? {
                return Ok(SaveMemberOutcome::Stale);
            }
        }

        // One statement, so check and save are atomic: only the stored
        // member one revision behind is updated. Of two updates of one
        // member, the second waits for the first to commit and then finds
        // the revision moved. A second Owner breaks the unique index and is
        // an error.
        let result = sqlx::query(
            "UPDATE organization_member
             SET role = $3, revision = $4, updated_at = $5, expelled_at = $6, admission_revision = $7
             WHERE organization_id = $1::uuid AND account_id = $2::uuid AND revision = $4 - 1
               AND (role <> 'owner' OR $3 = 'owner')",
        )
        .bind(member.organization_id().as_id().to_string())
        .bind(member.account_id().as_id().to_string())
        .bind(role_to_text(member.role()))
        .bind(i64::from(member.revision()))
        .bind(timestamp_to_sql(member.updated_at()))
        .bind(member.expelled_at().map(timestamp_to_sql))
        .bind(i64::from(member.admission_revision()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if result.rows_affected() == 0 {
            // Nothing updated: a stale copy, or the Owner saved with another
            // role, which would leave the organization without one.
            let owner: Option<bool> = sqlx::query_scalar(
                "SELECT true FROM organization_member
                 WHERE organization_id = $1::uuid AND account_id = $2::uuid AND revision = $3 - 1
                   AND role = 'owner' AND $4 <> 'owner'",
            )
            .bind(member.organization_id().as_id().to_string())
            .bind(member.account_id().as_id().to_string())
            .bind(i64::from(member.revision()))
            .bind(role_to_text(member.role()))
            .fetch_optional(&mut *transaction)
            .await
            .map_err(storage_error)?;
            if owner.is_some() {
                return Err(StorageError {
                    message: "an organization never loses its owner".to_owned(),
                });
            }
            return Ok(SaveMemberOutcome::Stale);
        }

        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(SaveMemberOutcome::Saved)
    }
}

fn organization_from_row(row: &PgRow) -> Result<Organization, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let name: String = row.try_get("name").map_err(storage_error)?;
    let team_code: String = row.try_get("team_code").map_err(storage_error)?;
    let revision: i64 = row.try_get("revision").map_err(storage_error)?;
    let created_at: OffsetDateTime = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: OffsetDateTime = row.try_get("updated_at").map_err(storage_error)?;
    organization_from_columns(
        &id,
        &name,
        &team_code,
        revision,
        timestamp_from_sql(created_at)?,
        timestamp_from_sql(updated_at)?,
    )
}

fn member_from_row(row: &PgRow) -> Result<OrganizationMember, StorageError> {
    let organization_id: String = row.try_get("organization_id").map_err(storage_error)?;
    let account_id: String = row.try_get("account_id").map_err(storage_error)?;
    let role: String = row.try_get("role").map_err(storage_error)?;
    let expelled_at: Option<OffsetDateTime> = row.try_get("expelled_at").map_err(storage_error)?;
    let revision: i64 = row.try_get("revision").map_err(storage_error)?;
    let admission_revision: i64 = row.try_get("admission_revision").map_err(storage_error)?;
    let created_at: OffsetDateTime = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: OffsetDateTime = row.try_get("updated_at").map_err(storage_error)?;
    member_from_columns(
        &organization_id,
        &account_id,
        &role,
        expelled_at.map(timestamp_from_sql).transpose()?,
        revision,
        admission_revision,
        timestamp_from_sql(created_at)?,
        timestamp_from_sql(updated_at)?,
    )
}
