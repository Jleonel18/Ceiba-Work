//! Transferring the ownership of an organization (E18-5, D102): the Owner
//! offers it and may cancel the offer; whom it was offered to accepts or
//! rejects it. Until then the Owner remains the Owner.

use ceiba_kernel::{Clock, IdGenerator, Timestamp};

use super::authorization::{member_allowed_to, member_named};
use super::ports::{
    AccountRepository, EventPublisher, OrganizationRepository, StorageError, TransferOutcome,
};
use crate::domain::{
    AccountId, IdentityEvent, OfferViolation, OrganizationAction, OrganizationId,
    OrganizationMember, OwnershipTransfer, OwnershipTransferId,
};

/// Why the ownership was not offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfferOwnershipError {
    /// Only the active Owner of the organization offers it.
    NotAllowed,
    /// No member of the organization has that username.
    AccountNotFound,
    /// The Owner offers it to themselves.
    AlreadyOwner,
    /// An expelled member is readmitted first.
    MemberExpelled,
    /// A deactivated account could not answer.
    AccountDeactivated,
    /// There is one transfer at a time: the pending one is cancelled first.
    AlreadyPending,
    /// The recipient, the Owner's own authority or the pending transfer
    /// changed while this was being done. Nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for OfferOwnershipError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Why a transfer was not cancelled, accepted or rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnershipTransferError {
    /// The actor is not an active member of the organization or, to cancel,
    /// is not its Owner.
    NotAllowed,
    /// The transfer named is not the pending one, or it was offered to
    /// someone else: the same answer, so nobody else learns that there is
    /// one.
    NoTransfer,
    /// The transfer or one of its two members changed while this was being
    /// done. Nothing was saved.
    Changed,
    Storage(StorageError),
}

impl From<StorageError> for OwnershipTransferError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// Why the pending transfer was not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewOwnershipTransferError {
    /// Only an active member of the organization asks.
    NotAllowed,
    Storage(StorageError),
}

impl From<StorageError> for ViewOwnershipTransferError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

/// A pending transfer, as the two people in it see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnershipTransferSummary {
    /// Which one it is: answering or cancelling it names it.
    pub id: OwnershipTransferId,
    /// The username of the Owner.
    pub offered_by: String,
    /// The username of whom it was offered to.
    pub recipient: String,
    pub expires_at: Timestamp,
}

/// The transfer of `organization` that can still be answered, with the
/// membership of its recipient, if there is one.
async fn pending_transfer<A: AccountRepository, O: OrganizationRepository>(
    accounts: &A,
    organizations: &O,
    organization: OrganizationId,
    now: Timestamp,
) -> Result<Option<(OwnershipTransfer, OrganizationMember)>, StorageError> {
    let Some(transfer) = organizations.find_ownership_transfer(organization).await? else {
        return Ok(None);
    };
    let recipient = organizations
        .find_member(organization, transfer.recipient())
        .await?;
    let account = accounts.find_by_id(transfer.recipient()).await?;
    Ok(recipient
        .zip(account)
        .filter(|(recipient, account)| {
            transfer.is_pending(recipient, account.credential_version(), now)
        })
        .map(|(recipient, _)| (transfer, recipient)))
}

/// Use case: the Owner or whom the ownership was offered to sees the pending
/// transfer. Everybody else in the organization is told there is none.
pub struct ViewOwnershipTransfer<'a, A, O, C> {
    accounts: &'a A,
    organizations: &'a O,
    clock: &'a C,
}

