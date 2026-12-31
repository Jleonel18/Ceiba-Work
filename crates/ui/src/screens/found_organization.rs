//! The window to found one's own organization (E18-1, D107).

use crate::app::Ticket;
use crate::gateway::Failure;
use crate::screens::create::NameError;

/// Why the organization was not founded, or may not have been.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundOrganizationNotice {
    /// `organization_limit_reached`: they own as many as the server allows.
    LimitReached,
    /// No answer, or one that cannot be read: it may be founded, and trying
    /// again would found another with the same name.
    OutcomeUnknown,
    /// Anything else, explained by its kind (E19-3).
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FoundOrganizationDialog {
    pub(crate) name: String,
    /// The attempt on its way, if any: only its answer counts.
    pub(crate) pending: Option<Ticket>,
    pub(crate) name_error: Option<NameError>,
    pub(crate) notice: Option<FoundOrganizationNotice>,
    /// It is founded, and who they are is asked to open it.
    pub(crate) founded: Option<String>,
}

impl FoundOrganizationDialog {
    /// As written, with the spaces around it.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn name_error(&self) -> Option<NameError> {
        self.name_error
    }

    pub fn notice(&self) -> Option<FoundOrganizationNotice> {
        self.notice
    }
}
