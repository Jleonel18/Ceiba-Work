//! The `Gateway` port: the only way the interface talks to the system (D31).
//!
//! On the web its adapter calls the API on the same origin (D27, D30); on
//! the local desktop it will call the core directly (S7). The interface
//! never imports a domain module: it works with the data below and with the
//! stable error codes of the API, whose words it writes itself (E13-5).

use crate::language::Language;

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

/// The role of a person in the organization (`owner`, `admin`, `member`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrganizationRole {
    Owner,
    Admin,
    Member,
}

impl OrganizationRole {
    /// The owner and the admins manage the people of the organization (E1-6
    /// to E1-8). The rule lives in the domain (`OrganizationAction`); the
    /// interface only uses it to hide what the API would refuse (D36).
    pub fn manages_members(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }
}

/// Identifier of an account, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountId(pub String);

/// Identifier of a session, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(pub String);

/// The template of a project. Scrum is the only one in the MVP (D23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTemplate {
    Scrum,
}

/// The account of the session and where it belongs (`GET /me`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub account_id: AccountId,
    pub username: String,
    /// Only the person themselves sees it here.
    pub email: Option<String>,
    pub organizations: Vec<MyOrganization>,
}

/// An organization the account belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyOrganization {
    pub id: OrganizationId,
    pub name: String,
    pub role: OrganizationRole,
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
    /// `None` when the answer did not say it (joining a project).
    pub template: Option<ProjectTemplate>,
    pub role: ProjectRole,
}

/// A sprint as the API gives it (E6-1, E6-2). The interface keeps its identifiers
/// opaque and its civil dates as `YYYY-MM-DD` text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintState {
    Planned,
    Active,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprint {
    pub id: String,
    pub name: String,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub state: SprintState,
    pub revision: u64,
    pub created_at: String,
    pub updated_at: String,
}

/// What `POST /sprints` sends (E6-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSprint {
    pub name: String,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// What `PUT /sprints/{sprint}` sends (E6-1), from the revision edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintEdit {
    pub revision: u64,
    pub name: String,
    pub goal: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

/// What to create (E2-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject {
    pub name: String,
    pub key: String,
    pub template: ProjectTemplate,
    /// The language the interface is in: the initial statuses of the
    /// project are named in it (D37).
    pub language: Language,
}

/// The first account and its organization (E1-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOrganization {
    pub organization_name: String,
    pub username: String,
    pub email: String,
    pub password: String,
}

/// What `GET /server` says (D36, D63).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerInfo {
    pub founded: bool,
    pub mode: Mode,
    /// Only in local mode: whether the workspace is open. Always false on a server.
    pub open: bool,
}

/// Where the API runs: a server, or inside the desktop (D63).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Server,
    Local,
}

/// The first launch of the desktop (E13-1, D63).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWorkspace {
    pub username: String,
    pub organization_name: String,
}

/// An account that joins with the team code (E1-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccount {
    pub team_code: String,
    pub username: String,
    pub email: String,
    pub password: String,
}

/// Whether a session can still be used (`GET /sessions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Active,
    /// Closed by the person.
    Revoked,
    Expired,
}

/// One session of the account, on one device (E1-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: SessionId,
    /// What the client called the device when it signed in, if anything.
    pub device: Option<String>,
    pub status: SessionStatus,
    /// RFC 3339, in UTC; the view writes it in local time (D36).
    pub started_at: String,
    pub expires_at: String,
    /// The session of this browser.
    pub current: bool,
}

/// A person of the organization (E1-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationMember {
    pub account_id: AccountId,
    pub username: String,
    pub role: OrganizationRole,
    pub expelled: bool,
    /// Only to the person themselves, the owner and the admins.
    pub email: Option<String>,
}

/// A one-time code just issued for a member (E1-6): shown once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedResetCode {
    pub code: String,
    /// RFC 3339, in UTC.
    pub expires_at: String,
}

/// A person of a project, as the API gives it: an account, not a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMembership {
    pub account_id: AccountId,
    pub role: ProjectRole,
}

/// Identifier of a status of a workflow, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatusId(pub String);

/// The group of a status (D38: `to_do`, `in_progress`, `done`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusGroup {
    ToDo,
    InProgress,
    Done,
}

/// A status of the workflow: a column of the board (E5-1, D39).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardStatus {
    pub id: StatusId,
    pub name: String,
    pub group: StatusGroup,
    /// Being removed (D42): removing it again ends it.
    pub retiring: bool,
}

