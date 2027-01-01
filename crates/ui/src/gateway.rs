//! The `Gateway` port: the only way the interface talks to the system (D31).
//!
//! On the web its adapter calls the API on the same origin (D27, D30); on
//! the local desktop it will call the core directly (S7). The interface
//! never imports a domain module: it works with the data below and with the
//! stable error codes of the API, whose words it writes itself (E13-5).

use std::sync::Arc;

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

    /// The owner has to transfer the ownership before leaving (E18-9). As
    /// above, the rule lives in the domain.
    pub fn may_leave(self) -> bool {
        !matches!(self, Self::Owner)
    }

    /// The same people choose the plugins (E11-4).
    pub fn manages_plugins(self) -> bool {
        self.manages_members()
    }
}

/// Identifier of an account, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountId(pub String);

/// Identifier of a session, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(pub String);

/// The template of a project (E2-7, D83).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTemplate {
    Scrum,
    Kanban,
    BugTracking,
}

/// The account of the session and where it belongs (`GET /me`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    pub account_id: AccountId,
    pub username: String,
    /// Only the person themselves sees it here.
    pub email: Option<String>,
    pub organizations: Vec<MyOrganization>,
    /// The server lets people found organizations (E18-1).
    pub may_found_organizations: bool,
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

/// The organization one has just joined (E18-2), founded (E18-1) or renamed
/// (E18-8), with its name as it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedOrganization {
    pub id: OrganizationId,
    pub name: String,
}

/// A project in the list of one's projects (E2-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub key: String,
    pub name: String,
    pub role: ProjectRole,
}

/// A project of the organization, as whoever administers it sees it without
/// being in it (E3-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationProject {
    pub id: ProjectId,
    pub key: String,
    pub name: String,
    pub members: u32,
    /// Its admins who can act now: none when nobody can manage it.
    pub admins: Vec<AccountId>,
    /// The person's own role, if they are in it.
    pub role: Option<ProjectRole>,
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
    /// Plain text, if it has one (E2-4).
    pub description: Option<String>,
    /// What its admins decided about how it works (E2-6).
    pub rules: ProjectRules,
    /// The one a change of the project is made on (E2-4, E2-6).
    pub revision: u32,
}

/// The rules of a project (E2-6, D86).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectRules {
    /// A sprint starts while another one is active.
    pub parallel_sprints: bool,
    /// Deleting an issue deletes its subtasks.
    pub delete_with_subtasks: bool,
    /// A version is released while it has open issues.
    pub release_with_open_issues: bool,
}

impl Default for ProjectRules {
    /// Those of a new project, for a server from before them.
    fn default() -> Self {
        Self {
            parallel_sprints: false,
            delete_with_subtasks: true,
            release_with_open_issues: true,
        }
    }
}

/// What an admin changes of a project (E2-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEdit {
    pub name: String,
    pub key: String,
    /// Empty: without a description.
    pub description: String,
    /// The revision the form was filled from.
    pub revision: u32,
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

/// Whether a version was released (E7-1, D84).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionState {
    Unreleased,
    Released,
}

/// A version of a project as the API gives it (E7-1, D84).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// The expected date, `YYYY-MM-DD`.
    pub release_date: Option<String>,
    pub state: VersionState,
    /// The instant it was released, if it was.
    pub released_at: Option<String>,
    pub revision: u64,
}

/// What creating or editing a version sends (E7-1, D84).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDraft {
    pub name: String,
    pub description: Option<String>,
    pub release_date: Option<String>,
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

/// What Ceiba is used for (E11-4, D71).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceUse {
    Personal,
    Team,
}

/// A plugin of the catalogue (E11-4). Its words are the interface's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    /// Whether this version has it.
    pub ready: bool,
    pub for_teams: bool,
    pub suggested_to_teams: bool,
    /// The plugin it does nothing without.
    pub needs: Option<String>,
    /// Whether it works with a program that is downloaded (E11-5); never on
    /// a server.
    pub apart: bool,
}

/// What the organization chose; revision 0 and no use if it never did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginChoice {
    pub workspace_use: Option<WorkspaceUse>,
    /// In the order of the catalogue.
    pub chosen: Vec<String>,
    pub revision: u32,
}

/// A plugin of the organization in one of its projects (E11-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPlugin {
    pub id: String,
    pub on: bool,
}

/// What an organization chose, and the plugins out of it that still have
/// data of the organization (E11-2, D79): installed or not, so perhaps not
/// in the catalogue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrganizationPlugins {
    pub choice: PluginChoice,
    pub kept: Vec<String>,
    /// The chosen ones whose program is not on this computer (E11-5).
    pub missing: Vec<String>,
}

/// The choice as it was saved, and which of its plugins still have to be
/// downloaded (E11-5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedPlugins {
    pub choice: PluginChoice,
    pub missing: Vec<String>,
}

/// Why someone is notified (E9-1, D72).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationReason {
    Assigned,
    Mentioned,
    Commented,
    /// Someone attached a file (E4-6, D82).
    Attached,
    /// The name of the status the issue went to.
    StatusChanged(String),
}

/// A notification of the person signed in (E9-1, D72).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub reason: NotificationReason,
    /// Who did it, as they were called then.
    pub actor: String,
    pub project: ProjectId,
    pub issue: IssueId,
    pub issue_key: String,
    pub issue_title: String,
    pub occurred_at: String,
    pub read: bool,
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

/// What a personal token lets do (E1-12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AccessLevel {
    /// Only seeing.
    #[default]
    Read,
    /// Also changing things.
    Write,
}

