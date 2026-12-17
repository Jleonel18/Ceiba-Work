//! The entry screens besides signing in, with the split layout of the
//! login (D36): found the organization (E1-1), sign up with the team code
//! (E1-2) and choose a new password with a one-time code (E1-6).

use crate::app::Ticket;
use crate::gateway::Failure;

/// Which entry screen a form is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// `/setup`: the first account and its organization (E1-1).
    Setup,
    /// `/setup` in local mode: the first launch of the desktop (E13-1, D63).
    Workspace,
    /// `/register`: an account with the team code (E1-2).
    Register,
    /// `/password-reset`: a new password with a one-time code (E1-6).
    PasswordReset,
}

/// A field of an entry form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryField {
    OrganizationName,
    TeamCode,
    ResetCode,
    Username,
    Email,
    Password,
}

impl EntryKind {
    /// The fields of the form, in the order they are shown.
    pub fn fields(self) -> &'static [EntryField] {
        use EntryField::{Email, OrganizationName, Password, ResetCode, TeamCode, Username};
        match self {
            Self::Setup => &[OrganizationName, Username, Email, Password],
            Self::Workspace => &[OrganizationName, Username],
            Self::Register => &[TeamCode, Username, Email, Password],
            Self::PasswordReset => &[ResetCode, Password],
        }
    }
}

/// A notice above the button: what went wrong that is no field's fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryNotice {
    /// `registration_closed`: someone founded the organization meanwhile.
    AlreadyFounded,
    /// `invalid_team_code`.
    WrongTeamCode,
    /// `invalid_reset_code`: wrong, used or older than 24 hours.
    InvalidResetCode,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The state of an entry form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryForm {
    pub(crate) kind: EntryKind,
    pub(crate) organization_name: String,
    pub(crate) team_code: String,
    pub(crate) reset_code: String,
    pub(crate) username: String,
    pub(crate) email: String,
    pub(crate) password: String,
    /// The request on its way: the account, then the sign-in that follows.
    pub(crate) pending: Option<Ticket>,
    pub(crate) missing: Option<EntryField>,
    /// The field an error code of the API is about, and the code.
    pub(crate) error: Option<(EntryField, String)>,
    pub(crate) notice: Option<EntryNotice>,
    /// The new password was saved (E1-6).
    pub(crate) done: bool,
}

impl EntryForm {
    pub fn new(kind: EntryKind) -> Self {
        Self {
            kind,
            organization_name: String::new(),
            team_code: String::new(),
            reset_code: String::new(),
            username: String::new(),
            email: String::new(),
            password: String::new(),
            pending: None,
            missing: None,
            error: None,
            notice: None,
            done: false,
        }
    }

    pub fn kind(&self) -> EntryKind {
        self.kind
    }

    pub fn value(&self, field: EntryField) -> &str {
        match field {
            EntryField::OrganizationName => &self.organization_name,
            EntryField::TeamCode => &self.team_code,
            EntryField::ResetCode => &self.reset_code,
            EntryField::Username => &self.username,
            EntryField::Email => &self.email,
            EntryField::Password => &self.password,
        }
    }

    pub(crate) fn value_mut(&mut self, field: EntryField) -> &mut String {
        match field {
            EntryField::OrganizationName => &mut self.organization_name,
            EntryField::TeamCode => &mut self.team_code,
            EntryField::ResetCode => &mut self.reset_code,
            EntryField::Username => &mut self.username,
            EntryField::Email => &mut self.email,
            EntryField::Password => &mut self.password,
        }
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    /// The first empty field, marked when the form was sent.
    pub fn missing(&self) -> Option<EntryField> {
        self.missing
    }

    /// The error code of the API that belongs to a field, if any.
    pub fn error(&self, field: EntryField) -> Option<&str> {
        self.error
            .as_ref()
            .filter(|(about, _)| *about == field)
            .map(|(_, code)| code.as_str())
    }

    pub fn notice(&self) -> Option<EntryNotice> {
        self.notice
    }

    /// The password was changed with the one-time code (E1-6).
    pub fn is_done(&self) -> bool {
        self.done
    }
}

/// The field an error code of the API is about, if it is about one.
pub(crate) fn field_of(code: &str) -> Option<EntryField> {
    if code.starts_with("organization_name_") {
        Some(EntryField::OrganizationName)
    } else if code.starts_with("username_") {
        Some(EntryField::Username)
    } else if code.starts_with("email_") {
        Some(EntryField::Email)
    } else if code.starts_with("password_") {
        Some(EntryField::Password)
    } else {
        None
    }
}

/// The one-time code as the API expects it: shown in groups to read it
/// better, it is sent without the spaces (D36).
pub(crate) fn compact_code(code: &str) -> String {
    code.chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}
