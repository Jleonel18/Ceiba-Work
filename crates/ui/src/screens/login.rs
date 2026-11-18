//! Sign in (E1-3), as approved in `docs/mockups/login.html` (D32).

use crate::app::Ticket;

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
    /// The session ended while the interface was in use.
    SessionEnded,
    /// No answer, or an answer the interface did not expect.
    Unexpected,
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

    pub fn links(&self) -> [LoginLink; 2] {
        [LoginLink::Register, LoginLink::UseResetCode]
    }
}