/// Whether a personal token still lets in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessTokenStatus {
    Active,
    /// The person changed their password after creating it.
    PasswordChanged,
    Revoked,
    Expired,
}

/// A personal token, without its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessTokenInfo {
    pub id: String,
    pub name: String,
    pub access: AccessLevel,
    pub status: AccessTokenStatus,
    /// RFC 3339, in UTC.
    pub created_at: String,
    pub expires_at: String,
}

/// The personal tokens of the person in the organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessTokens {
    /// Whether an assistant can connect: the organization uses the plugin.
    pub on: bool,
    /// The full address an assistant connects to.
    pub address: String,
    pub tokens: Vec<AccessTokenInfo>,
}

/// A personal token just created: the only time its text is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccessToken {
    pub token: String,
    pub info: AccessTokenInfo,
}

/// What the person gets by email in the organization (E15-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailSettings {
    /// Whether the organization uses the plugin.
    pub on: bool,
    /// Whether the server has a mail server to send with.
    pub can_send: bool,
    /// Where they go, if the account has an address.
    pub address: Option<String>,
    pub wanted: bool,
    pub language: Language,
}

/// Why GitHub did not answer the last time it was asked (E12-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubProblem {
    TokenRefused,
    RepositoryNotFound,
    RateLimited,
    Unreachable,
    /// Its token was sealed with another key: it has to be given again.
    TokenUnreadable,
}

/// A repository of GitHub the project is connected with (E12-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubRepository {
    pub id: String,
    /// `owner/name`.
    pub name: String,
    /// RFC 3339, in UTC; none until GitHub answers for the first time.
    pub synced_at: Option<String>,
    pub problem: Option<GitHubProblem>,
}

/// GitHub in a project, for its admins (E12-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectGitHub {
    /// Whether the project uses the plugin.
    pub on: bool,
    /// Whether the installation has a key to seal the tokens with.
    pub can_connect: bool,
    /// Off, those left connected.
    pub repositories: Vec<GitHubRepository>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullState {
    Draft,
    Open,
    Merged,
    Closed,
}

/// The checks of a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullChecks {
    Pending,
    Success,
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullReview {
    Required,
    Approved,
    ChangesRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubItemKind {
    Pull {
        state: PullState,
        checks: Option<PullChecks>,
        review: Option<PullReview>,
    },
    Branch,
    Commit,
}

/// A model of the provider (E14-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiModel {
    /// `best`, `balanced` or `fast`.
    pub id: String,
    /// Which one it is today.
    pub name: String,
}

/// Who has the models, with the key of the organization (E14-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProvider {
    /// `claude`, `openai`, `gemini` or `deepseek`.
    pub id: String,
    /// The most capable first.
    pub models: Vec<AiModel>,
}

/// The AI of the organization, as whoever asks may see it (E14-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAi {
    /// Whether the organization uses the plugin.
    pub on: bool,
    /// The identifier of whose model answers; none while it is not
    /// connected.
    pub provider: Option<String>,
    /// The identifier of the model that answers; none while it is not
    /// connected.
    pub model: Option<String>,
    pub may_configure: bool,
    /// Whether the installation has a key to seal the provider's with.
    pub can_connect: bool,
    /// The ones to choose from.
    pub providers: Vec<AiProvider>,
}

/// An issue the model proposes (E14-1): it does not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiIdea {
    pub issue_type: IssueType,
    pub title: String,
    /// In Markdown; empty if it has none.
    pub description: String,
}

/// What was said, by whom (E14-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiTurn {
    Person(String),
    Assistant { text: String, ideas: Vec<AiIdea> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiReply {
    /// In Markdown.
    pub text: String,
    pub ideas: Vec<AiIdea>,
    /// The issues that did not fit in what the model read.
    pub left_out: usize,
}

/// Something of GitHub that names the issue (E12-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubItem {
    pub kind: GitHubItemKind,
    /// `owner/name`.
    pub repository: String,
    /// The number of a pull request, the name of a branch, the hash of a
    /// commit.
    pub id: String,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
}

/// What GitHub has of an issue (E12-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueGitHub {
    /// Whether the project is connected with some repository.
    pub on: bool,
    pub items: Vec<GitHubItem>,
}

/// A person of the organization (E1-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationMember {
    pub account_id: AccountId,
    pub username: String,
    pub role: OrganizationRole,
    /// Whether their account works; the person deactivates it (E1-10).
    pub active: bool,
    pub expelled: bool,
    /// They left on their own (E18-9): only the owner and the admins know,
    /// and without the email.
    pub left: bool,
    /// Only to the person themselves, the owner and the admins.
    pub email: Option<String>,
}

impl OrganizationMember {
    /// Neither expelled nor gone on their own.
    pub fn is_present(&self) -> bool {
        !self.expelled && !self.left
    }
}

/// Identifier of a transfer of the ownership, as the API gives it. Opaque
/// here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OwnershipTransferId(pub String);

/// The pending transfer of the ownership (E18-5), as its owner and its
/// recipient see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnershipTransfer {
    /// Cancelling or answering it names it, so another that took its place
    /// is never the one that ends.
    pub id: OwnershipTransferId,
    pub offered_by: String,
    pub recipient: String,
    /// RFC 3339, in UTC.
    pub expires_at: String,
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

/// A column of the board (E5-5, D98): a run of consecutive statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardColumn {
    /// The one to show: with a single status, the status's own.
    pub name: String,
    pub statuses: Vec<StatusId>,
    /// The issues it may hold before it is marked (E5-2, D99).
    pub wip_limit: Option<u32>,
}

