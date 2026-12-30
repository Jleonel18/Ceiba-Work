//! Transferring the ownership of the organization (E18-5, D102): what
//! «Organización» and «Mis proyectos» share.

use crate::app::Ticket;
use crate::gateway::{Failure, OwnershipTransfer, OwnershipTransferId};

/// A notice about the ownership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnershipNotice {
    /// The person accepted it: they are the owner now.
    Accepted,
    Rejected,
    Cancelled,
    /// `ownership_transfer_not_found`, or an answer that was lost and a
    /// transfer that is no longer there: how it ended is not known.
    NotPending,
    /// `ownership_transfer_pending`: there is one already.
    AlreadyPending,
    /// `account_deactivated`: the person it was offered to.
    AccountDeactivated(String),
    /// `member_expelled`.
    MemberExpelled(String),
    /// `account_not_found`.
    AccountNotFound(String),
    ChangedMeanwhile,
    NotAllowed,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The dialog open: offering and accepting are confirmed, without the
/// password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnershipDialog {
    /// Offer it to this person.
    Offer(String),
    /// Accept this transfer, the one that was on screen.
    Accept(OwnershipTransfer),
}

/// What was asked of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OwnershipStep {
    Offer(String),
    Cancel(OwnershipTransferId),
    Accept(OwnershipTransferId),
    Reject(OwnershipTransferId),
}

/// A pending transfer the server has and the screen has not read yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnseenOffer {
    pub(crate) recipient: Option<String>,
    pub(crate) load_failed: bool,
}

impl UnseenOffer {
    /// Whom it was offered to, if this page offered it; `None` when the
    /// server only said that there is one already.
    pub fn recipient(&self) -> Option<&str> {
        self.recipient.as_deref()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnershipPanel {
    /// The one pending, if the person is its owner or its recipient.
    pub(crate) transfer: Option<OwnershipTransfer>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) dialog: Option<OwnershipDialog>,
    pub(crate) sending: Option<(Ticket, OwnershipStep)>,
    pub(crate) notice: Option<OwnershipNotice>,
    /// A step whose answer was lost: the next load says what is known.
    pub(crate) unconfirmed: Option<(OwnershipStep, Failure)>,
    /// Until a load brings the transfer it is about.
    pub(crate) unseen: Option<UnseenOffer>,
}

impl OwnershipPanel {
    pub fn transfer(&self) -> Option<&OwnershipTransfer> {
        self.transfer.as_ref()
    }

    pub fn dialog(&self) -> Option<&OwnershipDialog> {
        self.dialog.as_ref()
    }

    pub fn notice(&self) -> Option<&OwnershipNotice> {
        self.notice.as_ref()
    }

    /// The offer the server has, when reading it failed: it is said anyway,
    /// with a way to ask for it again.
    pub fn unseen_offer(&self) -> Option<&UnseenOffer> {
        self.unseen.as_ref().filter(|offer| offer.load_failed)
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// What outlives a change of screen: a request on its way, a step not
    /// confirmed yet and, unless the screen that is left showed it, how the
    /// last one ended.
    pub(crate) fn into_next_screen(self, notice_was_shown: bool) -> Self {
        Self {
            sending: self.sending,
            unconfirmed: self.unconfirmed,
            unseen: self.unseen,
            notice: self.notice.filter(|_| !notice_was_shown),
            ..Self::default()
        }
    }

    pub fn is_sending(&self) -> bool {
        self.sending.is_some()
    }
}
