use ceiba_identity::application::ports::{
    FoundAnotherOutcome, FoundingOutcome, JoinOutcome, OrganizationRepository,
    RegisterMemberOutcome, SaveMemberOutcome, SaveOrganizationOutcome, StorageError,
    TransferOutcome,
};
use ceiba_identity::domain::{
    Account, AccountId, IdentityEvent, Organization, OrganizationId, OrganizationMember,
    OrganizationRole, OwnershipTransfer, OwnershipTransferId, TeamCode,
};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::account::{insert_account, insert_events, username_is_taken};
use super::{timestamp_from_text, timestamp_to_text};
use crate::error::storage_error;
use crate::organization_row::{
    absence_from_columns, absence_to_columns, check_belongs, check_handover,
    check_offer_is_between, member_from_columns, organization_from_columns, role_to_text,
    transfer_from_columns,
};

/// Organizations in the `organization` table of a SQLite database, their
/// members in `organization_member` and their events in `change_event`. The
/// accounts born with a membership go to `account`, in the same transaction.
#[derive(Debug, Clone)]
pub struct SqliteOrganizationRepository {
    pool: SqlitePool,
}

impl SqliteOrganizationRepository {
    pub(super) fn new(pool: SqlitePool) -> Self {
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
    pool: &SqlitePool,
    mut transaction: Transaction<'c, Sqlite>,
    account: &Account,
) -> Result<Result<Transaction<'c, Sqlite>, Taken>, StorageError> {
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
    transaction: &mut Transaction<'_, Sqlite>,
    member: &OrganizationMember,
) -> Result<(), StorageError> {
    if insert_member_if_new(transaction, member).await? {
        Ok(())
    } else {
        Err(storage_error("the membership is already stored"))
    }
}

