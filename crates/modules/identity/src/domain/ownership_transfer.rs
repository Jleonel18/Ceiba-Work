use std::time::Duration;

use ceiba_kernel::{Id, Timestamp};

use super::account::AccountId;
use super::events::IdentityEvent;
use super::organization::{OrganizationId, OrganizationMember, OrganizationRole};

/// Identifier of an [`OwnershipTransfer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OwnershipTransferId(Id);

impl OwnershipTransferId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

/// Why the ownership was not offered to a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferViolation {
    /// Only the Owner has an ownership to offer.
    NotTheOwner,
    /// The member already is the Owner.
    AlreadyOwner,
    /// An expelled member is readmitted first.
    Expelled,
    /// Who left comes back first (E18-9).
    Left,
    /// The two memberships are of different organizations.
    AnotherOrganization,
}

/// The transfer no longer counts, or it is not between these two members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoPendingTransfer;

/// The offer of an Owner to hand the organization over to another member
/// (E18-5, D102). Until the member accepts, nothing changes.
///
/// An organization has one at a time. One that was answered, cancelled or
/// replaced is not kept: its events are its history. It stops counting by
/// itself, with no event, when it expires, when the member is expelled
/// (readmitting them does not bring it back, because it belongs to the
/// admission it was offered in, D25) and when the password of the member
/// changes: an Admin may have reset it (E1-6), and whoever holds the account
/// now may not be whom the Owner chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnershipTransfer {
    id: OwnershipTransferId,
    organization_id: OrganizationId,
    offered_by: AccountId,
    recipient: AccountId,
    recipient_admission: u32,
    recipient_credentials: u32,
    offered_at: Timestamp,
    expires_at: Timestamp,
}

impl OwnershipTransfer {
    /// How long the member has to answer.
    pub const VALIDITY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

    /// `owner` offers the ownership to `recipient`, whose account has the
    /// credential version `recipient_credentials`; the event announces it.
    /// That there is no other pending transfer, and that the account of the
    /// recipient is active, is the use case's to check.
    pub fn offer(
        id: OwnershipTransferId,
        event_id: Id,
        owner: &OrganizationMember,
        recipient: &OrganizationMember,
        recipient_credentials: u32,
        now: Timestamp,
    ) -> Result<(Self, IdentityEvent), OfferViolation> {
        if owner.role() != OrganizationRole::Owner {
            return Err(OfferViolation::NotTheOwner);
        }
        if owner.organization_id() != recipient.organization_id() {
            return Err(OfferViolation::AnotherOrganization);
        }
        if recipient.role() == OrganizationRole::Owner {
            return Err(OfferViolation::AlreadyOwner);
        }
        if recipient.is_expelled() {
            return Err(OfferViolation::Expelled);
        }
        if recipient.has_left() {
            return Err(OfferViolation::Left);
        }
        let transfer = Self {
            id,
            organization_id: owner.organization_id(),
            offered_by: owner.account_id(),
            recipient: recipient.account_id(),
            recipient_admission: recipient.admission_revision(),
            recipient_credentials,
            offered_at: now,
            expires_at: now.saturating_add(Self::VALIDITY),
        };
        let event = IdentityEvent::OwnershipTransferOffered {
            event_id,
            transfer_id: id,
            organization_id: transfer.organization_id,
            account_id: transfer.recipient,
            offered_by: transfer.offered_by,
            expires_at: transfer.expires_at,
            occurred_at: now,
        };
        Ok((transfer, event))
    }

