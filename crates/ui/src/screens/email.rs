//! The part of «Mi cuenta» about what the person gets by email (E15-3,
//! D75).

use crate::app::Ticket;
use crate::gateway::{EmailSettings, Failure};
use crate::screens::account::Loadable;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailNotice {
    Saved,
    Failed(Failure),
}

/// A change on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saving {
    pub ticket: Ticket,
    /// What the server has if it fails.
    pub before: EmailSettings,
    /// What it has if it does not.
    pub sent: EmailSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Emails {
    pub(crate) settings: Loadable<EmailSettings>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) saving: Option<Saving>,
    pub(crate) notice: Option<EmailNotice>,
}

impl Emails {
    /// Whether there is anything to show: the organization uses the plugin,
    /// or it could not be known.
    pub fn is_shown(&self) -> bool {
        match &self.settings {
            Loadable::Loading => false,
            Loadable::Failed => true,
            Loadable::Loaded(settings) => settings.on,
        }
    }

    pub fn settings(&self) -> &Loadable<EmailSettings> {
        &self.settings
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn notice(&self) -> Option<EmailNotice> {
        self.notice
    }
}