/// Whether the member was added: not if the account already has a
/// membership in that organization.
async fn insert_member_if_new(
    transaction: &mut Transaction<'_, Sqlite>,
    member: &OrganizationMember,
) -> Result<bool, StorageError> {
    let result = sqlx::query(
        "INSERT INTO organization_member
             (organization_id, account_id, role, revision, admission_revision, created_at,
              updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (organization_id, account_id) DO NOTHING",
    )
    .bind(member.organization_id().as_id().to_string())
    .bind(member.account_id().as_id().to_string())
    .bind(role_to_text(member.role()))
    .bind(i64::from(member.revision()))
    .bind(i64::from(member.admission_revision()))
    .bind(timestamp_to_text(member.created_at()))
    .bind(timestamp_to_text(member.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(result.rows_affected() == 1)
}

/// Whether someone who left is back: their membership is replaced only if it
/// is still the one they left, one revision behind.
async fn take_member_back(
    transaction: &mut Transaction<'_, Sqlite>,
    member: &OrganizationMember,
) -> Result<bool, StorageError> {
    let result = sqlx::query(
        "UPDATE organization_member
         SET role = ?3, revision = ?4, admission_revision = ?5, updated_at = ?6, left_at = NULL
         WHERE organization_id = ?1 AND account_id = ?2 AND revision = ?4 - 1
           AND left_at IS NOT NULL",
    )
    .bind(member.organization_id().as_id().to_string())
    .bind(member.account_id().as_id().to_string())
    .bind(role_to_text(member.role()))
    .bind(i64::from(member.revision()))
    .bind(i64::from(member.admission_revision()))
    .bind(timestamp_to_text(member.updated_at()))
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(result.rows_affected() == 1)
}

/// Whether the organization still has the team code the account was
/// admitted with. A no-op write, so it takes SQLite's single write lock
/// first: a regeneration cannot commit between this check and the save of
/// the member.
async fn still_has_team_code(
    transaction: &mut Transaction<'_, Sqlite>,
    organization_id: OrganizationId,
    team_code: &TeamCode,
) -> Result<bool, StorageError> {
    let result =
        sqlx::query("UPDATE organization SET revision = revision WHERE id = ?1 AND team_code = ?2")
            .bind(organization_id.as_id().to_string())
            .bind(team_code.to_string())
            .execute(&mut **transaction)
            .await
            .map_err(storage_error)?;
    Ok(result.rows_affected() == 1)
}

/// Whether `actor`, the membership a change was authorized with, is still
/// the stored one: at the same revision, not expelled, and with its account
/// active. Only after a write of the same transaction, which holds SQLite's
/// single write lock.
async fn actor_unchanged(
    transaction: &mut Transaction<'_, Sqlite>,
    actor: &OrganizationMember,
) -> Result<bool, StorageError> {
    is_active_member_at(transaction, actor, i64::from(actor.revision())).await
}

/// Whether the member is stored at `revision`, not expelled and with its
/// account active.
async fn is_active_member_at(
    transaction: &mut Transaction<'_, Sqlite>,
    member: &OrganizationMember,
    revision: i64,
) -> Result<bool, StorageError> {
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT true FROM organization_member
         JOIN account ON account.id = organization_member.account_id
         WHERE organization_member.organization_id = ?1
           AND organization_member.account_id = ?2
           AND organization_member.revision = ?3
           AND organization_member.expelled_at IS NULL
           AND organization_member.left_at IS NULL
           AND account.active = 1",
    )
    .bind(member.organization_id().as_id().to_string())
    .bind(member.account_id().as_id().to_string())
    .bind(revision)
    .fetch_optional(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(found.is_some())
}

/// Whether the member who accepts the ownership may still do it: stored one
/// revision behind `new_owner`, not expelled and with its account active.
async fn may_accept(
    transaction: &mut Transaction<'_, Sqlite>,
    new_owner: &OrganizationMember,
) -> Result<bool, StorageError> {
    is_active_member_at(transaction, new_owner, i64::from(new_owner.revision()) - 1).await
}

/// Whether the account of the recipient still has the credential version
/// the stored transfer was offered with: a password reset by someone else
/// ends the offer (E18-5). Only after a write of the same transaction, so it does
/// not change until the end.
async fn same_credentials(
    transaction: &mut Transaction<'_, Sqlite>,
    transfer: OwnershipTransferId,
) -> Result<bool, StorageError> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM ownership_transfer
             JOIN account ON account.id = ownership_transfer.recipient
             WHERE ownership_transfer.id = ?1
               AND account.credential_version = ownership_transfer.recipient_credentials)",
    )
    .bind(transfer.as_id().to_string())
    .fetch_one(&mut **transaction)
    .await
    .map_err(storage_error)
}

/// Deletes the transfer of the organization of `member`. `false` when it is
/// not stored any more.
async fn delete_transfer(
    transaction: &mut Transaction<'_, Sqlite>,
    transfer: OwnershipTransferId,
    member: &OrganizationMember,
) -> Result<bool, StorageError> {
    let result =
        sqlx::query("DELETE FROM ownership_transfer WHERE organization_id = ?1 AND id = ?2")
            .bind(member.organization_id().as_id().to_string())
            .bind(transfer.as_id().to_string())
            .execute(&mut **transaction)
            .await
            .map_err(storage_error)?;
    Ok(result.rows_affected() == 1)
}

