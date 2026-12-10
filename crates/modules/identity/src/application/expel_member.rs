use ceiba_kernel::{Clock, IdGenerator};

use super::authorization::member_allowed_to;
use super::ports::{
    AccountRepository, EventPublisher, OrganizationRepository, SaveMemberOutcome, StorageError,
};
use crate::domain::{
    AccountId, ExpelViolation, IdentityEvent, OrganizationAction, OrganizationId,
    OrganizationMember, ReadmitViolation, Username,
};

/// Why a member was not expelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpelMemberError {
    /// Only an active Owner or Admin of the organization expels.
    NotAllowed,
    /// No member of the organization has that username. An account of
    /// another organization gets this same answer, so nobody learns it
    /// exists.
    AccountNotFound,
    /// The Owner is never expelled.
    TargetIsOwner,
    /// Nobody expels themselves.
    OwnAccount,
    AlreadyExpelled,
    /// The member, or the actor's own authority, changed while this was
    /// being done: someone else expelled or changed the member at the same
    /// time, or the actor was expelled, changed role or was deactivated.
    /// Nothing was saved; ask again, and the authorization is checked anew.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ExpelMemberError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<ExpelViolation> for ExpelMemberError {
    fn from(violation: ExpelViolation) -> Self {
        match violation {
            ExpelViolation::IsOwner => Self::TargetIsOwner,
            ExpelViolation::OwnAccount => Self::OwnAccount,
            ExpelViolation::AlreadyExpelled => Self::AlreadyExpelled,
        }
    }
}

/// Why a member was not readmitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadmitMemberError {
    /// Only an active Owner or Admin of the organization readmits.
    NotAllowed,
    /// No member of the organization, expelled or not, has that username.
    AccountNotFound,
    /// Nobody readmits themselves.
    OwnAccount,
    NotExpelled,
    /// The member, or the actor's own authority, changed while this was
    /// being done, as in [`ExpelMemberError::Changed`]. Nothing was saved;
    /// ask again.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for ReadmitMemberError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl From<ReadmitViolation> for ReadmitMemberError {
    fn from(violation: ReadmitViolation) -> Self {
        match violation {
            ReadmitViolation::OwnAccount => Self::OwnAccount,
            ReadmitViolation::NotExpelled => Self::NotExpelled,
        }
    }
}

/// The membership in `organization` of the account with this username, if
/// it has one. A text that breaks the username rules is nobody's.
async fn member_named<A, O>(
    accounts: &A,
    organizations: &O,
    organization: OrganizationId,
    username: &str,
) -> Result<Option<OrganizationMember>, StorageError>
where
    A: AccountRepository,
    O: OrganizationRepository,
{
    let Ok(username) = Username::new(username) else {
        return Ok(None);
    };
    let Some(account) = accounts.find_by_username(&username).await? else {
        return Ok(None);
    };
    organizations.find_member(organization, account.id()).await
}

/// Use case: the Owner or an Admin expels a member of their organization
/// (E1-7). The member is kept, with its history; from then on it may do
/// nothing in the organization, until it is readmitted.
///
/// The account is global, so it is not deactivated and its sessions keep
/// working: the person may still log in, but every use case of the
/// organization refuses them.
pub struct ExpelMember<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> ExpelMember<'a, A, O, E, C, G>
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

    /// `actor` is the Owner or Admin that expels, acting in `organization`;
    /// `username`, the member to expel.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        username: &str,
    ) -> Result<(), ExpelMemberError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::ExpelMembers,
        )
        .await?;
        let Some(acting) = allowed else {
            return Err(ExpelMemberError::NotAllowed);
        };

        let member =
            member_named(self.accounts, self.organizations, organization, username).await?;
        let Some(mut member) = member else {
            return Err(ExpelMemberError::AccountNotFound);
        };
        let event = member.expel(self.ids.generate(), actor, self.clock.now())?;
        save(self.organizations, self.events, &member, &acting, event)
            .await?
            .then_some(())
            .ok_or(ExpelMemberError::Changed)
    }
}

/// Use case: the Owner or an Admin readmits an expelled member of their
/// organization (E1-7), always as a Member.
pub struct ReadmitMember<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> ReadmitMember<'a, A, O, E, C, G>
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

    /// `actor` is the Owner or Admin that readmits, acting in
    /// `organization`; `username`, the expelled member.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        username: &str,
    ) -> Result<(), ReadmitMemberError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::ExpelMembers,
        )
        .await?;
        let Some(acting) = allowed else {
            return Err(ReadmitMemberError::NotAllowed);
        };

        let member =
            member_named(self.accounts, self.organizations, organization, username).await?;
        let Some(mut member) = member else {
            return Err(ReadmitMemberError::AccountNotFound);
        };
        let event = member.readmit(self.ids.generate(), actor, self.clock.now())?;
        save(self.organizations, self.events, &member, &acting, event)
            .await?
            .then_some(())
            .ok_or(ReadmitMemberError::Changed)
    }
}

/// Saves the changed member with its event and announces it. `acting` is
/// the actor's membership as it was authorized: the save checks, in the
/// same atomic operation, that it did not change. `false` when the stored
/// member or the actor's authority changed since they were read: nothing
/// was saved.
async fn save<O, E>(
    organizations: &O,
    events: &E,
    member: &OrganizationMember,
    acting: &OrganizationMember,
    event: IdentityEvent,
) -> Result<bool, StorageError>
where
    O: OrganizationRepository,
    E: EventPublisher,
{
    let outcome = organizations
        .save_member(member, Some(acting), std::slice::from_ref(&event))
        .await?;
    if outcome == SaveMemberOutcome::Stale {
        return Ok(false);
    }
    // Best effort: the event is already stored.
    let _ = events.publish(event).await;
    Ok(true)
}
