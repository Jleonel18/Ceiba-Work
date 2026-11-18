//! The whole interface as one state machine.

use crate::gateway::{
    GatewayError, Me, MyOrganization, NewProject, OpenedProject, OrganizationId, ProjectId,
    ProjectSummary,
};
use crate::language::Language;
use crate::screens::create::{CreateDialog, CreateNotice, KeyError, NameError, suggest_key};
use crate::screens::join::{JoinDialog, JoinNotice};
use crate::screens::login::{LoginField, LoginForm, LoginNotice};
use crate::screens::project::ProjectView;
use crate::screens::projects::{Dialog, ListStatus, ProjectList, RoleFilter};

/// Where the person asked to go: what the address bar says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Login,
    Projects,
    Project(ProjectId),
}

/// The person the session belongs to, in the organization they work in.
/// There is one organization per server for now (PRODUCT.md, E18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub username: String,
    pub organization: MyOrganization,
}

/// What is on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// Finding out whether this browser has a session.
    Starting,
    Login(LoginForm),
    Projects(ProjectList),
    Project(ProjectView),
    /// Signed in, but expelled from the only organization (E1-7, D32).
    NotInOrganization {
        organization: String,
    },
}

/// Names one attempt of a call. The calls run at the same time and their
/// answers may arrive in any order, so an answer only counts while its
/// attempt is still the one the screen waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

/// Something the person did, or the answer to a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Go somewhere: a link, the back button, an address typed by hand.
    Navigate(Route),

    /// The language selector (E13-5).
    LanguageChosen(Language),

    // Sign in (E1-3).
    UsernameChanged(String),
    PasswordChanged(String),
    LogInPressed,

    // My projects (E2-2).
    FilterChosen(RoleFilter),
    RetryPressed,
    OpenPressed(ProjectId),
    BackToLastOpenedPressed,

    // Join with a code (E3-5).
    JoinPressed,
    JoinCodeChanged(String),
    JoinSubmitted,

    // Create a project (E2-1).
    CreatePressed,
    CreateNameChanged(String),
    CreateKeyChanged(String),
    CreateSubmitted,

    /// Cancel, the close button or Escape on a dialog.
    DialogClosed,

    // Answers.
    LoggedIn(Ticket, Result<(), GatewayError>),
    MeLoaded(Result<Me, GatewayError>),
    LastOpenedLoaded(Option<ProjectId>),
    ProjectsLoaded(Ticket, Result<Vec<ProjectSummary>, GatewayError>),
    ProjectOpened(Ticket, Result<OpenedProject, GatewayError>),
    Joined(Ticket, Result<OpenedProject, GatewayError>),
    Created(Ticket, Result<ProjectId, GatewayError>),
}

impl Msg {
    /// A step the person takes from one page to another, which the address
    /// bar keeps as a new entry of the history. Everything else, such as a
    /// redirection or the answer to a call, only corrects the address.
    pub fn is_step(&self) -> bool {
        matches!(
            self,
            Self::Navigate(_)
                | Self::OpenPressed(_)
                | Self::BackToLastOpenedPressed
                | Self::Created(_, Ok(_))
        )
    }
}

/// Something to carry out outside the state: a call or the browser storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    LogIn {
        ticket: Ticket,
        username: String,
        password: String,
    },
    LoadMe,
    LoadLastOpened {
        username: String,
        organization: OrganizationId,
    },
    RememberLastOpened {
        username: String,
        organization: OrganizationId,
        project: ProjectId,
    },
    RememberLanguage(Language),
    ListProjects(Ticket, OrganizationId),
    OpenProject(Ticket, OrganizationId, ProjectId),
    CreateProject(Ticket, OrganizationId, NewProject),
    JoinProject(Ticket, OrganizationId, String),
}

/// The state of the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    host: String,
    language: Language,
    route: Route,
    session: Option<Session>,
    screen: Screen,
    last_opened: Option<ProjectId>,
    /// The attempt to open the project on screen, while it loads.
    opening: Option<Ticket>,
    next_ticket: u64,
    /// The last ticket given before the current session began: an answer
    /// to an older attempt belongs to a session that is gone.
    session_began: u64,
}