    /// Rebuilds a transfer from stored data. It emits no event.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: OwnershipTransferId,
        organization_id: OrganizationId,
        offered_by: AccountId,
        recipient: AccountId,
        recipient_admission: u32,
        recipient_credentials: u32,
        offered_at: Timestamp,
        expires_at: Timestamp,
    ) -> Self {
        Self {
            id,
            organization_id,
            offered_by,
            recipient,
            recipient_admission,
            recipient_credentials,
            offered_at,
            expires_at,
        }
    }

    /// Whether it can still be answered, given the membership of its
    /// recipient and the credential version of their account as they are now.
    pub fn is_pending(
        &self,
        recipient: &OrganizationMember,
        recipient_credentials: u32,
        now: Timestamp,
    ) -> bool {
        now < self.expires_at
            && recipient.organization_id() == self.organization_id
            && recipient.account_id() == self.recipient
            && recipient.is_present()
            && recipient.admission_revision() == self.recipient_admission
            && recipient_credentials == self.recipient_credentials
    }

    /// The recipient accepts: it becomes the Owner and `owner`, an Admin.
    /// If the transfer does not count any more, neither of them changes.
    pub fn accept(
        &self,
        event_id: Id,
        owner: &mut OrganizationMember,
        recipient: &mut OrganizationMember,
        recipient_credentials: u32,
        now: Timestamp,
    ) -> Result<IdentityEvent, NoPendingTransfer> {
        let from_the_owner = owner.organization_id() == self.organization_id
            && owner.account_id() == self.offered_by
            && owner.role() == OrganizationRole::Owner;
        if !from_the_owner || !self.is_pending(recipient, recipient_credentials, now) {
            return Err(NoPendingTransfer);
        }
        OrganizationMember::hand_over_ownership(owner, recipient, now);
        Ok(IdentityEvent::OwnershipTransferred {
            event_id,
            transfer_id: self.id,
            organization_id: self.organization_id,
            account_id: self.recipient,
            previous_owner: self.offered_by,
            occurred_at: now,
        })
    }

    /// The recipient rejects it. That it is pending, and that the recipient
    /// is who does it, is the use case's to check.
    pub fn reject(&self, event_id: Id, now: Timestamp) -> IdentityEvent {
        IdentityEvent::OwnershipTransferRejected {
            event_id,
            transfer_id: self.id,
            organization_id: self.organization_id,
            account_id: self.recipient,
            occurred_at: now,
        }
    }

    /// `cancelled_by`, the Owner, takes it back. That it is pending is the
    /// use case's to check.
    pub fn cancel(&self, event_id: Id, cancelled_by: AccountId, now: Timestamp) -> IdentityEvent {
        IdentityEvent::OwnershipTransferCancelled {
            event_id,
            transfer_id: self.id,
            organization_id: self.organization_id,
            account_id: self.recipient,
            cancelled_by,
            occurred_at: now,
        }
    }

    pub fn id(&self) -> OwnershipTransferId {
        self.id
    }

    pub fn organization_id(&self) -> OrganizationId {
        self.organization_id
    }

    /// The Owner who offered it.
    pub fn offered_by(&self) -> AccountId {
        self.offered_by
    }

    /// Whom it was offered to.
    pub fn recipient(&self) -> AccountId {
        self.recipient
    }

    /// The admission of the recipient it was offered in.
    pub fn recipient_admission(&self) -> u32 {
        self.recipient_admission
    }

    /// The credential version the account of the recipient had when it was
    /// offered.
    pub fn recipient_credentials(&self) -> u32 {
        self.recipient_credentials
    }

    pub fn offered_at(&self) -> Timestamp {
        self.offered_at
    }

    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::domain::{Organization, OrganizationName, TeamCode};

    fn at(text: &str) -> Timestamp {
        Timestamp::parse_rfc3339(text).unwrap()
    }

    fn now() -> Timestamp {
        at("2026-12-29T10:00:00Z")
    }

    fn new_id() -> Id {
        Id::new_v7(now())
    }

    /// An organization with its Owner and a Member.
    fn owner_and_member() -> (OrganizationMember, OrganizationMember) {
        let code = TeamCode::parse("K7QM-2XRD-9TFA").unwrap();
        let (organization, owner, _) = Organization::found(
            OrganizationId::new(new_id()),
            new_id(),
            OrganizationName::new("Ceiba").unwrap(),
            code.clone(),
            AccountId::new(new_id()),
            now(),
        );
        let (member, _) = organization
            .admit_with_code(&code, AccountId::new(new_id()), new_id(), now())
            .unwrap();
        (owner, member)
    }

    fn offer(
        owner: &OrganizationMember,
        recipient: &OrganizationMember,
    ) -> Result<OwnershipTransfer, OfferViolation> {
        let id = OwnershipTransferId::new(new_id());
        OwnershipTransfer::offer(id, new_id(), owner, recipient, 1, now())
            .map(|(transfer, _)| transfer)
    }

    #[test]
    fn only_the_owner_offers_it_and_only_to_someone_else_of_the_organization() {
        let (owner, member) = owner_and_member();
        let (_, stranger) = owner_and_member();
        assert_eq!(offer(&member, &owner), Err(OfferViolation::NotTheOwner));
        assert_eq!(offer(&owner, &owner), Err(OfferViolation::AlreadyOwner));
        assert_eq!(
            offer(&owner, &stranger),
            Err(OfferViolation::AnotherOrganization)
        );
        let mut expelled = member.clone();
        expelled.expel(new_id(), owner.account_id(), now()).unwrap();
        assert_eq!(offer(&owner, &expelled), Err(OfferViolation::Expelled));
        assert!(offer(&owner, &member).is_ok());
    }

    #[test]
    fn it_counts_for_seven_days_to_the_millisecond() {
        let (owner, member) = owner_and_member();
        let transfer = offer(&owner, &member).unwrap();
        assert!(transfer.is_pending(&member, 1, at("2027-01-05T09:59:59.999Z")));
        assert!(!transfer.is_pending(&member, 1, at("2027-01-05T10:00:00Z")));
        assert!(!transfer.is_pending(&owner, 1, now()));
    }

    #[test]
    fn accepting_changes_both_members_and_keeps_their_admissions() {
        let (mut owner, mut member) = owner_and_member();
        let transfer = offer(&owner, &member).unwrap();
        transfer
            .accept(new_id(), &mut owner, &mut member, 1, now())
            .unwrap();
        assert_eq!(owner.role(), OrganizationRole::Admin);
        assert_eq!(member.role(), OrganizationRole::Owner);
        for changed in [&owner, &member] {
            assert_eq!(changed.revision(), 2);
            assert_eq!(changed.admission_revision(), 1);
        }
    }

    #[test]
    fn a_transfer_that_does_not_count_changes_nobody() {
        let (owner, member) = owner_and_member();
        let transfer = offer(&owner, &member).unwrap();

        let mut readmitted = member.clone();
        readmitted
            .expel(new_id(), owner.account_id(), now())
            .unwrap();
        readmitted
            .readmit(new_id(), owner.account_id(), now())
            .unwrap();
        let (_, stranger) = owner_and_member();
        let expired = at("2027-01-05T10:00:00Z");
        for (from, to, credentials, when) in [
            (&owner, &readmitted, 1, now()),
            (&owner, &stranger, 1, now()),
            // Not from the Owner any more, or not from this one.
            (&member, &member, 1, now()),
            (&owner, &member, 1, expired),
            // The password of the recipient changed.
            (&owner, &member, 2, now()),
        ] {
            let (mut from_after, mut to_after) = (from.clone(), to.clone());
            assert_eq!(
                transfer.accept(new_id(), &mut from_after, &mut to_after, credentials, when),
                Err(NoPendingTransfer)
            );
            assert_eq!((&from_after, &to_after), (from, to));
        }
    }
}