/// The workflow of a project, as the API gives it (D38): its statuses in
/// the order of the board, and which one is the default done status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub statuses: Vec<BoardStatus>,
    pub default_done: StatusId,
}

/// Identifier of an issue, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IssueId(pub String);

/// The type of an issue (D43: `epic`, `story`, `task`, `bug`, `subtask`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueType {
    Epic,
    Story,
    Task,
    Bug,
    Subtask,
}

impl IssueType {
    /// Every type, in the order the form offers them (D44).
    pub const ALL: [Self; 5] = [
        Self::Epic,
        Self::Story,
        Self::Task,
        Self::Bug,
        Self::Subtask,
    ];

    /// Whether an issue of type `parent` may be the parent of one of this
    /// type (D40): epic → story, task or bug → subtask. The rule lives in
    /// the domain; the form only offers what it would accept (D44).
    pub fn may_hang_from(self, parent: Self) -> bool {
        match self {
            Self::Epic => false,
            Self::Story | Self::Task | Self::Bug => parent == Self::Epic,
            Self::Subtask => matches!(parent, Self::Story | Self::Task | Self::Bug),
        }
    }
}

/// The priority of an issue (E4-2), from the lowest to the highest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Lowest,
    Low,
    Medium,
    High,
    Highest,
}

impl Priority {
    /// Every priority, from the lowest to the highest.
    pub const ALL: [Self; 5] = [
        Self::Lowest,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Highest,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lowest => "lowest",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Highest => "highest",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "lowest" => Some(Self::Lowest),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "highest" => Some(Self::Highest),
            _ => None,
        }
    }
}

/// An issue of the project, as the board shows it (E4-1, E4-2, D43, D44).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardIssue {
    pub id: IssueId,
    /// `PC-3`, made with the current key of the project.
    pub key: String,
    pub number: u32,
    pub issue_type: IssueType,
    pub title: String,
    /// Markdown, as it was written.
    pub description: Option<String>,
    pub status: StatusId,
    pub parent: Option<IssueId>,
    pub assignee: Option<AccountId>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    /// `YYYY-MM-DD`.
    pub start_date: Option<String>,
    /// `YYYY-MM-DD`.
    pub due_date: Option<String>,
    /// The sprint of a story, a task or a bug (E6-2, D55); a subtask is
    /// where its parent is, and none is the backlog.
    pub sprint: Option<String>,
    /// The revision the issue is at (E4-2).
    pub revision: u64,
    /// The position of the issue in its project (E5-4, D54): opaque text,
    /// compared byte by byte.
    pub rank: String,
}

/// Where a moved issue lands in its destination column (E5-4, D54).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// Keep its rank: only the status changes.
    Keep,
    /// Right below that issue in the destination column.
    After(IssueId),
    /// Right above that issue, when it lands at the top of the column.
    Before(IssueId),
}

/// A comment of an issue (E4-4, D49), as the panel shows it: who wrote it
/// and its Markdown. The interface resolves the author with the members of
/// the project, which the panel already reads for the assignee (D45, D49).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueComment {
    pub id: String,
    pub author: AccountId,
    pub body: String,
}

/// A person watching an issue (E4-7, D50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueWatcher {
    pub account: AccountId,
    pub since: String,
}

/// The kind of an entry in an issue's history (E4-7, D50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueHistoryKind {
    Created,
    FieldChanged,
    Transitioned,
    Commented,
}

/// An issue-history entry as the API gives it to the panel (E4-7, D50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueHistoryEntry {
    pub id: String,
    pub kind: IssueHistoryKind,
    pub actor: AccountId,
    pub occurred_at: String,
    pub title: Option<String>,
    pub issue_type: Option<IssueType>,
    pub field: Option<String>,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub from_status_name: Option<String>,
    pub to_status_name: Option<String>,
    pub comment_id: Option<String>,
}

/// One page of an issue's history (D50): its entries, and the `after` of
/// the next page if more follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueHistoryPage {
    pub entries: Vec<IssueHistoryEntry>,
    pub next: Option<String>,
}

/// What `PUT /issues/{issue}` sends (E4-2): every field, with the revision
/// the edit was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueEdit {
    pub revision: u64,
    pub title: String,
    pub description: Option<String>,
    pub parent: Option<IssueId>,
    pub assignee: Option<AccountId>,
    pub priority: Option<Priority>,
    pub points: Option<u32>,
    pub labels: Vec<String>,
    /// `YYYY-MM-DD`.
    pub start_date: Option<String>,
    /// `YYYY-MM-DD`.
    pub due_date: Option<String>,
    /// The sprint (E6-2, D55); none is the backlog.
    pub sprint: Option<String>,
}