impl<'a, A, O, C> ViewOwnershipTransfer<'a, A, O, C>
where
    A: AccountRepository,
    O: OrganizationRepository,
    C: Clock,
{
    pub fn new(accounts: &'a A, organizations: &'a O, clock: &'a C) -> Self {
        Self {
            accounts,
            organizations,
            clock,
        }
    }

    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
    ) -> Result<Option<OwnershipTransferSummary>, ViewOwnershipTransferError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::AnswerOwnershipTransfer,
        )
        .await?;
        if allowed.is_none() {
            return Err(ViewOwnershipTransferError::NotAllowed);
        }
        let pending = pending_transfer(
            self.accounts,
            self.organizations,
            organization,
            self.clock.now(),
        )
        .await?;
        let Some((transfer, _)) =
            pending.filter(|(t, _)| t.offered_by() == actor || t.recipient() == actor)
        else {
            return Ok(None);
        };
        Ok(Some(OwnershipTransferSummary {
            id: transfer.id(),
            offered_by: self.username_of(transfer.offered_by()).await?,
            recipient: self.username_of(transfer.recipient()).await?,
            expires_at: transfer.expires_at(),
        }))
    }

    async fn username_of(&self, account: AccountId) -> Result<String, StorageError> {
        let account = self.accounts.find_by_id(account).await?;
        account
            .map(|account| account.username().as_str().to_owned())
            .ok_or_else(|| StorageError {
                message: "a member's account is not stored".to_owned(),
            })
    }
}

/// Use case: the Owner offers the ownership to an active member. Nothing
/// else changes until they accept it.
pub struct OfferOwnership<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> OfferOwnership<'a, A, O, E, C, G>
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

    /// `actor` offers the ownership of `organization` to the member with
    /// this username.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        username: &str,
    ) -> Result<(), OfferOwnershipError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::TransferOwnership,
        )
        .await?;
        let Some(owner) = allowed else {
            return Err(OfferOwnershipError::NotAllowed);
        };
        let recipient =
            member_named(self.accounts, self.organizations, organization, username).await?;
        let Some(recipient) = recipient else {
            return Err(OfferOwnershipError::AccountNotFound);
        };

        // The account is read after its membership: a deactivation from here
        // on moves the revision, and the save refuses it, as it does if the
        // password changes.
        let account = self.accounts.find_by_id(recipient.account_id()).await?;
        let Some(account) = account else {
            return Err(OfferOwnershipError::AccountNotFound);
        };

        let now = self.clock.now();
        let id = OwnershipTransferId::new(self.ids.generate());
        let offered = OwnershipTransfer::offer(
            id,
            self.ids.generate(),
            &owner,
            &recipient,
            account.credential_version(),
            now,
        );
        let (transfer, event) = offered.map_err(|violation| match violation {
            OfferViolation::NotTheOwner => OfferOwnershipError::NotAllowed,
            OfferViolation::AlreadyOwner => OfferOwnershipError::AlreadyOwner,
            OfferViolation::Expelled => OfferOwnershipError::MemberExpelled,
            OfferViolation::Left => OfferOwnershipError::AccountNotFound,
            OfferViolation::AnotherOrganization => OfferOwnershipError::AccountNotFound,
        })?;
        if !account.is_active() {
            return Err(OfferOwnershipError::AccountDeactivated);
        }

        // One that no longer counts is still stored, and the new one takes
        // its place.
        let stored = self
            .organizations
            .find_ownership_transfer(organization)
            .await?;
        let pending =
            pending_transfer(self.accounts, self.organizations, organization, now).await?;
        if pending.is_some() {
            return Err(OfferOwnershipError::AlreadyPending);
        }

        let outcome = self
            .organizations
            .save_ownership_offer(
                &transfer,
                stored.as_ref().map(OwnershipTransfer::id),
                &owner,
                &recipient,
                std::slice::from_ref(&event),
            )
            .await?;
        if outcome == TransferOutcome::Stale {
            return Err(OfferOwnershipError::Changed);
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(())
    }
}

/// Use case: the Owner takes back the pending offer.
pub struct CancelOwnershipTransfer<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> CancelOwnershipTransfer<'a, A, O, E, C, G>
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

    /// `transfer` is the one the Owner saw: if another took its place in the
    /// meantime, that one stays.
    pub async fn execute(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        transfer: OwnershipTransferId,
    ) -> Result<(), OwnershipTransferError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::TransferOwnership,
        )
        .await?;
        let Some(owner) = allowed else {
            return Err(OwnershipTransferError::NotAllowed);
        };
        let now = self.clock.now();
        let pending =
            pending_transfer(self.accounts, self.organizations, organization, now).await?;
        let Some((transfer, _)) = pending.filter(|(pending, _)| pending.id() == transfer) else {
            return Err(OwnershipTransferError::NoTransfer);
        };
        let event = transfer.cancel(self.ids.generate(), actor, now);
        end_transfer(self.organizations, self.events, &transfer, &owner, event).await
    }
}