/// A column as the «Board columns» window saves it (D98): named only when
/// it has several statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDraft {
    pub name: Option<String>,
    pub statuses: Vec<StatusId>,
    pub wip_limit: Option<u32>,
}

/// How the board works (E5-3, D100).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardMode {
    /// By sprints.
    Sprint,
    /// Continuous: no sprints are started.
    Kanban,
}

/// The workflow of a project, as the API gives it (D38): its statuses in
/// the order of the board, its columns and which one is the default done
/// status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub statuses: Vec<BoardStatus>,
    /// Every status is in exactly one, in the order of `statuses` (D98).
    pub columns: Vec<BoardColumn>,
    pub default_done: StatusId,
    /// By sprints or continuous (E5-3, D100).
    pub mode: BoardMode,
}

/// Identifier of an issue, as the API gives it. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

/// A column of the list of a project (E8-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Type,
    Key,
    Title,
    Status,
    Assignee,
    Reporter,
    Priority,
    Points,
    Labels,
    Sprint,
    Version,
    Parent,
    Start,
    Due,
    Created,
    Updated,
}

impl Column {
    /// Every column, in the order the chooser offers them.
    pub const ALL: [Self; 16] = [
        Self::Type,
        Self::Key,
        Self::Title,
        Self::Status,
        Self::Assignee,
        Self::Reporter,
        Self::Priority,
        Self::Points,
        Self::Labels,
        Self::Sprint,
        Self::Version,
        Self::Parent,
        Self::Start,
        Self::Due,
        Self::Created,
        Self::Updated,
    ];

    /// What the list shows until another choice is made.
    pub const DEFAULT: [Self; 7] = [
        Self::Key,
        Self::Type,
        Self::Title,
        Self::Status,
        Self::Assignee,
        Self::Priority,
        Self::Due,
    ];

    /// The name the API gives it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Key => "key",
            Self::Title => "title",
            Self::Status => "status",
            Self::Assignee => "assignee",
            Self::Reporter => "reporter",
            Self::Priority => "priority",
            Self::Points => "points",
            Self::Labels => "labels",
            Self::Sprint => "sprint",
            Self::Version => "version",
            Self::Parent => "parent",
            Self::Start => "start",
            Self::Due => "due",
            Self::Created => "created",
            Self::Updated => "updated",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.as_str() == text)
    }
}

/// What a query of a project found (E8-1): the issues it names, in order,
/// and the query as the system writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub issue_ids: Vec<IssueId>,
    pub query: String,
}

/// The largest file an import takes (E8-5): the server refuses more, so one
/// that does not fit is refused without reading or sending it.
pub const MAX_IMPORT_BYTES: u64 = 5 * 1024 * 1024;

/// What separates the cells of an export (E8-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Separator {
    Comma,
    /// What Excel expects in Spanish and other languages.
    Semicolon,
}

impl Separator {
    /// How the API writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Comma => "comma",
            Self::Semicolon => "semicolon",
        }
    }
}

/// A row of the file that would not be created, by its number there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportProblem {
    pub row: u32,
    pub code: String,
}

/// What looking at a file answers, without creating anything (E8-5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportPreview {
    pub rows: u32,
    pub ready: u32,
    pub missing_statuses: Vec<String>,
    pub can_create_statuses: bool,
    pub unknown_people: Vec<String>,
    pub unknown_sprints: Vec<String>,
    pub unknown_versions: Vec<String>,
    pub ignored_columns: Vec<String>,
    pub problems: Vec<ImportProblem>,
}

/// A row that was not created, or with `created` one that was, but a later
/// step of it was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFailure {
    pub row: u32,
    pub code: String,
    pub created: bool,
}

/// What an import answers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub created: u32,
    pub failed: Vec<ImportFailure>,
}

/// A saved filter of a project (E8-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedFilter {
    pub id: String,
    pub name: String,
    /// Written in the language asked for.
    pub query: String,
    pub columns: Vec<Column>,
    pub shared: bool,
    pub owner: AccountId,
    /// The revision the filter is at (E8-2).
    pub revision: u64,
}

/// What a saved filter is to be (E8-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterDraft {
    pub name: String,
    pub query: String,
    pub columns: Vec<Column>,
    pub shared: bool,
}

/// What a change of many issues at once asks for (E8-4, D88): a field that
/// is `None` is not changed, and `Some(None)` empties it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssuesChange {
    pub status: Option<StatusId>,
    pub assignee: Option<Option<AccountId>>,
    pub priority: Option<Option<Priority>>,
    /// Emptied, the issue goes to the backlog.
    pub sprint: Option<Option<String>>,
    pub version: Option<Option<String>>,
    pub add_labels: Vec<String>,
    pub remove_labels: Vec<String>,
}

/// An issue the system did not change or delete, with the code it would
/// have answered for it alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedIssue {
    pub issue: IssueId,
    pub code: String,
}

/// What `POST /issues/changes` answers (E8-4): the issues as they are
/// stored now, and those refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedIssues {
    pub issues: Vec<BoardIssue>,
    pub failed: Vec<RefusedIssue>,
}

/// What `POST /issues/deletions` answers (E8-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedIssues {
    pub deleted: Vec<IssueId>,
    pub failed: Vec<RefusedIssue>,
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
    /// The version it is delivered in (E7-1, D84); a subtask goes with its
    /// parent.
    pub version: Option<String>,
    /// The issues that must be done before it (E4-9, D78), by identifier
    /// and in its order.
    pub blocked_by: Vec<IssueId>,
    /// Who created it, if the system says (E8-3).
    pub reporter: Option<AccountId>,
    /// RFC 3339, if the system says (E8-3).
    pub created_at: Option<String>,
    /// RFC 3339, if the system says (E8-3).
    pub updated_at: Option<String>,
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

