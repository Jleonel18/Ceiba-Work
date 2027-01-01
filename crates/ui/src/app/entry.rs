//! Founding the organization, signing up, the one-time code and signing
//! out (E1-1, E1-2, E1-6, E1-3; D36).

use super::{App, Command, Route, Screen, Ticket};
use crate::gateway::{GatewayError, Mode, NewAccount, NewOrganization, NewWorkspace, ServerInfo};
use crate::screens::entry::{
    EntryField, EntryForm, EntryKind, EntryNotice, compact_code, field_of,
};
use crate::screens::login::LoginForm;

impl App {
    pub(super) fn server_loaded(
        &mut self,
        answer: Result<ServerInfo, GatewayError>,
    ) -> Vec<Command> {
        match answer {
            Ok(info) if info.mode == Mode::Local => {
                self.mode = Some(Mode::Local);
                // Once open it stays open: a late «not open» is out of date.
                if info.open || self.workspace_open {
                    self.workspace_open = true;
                    self.founded = Some(true);
                } else {
                    self.founded = Some(info.founded);
                }
                if self.session.is_none() {
                    // The first launch, or in as the local account.
                    return self.enter();
                }
                // In before the mode was known (its first answer failed):
                // the screens local mode lacks lead elsewhere now.
                let route = self.allowed(self.route.clone());
                if route == self.route {
                    Vec::new()
                } else {
                    self.route = route;
                    self.enter()
                }
            }
            Ok(info) => {
                self.mode = Some(Mode::Server);
                // A founded server does not become new again: a late «no» from
                // an earlier question is out of date.
                match info.founded {
                    false if self.founded == Some(true) => Vec::new(),
                    false => {
                        self.founded = Some(false);
                        self.enter()
                    }
                    true => {
                        self.founded = Some(true);
                        self.starting_load_me()
                    }
                }
            }
            // Without an answer it stays unknown: the login screen says
            // what it can, and going to /setup or pressing «Entrar» asks
            // once more.
            Err(_) => self.starting_load_me(),
        }
    }

    /// Only the first answer goes on to find out about the session: a
    /// later one, asked again from a screen already shown, keeps it.
    fn starting_load_me(&mut self) -> Vec<Command> {
        if matches!(self.screen, Screen::Starting) {
            vec![self.load_me(false)]
        } else {
            Vec::new()
        }
    }

    fn entry_form_mut(&mut self) -> Option<&mut EntryForm> {
        match &mut self.screen {
            Screen::Entry(form) => Some(form),
            _ => None,
        }
    }

    pub(super) fn entry_changed(&mut self, field: EntryField, value: String) -> Vec<Command> {
        if let Some(form) = self.entry_form_mut()
            && !form.is_sending()
        {
            *form.value_mut(field) = value;
            if form.missing == Some(field) {
                form.missing = None;
            }
            if form
                .error
                .as_ref()
                .is_some_and(|(about, _)| *about == field)
            {
                form.error = None;
            }
        }
        Vec::new()
    }

    pub(super) fn entry_submitted(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Some(form) = self.entry_form_mut() else {
            return Vec::new();
        };
        if form.is_sending() || form.done {
            return Vec::new();
        }
        // Only that nothing is missing: the rules live in the domain (D34).
        form.missing = form
            .kind
            .fields()
            .iter()
            .copied()
            .find(|field| form.value(*field).trim().is_empty());
        if form.missing.is_some() {
            return Vec::new();
        }
        form.pending = Some(ticket);
        form.error = None;
        form.notice = None;
        let username = form.username.trim().to_owned();
        let command = match form.kind {
            EntryKind::Setup => Command::Found(
                ticket,
                NewOrganization {
                    organization_name: form.organization_name.trim().to_owned(),
                    username,
                    email: form.email.trim().to_owned(),
                    password: form.password.clone(),
                },
            ),
            EntryKind::Workspace => Command::OpenWorkspace(
                ticket,
                NewWorkspace {
                    username,
                    organization_name: form.organization_name.trim().to_owned(),
                },
            ),
            EntryKind::Register => Command::Register(
                ticket,
                NewAccount {
                    team_code: form.team_code.trim().to_owned(),
                    username,
                    email: form.email.trim().to_owned(),
                    password: form.password.clone(),
                },
            ),
            EntryKind::PasswordReset => Command::CompletePasswordReset {
                ticket,
                code: compact_code(&form.reset_code),
                password: form.password.clone(),
            },
        };
        vec![command]
    }

