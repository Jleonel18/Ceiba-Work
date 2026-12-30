//! Sign in (E1-3), as approved in `docs/mockups/login.html` (D32).

use crate::app::Ticket;
use crate::gateway::Failure;

/// A field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginField {
    Username,
    Password,
}

/// The notice above the button. The causes of a refused login share one
/// generic notice, so it never tells which one it was (D32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginNotice {
    /// Wrong credentials, `too_many_attempts` or `too_many_requests`.
    Generic,
    /// `server_busy`: nothing to do with what the person wrote.
    ServerBusy,
    /// `account_deactivated`, only after the right password (E1-10): the
    /// person may reactivate it and get in.
    AccountDeactivated,
    /// The person has just deactivated their account (E1-10).
    Deactivated,
    /// The session ended while the interface was in use.
    SessionEnded,
    /// A failure of the system, or no answer (E19-3); any other refusal is
    /// `Generic` (D32).
    Failed(Failure),
}

impl LoginNotice {
    /// The notice of a refusal the screen has no words for. Only a failure
    /// of the system and no answer are told apart from the generic notice,
    /// so it never tells why a sign-in was refused (D32, E19-3).
    pub(crate) fn of(failure: Failure) -> Self {
        match failure {
            Failure::System { .. } | Failure::Unreachable => Self::Failed(failure),
            Failure::Busy => Self::ServerBusy,
            Failure::Invalid
            | Failure::NotAllowed
            | Failure::NotFound
            | Failure::ChangedMeanwhile => Self::Generic,
        }
    }
}

/// The links of the screen besides the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginLink {
    /// «Registrarme con el código del equipo» (E1-2).
    Register,
    /// «Usar un código» to reset a forgotten password (E1-6).
    UseResetCode,
}

/// The state of the sign-in form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoginForm {
    pub(crate) username: String,
    pub(crate) password: String,
    /// The attempt on its way, if any: only its answer counts.
    pub(crate) pending: Option<Ticket>,
    pub(crate) missing: Option<LoginField>,
    pub(crate) notice: Option<LoginNotice>,
}

impl LoginForm {
    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    /// Waiting for the answer: «Entrar» cannot be pressed meanwhile.
    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    /// The first empty field, marked when «Entrar» was pressed.
    pub fn missing(&self) -> Option<LoginField> {
        self.missing
    }

    pub fn notice(&self) -> Option<LoginNotice> {
        self.notice
    }

    /// Whether the screen offers «Reactivar y entrar» (E1-10).
    pub fn offers_reactivation(&self) -> bool {
        self.notice == Some(LoginNotice::AccountDeactivated)
    }

    /// The offer was for what was written: another name or password is
    /// another sign-in.
    pub(crate) fn withdraw_reactivation(&mut self) {
        if self.offers_reactivation() && !self.is_sending() {
            self.notice = None;
        }
    }

    pub fn links(&self) -> [LoginLink; 2] {
        [LoginLink::Register, LoginLink::UseResetCode]
    }
}