/// What `POST /issues` sends (D43).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIssue {
    pub issue_type: IssueType,
    pub title: String,
    /// As it was written; `None` when the field was left empty.
    pub description: Option<String>,
    pub parent: Option<IssueId>,
}

/// A change of the workflow (E5-1): one route of the API each (D38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowChange {
    Add {
        name: String,
        group: StatusGroup,
    },
    Rename {
        status: StatusId,
        name: String,
    },
    Regroup {
        status: StatusId,
        group: StatusGroup,
    },
    /// Every status, in the new order.
    Reorder(Vec<StatusId>),
    Remove(StatusId),
    MakeDefaultDone(StatusId),
}

impl WorkflowChange {
    /// Whether `workflow` shows this change done, whatever else changed:
    /// a read after a change without an answer tells this way whether the
    /// server saved it.
    pub fn shows_in(&self, workflow: &Workflow) -> bool {
        let status = |id: &StatusId| workflow.statuses.iter().find(|status| status.id == *id);
        match self {
            Self::Add { name, group } => workflow
                .statuses
                .iter()
                .any(|status| status.name == name.trim() && status.group == *group),
            // Saved trimmed, as the domain keeps a name.
            Self::Rename { status: id, name } => status(id).is_some_and(|s| s.name == name.trim()),
            Self::Regroup { status: id, group } => status(id).is_some_and(|s| s.group == *group),
            Self::Reorder(order) => {
                let read: Vec<&StatusId> = workflow
                    .statuses
                    .iter()
                    .map(|status| &status.id)
                    .filter(|id| order.contains(id))
                    .collect();
                let asked: Vec<&StatusId> =
                    order.iter().filter(|id| status(id).is_some()).collect();
                read == asked
            }
            Self::Remove(id) => status(id).is_none(),
            Self::MakeDefaultDone(id) => workflow.default_done == *id,
        }
    }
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

    /// Whether the call may have been carried out: no answer, or an answer
    /// the interface could not read (the system may have stored it).
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Code(code) => code == "unreadable_response",
            Self::Unreachable => true,
        }
    }
}

/// The calls the screens need. One adapter per way of reaching the system.
///
/// The interface runs on one thread (WASM in the browser or the webview), so
/// its futures need not be `Send`; the trait is used through generics only.
#[allow(async_fn_in_trait)]
pub trait Gateway {
    /// `GET /server`: whether it has an organization, its mode and whether
    /// the local workspace is open. No session needed.
    async fn server(&self) -> Result<ServerInfo, GatewayError>;

    /// `POST /workspace` (E13-1, D63): opens the local workspace. No session.
    async fn open_workspace(&self, workspace: &NewWorkspace) -> Result<(), GatewayError>;

    /// `POST /organizations` (E1-1). It creates no session.
    async fn found_organization(&self, organization: &NewOrganization) -> Result<(), GatewayError>;

    /// `POST /accounts` (E1-2). It creates no session.
    async fn register(&self, account: &NewAccount) -> Result<(), GatewayError>;

    /// `POST /password-resets` (E1-6): a new password with a one-time code.
    async fn complete_password_reset(&self, code: &str, password: &str)
    -> Result<(), GatewayError>;

    /// `POST /sessions` (E1-3), naming the device (D36). The session itself
    /// stays out of reach of the page, in its cookie (D27).
    async fn log_in(
        &self,
        username: &str,
        password: &str,
        device: Option<&str>,
    ) -> Result<(), GatewayError>;

    /// `DELETE /sessions/current` (E1-3).
    async fn log_out(&self) -> Result<(), GatewayError>;

    /// `GET /sessions` (E1-3).
    async fn list_sessions(&self) -> Result<Vec<SessionInfo>, GatewayError>;

    /// `DELETE /sessions/{id}` (E1-3).
    async fn close_session(&self, session: &SessionId) -> Result<(), GatewayError>;