    /// The answer of `POST /workspace` (E13-1, D63). Open, or already open
    /// from another window: in without signing in, as the local account.
    pub(super) fn workspace_opened(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        let code = {
            let Some(form) = self.entry_form_mut() else {
                return Vec::new();
            };
            if form.pending != Some(ticket) {
                return Vec::new();
            }
            form.pending = None;
            match &answer {
                Ok(()) => None,
                Err(error) => Some(error.code().unwrap_or_default().to_owned()),
            }
        };
        let failure = answer.as_ref().err().map(GatewayError::failure);
        match code.as_deref() {
            None | Some("registration_closed") => {
                self.workspace_open = true;
                self.founded = Some(true);
                self.ask_local_account()
            }
            Some(code) => {
                let Some(form) = self.entry_form_mut() else {
                    return Vec::new();
                };
                match field_of(code) {
                    Some(field) => form.error = Some((field, code.to_owned())),
                    None => {
                        form.notice = failure.map(EntryNotice::Failed);
                    }
                }
                Vec::new()
            }
        }
    }

    /// Asks for the local account (D63). The first-launch form on screen
    /// waits for the answer, so «Empezar» is not sent again meanwhile.
    pub(super) fn ask_local_account(&mut self) -> Vec<Command> {
        let load = self.load_me(false);
        if let Command::LoadMe(asked) = &load
            && let Some(form) = self.entry_form_mut()
        {
            form.pending = Some(*asked);
        }
        vec![load]
    }

    /// The account of `Found` or `Register` was created, or not.
    pub(super) fn account_created(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        let next = self.ticket();
        let device = self.device.clone();
        let Some(form) = self.entry_form_mut() else {
            return Vec::new();
        };
        if form.pending != Some(ticket) {
            return Vec::new();
        }
        match answer {
            Ok(()) => {
                let founded = form.kind == EntryKind::Setup;
                // In with the same data, so the session is open (D36).
                form.pending = Some(next);
                let command = Command::LogIn {
                    ticket: next,
                    username: form.username.trim().to_owned(),
                    password: form.password.clone(),
                    device,
                    reactivates: false,
                };
                if founded {
                    self.founded = Some(true);
                }
                vec![command]
            }
            Err(error) => {
                form.pending = None;
                let code = error.code().unwrap_or_default().to_owned();
                match (code.as_str(), field_of(&code)) {
                    ("registration_closed", _) => form.notice = Some(EntryNotice::AlreadyFounded),
                    ("invalid_team_code", _) => form.notice = Some(EntryNotice::WrongTeamCode),
                    (_, Some(field)) => form.error = Some((field, code.clone())),
                    _ => form.notice = Some(EntryNotice::Failed(error.failure())),
                }
                if code == "registration_closed" {
                    // The answers were for an organization of their own.
                    self.answers = None;
                    // Someone founded it meanwhile: the notice's links lead
                    // to signing in now, without reloading.
                    self.founded = Some(true);
                }
                Vec::new()
            }
        }
    }

    pub(super) fn password_reset(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        let Some(form) = self.entry_form_mut() else {
            return Vec::new();
        };
        if form.pending != Some(ticket) {
            return Vec::new();
        }
        form.pending = None;
        match answer {
            Ok(()) => {
                form.done = true;
                form.password.clear();
                form.reset_code.clear();
            }
            Err(error) => {
                let code = error.code().unwrap_or_default().to_owned();
                match (code.as_str(), field_of(&code)) {
                    ("invalid_reset_code", _) => form.notice = Some(EntryNotice::InvalidResetCode),
                    (_, Some(EntryField::Password)) => {
                        form.error = Some((EntryField::Password, code));
                    }
                    _ => form.notice = Some(EntryNotice::Failed(error.failure())),
                }
            }
        }
        Vec::new()
    }