/// Gives the stored member its new role in a handover. `false` when the
/// stored one is not one revision behind with the role `from`.
async fn hand_over(
    transaction: &mut Transaction<'_, Sqlite>,
    member: &OrganizationMember,
    from: OrganizationRole,
) -> Result<bool, StorageError> {
    let result = sqlx::query(
        "UPDATE organization_member
         SET role = ?3, revision = ?4, updated_at = ?5
         WHERE organization_id = ?1 AND account_id = ?2 AND revision = ?4 - 1
           AND role = ?6",
    )
    .bind(member.organization_id().as_id().to_string())
    .bind(member.account_id().as_id().to_string())
    .bind(role_to_text(member.role()))
    .bind(i64::from(member.revision()))
    .bind(timestamp_to_text(member.updated_at()))
    .bind(role_to_text(from))
    .execute(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(result.rows_affected() == 1)
}

/// Whether the stored account is active and has the credential version of
/// this copy, with SQLite's single write lock taken: nothing changes until
/// the transaction ends.
async fn lock_unchanged_account(
    transaction: &mut Transaction<'_, Sqlite>,
    account: &Account,
) -> Result<bool, StorageError> {
    // A write goes first, because it is what takes the lock. It changes
    // nothing.
    sqlx::query("UPDATE account SET active = active WHERE id = ?1")
        .bind(account.id().as_id().to_string())
        .execute(&mut **transaction)
        .await
        .map_err(storage_error)?;
    let same_account: Option<bool> = sqlx::query_scalar(
        "SELECT true FROM account WHERE id = ?1 AND active = 1 AND credential_version = ?2",
    )
    .bind(account.id().as_id().to_string())
    .bind(i64::from(account.credential_version()))
    .fetch_optional(&mut **transaction)
    .await
    .map_err(storage_error)?;
    Ok(same_account.is_some())
}

impl OrganizationRepository for SqliteOrganizationRepository {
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

        // One statement, so check and save are atomic: SQLite lets a single
        // writer in at a time, and the second one finds the table non-empty.
        // It goes first, so a server that has an organization answers that
        // before anything about the account.
        let result = sqlx::query(
            "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
             SELECT ?1, ?2, ?3, ?6, ?4, ?5
             WHERE NOT EXISTS (SELECT 1 FROM organization)",
        )
        .bind(organization.id().as_id().to_string())
        .bind(organization.name().as_str())
        .bind(organization.team_code().to_string())
        .bind(timestamp_to_text(organization.created_at()))
        .bind(timestamp_to_text(organization.updated_at()))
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

    async fn save_another_founding(
        &self,
        account: &Account,
        organization: &Organization,
        owner: &OrganizationMember,
        max_owned: u32,
        events: &[IdentityEvent],
    ) -> Result<FoundAnotherOutcome, StorageError> {
        check_belongs(account, owner, Some(organization.id()))?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        if !lock_unchanged_account(&mut transaction, account).await? {
            return Ok(FoundAnotherOutcome::Stale);
        }
        let owned: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM organization_member
             WHERE account_id = ?1 AND role = 'owner'",
        )
        .bind(account.id().as_id().to_string())
        .fetch_one(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if owned >= i64::from(max_owned) {
            return Ok(FoundAnotherOutcome::TooMany);
        }
        sqlx::query(
            "INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(organization.id().as_id().to_string())
        .bind(organization.name().as_str())
        .bind(organization.team_code().to_string())
        .bind(i64::from(organization.revision()))
        .bind(timestamp_to_text(organization.created_at()))
        .bind(timestamp_to_text(organization.updated_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        insert_member(&mut transaction, owner).await?;
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(FoundAnotherOutcome::Saved)
    }

    async fn save_joined_member(
        &self,
        account: &Account,
        member: &OrganizationMember,
        team_code: &TeamCode,
        events: &[IdentityEvent],
    ) -> Result<JoinOutcome, StorageError> {
        check_belongs(account, member, None)?;
        // Leaving this function before `commit` rolls everything back.
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        if !lock_unchanged_account(&mut transaction, account).await? {
            return Ok(JoinOutcome::Stale);
        }
        if !still_has_team_code(&mut transaction, member.organization_id(), team_code).await? {
            drop(transaction);
            return if self.find_by_id(member.organization_id()).await?.is_some() {
                Ok(JoinOutcome::TeamCodeReplaced)
            } else {
                Err(storage_error("the organization is not stored"))
            };
        }
        let admitted = if member.revision() == OrganizationMember::FIRST_REVISION {
            insert_member_if_new(&mut transaction, member).await?
        } else {
            take_member_back(&mut transaction, member).await?
        };
        if !admitted {
            return Ok(JoinOutcome::AlreadyMember);
        }
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(JoinOutcome::Saved)
    }

    async fn has_any(&self) -> Result<bool, StorageError> {
        let founded: i64 = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM organization)")
            .fetch_one(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(founded != 0)
    }

    async fn find_by_id(&self, id: OrganizationId) -> Result<Option<Organization>, StorageError> {
        let row = sqlx::query(
            "SELECT id, name, team_code, revision, created_at, updated_at FROM organization WHERE id = ?1",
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
        // One statement, so check and save are atomic: only the stored
        // organization one revision behind is updated, and only while the
        // actor's membership is the one it was authorized with and its
        // account is active. A team code
        // another organization has breaks the unique constraint and is an
        // error.
        let result = sqlx::query(
            "UPDATE organization
             SET name = ?2, team_code = ?3, revision = ?4, updated_at = ?5
             WHERE id = ?1 AND revision = ?4 - 1
               AND EXISTS (
                   SELECT 1 FROM organization_member
                   JOIN account ON account.id = organization_member.account_id
                   WHERE organization_member.organization_id = ?1
                     AND organization_member.account_id = ?6
                     AND organization_member.revision = ?7
                     AND organization_member.expelled_at IS NULL
                     AND organization_member.left_at IS NULL
                     AND account.active = 1
               )",
        )
        .bind(organization.id().as_id().to_string())
        .bind(organization.name().as_str())
        .bind(organization.team_code().to_string())
        .bind(i64::from(organization.revision()))
        .bind(timestamp_to_text(organization.updated_at()))
        .bind(actor.account_id().as_id().to_string())
        .bind(i64::from(actor.revision()))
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
            "SELECT id, name, team_code, revision, created_at, updated_at
             FROM organization
             WHERE team_code = ?1",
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
            "SELECT organization_id, account_id, role, expelled_at, left_at, revision, admission_revision, created_at, updated_at
             FROM organization_member
             WHERE organization_id = ?1 AND account_id = ?2",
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
            "SELECT organization_id, account_id, role, expelled_at, left_at, revision, admission_revision, created_at, updated_at
             FROM organization_member
             WHERE organization_id = ?1",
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
            "SELECT organization_id, account_id, role, expelled_at, left_at, revision, admission_revision, created_at, updated_at
             FROM organization_member
             WHERE account_id = ?1",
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

        let (expelled_at, left_at) = absence_to_columns(member.absence());
        // One statement, so check and save are atomic: only the stored
        // member one revision behind is updated, and only while the actor's
        // membership is the one it was authorized with and its account is
        // active. SQLite runs one write at a time, and the subquery reads
        // the members as they are before this update, also when the actor
        // is the member. A second Owner breaks the unique index and is an
        // error.
        let result = sqlx::query(
            "UPDATE organization_member
             SET role = ?3, revision = ?4, updated_at = ?5, expelled_at = ?6, admission_revision = ?7,
                 left_at = ?10
             WHERE organization_id = ?1 AND account_id = ?2 AND revision = ?4 - 1
               AND (role <> 'owner' OR ?3 = 'owner')
               AND (?8 IS NULL OR EXISTS (
                   SELECT 1 FROM organization_member AS acting
                   JOIN account ON account.id = acting.account_id
                   WHERE acting.organization_id = ?1
                     AND acting.account_id = ?8
                     AND acting.revision = ?9
                     AND acting.expelled_at IS NULL
                     AND acting.left_at IS NULL
                     AND account.active = 1
               ))",
        )
        .bind(member.organization_id().as_id().to_string())
        .bind(member.account_id().as_id().to_string())
        .bind(role_to_text(member.role()))
        .bind(i64::from(member.revision()))
        .bind(timestamp_to_text(member.updated_at()))
        .bind(expelled_at.map(timestamp_to_text))
        .bind(i64::from(member.admission_revision()))
        .bind(actor.map(|actor| actor.account_id().as_id().to_string()))
        .bind(actor.map(|actor| i64::from(actor.revision())))
        .bind(left_at.map(timestamp_to_text))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if result.rows_affected() == 0 {
            // Nothing updated: a stale copy or actor, or the Owner saved with
            // another role, which would leave the organization without one.
            let owner: Option<bool> = sqlx::query_scalar(
                "SELECT true FROM organization_member
                 WHERE organization_id = ?1 AND account_id = ?2 AND revision = ?3 - 1
                   AND role = 'owner' AND ?4 <> 'owner'",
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

    async fn find_ownership_transfer(
        &self,
        organization_id: OrganizationId,
    ) -> Result<Option<OwnershipTransfer>, StorageError> {
        let row = sqlx::query(
            "SELECT id, organization_id, offered_by, recipient, recipient_admission,
                    recipient_credentials, offered_at, expires_at
             FROM ownership_transfer
             WHERE organization_id = ?1",
        )
        .bind(organization_id.as_id().to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        row.as_ref().map(transfer_from_row).transpose()
    }

    async fn save_ownership_offer(
        &self,
        transfer: &OwnershipTransfer,
        replaced: Option<OwnershipTransferId>,
        owner: &OrganizationMember,
        recipient: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        check_offer_is_between(transfer, owner, recipient)?;
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The write goes first: it takes SQLite's single write lock, so
        // nothing changes between the checks below and the save. Leaving
        // before `commit` puts the replaced transfer back.
        // With none to replace it deletes nothing, but still takes the lock.
        sqlx::query("DELETE FROM ownership_transfer WHERE organization_id = ?1 AND id = ?2")
            .bind(transfer.organization_id().as_id().to_string())
            .bind(replaced.map(|id| id.as_id().to_string()))
            .execute(&mut *transaction)
            .await
            .map_err(storage_error)?;
        if !actor_unchanged(&mut transaction, owner).await?
            || !actor_unchanged(&mut transaction, recipient).await?
        {
            return Ok(TransferOutcome::Stale);
        }
        // Any other transfer of the organization keeps its place.
        let result = sqlx::query(
            "INSERT INTO ownership_transfer
                 (organization_id, id, offered_by, recipient, recipient_admission,
                  recipient_credentials, offered_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (organization_id) DO NOTHING",
        )
        .bind(transfer.organization_id().as_id().to_string())
        .bind(transfer.id().as_id().to_string())
        .bind(transfer.offered_by().as_id().to_string())
        .bind(transfer.recipient().as_id().to_string())
        .bind(i64::from(transfer.recipient_admission()))
        .bind(i64::from(transfer.recipient_credentials()))
        .bind(timestamp_to_text(transfer.offered_at()))
        .bind(timestamp_to_text(transfer.expires_at()))
        .execute(&mut *transaction)
        .await
        .map_err(storage_error)?;
        if result.rows_affected() == 0 || !same_credentials(&mut transaction, transfer.id()).await?
        {
            return Ok(TransferOutcome::Stale);
        }
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(TransferOutcome::Saved)
    }

    async fn end_ownership_transfer(
        &self,
        transfer: OwnershipTransferId,
        actor: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The write goes first: it takes SQLite's single write lock, so the
        // actor does not change between its check and the end.
        if !delete_transfer(&mut transaction, transfer, actor).await?
            || !actor_unchanged(&mut transaction, actor).await?
        {
            return Ok(TransferOutcome::Stale);
        }
        insert_events(&mut transaction, events).await?;
        transaction.commit().await.map_err(storage_error)?;
        Ok(TransferOutcome::Saved)
    }

    async fn save_ownership_handover(
        &self,
        transfer: OwnershipTransferId,
        previous_owner: &OrganizationMember,
        new_owner: &OrganizationMember,
        events: &[IdentityEvent],
    ) -> Result<TransferOutcome, StorageError> {
        check_handover(previous_owner, new_owner)?;
        let mut transaction = self.pool.begin().await.map_err(storage_error)?;
        // The write goes first: it takes SQLite's single write lock, so
        // nothing changes between the checks and the save. It is the one of
        // the Owner: the unique index never lets there be two, not even for
        // an instant.
        if !hand_over(&mut transaction, previous_owner, OrganizationRole::Owner).await?
            || !may_accept(&mut transaction, new_owner).await?
            || !same_credentials(&mut transaction, transfer).await?
            || !delete_transfer(&mut transaction, transfer, new_owner).await?
        {
            return Ok(TransferOutcome::Stale);
        }
        for from in [OrganizationRole::Admin, OrganizationRole::Member] {
            if hand_over(&mut transaction, new_owner, from).await? {
                insert_events(&mut transaction, events).await?;
                transaction.commit().await.map_err(storage_error)?;
                return Ok(TransferOutcome::Saved);
            }
        }
        Ok(TransferOutcome::Stale)
    }
}

fn organization_from_row(row: &SqliteRow) -> Result<Organization, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let name: String = row.try_get("name").map_err(storage_error)?;
    let team_code: String = row.try_get("team_code").map_err(storage_error)?;
    let revision: i64 = row.try_get("revision").map_err(storage_error)?;
    let created_at: String = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: String = row.try_get("updated_at").map_err(storage_error)?;
    organization_from_columns(
        &id,
        &name,
        &team_code,
        revision,
        timestamp_from_text(&created_at)?,
        timestamp_from_text(&updated_at)?,
    )
}

fn member_from_row(row: &SqliteRow) -> Result<OrganizationMember, StorageError> {
    let organization_id: String = row.try_get("organization_id").map_err(storage_error)?;
    let account_id: String = row.try_get("account_id").map_err(storage_error)?;
    let role: String = row.try_get("role").map_err(storage_error)?;
    let expelled_at: Option<String> = row.try_get("expelled_at").map_err(storage_error)?;
    let left_at: Option<String> = row.try_get("left_at").map_err(storage_error)?;
    let instant = |text: Option<String>| text.as_deref().map(timestamp_from_text).transpose();
    let revision: i64 = row.try_get("revision").map_err(storage_error)?;
    let admission_revision: i64 = row.try_get("admission_revision").map_err(storage_error)?;
    let created_at: String = row.try_get("created_at").map_err(storage_error)?;
    let updated_at: String = row.try_get("updated_at").map_err(storage_error)?;
    member_from_columns(
        &organization_id,
        &account_id,
        &role,
        absence_from_columns(instant(expelled_at)?, instant(left_at)?)?,
        revision,
        admission_revision,
        timestamp_from_text(&created_at)?,
        timestamp_from_text(&updated_at)?,
    )
}

fn transfer_from_row(row: &SqliteRow) -> Result<OwnershipTransfer, StorageError> {
    let id: String = row.try_get("id").map_err(storage_error)?;
    let organization_id: String = row.try_get("organization_id").map_err(storage_error)?;
    let offered_by: String = row.try_get("offered_by").map_err(storage_error)?;
    let recipient: String = row.try_get("recipient").map_err(storage_error)?;
    let recipient_admission: i64 = row.try_get("recipient_admission").map_err(storage_error)?;
    let recipient_credentials: i64 = row
        .try_get("recipient_credentials")
        .map_err(storage_error)?;
    let offered_at: String = row.try_get("offered_at").map_err(storage_error)?;
    let expires_at: String = row.try_get("expires_at").map_err(storage_error)?;
    transfer_from_columns(
        &id,
        &organization_id,
        &offered_by,
        &recipient,
        recipient_admission,
        recipient_credentials,
        timestamp_from_text(&offered_at)?,
        timestamp_from_text(&expires_at)?,
    )
}