/// Use case: whom the ownership was offered to accepts it, and becomes the
/// Owner, or rejects it. The previous Owner becomes an Admin. The effect is
/// immediate: the next request of each is authorized with the new role.
pub struct AnswerOwnershipTransfer<'a, A, O, E, C, G> {
    accounts: &'a A,
    organizations: &'a O,
    events: &'a E,
    clock: &'a C,
    ids: &'a G,
}

impl<'a, A, O, E, C, G> AnswerOwnershipTransfer<'a, A, O, E, C, G>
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

    /// `transfer` is the one the actor saw, here and in [`Self::reject`]: if
    /// another took its place in the meantime, that one is not answered.
    pub async fn accept(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        transfer: OwnershipTransferId,
    ) -> Result<(), OwnershipTransferError> {
        let now = self.clock.now();
        let (transfer, mut recipient, credentials) =
            self.offered_to(actor, organization, transfer, now).await?;
        let owner = self
            .organizations
            .find_member(organization, transfer.offered_by())
            .await?;
        let Some(mut owner) = owner else {
            return Err(OwnershipTransferError::NoTransfer);
        };
        let event = transfer
            .accept(
                self.ids.generate(),
                &mut owner,
                &mut recipient,
                credentials,
                now,
            )
            // It was pending a moment ago, so its Owner is not one any more.
            .map_err(|_| OwnershipTransferError::Changed)?;
        let outcome = self
            .organizations
            .save_ownership_handover(
                transfer.id(),
                &owner,
                &recipient,
                std::slice::from_ref(&event),
            )
            .await?;
        if outcome == TransferOutcome::Stale {
            return Err(OwnershipTransferError::Changed);
        }
        // Best effort: the event is already stored.
        let _ = self.events.publish(event).await;
        Ok(())
    }

    pub async fn reject(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        transfer: OwnershipTransferId,
    ) -> Result<(), OwnershipTransferError> {
        let now = self.clock.now();
        let (transfer, recipient, _) = self.offered_to(actor, organization, transfer, now).await?;
        let event = transfer.reject(self.ids.generate(), now);
        end_transfer(
            self.organizations,
            self.events,
            &transfer,
            &recipient,
            event,
        )
        .await
    }

    /// The pending transfer offered to `actor`, if it is the one named, with
    /// the membership the actor was authorized with (one read serves both,
    /// so the save checks the same one) and the credential version of their
    /// account.
    async fn offered_to(
        &self,
        actor: AccountId,
        organization: OrganizationId,
        transfer: OwnershipTransferId,
        now: Timestamp,
    ) -> Result<(OwnershipTransfer, OrganizationMember, u32), OwnershipTransferError> {
        let allowed = member_allowed_to(
            self.accounts,
            self.organizations,
            actor,
            organization,
            OrganizationAction::AnswerOwnershipTransfer,
        )
        .await?;
        let Some(member) = allowed else {
            return Err(OwnershipTransferError::NotAllowed);
        };
        let Some(account) = self.accounts.find_by_id(actor).await? else {
            return Err(OwnershipTransferError::NotAllowed);
        };
        let credentials = account.credential_version();
        let pending = self
            .organizations
            .find_ownership_transfer(organization)
            .await?
            .filter(|pending| {
                pending.id() == transfer && pending.is_pending(&member, credentials, now)
            });
        match pending {
            Some(transfer) => Ok((transfer, member, credentials)),
            None => Err(OwnershipTransferError::NoTransfer),
        }
    }
}

/// Saves that the transfer ended without a new Owner, and announces it.
async fn end_transfer<O: OrganizationRepository, E: EventPublisher>(
    organizations: &O,
    events: &E,
    transfer: &OwnershipTransfer,
    actor: &OrganizationMember,
    event: IdentityEvent,
) -> Result<(), OwnershipTransferError> {
    let outcome = organizations
        .end_ownership_transfer(transfer.id(), actor, std::slice::from_ref(&event))
        .await?;
    if outcome == TransferOutcome::Stale {
        return Err(OwnershipTransferError::Changed);
    }
    // Best effort: the event is already stored.
    let _ = events.publish(event).await;
    Ok(())
}
