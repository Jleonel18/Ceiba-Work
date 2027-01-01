use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::member_allowed_to;
use super::ports::{
    AccountRepository, EventPublisher, OrganizationRepository, SaveMemberOutcome, StorageError,
};
use crate::domain::{AccountId, LeaveViolation, OrganizationAction, OrganizationId};

/// Why the person did not leave the organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaveOrganizationError {
    /// Only an active account that is in the organization leaves it.
    NotAllowed,
    /// The Owner transfers the ownership first (E18-5).
    IsOwner,
    /// Something changed while this was being done: they were expelled, got
    /// another role or accepted the ownership. Nothing was saved; ask again,
    /// and everything is checked anew.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for LeaveOrganizationError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<LeaveViolation> for LeaveOrganizationError {
    fn from(violation: LeaveViolation) -> Self {
        match violation {
            LeaveViolation::IsOwner => Self::IsOwner,
            LeaveViolation::NotThere => Self::NotAllowed,
        }
    }
}

/// Use case: a member leaves an organization on their own (E18-9, D109).
/// Their account, their sessions, their other organizations and the history
/// of what they did stay; they come back with the team code, as a Member
/// ([`JoinOrganization`](super::JoinOrganization)).
pub struct LeaveOrganization<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> LeaveOrganization<'a, A, O, E, C, G>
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

    /// `actor` leaves `organization`.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<(), LeaveOrganizationError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::Leave,
        )
        .await?;
        let Some(acting) = allowed else {
            return Err(LeaveOrganizationError::NotAllowed);
        };

        let mut member = acting.clone();
        let left = member.leave(self.ids.generate(), self.clock.now())?;
        let outcome = self
            .organizations
            .save_member(&member, Some(&acting), std::slice::from_ref(&left))
            .await?;
        if outcome == SaveMemberOutcome::Stale {
            return Err(LeaveOrganizationError::Changed);
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(left).await;
        Ok(())
    }
}
