//! The whole interface as one state machine.

use crate::gateway::{
    GatewayError, Me, MyOrganization, NewProject, OpenedProject, OrganizationId, ProjectId,
    ProjectSummary,
};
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

/// Something the person did, or the answer to a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Go somewhere: a link, the back button, an address typed by hand.
    Navigate(Route),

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
    LoggedIn(Result<(), GatewayError>),
    MeLoaded(Result<Me, GatewayError>),
    LastOpenedLoaded(Option<ProjectId>),
    ProjectsLoaded(Result<Vec<ProjectSummary>, GatewayError>),
    ProjectOpened(ProjectId, Result<OpenedProject, GatewayError>),
    Joined(Result<OpenedProject, GatewayError>),
    Created(Result<ProjectId, GatewayError>),
}

/// Something to carry out outside the state: a call or the browser storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    LogIn {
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
    ListProjects(OrganizationId),
    OpenProject(OrganizationId, ProjectId),
    CreateProject(OrganizationId, NewProject),
    JoinProject(OrganizationId, String),
}

/// The state of the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    host: String,
    route: Route,
    session: Option<Session>,
    screen: Screen,
    last_opened: Option<ProjectId>,
}

impl App {
    /// Starts the interface at `route`, served from `host` (the name of the
    /// server the login screen shows, D32).
    pub fn start(host: impl Into<String>, route: Route) -> (Self, Vec<Command>) {
        let app = Self {
            host: host.into(),
            route,
            session: None,
            screen: Screen::Starting,
            last_opened: None,
        };
        (app, vec![Command::LoadMe])
    }

