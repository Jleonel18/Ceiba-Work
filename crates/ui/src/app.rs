//! The whole interface as one state machine.

use crate::gateway::{
    GatewayError, Me, MyOrganization, NewProject, OpenedProject, OrganizationId, ProjectId,
    ProjectSummary,
};
use crate::screens::create::CreateDialog;
use crate::screens::join::JoinDialog;
use crate::screens::login::LoginForm;
use crate::screens::project::ProjectView;
use crate::screens::projects::{ProjectList, RoleFilter};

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
        let _ = (msg, &self.last_opened);
        todo!("apply the message")
    }
}