/// The most a file may weigh, as the server says (E4-6, D82): what does not
/// fit is refused without reading or sending it.
pub const MAX_ATTACHMENT_BYTES: u64 = 10 * 1024 * 1024;

/// A file of an issue (E4-6, D82), without its content: the interface asks
/// for it by its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueAttachment {
    pub id: String,
    pub uploader: AccountId,
    pub file_name: String,
    /// It has a preview: the server recognised its content as an image.
    pub image: bool,
    /// In bytes.
    pub size: u64,
}

/// The content of a file to attach (E4-6): cheap to copy, and only its
/// size is written when debugging.
#[derive(Clone, PartialEq, Eq)]
pub struct FileContent(Arc<[u8]>);

impl FileContent {
    pub fn new(content: &[u8]) -> Self {
        Self(content.into())
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn size(&self) -> u64 {
        u64::try_from(self.0.len()).unwrap_or(u64::MAX)
    }
}

impl std::fmt::Debug for FileContent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "FileContent({} bytes)", self.0.len())
    }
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
    /// A file was attached (E4-6, D82).
    Attached,
    /// A file was removed (E4-6, D82).
    Detached,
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
    /// The file attached or removed (E4-6).
    pub file_name: Option<String>,
}

/// One page of an issue's history (D50): its entries, and the `after` of
/// the next page if more follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueHistoryPage {
    pub entries: Vec<IssueHistoryEntry>,
    pub next: Option<String>,
}

/// One thing that happened in a project (E10-2, D96): who, when and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEntry {
    pub id: String,
    pub actor: AccountId,
    pub occurred_at: String,
    pub what: Happened,
}

/// What happened in a project. Names are the ones things had then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happened {
    /// Something its history tells too, in the same words (E4-7).
    ToIssue {
        issue: IssueId,
        number: u32,
        change: Box<IssueHistoryEntry>,
    },
    IssueDeleted {
        number: u32,
        title: String,
    },
    SprintCreated(String),
    SprintEdited(String),
    SprintStarted(String),
    SprintClosed(String),
    VersionCreated(String),
    VersionEdited(String),
    VersionReleased(String),
    StatusAdded(String),
    StatusRenamed {
        from: String,
        to: String,
    },
    StatusRegrouped(String, StatusGroup),
    StatusRemoved(String),
    ProjectCreated,
    ProjectEdited,
    ProjectRulesChanged,
    /// The board changed how it works (E5-3, D100).
    BoardModeChanged(BoardMode),
    MemberAdded(AccountId, ProjectRole),
    MemberRoleChanged(AccountId, ProjectRole),
    MemberRemoved(AccountId),
}

/// One page of the activity of a project, the newest first, and the
/// `after` of the next page if more follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityPage {
    pub entries: Vec<ActivityEntry>,
    pub next: Option<String>,
}

/// How much work: how many issues, and the points of those that have them
/// (E10-1, D97).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Work {
    pub issues: u32,
    pub points: u32,
}

/// A sprint the reports tell about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedSprint {
    pub id: String,
    pub name: String,
}

/// What was left of a sprint from a moment on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BurndownStep {
    pub at: String,
    pub left: Work,
}

/// What was left of a sprint each time it changed; the first step is its
/// start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Burndown {
    pub sprint: ReportedSprint,
    /// Its last day, as `2027-01-08`.
    pub end_date: String,
    pub closed_at: Option<String>,
    pub steps: Vec<BurndownStep>,
}

/// What a closed sprint took on when it started and what was done in it
/// when it was closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintVelocity {
    pub sprint: ReportedSprint,
    pub committed: Work,
    pub completed: Work,
}

/// The issues in a status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusShare {
    pub name: String,
    pub group: StatusGroup,
    pub issues: u32,
}

/// The issues still open, and those done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub open: u32,
    pub done: u32,
}

/// How a project is going (E10-1, D97).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reports {
    /// The ones that have started, the last one first.
    pub sprints: Vec<ReportedSprint>,
    pub burndown: Option<Burndown>,
    /// The last closed sprints, the oldest first.
    pub velocity: Vec<SprintVelocity>,
    /// Every status, in the order of the workflow.
    pub by_status: Vec<StatusShare>,
    /// Whoever has the most open first; `None` for the ones of nobody.
    pub by_assignee: Vec<(Option<AccountId>, Progress)>,
    pub by_type: Vec<(IssueType, Progress)>,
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
    /// The version (E7-1, D84), if any.
    pub version: Option<String>,
    /// All the issues that must be done before it (E4-9, D78); none keeps
    /// the ones it has.
    pub blocked_by: Option<Vec<IssueId>>,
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
    /// Every column of the board, saved whole (E5-5, D98).
    ConfigureColumns {
        /// The columns the draft was made from.
        from: Vec<ColumnDraft>,
        columns: Vec<ColumnDraft>,
    },
    /// By sprints or continuous (E5-3, D100).
    SetMode(BoardMode),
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
            Self::SetMode(mode) => workflow.mode == *mode,
            Self::ConfigureColumns { columns: asked, .. } => {
                // The layout of the statuses named, among those still there.
                let named = |id: &&StatusId| asked.iter().any(|c| c.statuses.contains(id));
                let read: Vec<(Vec<&StatusId>, &str, Option<u32>)> = workflow
                    .columns
                    .iter()
                    .map(|c| {
                        let there = c.statuses.iter().filter(named);
                        (there.collect(), c.name.as_str(), c.wip_limit)
                    })
                    .filter(|(statuses, ..): &(Vec<&StatusId>, _, _)| !statuses.is_empty())
                    .collect();
                let asked: Vec<(Vec<&StatusId>, Option<&str>, Option<u32>)> = asked
                    .iter()
                    .map(|c| {
                        let there = c.statuses.iter().filter(|id| status(id).is_some());
                        (there.collect(), c.name.as_deref(), c.wip_limit)
                    })
                    .filter(|(statuses, ..): &(Vec<&StatusId>, _, _)| !statuses.is_empty())
                    .collect();
                read.len() == asked.len()
                    && read
                        .iter()
                        .zip(&asked)
                        .all(|((read, shown, kept), (asked, name, limit))| {
                            read == asked
                                && kept == limit
                                && (asked.len() < 2 || name.map(str::trim) == Some(*shown))
                        })
            }
        }
    }
}

