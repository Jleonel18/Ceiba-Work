//! The window to join another organization with its team code (E18-2, D105).

use crate::app::Ticket;
use crate::gateway::Failure;

/// Why the code did not let the person in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOrganizationNotice {
    /// `invalid_team_code`: it does not exist or was regenerated.
    WrongCode,
    /// `already_organization_member`.
    AlreadyMember,
    /// `expelled_from_organization`: only its owner or an admin readmits.
    Expelled,
    /// Anything the window has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JoinOrganizationDialog {
    pub(crate) code: String,
    /// The attempt on its way, if any: only its answer counts.
    pub(crate) pending: Option<Ticket>,
    pub(crate) missing: bool,
    pub(crate) notice: Option<JoinOrganizationNotice>,
}

impl JoinOrganizationDialog {
    /// As written: the server accepts it in lower case or without dashes.
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    /// «Unirme» was pressed with no code.
    pub fn is_missing(&self) -> bool {
        self.missing
    }

    pub fn notice(&self) -> Option<JoinOrganizationNotice> {
        self.notice
    }
}
