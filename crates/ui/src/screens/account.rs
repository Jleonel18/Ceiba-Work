//! «Mi cuenta» (E1-3, E1-4): the sessions of each device and the change of
//! password, as approved in `docs/mockups/mi-cuenta.html` (D36).

use crate::app::Ticket;
use crate::gateway::{Failure, SessionId, SessionInfo};
use crate::screens::assistant::Assistant;
use crate::screens::email::Emails;

/// Something that loads from the system and can fail.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Loadable<T> {
    #[default]
    Loading,
    /// No answer; it can be retried.
    Failed,
    Loaded(T),
}

impl<T> Loadable<T> {
    pub fn loaded(&self) -> Option<&T> {
        match self {
            Self::Loaded(value) => Some(value),
            _ => None,
        }
    }
}

/// A field of the change of password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordField {
    Current,
    New,
}

/// A notice of the sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionNotice {
    /// The session of another device was closed; its name, if it had one.
    Closed(Option<String>),
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountPage {
    pub(crate) sessions: Loadable<Vec<SessionInfo>>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) closing: Option<(Ticket, SessionId)>,
    pub(crate) session_notice: Option<SessionNotice>,
    pub(crate) current: String,
    pub(crate) new: String,
    pub(crate) pending: Option<Ticket>,
    pub(crate) missing: Option<PasswordField>,
    pub(crate) error: Option<(PasswordField, String)>,
    pub(crate) password_notice: Option<PasswordNotice>,
    pub(crate) assistant: Assistant,
    pub(crate) emails: Emails,
    pub(crate) deactivation: Option<Deactivation>,
}

/// The window of «Desactivar mi cuenta» (E1-10, D103).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deactivation {
    pub(crate) password: String,
    pub(crate) pending: Option<Ticket>,
    pub(crate) problem: Option<DeactivationProblem>,
}

/// Why the account was not deactivated, said inside its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeactivationProblem {
    /// Nothing was sent: the password is empty.
    PasswordMissing,
    /// `wrong_current_password`.
    WrongPassword,
    /// The wrong passwords in a row, counted with those of the change of
    /// password (D28).
    TooManyAttempts,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

impl Deactivation {
    pub fn password(&self) -> &str {
        &self.password
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn problem(&self) -> Option<DeactivationProblem> {
        self.problem
    }
}

/// A notice of the change of password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordNotice {
    Changed,
    /// Too many wrong current passwords in a row (E1-11, D28): it has to
    /// wait, so a few seconds later would not do.
    TooManyAttempts,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

impl AccountPage {
    pub fn assistant(&self) -> &Assistant {
        &self.assistant
    }

    pub fn emails(&self) -> &Emails {
        &self.emails
    }

    pub fn deactivation(&self) -> Option<&Deactivation> {
        self.deactivation.as_ref()
    }

    pub fn sessions(&self) -> &Loadable<Vec<SessionInfo>> {
        &self.sessions
    }

    /// The session being closed, while its answer is on its way.
    pub fn closing(&self) -> Option<&SessionId> {
        self.closing.as_ref().map(|(_, id)| id)
    }

    pub fn session_notice(&self) -> Option<&SessionNotice> {
        self.session_notice.as_ref()
    }

    pub fn current_password(&self) -> &str {
        &self.current
    }

    pub fn new_password(&self) -> &str {
        &self.new
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn missing(&self) -> Option<PasswordField> {
        self.missing
    }

    pub fn error(&self, field: PasswordField) -> Option<&str> {
        self.error
            .as_ref()
            .filter(|(about, _)| *about == field)
            .map(|(_, code)| code.as_str())
    }

    pub fn password_notice(&self) -> Option<PasswordNotice> {
        self.password_notice
    }
}