    /// `PUT /account/password` (E1-4): this session stays open.
    async fn change_password(&self, current: &str, new: &str) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/members` (E1-5).
    async fn list_members(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationMember>, GatewayError>;

    /// `GET /organizations/{org}/team-code` (E1-8).
    async fn team_code(&self, organization: &OrganizationId) -> Result<String, GatewayError>;

    /// `POST /organizations/{org}/team-code` (E1-8): answers the new code.
    async fn regenerate_team_code(
        &self,
        organization: &OrganizationId,
    ) -> Result<String, GatewayError>;

    /// `POST /organizations/{org}/members/{username}/password-reset` (E1-6).
    async fn issue_reset_code(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<IssuedResetCode, GatewayError>;

    /// `POST /organizations/{org}/members/{username}/expulsion` (E1-7).
    async fn expel(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError>;

    /// `DELETE /organizations/{org}/members/{username}/expulsion` (E1-7).
    async fn readmit(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError>;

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

    /// `GET /organizations/{org}/projects/{project}/members` (E3-1).
    async fn list_project_members(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<ProjectMembership>, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/members` (E3-1).
    async fn add_project_member(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        member: &ProjectMembership,
    ) -> Result<(), GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/members/{account}` (E3-2).
    async fn change_project_role(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        member: &ProjectMembership,
    ) -> Result<(), GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}/members/{account}`
    /// (E3-1): an admin removes someone, maybe themselves.
    async fn remove_project_member(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        account: &AccountId,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/code` (E3-5).
    async fn project_code(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/code` (E3-5): answers
    /// the new code.
    async fn regenerate_project_code(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/workflow` (E5-1, D38).
    async fn workflow(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Workflow, GatewayError>;

    /// The route of `change` under `/workflow` (E5-1, D38): answers the
    /// workflow as it was saved.
    async fn change_workflow(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        change: &WorkflowChange,
    ) -> Result<Workflow, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/sprints` (E6-1).
    async fn list_sprints(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<Sprint>, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/sprints` (E6-1).
    async fn create_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &NewSprint,
    ) -> Result<Sprint, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/sprints/{sprint}` (E6-1).
    async fn edit_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        edit: &SprintEdit,
    ) -> Result<Sprint, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/sprints/{sprint}/start`
    /// (E6-2): starts the sprint at the revision shown in the list.
    async fn start_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        revision: u64,
    ) -> Result<Sprint, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/sprints/{sprint}/close`
    /// (E6-3, D56): closes the active sprint at the revision read; its
    /// unfinished issues go to `move_to`, a planned sprint, or the backlog.
    async fn close_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        revision: u64,
        move_to: Option<&str>,
    ) -> Result<Sprint, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/issues` (E4-1, D43):
    /// every issue of the project, by number.
    async fn list_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<BoardIssue>, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/issues` (E4-1, D43):
    /// answers the issue as it was stored, with its key.
    async fn create_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &NewIssue,
    ) -> Result<BoardIssue, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/issues/{issue}`
    /// (E4-2): answers the issue as it was stored, at its new revision.
    async fn edit_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        edit: &IssueEdit,
    ) -> Result<BoardIssue, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/issues/{issue}/status`
    /// (E4-3, E5-4): moves the issue from `from` to `to`, placed as
    /// `placement` says, and answers it as it was stored.
    async fn move_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        from: &StatusId,
        to: &StatusId,
        placement: &Placement,
    ) -> Result<BoardIssue, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/issues/{issue}/rank`
    /// (E6-4, D57): places the issue next to another one of its sprint, or
    /// of the backlog, keeping its status; `placement` is `After` or
    /// `Before`. Answers the issue as it was stored.
    async fn rank_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        placement: &Placement,
    ) -> Result<BoardIssue, GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}/issues/{issue}`
    /// (E4-8): answers 204 once the issue is deleted.
    async fn delete_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/issues/{issue}/comments`
    /// (E4-4, D49): the comments of the issue, from the oldest to the newest.
    async fn list_comments(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueComment>, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/issues/{issue}/comments`
    /// (E4-4, D49): answers the comment as it was stored.
    async fn add_comment(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        body: &str,
    ) -> Result<IssueComment, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/issues/{issue}/watchers`
    /// (E4-7, D50).
    async fn list_watchers(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueWatcher>, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/issues/{issue}/watchers/me`
    /// (E4-7, D50).
    async fn watch_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}/issues/{issue}/watchers/me`
    /// (E4-7, D50).
    async fn unwatch_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/issues/{issue}/history`
    /// (E4-7, D50): the first page, or the one after the cursor `after`.
    async fn issue_history(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        after: Option<&str>,
    ) -> Result<IssueHistoryPage, GatewayError>;
}