    /// The name of the server, from the address the page is served from.
    pub fn host(&self) -> &str {
        &self.host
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

    /// Applies a message and answers the commands to carry out.
    pub fn update(&mut self, msg: Msg) -> Vec<Command> {
        match msg {
            Msg::Navigate(route) => {
                self.route = route;
                self.enter()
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
            Msg::LoggedIn(answer) => self.logged_in(answer),
            Msg::MeLoaded(answer) => self.me_loaded(answer),
            Msg::LastOpenedLoaded(project) => {
                if let Screen::Projects(list) = &mut self.screen {
                    list.last_opened.clone_from(&project);
                }
                self.last_opened = project;
                Vec::new()
            }
            Msg::ProjectsLoaded(answer) => self.projects_loaded(answer),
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
            Msg::ProjectOpened(project, answer) => self.project_opened(project, answer),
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
            Msg::Joined(answer) => self.joined(answer),
            Msg::CreatePressed => {
                self.open_dialog(Dialog::Create(CreateDialog::default()));
                Vec::new()
            }
            Msg::CreateNameChanged(name) => {
                if let Some(dialog) = self.create_dialog_mut() {
                    if !dialog.key_touched {
                        dialog.key = suggest_key(&name);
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
            Msg::Created(answer) => self.created(answer),
            Msg::DialogClosed => {
                if let Screen::Projects(list) = &mut self.screen {
                    // A request on its way keeps its dialog: its answer
                    // belongs there.
                    let sending = match &list.dialog {
                        Some(Dialog::Join(dialog)) => dialog.sending,
                        Some(Dialog::Create(dialog)) => dialog.sending,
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
        let Some(session) = &self.session else {
            // Still finding out whether there is a session: the answer
            // decides where to go.
            if self.screen == Screen::Starting {
                return Vec::new();
            }
            if !matches!(self.screen, Screen::Login(_)) {
                self.screen = Screen::Login(LoginForm::default());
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
                self.screen = Screen::Projects(ProjectList {
                    last_opened: self.last_opened.clone(),
                    ..ProjectList::default()
                });
                vec![Command::ListProjects(organization)]
            }
            Route::Project(project) => {
                self.screen = Screen::Project(ProjectView::Loading(project.clone()));
                vec![Command::OpenProject(organization, project)]
            }
        }
    }

    fn log_in(&mut self) -> Vec<Command> {
        let Screen::Login(form) = &mut self.screen else {
            return Vec::new();
        };
        if form.sending {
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
        form.sending = true;
        form.notice = None;
        vec![Command::LogIn {
            username: form.username.trim().to_owned(),
            password: form.password.clone(),
        }]
    }

    fn logged_in(&mut self, answer: Result<(), GatewayError>) -> Vec<Command> {
        let Screen::Login(form) = &mut self.screen else {
            return Vec::new();
        };
        match answer {
            Ok(()) => {
                if self.route == Route::Login {
                    self.route = Route::Projects;
                }
                // The form keeps waiting until the session is known.
                vec![Command::LoadMe]
            }
            Err(error) => {
                form.sending = false;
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
    fn ended(&mut self, error: &GatewayError) -> bool {
        if self.session.is_none() || error.code() != Some("invalid_session") {
            return false;
        }
        self.session = None;
        self.last_opened = None;
        self.route = Route::Login;
        self.screen = Screen::Login(LoginForm {
            notice: Some(LoginNotice::SessionEnded),
            ..LoginForm::default()
        });
        true
    }

    fn projects_loaded(
        &mut self,
        answer: Result<Vec<ProjectSummary>, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(error)
        {
            return Vec::new();
        }
        if let Screen::Projects(list) = &mut self.screen {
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

    fn retry(&mut self) -> Vec<Command> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        let organization = session.organization.id.clone();
        match &mut self.screen {
            Screen::Projects(list) if list.status == ListStatus::Failed => {
                list.status = ListStatus::Loading;
                vec![Command::ListProjects(organization)]
            }
            Screen::Project(ProjectView::Failed(project)) => {
                let project = project.clone();
                self.screen = Screen::Project(ProjectView::Loading(project.clone()));
                vec![Command::OpenProject(organization, project)]
            }
            _ => Vec::new(),
        }
    }

    fn project_opened(
        &mut self,
        project: ProjectId,
        answer: Result<OpenedProject, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(error)
        {
            return Vec::new();
        }
        if self.screen != Screen::Project(ProjectView::Loading(project.clone())) {
            return Vec::new();
        }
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
        let Some(dialog) = self.join_dialog_mut() else {
            return Vec::new();
        };
        if dialog.sending {
            return Vec::new();
        }
        if dialog.code.trim().is_empty() {
            dialog.missing = true;
            return Vec::new();
        }
        dialog.sending = true;
        dialog.notice = None;
        // As written: the server accepts lower case and no dashes (D33).
        vec![Command::JoinProject(
            organization,
            dialog.code.trim().to_owned(),
        )]
    }

    fn joined(&mut self, answer: Result<OpenedProject, GatewayError>) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(error)
        {
            return Vec::new();
        }
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        match answer {
            Ok(_) => {
                if let Screen::Projects(list) = &mut self.screen {
                    list.dialog = None;
                    list.status = ListStatus::Loading;
                }
                vec![Command::ListProjects(organization)]
            }
            Err(error) => {
                if let Some(dialog) = self.join_dialog_mut() {
                    dialog.sending = false;
                    dialog.notice = Some(match error.code() {
                        Some("invalid_project_code") => JoinNotice::WrongCode,
                        Some("already_project_member") => JoinNotice::AlreadyMember,
                        Some("removed_from_project") => JoinNotice::Removed,
                        _ => JoinNotice::Unexpected,
                    });
                }
                Vec::new()
            }
        }
    }

    fn create(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let Some(dialog) = self.create_dialog_mut() else {
            return Vec::new();
        };
        if dialog.sending {
            return Vec::new();
        }
        dialog.name_error = dialog.name.trim().is_empty().then_some(NameError::Missing);
        dialog.key_error = dialog.key.trim().is_empty().then_some(KeyError::Missing);
        if dialog.name_error.is_some() || dialog.key_error.is_some() {
            return Vec::new();
        }
        dialog.sending = true;
        dialog.notice = None;
        vec![Command::CreateProject(
            organization,
            NewProject {
                name: dialog.name.clone(),
                key: dialog.key.clone(),
                template: dialog.template,
            },
        )]
    }

    fn created(&mut self, answer: Result<ProjectId, GatewayError>) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(error)
        {
            return Vec::new();
        }
        match answer {
            // Straight into the new project (D32).
            Ok(project) => self.update(Msg::Navigate(Route::Project(project))),
            Err(error) => {
                if let Some(dialog) = self.create_dialog_mut() {
                    dialog.sending = false;
                    match error.code() {
                        Some("project_name_missing") => {
                            dialog.name_error = Some(NameError::Missing)
                        }
                        Some("project_name_too_long") => {
                            dialog.name_error = Some(NameError::TooLong);
                        }
                        Some("project_key_too_short") => {
                            dialog.key_error = Some(KeyError::TooShort)
                        }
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
                }
                Vec::new()
            }
        }
    }
}
