//! The whole interface as one state machine.

mod account;
mod activity;
mod administration;
mod ai;
mod assistant;
mod attachments;
mod bell;
mod board;
mod bulk;
mod csv;
mod details;
mod email;
mod entry;
mod founding;
mod github;
mod issues;
mod joining;
mod leaving;
mod list;
mod members;
mod organization;
mod ownership;
mod plugins;
mod project_plugins;
mod renaming;
mod reports;
mod sprints;
mod switching;
mod timeline;
mod versions;

use std::collections::BTreeMap;

use crate::gateway::{
    AccessLevel, AccessTokens, AccountId, ActivityPage, AiReply, AiTurn, BoardIssue, ChangedIssues,
    Column, DeletedIssues, EmailSettings, FileContent, FilterDraft, GatewayError, GitHubRepository,
    ImportPreview, ImportReport, IssueAttachment, IssueComment, IssueEdit, IssueGitHub,
    IssueHistoryPage, IssueId, IssueType, IssueWatcher, IssuedResetCode, IssuesChange, Me, Mode,
    MyOrganization, NamedOrganization, NewAccessToken, NewAccount, NewIssue, NewOrganization,
    NewProject, NewSprint, NewWorkspace, Notification, OpenedProject, OrganizationId,
    OrganizationMember, OrganizationPlugins, OrganizationProject, OrganizationRole,
    OwnershipTransfer, OwnershipTransferId, Placement, PluginChoice, PluginInfo, Priority,
    ProjectAi, ProjectEdit, ProjectGitHub, ProjectId, ProjectMembership, ProjectPlugin,
    ProjectRole, ProjectRules, ProjectSummary, ProjectTemplate, Reports, RequestId, SavedFilter,
    SavedPlugins, SearchResult, Separator, ServerInfo, SessionId, SessionInfo, Sprint, SprintEdit,
    StatusGroup, StatusId, Version, VersionDraft, Workflow, WorkflowChange, WorkspaceUse,
};
use crate::language::Language;
use crate::screens::account::{AccountPage, PasswordField};
use crate::screens::administration::NamedProject;
use crate::screens::bell::{Bell, UnreadPerOrganization};
use crate::screens::board::{BoardScope, EpicFilter, IssueAttachmentNotice, IssuePanelTab};
use crate::screens::bulk::{BulkDialog, ChangeForm};
use crate::screens::create::{CreateDialog, CreateNotice, KeyError, NameError, suggest_key};
use crate::screens::csv::ImportError;
use crate::screens::entry::{EntryField, EntryForm, EntryKind, EntryNotice};
use crate::screens::found_organization::FoundOrganizationDialog;
use crate::screens::join::{JoinDialog, JoinNotice};
use crate::screens::join_organization::JoinOrganizationDialog;
use crate::screens::login::{LoginField, LoginForm, LoginNotice};
use crate::screens::organization::{CopyTarget, MemberFilter, OrganizationPage};
use crate::screens::ownership::OwnershipPanel;
use crate::screens::plugins::{Download, PluginsPage, Questions};
use crate::screens::project::{ProjectDialog, ProjectPage, ProjectRule, ProjectView};
use crate::screens::projects::{Dialog, ListStatus, ProjectList, RoleFilter};
use crate::screens::reports::Measure;
use crate::screens::sprints::SprintFormError;
use crate::screens::timeline::{Day, Zoom};
use crate::screens::versions::VersionFormError;
use switching::working_in;
pub use switching::{Departure, DepartureKind};

/// Where the person asked to go: what the address bar says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Login,
    /// Found the organization of a new server (E1-1).
    Setup,
    /// Sign up with the team code (E1-2).
    Register,
    /// Choose a new password with a one-time code (E1-6).
    PasswordReset,
    Projects,
    /// A project, on its board (D39).
    Project(ProjectId),
    /// A project, on its members (D39).
    ProjectMembers(ProjectId),
    /// A project, on its sprints (E6-1).
    ProjectSprints(ProjectId),
    /// A project, on its versions (E7-1, D84).
    ProjectVersions(ProjectId),
    /// A project, on its backlog view (E6-4, D57).
    ProjectBacklog(ProjectId),
    /// A project, on its list (E8-1, E8-3).
    ProjectListView(ProjectId),
    /// A project, on its timeline (E7-3, D77).
    ProjectTimeline(ProjectId),
    /// A project, on its activity (E10-2, D96).
    ProjectActivity(ProjectId),
    /// A project, on its reports (E10-1, D97).
    ProjectReports(ProjectId),
    /// A project, on its repositories of GitHub (E12-1).
    ProjectGitHub(ProjectId),
    /// A project, on its conversation with the AI (E14-4).
    ProjectAi(ProjectId),
    /// A project, on the plugins it uses (E11-3).
    ProjectPlugins(ProjectId),
    /// An issue, on the board of its project: where the emails lead
    /// (E15-2). Once there, the route is that of the project.
    Issue(ProjectId, IssueId),
    /// «Mi cuenta» (E1-3, E1-4).
    Account,
    /// The tab «Organización» (E1-5 to E1-8).
    Organization,
    /// The tab «Plugins» (E11-4).
    Plugins,
}

impl Route {
    /// The entry screens: they need no session, and a session leads away
    /// from them to «Mis proyectos».
    pub fn is_entry(&self) -> bool {
        matches!(
            self,
            Self::Login | Self::Setup | Self::Register | Self::PasswordReset
        )
    }

    /// The same page, for `project`; a page of no project stays as it is.
    fn set_project(&mut self, project: ProjectId) {
        if let Self::Project(id)
        | Self::ProjectMembers(id)
        | Self::ProjectSprints(id)
        | Self::ProjectVersions(id)
        | Self::ProjectBacklog(id)
        | Self::ProjectListView(id)
        | Self::ProjectTimeline(id)
        | Self::ProjectActivity(id)
        | Self::ProjectReports(id)
        | Self::ProjectGitHub(id)
        | Self::ProjectAi(id)
        | Self::ProjectPlugins(id) = self
        {
            *id = project;
        }
    }
}

/// The person the session belongs to, in the organization they work in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub account_id: AccountId,
    pub username: String,
    pub email: Option<String>,
    pub organization: MyOrganization,
    /// The others they may switch to (E18-3, D106): never one that expelled
    /// them.
    pub others: Vec<MyOrganization>,
}

/// What is on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// Finding out whether this browser has a session.
    Starting,
    Login(LoginForm),
    /// The questions before founding or opening the workspace (E11-4).
    Questions(Box<Questions>),
    /// Found, sign up or a one-time code (D36).
    Entry(EntryForm),
    Projects(ProjectList),
    Project(ProjectView),
    Account(Box<AccountPage>),
    Organization(Box<OrganizationPage>),
    Plugins(Box<PluginsPage>),
    /// Signed in, but out of the only organization: expelled (E1-7, D32) or
    /// gone on their own (E18-9). `None` when it is not known which one.
    NotInOrganization {
        departure: Option<Departure>,
    },
}

/// Names one attempt of a call. The calls run at the same time and their
/// answers may arrive in any order, so an answer only counts while its
/// attempt is still the one the screen waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticket(u64);