impl App {
    /// Starts the interface at `route`, served from `host` (the name of the
    /// server the login screen shows, D32), in `language` (D35).
    pub fn start(
        host: impl Into<String>,
        route: Route,
        language: Language,
    ) -> (Self, Vec<Command>) {
        let app = Self {
            host: host.into(),
            language,
            route,
            session: None,
            screen: Screen::Starting,
            last_opened: None,
            opening: None,
            next_ticket: 0,
            session_began: 0,
        };
        (app, vec![Command::LoadMe])
    }

    /// The name of the server, from the address the page is served from.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The language the interface is in.
    pub fn language(&self) -> Language {
        self.language
    }

    pub fn route(&self) -> &Route {
        &self.route
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// The open dialog of «Mis proyectos», if any.
    pub fn join_dialog(&self) -> Option<&JoinDialog> {
        match &self.screen {
            Screen::Projects(list) => list.join_dialog(),
            _ => None,
        }
    }

    pub fn create_dialog(&self) -> Option<&CreateDialog> {
        match &self.screen {
            Screen::Projects(list) => list.create_dialog(),
            _ => None,
        }
    }

    fn ticket(&mut self) -> Ticket {
        self.next_ticket += 1;
        Ticket(self.next_ticket)
    }

    /// Applies a message and answers the commands to carry out.
    pub fn update(&mut self, msg: Msg) -> Vec<Command> {
        match msg {
            Msg::Navigate(route) => {
                self.route = route;
                self.enter()
            }
            // Only the words change: the screen and what it holds stay,
            // and nothing is asked of the server (D35).
            Msg::LanguageChosen(language) if language == self.language => Vec::new(),
            Msg::LanguageChosen(language) => {
                self.language = language;
                vec![Command::RememberLanguage(language)]
            }
            Msg::UsernameChanged(username) => {
                if let Screen::Login(form) = &mut self.screen {
                    form.username = username;
                    if form.missing == Some(LoginField::Username) {
                        form.missing = None;
                    }
                }
                Vec::new()
            }
            Msg::PasswordChanged(password) => {
                if let Screen::Login(form) = &mut self.screen {
                    form.password = password;
                    if form.missing == Some(LoginField::Password) {
                        form.missing = None;
                    }
                }
                Vec::new()
            }
            Msg::LogInPressed => self.log_in(),
            Msg::LoggedIn(ticket, answer) => self.logged_in(ticket, answer),
            Msg::MeLoaded(answer) => self.me_loaded(answer),
            Msg::LastOpenedLoaded(project) => {
                if let Screen::Projects(list) = &mut self.screen {
                    list.last_opened.clone_from(&project);
                }
                self.last_opened = project;
                Vec::new()
            }
            Msg::ProjectsLoaded(ticket, answer) => self.projects_loaded(ticket, answer),
            Msg::FilterChosen(filter) => {
                if let Screen::Projects(list) = &mut self.screen {
                    list.filter = filter;
                }
                Vec::new()
            }
            Msg::RetryPressed => self.retry(),
            Msg::OpenPressed(project) => self.update(Msg::Navigate(Route::Project(project))),
            Msg::BackToLastOpenedPressed => {
                let last = match &self.screen {
                    Screen::Projects(list) => list.last_opened().map(|project| project.id.clone()),
                    _ => None,
                };
                match last {
                    Some(project) => self.update(Msg::Navigate(Route::Project(project))),
                    None => Vec::new(),
                }
            }
            Msg::ProjectOpened(ticket, answer) => self.project_opened(ticket, answer),
            Msg::JoinPressed => {
                self.open_dialog(Dialog::Join(JoinDialog::default()));
                Vec::new()
            }
            Msg::JoinCodeChanged(code) => {
                if let Some(dialog) = self.join_dialog_mut() {
                    if !code.trim().is_empty() {
                        dialog.missing = false;
                    }
                    dialog.code = code;
                }
                Vec::new()
            }
            Msg::JoinSubmitted => self.join(),
            Msg::Joined(ticket, answer) => self.joined(ticket, answer),
            Msg::CreatePressed => {
                self.open_dialog(Dialog::Create(CreateDialog::default()));
                Vec::new()
            }
            Msg::CreateNameChanged(name) => {
                if let Some(dialog) = self.create_dialog_mut() {
                    if !dialog.key_touched {
                        let suggested = suggest_key(&name);
                        // A new key answers an error about the old one.
                        if suggested != dialog.key {
                            dialog.key_error = None;
                        }
                        dialog.key = suggested;
                    }
                    dialog.name = name;
                    dialog.name_error = None;
                }
                Vec::new()
            }
            Msg::CreateKeyChanged(key) => {
                if let Some(dialog) = self.create_dialog_mut() {
                    dialog.key = key.to_uppercase();
                    dialog.key_touched = true;
                    dialog.key_error = None;
                }
                Vec::new()
            }
            Msg::CreateSubmitted => self.create(),
            Msg::Created(ticket, answer) => self.created(ticket, answer),
            Msg::DialogClosed => {
                if let Screen::Projects(list) = &mut self.screen {
                    // A request on its way keeps its dialog: its answer
                    // belongs there.
                    let sending = match &list.dialog {
                        Some(Dialog::Join(dialog)) => dialog.is_sending(),
                        Some(Dialog::Create(dialog)) => dialog.is_sending(),
                        None => false,
                    };
                    if !sending {
                        list.dialog = None;
                    }
                }
                Vec::new()
            }
        }
    }

    /// Shows the screen of the current route, as far as the session allows.
    fn enter(&mut self) -> Vec<Command> {
        self.opening = None;
        let Some(session) = &self.session else {
            match self.screen {
                // Still finding out whether there is a session: the answer
                // decides where to go.
                Screen::Starting => {}
                // Expelled: moving around changes nothing, and still opens
                // no project.
                Screen::NotInOrganization { .. } => {}
                Screen::Login(_) => {}
                Screen::Projects(_) | Screen::Project(_) => {
                    self.screen = Screen::Login(LoginForm::default());
                }
            }
            return Vec::new();
        };
        let organization = session.organization.id.clone();
        match self.route.clone() {
            Route::Login => {
                // Signed in already: the login screen leads to the projects.
                self.route = Route::Projects;
                self.enter()
            }
            Route::Projects => {
                let ticket = self.ticket();
                self.screen = Screen::Projects(ProjectList {
                    last_opened: self.last_opened.clone(),
                    loading: Some(ticket),
                    ..ProjectList::default()
                });
                vec![Command::ListProjects(ticket, organization)]
            }
            Route::Project(project) => {
                let ticket = self.ticket();
                self.opening = Some(ticket);
                self.screen = Screen::Project(ProjectView::Loading(project.clone()));
                vec![Command::OpenProject(ticket, organization, project)]
            }
        }
    }

    fn log_in(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Screen::Login(form) = &mut self.screen else {
            return Vec::new();
        };
        if form.is_sending() {
            return Vec::new();
        }
        form.missing = if form.username.trim().is_empty() {
            Some(LoginField::Username)
        } else if form.password.is_empty() {
            Some(LoginField::Password)
        } else {
            None
        };
        if form.missing.is_some() {
            return Vec::new();
        }
        form.pending = Some(ticket);
        form.notice = None;
        vec![Command::LogIn {
            ticket,
            username: form.username.trim().to_owned(),
            password: form.password.clone(),
        }]
    }

    fn logged_in(&mut self, ticket: Ticket, answer: Result<(), GatewayError>) -> Vec<Command> {
        let Screen::Login(form) = &mut self.screen else {
            return Vec::new();
        };
        if form.pending != Some(ticket) {
            return Vec::new();
        }
        match answer {
            Ok(()) => {
                if self.route == Route::Login {
                    self.route = Route::Projects;
                }
                // The form keeps waiting until the session is known.
                vec![Command::LoadMe]
            }
            Err(error) => {
                form.pending = None;
                form.notice = Some(match error.code() {
                    // One notice for every refusal, so it never tells which
                    // it was (D32).
                    Some("invalid_credentials" | "too_many_attempts" | "too_many_requests") => {
                        form.password.clear();
                        LoginNotice::Generic
                    }
                    Some("server_busy") => LoginNotice::ServerBusy,
                    _ => LoginNotice::Unexpected,
                });
                Vec::new()
            }
        }
    }

    fn me_loaded(&mut self, answer: Result<Me, GatewayError>) -> Vec<Command> {
        let me = match answer {
            Ok(me) => me,
            Err(error) => {
                let notice = match error.code() {
                    Some("invalid_session") => None,
                    _ => Some(LoginNotice::Unexpected),
                };
                self.session = None;
                self.screen = Screen::Login(LoginForm {
                    notice,
                    ..LoginForm::default()
                });
                return Vec::new();
            }
        };
        // One organization per server for now (E18): the first one the
        // person can work in.
        let Some(organization) = me
            .organizations
            .iter()
            .find(|organization| !organization.expelled)
            .cloned()
        else {
            self.session = None;
            self.screen = match me.organizations.first() {
                Some(organization) => Screen::NotInOrganization {
                    organization: organization.name.clone(),
                },
                None => Screen::Login(LoginForm {
                    notice: Some(LoginNotice::Unexpected),
                    ..LoginForm::default()
                }),
            };
            return Vec::new();
        };
        let load_last = Command::LoadLastOpened {
            username: me.username.clone(),
            organization: organization.id.clone(),
        };
        self.session_began = self.next_ticket;
        self.session = Some(Session {
            username: me.username,
            organization,
        });
        let mut commands = vec![load_last];
        commands.extend(self.enter());
        commands
    }

    /// The session ended while in use (`invalid_session`): back to the
    /// login screen, saying why.
    /// Only an attempt of the current session can end it: a late answer
    /// from one before a new sign-in leaves the new session alone.
    fn ended(&mut self, ticket: Ticket, error: &GatewayError) -> bool {
        if self.session.is_none()
            || ticket.0 <= self.session_began
            || error.code() != Some("invalid_session")
        {
            return false;
        }
        self.session = None;
        self.last_opened = None;
        self.opening = None;
        self.route = Route::Login;
        self.screen = Screen::Login(LoginForm {
            notice: Some(LoginNotice::SessionEnded),
            ..LoginForm::default()
        });
        true
    }

    fn projects_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<ProjectSummary>, GatewayError>,
    ) -> Vec<Command> {
        // An older load, replaced by a newer one, changes nothing.
        let current =
            matches!(&self.screen, Screen::Projects(list) if list.loading == Some(ticket));
        if !current {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        if let Screen::Projects(list) = &mut self.screen {
            list.loading = None;
            list.status = match answer {
                Ok(mut projects) => {
                    projects.sort_by(|a, b| a.key.cmp(&b.key));
                    ListStatus::Loaded(projects)
                }
                Err(_) => ListStatus::Failed,
            };
        }
        Vec::new()
    }

    /// Loads the list again, replacing any load on its way.
    fn reload_list(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        match &mut self.screen {
            Screen::Projects(list) => {
                list.loading = Some(ticket);
                vec![Command::ListProjects(ticket, organization)]
            }
            _ => Vec::new(),
        }
    }

    fn retry(&mut self) -> Vec<Command> {
        if let Screen::Projects(list) = &mut self.screen
            && list.status == ListStatus::Failed
        {
            list.status = ListStatus::Loading;
            return self.reload_list();
        }
        if let Screen::Project(ProjectView::Failed(project)) = &self.screen {
            let project = project.clone();
            return self.update(Msg::Navigate(Route::Project(project)));
        }
        Vec::new()
    }

    fn project_opened(
        &mut self,
        ticket: Ticket,
        answer: Result<OpenedProject, GatewayError>,
    ) -> Vec<Command> {
        // An earlier attempt, even for the same project, changes nothing.
        if self.opening != Some(ticket) {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Screen::Project(ProjectView::Loading(project)) = &self.screen else {
            return Vec::new();
        };
        let project = project.clone();
        self.opening = None;
        match answer {
            Ok(opened) => {
                self.screen = Screen::Project(ProjectView::Loaded(opened));
                self.last_opened = Some(project.clone());
                match &self.session {
                    Some(session) => vec![Command::RememberLastOpened {
                        username: session.username.clone(),
                        organization: session.organization.id.clone(),
                        project,
                    }],
                    None => Vec::new(),
                }
            }
            Err(error) => {
                self.screen = Screen::Project(match error.code() {
                    Some("project_not_found") => ProjectView::NotFound,
                    _ => ProjectView::Failed(project),
                });
                Vec::new()
            }
        }
    }

    fn open_dialog(&mut self, dialog: Dialog) {
        if let Screen::Projects(list) = &mut self.screen
            && list.dialog.is_none()
        {
            list.dialog = Some(dialog);
        }
    }

    fn join_dialog_mut(&mut self) -> Option<&mut JoinDialog> {
        match &mut self.screen {
            Screen::Projects(ProjectList {
                dialog: Some(Dialog::Join(dialog)),
                ..
            }) => Some(dialog),
            _ => None,
        }
    }

    fn create_dialog_mut(&mut self) -> Option<&mut CreateDialog> {
        match &mut self.screen {
            Screen::Projects(ProjectList {
                dialog: Some(Dialog::Create(dialog)),
                ..
            }) => Some(dialog),
            _ => None,
        }
    }

    fn organization(&self) -> Option<OrganizationId> {
        self.session
            .as_ref()
            .map(|session| session.organization.id.clone())
    }

    fn join(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(dialog) = self.join_dialog_mut() else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        if dialog.code.trim().is_empty() {
            dialog.missing = true;
            return Vec::new();
        }
        dialog.pending = Some(ticket);
        dialog.notice = None;
        // As written: the server accepts lower case and no dashes (D33).
        vec![Command::JoinProject(
            ticket,
            organization,
            dialog.code.trim().to_owned(),
        )]
    }

    fn joined(
        &mut self,
        ticket: Ticket,
        answer: Result<OpenedProject, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // Only the dialog that sent this attempt hears its answer; another
        // one opened since keeps what the person wrote there.
        let own = self
            .join_dialog_mut()
            .filter(|dialog| dialog.pending == Some(ticket));
        match answer {
            Ok(_) => {
                if own.is_some()
                    && let Screen::Projects(list) = &mut self.screen
                {
                    list.dialog = None;
                }
                // Joined either way: the list shows it.
                self.reload_list()
            }
            Err(error) => {
                let Some(dialog) = own else {
                    return Vec::new();
                };
                dialog.pending = None;
                let notice = match error.code() {
                    Some("invalid_project_code") => JoinNotice::WrongCode,
                    Some("already_project_member") => JoinNotice::AlreadyMember,
                    Some("removed_from_project") => JoinNotice::Removed,
                    _ => JoinNotice::Unexpected,
                };
                dialog.notice = Some(notice);
                // A retry after an answer that got lost: the person is in,
                // so the list must show it.
                if notice == JoinNotice::AlreadyMember {
                    return self.reload_list();
                }
                Vec::new()
            }
        }
    }

    fn create(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some(dialog) = self.create_dialog_mut() else {
            return Vec::new();
        };
        if dialog.is_sending() {
            return Vec::new();
        }
        dialog.name_error = dialog.name.trim().is_empty().then_some(NameError::Missing);
        dialog.key_error = dialog.key.trim().is_empty().then_some(KeyError::Missing);
        if dialog.name_error.is_some() || dialog.key_error.is_some() {
            return Vec::new();
        }
        dialog.pending = Some(ticket);
        dialog.notice = None;
        vec![Command::CreateProject(
            ticket,
            organization,
            NewProject {
                name: dialog.name.clone(),
                key: dialog.key.clone(),
                template: dialog.template,
            },
        )]
    }

    fn created(&mut self, ticket: Ticket, answer: Result<ProjectId, GatewayError>) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let own = self
            .create_dialog_mut()
            .filter(|dialog| dialog.pending == Some(ticket));
        let Some(dialog) = own else {
            // The person moved on meanwhile: the new project only appears
            // in the list, without taking them away from where they went.
            return match answer {
                Ok(_) if matches!(self.screen, Screen::Projects(_)) => self.reload_list(),
                _ => Vec::new(),
            };
        };
        match answer {
            // Straight into the new project (D32).
            Ok(project) => self.update(Msg::Navigate(Route::Project(project))),
            Err(error) => {
                dialog.pending = None;
                match error.code() {
                    Some("project_name_missing") => dialog.name_error = Some(NameError::Missing),
                    Some("project_name_too_long") => {
                        dialog.name_error = Some(NameError::TooLong);
                    }
                    Some("project_key_too_short") => dialog.key_error = Some(KeyError::TooShort),
                    Some("project_key_too_long") => dialog.key_error = Some(KeyError::TooLong),
                    Some("project_key_invalid_character") => {
                        dialog.key_error = Some(KeyError::InvalidCharacter);
                    }
                    Some("project_key_starts_with_digit") => {
                        dialog.key_error = Some(KeyError::StartsWithDigit);
                    }
                    Some("project_key_taken") => {
                        dialog.key_error = Some(KeyError::Taken(dialog.key.trim().to_owned()));
                    }
                    _ => dialog.notice = Some(CreateNotice::Unexpected),
                }
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! The answers that arrive late or out of order. The scenarios run every
    //! command to its end before the next step; these cases need two calls
    //! on their way at once.

    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::gateway::ProjectRole;

    fn organization() -> MyOrganization {
        MyOrganization {
            id: OrganizationId("org".to_owned()),
            name: "Taller Norte".to_owned(),
            expelled: false,
        }
    }

    fn project(id: &str, key: &str) -> ProjectSummary {
        ProjectSummary {
            id: ProjectId(id.to_owned()),
            key: key.to_owned(),
            name: key.to_owned(),
            role: ProjectRole::Member,
        }
    }

    fn opened(id: &str) -> OpenedProject {
        OpenedProject {
            id: ProjectId(id.to_owned()),
            key: id.to_uppercase(),
            name: id.to_owned(),
            role: ProjectRole::Member,
        }
    }

    /// Signed in at `route`; answers the commands that leaves pending.
    fn signed_in(route: Route) -> (App, Vec<Command>) {
        let (mut app, _) = App::start("ceiba.test", route, Language::Spanish);
        let commands = app.update(Msg::MeLoaded(Ok(Me {
            username: "lucia.m".to_owned(),
            organizations: vec![organization()],
        })));
        (app, commands)
    }

    fn list_ticket(commands: &[Command]) -> Ticket {
        commands
            .iter()
            .find_map(|command| match command {
                Command::ListProjects(ticket, _) => Some(*ticket),
                _ => None,
            })
            .expect("no list was asked for")
    }

    fn list(app: &App) -> &ProjectList {
        match app.screen() {
            Screen::Projects(list) => list,
            other => panic!("not on the list: {other:?}"),
        }
    }

    #[test]
    fn an_older_load_of_the_list_does_not_replace_a_newer_one() {
        let (mut app, commands) = signed_in(Route::Projects);
        let first = list_ticket(&commands);
        app.update(Msg::JoinPressed);
        app.update(Msg::JoinCodeChanged("H4NP-7WQC-3MXE".to_owned()));
        let join = app.update(Msg::JoinSubmitted);
        let Command::JoinProject(ticket, ..) = join[0] else {
            panic!("no join")
        };
        let reload = app.update(Msg::Joined(ticket, Ok(opened("cei"))));
        let second = list_ticket(&reload);
        app.update(Msg::ProjectsLoaded(second, Ok(vec![project("cei", "CEI")])));
        // The first load answers last, without the joined project.
        app.update(Msg::ProjectsLoaded(first, Ok(vec![])));
        assert_eq!(list(&app).visible().len(), 1);
    }

    #[test]
    fn an_earlier_attempt_to_open_the_same_project_does_not_count() {
        let (mut app, _) = signed_in(Route::Projects);
        let first = app.update(Msg::OpenPressed(ProjectId("a".to_owned())));
        let Command::OpenProject(first, ..) = first[0] else {
            panic!("no open")
        };
        app.update(Msg::Navigate(Route::Projects));
        let second = app.update(Msg::OpenPressed(ProjectId("a".to_owned())));
        let Command::OpenProject(second, ..) = second[0] else {
            panic!("no open")
        };
        app.update(Msg::ProjectOpened(
            first,
            Err(GatewayError::Code("internal".to_owned())),
        ));
        app.update(Msg::ProjectOpened(second, Ok(opened("a"))));
        assert_eq!(
            app.screen(),
            &Screen::Project(ProjectView::Loaded(opened("a")))
        );
    }

    #[test]
    fn a_late_join_leaves_a_newer_create_dialog_alone() {
        let (mut app, _) = signed_in(Route::Projects);
        app.update(Msg::JoinPressed);
        app.update(Msg::JoinCodeChanged("H4NP-7WQC-3MXE".to_owned()));
        let join = app.update(Msg::JoinSubmitted);
        let Command::JoinProject(ticket, ..) = join[0] else {
            panic!("no join")
        };
        // The person leaves and comes back while the code is on its way.
        app.update(Msg::Navigate(Route::Projects));
        app.update(Msg::CreatePressed);
        app.update(Msg::CreateNameChanged("Portal".to_owned()));
        app.update(Msg::Joined(
            ticket,
            Err(GatewayError::Code("invalid_project_code".to_owned())),
        ));
        let dialog = app.create_dialog().expect("the create dialog closed");
        assert_eq!(dialog.name(), "Portal");
        app.update(Msg::Joined(ticket, Ok(opened("cei"))));
        assert!(app.create_dialog().is_some());
    }

    #[test]
    fn a_late_creation_does_not_take_the_person_away() {
        let (mut app, _) = signed_in(Route::Projects);
        app.update(Msg::CreatePressed);
        app.update(Msg::CreateNameChanged("Portal".to_owned()));
        let create = app.update(Msg::CreateSubmitted);
        let Command::CreateProject(ticket, ..) = create[0] else {
            panic!("no creation")
        };
        app.update(Msg::Navigate(Route::Project(ProjectId("b".to_owned()))));
        app.update(Msg::Created(ticket, Ok(ProjectId("new".to_owned()))));
        assert_eq!(app.route(), &Route::Project(ProjectId("b".to_owned())));
    }

    #[test]
    fn already_a_member_reloads_the_list() {
        let (mut app, _) = signed_in(Route::Projects);
        app.update(Msg::JoinPressed);
        app.update(Msg::JoinCodeChanged("H4NP-7WQC-3MXE".to_owned()));
        let join = app.update(Msg::JoinSubmitted);
        let Command::JoinProject(ticket, ..) = join[0] else {
            panic!("no join")
        };
        let reload = app.update(Msg::Joined(
            ticket,
            Err(GatewayError::Code("already_project_member".to_owned())),
        ));
        list_ticket(&reload);
        assert_eq!(
            app.join_dialog().and_then(JoinDialog::notice),
            Some(JoinNotice::AlreadyMember)
        );
    }

    #[test]
    fn moving_around_keeps_the_notice_of_an_expulsion() {
        let (mut app, _) = App::start("ceiba.test", Route::Projects, Language::Spanish);
        app.update(Msg::MeLoaded(Ok(Me {
            username: "lucia.m".to_owned(),
            organizations: vec![MyOrganization {
                expelled: true,
                ..organization()
            }],
        })));
        let commands = app.update(Msg::Navigate(Route::Projects));
        assert!(commands.is_empty());
        assert!(matches!(app.screen(), Screen::NotInOrganization { .. }));
    }

    #[test]
    fn a_late_answer_from_an_old_session_does_not_end_the_new_one() {
        let (mut app, _) = signed_in(Route::Projects);
        app.update(Msg::JoinPressed);
        app.update(Msg::JoinCodeChanged("H4NP-7WQC-3MXE".to_owned()));
        let join = app.update(Msg::JoinSubmitted);
        let Command::JoinProject(old, ..) = join[0] else {
            panic!("no join")
        };
        // Another call finds the session ended, and the person signs in
        // again.
        let list = app.update(Msg::Navigate(Route::Projects));
        let ticket = list_ticket(&list);
        app.update(Msg::ProjectsLoaded(
            ticket,
            Err(GatewayError::Code("invalid_session".to_owned())),
        ));
        assert!(app.session().is_none());
        app.update(Msg::MeLoaded(Ok(Me {
            username: "lucia.m".to_owned(),
            organizations: vec![organization()],
        })));
        // The join of the old session answers now.
        app.update(Msg::Joined(
            old,
            Err(GatewayError::Code("invalid_session".to_owned())),
        ));
        assert!(app.session().is_some(), "the new session was ended");
    }

    #[test]
    fn a_new_suggestion_clears_the_error_of_the_old_key() {
        let (mut app, _) = signed_in(Route::Projects);
        app.update(Msg::CreatePressed);
        app.update(Msg::CreateNameChanged("Portal".to_owned()));
        let create = app.update(Msg::CreateSubmitted);
        let Command::CreateProject(ticket, ..) = create[0] else {
            panic!("no creation")
        };
        app.update(Msg::Created(
            ticket,
            Err(GatewayError::Code("project_key_taken".to_owned())),
        ));
        app.update(Msg::CreateNameChanged("Portal ".to_owned()));
        assert!(app.create_dialog().unwrap().key_error().is_some());
        app.update(Msg::CreateNameChanged("Clientes".to_owned()));
        assert_eq!(app.create_dialog().unwrap().key(), "CLI");
        assert_eq!(app.create_dialog().unwrap().key_error(), None);
    }
}