    /// The answer to «Cerrar sesión». Only a sign-out the server confirmed
    /// (or a session it no longer knows) signs out here: otherwise the
    /// cookie still opens the session, and a shared browser would keep it.
    pub(super) fn signed_out(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        let closed = match &answer {
            Ok(()) => true,
            Err(error) => error.code() == Some("invalid_session"),
        };
        if closed {
            // Whatever a sign-in sent before this sign-out sets now is a
            // session the person left behind (see `logged_in`).
            self.signed_out_at = self.signed_out_at.max(ticket.0);
        }
        let mut commands = if self.closing == Some(ticket) {
            // A session nobody on screen holds: the screen already shows
            // nobody, so only a failure has something to say, unless a
            // newer sign-in has replaced the cookie since.
            self.closing = None;
            self.sign_out_failed = !closed && self.session.is_none();
            if !closed {
                Vec::new()
            } else if self.session.is_some() && self.loading_me.is_none() {
                // A late sign-in replaced the cookie of the session on
                // screen before it was closed: who is left is asked.
                vec![self.load_me(false)]
            } else {
                self.ask_me_again()
            }
        } else if self.signing_out == Some(ticket) {
            self.signing_out = None;
            if closed {
                let mut commands = self.logged_out();
                commands.extend(self.ask_me_again());
                commands
            } else {
                self.sign_out_failed = true;
                Vec::new()
            }
        } else {
            return Vec::new();
        };
        // The sign-in that waited for this answer goes now.
        if self.closing.is_none() && self.signing_out.is_none() {
            commands.extend(self.release_sign_in());
        }
        commands
    }

    /// Sends the held sign-in with a new ticket: it goes after the
    /// sign-out, so it is not one sent before it.
    fn release_sign_in(&mut self) -> Option<Command> {
        let Command::LogIn {
            ticket: old,
            username,
            password,
            device,
            reactivates,
        } = self.held_sign_in.take()?
        else {
            return None;
        };
        let ticket = self.ticket();
        match &mut self.screen {
            Screen::Login(form) if form.pending == Some(old) => form.pending = Some(ticket),
            Screen::Entry(form) if form.pending == Some(old) => form.pending = Some(ticket),
            _ => {}
        }
        Some(Command::LogIn {
            ticket,
            username,
            password,
            device,
            reactivates,
        })
    }

    /// «Cerrar sesión», once: a press while the server answers the first
    /// one would only race it. Without a session on screen it closes the
    /// one a sign-in may have left open (see `close_left_session`).
    pub(super) fn log_out(&mut self) -> Vec<Command> {
        if self.is_local() {
            // Nobody signs in or out in local mode (D63).
            return Vec::new();
        }
        if self.session.is_none() {
            return if self.closing.is_some() {
                Vec::new()
            } else {
                self.close_left_session()
            };
        }
        if self.signing_out.is_some() {
            return Vec::new();
        }
        let ticket = self.ticket();
        self.signing_out = Some(ticket);
        self.sign_out_failed = false;
        vec![Command::LogOut(ticket)]
    }

    /// Closes the session a sign-in set the cookie for when the interface
    /// could not tell whom it opens, or that the person had already signed
    /// out of. If the server does not confirm it, the screen says the
    /// session is still open and «Cerrar sesión» tries again. A newer close
    /// replaces a waiting one: only the cookie at its time counts.
    pub(super) fn close_left_session(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        self.closing = Some(ticket);
        self.sign_out_failed = false;
        vec![Command::LogOut(ticket)]
    }

    /// A question of who is signed in still waiting when a sign-out is
    /// confirmed may have seen the session before it closed: it is asked
    /// again, so the answer that counts comes after the sign-out.
    pub(super) fn ask_me_again(&mut self) -> Vec<Command> {
        match self.loading_me {
            Some((_, after_sign_in)) => vec![self.load_me(after_sign_in)],
            None => Vec::new(),
        }
    }

    /// A question of who is signed in asked before the attempt that found
    /// the session gone would bring it back.
    pub(super) fn forget_me_asked_before(&mut self, ticket: Ticket) {
        if self.loading_me.is_some_and(|(asked, _)| asked.0 < ticket.0) {
            self.loading_me = None;
        }
    }

    pub(super) fn logged_out(&mut self) -> Vec<Command> {
        self.session = None;
        self.close_organization_windows();
        self.signing_out = None;
        self.last_opened = None;
        self.opening = None;
        self.route = Route::Login;
        self.screen = Screen::Login(LoginForm::default());
        Vec::new()
    }
}