/// Something the person did, or the answer to a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Go somewhere: a link, the back button, an address typed by hand.
    Navigate(Route),

    // Found, sign up, one-time code (E1-1, E1-2, E1-6).
    EntryChanged(EntryField, String),
    EntrySubmitted,

    // The questions of the first launch and the page «Plugins» (E11-4).
    UseChosen(WorkspaceUse),
    PluginToggled(String),
    QuestionsAnswered,
    /// «Atrás» in the questions and in the form after them.
    SetupBackPressed,
    RetryPluginsPressed,
    SavePluginsPressed,
    /// The data of a plugin out of the choice (E11-2): asked, taken back
    /// and confirmed.
    ErasePluginDataPressed(String),
    ErasePluginDataCancelled,
    ErasePluginDataConfirmed,

    // The person's menu (E1-3).
    LogOutPressed,

    // «Mi cuenta» (E1-3, E1-4).
    CloseSessionPressed(SessionId),
    PasswordTyped(PasswordField, String),
    ChangePasswordPressed,
    /// «Desactivar mi cuenta» (E1-10): opens its window, confirmed with
    /// [`Msg::DialogConfirmed`].
    DeactivateAccountPressed,
    DeactivationPasswordTyped(String),

    // Connecting an assistant, in «Mi cuenta» (E1-12, E14-7).
    /// From where the plugins are chosen: to that section.
    ConnectAssistantPressed,
    TokenNameTyped(String),
    TokenAccessChosen(AccessLevel),
    CreateTokenPressed,
    RevokeTokenPressed(String),

    // What arrives by email, in «Mi cuenta» (E15-3).
    EmailsWanted(bool),
    EmailLanguageChosen(Language),

    // «Organización» (E1-5 to E1-8).
    MemberFilterChosen(MemberFilter),
    ExpelPressed(String),
    ReadmitPressed(String),
    /// Appoint or remove an admin, or step down: the role asked for (E18-4).
    OrganizationRolePressed(String, OrganizationRole),
    /// «Administrar» on a project of the organization (E3-4).
    AdministerProjectPressed(ProjectId),
    /// «Reintentar» on the projects of the organization.
    RetryOrganizationProjectsPressed,
    /// «Transferir la propiedad» on a person's row (E18-5).
    TransferOwnershipPressed(String),
    /// «Cancelar» on the pending transfer.
    CancelOwnershipPressed,
    AcceptOwnershipPressed,
    RejectOwnershipPressed,
    /// «Reintentar» on an offer that could not be read.
    RetryOwnershipPressed,
    ResetCodePressed(String),
    RegenerateTeamCodePressed,
    /// «Cambiar nombre» of the organization (E18-8).
    RenameOrganizationPressed,
    /// «Salir de la organización» (E18-9), confirmed with
    /// [`Msg::DialogConfirmed`].
    LeaveOrganizationPressed,
    OrganizationNameChanged(String),
    CopyPressed(CopyTarget),

    // The members of a project (E3-1, E3-2, E3-5).
    AddMemberPressed,
    CandidateChosen(AccountId),
    NewMemberRoleChosen(ProjectRole),
    RoleChosen(AccountId, ProjectRole),
    RemoveMemberPressed(AccountId),
    RegenerateProjectCodePressed,

    // Changing and deleting a project (E2-3, E2-4).
    EditProjectPressed,
    /// «Reglas» (E2-6).
    ProjectRulesPressed,
    ProjectRuleToggled(ProjectRule),
    ProjectNameTyped(String),
    ProjectKeyTyped(String),
    ProjectDescriptionTyped(String),
    DeleteProjectPressed,
    /// The key typed to confirm that the project is deleted.
    DeletedKeyTyped(String),

    // The board of a project, where its admin configures the workflow
    // (E5-1, D39).
    ColumnMenuOpened(StatusId),
    ColumnMenuClosed,
    AddStatusPressed,
    NewStatusNameTyped(String),
    NewStatusGroupChosen(StatusGroup),
    NewStatusSubmitted,
    NewStatusCancelled,
    RenamePressed(StatusId),
    RenameTyped(String),
    RenameSaved,
    RenameCancelled,
    /// A column dropped before another one, or at the end (`None`).
    ColumnDropped {
        status: StatusId,
        before: Option<StatusId>,
    },
    MoveLeftPressed(StatusId),
    MoveRightPressed(StatusId),
    GroupChosen(StatusId, StatusGroup),
    MakeDefaultDonePressed(StatusId),
    RemoveColumnPressed(StatusId),
    /// A status chosen in the menu of a column of several (E5-5, D98).
    ColumnStatusMenuOpened(StatusId),
    /// «Columnas» on the board (E5-5).
    BoardColumnsPressed,
    /// The status goes to the end of that column of the draft, by position.
    BoardColumnStatusMoved {
        status: StatusId,
        column: usize,
    },
    /// The status goes to a column of its own.
    BoardColumnStatusSeparated(StatusId),
    /// The status goes one place up in its column.
    BoardColumnStatusRaised(StatusId),
    /// The name typed for the column that has the status.
    BoardColumnNamed(StatusId, String),
    /// The limit typed for the column that has the status (E5-2).
    BoardColumnLimitTyped(StatusId, String),
    BoardColumnsSaved,
    /// «Cambiar», next to how the board works (E5-3, D100): the dialog,
    /// confirmed with [`Msg::DialogConfirmed`].
    BoardModePressed,
    /// The issues on the board (E4-1, D44).
    RetryIssuesPressed,
    /// «Sprint activo» or «Todas» above the board (E6-2, D55).
    BoardScopeChosen(BoardScope),
    /// The board shows this active sprint (E2-6).
    BoardSprintChosen(String),
    NewIssuePressed,
    NewIssueTypeChosen(IssueType),
    NewIssueTitleTyped(String),
    NewIssueDescriptionTyped(String),
    NewIssueParentChosen(Option<IssueId>),
    NewIssueSubmitted,
    NewIssueCancelled,
    /// The panel of an issue (E4-2): open it, close it, or edit it.
    IssueOpened(IssueId),
    IssuePanelClosed,
    IssueEditPressed,
    IssueEditCancelled,
    IssueTitleTyped(String),
    IssueDescriptionTyped(String),
    IssueAssigneeChosen(Option<AccountId>),
    IssuePriorityChosen(Option<Priority>),
    IssuePointsTyped(String),
    IssueParentChosen(Option<IssueId>),
    IssueLabelsTyped(String),
    IssueStartDateTyped(String),
    IssueDueDateTyped(String),
    /// The sprint chosen in the edit form (E6-2, D55); none is the backlog.
    IssueSprintChosen(Option<String>),
    /// The version chosen in the edit form (E7-1, D84), or none.
    IssueVersionChosen(Option<String>),
    /// An issue added to the ones that must be done before (E4-9, D78).
    IssueBlockerAdded(IssueId),
    IssueBlockerRemoved(IssueId),
    IssueEditSubmitted,
    /// A status chosen in the selector of the panel (E4-3).
    IssueStatusChosen(StatusId),
    /// A card dropped on the board (E5-4, D54): in the column `to`, in the
    /// gap `gap` among its cards, counted without the one dragged (0 is
    /// above the first one).
    CardDropped {
        issue: IssueId,
        to: StatusId,
        gap: usize,
    },
    /// «Subir» and «Bajar» in the panel of an issue (E5-4, D54).
    MoveUpPressed,
    MoveDownPressed,
    /// A row dropped in the backlog view (E6-4, D57): in the gap `gap`
    /// among the rows of its own section, counted without the one dragged
    /// (0 is above the first one).
    BacklogRowDropped {
        issue: IssueId,
        gap: usize,
    },
    /// An epic, «Todas» or «Sin épica» in the backlog view (E6-4, D95).
    BacklogEpicChosen(EpicFilter),
    /// «Subir» and «Bajar» of a row of the backlog view (E6-4, D57).
    BacklogMoveUpPressed(IssueId),
    BacklogMoveDownPressed(IssueId),
    /// How much detail the timeline shows (E7-3, D77).
    TimelineZoomChosen(Zoom),
    /// The children of a row of the timeline, shown or hidden.
    TimelineRowToggled(IssueId),
    /// «Ocultar lo terminado» in the timeline.
    TimelineDoneToggled,
    /// A bar of the timeline moved, stretched or drawn: the days it takes
    /// now, both included.
    BarDropped {
        issue: IssueId,
        start: Day,
        due: Day,
    },
    /// «Eliminar» in the panel, its confirmation and its cancel (E4-8).
    IssueDeletePressed,
    IssueDeleteConfirmed,
    IssueDeleteCancelled,
    /// The comments of the issue in its panel (E4-4, D49).
    IssueCommentTyped(String),
    IssueCommentSubmitted,
    RetryCommentsPressed,
    /// A file chosen and read, for the issue whose panel was open when it
    /// was chosen (E4-6, D82).
    AttachmentChosen(IssueId, String, FileContent),
    /// A chosen file that will not be sent.
    AttachmentRefused(IssueId, IssueAttachmentNotice),
    RetryAttachmentsPressed,
    /// «Quitar» in a file, still to be confirmed.
    AttachmentRemovePressed(String),
    AttachmentRemoveCancelled,
    AttachmentRemoveConfirmed,
    /// Watch preferences and the history of the open issue (E4-7, D50).
    IssueWatchToggled,
    RetryWatchersPressed,

    // GitHub (E12).
    RepositoryNameTyped(String),
    RepositoryTokenTyped(String),
    ConnectRepositoryPressed,
    SyncRepositoryPressed(String),
    /// «Desconectar» in a repository, still to be confirmed.
    DisconnectRepositoryPressed(String),
    DisconnectRepositoryCancelled,
    DisconnectRepositoryConfirmed,
    RetryIssueGitHubPressed,

    /// The switch of a plugin in the project (E11-3).
    ProjectPluginToggled(String),

    // The AI (E14).
    AiKeyTyped(String),
    AiProviderChosen(String),
    AiModelChosen(String),
    /// «Ajustes» of its connection, or their «Cancelar».
    ConfigureAiPressed(bool),
    SaveAiPressed,
    /// «Desconectar», still to be confirmed.
    DisconnectAiPressed,
    DisconnectAiCancelled,
    DisconnectAiConfirmed,
    AiQuestionTyped(String),
    AskAiPressed,
    /// One of the questions offered, already written, from the tab or from
    /// the panel of an issue.
    AskAiAbout(String),
    ForgetConversationPressed,
    /// «Crear» in an idea: its answer, and its place there.
    CreateIdeaPressed(usize, usize),
    IssuePanelTabSelected(IssuePanelTab),
    /// «Reintentar» on the activity of the project (E10-2).
    RetryActivityPressed,
    /// «Cargar más» under the activity: its next page.
    LoadMoreActivityPressed,
    /// «Reintentar» on the reports of the project (E10-1).
    RetryReportsPressed,
    /// The sprint whose burndown to see, by its identifier.
    ReportedSprintChosen(String),
    /// Seeing the reports in points or in issues.
    MeasureChosen(Measure),
    RetryIssueHistoryPressed,
    /// «Cargar más» under the history: its next page (D50).
    LoadMoreHistoryPressed,
    /// «Terminar de quitar» on a column being removed (D42).
    FinishRemovalPressed(StatusId),
    /// The wait of a `Command::Wait` is over.
    Waited(Ticket),

    /// «Reintentar» on a code to share that could not be loaded.
    ReloadCodePressed,

    /// The main button of the open dialog: confirm, generate, add.
    DialogConfirmed,

    /// The language selector (E13-5).
    LanguageChosen(Language),

    // Sign in (E1-3).
    UsernameChanged(String),
    PasswordChanged(String),
    LogInPressed,
    /// «Reactivar y entrar» (E1-10).
    ReactivatePressed,

    // My projects (E2-2).
    FilterChosen(RoleFilter),
    RetryPressed,
    OpenPressed(ProjectId),
    BackToLastOpenedPressed,

    /// The person's menu was opened: its organizations are read again
    /// (E18-3).
    PersonMenuOpened,
    MeRefreshed(Ticket, Result<Me, GatewayError>),
    /// The organization that has the project of the address, if any (E18-3).
    ProjectFound(Ticket, Result<Option<OrganizationId>, GatewayError>),
    /// An organization of the person's menu (E18-3).
    OrganizationChosen(OrganizationId),
    // Join another organization (E18-2).
    JoinOrganizationPressed,
    JoinOrganizationCodeChanged(String),
    JoinOrganizationSubmitted,
    JoinOrganizationClosed,
    // Found one's own (E18-1).
    FoundOrganizationPressed,
    FoundOrganizationNameChanged(String),
    FoundOrganizationSubmitted,
    FoundOrganizationClosed,
    FoundedAnother(Ticket, Result<NamedOrganization, GatewayError>),

    // Join with a code (E3-5).
    JoinPressed,
    JoinCodeChanged(String),
    JoinSubmitted,

    // Create a project (E2-1).
    CreatePressed,
    CreateNameChanged(String),
    CreateKeyChanged(String),
    CreateTemplateChosen(ProjectTemplate),
    CreateSubmitted,

    /// Cancel, the close button or Escape on a dialog.
    DialogClosed,

    // Answers.
    ServerLoaded(Result<ServerInfo, GatewayError>),
    Founded(Ticket, Result<(), GatewayError>),
    WorkspaceOpened(Ticket, Result<(), GatewayError>),
    CatalogueLoaded(Ticket, Result<Vec<PluginInfo>, GatewayError>),
    PluginsLoaded(
        Ticket,
        Result<(Vec<PluginInfo>, OrganizationPlugins), GatewayError>,
    ),
    PluginsSaved(Ticket, Result<SavedPlugins, GatewayError>),
    /// «Descargar» or «Reintentar» of a plugin (E11-5).
    DownloadPluginPressed(String),
    PluginDownloaded(Ticket, Result<(), GatewayError>),
    KeptPluginsLoaded(Ticket, Result<OrganizationPlugins, GatewayError>),
    PluginDataErased(Ticket, Result<(), GatewayError>),
    /// The person looks at the bell (E9-2).
    BellOpened,
    BellLoaded(Ticket, Result<Option<Vec<Notification>>, GatewayError>),
    /// How many are unread in each organization (E9-3).
    UnreadLoaded(Ticket, Result<Vec<(OrganizationId, usize)>, GatewayError>),
    /// Goes to the issue of a notification, and marks it as read.
    NotificationPressed(String),
    MarkAllReadPressed,
    NotificationsRead(Ticket, Result<(), GatewayError>),
    Registered(Ticket, Result<(), GatewayError>),
    PasswordReset(Ticket, Result<(), GatewayError>),
    LoggedOut(Ticket, Result<(), GatewayError>),
    SessionsLoaded(Ticket, Result<Vec<SessionInfo>, GatewayError>),
    SessionClosed(Ticket, Result<(), GatewayError>),
    PasswordSaved(Ticket, Result<(), GatewayError>),
    AccountDeactivated(Ticket, Result<(), GatewayError>),
    EmailsLoaded(Ticket, Result<EmailSettings, GatewayError>),
    EmailsSaved(Ticket, Result<(), GatewayError>),
    AccessTokensLoaded(Ticket, Result<AccessTokens, GatewayError>),
    AccessTokenCreated(Ticket, Result<NewAccessToken, GatewayError>),
    AccessTokenRevoked(Ticket, Result<(), GatewayError>),
    MembersLoaded(Ticket, Result<Vec<OrganizationMember>, GatewayError>),
    TeamCodeLoaded(Ticket, Result<String, GatewayError>),
    OrganizationRenamed(Ticket, Result<NamedOrganization, GatewayError>),
    /// The projects where the person is the only admin (E18-9).
    SoleAdminProjectsLoaded(Ticket, Result<Vec<NamedProject>, GatewayError>),
    OrganizationLeft(Ticket, OrganizationId, Result<(), GatewayError>),
    TeamCodeRegenerated(Ticket, Result<String, GatewayError>),
    ResetCodeIssued(Ticket, Result<IssuedResetCode, GatewayError>),
    Expelled(Ticket, Result<(), GatewayError>),
    Readmitted(Ticket, Result<(), GatewayError>),
    OrganizationRoleChanged(Ticket, Result<(), GatewayError>),
    OrganizationProjectsLoaded(Ticket, Result<Vec<OrganizationProject>, GatewayError>),
    ProjectAdministered(Ticket, Result<(), GatewayError>),
    OwnershipTransferLoaded(Ticket, Result<Option<OwnershipTransfer>, GatewayError>),
    /// Offered, cancelled, accepted or rejected.
    OwnershipAnswered(Ticket, Result<(), GatewayError>),
    /// What was copied, and whether it reached the clipboard.
    Copied(CopyTarget, String, bool),
    ProjectMembersLoaded(
        Ticket,
        Result<(Vec<ProjectMembership>, Vec<OrganizationMember>), GatewayError>,
    ),
    ProjectCodeLoaded(Ticket, Result<String, GatewayError>),
    ProjectCodeRegenerated(Ticket, Result<String, GatewayError>),
    ProjectEdited(Ticket, Result<OpenedProject, GatewayError>),
    ProjectDeleted(Ticket, Result<(), GatewayError>),
    MemberAdded(Ticket, Result<(), GatewayError>),
    RoleSaved(Ticket, Result<(), GatewayError>),
    MemberRemoved(Ticket, Result<(), GatewayError>),
    LoggedIn(Ticket, Result<(), GatewayError>),
    /// With the organization the browser remembers for that account (E18-3).
    MeLoaded(Ticket, Result<Me, GatewayError>, Option<OrganizationId>),
    LastOpenedLoaded(Option<ProjectId>),
    ProjectsLoaded(Ticket, Result<Vec<ProjectSummary>, GatewayError>),
    ProjectOpened(Ticket, Result<OpenedProject, GatewayError>),
    Joined(Ticket, Result<OpenedProject, GatewayError>),
    JoinedOrganization(Ticket, Result<NamedOrganization, GatewayError>),
    Created(Ticket, Result<ProjectId, GatewayError>),
    WorkflowLoaded(Ticket, Result<Workflow, GatewayError>),
    WorkflowChanged(Ticket, Result<Workflow, GatewayError>),
    IssuesLoaded(Ticket, Result<Vec<BoardIssue>, GatewayError>),
    IssueCreated(Ticket, Result<BoardIssue, GatewayError>),
    IssueEdited(Ticket, Result<BoardIssue, GatewayError>),
    IssueMoved(Ticket, Result<BoardIssue, GatewayError>),
    IssueDeleted(Ticket, Result<(), GatewayError>),
    IssueCommentsLoaded(Ticket, Result<Vec<IssueComment>, GatewayError>),
    IssueCommentAdded(Ticket, Result<IssueComment, GatewayError>),
    AttachmentsLoaded(Ticket, Result<Vec<IssueAttachment>, GatewayError>),
    FileAttached(Ticket, Result<IssueAttachment, GatewayError>),
    AttachmentRemoved(Ticket, Result<(), GatewayError>),
    GitHubLoaded(Ticket, Result<ProjectGitHub, GatewayError>),
    RepositoryConnected(Ticket, Result<GitHubRepository, GatewayError>),
    RepositoryDisconnected(Ticket, Result<(), GatewayError>),
    RepositorySynced(Ticket, Result<GitHubRepository, GatewayError>),
    IssueGitHubLoaded(Ticket, Result<IssueGitHub, GatewayError>),
    ProjectPluginsLoaded(Ticket, Result<Vec<ProjectPlugin>, GatewayError>),
    ProjectPluginTurned(Ticket, Result<Vec<ProjectPlugin>, GatewayError>),
    AiLoaded(Ticket, Result<ProjectAi, GatewayError>),
    AiConnected(Ticket, Result<ProjectAi, GatewayError>),
    AiDisconnected(Ticket, Result<(), GatewayError>),
    AiAnswered(Ticket, Result<AiReply, GatewayError>),
    IdeaCreated(Ticket, ProjectId, Result<BoardIssue, GatewayError>),
    IssueWatchersLoaded(Ticket, Result<Vec<IssueWatcher>, GatewayError>),
    IssueWatchSaved(Ticket, Result<(), GatewayError>),
    ActivityLoaded(Ticket, Result<ActivityPage, GatewayError>),
    ReportsLoaded(Ticket, Result<Reports, GatewayError>),
    IssueHistoryLoaded(Ticket, Result<IssueHistoryPage, GatewayError>),
    SprintsLoaded(Ticket, Result<Vec<Sprint>, GatewayError>),
    SprintCreated(Ticket, Result<Sprint, GatewayError>),
    SprintEdited(Ticket, Result<Sprint, GatewayError>),
    SprintStarted(Ticket, Result<Sprint, GatewayError>),
    /// Closing the active sprint (E6-3, D56): «Cerrar» on it, where its
    /// unfinished issues go, the confirmation and its cancel, and the answer.
    CloseSprintPressed(String),
    SprintCloseDestinationChosen(Option<String>),
    SprintCloseConfirmed,
    SprintCloseCancelled,
    SprintClosed(Ticket, Result<Sprint, GatewayError>),
    // The versions of a project (E7-1, D84).
    RetryVersionsPressed,
    NewVersionPressed,
    EditVersionPressed(String),
    VersionNameTyped(String),
    VersionDescriptionTyped(String),
    VersionDateTyped(String),
    /// The browser holds a date it could not read: nothing is sent.
    VersionDateUnreadable,
    VersionSubmitted,
    VersionDialogClosed,
    VersionsLoaded(Ticket, Result<Vec<Version>, GatewayError>),
    /// A version created or edited.
    VersionSaved(Ticket, Result<Version, GatewayError>),
    /// «Publicar» on a version, where its open issues go, and the
    /// confirmation.
    ReleaseVersionPressed(String),
    ReleaseDestinationChosen(Option<String>),
    ReleaseConfirmed,
    ReleaseCancelled,
    VersionReleased(Ticket, Result<Version, GatewayError>),
    /// «Notas» on a version (E7-2, D85).
    ReleaseNotesPressed(String),
    RetryReleaseNotesPressed,
    /// The notes on screen, as Markdown in the language of the page.
    CopyReleaseNotesPressed(String),
    ReleaseNotesClosed,
    // The sprints of a project (E6-1).
    RetrySprintsPressed,
    NewSprintPressed,
    EditSprintPressed(String),
    StartSprintPressed(String),
    SprintStartConfirmed,
    SprintStartCancelled,
    SprintNameTyped(String),
    SprintGoalTyped(String),
    SprintStartDateTyped(String),
    SprintEndDateTyped(String),
    SprintSubmitted,
    /// The browser could not read a date typed in the dialog, so nothing is
    /// sent: an empty value would clear the date (E6-1).
    SprintDateUnreadable,
    SprintDialogClosed,

    // The list of a project (E8-1 to E8-3).
    QueryTyped(String),
    /// «Buscar», or Enter in the field.
    QuerySubmitted,
    /// An example of «Cómo buscar»: it runs.
    QueryExampleChosen(String),
    SearchRetryPressed,
    Searched(Ticket, Result<SearchResult, GatewayError>),
    MoreRowsPressed,
    ColumnsPressed,
    ColumnsClosed,
    ColumnToggled(Column),
    /// «Bajar» (`true`) or «Subir» (`false`) a column shown.
    ColumnMoved(Column, bool),
    RetryFiltersPressed,
    FiltersLoaded(Ticket, Result<Vec<SavedFilter>, GatewayError>),
    SavedFilterChosen(String),
    /// «Guardar filtro» or «Guardar como nuevo».
    NewFilterPressed,
    /// Rename or share the filter chosen.
    EditFilterPressed,
    FilterNameTyped(String),
    FilterSharedToggled,
    FilterFormSubmitted,
    FilterFormClosed,
    /// «Guardar cambios» of the query and the columns.
    SaveFilterChangesPressed,
    DeleteFilterPressed,
    DeleteFilterConfirmed,
    DeleteFilterCancelled,
    FilterSaved(Ticket, Result<SavedFilter, GatewayError>),
    FilterDeleted(Ticket, Result<(), GatewayError>),

    // Changing and deleting many issues at once (E8-4).
    /// The checkbox of a row.
    RowSelectionToggled(IssueId),
    /// The checkbox of the header: the rows drawn, or none of them.
    DrawnSelectionToggled,
    /// «Seleccionar las N de la consulta».
    FoundSelectionPressed,
    SelectionCleared,
    BulkChangePressed,
    BulkDeletePressed,
    BulkDialogClosed,
    BulkStatusChosen(Option<StatusId>),
    /// Here and below, `None` is «No cambiar» and `Some(None)` empties.
    BulkAssigneeChosen(Option<Option<AccountId>>),
    BulkPriorityChosen(Option<Option<Priority>>),
    BulkSprintChosen(Option<Option<String>>),
    BulkVersionChosen(Option<Option<String>>),
    BulkLabelsAddedTyped(String),
    BulkLabelsRemovedTyped(String),
    BulkChangeSubmitted,
    BulkDeleteConfirmed,
    BulkChanged(Ticket, Result<ChangedIssues, GatewayError>),
    BulkDeleted(Ticket, Result<DeletedIssues, GatewayError>),
    /// «Exportar» in the list (E8-5).
    ExportPressed,
    ExportSeparatorChosen(Separator),
    ExportConfirmed,
    ExportClosed,
    Exported(Ticket, Result<FileContent, GatewayError>),
    /// «Importar» in the list (E8-5).
    ImportPressed,
    ImportClosed,
    /// The file chosen, with its name.
    ImportFileChosen(String, FileContent),
    /// The browser did not hand the file over: too big or unreadable.
    ImportFileRefused(ImportError),
    ImportAnotherPressed,
    ImportStatusesToggled,
    ImportLookRetried,
    ImportConfirmed,
    ImportLooked(Ticket, Result<ImportPreview, GatewayError>),
    Imported(Ticket, Result<ImportReport, GatewayError>),
}