/// The identifier the server gives each request (E19-2, D64): a W3C
/// `trace-id`, 32 lowercase hexadecimal characters, not all zeros. It is the code a person
/// reports when the system fails (E19-3).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(u128);

impl std::fmt::Debug for RequestId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "RequestId({self})")
    }
}

impl RequestId {
    /// Reads the `X-Request-Id` header: exactly 32 lowercase hexadecimal
    /// characters, or nothing.
    pub fn parse(text: &str) -> Option<Self> {
        let well_formed = text.len() == 32
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !well_formed {
            return None;
        }
        // All zeros is not a valid `trace-id` (W3C Trace Context).
        u128::from_str_radix(text, 16)
            .ok()
            .filter(|id| *id != 0)
            .map(Self)
    }
}

impl std::fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

/// What kind of failure an error is, for a screen that has no words of its
/// own for its code (E19-3, D64). It comes from the HTTP status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// 400, 413, 422, or a 409 other than `changed_meanwhile`: the person
    /// can fix what they sent.
    Invalid,
    /// 403.
    NotAllowed,
    /// 404.
    NotFound,
    /// 409 `changed_meanwhile`.
    ChangedMeanwhile,
    /// 429 or 503 (D28): a limit, not a fault; try again in a moment.
    Busy,
    /// Any other 5xx, or an answer the interface cannot read: shown
    /// without internal details, with the identifier of the request to
    /// report it, if known. An answer that cannot be read may come from a
    /// call that was carried out: `outcome_unknown` says so, so the notice
    /// does not invite trying again blindly.
    System {
        request_id: Option<RequestId>,
        outcome_unknown: bool,
    },
    /// No answer: the server could not be reached. Not a failure of the
    /// system.
    Unreachable,
}

/// Why a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayError {
    /// The system answered with a stable error code (D27), such as
    /// `invalid_credentials` or `project_key_taken`, the HTTP status of the
    /// answer and the identifier of the request (E19-3).
    Code {
        code: String,
        status: u16,
        request_id: Option<RequestId>,
        /// Where a query is wrong: the index in characters of its text,
        /// from 0 (E8-1).
        position: Option<u32>,
        /// The word of a query that is wrong (E8-1).
        term: Option<String>,
    },
    /// No answer: the connection failed.
    Unreachable,
}

impl GatewayError {
    /// The code of an answer that could not be read.
    pub const UNREADABLE: &'static str = "unreadable_response";

    /// An answer with this status and code, and no identifier.
    pub fn refused(status: u16, code: impl Into<String>) -> Self {
        Self::Code {
            code: code.into(),
            status,
            request_id: None,
            position: None,
            term: None,
        }
    }

    /// The same error, saying where a query is wrong (E8-1).
    pub fn at(mut self, at: Option<u32>, word: Option<String>) -> Self {
        if let Self::Code { position, term, .. } = &mut self {
            *position = at;
            *term = word;
        }
        self
    }

    /// The same error, with the identifier of its request.
    pub fn with_request_id(self, id: Option<RequestId>) -> Self {
        match self {
            Self::Code {
                code,
                status,
                position,
                term,
                ..
            } => Self::Code {
                code,
                status,
                request_id: id,
                position,
                term,
            },
            Self::Unreachable => Self::Unreachable,
        }
    }

