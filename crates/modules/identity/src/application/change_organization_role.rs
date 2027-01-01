use ceiba_kernel::{Clock, IdGenerator};

use super::FindOrganizationOwner;
use super::authorization::{member_allowed_to, member_named};
use super::ports::{
    AccountRepository, EventPublisher, OrganizationRepository, SaveMemberOutcome, StorageError,
};
use crate::domain::{
    AccountId, ChangeRoleViolation, OrganizationAction, OrganizationId, OrganizationRole,
};

/// Why the role of a member was not changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeOrganizationRoleError {
    /// Only an active Owner or Admin of the organization changes roles.
    NotAllowed,
    /// No member of the organization has that username, as in
    /// [`ExpelMemberError::AccountNotFound`](super::ExpelMemberError).
    AccountNotFound,
    /// The Owner's role only changes by transferring the ownership.
    TargetIsOwner,
    /// Nobody becomes the Owner by a change of role.
    OwnerByTransfer,
    /// An expelled member is readmitted first.
    MemberExpelled,
    SameRole,
    /// A deactivated account is not appointed: it would come back with more
    /// power without anybody remembering.
    AccountDeactivated,
    /// Nobody steps down while the Owner's account is deactivated: nobody
    /// might be left to run the organization.
    OwnerDeactivated,
    /// The member, or the actor's own authority, changed while this was
    /// being done. Nothing was saved; ask again, and the authorization is
    /// checked anew.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ChangeOrganizationRoleError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<ChangeRoleViolation> for ChangeOrganizationRoleError {
    fn from(violation: ChangeRoleViolation) -> Self {
        match violation {
            ChangeRoleViolation::IsOwner => Self::TargetIsOwner,
            ChangeRoleViolation::OwnerByTransfer => Self::OwnerByTransfer,
            ChangeRoleViolation::Expelled => Self::MemberExpelled,
            ChangeRoleViolation::Left => Self::AccountNotFound,
            ChangeRoleViolation::SameRole => Self::SameRole,
        }
    }
}

/// Use case: the Owner or an Admin appoints an admin of their organization
/// or removes one (E18-4). An Admin may remove themselves. The effect is
/// immediate: the next request is authorized with the new role.
pub struct ChangeOrganizationRole<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> ChangeOrganizationRole<'a, A, O, E, C, G>
where
    A: AccountRepository,
    O: OrganizationRepository,
    E: EventPublisher,
    C: Clock,
    G: IdGenerator,
{
    pub fn new(
        accounts: &'a A,
        organizations: &'a O,
        events: &'a E,
        clock: &'a C,
        ids: &'a G,
    ) -> Self {
        Self {
            accounts,
            organizations,
            events,
            clock,
            ids,
        }
    }

    /// `actor` is who changes the role, acting in `organization`;
    /// `username`, the member whose role becomes `role`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        username: &str,
        role: OrganizationRole,
    ) -> Result<(), ChangeOrganizationRoleError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::ManageAdmins,
        )
        .await?;
        let Some(acting) = allowed else {
            return Err(ChangeOrganizationRoleError::NotAllowed);
        };

        let member =
            member_named(self.accounts, self.organizations, organization, username).await?;
        let Some(mut member) = member else {
            return Err(ChangeOrganizationRoleError::AccountNotFound);
        };
        // Changing one's own role: the membership was read twice. If it
        // changed in between, the domain would answer about an authority the
        // actor was not checked with.
        if member.account_id() == actor && member != acting {
            return Err(ChangeOrganizationRoleError::Changed);
        }
        let event = member.change_role(self.ids.generate(), role, actor, self.clock.now())?;

        // What the role will let them do says which rule of the accounts
        // applies. The target is read after its membership: a deactivation
        // from here on moves the revision, and the save refuses it.
        let appoints = role.allows(OrganizationAction::ManageAdmins);
        if appoints && !self.is_active(member.account_id()).await? {
            return Err(ChangeOrganizationRoleError::AccountDeactivated);
        }
        if !appoints && member.account_id() == actor && !self.owner_is_active(organization).await? {
            return Err(ChangeOrganizationRoleError::OwnerDeactivated);
        }

        let outcome = self
            .organizations
            .save_member(&member, Some(&acting), std::slice::from_ref(&event))
            .await?;
        if outcome == SaveMemberOutcome::Stale {
            return Err(ChangeOrganizationRoleError::Changed);
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(())
    }

    async fn is_active(&self, account: AccountId) -> Result<bool, StorageError> {
        let account = self.accounts.find_by_id(account).await?;
        Ok(account.is_some_and(|account| account.is_active()))
    }

    /// Whether the account of the Owner of `organization` is active.
    async fn owner_is_active(&self, organization: OrganizationId) -> Result<bool, StorageError> {
        let owner = FindOrganizationOwner::new(self.organizations)
            .execute(organization)
            .await?;
        match owner {
            Some(owner) => self.is_active(owner).await,
            None => Ok(false),
        }
    }
}