impl Msg {
    /// A step the person takes from one page to another, which the address
    /// bar keeps as a new entry of the history. Everything else, such as a
    /// redirection or the answer to a call, only corrects the address.
    pub fn is_step(&self) -> bool {
        matches!(
            self,
            Self::Navigate(_)
                | Self::ConnectAssistantPressed
                | Self::OpenPressed(_)
                | Self::BackToLastOpenedPressed
                | Self::NotificationPressed(_)
                | Self::OrganizationChosen(_)
                // From an issue it leads to another tab.
                | Self::AskAiAbout(_)
                | Self::Created(_, Ok(_))
        )
    }
}

/// Something to carry out outside the state: a call or the browser storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    LoadServer,
    Found(Ticket, NewOrganization),
    OpenWorkspace(Ticket, NewWorkspace),
    LoadCatalogue(Ticket),
    LoadPlugins(Ticket, OrganizationId),
    SavePlugins(Ticket, OrganizationId, PluginChoice),
    /// Which plugins out of the choice keep data, after saving it.
    LoadKeptPlugins(Ticket, OrganizationId),
    ErasePluginData(Ticket, OrganizationId, String),
    /// The program of a chosen plugin (E11-5).
    DownloadPlugin(Ticket, OrganizationId, String),
    LoadBell(Ticket, OrganizationId),
    LoadUnread(Ticket),
    MarkNotificationsRead(Ticket, OrganizationId, Vec<String>),
    Register(Ticket, NewAccount),
    CompletePasswordReset {
        ticket: Ticket,
        code: String,
        password: String,
    },
    LogIn {
        ticket: Ticket,
        username: String,
        password: String,
        device: Option<String>,
        /// The person asked to reactivate the account first (E1-10).
        reactivates: bool,
    },
    LogOut(Ticket),
    LoadSessions(Ticket),
    CloseSession(Ticket, SessionId),
    LoadEmails(Ticket, OrganizationId),
    SaveEmails {
        ticket: Ticket,
        organization: OrganizationId,
        wanted: bool,
        language: Language,
    },
    LoadAccessTokens(Ticket, OrganizationId),
    CreateAccessToken {
        ticket: Ticket,
        organization: OrganizationId,
        name: String,
        access: AccessLevel,
    },
    RevokeAccessToken(Ticket, OrganizationId, String),
    ChangePassword {
        ticket: Ticket,
        current: String,
        new: String,
    },
    DeactivateAccount {
        ticket: Ticket,
        password: String,
    },
    LoadMembers(Ticket, OrganizationId),
    LoadTeamCode(Ticket, OrganizationId),
    /// `seen` is the name on screen when the window opened (E18-8, D108).
    RenameOrganization {
        ticket: Ticket,
        organization: OrganizationId,
        name: String,
        seen: String,
    },
    /// The projects of the organization where the account is the only admin
    /// who can act (E18-9).
    LoadSoleAdminProjects(Ticket, OrganizationId, AccountId),
    LeaveOrganization(Ticket, OrganizationId),
    RegenerateTeamCode(Ticket, OrganizationId),
    IssueResetCode(Ticket, OrganizationId, String),
    Expel(Ticket, OrganizationId, String),
    Readmit(Ticket, OrganizationId, String),
    ChangeOrganizationRole(Ticket, OrganizationId, String, OrganizationRole),
    LoadOrganizationProjects(Ticket, OrganizationId),
    AdministerProject(Ticket, OrganizationId, ProjectId),
    LoadOwnershipTransfer(Ticket, OrganizationId),
    OfferOwnership(Ticket, OrganizationId, String),
    CancelOwnershipTransfer(Ticket, OrganizationId, OwnershipTransferId),
    AcceptOwnership(Ticket, OrganizationId, OwnershipTransferId),
    RejectOwnership(Ticket, OrganizationId, OwnershipTransferId),
    Copy(CopyTarget, String),
    LoadProjectMembers(Ticket, OrganizationId, ProjectId),
    LoadProjectCode(Ticket, OrganizationId, ProjectId),
    RegenerateProjectCode(Ticket, OrganizationId, ProjectId),
    EditProject(Ticket, OrganizationId, ProjectId, ProjectEdit),
    /// With the revision they were read with (E2-6).
    ChangeProjectRules(Ticket, OrganizationId, ProjectId, ProjectRules, u32),
    DeleteProject(Ticket, OrganizationId, ProjectId),
    AddProjectMember(Ticket, OrganizationId, ProjectId, ProjectMembership),
    ChangeProjectRole(Ticket, OrganizationId, ProjectId, ProjectMembership),
    RemoveProjectMember(Ticket, OrganizationId, ProjectId, AccountId),
    LoadMe(Ticket),
    LoadLastOpened {
        username: String,
        organization: OrganizationId,
    },
    /// The organizations of the person again, for their menu (E18-3).
    RefreshMe(Ticket),
    /// Which of these organizations has the project (E18-3): an address does
    /// not say it.
    FindProject(Ticket, Vec<OrganizationId>, ProjectId),
    /// The organization open from now on (E18-3).
    RememberOrganization {
        account: AccountId,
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
    JoinOrganization(Ticket, String),
    FoundAnother(Ticket, String),
    LoadWorkflow(Ticket, OrganizationId, ProjectId),
    ChangeWorkflow(Ticket, OrganizationId, ProjectId, WorkflowChange),
    LoadIssues(Ticket, OrganizationId, ProjectId),
    LoadVersions(Ticket, OrganizationId, ProjectId),
    Search(Ticket, OrganizationId, ProjectId, String, Language),
    /// The issues of a query as a CSV file (E8-5).
    ExportIssues(
        Ticket,
        OrganizationId,
        ProjectId,
        String,
        Language,
        Separator,
    ),
    /// The shell keeps the exported file: a download of the browser, or in
    /// the desktop the same request again, which it saves.
    SaveExport {
        name: String,
        content: FileContent,
        organization: OrganizationId,
        project: ProjectId,
        query: String,
        language: Language,
        separator: Separator,
    },
    /// Looks at a file without creating anything, and then creates (E8-5).
    PreviewImport(Ticket, OrganizationId, ProjectId, FileContent, bool),
    ImportIssues(Ticket, OrganizationId, ProjectId, FileContent, bool),
    LoadFilters(Ticket, OrganizationId, ProjectId, Language),
    SaveFilter(Ticket, OrganizationId, ProjectId, FilterDraft, Language),
    /// With the filter and the revision it is edited from.
    EditFilter(
        Ticket,
        OrganizationId,
        ProjectId,
        String,
        u64,
        FilterDraft,
        Language,
    ),
    DeleteFilter(Ticket, OrganizationId, ProjectId, String),
    ChangeIssues(
        Ticket,
        OrganizationId,
        ProjectId,
        Vec<IssueId>,
        IssuesChange,
    ),
    DeleteIssues(Ticket, OrganizationId, ProjectId, Vec<IssueId>),
    CreateVersion(Ticket, OrganizationId, ProjectId, VersionDraft),
    /// The version, the revision it is edited from, and what it becomes.
    EditVersion(Ticket, OrganizationId, ProjectId, String, u64, VersionDraft),
    /// The version, its revision, and where its open issues go (D84).
    ReleaseVersion(
        Ticket,
        OrganizationId,
        ProjectId,
        String,
        u64,
        Option<String>,
    ),
    LoadSprints(Ticket, OrganizationId, ProjectId),
    CreateSprint(Ticket, OrganizationId, ProjectId, NewSprint),
    EditSprint(Ticket, OrganizationId, ProjectId, String, SprintEdit),
    StartSprint(Ticket, OrganizationId, ProjectId, String, u64),
    /// The sprint, its revision, and where its unfinished issues go (E6-3).
    CloseSprint(
        Ticket,
        OrganizationId,
        ProjectId,
        String,
        u64,
        Option<String>,
    ),
    CreateIssue(Ticket, OrganizationId, ProjectId, NewIssue),
    EditIssue(Ticket, OrganizationId, ProjectId, IssueId, IssueEdit),
    /// Moves the issue from the first status to the second, placed as the
    /// next field says (E4-3, E5-4); the last is the status of the
    /// neighbour when it is another one (E5-5, D98).
    MoveIssue(
        Ticket,
        OrganizationId,
        ProjectId,
        IssueId,
        StatusId,
        StatusId,
        Placement,
        Option<StatusId>,
    ),
    /// Orders the issue in the backlog view, next to an issue of its own
    /// section (E6-4, D57); answered with [`Msg::IssueMoved`]. The last is
    /// the sprint of the neighbour when it is another one (E5-3, D100).
    RankIssue(
        Ticket,
        OrganizationId,
        ProjectId,
        IssueId,
        Placement,
        Option<Option<String>>,
    ),
    /// Deletes the issue (E4-8).
    /// With how many subtasks the person was told would go too (E2-6).
    DeleteIssue(Ticket, OrganizationId, ProjectId, IssueId, usize),
    /// Reads the comments of an issue (E4-4, D49).
    LoadIssueComments(Ticket, OrganizationId, ProjectId, IssueId),
    /// Writes a comment of an issue (E4-4, D49).
    AddIssueComment(Ticket, OrganizationId, ProjectId, IssueId, String),
    /// Reads the files of an issue, without their content (E4-6, D82).
    LoadAttachments(Ticket, OrganizationId, ProjectId, IssueId),
    AttachFile {
        ticket: Ticket,
        organization: OrganizationId,
        project: ProjectId,
        issue: IssueId,
        name: String,
        content: FileContent,
    },
    RemoveAttachment(Ticket, OrganizationId, ProjectId, IssueId, String),
    LoadGitHub(Ticket, OrganizationId, ProjectId),
    ConnectRepository {
        ticket: Ticket,
        organization: OrganizationId,
        project: ProjectId,
        name: String,
        token: String,
    },
    DisconnectRepository(Ticket, OrganizationId, ProjectId, String),
    SyncRepository(Ticket, OrganizationId, ProjectId, String),
    LoadIssueGitHub(Ticket, OrganizationId, ProjectId, IssueId),
    LoadProjectPlugins(Ticket, OrganizationId, ProjectId),
    /// Turns a plugin on or off in the project (E11-3).
    TurnProjectPlugin(Ticket, OrganizationId, ProjectId, String, bool),
    LoadAi(Ticket, OrganizationId, ProjectId),
    ConnectAi {
        ticket: Ticket,
        organization: OrganizationId,
        provider: String,
        /// Without it, the one it has stays.
        key: Option<String>,
        model: String,
    },
    DisconnectAi(Ticket, OrganizationId),
    /// What was said, which ends with the question (E14-4).
    AskAi(Ticket, OrganizationId, ProjectId, Vec<AiTurn>),
    /// Creates the issue of an idea of the model (E14-1).
    CreateIdea(Ticket, OrganizationId, ProjectId, NewIssue),
    /// Reads the watchers of the issue (E4-7, D50).
    LoadIssueWatchers(Ticket, OrganizationId, ProjectId, IssueId),
    /// Changes the current account's watch preference (E4-7, D50).
    WatchIssue(Ticket, OrganizationId, ProjectId, IssueId),
    UnwatchIssue(Ticket, OrganizationId, ProjectId, IssueId),
    /// Reads the history only when its tab is opened (E4-7, D50).
    /// With the cursor of the page after the loaded ones (D50).
    /// A page of the activity (E10-2): the first, or the one after a
    /// cursor.
    LoadActivity(Ticket, OrganizationId, ProjectId, Option<String>),
    /// The reports of a project (E10-1), with the burndown of a sprint or of
    /// the one the server chooses.
    LoadReports(Ticket, OrganizationId, ProjectId, Option<String>),
    LoadIssueHistory(Ticket, OrganizationId, ProjectId, IssueId, Option<String>),
    /// Wait `millis` milliseconds, then send `Msg::Waited`. The shell does
    /// it: `perform` has no clock.
    Wait(Ticket, u32),
}

