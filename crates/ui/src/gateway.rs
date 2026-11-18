//! The `Gateway` port: the only way the interface talks to the system (D31).
//!
//! On the web its adapter calls the API on the same origin (D27, D30); on
//! the local desktop it will call the core directly (S7). The interface
//! never imports a domain module: it works with the data below and with the
//! stable error codes of the API, whose words it writes itself (E13-5).

/// Identifier of an organization, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrganizationId(pub String);

/// Identifier of a project, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectId(pub String);

/// The role of a person in a project (D30: `admin`, `member`, `read_only`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectRole {
    Admin,
    Member,
    ReadOnly,
}

/// The template of a project. Scrum is the only one in the MVP (D23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTemplate {
    Scrum,
}

/// The account of the session and where it belongs (`GET /me`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub username: String,
    pub organizations: Vec<MyOrganization>,
}

/// An organization the account belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyOrganization {
    pub id: OrganizationId,
    pub name: String,
    /// Expelled from it: still listed, so the interface can say why it
    /// cannot get in.
    pub expelled: bool,
}

/// A project in the list of one's projects (E2-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub key: String,
    pub name: String,
    pub role: ProjectRole,
}

/// A project one has opened, created or joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedProject {
    pub id: ProjectId,
    pub key: String,
    pub name: String,
    pub role: ProjectRole,
}

/// What to create (E2-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject {
    pub name: String,
    pub key: String,
    pub template: ProjectTemplate,
}

/// Why a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayError {
    /// The system answered with a stable error code (D27), such as
    /// `invalid_credentials` or `project_key_taken`.
    Code(String),
    /// No answer: the connection failed.
    Unreachable,
}

impl GatewayError {
    /// The error code, if the system answered with one.
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Code(code) => Some(code),
            Self::Unreachable => None,
        }
    }
}

/// The calls the screens need. One adapter per way of reaching the system.
///
/// The interface runs on one thread (WASM in the browser or the webview), so
/// its futures need not be `Send`; the trait is used through generics only.
#[allow(async_fn_in_trait)]
pub trait Gateway {
    /// `POST /sessions` (E1-3). The session itself stays out of reach of
    /// the page, in its cookie (D27).
    async fn log_in(&self, username: &str, password: &str) -> Result<(), GatewayError>;

    /// `GET /me`: who the session belongs to; `invalid_session` without one.
    async fn me(&self) -> Result<Me, GatewayError>;

    /// `GET /organizations/{org}/projects` (E2-2).
    async fn list_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<ProjectSummary>, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}` (E2-2).
    async fn open_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<OpenedProject, GatewayError>;

    /// `POST /organizations/{org}/projects` (E2-1). Answers the identifier
    /// of the new project.
    async fn create_project(
        &self,
        organization: &OrganizationId,
        project: &NewProject,
    ) -> Result<ProjectId, GatewayError>;

    /// `POST /organizations/{org}/projects/join` (E3-5).
    async fn join_project(
        &self,
        organization: &OrganizationId,
        code: &str,
    ) -> Result<OpenedProject, GatewayError>;
}
