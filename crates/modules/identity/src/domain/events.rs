use ceiba_kernel::{Id, Timestamp};

use super::access_token::{AccessLevel, AccessTokenId};
use super::account::{AccountId, Username};
use super::known_device::KnownDeviceId;
use super::organization::{OrganizationId, OrganizationName, OrganizationRole};
use super::ownership_transfer::OwnershipTransferId;
use super::password_reset::PasswordResetId;
use super::session::SessionId;

/// Domain events of the identity module. Every state change emits one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityEvent {
    AccountRegistered {
        event_id: Id,
        account_id: AccountId,
        username: Username,
        occurred_at: Timestamp,
    },
    /// A person deactivated their own account (E1-10): it neither logs in
    /// nor acts anywhere until they reactivate it.
    AccountDeactivated {
        event_id: Id,
        account_id: AccountId,
        /// The organizations it is a member of, expelled or not: whether it
        /// may work in each one changed, and other modules keep copies of
        /// that answer (D25).
        organization_ids: Vec<OrganizationId>,
        occurred_at: Timestamp,
    },
    /// A person reactivated their account with their username and password
    /// (E1-10).
    AccountReactivated {
        event_id: Id,
        account_id: AccountId,
        /// As in [`Self::AccountDeactivated`].
        organization_ids: Vec<OrganizationId>,
        occurred_at: Timestamp,
    },
    /// An organization was founded and its founder became its Owner. Carries
    /// no team code: an event is kept forever and read by many.
    OrganizationFounded {
        event_id: Id,
        organization_id: OrganizationId,
        name: OrganizationName,
        /// The founder, now the Owner.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The Owner or an Admin replaced the team code of the organization
    /// (E1-8). Carries no team code, neither the old nor the new one: an
    /// event is kept forever and read by many.
    TeamCodeRegenerated {
        event_id: Id,
        organization_id: OrganizationId,
        /// The Owner or the Admin who regenerated it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The Owner or an Admin changed the name of the organization (E18-8).
    OrganizationRenamed {
        event_id: Id,
        organization_id: OrganizationId,
        previous_name: OrganizationName,
        name: OrganizationName,
        /// The Owner or the Admin who changed it.
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// An account joined an organization with its team code, as a Member:
    /// for the first time, or again after leaving it (E18-9).
    MemberJoinedOrganization {
        event_id: Id,
        organization_id: OrganizationId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The Owner or an Admin expelled a member (E1-7). The membership and
    /// its history are kept.
    MemberExpelled {
        event_id: Id,
        organization_id: OrganizationId,
        account_id: AccountId,
        expelled_by: AccountId,
        occurred_at: Timestamp,
    },
    /// A member left the organization on its own (E18-9). The membership and
    /// its history are kept.
    MemberLeft {
        event_id: Id,
        organization_id: OrganizationId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The Owner or an Admin readmitted an expelled member, as a Member
    /// (E1-7).
    MemberReadmitted {
        event_id: Id,
        organization_id: OrganizationId,
        account_id: AccountId,
        readmitted_by: AccountId,
        occurred_at: Timestamp,
    },
    /// The Owner or an Admin appointed an admin or removed one (E18-4).
    OrganizationRoleChanged {
        event_id: Id,
        organization_id: OrganizationId,
        account_id: AccountId,
        /// The role the member has from then on.
        role: OrganizationRole,
        changed_by: AccountId,
        occurred_at: Timestamp,
    },
    /// The Owner offered the ownership to another member (E18-5). Nothing
    /// changes until they accept.
    OwnershipTransferOffered {
        event_id: Id,
        transfer_id: OwnershipTransferId,
        organization_id: OrganizationId,
        /// Whom it was offered to.
        account_id: AccountId,
        offered_by: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    /// The Owner took back the offer before it was answered (E18-5).
    OwnershipTransferCancelled {
        event_id: Id,
        transfer_id: OwnershipTransferId,
        organization_id: OrganizationId,
        /// Whom it had been offered to.
        account_id: AccountId,
        cancelled_by: AccountId,
        occurred_at: Timestamp,
    },
    /// Whom the ownership was offered to rejected it (E18-5).
    OwnershipTransferRejected {
        event_id: Id,
        transfer_id: OwnershipTransferId,
        organization_id: OrganizationId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// Whom the ownership was offered to accepted it: they are the Owner and
    /// the previous one is an Admin (E18-5). It says both changes of role, so
    /// no `OrganizationRoleChanged` goes with it.
    OwnershipTransferred {
        event_id: Id,
        transfer_id: OwnershipTransferId,
        organization_id: OrganizationId,
        /// The new Owner.
        account_id: AccountId,
        previous_owner: AccountId,
        occurred_at: Timestamp,
    },
    /// Carries neither the password nor its hash: an event is kept forever
    /// and read by many.
    PasswordChanged {
        event_id: Id,
        account_id: AccountId,
        /// The session the password was changed from, the only one of the
        /// account that keeps working.
        session_id: SessionId,
        occurred_at: Timestamp,
    },
    /// An owner or an admin of an organization issued a one-time code for a
    /// member to choose a new password (E1-6). Carries neither the code nor
    /// its hash.
    PasswordResetIssued {
        event_id: Id,
        reset_id: PasswordResetId,
        /// The organization whose authority the code was issued with.
        organization_id: OrganizationId,
        account_id: AccountId,
        issued_by: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    /// The person used the code and chose a new password. Carries neither
    /// the password nor its hash.
    PasswordResetCompleted {
        event_id: Id,
        reset_id: PasswordResetId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    SessionStarted {
        event_id: Id,
        session_id: SessionId,
        account_id: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    SessionRenewed {
        event_id: Id,
        session_id: SessionId,
        account_id: AccountId,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    SessionRevoked {
        event_id: Id,
        session_id: SessionId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A person created a personal token (E1-12). Carries neither the token,
    /// nor its hash, nor its name.
    AccessTokenCreated {
        event_id: Id,
        token_id: AccessTokenId,
        account_id: AccountId,
        organization_id: OrganizationId,
        access: AccessLevel,
        expires_at: Timestamp,
        occurred_at: Timestamp,
    },
    AccessTokenRevoked {
        event_id: Id,
        token_id: AccessTokenId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// The account logged in with the right password from a device it had
    /// not used, which got a mark of known device (E1-11). Carries neither
    /// the mark nor its hash.
    KnownDeviceAdded {
        event_id: Id,
        device_id: KnownDeviceId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
    /// A device stopped being known by an action: the password changed
    /// (E1-4, E1-6), or the account logged in from one device more than it
    /// keeps and this was the least recently used. A device left unused
    /// for a year needs no event: it stopped counting by the passing of
    /// time, as a session expires, and deleting it only frees storage.
    KnownDeviceForgotten {
        event_id: Id,
        device_id: KnownDeviceId,
        account_id: AccountId,
        occurred_at: Timestamp,
    },
}

impl IdentityEvent {
    /// Stable name of the event, as listed in `docs/domain.md`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::AccountRegistered { .. } => "AccountRegistered",
            Self::AccountDeactivated { .. } => "AccountDeactivated",
            Self::AccountReactivated { .. } => "AccountReactivated",
            Self::OrganizationFounded { .. } => "OrganizationFounded",
            Self::TeamCodeRegenerated { .. } => "TeamCodeRegenerated",
            Self::OrganizationRenamed { .. } => "OrganizationRenamed",
            Self::MemberJoinedOrganization { .. } => "MemberJoinedOrganization",
            Self::MemberExpelled { .. } => "MemberExpelled",
            Self::MemberLeft { .. } => "MemberLeft",
            Self::MemberReadmitted { .. } => "MemberReadmitted",
            Self::OrganizationRoleChanged { .. } => "OrganizationRoleChanged",
            Self::OwnershipTransferOffered { .. } => "OwnershipTransferOffered",
            Self::OwnershipTransferCancelled { .. } => "OwnershipTransferCancelled",
            Self::OwnershipTransferRejected { .. } => "OwnershipTransferRejected",
            Self::OwnershipTransferred { .. } => "OwnershipTransferred",
            Self::PasswordChanged { .. } => "PasswordChanged",
            Self::PasswordResetIssued { .. } => "PasswordResetIssued",
            Self::PasswordResetCompleted { .. } => "PasswordResetCompleted",
            Self::SessionStarted { .. } => "SessionStarted",
            Self::SessionRenewed { .. } => "SessionRenewed",
            Self::SessionRevoked { .. } => "SessionRevoked",
            Self::AccessTokenCreated { .. } => "AccessTokenCreated",
            Self::AccessTokenRevoked { .. } => "AccessTokenRevoked",
            Self::KnownDeviceAdded { .. } => "KnownDeviceAdded",
            Self::KnownDeviceForgotten { .. } => "KnownDeviceForgotten",
        }
    }

    /// Identifier of this event, unique among all the events ever stored.
    pub fn id(&self) -> Id {
        match self {
            Self::AccountRegistered { event_id, .. }
            | Self::AccountDeactivated { event_id, .. }
            | Self::AccountReactivated { event_id, .. }
            | Self::OrganizationFounded { event_id, .. }
            | Self::TeamCodeRegenerated { event_id, .. }
            | Self::OrganizationRenamed { event_id, .. }
            | Self::MemberJoinedOrganization { event_id, .. }
            | Self::MemberExpelled { event_id, .. }
            | Self::MemberLeft { event_id, .. }
            | Self::MemberReadmitted { event_id, .. }
            | Self::OrganizationRoleChanged { event_id, .. }
            | Self::OwnershipTransferOffered { event_id, .. }
            | Self::OwnershipTransferCancelled { event_id, .. }
            | Self::OwnershipTransferRejected { event_id, .. }
            | Self::OwnershipTransferred { event_id, .. }
            | Self::PasswordChanged { event_id, .. }
            | Self::PasswordResetIssued { event_id, .. }
            | Self::PasswordResetCompleted { event_id, .. }
            | Self::SessionStarted { event_id, .. }
            | Self::SessionRenewed { event_id, .. }
            | Self::SessionRevoked { event_id, .. }
            | Self::AccessTokenCreated { event_id, .. }
            | Self::AccessTokenRevoked { event_id, .. }
            | Self::KnownDeviceAdded { event_id, .. }
            | Self::KnownDeviceForgotten { event_id, .. } => *event_id,
        }
    }

    /// The account the event is about.
    pub fn account_id(&self) -> AccountId {
        match self {
            Self::AccountRegistered { account_id, .. }
            | Self::AccountDeactivated { account_id, .. }
            | Self::AccountReactivated { account_id, .. }
            | Self::OrganizationFounded { account_id, .. }
            | Self::TeamCodeRegenerated { account_id, .. }
            | Self::OrganizationRenamed { account_id, .. }
            | Self::MemberJoinedOrganization { account_id, .. }
            | Self::MemberExpelled { account_id, .. }
            | Self::MemberLeft { account_id, .. }
            | Self::MemberReadmitted { account_id, .. }
            | Self::OrganizationRoleChanged { account_id, .. }
            | Self::OwnershipTransferOffered { account_id, .. }
            | Self::OwnershipTransferCancelled { account_id, .. }
            | Self::OwnershipTransferRejected { account_id, .. }
            | Self::OwnershipTransferred { account_id, .. }
            | Self::PasswordChanged { account_id, .. }
            | Self::PasswordResetIssued { account_id, .. }
            | Self::PasswordResetCompleted { account_id, .. }
            | Self::SessionStarted { account_id, .. }
            | Self::SessionRenewed { account_id, .. }
            | Self::SessionRevoked { account_id, .. }
            | Self::AccessTokenCreated { account_id, .. }
            | Self::AccessTokenRevoked { account_id, .. }
            | Self::KnownDeviceAdded { account_id, .. }
            | Self::KnownDeviceForgotten { account_id, .. } => *account_id,
        }
    }

    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::AccountRegistered { occurred_at, .. }
            | Self::AccountDeactivated { occurred_at, .. }
            | Self::AccountReactivated { occurred_at, .. }
            | Self::OrganizationFounded { occurred_at, .. }
            | Self::TeamCodeRegenerated { occurred_at, .. }
            | Self::OrganizationRenamed { occurred_at, .. }
            | Self::MemberJoinedOrganization { occurred_at, .. }
            | Self::MemberExpelled { occurred_at, .. }
            | Self::MemberLeft { occurred_at, .. }
            | Self::MemberReadmitted { occurred_at, .. }
            | Self::OrganizationRoleChanged { occurred_at, .. }
            | Self::OwnershipTransferOffered { occurred_at, .. }
            | Self::OwnershipTransferCancelled { occurred_at, .. }
            | Self::OwnershipTransferRejected { occurred_at, .. }
            | Self::OwnershipTransferred { occurred_at, .. }
            | Self::PasswordChanged { occurred_at, .. }
            | Self::PasswordResetIssued { occurred_at, .. }
            | Self::PasswordResetCompleted { occurred_at, .. }
            | Self::SessionStarted { occurred_at, .. }
            | Self::SessionRenewed { occurred_at, .. }
            | Self::SessionRevoked { occurred_at, .. }
            | Self::AccessTokenCreated { occurred_at, .. }
            | Self::AccessTokenRevoked { occurred_at, .. }
            | Self::KnownDeviceAdded { occurred_at, .. }
            | Self::KnownDeviceForgotten { occurred_at, .. } => *occurred_at,
        }
    }

    /// The organization the event happened in, if it happened in one.
    pub fn organization_id(&self) -> Option<OrganizationId> {
        match self {
            Self::OrganizationFounded {
                organization_id, ..
            }
            | Self::TeamCodeRegenerated {
                organization_id, ..
            }
            | Self::OrganizationRenamed {
                organization_id, ..
            }
            | Self::MemberJoinedOrganization {
                organization_id, ..
            }
            | Self::MemberExpelled {
                organization_id, ..
            }
            | Self::MemberLeft {
                organization_id, ..
            }
            | Self::MemberReadmitted {
                organization_id, ..
            }
            | Self::OrganizationRoleChanged {
                organization_id, ..
            }
            | Self::OwnershipTransferOffered {
                organization_id, ..
            }
            | Self::OwnershipTransferCancelled {
                organization_id, ..
            }
            | Self::OwnershipTransferRejected {
                organization_id, ..
            }
            | Self::OwnershipTransferred {
                organization_id, ..
            }
            | Self::PasswordResetIssued {
                organization_id, ..
            }
            | Self::AccessTokenCreated {
                organization_id, ..
            } => Some(*organization_id),
            // Listed one by one, so a new event has to say whether it has one.
            Self::AccountRegistered { .. }
            // They happen in the whole server.
            | Self::AccountDeactivated { .. }
            | Self::AccountReactivated { .. }
            | Self::PasswordChanged { .. }
            | Self::PasswordResetCompleted { .. }
            | Self::SessionStarted { .. }
            | Self::SessionRenewed { .. }
            | Self::SessionRevoked { .. }
            | Self::AccessTokenRevoked { .. }
            | Self::KnownDeviceAdded { .. }
            | Self::KnownDeviceForgotten { .. } => None,
        }
    }
}