/// The state of the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    host: String,
    language: Language,
    /// What the browser is called, to tell the sessions apart (D36).
    device: Option<String>,
    /// Whether the server has an organization; unknown until it answers.
    founded: Option<bool>,
    /// The mode `GET /server` said; unknown until it answers (D63).
    mode: Option<Mode>,
    /// Local mode: whether the workspace is open.
    workspace_open: bool,
    /// What was answered at the beginning (E11-4), until it is saved.
    answers: Option<Questions>,
    saving_answers: Option<Ticket>,
    answers_not_saved: bool,
    /// The downloads of plugins on their way or that failed, by plugin: here
    /// and not in the page, so leaving it loses nothing (E11-5).
    downloads: BTreeMap<String, Download>,
    /// The server did not confirm the sign-out: the session is still open.
    sign_out_failed: bool,
    /// The code of a failure of the system last copied (E19-3), for its
    /// notice to say so.
    copied_failure: Option<RequestId>,
    /// The sign-out waiting for the server: another press waits for it.
    signing_out: Option<Ticket>,
    /// The closing of a session a sign-in left open while the screen shows
    /// nobody, waiting for the server.
    closing: Option<Ticket>,
    /// The ticket of the last sign-out the server confirmed: a sign-in sent
    /// before it is one the person meant to leave behind.
    signed_out_at: u64,
    /// A sign-in waiting for the sign-out above to be answered.
    held_sign_in: Option<Command>,
    /// The latest question of who is signed in, and whether a sign-in
    /// just set the session cookie: only its answer counts.
    loading_me: Option<(Ticket, bool)>,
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
    /// The changes of a workflow sent and not answered yet, with their
    /// project (E5-1): the answer of one sent from a page that was left
    /// still says the board of that project may have changed.
    sent_changes: Vec<(Ticket, ProjectId, WorkflowChange)>,
    /// The issues sent to be created and not answered yet, with their
    /// project (E4-1, D44), for the same reason.
    sent_issues: Vec<(Ticket, ProjectId)>,
    /// The edits of an issue sent and not answered yet, with their project
    /// (E4-2), for the same reason.
    sent_edits: Vec<(Ticket, ProjectId)>,
    /// The moves of issues on their way, with their project (E4-3).
    sent_moves: Vec<(Ticket, ProjectId)>,
    /// The deletions of issues on their way, with their project (E4-8).
    sent_deletes: Vec<(Ticket, ProjectId)>,
    /// The changes and deletions of many issues on their way (E8-4).
    sent_bulk: Vec<(Ticket, ProjectId)>,
    /// The imports on their way, their project and whether they create
    /// statuses (E8-5).
    sent_imports: Vec<(Ticket, ProjectId, bool)>,
    /// The sprints sent to be created or edited, with their project (E6-1).
    sent_sprints: Vec<(Ticket, ProjectId)>,
    /// The sprints sent to be started, with their project (E6-2).
    sent_sprint_starts: Vec<(Ticket, ProjectId)>,
    /// The versions created, edited or released on their way, and their
    /// project (E7-1).
    sent_versions: Vec<(Ticket, ProjectId)>,
    /// The closes of a sprint on their way, and their project (E6-3).
    sent_sprint_closes: Vec<(Ticket, ProjectId)>,
    bell: Bell,
    /// The unread ones of each organization of the person (E9-3).
    unread: UnreadPerOrganization,
    /// The transfer of the ownership (E18-5), of the screen on view.
    ownership: OwnershipPanel,
    /// The latest question of the organizations of the person's menu.
    refreshing_me: Option<Ticket>,
    /// The organization that was open and where the person no longer is,
    /// until they go to another page (E18-3, E18-9).
    no_longer_in: Option<Departure>,
    /// The window to join another organization (E18-2), if open.
    joining: Option<JoinOrganizationDialog>,
    /// The window to found an organization (E18-1), if open.
    founding: Option<FoundOrganizationDialog>,
    /// The server lets people found organizations (E18-1).
    may_found: bool,
    /// The organization the person has just founded, until they go to
    /// another page (E18-1).
    just_founded: Option<String>,
    /// The issue of the notification pressed, until its board has it (E9-2).
    issue_to_open: Option<IssueId>,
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
            device: None,
            founded: None,
            mode: None,
            workspace_open: false,
            answers: None,
            saving_answers: None,
            answers_not_saved: false,
            downloads: BTreeMap::new(),
            sign_out_failed: false,
            copied_failure: None,
            signing_out: None,
            closing: None,
            held_sign_in: None,
            signed_out_at: 0,
            loading_me: None,
            route,
            session: None,
            screen: Screen::Starting,
            joining: None,
            founding: None,
            may_found: false,
            just_founded: None,
            refreshing_me: None,
            no_longer_in: None,
            last_opened: None,
            opening: None,
            next_ticket: 0,
            session_began: 0,
            sent_changes: Vec::new(),
            sent_issues: Vec::new(),
            sent_edits: Vec::new(),
            sent_moves: Vec::new(),
            sent_deletes: Vec::new(),
            sent_bulk: Vec::new(),
            sent_imports: Vec::new(),
            sent_sprints: Vec::new(),
            sent_sprint_starts: Vec::new(),
            sent_sprint_closes: Vec::new(),
            sent_versions: Vec::new(),
            bell: Bell::default(),
            unread: UnreadPerOrganization::default(),
            ownership: OwnershipPanel::default(),
            issue_to_open: None,
        };
        (app, vec![Command::LoadServer])
    }

    /// Names the device this interface runs on (D36): the sessions of
    /// «Mi cuenta» carry its name.
    pub fn on_device(mut self, device: impl Into<String>) -> Self {
        self.device = Some(device.into());
        self
    }

    /// The name of the server, from the address the page is served from.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Whether the API runs inside the desktop (D63): what this says is hidden.
    pub fn is_local(&self) -> bool {
        self.mode == Some(Mode::Local)
    }

    /// In local mode the screens that need other people or a password do
    /// not exist (D63); on a server every route stays as it is.
    fn allowed(&self, route: Route) -> Route {
        if !self.is_local() {
            return route;
        }
        match route {
            Route::Account | Route::Organization => Route::Projects,
            Route::ProjectMembers(project) => Route::Project(project),
            Route::Login | Route::Register | Route::PasswordReset | Route::Setup
                if self.workspace_open =>
            {
                Route::Projects
            }
            other => other,
        }
    }

    /// The last «Cerrar sesión» was not confirmed by the server, so the
    /// session is still open here (D36).
    pub fn sign_out_failed(&self) -> bool {
        self.sign_out_failed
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

    /// Whether the code of this failure of the system was copied (E19-3).
    pub fn failure_code_copied(&self, id: RequestId) -> bool {
        self.copied_failure == Some(id)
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
        let mut commands = self.apply(msg);
        commands.extend(self.follow_list());
        self.note_moves_on_their_way();
        self.hold_sign_in(commands)
    }

    /// Tells the board open which moves of its project are on their way,
    /// wherever they were sent from: a panel closed or a page left still
    /// has its move unanswered, and only one goes at a time (E5-4, D54).
    fn note_moves_on_their_way(&mut self) {
        let began = self.session_began;
        let moves: Vec<(Ticket, ProjectId)> = self
            .sent_moves
            .iter()
            .filter(|(sent, _)| sent.0 > began)
            .cloned()
            .collect();
        if let Some(page) = self.project_page_mut() {
            let project = page.project.id.clone();
            page.board.moves_on_their_way = moves
                .into_iter()
                .filter(|(_, sent)| *sent == project)
                .map(|(ticket, _)| ticket)
                .collect();
        }
    }

    /// A sign-in sent while a sign-out waits for the server waits for it
    /// too: the answer of the sign-out clears the session cookie, and
    /// arriving last it would clear the one the sign-in just set.
    fn hold_sign_in(&mut self, commands: Vec<Command>) -> Vec<Command> {
        if self.closing.is_none() && self.signing_out.is_none() {
            return commands;
        }
        let (held, sent): (Vec<_>, Vec<_>) = commands
            .into_iter()
            .partition(|command| matches!(command, Command::LogIn { .. }));
        if let Some(command) = held.into_iter().last() {
            self.held_sign_in = Some(command);
        }
        sent
    }

    fn apply(&mut self, msg: Msg) -> Vec<Command> {
        match msg {
            Msg::Navigate(route) => {
                let route = self.allowed(route);
                self.sign_out_failed = false;
                self.answers_not_saved = false;
                self.no_longer_in = None;
                self.just_founded = None;
                self.issue_to_open = None;
                if let Some(commands) = self.switch_tab(&route) {
                    self.route = route;
                    return commands;
                }
                self.route = route;
                self.enter()
            }
            // Only the words change: the screen and what it holds stay,
            // and nothing is asked of the server (D35).
            Msg::LanguageChosen(language) if language == self.language => Vec::new(),
            Msg::LanguageChosen(language) => {
                self.language = language;
                let mut commands = vec![Command::RememberLanguage(language)];
                commands.extend(self.rewrite_list());
                commands
            }
            Msg::ServerLoaded(answer) => self.server_loaded(answer),
            Msg::EntryChanged(field, value) => self.entry_changed(field, value),
            Msg::EntrySubmitted => self.entry_submitted(),
            Msg::Founded(ticket, answer) | Msg::Registered(ticket, answer) => {
                self.account_created(ticket, answer)
            }
            Msg::WorkspaceOpened(ticket, answer) => self.workspace_opened(ticket, answer),
            Msg::UseChosen(workspace_use) => self.use_chosen(workspace_use),
            Msg::PluginToggled(id) => self.plugin_toggled(&id),
            Msg::QuestionsAnswered => self.questions_answered(),
            Msg::SetupBackPressed => self.setup_back(),
            Msg::RetryPluginsPressed => self.retry_plugins(),
            Msg::SavePluginsPressed => self.save_plugins(),
            Msg::CatalogueLoaded(ticket, answer) => self.catalogue_loaded(ticket, answer),
            Msg::PluginsLoaded(ticket, answer) => self.plugins_loaded(ticket, answer),
            Msg::PluginsSaved(ticket, answer) => self.plugins_saved(ticket, answer),
            Msg::DownloadPluginPressed(id) => self.download_pressed(&id),
            Msg::PluginDownloaded(ticket, answer) => self.plugin_downloaded(ticket, answer),
            Msg::KeptPluginsLoaded(ticket, answer) => self.kept_plugins_loaded(ticket, answer),
            Msg::ErasePluginDataPressed(id) => self.ask_erase_plugin_data(Some(id)),
            Msg::ErasePluginDataCancelled => self.ask_erase_plugin_data(None),
            Msg::ErasePluginDataConfirmed => self.erase_plugin_data(),
            Msg::PluginDataErased(ticket, answer) => self.plugin_data_erased(ticket, answer),
            Msg::BellOpened => self.load_bell(),
            Msg::BellLoaded(ticket, answer) => self.bell_loaded(ticket, answer),
            Msg::UnreadLoaded(ticket, answer) => self.unread_loaded(ticket, answer),
            Msg::NotificationPressed(id) => self.notification_pressed(&id),
            Msg::MarkAllReadPressed => self.mark_all_read(),
            Msg::NotificationsRead(ticket, answer) => self.notifications_read(ticket, answer),
            Msg::PasswordReset(ticket, answer) => self.password_reset(ticket, answer),
            Msg::LogOutPressed => self.log_out(),
            Msg::LoggedOut(ticket, answer) => self.signed_out(ticket, answer),
            Msg::ReloadCodePressed => self.reload_code(),
            Msg::SessionsLoaded(ticket, answer) => self.sessions_loaded(ticket, answer),
            Msg::CloseSessionPressed(session) => self.close_session(session),
            Msg::SessionClosed(ticket, answer) => self.session_closed(ticket, answer),
            Msg::ConnectAssistantPressed => {
                let commands = self.apply(Msg::Navigate(Route::Account));
                if let Some(page) = self.account_page_mut() {
                    page.assistant.wanted = true;
                }
                commands
            }
            Msg::TokenNameTyped(name) => self.token_name_typed(name),
            Msg::TokenAccessChosen(access) => {
                if let Screen::Account(page) = &mut self.screen {
                    page.assistant.access = access;
                }
                Vec::new()
            }
            Msg::EmailsWanted(wanted) => self.emails_wanted(wanted),
            Msg::EmailLanguageChosen(language) => self.email_language_chosen(language),
            Msg::EmailsLoaded(ticket, answer) => self.emails_loaded(ticket, answer),
            Msg::EmailsSaved(ticket, answer) => self.emails_saved(ticket, answer),
            Msg::CreateTokenPressed => self.create_access_token(),
            Msg::RevokeTokenPressed(id) => self.revoke_access_token(&id),
            Msg::AccessTokensLoaded(ticket, answer) => self.access_tokens_loaded(ticket, answer),
            Msg::AccessTokenCreated(ticket, answer) => self.access_token_created(ticket, answer),
            Msg::AccessTokenRevoked(ticket, answer) => self.access_token_revoked(ticket, answer),
            Msg::PasswordTyped(field, value) => self.password_typed(field, value),
            Msg::ChangePasswordPressed => self.change_password(),
            Msg::DeactivateAccountPressed => self.open_deactivation(),
            Msg::DeactivationPasswordTyped(value) => self.deactivation_password_typed(value),
            Msg::AccountDeactivated(ticket, answer) => self.account_deactivated(ticket, answer),
            Msg::PasswordSaved(ticket, answer) => self.password_saved(ticket, answer),
            Msg::MembersLoaded(ticket, answer) => self.members_loaded(ticket, answer),
            Msg::TeamCodeLoaded(ticket, answer) => self.team_code_loaded(ticket, answer),
            Msg::MemberFilterChosen(filter) => {
                if let Screen::Organization(page) = &mut self.screen {
                    page.filter = filter;
                }
                Vec::new()
            }
            Msg::ExpelPressed(username) => self.open_expel(username),
            Msg::ReadmitPressed(username) => self.readmit(username),
            Msg::OrganizationRolePressed(username, role) => self.open_change_role(username, role),
            Msg::OrganizationRoleChanged(ticket, answer) => {
                self.organization_role_changed(ticket, answer)
            }
            Msg::AdministerProjectPressed(project) => self.open_administer_project(&project),
            Msg::RetryOrganizationProjectsPressed => self.retry_organization_projects(),
            Msg::OrganizationProjectsLoaded(ticket, answer) => {
                self.organization_projects_loaded(ticket, answer)
            }
            Msg::ProjectAdministered(ticket, answer) => self.project_administered(ticket, answer),
            Msg::TransferOwnershipPressed(username) => self.open_ownership_offer(username),
            Msg::CancelOwnershipPressed => self.cancel_ownership(),
            Msg::AcceptOwnershipPressed => self.open_ownership_acceptance(),
            Msg::RejectOwnershipPressed => self.reject_ownership(),
            Msg::RetryOwnershipPressed => self.retry_ownership(),
            Msg::OwnershipTransferLoaded(ticket, answer) => self.ownership_loaded(ticket, answer),
            Msg::OwnershipAnswered(ticket, answer) => self.ownership_answered(ticket, answer),
            Msg::ResetCodePressed(username) => self.open_reset_code(username),
            Msg::RegenerateTeamCodePressed => self.open_regenerate_team_code(),
            Msg::RenameOrganizationPressed => self.open_rename_organization(),
            Msg::LeaveOrganizationPressed => self.open_leave_organization(),
            Msg::SoleAdminProjectsLoaded(ticket, answer) => {
                self.sole_admin_projects_loaded(ticket, answer)
            }
            Msg::OrganizationLeft(ticket, organization, answer) => {
                self.organization_left(ticket, &organization, answer)
            }
            Msg::OrganizationNameChanged(name) => self.organization_name_typed(name),
            Msg::OrganizationRenamed(ticket, answer) => self.organization_renamed(ticket, answer),
            Msg::Expelled(ticket, answer) => self.expelled(ticket, answer),
            Msg::Readmitted(ticket, answer) => self.readmitted(ticket, answer),
            Msg::ResetCodeIssued(ticket, answer) => self.reset_code_issued(ticket, answer),
            Msg::TeamCodeRegenerated(ticket, answer) => self.team_code_regenerated(ticket, answer),
            Msg::CopyPressed(target) => self.copy(target),
            Msg::Copied(CopyTarget::ReleaseNotes, text, copied) => {
                self.release_notes_copied(text, copied)
            }
            Msg::Copied(target, text, copied) => {
                // Only if the code copied is still the one on screen: a code
                // regenerated meanwhile was not copied.
                if copied && self.copy_text(target).as_deref() == Some(text.as_str()) {
                    if let CopyTarget::FailureCode(id) = target {
                        self.copied_failure = Some(id);
                    }
                    match &mut self.screen {
                        Screen::Organization(page) => page.copied = Some(target),
                        Screen::Account(page) if target == CopyTarget::AssistantCommand => {
                            page.assistant.copied = true;
                        }
                        Screen::Project(ProjectView::Loaded(page)) => page.copied = Some(target),
                        _ => {}
                    }
                }
                Vec::new()
            }
            Msg::ProjectMembersLoaded(ticket, answer) => {
                self.project_members_loaded(ticket, answer)
            }
            Msg::ProjectCodeLoaded(ticket, answer) => self.project_code_loaded(ticket, answer),
            Msg::ProjectCodeRegenerated(ticket, answer) => {
                self.project_code_regenerated(ticket, answer)
            }
            Msg::AddMemberPressed => self.open_add_member(),
            Msg::CandidateChosen(account) => {
                if let Some(ProjectDialog::Add { chosen, .. }) = self.project_dialog_mut() {
                    *chosen = Some(account);
                }
                Vec::new()
            }
            Msg::NewMemberRoleChosen(new_role) => {
                if let Some(ProjectDialog::Add { role, .. }) = self.project_dialog_mut() {
                    *role = new_role;
                }
                Vec::new()
            }
            Msg::RoleChosen(account, role) => self.choose_role(account, role),
            Msg::RemoveMemberPressed(account) => self.open_remove_member(account),
            Msg::RegenerateProjectCodePressed => self.open_regenerate_project_code(),
            Msg::EditProjectPressed => self.open_edit_project(),
            Msg::ProjectRulesPressed => self.open_project_rules(),
            Msg::ProjectRuleToggled(rule) => {
                if let Some(ProjectDialog::Rules(form)) = self.project_dialog_mut()
                    && form.pending.is_none()
                {
                    form.toggle(rule);
                }
                Vec::new()
            }
            Msg::ProjectNameTyped(name) => {
                if let Some(form) = self.project_form_mut() {
                    form.name = name;
                    form.name_error = None;
                }
                Vec::new()
            }
            Msg::ProjectKeyTyped(key) => {
                if let Some(form) = self.project_form_mut() {
                    form.key = key.to_uppercase();
                    form.key_error = None;
                }
                Vec::new()
            }
            Msg::ProjectDescriptionTyped(description) => {
                if let Some(form) = self.project_form_mut() {
                    form.description = description;
                    form.description_error = None;
                }
                Vec::new()
            }
            Msg::DeleteProjectPressed => self.open_delete_project(),
            Msg::DeletedKeyTyped(key) => {
                self.type_deleted_key(key);
                Vec::new()
            }
            Msg::ProjectEdited(ticket, answer) => self.project_edited(ticket, answer),
            Msg::ProjectDeleted(ticket, answer) => self.project_deleted(ticket, answer),
            Msg::MemberAdded(ticket, answer) => self.member_added(ticket, answer),
            Msg::RoleSaved(ticket, answer) => self.role_saved(ticket, answer),
            Msg::MemberRemoved(ticket, answer) => self.member_removed(ticket, answer),
            Msg::DialogConfirmed => self.confirm_dialog(),
            Msg::ColumnMenuOpened(status) => self.open_column_menu(status),
            Msg::ColumnMenuClosed => {
                if let Some(board) = self.board_mut() {
                    board.menu = None;
                }
                Vec::new()
            }
            Msg::AddStatusPressed => self.open_new_status(),
            Msg::NewStatusNameTyped(name) => {
                if let Some(form) = self.board_mut().and_then(|board| board.adding.as_mut()) {
                    form.name = name;
                    form.error = None;
                }
                Vec::new()
            }
            Msg::NewStatusGroupChosen(group) => {
                if let Some(form) = self.board_mut().and_then(|board| board.adding.as_mut()) {
                    form.group = group;
                }
                Vec::new()
            }
            Msg::NewStatusSubmitted => self.add_status(),
            Msg::NewStatusCancelled => {
                if let Some(board) = self.board_mut()
                    && !board.adding.as_ref().is_some_and(|form| form.is_sending())
                {
                    board.adding = None;
                }
                Vec::new()
            }
            Msg::RenamePressed(status) => self.start_renaming(status),
            Msg::RenameTyped(name) => {
                if let Some(renaming) = self.board_mut().and_then(|board| board.renaming.as_mut()) {
                    renaming.name = name;
                    renaming.error = None;
                }
                Vec::new()
            }
            Msg::RenameSaved => self.save_name(),
            Msg::RenameCancelled => {
                if let Some(board) = self.board_mut()
                    && !board
                        .renaming
                        .as_ref()
                        .is_some_and(|renaming| renaming.is_sending())
                {
                    board.renaming = None;
                }
                Vec::new()
            }
            Msg::ColumnDropped { status, before } => self.drop_column(status, before),
            Msg::MoveLeftPressed(status) => self.move_column(status, false),
            Msg::MoveRightPressed(status) => self.move_column(status, true),
            Msg::GroupChosen(status, group) => self.regroup(status, group),
            Msg::MakeDefaultDonePressed(status) => self.make_default_done(status),
            Msg::RemoveColumnPressed(status) => self.open_remove_column(status),
            Msg::ColumnStatusMenuOpened(status) => self.open_status_menu(status),
            Msg::BoardColumnsPressed => self.open_board_columns(),
            Msg::BoardColumnStatusMoved { status, column } => {
                self.edit_board_columns(|draft| draft.move_status(&status, column))
            }
            Msg::BoardColumnStatusSeparated(status) => {
                self.edit_board_columns(|draft| draft.separate(&status))
            }
            Msg::BoardColumnStatusRaised(status) => {
                self.edit_board_columns(|draft| draft.raise(&status))
            }
            Msg::BoardColumnNamed(status, name) => {
                self.edit_board_columns(|draft| draft.name(&status, name))
            }
            Msg::BoardColumnLimitTyped(status, limit) => {
                self.edit_board_columns(|draft| draft.limit(&status, limit))
            }
            Msg::BoardColumnsSaved => self.save_board_columns(),
            Msg::BoardModePressed => self.open_board_mode(),
            Msg::FinishRemovalPressed(status) => self.finish_removal(status),
            Msg::Waited(ticket) => self.waited(ticket),
            Msg::WorkflowLoaded(ticket, answer) => self.workflow_loaded(ticket, answer),
            Msg::WorkflowChanged(ticket, answer) => self.workflow_changed(ticket, answer),
            Msg::IssuesLoaded(ticket, answer) => self.issues_loaded(ticket, answer),
            Msg::IssueCreated(ticket, answer) => self.issue_created(ticket, answer),
            Msg::RetryIssuesPressed => self.load_issues(),
            Msg::NewIssuePressed => self.open_new_issue(),
            Msg::NewIssueTypeChosen(issue_type) => self.choose_issue_type(issue_type),
            Msg::NewIssueTitleTyped(title) => self.edit_new_issue(|form| {
                form.title = title;
                form.title_error = None;
            }),
            Msg::NewIssueDescriptionTyped(description) => {
                self.edit_new_issue(|form| form.description = description)
            }
            Msg::NewIssueParentChosen(parent) => self.edit_new_issue(|form| {
                form.parent = parent;
                form.parent_error = None;
            }),
            Msg::NewIssueSubmitted => self.submit_new_issue(),
            Msg::NewIssueCancelled => self.close_new_issue(),
            Msg::IssueOpened(issue) => self.open_issue_panel(issue),
            Msg::IssuePanelClosed => self.close_issue_panel(),
            Msg::IssueEditPressed => self.start_editing_issue(),
            Msg::IssueEditCancelled => self.cancel_editing_issue(),
            Msg::IssueTitleTyped(title) => self.edit_issue_form(|form| {
                form.title = title;
                form.error = None;
            }),
            Msg::IssueDescriptionTyped(description) => {
                self.edit_issue_form(|form| form.description = description)
            }
            Msg::IssueAssigneeChosen(assignee) => self.edit_issue_form(|form| {
                form.assignee = assignee;
                form.error = None;
            }),
            Msg::IssuePriorityChosen(priority) => {
                self.edit_issue_form(|form| form.priority = priority)
            }
            Msg::IssuePointsTyped(points) => self.edit_issue_form(|form| {
                form.points = points;
                form.error = None;
            }),
            Msg::IssueParentChosen(parent) => self.edit_issue_form(|form| {
                form.parent = parent;
                form.error = None;
            }),
            Msg::IssueLabelsTyped(labels) => self.edit_issue_form(|form| {
                form.labels = labels;
                form.error = None;
            }),
            Msg::IssueStartDateTyped(date) => self.edit_issue_form(|form| {
                form.start_date = date;
                form.error = None;
            }),
            Msg::IssueDueDateTyped(date) => self.edit_issue_form(|form| {
                form.due_date = date;
                form.error = None;
            }),
            Msg::IssueSprintChosen(sprint) => self.edit_issue_form(|form| {
                form.sprint = sprint;
                form.error = None;
            }),
            Msg::IssueVersionChosen(version) => self.edit_issue_form(|form| {
                form.version = version;
                form.error = None;
            }),
            Msg::IssueBlockerAdded(blocker) => self.edit_issue_form(|form| {
                if let Err(at) = form.blocked_by.binary_search(&blocker) {
                    form.blocked_by.insert(at, blocker);
                }
                form.error = None;
            }),
            Msg::IssueBlockerRemoved(blocker) => self.edit_issue_form(|form| {
                form.blocked_by.retain(|known| *known != blocker);
                form.error = None;
            }),
            Msg::BoardScopeChosen(scope) => {
                if let Some(board) = self.board_mut() {
                    board.scope = scope;
                }
                Vec::new()
            }
            Msg::BoardSprintChosen(sprint) => {
                if let Some(board) = self.board_mut() {
                    board.scope = BoardScope::ActiveSprint;
                    board.chosen_sprint = Some(sprint);
                }
                Vec::new()
            }
            Msg::IssueEditSubmitted => self.submit_issue_edit(),
            Msg::IssueEdited(ticket, answer) => self.issue_edited(ticket, answer),
            Msg::IssueStatusChosen(status) => self.move_issue(status),
            Msg::IssueMoved(ticket, answer) => self.issue_moved(ticket, answer),
            Msg::CardDropped { issue, to, gap } => self.drop_card(issue, to, gap),
            Msg::BacklogEpicChosen(epic) => {
                if let Some(board) = self.board_mut() {
                    board.epic = epic;
                }
                Vec::new()
            }
            Msg::BacklogRowDropped { issue, gap } => self.drop_backlog_row(issue, gap),
            Msg::BacklogMoveUpPressed(issue) => self.move_backlog_row(issue, false),
            Msg::BacklogMoveDownPressed(issue) => self.move_backlog_row(issue, true),
            Msg::TimelineZoomChosen(zoom) => self.look_at_timeline(|timeline| timeline.zoom = zoom),
            Msg::TimelineRowToggled(issue) => {
                self.look_at_timeline(|timeline| timeline.toggle(issue))
            }
            Msg::TimelineDoneToggled => {
                self.look_at_timeline(|timeline| timeline.hides_done = !timeline.hides_done)
            }
            Msg::BarDropped { issue, start, due } => self.drop_bar(issue, start, due),
            Msg::MoveUpPressed => self.move_issue_within(false),
            Msg::MoveDownPressed => self.move_issue_within(true),
            Msg::IssueDeletePressed => self.ask_to_delete_issue(),
            Msg::IssueDeleteCancelled => self.cancel_issue_deletion(),
            Msg::IssueDeleteConfirmed => self.delete_issue(),
            Msg::IssueDeleted(ticket, answer) => self.issue_deleted(ticket, answer),
            Msg::IssueCommentTyped(text) => self.type_issue_comment(text),
            Msg::IssueCommentSubmitted => self.submit_issue_comment(),
            Msg::RetryCommentsPressed => self.load_issue_comments(),
            Msg::IssueCommentsLoaded(ticket, answer) => self.issue_comments_loaded(ticket, answer),
            Msg::IssueCommentAdded(ticket, answer) => self.issue_comment_added(ticket, answer),
            Msg::AttachmentChosen(issue, name, content) => self.attach_file(&issue, name, content),
            Msg::AttachmentRefused(issue, notice) => self.refuse_attachment(&issue, notice),
            Msg::RetryAttachmentsPressed => self.load_attachments(),
            Msg::AttachmentRemovePressed(id) => self.ask_to_remove_attachment(id),
            Msg::AttachmentRemoveCancelled => self.keep_attachment(),
            Msg::AttachmentRemoveConfirmed => self.remove_attachment(),
            Msg::AttachmentsLoaded(ticket, answer) => self.attachments_loaded(ticket, answer),
            Msg::FileAttached(ticket, answer) => self.file_attached(ticket, answer),
            Msg::AttachmentRemoved(ticket, answer) => self.attachment_removed(ticket, answer),
            Msg::IssueWatchToggled => self.toggle_issue_watch(),
            Msg::RepositoryNameTyped(name) => self.repository_name_typed(name),
            Msg::RepositoryTokenTyped(token) => self.repository_token_typed(token),
            Msg::ConnectRepositoryPressed => self.connect_repository(),
            Msg::SyncRepositoryPressed(id) => self.sync_repository(&id),
            Msg::DisconnectRepositoryPressed(id) => self.ask_disconnect(Some(id)),
            Msg::DisconnectRepositoryCancelled => self.ask_disconnect(None),
            Msg::DisconnectRepositoryConfirmed => self.disconnect_repository(),
            Msg::RetryIssueGitHubPressed => self.load_issue_github(),
            Msg::GitHubLoaded(ticket, answer) => self.github_loaded(ticket, answer),
            Msg::RepositoryConnected(ticket, answer) => self.repository_connected(ticket, answer),
            Msg::RepositoryDisconnected(ticket, answer) => {
                self.repository_disconnected(ticket, answer)
            }
            Msg::RepositorySynced(ticket, answer) => self.repository_synced(ticket, answer),
            Msg::IssueGitHubLoaded(ticket, answer) => self.issue_github_loaded(ticket, answer),
            Msg::ProjectPluginToggled(id) => self.toggle_project_plugin(&id),
            Msg::ProjectPluginsLoaded(ticket, answer) => {
                self.project_plugins_loaded(ticket, answer)
            }
            Msg::ProjectPluginTurned(ticket, answer) => self.project_plugin_turned(ticket, answer),
            Msg::AiKeyTyped(key) => self.ai_key_typed(key),
            Msg::AiProviderChosen(provider) => self.ai_provider_chosen(provider),
            Msg::AiModelChosen(model) => self.ai_model_chosen(model),
            Msg::ConfigureAiPressed(open) => self.configure_ai(open),
            Msg::SaveAiPressed => self.save_ai(),
            Msg::DisconnectAiPressed => self.ask_disconnect_ai(true),
            Msg::DisconnectAiCancelled => self.ask_disconnect_ai(false),
            Msg::DisconnectAiConfirmed => self.disconnect_ai(),
            Msg::AiQuestionTyped(question) => self.ai_question_typed(question),
            Msg::AskAiPressed => self.ask_ai_typed(),
            Msg::AskAiAbout(question) => self.ask_ai_from(question),
            Msg::ForgetConversationPressed => self.forget_conversation(),
            Msg::CreateIdeaPressed(exchange, idea) => self.create_idea(exchange, idea),
            Msg::AiLoaded(ticket, answer) => self.ai_loaded(ticket, answer),
            Msg::AiConnected(ticket, answer) => self.ai_connected(ticket, answer),
            Msg::AiDisconnected(ticket, answer) => self.ai_disconnected(ticket, answer),
            Msg::AiAnswered(ticket, answer) => self.ai_answered(ticket, answer),
            Msg::IdeaCreated(ticket, project, answer) => {
                self.idea_created(ticket, &project, answer)
            }
            Msg::RetryWatchersPressed => self.load_issue_watchers(),
            Msg::IssueWatchersLoaded(ticket, answer) => self.issue_watchers_loaded(ticket, answer),
            Msg::IssueWatchSaved(ticket, answer) => self.issue_watch_saved(ticket, answer),
            Msg::IssuePanelTabSelected(tab) => self.select_issue_panel_tab(tab),
            Msg::RetryActivityPressed => self.open_activity(),
            Msg::LoadMoreActivityPressed => self.load_more_activity(),
            Msg::ActivityLoaded(ticket, answer) => self.activity_loaded(ticket, answer),
            Msg::RetryReportsPressed => self.open_reports(),
            Msg::ReportedSprintChosen(sprint) => self.choose_reported_sprint(sprint),
            Msg::MeasureChosen(measure) => self.choose_measure(measure),
            Msg::ReportsLoaded(ticket, answer) => self.reports_loaded(ticket, answer),
            Msg::RetryIssueHistoryPressed => self.load_issue_history(),
            Msg::LoadMoreHistoryPressed => self.load_more_issue_history(),
            Msg::IssueHistoryLoaded(ticket, answer) => self.issue_history_loaded(ticket, answer),
            Msg::QueryTyped(query) => self.type_query(query),
            Msg::QuerySubmitted => self.submit_query(),
            Msg::QueryExampleChosen(query) => self.choose_example(query),
            Msg::SearchRetryPressed => self.retry_search(),
            Msg::Searched(ticket, answer) => self.searched(ticket, answer),
            Msg::MoreRowsPressed => self.show_more_rows(),
            Msg::ColumnsPressed => self.choose_columns(true),
            Msg::ColumnsClosed => self.choose_columns(false),
            Msg::ColumnToggled(column) => self.toggle_list_column(column),
            Msg::ColumnMoved(column, down) => self.move_list_column(column, down),
            Msg::RetryFiltersPressed => self.load_filters(),
            Msg::FiltersLoaded(ticket, answer) => self.filters_loaded(ticket, answer),
            Msg::SavedFilterChosen(id) => self.choose_saved_filter(&id),
            Msg::NewFilterPressed => self.open_new_filter(),
            Msg::EditFilterPressed => self.open_edit_filter(),
            Msg::FilterNameTyped(name) => self.type_filter_name(name),
            Msg::FilterSharedToggled => self.toggle_filter_shared(),
            Msg::FilterFormSubmitted => self.submit_filter_form(),
            Msg::FilterFormClosed => self.close_filter_form(),
            Msg::SaveFilterChangesPressed => self.save_filter_changes(),
            Msg::DeleteFilterPressed => self.ask_to_delete_filter(),
            Msg::DeleteFilterConfirmed => self.delete_filter(),
            Msg::DeleteFilterCancelled => self.cancel_filter_deletion(),
            Msg::FilterSaved(ticket, answer) => self.filter_saved(ticket, answer),
            Msg::RowSelectionToggled(issue) => self.toggle_row_selection(issue),
            Msg::DrawnSelectionToggled => self.toggle_drawn_selection(),
            Msg::FoundSelectionPressed => self.select_found(),
            Msg::SelectionCleared => self.clear_selection(),
            Msg::BulkChangePressed => self.open_bulk(BulkDialog::Change(ChangeForm::default())),
            Msg::BulkDeletePressed => self.open_bulk(BulkDialog::Delete),
            Msg::BulkDialogClosed => self.close_bulk_dialog(),
            Msg::BulkStatusChosen(status) => self.choose_bulk_status(status),
            Msg::BulkAssigneeChosen(assignee) => self.choose_bulk_assignee(assignee),
            Msg::BulkPriorityChosen(priority) => self.choose_bulk_priority(priority),
            Msg::BulkSprintChosen(sprint) => self.choose_bulk_sprint(sprint),
            Msg::BulkVersionChosen(version) => self.choose_bulk_version(version),
            Msg::BulkLabelsAddedTyped(labels) => self.type_added_labels(labels),
            Msg::BulkLabelsRemovedTyped(labels) => self.type_removed_labels(labels),
            Msg::BulkChangeSubmitted => self.submit_bulk_change(),
            Msg::BulkDeleteConfirmed => self.confirm_bulk_deletion(),
            Msg::BulkChanged(ticket, answer) => self.bulk_changed(ticket, answer),
            Msg::BulkDeleted(ticket, answer) => self.bulk_deleted(ticket, answer),
            Msg::ExportPressed => self.open_export(),
            Msg::ExportSeparatorChosen(separator) => self.choose_separator(separator),
            Msg::ExportConfirmed => self.confirm_export(),
            Msg::ExportClosed => self.close_export(),
            Msg::Exported(ticket, answer) => self.exported(ticket, answer),
            Msg::ImportPressed => self.open_import(),
            Msg::ImportClosed => self.close_import(),
            Msg::ImportFileChosen(name, content) => self.choose_import_file(name, content),
            Msg::ImportFileRefused(error) => self.refuse_import_file(error),
            Msg::ImportAnotherPressed => self.choose_another_file(),
            Msg::ImportStatusesToggled => self.toggle_create_statuses(),
            Msg::ImportLookRetried => self.retry_look(),
            Msg::ImportConfirmed => self.confirm_import(),
            Msg::ImportLooked(ticket, answer) => self.import_looked(ticket, answer),
            Msg::Imported(ticket, answer) => self.imported(ticket, answer),
            Msg::FilterDeleted(ticket, answer) => self.filter_deleted(ticket, answer),
            Msg::RetryVersionsPressed => self.load_versions(),
            Msg::NewVersionPressed => self.open_new_version(),
            Msg::EditVersionPressed(version) => self.open_edit_version(&version),
            Msg::VersionNameTyped(name) => self.edit_version_form(|form| form.name = name),
            Msg::VersionDescriptionTyped(description) => {
                self.edit_version_form(|form| form.description = description)
            }
            Msg::VersionDateTyped(date) => self.edit_version_form(|form| form.release_date = date),
            Msg::VersionDateUnreadable => self.edit_version_form(|form| {
                form.error = Some(VersionFormError::DateMalformed);
            }),
            Msg::VersionSubmitted => self.submit_version(),
            Msg::VersionDialogClosed => self.close_version_dialog(),
            Msg::VersionsLoaded(ticket, answer) => self.versions_loaded(ticket, answer),
            Msg::VersionSaved(ticket, answer) => self.version_saved(ticket, answer),
            Msg::ReleaseVersionPressed(version) => self.open_release_version(&version),
            Msg::ReleaseDestinationChosen(move_to) => self.choose_release_destination(move_to),
            Msg::ReleaseConfirmed => self.release_version(),
            Msg::ReleaseCancelled => self.cancel_release_version(),
            Msg::VersionReleased(ticket, answer) => self.version_released(ticket, answer),
            Msg::ReleaseNotesPressed(version) => self.open_release_notes(&version),
            Msg::RetryReleaseNotesPressed => self.read_for_notes(),
            Msg::CopyReleaseNotesPressed(text) => self.copy_release_notes(text),
            Msg::ReleaseNotesClosed => self.close_release_notes(),
            Msg::RetrySprintsPressed => self.load_sprints(),
            Msg::NewSprintPressed => self.open_new_sprint(),
            Msg::EditSprintPressed(sprint) => self.open_edit_sprint(&sprint),
            Msg::StartSprintPressed(sprint) => self.open_start_sprint(&sprint),
            Msg::SprintStartConfirmed => self.start_sprint(),
            Msg::SprintStartCancelled => self.close_sprint_start(),
            Msg::CloseSprintPressed(sprint) => self.open_close_sprint(&sprint),
            Msg::SprintCloseDestinationChosen(move_to) => self.choose_close_destination(move_to),
            Msg::SprintCloseConfirmed => self.close_sprint(),
            Msg::SprintCloseCancelled => self.cancel_close_sprint(),
            Msg::SprintClosed(ticket, answer) => self.sprint_closed(ticket, answer),
            Msg::SprintNameTyped(name) => self.edit_sprint_form(|form| {
                form.name = name;
                form.error = None;
            }),
            Msg::SprintGoalTyped(goal) => self.edit_sprint_form(|form| {
                form.goal = goal;
                form.error = None;
            }),
            Msg::SprintStartDateTyped(date) => self.edit_sprint_form(|form| {
                form.start_date = date;
                form.error = None;
            }),
            Msg::SprintEndDateTyped(date) => self.edit_sprint_form(|form| {
                form.end_date = date;
                form.error = None;
            }),
            Msg::SprintSubmitted => self.submit_sprint(),
            Msg::SprintDateUnreadable => self.edit_sprint_form(|form| {
                form.error = Some(SprintFormError::DateMalformed);
            }),
            Msg::SprintDialogClosed => self.close_sprint_dialog(),
            Msg::SprintsLoaded(ticket, answer) => self.sprints_loaded(ticket, answer),
            Msg::SprintCreated(ticket, answer) => self.sprint_created(ticket, answer),
            Msg::SprintEdited(ticket, answer) => self.sprint_edited(ticket, answer),
            Msg::SprintStarted(ticket, answer) => self.sprint_started(ticket, answer),
            Msg::UsernameChanged(username) => {
                if let Screen::Login(form) = &mut self.screen {
                    form.username = username;
                    form.withdraw_reactivation();
                    if form.missing == Some(LoginField::Username) {
                        form.missing = None;
                    }
                }
                Vec::new()
            }
            Msg::PasswordChanged(password) => {
                if let Screen::Login(form) = &mut self.screen {
                    form.password = password;
                    form.withdraw_reactivation();
                    if form.missing == Some(LoginField::Password) {
                        form.missing = None;
                    }
                }
                Vec::new()
            }
            Msg::LogInPressed => self.log_in(),
            Msg::ReactivatePressed => self.reactivate(),
            Msg::LoggedIn(ticket, answer) => self.logged_in(ticket, answer),
            Msg::MeLoaded(ticket, answer, last) => self.me_loaded(ticket, answer, last),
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
            Msg::PersonMenuOpened => {
                let mut commands = self.refresh_me();
                commands.extend(self.load_unread());
                commands
            }
            Msg::MeRefreshed(ticket, answer) => self.me_refreshed(ticket, answer),
            Msg::ProjectFound(ticket, answer) => self.project_found(ticket, answer),
            Msg::OrganizationChosen(id) => self.switch_organization(&id),
            Msg::JoinOrganizationPressed => self.open_joining(),
            Msg::JoinOrganizationCodeChanged(code) => self.joining_code_typed(code),
            Msg::JoinOrganizationSubmitted => self.submit_joining(),
            Msg::JoinOrganizationClosed => self.close_joining(),
            Msg::FoundOrganizationPressed => self.open_founding(),
            Msg::FoundOrganizationNameChanged(name) => self.founding_name_typed(name),
            Msg::FoundOrganizationSubmitted => self.submit_founding(),
            Msg::FoundOrganizationClosed => self.close_founding(),
            Msg::FoundedAnother(ticket, answer) => self.founded_another(ticket, answer),
            Msg::JoinedOrganization(ticket, answer) => self.joined_organization(ticket, answer),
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
            Msg::CreateTemplateChosen(template) => {
                // What is on its way was sent with the one chosen then.
                if let Some(dialog) = self.create_dialog_mut()
                    && !dialog.is_sending()
                {
                    dialog.template = template;
                }
                Vec::new()
            }
            Msg::CreateSubmitted => self.create(),
            Msg::Created(ticket, answer) => self.created(ticket, answer),
            Msg::DialogClosed => {
                self.close_page_dialog();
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
        // Each screen asks for the transfer again (E18-5). An answer on its
        // way still belongs to the person, whatever the screen.
        let shown = self.shows_ownership();
        self.ownership = std::mem::take(&mut self.ownership).into_next_screen(shown);
        // Local mode without its workspace: only the first launch (D63).
        if self.is_local() && !self.workspace_open {
            self.route = Route::Setup;
            return self.show_questions(EntryKind::Workspace);
        }
        self.route = self.allowed(self.route.clone());
        // Local mode with its workspace open: nobody signs in, the local
        // account is on its way (D63).
        if self.is_local() && self.session.is_none() {
            if !matches!(&self.screen, Screen::Entry(form) if form.kind == EntryKind::Workspace) {
                self.screen = Screen::Starting;
            }
            return if self.loading_me.is_some() {
                Vec::new()
            } else {
                self.ask_local_account()
            };
        }
        // A new server only has the screen to found it (D36).
        if self.founded == Some(false) {
            self.route = Route::Setup;
            return self.show_questions(EntryKind::Setup);
        }
        let Some(session) = &self.session else {
            match self.screen {
                // Still finding out whether there is a session: the answer
                // decides where to go.
                Screen::Starting => {}
                // Expelled: moving around changes nothing, and still opens
                // no project.
                Screen::NotInOrganization { .. } => {}
                // Whether the server is new is still unknown (its answer
                // failed): asked again, it may still lead to founding it.
                _ if self.route == Route::Setup && self.founded.is_none() => {
                    self.show_signed_out(None);
                    return vec![Command::LoadServer];
                }
                _ => self.show_signed_out(None),
            }
            return Vec::new();
        };
        let organization = session.organization.id.clone();
        let role = session.organization.role;
        match self.route.clone() {
            // Signed in already: the entry screens lead to the projects.
            Route::Login | Route::Setup | Route::Register | Route::PasswordReset => {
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
                let mut commands = vec![Command::ListProjects(ticket, organization)];
                commands.extend(self.load_ownership());
                commands
            }
            Route::Project(project)
            | Route::ProjectMembers(project)
            | Route::ProjectSprints(project)
            | Route::ProjectVersions(project)
            | Route::ProjectBacklog(project)
            | Route::ProjectListView(project)
            | Route::ProjectTimeline(project)
            | Route::ProjectActivity(project)
            | Route::ProjectReports(project)
            | Route::ProjectGitHub(project)
            | Route::ProjectAi(project)
            | Route::ProjectPlugins(project) => {
                let ticket = self.ticket();
                self.opening = Some(ticket);
                self.screen = Screen::Project(ProjectView::Loading(project.clone()));
                vec![Command::OpenProject(ticket, organization, project)]
            }
            Route::Account => {
                let ticket = self.ticket();
                self.screen = Screen::Account(Box::new(AccountPage {
                    loading: Some(ticket),
                    ..AccountPage::default()
                }));
                let mut commands = vec![Command::LoadSessions(ticket)];
                commands.extend(self.reload_emails());
                commands.extend(self.reload_access_tokens());
                commands
            }
            Route::Issue(project, issue) => {
                self.route = Route::Project(project);
                self.issue_to_open = Some(issue);
                self.enter()
            }
            Route::Organization => {
                let me = session.username.clone();
                self.screen = Screen::Organization(Box::new(OrganizationPage::new(me, role)));
                self.load_organization()
            }
            Route::Plugins if role.manages_plugins() => {
                self.screen = Screen::Plugins(Box::default());
                self.load_plugins()
            }
            // Only for who manages the organization.
            Route::Plugins => {
                self.route = Route::Projects;
                self.enter()
            }
        }
    }

    /// Without a session: the entry screen of the route, or the login for
    /// any other, keeping the route to go there once signed in.
    fn show_signed_out(&mut self, notice: Option<LoginNotice>) {
        let kind = match self.route {
            Route::Register => Some(EntryKind::Register),
            Route::PasswordReset => Some(EntryKind::PasswordReset),
            _ => None,
        };
        if self.route == Route::Setup {
            // The server already has its organization.
            self.route = Route::Login;
        }
        match kind {
            Some(kind) => {
                if !matches!(&self.screen, Screen::Entry(form) if form.kind == kind) {
                    self.screen = Screen::Entry(EntryForm::new(kind));
                }
            }
            None => {
                if notice.is_some() || !matches!(self.screen, Screen::Login(_)) {
                    self.screen = Screen::Login(LoginForm {
                        notice,
                        ..LoginForm::default()
                    });
                }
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
        // Whether the server is new is still unknown (its answer failed):
        // «Entrar» asks again, even with nothing typed, since on a new
        // server nobody has an account yet.
        let ask = self.founded.is_none();
        if form.missing.is_some() {
            return if ask {
                vec![Command::LoadServer]
            } else {
                Vec::new()
            };
        }
        form.pending = Some(ticket);
        form.notice = None;
        let mut commands = vec![Command::LogIn {
            ticket,
            username: form.username.trim().to_owned(),
            password: form.password.clone(),
            device: self.device.clone(),
            reactivates: false,
        }];
        if ask {
            commands.push(Command::LoadServer);
        }
        commands
    }

    /// «Reactivar y entrar» (E1-10), with what the person has just signed
    /// in with: only while the notice that offers it is on screen.
    fn reactivate(&mut self) -> Vec<Command> {
        let ticket = self.ticket();
        let Screen::Login(form) = &mut self.screen else {
            return Vec::new();
        };
        if form.is_sending() || !form.offers_reactivation() {
            return Vec::new();
        }
        form.pending = Some(ticket);
        form.notice = None;
        vec![Command::LogIn {
            ticket,
            username: form.username.trim().to_owned(),
            password: form.password.clone(),
            device: self.device.clone(),
            reactivates: true,
        }]
    }

    fn logged_in(&mut self, ticket: Ticket, answer: Result<(), GatewayError>) -> Vec<Command> {
        if answer.is_ok() && ticket.0 < self.signed_out_at {
            // Sent before a sign-out the server confirmed, it set the
            // cookie of a session the person left: it is closed rather
            // than shown, so a shared browser does not open it again.
            match &mut self.screen {
                Screen::Login(form) if form.pending == Some(ticket) => form.pending = None,
                Screen::Entry(form) if form.pending == Some(ticket) => form.pending = None,
                _ => {}
            }
            return self.close_left_session();
        }
        let current = match &self.screen {
            Screen::Entry(form) => form.pending == Some(ticket),
            Screen::Login(form) => form.pending == Some(ticket),
            _ => false,
        };
        if !current {
            // A sign-in whose form is gone still set the session cookie:
            // the interface finds out who the browser is signed in as, so
            // it never shows a different person, or nobody, while the
            // cookie opens a session.
            return if answer.is_ok() {
                vec![self.load_me(true)]
            } else {
                Vec::new()
            };
        }
        // The sign-in of a new account (E1-1, E1-2) belongs to its form.
        if matches!(self.screen, Screen::Entry(_)) {
            return match answer {
                Ok(()) => {
                    self.route = Route::Projects;
                    vec![self.load_me(true)]
                }
                Err(error) => {
                    // The account exists: the login screen lets them in.
                    self.route = Route::Login;
                    self.screen = Screen::Login(LoginForm {
                        notice: Some(LoginNotice::Failed(error.unexpected())),
                        ..LoginForm::default()
                    });
                    Vec::new()
                }
            };
        }
        let Screen::Login(form) = &mut self.screen else {
            return Vec::new();
        };
        match answer {
            Ok(()) => {
                if self.route.is_entry() {
                    self.route = Route::Projects;
                }
                // The form keeps waiting until the session is known.
                vec![self.load_me(true)]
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
                    // Only said to whoever wrote the right password (E1-10).
                    Some("account_deactivated") => LoginNotice::AccountDeactivated,
                    // Only a reactivation answers this, after the right
                    // password: it may be tried again.
                    Some("changed_meanwhile") => LoginNotice::Failed(error.failure()),
                    _ => match LoginNotice::of(error.failure()) {
                        LoginNotice::Generic => {
                            form.password.clear();
                            LoginNotice::Generic
                        }
                        notice => notice,
                    },
                });
                Vec::new()
            }
        }
    }

    /// Asks who is signed in; `after_sign_in` when a sign-in has just set
    /// the session cookie.
    pub(super) fn load_me(&mut self, after_sign_in: bool) -> Command {
        let ticket = self.ticket();
        self.loading_me = Some((ticket, after_sign_in));
        Command::LoadMe(ticket)
    }

    fn me_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Me, GatewayError>,
        last: Option<OrganizationId>,
    ) -> Vec<Command> {
        // An earlier question, overtaken by a newer one, would show who was
        // signed in then, not who the cookie opens now.
        let Some((asked, after_sign_in)) = self.loading_me else {
            return Vec::new();
        };
        if asked != ticket {
            return Vec::new();
        }
        self.loading_me = None;
        let founded = self.founding.as_mut().and_then(|it| it.founded.take());
        self.close_organization_windows();
        let me = match answer {
            Ok(me) => me,
            Err(error) => {
                if self.is_local() {
                    // Local mode has no login: the first launch again, with the
                    // unexpected notice; «Empezar» asks again (D63).
                    self.session = None;
                    self.workspace_open = false;
                    self.route = Route::Setup;
                    let mut form = EntryForm::new(EntryKind::Workspace);
                    form.notice = Some(EntryNotice::Failed(error.unexpected()));
                    self.screen = Screen::Entry(form);
                    return Vec::new();
                }
                let (notice, uncertain) = match error.code() {
                    Some("invalid_session") => (None, false),
                    _ => (Some(LoginNotice::Failed(error.unexpected())), true),
                };
                self.session = None;
                // The cookie a sign-in just set may still open a session
                // behind a screen that shows nobody: it is closed.
                let close = if uncertain && after_sign_in {
                    self.close_left_session()
                } else {
                    Vec::new()
                };
                if self.founded == Some(false) {
                    let mut commands = self.enter();
                    commands.extend(close);
                    return commands;
                }
                self.show_signed_out(notice);
                return close;
            }
        };
        self.may_found = me.may_found_organizations;
        let Some((organization, others)) = working_in(&me.organizations, last.as_ref()) else {
            self.session = None;
            self.screen = match me.organizations.first() {
                Some(expelled) => Screen::NotInOrganization {
                    departure: Some(Departure {
                        organization: expelled.name.clone(),
                        kind: DepartureKind::Expelled,
                    }),
                },
                // They left the only one they had (E18-9).
                None => Screen::NotInOrganization { departure: None },
            };
            return Vec::new();
        };
        let commands = self.open_session(Session {
            account_id: me.account_id,
            username: me.username,
            email: me.email,
            organization,
            others,
        });
        self.just_founded = founded;
        commands
    }

    /// The windows to join or found an organization belong to who asked.
    fn close_organization_windows(&mut self) {
        self.joining = None;
        self.founding = None;
    }

    /// Someone who is in no organization finds their session ended: they
    /// have no session here for [`Self::ended`] to end.
    fn sign_in_again(&mut self) {
        self.close_organization_windows();
        self.route = Route::Login;
        self.screen = Screen::Login(LoginForm {
            notice: Some(LoginNotice::SessionEnded),
            ..LoginForm::default()
        });
    }

    /// The person works in the organization of `session` from now on.
    fn open_session(&mut self, session: Session) -> Vec<Command> {
        let load_last = Command::LoadLastOpened {
            username: session.username.clone(),
            organization: session.organization.id.clone(),
        };
        let before = self.session.as_ref().map(|before| &before.account_id);
        self.keep_unread(before == Some(&session.account_id));
        self.session_began = self.next_ticket;
        // What was asked about the ownership was asked by the session before.
        self.ownership = OwnershipPanel::default();
        // A failed sign-out was about the session this one replaces.
        self.sign_out_failed = false;
        self.session = Some(session);
        self.close_organization_windows();
        self.refreshing_me = None;
        self.no_longer_in = None;
        self.just_founded = None;
        // The one remembered belongs to another organization.
        self.last_opened = None;
        let mut commands = vec![load_last];
        if let Some(session) = self.session.as_ref().filter(|_| !self.is_local()) {
            commands.push(Command::RememberOrganization {
                account: session.account_id.clone(),
                organization: session.organization.id.clone(),
            });
        }
        // The downloads of the session before are of nobody here.
        self.downloads.clear();
        commands.extend(self.save_answers());
        self.issue_to_open = None;
        commands.extend(self.enter());
        // The first question of the mode failed: asked again, so a desktop
        // does not stay with the screens of a server (D63).
        if self.mode.is_none() {
            commands.push(Command::LoadServer);
        }
        self.bell = Bell::default();
        commands.extend(self.load_bell());
        commands.extend(self.load_unread());
        commands
    }

    /// The session ended while in use (`invalid_session`): back to the
    /// login screen, saying why.
    /// Only an attempt of the current session can end it: a late answer
    /// from one before a new sign-in leaves the new session alone.
    fn ended(&mut self, ticket: Ticket, error: &GatewayError) -> bool {
        if self.session.is_none()
            || self.is_local()
            || ticket.0 <= self.session_began
            || error.code() != Some("invalid_session")
        {
            return false;
        }
        self.session = None;
        self.close_organization_windows();
        self.last_opened = None;
        self.opening = None;
        self.signing_out = None;
        self.ownership = OwnershipPanel::default();
        // The screen it was sent from is replaced: nothing waits for it.
        self.held_sign_in = None;
        // A question asked before the attempt that found the session gone
        // would bring it back.
        self.forget_me_asked_before(ticket);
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
        if matches!(self.screen, Screen::Project(ProjectView::Failed(_))) {
            // The issue of the address is still to be opened (E15-2).
            let issue = self.issue_to_open.take();
            let commands = self.update(Msg::Navigate(self.route.clone()));
            self.issue_to_open = issue;
            return commands;
        }
        if let Some(commands) = self.retry_board() {
            return commands;
        }
        self.retry_page()
    }

    fn project_opened(
        &mut self,
        ticket: Ticket,
        answer: Result<OpenedProject, GatewayError>,
    ) -> Vec<Command> {
        // An earlier attempt, even for the same project, changes nothing;
        // the page may have asked for its project again.
        if self.opening != Some(ticket) {
            return self.project_refreshed(ticket, answer);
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
                // A link with the key of the project, or one it had, opens
                // it (E2-4); from here on it goes by its identifier.
                let project = opened.id.clone();
                self.route.set_project(project.clone());
                let tab = self.route_tab();
                self.screen =
                    Screen::Project(ProjectView::Loaded(Box::new(ProjectPage::new(opened, tab))));
                self.last_opened = Some(project.clone());
                let mut commands = match &self.session {
                    Some(session) => vec![Command::RememberLastOpened {
                        username: session.username.clone(),
                        organization: session.organization.id.clone(),
                        project,
                    }],
                    None => Vec::new(),
                };
                commands.extend(self.load_tab());
                commands.extend(self.learn_board_mode());
                commands.extend(self.learn_github());
                commands.extend(self.learn_ai());
                commands.extend(self.learn_project_plugins());
                commands
            }
            Err(error) => {
                if error.code() == Some("project_not_found")
                    && let Some(find) = self.find_elsewhere(&project)
                {
                    return vec![find];
                }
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
                    _ => JoinNotice::Failed(error.failure()),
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
        let language = self.language;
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
                language,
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
                    Some(code) if KeyError::of(code, &dialog.key).is_some() => {
                        dialog.key_error = KeyError::of(code, &dialog.key);
                    }
                    _ => dialog.notice = Some(CreateNotice::Failed(error.failure())),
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
    use crate::gateway::Failure;
    use crate::gateway::ProjectRole;

    /// Answers the question of who is signed in that is on its way, or a
    /// new one.
    fn answer_me(app: &mut App, answer: Result<Me, GatewayError>) -> Vec<Command> {
        let ticket = match app.loading_me {
            Some((ticket, _)) => ticket,
            None => match app.load_me(false) {
                Command::LoadMe(ticket) => ticket,
                _ => unreachable!(),
            },
        };
        app.update(Msg::MeLoaded(ticket, answer, None))
    }

    fn organization() -> MyOrganization {
        MyOrganization {
            id: OrganizationId("org".to_owned()),
            name: "Taller Norte".to_owned(),
            role: crate::gateway::OrganizationRole::Member,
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
            template: None,
            role: ProjectRole::Member,
            description: None,
            rules: ProjectRules::default(),
            revision: 1,
        }
    }

    /// Signed in at `route`; answers the commands that leaves pending.
    fn signed_in(route: Route) -> (App, Vec<Command>) {
        let (mut app, _) = App::start("ceiba.test", route, Language::Spanish);
        let commands = answer_me(
            &mut app,
            Ok(Me {
                account_id: AccountId("lucia".to_owned()),
                username: "lucia.m".to_owned(),
                email: None,
                organizations: vec![organization()],
                may_found_organizations: true,
            }),
        );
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
            Err(GatewayError::refused(500, "internal")),
        ));
        app.update(Msg::ProjectOpened(second, Ok(opened("a"))));
        match app.screen() {
            Screen::Project(ProjectView::Loaded(page)) => assert_eq!(page.project(), &opened("a")),
            other => panic!("expected the project, got {other:?}"),
        }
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
            Err(GatewayError::refused(422, "invalid_project_code")),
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
            Err(GatewayError::refused(409, "already_project_member")),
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
        answer_me(
            &mut app,
            Ok(Me {
                account_id: AccountId("lucia".to_owned()),
                username: "lucia.m".to_owned(),
                email: None,
                organizations: vec![MyOrganization {
                    expelled: true,
                    ..organization()
                }],
                may_found_organizations: true,
            }),
        );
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
            Err(GatewayError::refused(401, "invalid_session")),
        ));
        assert!(app.session().is_none());
        answer_me(
            &mut app,
            Ok(Me {
                account_id: AccountId("lucia".to_owned()),
                username: "lucia.m".to_owned(),
                email: None,
                organizations: vec![organization()],
                may_found_organizations: true,
            }),
        );
        // The join of the old session answers now.
        app.update(Msg::Joined(
            old,
            Err(GatewayError::refused(401, "invalid_session")),
        ));
        assert!(app.session().is_some(), "the new session was ended");
    }

    #[test]
    fn a_late_no_from_the_server_does_not_undo_its_founding() {
        // Asked twice while unknown: the first answer says founded, the
        // second, older one says new.
        let (mut app, _) = signed_in(Route::Projects);
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: true,
            mode: Mode::Server,
            open: false,
        })));
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: false,
            mode: Mode::Server,
            open: false,
        })));
        assert_eq!(app.route(), &Route::Projects);
        assert!(app.session().is_some());
    }

    #[test]
    fn a_sign_in_left_behind_still_shows_who_is_signed_in() {
        let (mut app, _) = App::start("ceiba.test", Route::Login, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: true,
            mode: Mode::Server,
            open: false,
        })));
        answer_me(&mut app, Err(GatewayError::refused(401, "invalid_session")));
        app.update(Msg::UsernameChanged("lucia.m".to_owned()));
        app.update(Msg::PasswordChanged("Ceiba-2026!".to_owned()));
        let sent = app.update(Msg::LogInPressed);
        let Some(Command::LogIn { ticket: old, .. }) = sent.first() else {
            panic!("no sign-in")
        };
        let old = *old;
        // The person goes to sign up and back: a new, empty form.
        app.update(Msg::Navigate(Route::Register));
        app.update(Msg::Navigate(Route::Login));
        // The first sign-in answers now: its cookie is in the browser.
        let commands = app.update(Msg::LoggedIn(old, Ok(())));
        assert!(matches!(commands.as_slice(), [Command::LoadMe(_)]));
        // A refused one changes nothing.
        let commands = app.update(Msg::LoggedIn(
            old,
            Err(GatewayError::refused(401, "invalid_credentials")),
        ));
        assert!(commands.is_empty());
    }

    fn me(username: &str) -> Me {
        Me {
            account_id: AccountId(username.to_owned()),
            username: username.to_owned(),
            email: None,
            organizations: vec![organization()],
            may_found_organizations: true,
        }
    }

    #[test]
    fn an_older_answer_of_who_is_signed_in_does_not_replace_a_newer_one() {
        let (mut app, _) = App::start("ceiba.test", Route::Login, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: true,
            mode: Mode::Server,
            open: false,
        })));
        let Some((first, _)) = app.loading_me else {
            panic!("nobody asked")
        };
        // A sign-in asks again before the first answer arrives.
        let Command::LoadMe(second) = app.load_me(true) else {
            panic!("no question")
        };
        app.update(Msg::MeLoaded(second, Ok(me("pedro.r")), None));
        app.update(Msg::MeLoaded(first, Ok(me("lucia.m")), None));
        assert_eq!(app.session().unwrap().username, "pedro.r");
    }

    #[test]
    fn an_unknown_session_after_signing_in_is_closed() {
        let (mut app, _) = App::start("ceiba.test", Route::Login, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: true,
            mode: Mode::Server,
            open: false,
        })));
        answer_me(&mut app, Err(GatewayError::refused(401, "invalid_session")));
        app.update(Msg::UsernameChanged("lucia.m".to_owned()));
        app.update(Msg::PasswordChanged("Ceiba-2026!".to_owned()));
        let sent = app.update(Msg::LogInPressed);
        let Some(Command::LogIn { ticket, .. }) = sent.first() else {
            panic!("no sign-in")
        };
        let asked = app.update(Msg::LoggedIn(*ticket, Ok(())));
        let [Command::LoadMe(question)] = asked.as_slice() else {
            panic!("did not ask who is signed in")
        };
        // The cookie is set, but who it opens cannot be told: the session
        // is closed rather than left behind a screen that shows nobody.
        let commands = app.update(Msg::MeLoaded(
            *question,
            Err(GatewayError::Unreachable),
            None,
        ));
        assert!(app.session().is_none());
        assert!(matches!(commands.as_slice(), [Command::LogOut(_)]));
    }

    /// Signs in on the login screen and answers that who is signed in
    /// cannot be told: the commands that answer carries.
    fn sign_in_left_open(app: &mut App) -> Vec<Command> {
        app.update(Msg::UsernameChanged("lucia.m".to_owned()));
        app.update(Msg::PasswordChanged("Ceiba-2026!".to_owned()));
        let sent = app.update(Msg::LogInPressed);
        let Some(Command::LogIn { ticket, .. }) = sent.first() else {
            panic!("no sign-in")
        };
        let asked = app.update(Msg::LoggedIn(*ticket, Ok(())));
        let [Command::LoadMe(question)] = asked.as_slice() else {
            panic!("did not ask who is signed in")
        };
        app.update(Msg::MeLoaded(
            *question,
            Err(GatewayError::Unreachable),
            None,
        ))
    }

    fn signed_out_app() -> App {
        let (mut app, _) = App::start("ceiba.test", Route::Login, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: true,
            mode: Mode::Server,
            open: false,
        })));
        answer_me(&mut app, Err(GatewayError::refused(401, "invalid_session")));
        app
    }

    #[test]
    fn a_confirmed_close_of_the_session_left_open_keeps_the_login_screen() {
        let mut app = signed_out_app();
        let [Command::LogOut(close)] = sign_in_left_open(&mut app)[..] else {
            panic!("the session was not closed")
        };
        let notice = app.screen().clone();
        assert!(app.update(Msg::LoggedOut(close, Ok(()))).is_empty());
        assert!(!app.sign_out_failed());
        assert!(app.session().is_none());
        // The notice of why nobody is signed in stays.
        assert_eq!(app.screen(), &notice);
    }

    #[test]
    fn a_failed_close_of_the_session_left_open_says_so_and_tries_again() {
        let mut app = signed_out_app();
        let [Command::LogOut(close)] = sign_in_left_open(&mut app)[..] else {
            panic!("the session was not closed")
        };
        app.update(Msg::LoggedOut(close, Err(GatewayError::Unreachable)));
        assert!(app.sign_out_failed());
        assert!(app.session().is_none());
        let again = app.update(Msg::LogOutPressed);
        let [Command::LogOut(retry)] = again[..] else {
            panic!("did not try again")
        };
        // A second press while the server answers only races it.
        assert!(app.update(Msg::LogOutPressed).is_empty());
        app.update(Msg::LoggedOut(retry, Ok(())));
        assert!(!app.sign_out_failed());
        assert!(matches!(app.screen(), Screen::Login(_)));
    }

    #[test]
    fn a_new_sign_in_makes_a_failed_close_of_an_older_session_moot() {
        let mut app = signed_out_app();
        let [Command::LogOut(close)] = sign_in_left_open(&mut app)[..] else {
            panic!("the session was not closed")
        };
        answer_me(&mut app, Ok(me("lucia.m")));
        app.update(Msg::LoggedOut(close, Err(GatewayError::Unreachable)));
        assert!(!app.sign_out_failed());
        assert_eq!(app.session().unwrap().username, "lucia.m");
    }

    #[test]
    fn who_was_signed_in_before_a_confirmed_sign_out_does_not_come_back() {
        let (mut app, _) = signed_in(Route::Projects);
        // A sign-in whose form is gone asks who the cookie opens.
        let Command::LoadMe(question) = app.load_me(true) else {
            panic!("no question")
        };
        let [Command::LogOut(out)] = app.update(Msg::LogOutPressed)[..] else {
            panic!("no sign-out")
        };
        app.update(Msg::LoggedOut(out, Ok(())));
        app.update(Msg::MeLoaded(question, Ok(me("pedro.r")), None));
        assert!(app.session().is_none());
        assert!(matches!(app.screen(), Screen::Login(_)));
    }

    #[test]
    fn a_sign_in_waits_for_the_close_of_the_session_left_open() {
        let mut app = signed_out_app();
        let [Command::LogOut(close)] = sign_in_left_open(&mut app)[..] else {
            panic!("the session was not closed")
        };
        app.update(Msg::UsernameChanged("lucia.m".to_owned()));
        app.update(Msg::PasswordChanged("Ceiba-2026!".to_owned()));
        // Sent now, the answer of the close could clear its cookie.
        assert!(app.update(Msg::LogInPressed).is_empty());
        assert!(matches!(app.screen(), Screen::Login(form) if form.is_sending()));
        let after = app.update(Msg::LoggedOut(close, Ok(())));
        let [Command::LogIn { ticket, .. }] = after[..] else {
            panic!("the sign-in did not go")
        };
        // Sent after the close, its session is the one to show.
        let asked = app.update(Msg::LoggedIn(ticket, Ok(())));
        assert!(matches!(asked.as_slice(), [Command::LoadMe(_)]));
    }

    #[test]
    fn a_sign_in_answered_after_a_confirmed_sign_out_is_closed_not_shown() {
        let (mut app, _) = App::start("ceiba.test", Route::Login, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(ServerInfo {
            founded: true,
            mode: Mode::Server,
            open: false,
        })));
        answer_me(&mut app, Err(GatewayError::refused(401, "invalid_session")));
        // A's sign-in is sent, and its form left for «Registrarse».
        app.update(Msg::UsernameChanged("lucia.m".to_owned()));
        app.update(Msg::PasswordChanged("Ceiba-2026!".to_owned()));
        let sent = app.update(Msg::LogInPressed);
        let Some(Command::LogIn { ticket: late, .. }) = sent.first() else {
            panic!("no sign-in")
        };
        let late = *late;
        // Meanwhile B is signed in, and signs out.
        answer_me(&mut app, Ok(me("pedro.r")));
        let [Command::LogOut(out)] = app.update(Msg::LogOutPressed)[..] else {
            panic!("no sign-out")
        };
        app.update(Msg::LoggedOut(out, Ok(())));
        // A's answer arrives last: the cookie it set is closed.
        let commands = app.update(Msg::LoggedIn(late, Ok(())));
        let [Command::LogOut(close)] = commands[..] else {
            panic!("the late session was not closed")
        };
        assert!(app.session().is_none());
        app.update(Msg::LoggedOut(close, Ok(())));
        assert!(app.session().is_none());
        assert!(!app.sign_out_failed());
    }

    #[test]
    fn who_is_signed_in_is_asked_again_after_a_confirmed_sign_out() {
        let (mut app, _) = signed_in(Route::Projects);
        let [Command::LogOut(out)] = app.update(Msg::LogOutPressed)[..] else {
            panic!("no sign-out")
        };
        // A sign-in whose form is gone asks while the sign-out waits.
        let Command::LoadMe(during) = app.load_me(true) else {
            panic!("no question")
        };
        let after = app.update(Msg::LoggedOut(out, Ok(())));
        let [Command::LoadMe(again)] = after[..] else {
            panic!("did not ask again")
        };
        // What was seen before the sign-out does not bring it back.
        app.update(Msg::MeLoaded(during, Ok(me("lucia.m")), None));
        assert!(app.session().is_none());
        app.update(Msg::MeLoaded(
            again,
            Err(GatewayError::refused(401, "invalid_session")),
            None,
        ));
        assert!(app.session().is_none());
        assert!(matches!(app.screen(), Screen::Login(_)));
    }

    #[test]
    fn who_was_signed_in_before_the_session_ended_does_not_come_back() {
        let (mut app, _) = signed_in(Route::Projects);
        let Command::LoadMe(question) = app.load_me(true) else {
            panic!("no question")
        };
        let list = app.update(Msg::Navigate(Route::Projects));
        app.update(Msg::ProjectsLoaded(
            list_ticket(&list),
            Err(GatewayError::refused(401, "invalid_session")),
        ));
        assert!(app.session().is_none());
        app.update(Msg::MeLoaded(question, Ok(me("pedro.r")), None));
        assert!(app.session().is_none());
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
            Err(GatewayError::refused(409, "project_key_taken")),
        ));
        app.update(Msg::CreateNameChanged("Portal ".to_owned()));
        assert!(app.create_dialog().unwrap().key_error().is_some());
        app.update(Msg::CreateNameChanged("Clientes".to_owned()));
        assert_eq!(app.create_dialog().unwrap().key(), "CLI");
        assert_eq!(app.create_dialog().unwrap().key_error(), None);
    }

    // Local mode (E13-1, D63).

    fn local(open: bool) -> ServerInfo {
        ServerInfo {
            founded: open,
            mode: Mode::Local,
            open,
        }
    }

    /// The first launch of a desktop, with its questions answered (E11-4) and
    /// the two fields filled in.
    fn first_launch() -> App {
        let (mut app, _) = App::start("ceiba.localhost", Route::Projects, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(local(false))));
        app.update(Msg::UseChosen(WorkspaceUse::Personal));
        app.update(Msg::QuestionsAnswered);
        app.update(Msg::EntryChanged(
            EntryField::OrganizationName,
            "Mi taller".to_owned(),
        ));
        app.update(Msg::EntryChanged(EntryField::Username, "ana".to_owned()));
        app
    }

    fn open_ticket(commands: &[Command]) -> Ticket {
        commands
            .iter()
            .find_map(|command| match command {
                Command::OpenWorkspace(ticket, _) => Some(*ticket),
                _ => None,
            })
            .expect("the workspace was not opened")
    }

    fn workspace_form(app: &App) -> &EntryForm {
        match app.screen() {
            Screen::Entry(form) if form.kind == EntryKind::Workspace => form,
            other => panic!("not on the first launch: {other:?}"),
        }
    }

    #[test]
    fn the_first_launch_waits_for_the_local_account_before_sending_again() {
        let mut app = first_launch();
        let ticket = open_ticket(&app.update(Msg::EntrySubmitted));
        let commands = app.update(Msg::WorkspaceOpened(ticket, Ok(())));
        assert!(matches!(commands.as_slice(), [Command::LoadMe(_)]));
        assert!(workspace_form(&app).is_sending());
        assert!(app.update(Msg::EntrySubmitted).is_empty());
        answer_me(&mut app, Ok(me("ana")));
        assert!(matches!(app.screen(), Screen::Projects(_)));
        assert_eq!(app.route(), &Route::Projects);
    }

    #[test]
    fn moving_around_while_the_local_account_loads_shows_no_login() {
        let mut app = first_launch();
        let ticket = open_ticket(&app.update(Msg::EntrySubmitted));
        app.update(Msg::WorkspaceOpened(ticket, Ok(())));
        let commands = app.update(Msg::Navigate(Route::Projects));
        assert!(!matches!(app.screen(), Screen::Login(_)));
        assert!(!commands.iter().any(|c| matches!(c, Command::LoadMe(_))));
        answer_me(&mut app, Ok(me("ana")));
        assert!(matches!(app.screen(), Screen::Projects(_)));
    }

    #[test]
    fn an_older_answer_of_opening_the_workspace_changes_nothing() {
        let mut app = first_launch();
        let old = open_ticket(&app.update(Msg::EntrySubmitted));
        app.update(Msg::WorkspaceOpened(
            old,
            Err(GatewayError::refused(500, "internal")),
        ));
        let new = open_ticket(&app.update(Msg::EntrySubmitted));
        assert!(app.update(Msg::WorkspaceOpened(old, Ok(()))).is_empty());
        assert!(workspace_form(&app).is_sending());
        assert_eq!(workspace_form(&app).pending, Some(new));
    }

    #[test]
    fn a_late_closed_answer_does_not_bring_back_the_first_launch() {
        let mut app = first_launch();
        let ticket = open_ticket(&app.update(Msg::EntrySubmitted));
        app.update(Msg::WorkspaceOpened(ticket, Ok(())));
        answer_me(&mut app, Ok(me("ana")));
        app.update(Msg::ServerLoaded(Ok(local(false))));
        assert!(matches!(app.screen(), Screen::Projects(_)));
        app.update(Msg::Navigate(Route::Projects));
        assert!(matches!(app.screen(), Screen::Projects(_)));
    }

    #[test]
    fn a_late_open_answer_after_a_failed_account_shows_no_login() {
        let (mut app, _) = App::start("ceiba.localhost", Route::Projects, Language::Spanish);
        app.update(Msg::ServerLoaded(Ok(local(true))));
        answer_me(&mut app, Err(GatewayError::Unreachable));
        assert_eq!(
            workspace_form(&app).notice,
            Some(EntryNotice::Failed(Failure::Unreachable))
        );
        app.update(Msg::ServerLoaded(Ok(local(true))));
        app.update(Msg::Navigate(Route::Projects));
        assert!(!matches!(app.screen(), Screen::Login(_)));
        answer_me(&mut app, Ok(me("ana")));
        assert!(matches!(app.screen(), Screen::Projects(_)));
    }

    #[test]
    fn a_mode_learned_late_takes_away_what_local_mode_has_not() {
        let (mut app, _) = App::start("ceiba.localhost", Route::Organization, Language::Spanish);
        app.update(Msg::ServerLoaded(Err(GatewayError::Unreachable)));
        let commands = answer_me(&mut app, Ok(me("ana")));
        assert!(commands.iter().any(|c| matches!(c, Command::LoadServer)));
        app.update(Msg::ServerLoaded(Ok(local(true))));
        assert!(app.is_local());
        assert_eq!(app.route(), &Route::Projects);
        assert!(matches!(app.screen(), Screen::Projects(_)));
    }
}
