//! The dialog to join a project with its code (E3-5), as approved in
//! `docs/mockups/unirse-con-codigo.html` (D32).

use crate::app::Ticket;
use crate::gateway::Failure;

/// Why the code did not let the person in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinNotice {
    /// `invalid_project_code`: does not exist, another organization's or
    /// regenerated; one notice for all, to reveal no projects (D33).
    WrongCode,
    /// `already_project_member`.
    AlreadyMember,
    /// `removed_from_project`: an admin removed them.
    Removed,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JoinDialog {
    pub(crate) code: String,
    /// The attempt on its way, if any: only its answer counts.
    pub(crate) pending: Option<Ticket>,
    pub(crate) missing: bool,
    pub(crate) notice: Option<JoinNotice>,
}

impl JoinDialog {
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

    pub fn notice(&self) -> Option<JoinNotice> {
        self.notice
    }
}