    /// The error code, if the system answered with one.
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Code { code, .. } => Some(code),
            Self::Unreachable => None,
        }
    }

    /// Whether the call may have been carried out: no answer, or an answer
    /// the interface could not read (the system may have stored it).
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Code { code, .. } => code == Self::UNREADABLE,
            Self::Unreachable => true,
        }
    }

    /// The identifier of the request, if the system answered with one.
    pub fn request_id(&self) -> Option<RequestId> {
        match self {
            Self::Code { request_id, .. } => *request_id,
            Self::Unreachable => None,
        }
    }

    /// Its kind for an answer the screen never expects, such as a refusal
    /// of a call no person can get wrong: no answer stays no answer, and
    /// anything else is a failure of the system (E19-3).
    pub fn unexpected(&self) -> Failure {
        match self {
            Self::Code { request_id, .. } => Failure::System {
                request_id: *request_id,
                outcome_unknown: self.outcome_unknown(),
            },
            Self::Unreachable => Failure::Unreachable,
        }
    }

    /// Its kind, from the HTTP status (E19-3, D64).
    pub fn failure(&self) -> Failure {
        let Self::Code {
            code,
            status,
            request_id,
            ..
        } = self
        else {
            return Failure::Unreachable;
        };
        if code == Self::UNREADABLE {
            return Failure::System {
                request_id: *request_id,
                outcome_unknown: true,
            };
        }
        match status {
            403 => Failure::NotAllowed,
            404 => Failure::NotFound,
            409 if code == "changed_meanwhile" => Failure::ChangedMeanwhile,
            429 | 503 => Failure::Busy,
            400..=499 => Failure::Invalid,
            _ => Failure::System {
                request_id: *request_id,
                outcome_unknown: false,
            },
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

    /// `POST /account/organizations` (E18-1): one more, and one is its
    /// owner.
    async fn found_another(&self, name: &str) -> Result<NamedOrganization, GatewayError>;

    /// `POST /organizations/join` (E18-2): one more, with its team code.
    async fn join_organization(&self, code: &str) -> Result<NamedOrganization, GatewayError>;

    /// `GET /plugins` (E11-4): the catalogue. No session needed.
    async fn plugin_catalogue(&self) -> Result<Vec<PluginInfo>, GatewayError>;

    /// `GET /organizations/{org}/plugins` (E11-4, E11-2).
    async fn organization_plugins(
        &self,
        organization: &OrganizationId,
    ) -> Result<OrganizationPlugins, GatewayError>;

    /// `DELETE /organizations/{org}/plugins/{plugin}/data` (E11-2):
    /// everything a plugin not chosen had stored.
    async fn erase_plugin_data(
        &self,
        organization: &OrganizationId,
        plugin: &str,
    ) -> Result<(), GatewayError>;

    /// `PUT /organizations/{org}/plugins` (E11-4), over the revision seen.
    async fn choose_plugins(
        &self,
        organization: &OrganizationId,
        choice: &PluginChoice,
    ) -> Result<SavedPlugins, GatewayError>;

    /// `POST /organizations/{org}/plugins/{plugin}/download` (E11-5): answers
    /// once the program of the plugin is on the computer, which may take
    /// minutes.
    async fn download_plugin(
        &self,
        organization: &OrganizationId,
        plugin: &str,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/notifications` (E9-2): the latest ones of
    /// the person, newest first; none at all without the plugin.
    async fn notifications(
        &self,
        organization: &OrganizationId,
    ) -> Result<Option<Vec<Notification>>, GatewayError>;

    /// `GET /account/notifications` (E9-3): how many the person has unread
    /// in each of their organizations that uses the plugin.
    async fn unread_notifications(&self) -> Result<Vec<(OrganizationId, usize)>, GatewayError>;

    /// `POST /organizations/{org}/notifications/read` (E9-2).
    async fn mark_notifications_read(
        &self,
        organization: &OrganizationId,
        notifications: &[String],
    ) -> Result<(), GatewayError>;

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

    /// `POST /sessions/reactivation` (E1-10): reactivates the account and
    /// signs in, as [`Self::log_in`] does.
    async fn reactivate_account(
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

    /// `GET /organizations/{org}/email` (E15-3).
    async fn email_settings(
        &self,
        organization: &OrganizationId,
    ) -> Result<EmailSettings, GatewayError>;

    /// `PUT /organizations/{org}/email` (E15-3).
    async fn choose_emails(
        &self,
        organization: &OrganizationId,
        wanted: bool,
        language: Language,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/access-tokens` (E1-12).
    async fn access_tokens(
        &self,
        organization: &OrganizationId,
    ) -> Result<AccessTokens, GatewayError>;

    /// `POST /organizations/{org}/access-tokens` (E1-12).
    async fn create_access_token(
        &self,
        organization: &OrganizationId,
        name: &str,
        access: AccessLevel,
    ) -> Result<NewAccessToken, GatewayError>;

    /// `DELETE /organizations/{org}/access-tokens/{id}` (E1-12).
    async fn revoke_access_token(
        &self,
        organization: &OrganizationId,
        token: &str,
    ) -> Result<(), GatewayError>;

    /// `PUT /account/password` (E1-4): this session stays open.
    async fn change_password(&self, current: &str, new: &str) -> Result<(), GatewayError>;

    /// `POST /account/deactivation` (E1-10): every session closes, this one
    /// too.
    async fn deactivate_account(&self, password: &str) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/members` (E1-5).
    async fn list_members(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationMember>, GatewayError>;

    /// `PUT /organizations/{org}/name` (E18-8, D108): `seen` is the name on
    /// screen.
    async fn rename_organization(
        &self,
        organization: &OrganizationId,
        name: &str,
        seen: &str,
    ) -> Result<NamedOrganization, GatewayError>;

    /// `POST /organizations/{org}/departure` (E18-9).
    async fn leave_organization(&self, organization: &OrganizationId) -> Result<(), GatewayError>;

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

    /// `PUT /organizations/{org}/members/{username}/role` (E18-4, D101):
    /// appoints an admin or takes the role away.
    async fn change_organization_role(
        &self,
        organization: &OrganizationId,
        username: &str,
        role: OrganizationRole,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/administration/projects` (E3-4, D104):
    /// every project, only for the owner and the admins.
    async fn organization_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationProject>, GatewayError>;

    /// `POST /organizations/{org}/administration/projects/{project}`: the
    /// person becomes an admin of the project.
    async fn administer_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/ownership-transfer` (E18-5, D102): the
    /// pending one, only for its owner and its recipient.
    async fn ownership_transfer(
        &self,
        organization: &OrganizationId,
    ) -> Result<Option<OwnershipTransfer>, GatewayError>;

    /// `POST /organizations/{org}/ownership-transfer`.
    async fn offer_ownership(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError>;

    /// `DELETE /organizations/{org}/ownership-transfer/{transfer}`.
    async fn cancel_ownership_transfer(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError>;

    /// `POST /organizations/{org}/ownership-transfer/{transfer}/acceptance`.
    async fn accept_ownership(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError>;

    /// `POST /organizations/{org}/ownership-transfer/{transfer}/rejection`.
    async fn reject_ownership(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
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

    /// `PUT /organizations/{org}/projects/{project}` (E2-4): answers the
    /// project as it is now.
    async fn edit_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        edit: &ProjectEdit,
    ) -> Result<OpenedProject, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/rules` (E2-6): answers
    /// the project as it is now. `revision` is the one the rules were read
    /// with.
    async fn change_project_rules(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        rules: ProjectRules,
        revision: u32,
    ) -> Result<OpenedProject, GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}` (E2-3).
    async fn delete_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError>;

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

    /// `GET /organizations/{org}/projects/{project}/versions` (E7-1, D84):
    /// the released ones too.
    async fn list_versions(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<Version>, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/versions` (E7-1).
    async fn create_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        draft: &VersionDraft,
    ) -> Result<Version, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/versions/{version}`
    /// (E7-1), from the revision edited.
    async fn edit_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        version: &str,
        revision: u64,
        draft: &VersionDraft,
    ) -> Result<Version, GatewayError>;

    /// `POST …/versions/{version}/release` (E7-1, D84): its open issues go
    /// to `move_to`, another unreleased version, or to none.
    async fn release_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        version: &str,
        revision: u64,
        move_to: Option<&str>,
    ) -> Result<Version, GatewayError>;

    /// `GET …/search?q=&language=` (E8-1): the issues a query finds, in its
    /// order, and the query as written in `language`.
    async fn search(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        query: &str,
        language: Language,
    ) -> Result<SearchResult, GatewayError>;

    /// `GET …/filters?language=` (E8-2): the person's and the shared ones.
    async fn filters(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        language: Language,
    ) -> Result<Vec<SavedFilter>, GatewayError>;

    /// `POST …/filters?language=` (E8-2).
    async fn save_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        draft: &FilterDraft,
        language: Language,
    ) -> Result<SavedFilter, GatewayError>;

    /// `PUT …/filters/{filter}?language=` (E8-2), over the revision seen.
    async fn edit_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        filter: &str,
        revision: u64,
        draft: &FilterDraft,
        language: Language,
    ) -> Result<SavedFilter, GatewayError>;

    /// `DELETE …/filters/{filter}` (E8-2).
    async fn delete_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        filter: &str,
    ) -> Result<(), GatewayError>;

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
    /// `neighbour_status` is where we see the neighbour, when it is not `to`
    /// (D98).
    #[allow(clippy::too_many_arguments)]
    async fn move_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        from: &StatusId,
        to: &StatusId,
        placement: &Placement,
        neighbour_status: Option<&StatusId>,
    ) -> Result<BoardIssue, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/issues/{issue}/rank`
    /// (E6-4, D57): places the issue next to another one of its sprint, or
    /// of the backlog, keeping its status; `placement` is `After` or
    /// `Before`. `neighbour_sprint` is the sprint of the neighbour (none for
    /// no sprint) when it is not that of the issue, as in the single list of
    /// a continuous board (E5-3, D100). Answers the issue as it was stored.
    async fn rank_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        placement: &Placement,
        neighbour_sprint: Option<Option<&str>>,
    ) -> Result<BoardIssue, GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}/issues/{issue}`
    /// (E4-8): answers 204 once the issue is deleted, with its subtasks if
    /// they are not more than `subtasks`, what the person was told (E2-6).
    async fn delete_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        subtasks: usize,
    ) -> Result<(), GatewayError>;

    /// `POST …/issues/changes` (E8-4): the same change for many issues,
    /// each answered on its own.
    async fn change_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issues: &[IssueId],
        change: &IssuesChange,
    ) -> Result<ChangedIssues, GatewayError>;

    /// `GET …/export?q=&language=&separator=` (E8-5): the file as it is.
    async fn export_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        query: &str,
        language: Language,
        separator: Separator,
    ) -> Result<FileContent, GatewayError>;

    /// `POST …/import?apply=false&create_statuses=` (E8-5): creates nothing.
    async fn preview_import(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        content: &FileContent,
        create_statuses: bool,
    ) -> Result<ImportPreview, GatewayError>;

    /// `POST …/import?apply=true&create_statuses=` (E8-5).
    async fn import_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        content: &FileContent,
        create_statuses: bool,
    ) -> Result<ImportReport, GatewayError>;

    /// `POST …/issues/deletions` (E8-4).
    async fn delete_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issues: &[IssueId],
    ) -> Result<DeletedIssues, GatewayError>;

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

    /// `GET /organizations/{org}/projects/{project}/issues/{issue}/attachments`
    /// (E4-6, D82): the files of the issue, from the oldest to the newest.
    async fn list_attachments(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueAttachment>, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/issues/{issue}/attachments`
    /// (E4-6, D82): the body is the file as it is.
    async fn attach_file(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        name: &str,
        content: &FileContent,
    ) -> Result<IssueAttachment, GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}/issues/{issue}/attachments/{attachment}`
    /// (E4-6, D82).
    async fn remove_attachment(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        attachment: &str,
    ) -> Result<(), GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/github` (E12-1).
    async fn project_github(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<ProjectGitHub, GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/github` (E12-1).
    async fn connect_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        name: &str,
        token: &str,
    ) -> Result<GitHubRepository, GatewayError>;

    /// `DELETE /organizations/{org}/projects/{project}/github/{id}` (E12-1).
    async fn disconnect_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        repository: &str,
    ) -> Result<(), GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/github/{id}/sync`
    /// (E12-3).
    async fn sync_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        repository: &str,
    ) -> Result<GitHubRepository, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/issues/{issue}/github`
    /// (E12-2).
    async fn issue_github(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<IssueGitHub, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/plugins` (E11-3), for
    /// the admins of the project.
    async fn project_plugins(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<ProjectPlugin>, GatewayError>;

    /// `PUT /organizations/{org}/projects/{project}/plugins/{plugin}`
    /// (E11-3): answers all of them.
    async fn turn_project_plugin(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        plugin: &str,
        on: bool,
    ) -> Result<Vec<ProjectPlugin>, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/ai` (E14-2, E11-3).
    async fn ai(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<ProjectAi, GatewayError>;

    /// `PUT /organizations/{org}/ai` (E14-2): without a key, the one it has
    /// stays, if it is of that provider.
    async fn connect_ai(
        &self,
        organization: &OrganizationId,
        provider: &str,
        key: Option<&str>,
        model: &str,
    ) -> Result<ProjectAi, GatewayError>;

    /// `DELETE /organizations/{org}/ai` (E14-2).
    async fn disconnect_ai(&self, organization: &OrganizationId) -> Result<(), GatewayError>;

    /// `POST /organizations/{org}/projects/{project}/ai` (E14-4): what was
    /// said, which ends with the question.
    async fn ask_ai(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        turns: &[AiTurn],
    ) -> Result<AiReply, GatewayError>;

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

    /// `GET /organizations/{org}/projects/{project}/activity` (E10-2, D96):
    /// the first page, or the one after the cursor `after`.
    async fn project_activity(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        after: Option<&str>,
    ) -> Result<ActivityPage, GatewayError>;

    /// `GET /organizations/{org}/projects/{project}/reports` (E10-1, D97).
    /// Without a sprint, the burndown is of the open one or, failing that,
    /// of the last one closed.
    async fn project_reports(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: Option<&str>,
    ) -> Result<Reports, GatewayError>;
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    const ID: &str = "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c";

    #[test]
    fn a_request_id_is_read_and_written_as_it_came() {
        let id = RequestId::parse(ID).unwrap();
        assert_eq!(id.to_string(), ID);
        assert_eq!(
            RequestId::parse("00000000000000000000000000000001")
                .unwrap()
                .to_string(),
            "00000000000000000000000000000001"
        );
    }

    #[test]
    fn only_a_trace_id_is_a_request_id() {
        for text in [
            "",
            "0193b8a2f1c47e3a9d2b5c6e8f0a1b2",
            "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c0",
            "0193B8A2F1C47E3A9D2B5C6E8F0A1B2C",
            "0193b8a2-f1c4-7e3a-9d2b-5c6e8f0a",
            "+193b8a2f1c47e3a9d2b5c6e8f0a1b2c",
            "0193b8a2f1c47e3a9d2b5c6e8f0a1b2g",
            "00000000000000000000000000000000",
        ] {
            assert_eq!(RequestId::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_kind_comes_from_the_status() {
        let id = RequestId::parse(ID);
        let kind = |status, code: &str| {
            GatewayError::refused(status, code)
                .with_request_id(id)
                .failure()
        };
        assert_eq!(kind(400, "malformed_body"), Failure::Invalid);
        assert_eq!(kind(401, "invalid_credentials"), Failure::Invalid);
        assert_eq!(kind(413, "body_too_large"), Failure::Invalid);
        assert_eq!(kind(422, "project_key_too_short"), Failure::Invalid);
        assert_eq!(kind(409, "username_taken"), Failure::Invalid);
        assert_eq!(kind(403, "not_allowed"), Failure::NotAllowed);
        assert_eq!(kind(404, "issue_not_found"), Failure::NotFound);
        assert_eq!(kind(409, "changed_meanwhile"), Failure::ChangedMeanwhile);
        assert_eq!(kind(429, "too_many_requests"), Failure::Busy);
        assert_eq!(kind(503, "server_busy"), Failure::Busy);
        let system = Failure::System {
            request_id: id,
            outcome_unknown: false,
        };
        assert_eq!(kind(500, "internal"), system);
        assert_eq!(kind(502, "bad_gateway"), system);
        assert_eq!(GatewayError::Unreachable.failure(), Failure::Unreachable);
    }

    #[test]
    fn an_answer_that_cannot_be_read_is_a_failure_of_the_system() {
        let id = RequestId::parse(ID);
        for status in [200, 404, 502] {
            let error = GatewayError::refused(status, GatewayError::UNREADABLE).with_request_id(id);
            assert_eq!(
                error.failure(),
                Failure::System {
                    request_id: id,
                    outcome_unknown: true,
                }
            );
            assert!(error.outcome_unknown());
        }
    }

    #[test]
    fn an_unexpected_refusal_is_a_failure_of_the_system() {
        let id = RequestId::parse(ID);
        let error = GatewayError::refused(403, "not_allowed").with_request_id(id);
        assert_eq!(
            error.unexpected(),
            Failure::System {
                request_id: id,
                outcome_unknown: false,
            }
        );
        assert_eq!(error.request_id(), id);
        assert_eq!(GatewayError::Unreachable.unexpected(), Failure::Unreachable);
    }
}
