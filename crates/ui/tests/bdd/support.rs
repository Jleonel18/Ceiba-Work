//! Test doubles: a fake system behind the `Gateway` port, the browser
//! storage and the clipboard in memory.

use ceiba_ui::screens::board::Board;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

use ceiba_ui::gateway::{
    AccessLevel, AccessTokenInfo, AccessTokenStatus, AccessTokens, AccountId, EmailSettings,
    FilterDraft, Gateway, GatewayError, GitHubItem, GitHubItemKind, GitHubProblem,
    GitHubRepository, IssueGitHub, IssueHistoryEntry, IssueHistoryKind, IssueHistoryPage,
    IssueWatcher, IssuedResetCode, Me, Mode, MyOrganization, NamedOrganization, NewAccessToken,
    NewAccount, NewOrganization, NewProject, NewSprint, NewWorkspace, Notification, OpenedProject,
    OrganizationId, OrganizationMember, OrganizationPlugins, OrganizationProject, OrganizationRole,
    OwnershipTransfer, OwnershipTransferId, PluginChoice, PluginInfo, ProjectEdit, ProjectGitHub,
    ProjectId, ProjectMembership, ProjectPlugin, ProjectRole, ProjectRules, ProjectSummary,
    ProjectTemplate, PullState, SavedFilter, SavedPlugins, SearchResult, ServerInfo, SessionId,
    SessionInfo, SessionStatus, Sprint, SprintEdit, SprintState, Version, VersionDraft,
    VersionState,
};
use ceiba_ui::gateway::{ActivityEntry, ActivityPage, BoardMode, Burndown, Reports};
use ceiba_ui::gateway::{
    AiIdea, AiModel, AiProvider, AiReply, AiTurn, BoardColumn, BoardIssue, BoardStatus,
    ColumnDraft, FileContent, IssueAttachment, IssueComment, IssueEdit, IssueId, IssueType,
    NewIssue, Placement, ProjectAi, StatusGroup, StatusId, Workflow, WorkflowChange,
};
use ceiba_ui::gateway::{ChangedIssues, DeletedIssues, IssuesChange, RefusedIssue};
use ceiba_ui::gateway::{ImportFailure, ImportPreview, ImportReport, Separator};
use ceiba_ui::{Clipboard, Language, Storage};

/// The password every account of the scenarios has unless one is given.
pub const DEFAULT_PASSWORD: &str = "correcta-larga-1";

/// The entries of a page of history when none is asked for (D50).
pub const HISTORY_PAGE: usize = 50;

/// A call of the gateway, to count and to fail on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Call {
    Server,
    Found,
    OpenWorkspace,
    Register,
    PluginCatalogue,
    PluginChoice,
    ChoosePlugins,
    ErasePluginData,
    DownloadPlugin,
    Notifications,
    UnreadNotifications,
    MarkNotificationsRead,
    CompleteReset,
    LogIn,
    LogOut,
    Me,
    ListSessions,
    CloseSession,
    Emails,
    SaveEmails,
    AccessTokens,
    CreateAccessToken,
    RevokeAccessToken,
    ChangePassword,
    DeactivateAccount,
    ReactivateAccount,
    ListMembers,
    TeamCode,
    RegenerateTeamCode,
    RenameOrganization,
    LeaveOrganization,
    IssueResetCode,
    Expel,
    ChangeOrganizationRole,
    OrganizationProjects,
    AdministerProject,
    OwnershipTransfer,
    OfferOwnership,
    AcceptOwnership,
    Readmit,
    ListProjects,
    OpenProject,
    EditProject,
    ChangeProjectRules,
    DeleteProject,
    CreateProject,
    JoinProject,
    JoinOrganization,
    FoundAnother,
    ListProjectMembers,
    AddProjectMember,
    ChangeProjectRole,
    RemoveProjectMember,
    ProjectCode,
    RegenerateProjectCode,
    Workflow,
    ChangeWorkflow,
    ListIssues,
    CreateIssue,
    EditIssue,
    MoveIssue,
    RankIssue,
    DeleteIssue,
    ListComments,
    ListAttachments,
    AttachFile,
    RemoveAttachment,
    AddComment,
    ListWatchers,
    ProjectGitHub,
    ProjectPlugins,
    TurnProjectPlugin,
    ConnectRepository,
    DisconnectRepository,
    SyncRepository,
    IssueGitHub,
    Ai,
    ConnectAi,
    DisconnectAi,
    AskAi,
    WatchIssue,
    UnwatchIssue,
    IssueHistory,
    Activity,
    Reports,
    ListSprints,
    CreateSprint,
    EditSprint,
    StartSprint,
    CloseSprint,
    ListVersions,
    CreateVersion,
    EditVersion,
    ReleaseVersion,
    Search,
    Filters,
    SaveFilter,
    EditFilter,
    DeleteFilter,
    ChangeIssues,
    DeleteIssues,
    ExportIssues,
    PreviewImport,
    ImportIssues,
}

/// The account of a username, as the fake API names it: `id-<username>`,
/// so a step can go from one to the other.
pub fn account_of(username: &str) -> AccountId {
    AccountId(format!("id-{username}"))
}

pub fn username_of(account: &AccountId) -> String {
    account
        .0
        .strip_prefix("id-")
        .unwrap_or(&account.0)
        .to_owned()
}

#[derive(Debug, Clone)]
pub struct FakeAccount {
    pub password: String,
    pub email: String,
    pub role: OrganizationRole,
    /// The person deactivated it (E1-10).
    pub deactivated: bool,
    /// Organization name → expelled.
    pub organizations: BTreeMap<String, bool>,
}

#[derive(Debug, Clone)]
pub struct FakeSession {
    pub id: String,
    pub username: String,
    pub device: Option<String>,
    pub status: SessionStatus,
}

#[derive(Debug, Clone)]
pub struct FakeProject {
    pub id: ProjectId,
    pub organization: String,
    pub key: String,
    pub name: String,
    /// The keys it had (E2-4).
    pub aliases: Vec<String>,
    pub description: Option<String>,
    pub revision: u32,
    /// Its rules (E2-6).
    pub rules: ProjectRules,
    pub code: Option<String>,
    pub members: HashMap<String, ProjectRole>,
    /// Removed by an admin: the code does not let them back in (D33).
    pub removed: HashSet<String>,
    /// Its workflow: the columns of its board (E5-1). `None` while the
    /// server is still preparing it (D37).
    pub workflow: Option<Workflow>,
    /// Its issues, by number (E4-1, D43).
    pub issues: Vec<BoardIssue>,
    /// The next number of an issue.
    pub next_issue: u32,
    /// Sprints shown by the planning tab (E6-1).
    pub sprints: Vec<Sprint>,
    /// The versions, released or not, by age (E7-1).
    pub versions: Vec<Version>,
    /// What happened in it, the newest first (E10-2).
    pub activity: Vec<ActivityEntry>,
    /// How it is going (E10-1), without its burndown, and the one of each
    /// sprint.
    pub reports: Reports,
    pub burndowns: Vec<Burndown>,
    /// The next sprint number, used for deterministic fake timestamps.
    pub next_sprint: u32,
    /// Its saved filters (E8-2).
    pub filters: Vec<SavedFilter>,
}

/// The columns of the Scrum template, named in `language` (D37).
pub fn template_workflow(server: &FakeServer, language: Language) -> Workflow {
    let names = match language {
        Language::Spanish => ["Por hacer", "En curso", "Hecho"],
        Language::English => ["To do", "In progress", "Done"],
    };
    let groups = [
        StatusGroup::ToDo,
        StatusGroup::InProgress,
        StatusGroup::Done,
    ];
    let statuses: Vec<BoardStatus> = names
        .iter()
        .zip(groups)
        .map(|(name, group)| BoardStatus {
            id: StatusId(server.new_id()),
            name: (*name).to_owned(),
            group,
            retiring: false,
        })
        .collect();
    let default_done = statuses[2].id.clone();
    Workflow {
        statuses,
        columns: Vec::new(),
        default_done,
        mode: BoardMode::Sprint,
    }
}

/// A move asked for: the issue, from, to, placement and neighbour status.
pub type MoveRequest = (IssueId, StatusId, StatusId, Placement, Option<StatusId>);

/// The workflow as the API writes it (D98). The fake stores in `columns`
/// only which statuses are together and the limits, so that the scenarios
/// may change the statuses directly: here every status gets its column, a run of
/// consecutive ones, and a column left with one is named like it.
fn shown(workflow: &Workflow) -> Workflow {
    let mut columns: Vec<(Option<usize>, BoardColumn)> = Vec::new();
    for status in &workflow.statuses {
        let stored = workflow
            .columns
            .iter()
            .position(|column| column.statuses.contains(&status.id));
        match columns.last_mut() {
            Some((last, column)) if stored.is_some() && *last == stored => {
                if let Some(index) = stored {
                    column.name = workflow.columns[index].name.clone();
                }
                column.statuses.push(status.id.clone());
            }
            _ => columns.push((
                stored,
                BoardColumn {
                    name: status.name.clone(),
                    statuses: vec![status.id.clone()],
                    wip_limit: stored.and_then(|index| workflow.columns[index].wip_limit),
                },
            )),
        }
    }
    Workflow {
        columns: columns.into_iter().map(|(_, column)| column).collect(),
        ..workflow.clone()
    }
}

/// The system as the API shows it, kept in memory. It answers the stable
/// error codes of the API (D27, D30); the rules of the domain it does not
/// repeat are tried with [`FakeServer::fail_next`].
#[derive(Debug, Default)]
pub struct FakeServer {
    /// Whether this fake API runs locally inside the desktop.
    pub local: Cell<bool>,
    /// What a query finds and how it is written (E8-1): the keys of the
    /// issues. A query with no answer here finds every issue.
    pub search_answers: RefCell<HashMap<String, (Vec<String>, String)>>,
    pub search_requests: RefCell<Vec<(String, Language)>>,
    /// Every export asked for (E8-5).
    pub export_requests: RefCell<Vec<(String, Language, Separator)>>,
    /// Every look at a file and every import: whether to create statuses.
    pub looks: RefCell<Vec<bool>>,
    pub imports: RefCell<Vec<bool>>,
    /// What a look answers, by whether statuses would be created.
    pub previews: RefCell<HashMap<bool, ImportPreview>>,
    /// How many issues an import creates, one by default, and the rows it
    /// says failed.
    pub import_creates: Cell<Option<u32>>,
    pub import_failures: RefCell<Vec<ImportFailure>>,
    /// Every change of many issues asked for (E8-4).
    pub change_requests: RefCell<Vec<(Vec<IssueId>, IssuesChange)>>,
    /// Every deletion of many issues asked for (E8-4).
    pub bulk_deletions: RefCell<Vec<Vec<IssueId>>>,
    /// The issues refused in a change or deletion of many, by key, with
    /// the code.
    pub bulk_refusals: RefCell<HashMap<String, String>>,
    /// The local account, once the workspace has been opened.
    pub local_account: RefCell<Option<String>>,
    /// What the organization chose (E11-4).
    pub plugins: RefCell<ceiba_ui::gateway::PluginChoice>,
    /// Those its projects turned off (E11-3).
    pub plugins_off: RefCell<Vec<String>>,
    /// The plugins that stored something of it (E11-2).
    pub plugin_data: RefCell<Vec<String>>,
    /// Those whose program is downloaded (E11-5), and the ones downloaded.
    pub apart: RefCell<Vec<String>>,
    pub downloaded: RefCell<Vec<String>>,
    /// The notifications of the person of this browser (E9-1), newest first.
    pub notifications: RefCell<Vec<Notification>>,
    /// How many unread the server counts in each organization that uses the
    /// plugin (E9-3), by its name.
    pub unread_in: RefCell<BTreeMap<String, usize>>,
    /// What the person of this browser chose of the emails (E15-3).
    pub emails: Cell<Option<(bool, ceiba_ui::Language)>>,
    /// The server has a mail server.
    pub can_send_email: Cell<bool>,
    /// The personal tokens of the person of this browser (E1-12).
    pub access_tokens: RefCell<Vec<AccessTokenInfo>>,
    pub organizations: RefCell<BTreeMap<String, OrganizationId>>,
    /// The server lets nobody found one more (E18-1).
    pub no_founding: Cell<bool>,
    pub team_codes: RefCell<BTreeMap<String, String>>,
    /// The role of an account in one organization, by username and name,
    /// where it is not the one of the account (E18-3).
    pub roles: RefCell<HashMap<(String, String), OrganizationRole>>,
    /// Who left an organization on their own, by username and name (E18-9).
    pub gone: RefCell<HashSet<(String, String)>>,
    /// The organization whose next answer about a project fails (E18-3).
    pub fails_in: RefCell<Option<String>>,
    /// The only organization the notifications are of; any, by default.
    pub notified_in: RefCell<Option<String>>,
    pub accounts: RefCell<BTreeMap<String, FakeAccount>>,
    pub projects: RefCell<Vec<FakeProject>>,
    /// The account of this browser's session, if it has one.
    pub session: RefCell<Option<String>>,
    /// The session of this browser among `sessions`.
    pub browser_session: RefCell<Option<String>>,
    pub sessions: RefCell<Vec<FakeSession>>,
    /// One-time codes not used yet → their account.
    pub reset_codes: RefCell<HashMap<String, String>>,
    /// The code the last use of a one-time code sent.
    pub sent_reset_code: RefCell<Option<String>>,
    pub next_reset_code: RefCell<Option<String>>,
    pub next_team_code: RefCell<Option<String>>,
    pub next_project_code: RefCell<Option<String>>,
    pub calls: RefCell<Vec<Call>>,
    pub failures: RefCell<HashMap<Call, GatewayError>>,
    /// Calls the server carries out but whose answer never reaches the
    /// browser: it sees them fail as unreachable.
    pub lost: RefCell<Vec<Call>>,
    /// The pending transfer of each organization (E18-5): who offers it and
    /// to whom.
    pub transfers: RefCell<BTreeMap<String, OwnershipTransfer>>,
    /// How many were offered: each one has its own identifier.
    pub offers: Cell<u32>,
    /// The language the last request to create a project carried (D37).
    pub created_in: RefCell<Option<Language>>,
    /// The template of the last project created (E2-7).
    pub created_from: RefCell<Option<ProjectTemplate>>,
    /// Every issue asked to be created, refused or not (E4-1).
    pub issue_requests: RefCell<Vec<NewIssue>>,
    /// Every edit of an issue asked for, refused or not (E4-2).
    pub edit_requests: RefCell<Vec<(IssueId, IssueEdit)>>,
    /// Every move of an issue asked for, refused or not (E4-3).
    pub move_requests: RefCell<Vec<MoveRequest>>,
    /// Every order of an issue in the backlog asked for, refused or not
    /// (E6-4).
    pub rank_requests: RefCell<Vec<(IssueId, Placement)>>,
    /// The `neighbour_sprint` of each of them (D100): absent, none or one.
    pub rank_sprints: RefCell<Vec<Option<Option<String>>>>,
    /// Every deletion of an issue asked for, refused or not (E4-8).
    pub delete_requests: RefCell<Vec<IssueId>>,
    /// How many subtasks each one accepted to lose (E2-6).
    pub accepted_subtasks: RefCell<Vec<usize>>,
    /// The comments written in the scenario, by issue and in order (E4-4).
    pub comments: RefCell<Vec<(IssueId, IssueComment)>>,
    /// The repositories connected, all of the only project that a scenario
    /// of GitHub has (E12-1).
    pub repositories: RefCell<Vec<GitHubRepository>>,
    /// The key each provider of the AI accepts (E14-2, E14-8).
    pub ai_keys: RefCell<Vec<(String, String)>>,
    pub ai_provider: RefCell<String>,
    /// The model the organization is connected with.
    pub ai_model: RefCell<Option<String>>,
    /// What came with the last question (E14-4).
    pub ai_turns: RefCell<Vec<AiTurn>>,
    /// The name of the repository that exists in GitHub, and its token.
    pub in_github: RefCell<Option<(String, String)>>,
    pub token_revoked: Cell<bool>,
    pub no_secret_key: Cell<bool>,
    /// The watchers configured by a scenario or added in the panel (E4-7).
    pub watchers: RefCell<Vec<(IssueId, IssueWatcher)>>,
    /// The current account and issue in each watch request (E4-7).
    pub watch_requests: RefCell<Vec<(IssueId, AccountId)>>,
    /// The history configured by a scenario (E4-7).
    pub issue_history: RefCell<Vec<(IssueId, IssueHistoryEntry)>>,
    /// The cursor of every history request, in order (D50).
    pub history_cursors: RefCell<Vec<Option<String>>>,
    /// Issues whose history was explicitly configured to be empty (E4-7).
    pub empty_histories: RefCell<HashSet<IssueId>>,
    /// The files of the issues, in order (E4-6).
    pub attachments: RefCell<Vec<(IssueId, IssueAttachment)>>,
    /// Every comment asked to be written, refused or not (E4-4).
    pub comment_requests: RefCell<Vec<(IssueId, String)>>,
    /// The keys of the issues deleted, in order (E4-8).
    pub deleted_keys: RefCell<Vec<String>>,
    /// Every requested start of a sprint, with the displayed revision (E6-2).
    pub start_requests: RefCell<Vec<(String, u64)>>,
    /// Every requested close of a sprint: the sprint, the revision and where
    /// its unfinished issues go (E6-3).
    pub close_requests: RefCell<Vec<(String, u64, Option<String>)>>,
    /// Every requested release of a version, the same way (E7-1).
    pub release_requests: RefCell<Vec<(String, u64, Option<String>)>>,
    /// When set, the unfinished issues of a closed sprint move only after
    /// this many more reads of the issues, as the reaction of the real
    /// server does an instant after the answer (D56).
    pub release_after_reads: Cell<Option<u32>>,
    /// The move of the issues of a closed sprint still to happen: the
    /// project key, the sprint and where they go.
    pub pending_release: RefCell<Option<(String, String, Option<String>)>>,
    /// The open issues of a version released are not moved yet (E7-2).
    pub versions_move_late: Cell<bool>,
    /// Every change of a workflow asked for, refused or not (E5-1).
    pub workflow_changes: RefCell<Vec<WorkflowChange>>,
    /// The statuses that have issues: removing one brings it back to the
    /// workflow and answers `status_has_issues` (D42).
    pub statuses_with_issues: RefCell<Vec<StatusId>>,
    /// Someone else starts removing this status right before the next
    /// change of the workflow arrives (D42).
    pub retiring_before_next_change: RefCell<Option<StatusId>>,
    next_id: Cell<u32>,
}

impl FakeServer {
    /// The chosen plugins whose program is not on the computer (E11-5).
    fn missing_of(&self, chosen: &[String]) -> Vec<String> {
        let (apart, downloaded) = (self.apart.borrow(), self.downloaded.borrow());
        let mut missing = chosen.to_vec();
        missing.retain(|id| apart.contains(id) && !downloaded.contains(id));
        missing
    }

    /// Whether the projects use it: chosen, and not turned off (E11-3).
    fn uses(&self, id: &str) -> bool {
        let chosen = self.plugins.borrow().chosen.iter().any(|one| one == id);
        chosen && !self.plugins_off.borrow().iter().any(|off| off == id)
    }

    fn plugins_of_project(&self) -> Vec<ProjectPlugin> {
        let chosen = &self.plugins.borrow().chosen;
        let per_project = ["notifications", "github", "mcp", "ai"].into_iter();
        per_project
            .filter(|id| chosen.iter().any(|one| one == id))
            .map(|id| ProjectPlugin {
                id: id.to_owned(),
                on: self.uses(id),
            })
            .collect()
    }

    /// `on`: whether whoever is asked about, the project or the organization,
    /// uses it.
    fn ai_of(&self, organization: &OrganizationId, on: bool) -> Result<ProjectAi, GatewayError> {
        let manages = self.acting(organization)?.2.manages_plugins();
        let provider = |id: &str| AiProvider {
            id: id.to_owned(),
            models: ["best", "balanced", "fast"]
                .map(|model| AiModel {
                    id: model.to_owned(),
                    name: format!("{id} {model}"),
                })
                .into(),
        };
        let model = self.ai_model.borrow().clone().filter(|_| on);
        Ok(ProjectAi {
            on,
            provider: model.as_ref().map(|_| self.ai_provider.borrow().clone()),
            model,
            may_configure: on && manages,
            can_connect: on && !self.no_secret_key.get(),
            providers: ["claude", "openai", "gemini", "deepseek"]
                .map(provider)
                .into(),
        })
    }

    pub fn connected_with(&self, name: &str) -> GitHubRepository {
        GitHubRepository {
            id: self.new_id(),
            name: name.to_owned(),
            synced_at: None,
            problem: None,
        }
    }

    fn managing_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError> {
        let (_, role) = self.project_role(organization, project)?;
        if role != ProjectRole::Admin {
            return Err(Self::code("not_allowed"));
        }
        Ok(())
    }

    pub fn new_id(&self) -> String {
        let id = self.next_id.get() + 1;
        self.next_id.set(id);
        format!("0190f000-0000-7000-8000-{id:012}")
    }

    /// The organization goes by another name: what is kept by its name moves.
    pub fn rename(&self, before: &str, after: &str) {
        fn moved<V>(kept: &RefCell<BTreeMap<String, V>>, before: &str, after: &str) {
            let mut kept = kept.borrow_mut();
            if let Some(value) = kept.remove(before) {
                kept.insert(after.to_owned(), value);
            }
        }
        moved(&self.organizations, before, after);
        moved(&self.team_codes, before, after);
        for account in self.accounts.borrow_mut().values_mut() {
            if let Some(expelled) = account.organizations.remove(before) {
                account.organizations.insert(after.to_owned(), expelled);
            }
        }
    }

    /// `username` leaves it on their own, and its projects with it (E18-9).
    pub fn leave(&self, username: &str, organization: &str) {
        self.with_account(username, |account| {
            account.organizations.remove(organization)
        });
        let place = (username.to_owned(), organization.to_owned());
        self.gone.borrow_mut().insert(place);
        for project in self.projects.borrow_mut().iter_mut() {
            if project.organization == organization {
                project.members.remove(username);
            }
        }
    }

    pub fn add_organization(&self, name: &str) {
        let id = OrganizationId(self.new_id());
        self.organizations.borrow_mut().insert(name.to_owned(), id);
        self.team_codes
            .borrow_mut()
            .insert(name.to_owned(), "AAAA-BBBB-CCCC".to_owned());
    }

    pub fn add_account(&self, username: &str, organization: &str, password: &str) {
        let mut accounts = self.accounts.borrow_mut();
        let account = accounts
            .entry(username.to_owned())
            .or_insert_with(|| FakeAccount {
                password: password.to_owned(),
                email: format!("{username}@ejemplo.test"),
                role: OrganizationRole::Member,
                deactivated: false,
                organizations: BTreeMap::new(),
            });
        account.password = password.to_owned();
        account.organizations.insert(organization.to_owned(), false);
    }

    pub fn with_account<R>(&self, username: &str, change: impl FnOnce(&mut FakeAccount) -> R) -> R {
        let mut accounts = self.accounts.borrow_mut();
        let account = accounts
            .get_mut(username)
            .unwrap_or_else(|| panic!("no account {username:?}"));
        change(account)
    }

    /// A project of the fixtures: its board in Spanish, the default (D37).
    pub fn add_project(&self, organization: &str, key: &str, name: &str) -> ProjectId {
        self.add_project_in(organization, key, name, Language::Spanish)
    }

    /// A project whose board comes from the template in `language` (D37).
    pub fn add_project_in(
        &self,
        organization: &str,
        key: &str,
        name: &str,
        language: Language,
    ) -> ProjectId {
        let id = ProjectId(self.new_id());
        let workflow = template_workflow(self, language);
        self.projects.borrow_mut().push(FakeProject {
            id: id.clone(),
            organization: organization.to_owned(),
            key: key.to_owned(),
            name: name.to_owned(),
            aliases: Vec::new(),
            description: None,
            rules: ProjectRules::default(),
            revision: 1,
            code: None,
            members: HashMap::new(),
            removed: HashSet::new(),
            workflow: Some(workflow),
            issues: Vec::new(),
            next_issue: 1,
            sprints: Vec::new(),
            versions: Vec::new(),
            activity: Vec::new(),
            reports: Reports::default(),
            burndowns: Vec::new(),
            next_sprint: 1,
            filters: Vec::new(),
        });
        id
    }

    /// The project with `key`, for the steps: their keys never repeat
    /// across organizations, and two that did would be a mistake there.
    pub fn with_project<R>(&self, key: &str, change: impl FnOnce(&mut FakeProject) -> R) -> R {
        let mut projects = self.projects.borrow_mut();
        let mut found = projects.iter_mut().filter(|project| project.key == key);
        let project = found
            .next()
            .unwrap_or_else(|| panic!("no project with key {key:?}"));
        assert!(found.next().is_none(), "two projects with key {key:?}");
        change(project)
    }

    pub fn with_project_id<R>(
        &self,
        id: &ProjectId,
        change: impl FnOnce(&mut FakeProject) -> R,
    ) -> R {
        let mut projects = self.projects.borrow_mut();
        let project = projects
            .iter_mut()
            .find(|project| project.id == *id)
            .unwrap_or_else(|| panic!("no project with id {id:?}"));
        change(project)
    }

    /// Opens a session for `username` in this browser, from `device`.
    pub fn open_session(&self, username: &str, device: Option<&str>) -> String {
        let id = self.new_id();
        self.sessions.borrow_mut().push(FakeSession {
            id: id.clone(),
            username: username.to_owned(),
            device: device.map(str::to_owned),
            status: SessionStatus::Active,
        });
        *self.session.borrow_mut() = Some(username.to_owned());
        *self.browser_session.borrow_mut() = Some(id.clone());
        id
    }

    /// The next call of this kind fails with `error`, once.
    pub fn fail_next(&self, call: Call, error: GatewayError) {
        self.failures.borrow_mut().insert(call, error);
    }

    pub fn count(&self, call: Call) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|made| **made == call)
            .count()
    }

    fn enter(&self, call: Call) -> Result<(), GatewayError> {
        self.calls.borrow_mut().push(call);
        match self.failures.borrow_mut().remove(&call) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// The answer to a call already carried out, unless it is lost on its
    /// way back.
    fn answer(&self, call: Call) -> Result<(), GatewayError> {
        let mut lost = self.lost.borrow_mut();
        match lost.iter().position(|one| *one == call) {
            Some(index) => {
                lost.remove(index);
                Err(GatewayError::Unreachable)
            }
            None => Ok(()),
        }
    }

    fn code(code: &str) -> GatewayError {
        refusal(code)
    }

    /// The look of the scenario, else one row ready to be created.
    fn preview_of(&self, create_statuses: bool) -> ImportPreview {
        let previews = self.previews.borrow();
        previews
            .get(&create_statuses)
            .or_else(|| previews.get(&false))
            .cloned()
            .unwrap_or_else(|| ImportPreview {
                rows: 1,
                ready: 1,
                ..ImportPreview::default()
            })
    }

    /// The account of the session, or `invalid_session`: the session of
    /// this browser must still be active, as the server checks (E1-3).
    fn signed_in(&self) -> Result<String, GatewayError> {
        if self.local.get() {
            return self
                .local_account
                .borrow()
                .clone()
                .ok_or_else(|| Self::code("invalid_session"));
        }
        let username = self
            .session
            .borrow()
            .clone()
            .ok_or_else(|| Self::code("invalid_session"))?;
        let current = self.browser_session.borrow().clone();
        let active = self.sessions.borrow().iter().any(|session| {
            Some(&session.id) == current.as_ref()
                && session.username == username
                && session.status == SessionStatus::Active
        });
        if !active {
            return Err(Self::code("invalid_session"));
        }
        Ok(username)
    }

    /// The name of the organization `id`, if the account works in it; one
    /// it does not belong to answers as a foreign one (D27).
    fn organization_of(&self, username: &str, id: &OrganizationId) -> Result<String, GatewayError> {
        let name = self
            .organizations
            .borrow()
            .iter()
            .find(|(_, known)| *known == id)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| Self::code("not_allowed"))?;
        let accounts = self.accounts.borrow();
        let expelled = accounts
            .get(username)
            .and_then(|account| account.organizations.get(&name))
            .copied();
        match expelled {
            Some(false) => Ok(name),
            _ => Err(Self::code("not_allowed")),
        }
    }

    /// The signed-in account, its organization's name and its role there.
    fn acting(
        &self,
        organization: &OrganizationId,
    ) -> Result<(String, String, OrganizationRole), GatewayError> {
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let role = self.role_in(&username, &name, self.accounts.borrow()[&username].role);
        Ok((username, name, role))
    }

    fn role_in(&self, username: &str, name: &str, usual: OrganizationRole) -> OrganizationRole {
        let place = (username.to_owned(), name.to_owned());
        self.roles.borrow().get(&place).copied().unwrap_or(usual)
    }

    /// Like [`Self::acting`], for what only the owner and the admins do.
    fn managing(&self, organization: &OrganizationId) -> Result<String, GatewayError> {
        let (username, name, role) = self.acting(organization)?;
        if !role.manages_members() {
            return Err(Self::code("not_allowed"));
        }
        let _ = username;
        Ok(name)
    }

    /// Takes the pending transfer to the person of the session, or says
    /// there is none for them.
    fn answered(
        &self,
        organization: &OrganizationId,
        id: &OwnershipTransferId,
    ) -> Result<OwnershipTransfer, GatewayError> {
        let (username, name, _) = self.acting(organization)?;
        let mut transfers = self.transfers.borrow_mut();
        match transfers.get(&name) {
            Some(pending) if pending.recipient == username && pending.id == *id => {}
            _ => return Err(Self::code("ownership_transfer_not_found")),
        }
        transfers
            .remove(&name)
            .ok_or_else(|| Self::code("ownership_transfer_not_found"))
    }

    /// Stores a new transfer, in the place of any other.
    pub fn offer(&self, organization: String, offered_by: String, recipient: String) {
        self.offers.set(self.offers.get() + 1);
        let transfer = OwnershipTransfer {
            id: OwnershipTransferId(format!("transfer-{}", self.offers.get())),
            offered_by,
            recipient,
            expires_at: "2027-01-06T10:00:00Z".to_owned(),
        };
        self.transfers.borrow_mut().insert(organization, transfer);
    }

    /// The recipient of the pending transfer becomes the owner.
    pub fn hand_over(&self, offered_by: &str, recipient: &str) {
        self.with_account(offered_by, |account| account.role = OrganizationRole::Admin);
        self.with_account(recipient, |account| account.role = OrganizationRole::Owner);
    }

    fn opened(project: &FakeProject, role: ProjectRole, template: bool) -> OpenedProject {
        OpenedProject {
            id: project.id.clone(),
            key: project.key.clone(),
            name: project.name.clone(),
            template: template.then_some(ProjectTemplate::Scrum),
            role,
            description: project.description.clone(),
            rules: project.rules,
            revision: project.revision,
        }
    }

    fn taken(&self, username: &str, email: &str) -> Result<(), GatewayError> {
        let accounts = self.accounts.borrow();
        if accounts.contains_key(username) {
            return Err(Self::code("username_taken"));
        }
        if accounts.values().any(|account| account.email == email) {
            return Err(Self::code("email_taken"));
        }
        Ok(())
    }

    /// The project of the organization, with the signed-in account's role.
    fn project_role(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(String, ProjectRole), GatewayError> {
        let (username, name, _) = self.acting(organization)?;
        let projects = self.projects.borrow();
        let found = projects
            .iter()
            .find(|candidate| candidate.id == *project && candidate.organization == name)
            .ok_or_else(|| Self::code("project_not_found"))?;
        let role = found
            .members
            .get(&username)
            .copied()
            .ok_or_else(|| Self::code("project_not_found"))?;
        Ok((username, role))
    }

    /// Whether the account may manage the planning of the project.
    fn planning(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError> {
        match self.project_role(organization, project)? {
            (_, ProjectRole::ReadOnly) => Err(Self::code("not_allowed")),
            _ => Ok(()),
        }
    }

    fn administering(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError> {
        let (username, role) = self.project_role(organization, project)?;
        if role != ProjectRole::Admin {
            return Err(Self::code("not_allowed"));
        }
        Ok(username)
    }

    fn generated(next: &RefCell<Option<String>>, fallback: String) -> String {
        next.borrow_mut().take().unwrap_or(fallback)
    }
}

/// Codes are compared as the server does: upper case, without dashes.
fn normalized_code(code: &str) -> String {
    code.chars()
        .filter(|character| *character != '-' && !character.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect()
}

fn valid_sprint_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
    {
        return false;
    }
    let year = date[..4].parse::<u32>().ok();
    let month = date[5..7].parse::<u32>().ok();
    let day = date[8..10].parse::<u32>().ok();
    let (Some(year), Some(month), Some(day)) = (year, month, day) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

impl Gateway for FakeServer {
    async fn server(&self) -> Result<ServerInfo, GatewayError> {
        self.enter(Call::Server)?;
        Ok(ServerInfo {
            founded: !self.organizations.borrow().is_empty(),
            mode: if self.local.get() {
                Mode::Local
            } else {
                Mode::Server
            },
            open: self.local.get() && self.local_account.borrow().is_some(),
        })
    }

    async fn open_workspace(&self, workspace: &NewWorkspace) -> Result<(), GatewayError> {
        self.enter(Call::OpenWorkspace)?;
        // Like `OpenLocalWorkspace`: the data first, then whether it is open.
        if workspace.username.chars().count() < 3 {
            return Err(Self::code("username_too_short"));
        }
        if workspace.organization_name.trim().is_empty() {
            return Err(Self::code("organization_name_missing"));
        }
        if self.local_account.borrow().is_some() {
            return Err(Self::code("registration_closed"));
        }
        self.add_organization(&workspace.organization_name);
        self.add_account(
            &workspace.username,
            &workspace.organization_name,
            DEFAULT_PASSWORD,
        );
        self.with_account(&workspace.username, |account| {
            account.role = OrganizationRole::Owner;
        });
        *self.local_account.borrow_mut() = Some(workspace.username.clone());
        Ok(())
    }

    async fn found_organization(&self, organization: &NewOrganization) -> Result<(), GatewayError> {
        self.enter(Call::Found)?;
        if !self.organizations.borrow().is_empty() {
            return Err(Self::code("registration_closed"));
        }
        self.add_organization(&organization.organization_name);
        self.add_account(
            &organization.username,
            &organization.organization_name,
            &organization.password,
        );
        self.with_account(&organization.username, |account| {
            account.email = organization.email.clone();
            account.role = OrganizationRole::Owner;
        });
        Ok(())
    }

    async fn plugin_catalogue(&self) -> Result<Vec<PluginInfo>, GatewayError> {
        self.enter(Call::PluginCatalogue)?;
        let plugin = |id: &str, for_teams, suggested_to_teams, needs: Option<&str>| PluginInfo {
            id: id.to_owned(),
            ready: matches!(id, "notifications" | "github" | "mcp" | "ai"),
            for_teams,
            suggested_to_teams,
            needs: needs.map(str::to_owned),
            apart: self.apart.borrow().iter().any(|one| one == id),
        };
        let mut plugins = vec![
            plugin("notifications", true, true, None),
            plugin("email", true, false, Some("notifications")),
            plugin("github", false, false, None),
        ];
        // Nobody reaches the desktop from outside (D73).
        if !self.local.get() {
            plugins.push(plugin("mcp", false, false, None));
        }
        plugins.push(plugin("ai", false, false, None));
        Ok(plugins)
    }

    async fn organization_plugins(
        &self,
        organization: &OrganizationId,
    ) -> Result<OrganizationPlugins, GatewayError> {
        self.enter(Call::PluginChoice)?;
        self.managing(organization)?;
        let choice = self.plugins.borrow().clone();
        let mut kept = self.plugin_data.borrow().clone();
        kept.retain(|id| !choice.chosen.contains(id));
        let missing = self.missing_of(&choice.chosen);
        Ok(OrganizationPlugins {
            choice,
            kept,
            missing,
        })
    }

    async fn erase_plugin_data(
        &self,
        organization: &OrganizationId,
        plugin: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::ErasePluginData)?;
        self.managing(organization)?;
        if self.plugins.borrow().chosen.iter().any(|id| id == plugin) {
            return Err(Self::code("plugin_in_use"));
        }
        self.plugin_data.borrow_mut().retain(|id| id != plugin);
        Ok(())
    }

    async fn choose_plugins(
        &self,
        organization: &OrganizationId,
        choice: &PluginChoice,
    ) -> Result<SavedPlugins, GatewayError> {
        self.enter(Call::ChoosePlugins)?;
        self.managing(organization)?;
        let mut stored = self.plugins.borrow_mut();
        if stored.revision != choice.revision {
            return Err(Self::code("changed_meanwhile"));
        }
        *stored = PluginChoice {
            revision: choice.revision + 1,
            ..choice.clone()
        };
        Ok(SavedPlugins {
            missing: self.missing_of(&stored.chosen),
            choice: stored.clone(),
        })
    }

    async fn download_plugin(
        &self,
        organization: &OrganizationId,
        plugin: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::DownloadPlugin)?;
        self.managing(organization)?;
        if !self.plugins.borrow().chosen.iter().any(|id| id == plugin) {
            return Err(Self::code("plugin_not_chosen"));
        }
        self.downloaded.borrow_mut().push(plugin.to_owned());
        Ok(())
    }

    async fn notifications(
        &self,
        organization: &OrganizationId,
    ) -> Result<Option<Vec<Notification>>, GatewayError> {
        self.enter(Call::Notifications)?;
        let (_, name, _) = self.acting(organization)?;
        let chosen = &self.plugins.borrow().chosen;
        let on = chosen.iter().any(|chosen| chosen == "notifications");
        if on
            && self
                .notified_in
                .borrow()
                .as_ref()
                .is_some_and(|only| *only != name)
        {
            return Ok(Some(Vec::new()));
        }
        Ok(on.then(|| self.notifications.borrow().clone()))
    }

    async fn unread_notifications(&self) -> Result<Vec<(OrganizationId, usize)>, GatewayError> {
        self.enter(Call::UnreadNotifications)?;
        let username = self.signed_in()?;
        let kept = self.unread_in.borrow();
        let organizations = self.organizations.borrow();
        let mine = kept
            .iter()
            .map(|(name, unread)| (organizations[name].clone(), *unread));
        Ok(mine
            .filter(|(id, _)| self.organization_of(&username, id).is_ok())
            .collect())
    }

    async fn mark_notifications_read(
        &self,
        organization: &OrganizationId,
        notifications: &[String],
    ) -> Result<(), GatewayError> {
        self.enter(Call::MarkNotificationsRead)?;
        self.acting(organization)?;
        for kept in self.notifications.borrow_mut().iter_mut() {
            kept.read |= notifications.contains(&kept.id);
        }
        Ok(())
    }

    async fn register(&self, account: &NewAccount) -> Result<(), GatewayError> {
        self.enter(Call::Register)?;
        let wanted = normalized_code(&account.team_code);
        let organization = self
            .team_codes
            .borrow()
            .iter()
            .find(|(_, code)| normalized_code(code) == wanted)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| Self::code("invalid_team_code"))?;
        self.taken(&account.username, &account.email)?;
        self.add_account(&account.username, &organization, &account.password);
        self.with_account(&account.username, |created| {
            created.email = account.email.clone();
        });
        Ok(())
    }

    async fn complete_password_reset(
        &self,
        code: &str,
        password: &str,
    ) -> Result<(), GatewayError> {
        *self.sent_reset_code.borrow_mut() = Some(code.to_owned());
        self.enter(Call::CompleteReset)?;
        let username = self
            .reset_codes
            .borrow_mut()
            .remove(code)
            .ok_or_else(|| Self::code("invalid_reset_code"))?;
        self.with_account(&username, |account| account.password = password.to_owned());
        for session in self.sessions.borrow_mut().iter_mut() {
            if session.username == username && session.status == SessionStatus::Active {
                session.status = SessionStatus::Revoked;
            }
        }
        Ok(())
    }

    async fn log_in(
        &self,
        username: &str,
        password: &str,
        device: Option<&str>,
    ) -> Result<(), GatewayError> {
        self.enter(Call::LogIn)?;
        let matches = self
            .accounts
            .borrow()
            .get(username)
            .is_some_and(|account| account.password == password);
        if !matches {
            return Err(Self::code("invalid_credentials"));
        }
        if self.accounts.borrow()[username].deactivated {
            return Err(Self::code("account_deactivated"));
        }
        self.open_session(username, device);
        Ok(())
    }

    async fn reactivate_account(
        &self,
        username: &str,
        password: &str,
        device: Option<&str>,
    ) -> Result<(), GatewayError> {
        self.enter(Call::ReactivateAccount)?;
        let matches = self
            .accounts
            .borrow()
            .get(username)
            .is_some_and(|account| account.password == password);
        if !matches {
            return Err(Self::code("invalid_credentials"));
        }
        self.with_account(username, |account| account.deactivated = false);
        self.open_session(username, device);
        Ok(())
    }

    async fn log_out(&self) -> Result<(), GatewayError> {
        self.enter(Call::LogOut)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        if let Some(current) = self.browser_session.borrow_mut().take() {
            for session in self.sessions.borrow_mut().iter_mut() {
                if session.id == current {
                    session.status = SessionStatus::Revoked;
                }
            }
        }
        *self.session.borrow_mut() = None;
        Ok(())
    }

    async fn me(&self) -> Result<Me, GatewayError> {
        self.enter(Call::Me)?;
        let username = if self.local.get() {
            self.local_account
                .borrow()
                .clone()
                .ok_or_else(|| Self::code("invalid_session"))?
        } else {
            self.signed_in()?
        };
        let accounts = self.accounts.borrow();
        let organizations = self.organizations.borrow();
        let account = accounts
            .get(&username)
            .ok_or_else(|| Self::code("invalid_session"))?;
        Ok(Me {
            account_id: account_of(&username),
            username: username.clone(),
            email: Some(account.email.clone()),
            organizations: account
                .organizations
                .iter()
                .map(|(name, expelled)| MyOrganization {
                    id: organizations[name].clone(),
                    name: name.clone(),
                    role: self.role_in(&username, name, account.role),
                    expelled: *expelled,
                })
                .collect(),
            may_found_organizations: !self.no_founding.get() && !self.local.get(),
        })
    }

    async fn list_sessions(&self) -> Result<Vec<SessionInfo>, GatewayError> {
        self.enter(Call::ListSessions)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let username = self.signed_in()?;
        let current = self.browser_session.borrow().clone();
        let mut sessions: Vec<SessionInfo> = self
            .sessions
            .borrow()
            .iter()
            .filter(|session| session.username == username)
            .map(|session| SessionInfo {
                id: SessionId(session.id.clone()),
                device: session.device.clone(),
                status: session.status,
                started_at: "2026-11-18T09:12:00Z".to_owned(),
                expires_at: "2026-12-18T09:12:00Z".to_owned(),
                current: Some(&session.id) == current.as_ref(),
            })
            .collect();
        // Active first, as the API gives them.
        sessions.sort_by_key(|session| session.status != SessionStatus::Active);
        Ok(sessions)
    }

    async fn close_session(&self, session: &SessionId) -> Result<(), GatewayError> {
        self.enter(Call::CloseSession)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let username = self.signed_in()?;
        let mut sessions = self.sessions.borrow_mut();
        let found = sessions
            .iter_mut()
            .find(|one| one.id == session.0 && one.username == username)
            .ok_or_else(|| Self::code("session_not_found"))?;
        found.status = SessionStatus::Revoked;
        Ok(())
    }

    async fn email_settings(
        &self,
        organization: &OrganizationId,
    ) -> Result<EmailSettings, GatewayError> {
        self.enter(Call::Emails)?;
        self.acting(organization)?;
        let (wanted, language) = self.emails.get().unwrap_or((true, Default::default()));
        Ok(EmailSettings {
            on: self.plugins.borrow().chosen.iter().any(|id| id == "email"),
            can_send: self.can_send_email.get(),
            address: Some("persona@ejemplo.com".to_owned()),
            wanted,
            language,
        })
    }

    async fn choose_emails(
        &self,
        organization: &OrganizationId,
        wanted: bool,
        language: ceiba_ui::Language,
    ) -> Result<(), GatewayError> {
        self.enter(Call::SaveEmails)?;
        self.acting(organization)?;
        self.emails.set(Some((wanted, language)));
        Ok(())
    }

    async fn access_tokens(
        &self,
        organization: &OrganizationId,
    ) -> Result<AccessTokens, GatewayError> {
        self.enter(Call::AccessTokens)?;
        self.acting(organization)?;
        Ok(AccessTokens {
            on: self.plugins.borrow().chosen.iter().any(|id| id == "mcp"),
            address: "https://ceiba.example/api/v1/mcp".to_owned(),
            tokens: self.access_tokens.borrow().clone(),
        })
    }

    async fn create_access_token(
        &self,
        organization: &OrganizationId,
        name: &str,
        access: AccessLevel,
    ) -> Result<NewAccessToken, GatewayError> {
        self.enter(Call::CreateAccessToken)?;
        self.acting(organization)?;
        if name.chars().count() > 60 {
            return Err(Self::code("access_token_name_invalid"));
        }
        let info = AccessTokenInfo {
            id: self.new_id(),
            name: name.to_owned(),
            access,
            status: AccessTokenStatus::Active,
            created_at: "2026-12-22T15:00:00Z".to_owned(),
            expires_at: "2027-12-22T15:00:00Z".to_owned(),
        };
        self.access_tokens.borrow_mut().insert(0, info.clone());
        Ok(NewAccessToken {
            token: format!("ceiba_{}", info.id),
            info,
        })
    }

    async fn revoke_access_token(
        &self,
        organization: &OrganizationId,
        token: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::RevokeAccessToken)?;
        self.acting(organization)?;
        let mut tokens = self.access_tokens.borrow_mut();
        let found = tokens.iter_mut().find(|kept| kept.id == token);
        found
            .ok_or_else(|| Self::code("access_token_not_found"))?
            .status = AccessTokenStatus::Revoked;
        Ok(())
    }

    async fn change_password(&self, current: &str, new: &str) -> Result<(), GatewayError> {
        self.enter(Call::ChangePassword)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let username = self.signed_in()?;
        let right = self.accounts.borrow()[&username].password == current;
        if !right {
            return Err(Self::code("wrong_current_password"));
        }
        self.with_account(&username, |account| account.password = new.to_owned());
        for token in self.access_tokens.borrow_mut().iter_mut() {
            token.status = AccessTokenStatus::PasswordChanged;
        }
        let mine = self.browser_session.borrow().clone();
        for session in self.sessions.borrow_mut().iter_mut() {
            if session.username == username
                && Some(&session.id) != mine.as_ref()
                && session.status == SessionStatus::Active
            {
                session.status = SessionStatus::Revoked;
            }
        }
        Ok(())
    }

    async fn deactivate_account(&self, password: &str) -> Result<(), GatewayError> {
        self.enter(Call::DeactivateAccount)?;
        let username = self.signed_in()?;
        let account = self.accounts.borrow()[&username].clone();
        if account.role == OrganizationRole::Owner {
            return Err(Self::code("owner_must_transfer"));
        }
        if account.password != password {
            return Err(Self::code("wrong_current_password"));
        }
        self.with_account(&username, |account| account.deactivated = true);
        for session in self.sessions.borrow_mut().iter_mut() {
            if session.username == username {
                session.status = SessionStatus::Revoked;
            }
        }
        *self.session.borrow_mut() = None;
        *self.browser_session.borrow_mut() = None;
        Ok(())
    }

    async fn list_members(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationMember>, GatewayError> {
        self.enter(Call::ListMembers)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let (me, name, role) = self.acting(organization)?;
        let manages = role.manages_members();
        Ok(self
            .accounts
            .borrow()
            .iter()
            .filter_map(|(username, account)| {
                let gone = self.gone.borrow();
                let left = gone.contains(&(username.clone(), name.clone()));
                let expelled = match account.organizations.get(&name) {
                    Some(expelled) => *expelled,
                    None if left => false,
                    None => return None,
                };
                (manages || !expelled && !left).then(|| OrganizationMember {
                    account_id: account_of(username),
                    username: username.clone(),
                    role: account.role,
                    active: !account.deactivated,
                    expelled,
                    left,
                    email: (manages && !left || *username == me).then(|| account.email.clone()),
                })
            })
            .collect())
    }

    async fn team_code(&self, organization: &OrganizationId) -> Result<String, GatewayError> {
        self.enter(Call::TeamCode)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let name = self.managing(organization)?;
        Ok(self.team_codes.borrow()[&name].clone())
    }

    async fn regenerate_team_code(
        &self,
        organization: &OrganizationId,
    ) -> Result<String, GatewayError> {
        self.enter(Call::RegenerateTeamCode)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let name = self.managing(organization)?;
        let code = Self::generated(&self.next_team_code, "ZZZZ-YYYY-XXXX".to_owned());
        self.team_codes.borrow_mut().insert(name, code.clone());
        Ok(code)
    }

    async fn rename_organization(
        &self,
        organization: &OrganizationId,
        name: &str,
        seen: &str,
    ) -> Result<NamedOrganization, GatewayError> {
        self.enter(Call::RenameOrganization)?;
        self.managing(organization)?;
        let (_, before, role) = self.acting(organization)?;
        if before != name {
            // The owner's stays, whatever was seen (D108).
            if before != seen && role != OrganizationRole::Owner {
                return Err(Self::code("changed_meanwhile"));
            }
            self.rename(&before, name);
        }
        self.answer(Call::RenameOrganization)?;
        Ok(NamedOrganization {
            id: organization.clone(),
            name: name.to_owned(),
        })
    }

    async fn leave_organization(&self, organization: &OrganizationId) -> Result<(), GatewayError> {
        self.enter(Call::LeaveOrganization)?;
        let (username, name, role) = self.acting(organization)?;
        if role == OrganizationRole::Owner {
            return Err(Self::code("owner_must_transfer"));
        }
        self.leave(&username, &name);
        self.answer(Call::LeaveOrganization)
    }

    async fn issue_reset_code(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<IssuedResetCode, GatewayError> {
        self.enter(Call::IssueResetCode)?;
        self.managing(organization)?;
        let code = Self::generated(&self.next_reset_code, self.new_id());
        self.reset_codes
            .borrow_mut()
            .insert(code.clone(), username.to_owned());
        Ok(IssuedResetCode {
            code,
            expires_at: "2026-11-19T10:42:00Z".to_owned(),
        })
    }

    async fn expel(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::Expel)?;
        let name = self.managing(organization)?;
        self.with_account(username, |account| {
            account.organizations.insert(name.clone(), true)
        });
        let place = (username.to_owned(), name.clone());
        self.gone.borrow_mut().remove(&place);
        self.transfers
            .borrow_mut()
            .retain(|_, transfer| transfer.recipient != username);
        // Out of every project of the organization too (D25). No admin
        // removed them from a project, so they are not marked `removed`:
        // readmitted, the project code lets them in again (D33).
        for project in self.projects.borrow_mut().iter_mut() {
            if project.organization == name {
                project.members.remove(username);
            }
        }
        Ok(())
    }

    async fn readmit(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::Readmit)?;
        let name = self.managing(organization)?;
        self.with_account(username, |account| {
            account.organizations.insert(name, false)
        });
        Ok(())
    }

    async fn change_organization_role(
        &self,
        organization: &OrganizationId,
        username: &str,
        role: OrganizationRole,
    ) -> Result<(), GatewayError> {
        self.enter(Call::ChangeOrganizationRole)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let name = self.managing(organization)?;
        let (current, expelled) = self
            .accounts
            .borrow()
            .get(username)
            .and_then(|account| Some((account.role, *account.organizations.get(&name)?)))
            .ok_or_else(|| Self::code("account_not_found"))?;
        if role == OrganizationRole::Owner {
            return Err(Self::code("owner_by_transfer"));
        }
        if current == OrganizationRole::Owner {
            return Err(Self::code("target_is_owner"));
        }
        if expelled {
            return Err(Self::code("member_expelled"));
        }
        if current == role {
            return Err(Self::code("same_organization_role"));
        }
        self.with_account(username, |account| account.role = role);
        self.answer(Call::ChangeOrganizationRole)
    }

    async fn organization_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationProject>, GatewayError> {
        self.enter(Call::OrganizationProjects)?;
        let name = self.managing(organization)?;
        let username = self.signed_in()?;
        let mut projects: Vec<OrganizationProject> = self
            .projects
            .borrow()
            .iter()
            .filter(|project| project.organization == name)
            .map(|project| OrganizationProject {
                id: project.id.clone(),
                key: project.key.clone(),
                name: project.name.clone(),
                members: u32::try_from(project.members.len()).unwrap(),
                admins: project
                    .members
                    .iter()
                    .filter(|(_, role)| **role == ProjectRole::Admin)
                    .map(|(username, _)| account_of(username))
                    .collect(),
                role: project.members.get(&username).copied(),
            })
            .collect();
        projects.sort_by_key(|project| (!project.admins.is_empty(), project.key.clone()));
        Ok(projects)
    }

    async fn administer_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError> {
        self.enter(Call::AdministerProject)?;
        let name = self.managing(organization)?;
        let username = self.signed_in()?;
        let mut projects = self.projects.borrow_mut();
        let found = projects
            .iter_mut()
            .find(|one| one.id == *project && one.organization == name)
            .ok_or_else(|| Self::code("project_not_found"))?;
        if found.members.get(&username) == Some(&ProjectRole::Admin) {
            return Err(Self::code("already_project_admin"));
        }
        found.members.insert(username, ProjectRole::Admin);
        self.answer(Call::AdministerProject)
    }

    async fn ownership_transfer(
        &self,
        organization: &OrganizationId,
    ) -> Result<Option<OwnershipTransfer>, GatewayError> {
        self.enter(Call::OwnershipTransfer)?;
        let (username, name, _) = self.acting(organization)?;
        Ok(self
            .transfers
            .borrow()
            .get(&name)
            .filter(|transfer| [&transfer.offered_by, &transfer.recipient].contains(&&username))
            .cloned())
    }

    async fn offer_ownership(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::OfferOwnership)?;
        let (me, name, role) = self.acting(organization)?;
        if role != OrganizationRole::Owner {
            return Err(Self::code("not_allowed"));
        }
        if self.transfers.borrow().contains_key(&name) {
            return Err(Self::code("ownership_transfer_pending"));
        }
        self.offer(name, me, username.to_owned());
        self.answer(Call::OfferOwnership)
    }

    async fn cancel_ownership_transfer(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError> {
        let (_, name, role) = self.acting(organization)?;
        if role != OrganizationRole::Owner {
            return Err(Self::code("not_allowed"));
        }
        let mut transfers = self.transfers.borrow_mut();
        if transfers.get(&name).is_none_or(|one| one.id != *transfer) {
            return Err(Self::code("ownership_transfer_not_found"));
        }
        transfers.remove(&name);
        Ok(())
    }

    async fn accept_ownership(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError> {
        self.enter(Call::AcceptOwnership)?;
        let transfer = self.answered(organization, transfer)?;
        self.hand_over(&transfer.offered_by, &transfer.recipient);
        self.answer(Call::AcceptOwnership)
    }

    async fn reject_ownership(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError> {
        self.answered(organization, transfer).map(|_| ())
    }

    async fn list_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<ProjectSummary>, GatewayError> {
        self.enter(Call::ListProjects)?;
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let mut projects: Vec<ProjectSummary> = self
            .projects
            .borrow()
            .iter()
            .filter(|project| project.organization == name)
            .filter_map(|project| {
                project.members.get(&username).map(|role| ProjectSummary {
                    id: project.id.clone(),
                    key: project.key.clone(),
                    name: project.name.clone(),
                    role: *role,
                })
            })
            .collect();
        projects.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(projects)
    }

    async fn open_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<OpenedProject, GatewayError> {
        self.enter(Call::OpenProject)?;
        let (_, name, _) = self.acting(organization)?;
        if self.fails_in.borrow().as_ref() == Some(&name) {
            *self.fails_in.borrow_mut() = None;
            return Err(GatewayError::refused(500, "internal"));
        }
        // By its key too, the current one or one it had.
        let by_key = self.projects.borrow().iter().find_map(|found| {
            let known = found.key == project.0 || found.aliases.contains(&project.0);
            (known && found.organization == name).then(|| found.id.clone())
        });
        let project = by_key.as_ref().unwrap_or(project);
        let (_, role) = self.project_role(organization, project)?;
        let projects = self.projects.borrow();
        let found = projects
            .iter()
            .find(|candidate| candidate.id == *project)
            .ok_or_else(|| Self::code("project_not_found"))?;
        Ok(Self::opened(found, role, true))
    }

    async fn edit_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        edit: &ProjectEdit,
    ) -> Result<OpenedProject, GatewayError> {
        self.enter(Call::EditProject)?;
        self.administering(organization, project)?;
        let key = edit.key.trim().to_uppercase();
        let mut projects = self.projects.borrow_mut();
        if projects
            .iter()
            .any(|other| other.id != *project && (other.key == key || other.aliases.contains(&key)))
        {
            return Err(Self::code("project_key_taken"));
        }
        let found = projects
            .iter_mut()
            .find(|candidate| candidate.id == *project)
            .ok_or_else(|| Self::code("project_not_found"))?;
        if found.revision != edit.revision {
            return Err(Self::code("changed_meanwhile"));
        }
        if found.key != key {
            let old = std::mem::replace(&mut found.key, key);
            found.aliases.push(old);
        }
        found.name = edit.name.trim().to_owned();
        let description = edit.description.trim();
        found.description = (!description.is_empty()).then(|| description.to_owned());
        found.revision += 1;
        Ok(Self::opened(found, ProjectRole::Admin, true))
    }

    async fn change_project_rules(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        rules: ProjectRules,
        revision: u32,
    ) -> Result<OpenedProject, GatewayError> {
        self.enter(Call::ChangeProjectRules)?;
        self.administering(organization, project)?;
        let opened = self.with_project_id(project, |found| {
            if found.revision != revision {
                return Err(Self::code("changed_meanwhile"));
            }
            if found.rules != rules {
                found.rules = rules;
                found.revision += 1;
            }
            Ok(Self::opened(found, ProjectRole::Admin, true))
        })?;
        self.answer(Call::ChangeProjectRules)?;
        Ok(opened)
    }

    async fn delete_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError> {
        self.enter(Call::DeleteProject)?;
        self.administering(organization, project)?;
        self.projects
            .borrow_mut()
            .retain(|found| found.id != *project);
        self.answer(Call::DeleteProject)
    }

    async fn create_project(
        &self,
        organization: &OrganizationId,
        project: &NewProject,
    ) -> Result<ProjectId, GatewayError> {
        self.enter(Call::CreateProject)?;
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let key = project.key.trim().to_uppercase();
        let taken = self
            .projects
            .borrow()
            .iter()
            .any(|existing| existing.organization == name && existing.key == key);
        if taken {
            return Err(Self::code("project_key_taken"));
        }
        *self.created_in.borrow_mut() = Some(project.language);
        *self.created_from.borrow_mut() = Some(project.template);
        // Its board, in the language it was created in (D37).
        let id = self.add_project_in(&name, &key, project.name.trim(), project.language);
        self.with_project_id(&id, |created| {
            created.members.insert(username, ProjectRole::Admin);
            // A project of the Kanban template starts continuous (D100).
            if project.template == ProjectTemplate::Kanban
                && let Some(workflow) = &mut created.workflow
            {
                workflow.mode = BoardMode::Kanban;
            }
        });
        Ok(id)
    }

    async fn found_another(&self, name: &str) -> Result<NamedOrganization, GatewayError> {
        self.enter(Call::FoundAnother)?;
        let username = self.signed_in()?;
        self.add_organization(name);
        self.with_account(&username, |account| {
            account.organizations.insert(name.to_owned(), false)
        });
        let place = (username, name.to_owned());
        self.roles
            .borrow_mut()
            .insert(place, OrganizationRole::Owner);
        let id = self.organizations.borrow()[name].clone();
        self.answer(Call::FoundAnother)?;
        Ok(NamedOrganization {
            id,
            name: name.to_owned(),
        })
    }

    async fn join_organization(&self, code: &str) -> Result<NamedOrganization, GatewayError> {
        self.enter(Call::JoinOrganization)?;
        let username = self.signed_in()?;
        let wanted = normalized_code(code);
        let name = self
            .team_codes
            .borrow()
            .iter()
            .find(|(_, code)| normalized_code(code) == wanted)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| Self::code("invalid_team_code"))?;
        let mine = self.with_account(&username, |account| account.organizations.clone());
        match mine.get(&name) {
            Some(true) => return Err(Self::code("expelled_from_organization")),
            Some(false) => return Err(Self::code("already_organization_member")),
            None => {}
        }
        self.with_account(&username, |account| {
            account.organizations.insert(name.clone(), false)
        });
        // Whoever had left comes back as a member (E18-9).
        let place = (username, name.clone());
        self.gone.borrow_mut().remove(&place);
        self.roles
            .borrow_mut()
            .insert(place, OrganizationRole::Member);
        let id = self.organizations.borrow()[&name].clone();
        self.answer(Call::JoinOrganization)?;
        Ok(NamedOrganization { id, name })
    }

    async fn join_project(
        &self,
        organization: &OrganizationId,
        code: &str,
    ) -> Result<OpenedProject, GatewayError> {
        self.enter(Call::JoinProject)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        let username = self.signed_in()?;
        let name = self.organization_of(&username, organization)?;
        let wanted = normalized_code(code);
        let mut projects = self.projects.borrow_mut();
        let project = projects
            .iter_mut()
            .find(|project| {
                project.organization == name
                    && project.code.as_deref().map(normalized_code) == Some(wanted.clone())
            })
            .ok_or_else(|| Self::code("invalid_project_code"))?;
        if project.members.contains_key(&username) {
            return Err(Self::code("already_project_member"));
        }
        if project.removed.contains(&username) {
            return Err(Self::code("removed_from_project"));
        }
        project.members.insert(username, ProjectRole::Member);
        Ok(Self::opened(project, ProjectRole::Member, false))
    }

    async fn list_sprints(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<Sprint>, GatewayError> {
        self.enter(Call::ListSprints)?;
        self.project_role(organization, project)?;
        let sprints = self.with_project_id(project, |found| {
            let mut sprints: Vec<Sprint> = found
                .sprints
                .iter()
                .filter(|sprint| sprint.state != SprintState::Closed)
                .cloned()
                .collect();
            sprints.sort_by(|left, right| {
                left.created_at
                    .cmp(&right.created_at)
                    .then_with(|| left.id.cmp(&right.id))
            });
            sprints
        });
        Ok(sprints)
    }

    async fn create_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &NewSprint,
    ) -> Result<Sprint, GatewayError> {
        self.enter(Call::CreateSprint)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let name = sprint.name.trim();
        if name.is_empty() {
            return Err(Self::code("sprint_name_missing"));
        }
        if name.chars().count() > 64 {
            return Err(Self::code("sprint_name_too_long"));
        }
        let goal = sprint
            .goal
            .as_deref()
            .map(str::trim)
            .filter(|goal| !goal.is_empty());
        if goal.is_some_and(|goal| goal.chars().count() > 1000) {
            return Err(Self::code("sprint_goal_too_long"));
        }
        if sprint
            .start_date
            .as_deref()
            .is_some_and(|date| !valid_sprint_date(date))
            || sprint
                .end_date
                .as_deref()
                .is_some_and(|date| !valid_sprint_date(date))
        {
            return Err(Self::code("sprint_date_malformed"));
        }
        if sprint
            .start_date
            .as_ref()
            .zip(sprint.end_date.as_ref())
            .is_some_and(|(start, end)| start > end)
        {
            return Err(Self::code("sprint_dates_reversed"));
        }
        let created = self.with_project_id(project, |found| {
            let sequence = found.next_sprint;
            found.next_sprint += 1;
            let now = format!("2026-01-01T00:00:{sequence:02}Z");
            let created = Sprint {
                id: self.new_id(),
                name: name.to_owned(),
                goal: goal.map(str::to_owned),
                start_date: sprint.start_date.clone(),
                end_date: sprint.end_date.clone(),
                state: SprintState::Planned,
                revision: 1,
                created_at: now.clone(),
                updated_at: now,
            };
            found.sprints.push(created.clone());
            created
        });
        self.answer(Call::CreateSprint)?;
        Ok(created)
    }

    async fn edit_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        edit: &SprintEdit,
    ) -> Result<Sprint, GatewayError> {
        if let Err(error) = self.enter(Call::EditSprint) {
            if error.code() == Some("not_allowed")
                && let Some(username) = self.session.borrow().clone()
            {
                self.with_project_id(project, |found| {
                    found.members.insert(username, ProjectRole::ReadOnly);
                });
            }
            return Err(error);
        }
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let name = edit.name.trim();
        if name.is_empty() {
            return Err(Self::code("sprint_name_missing"));
        }
        if name.chars().count() > 64 {
            return Err(Self::code("sprint_name_too_long"));
        }
        let goal = edit
            .goal
            .as_deref()
            .map(str::trim)
            .filter(|goal| !goal.is_empty());
        if goal.is_some_and(|goal| goal.chars().count() > 1000) {
            return Err(Self::code("sprint_goal_too_long"));
        }
        if edit
            .start_date
            .as_deref()
            .is_some_and(|date| !valid_sprint_date(date))
            || edit
                .end_date
                .as_deref()
                .is_some_and(|date| !valid_sprint_date(date))
        {
            return Err(Self::code("sprint_date_malformed"));
        }
        if edit
            .start_date
            .as_ref()
            .zip(edit.end_date.as_ref())
            .is_some_and(|(start, end)| start > end)
        {
            return Err(Self::code("sprint_dates_reversed"));
        }
        let edited = self.with_project_id(project, |found| {
            let Some(current) = found.sprints.iter_mut().find(|saved| saved.id == sprint) else {
                return Err(Self::code("sprint_not_found"));
            };
            if current.state == SprintState::Closed {
                return Err(Self::code("sprint_closed"));
            }
            if current.revision != edit.revision {
                return Err(Self::code("changed_meanwhile"));
            }
            let changed = current.name != name
                || current.goal.as_deref() != goal
                || current.start_date != edit.start_date
                || current.end_date != edit.end_date;
            if changed {
                current.name = name.to_owned();
                current.goal = goal.map(str::to_owned);
                current.start_date = edit.start_date.clone();
                current.end_date = edit.end_date.clone();
                current.revision += 1;
                current.updated_at = "2026-01-01T00:01:00Z".to_owned();
            }
            Ok(current.clone())
        })?;
        self.answer(Call::EditSprint)?;
        Ok(edited)
    }

    async fn start_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        revision: u64,
    ) -> Result<Sprint, GatewayError> {
        self.start_requests
            .borrow_mut()
            .push((sprint.to_owned(), revision));
        if let Err(error) = self.enter(Call::StartSprint) {
            if error.code() == Some("not_allowed")
                && let Some(username) = self.session.borrow().clone()
            {
                self.with_project_id(project, |found| {
                    found.members.insert(username, ProjectRole::ReadOnly);
                });
            }
            return Err(error);
        }
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let started = self.with_project_id(project, |found| {
            let Some(current) = found.sprints.iter().find(|saved| saved.id == sprint) else {
                return Err(Self::code("sprint_not_found"));
            };
            // A continuous board starts no sprint (D100).
            if found
                .workflow
                .as_ref()
                .is_some_and(|workflow| workflow.mode == BoardMode::Kanban)
            {
                return Err(Self::code("board_without_sprints"));
            }
            if current.revision != revision {
                return Err(Self::code("changed_meanwhile"));
            }
            match current.state {
                SprintState::Closed => return Err(Self::code("sprint_closed")),
                SprintState::Active => return Err(Self::code("sprint_already_active")),
                SprintState::Planned => {}
            }
            if current.start_date.is_none() || current.end_date.is_none() {
                return Err(Self::code("sprint_dates_required"));
            }
            if !found.rules.parallel_sprints
                && found
                    .sprints
                    .iter()
                    .any(|other| other.id != sprint && other.state == SprintState::Active)
            {
                return Err(Self::code("another_sprint_active"));
            }
            let Some(current) = found.sprints.iter_mut().find(|saved| saved.id == sprint) else {
                return Err(Self::code("sprint_not_found"));
            };
            current.state = SprintState::Active;
            current.revision += 1;
            current.updated_at = "2026-01-01T00:01:00Z".to_owned();
            Ok(current.clone())
        })?;
        self.answer(Call::StartSprint)?;
        Ok(started)
    }

    /// Closes the active sprint as the server does (D56): its unfinished
    /// issues, those not in a status of the done group, go where asked at
    /// once, as the reaction of issues does an instant later.
    async fn close_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        revision: u64,
        move_to: Option<&str>,
    ) -> Result<Sprint, GatewayError> {
        self.close_requests.borrow_mut().push((
            sprint.to_owned(),
            revision,
            move_to.map(str::to_owned),
        ));
        self.enter(Call::CloseSprint)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let closed = self.with_project_id(project, |found| {
            let Some(current) = found.sprints.iter().find(|saved| saved.id == sprint) else {
                return Err(Self::code("sprint_not_found"));
            };
            if current.revision != revision {
                return Err(Self::code("changed_meanwhile"));
            }
            match current.state {
                SprintState::Closed => return Err(Self::code("sprint_closed")),
                SprintState::Planned => return Err(Self::code("sprint_not_active")),
                SprintState::Active => {}
            }
            if let Some(destination) = move_to
                && !found.sprints.iter().any(|other| {
                    other.id == destination
                        && other.id != sprint
                        && other.state == SprintState::Planned
                })
            {
                return Err(Self::code("destination_not_planned"));
            }
            let done: Vec<StatusId> = found
                .workflow
                .as_ref()
                .map(|workflow| {
                    workflow
                        .statuses
                        .iter()
                        .filter(|status| status.group == StatusGroup::Done)
                        .map(|status| status.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            if self.release_after_reads.get().is_some() {
                *self.pending_release.borrow_mut() = Some((
                    found.key.clone(),
                    sprint.to_owned(),
                    move_to.map(str::to_owned),
                ));
            } else {
                release(found, sprint, move_to, &done);
            }
            let Some(current) = found.sprints.iter_mut().find(|saved| saved.id == sprint) else {
                return Err(Self::code("sprint_not_found"));
            };
            current.state = SprintState::Closed;
            current.revision += 1;
            current.updated_at = "2026-01-01T00:02:00Z".to_owned();
            Ok(current.clone())
        })?;
        self.answer(Call::CloseSprint)?;
        Ok(closed)
    }

    async fn list_versions(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<Version>, GatewayError> {
        self.enter(Call::ListVersions)?;
        self.project_role(organization, project)?;
        Ok(self.with_project_id(project, |found| found.versions.clone()))
    }

    async fn create_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        draft: &VersionDraft,
    ) -> Result<Version, GatewayError> {
        self.enter(Call::CreateVersion)?;
        self.planning(organization, project)?;
        let created = self.with_project_id(project, |found| {
            unique_version_name(found, None, &draft.name)?;
            let created = Version {
                id: self.new_id(),
                name: draft.name.trim().to_owned(),
                description: draft.description.clone(),
                release_date: draft.release_date.clone(),
                state: VersionState::Unreleased,
                released_at: None,
                revision: 1,
            };
            found.versions.push(created.clone());
            Ok(created)
        })?;
        self.answer(Call::CreateVersion)?;
        Ok(created)
    }

    async fn edit_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        version: &str,
        revision: u64,
        draft: &VersionDraft,
    ) -> Result<Version, GatewayError> {
        self.enter(Call::EditVersion)?;
        self.planning(organization, project)?;
        let edited = self.with_project_id(project, |found| {
            unreleased_version(found, version, revision)?;
            unique_version_name(found, Some(version), &draft.name)?;
            let stored = unreleased_version(found, version, revision)?;
            stored.name = draft.name.trim().to_owned();
            stored.description = draft.description.clone();
            stored.release_date = draft.release_date.clone();
            stored.revision += 1;
            Ok(stored.clone())
        })?;
        self.answer(Call::EditVersion)?;
        Ok(edited)
    }

    /// Releases the version as the server does (D84): its open issues go
    /// where asked at once, as the reaction of issues does an instant later.
    async fn release_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        version: &str,
        revision: u64,
        move_to: Option<&str>,
    ) -> Result<Version, GatewayError> {
        self.release_requests.borrow_mut().push((
            version.to_owned(),
            revision,
            move_to.map(str::to_owned),
        ));
        self.enter(Call::ReleaseVersion)?;
        self.planning(organization, project)?;
        let released = self.with_project_id(project, |found| {
            unreleased_version(found, version, revision)?;
            if let Some(destination) = move_to
                && (destination == version
                    || !found.versions.iter().any(|other| {
                        other.id == destination && other.state == VersionState::Unreleased
                    }))
            {
                return Err(Self::code("destination_not_unreleased"));
            }
            let done: Vec<_> = found
                .workflow
                .iter()
                .flat_map(|workflow| &workflow.statuses)
                .filter(|status| status.group == StatusGroup::Done)
                .map(|status| status.id.clone())
                .collect();
            if !found.rules.release_with_open_issues
                && found.issues.iter().any(|issue| {
                    issue.version.as_deref() == Some(version) && !done.contains(&issue.status)
                })
            {
                return Err(Self::code("version_has_open_issues"));
            }
            if self.versions_move_late.get() {
                return Ok(mark_released(found, version));
            }
            Ok(release_version(found, version, move_to))
        })?;
        self.answer(Call::ReleaseVersion)?;
        Ok(released)
    }

    async fn list_project_members(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<ProjectMembership>, GatewayError> {
        self.enter(Call::ListProjectMembers)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        self.project_role(organization, project)?;
        Ok(self.with_project_id(project, |found| {
            found
                .members
                .iter()
                .map(|(username, role)| ProjectMembership {
                    account_id: account_of(username),
                    role: *role,
                })
                .collect()
        }))
    }

    async fn add_project_member(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        member: &ProjectMembership,
    ) -> Result<(), GatewayError> {
        self.enter(Call::AddProjectMember)?;
        self.administering(organization, project)?;
        let username = username_of(&member.account_id);
        self.with_project_id(project, |found| {
            if found.members.contains_key(&username) {
                return Err(Self::code("already_project_member"));
            }
            found.removed.remove(&username);
            found.members.insert(username, member.role);
            Ok(())
        })
    }

    async fn change_project_role(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        member: &ProjectMembership,
    ) -> Result<(), GatewayError> {
        self.enter(Call::ChangeProjectRole)?;
        self.administering(organization, project)?;
        let username = username_of(&member.account_id);
        self.with_project_id(project, |found| {
            let current = *found
                .members
                .get(&username)
                .ok_or_else(|| Self::code("project_member_not_found"))?;
            let admins = found
                .members
                .values()
                .filter(|role| **role == ProjectRole::Admin)
                .count();
            if current == ProjectRole::Admin && member.role != ProjectRole::Admin && admins == 1 {
                return Err(Self::code("last_project_admin"));
            }
            found.members.insert(username, member.role);
            Ok(())
        })?;
        self.answer(Call::ChangeProjectRole)
    }

    async fn remove_project_member(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        account: &AccountId,
    ) -> Result<(), GatewayError> {
        self.enter(Call::RemoveProjectMember)?;
        let actor = self.administering(organization, project)?;
        let username = username_of(account);
        self.with_project_id(project, |found| {
            let current = *found
                .members
                .get(&username)
                .ok_or_else(|| Self::code("project_member_not_found"))?;
            let admins = found
                .members
                .values()
                .filter(|role| **role == ProjectRole::Admin)
                .count();
            if current == ProjectRole::Admin && admins == 1 {
                return Err(Self::code("last_project_admin"));
            }
            found.members.remove(&username);
            if username != actor {
                found.removed.insert(username);
            }
            Ok(())
        })
    }

    async fn project_code(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError> {
        self.enter(Call::ProjectCode)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        self.administering(organization, project)?;
        Ok(self.with_project_id(project, |found| {
            found
                .code
                // One code per project, as on the server: a shared one
                // would let a code open another project.
                .get_or_insert_with(|| {
                    let id = self.new_id();
                    format!("QQQQ-WWWW-{}", &id[id.len() - 4..])
                })
                .clone()
        }))
    }

    async fn regenerate_project_code(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError> {
        self.enter(Call::RegenerateProjectCode)?;
        if self.local.get() {
            return Err(Self::code("not_found"));
        }
        self.administering(organization, project)?;
        let code = Self::generated(&self.next_project_code, "RRRR-TTTT-YYYY".to_owned());
        self.with_project_id(project, |found| found.code = Some(code.clone()));
        Ok(code)
    }

    /// The interface never reads a query, so neither does the fake: the
    /// answers are those of the scenario.
    async fn search(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        query: &str,
        language: Language,
    ) -> Result<SearchResult, GatewayError> {
        self.search_requests
            .borrow_mut()
            .push((query.to_owned(), language));
        self.enter(Call::Search)?;
        self.project_role(organization, project)?;
        let preset = self.search_answers.borrow().get(query).cloned();
        Ok(self.with_project_id(project, |found| {
            let id_of = |key: &String| {
                found
                    .issues
                    .iter()
                    .find(|issue| issue.key == *key)
                    .map_or_else(|| IssueId(format!("issue-{key}")), |issue| issue.id.clone())
            };
            match preset {
                Some((keys, written)) => SearchResult {
                    issue_ids: keys.iter().map(id_of).collect(),
                    query: written,
                },
                None => {
                    let mut issues = found.issues.clone();
                    issues.sort_by_key(|issue| issue.number);
                    SearchResult {
                        issue_ids: issues.into_iter().map(|issue| issue.id).collect(),
                        query: query.trim().to_owned(),
                    }
                }
            }
        }))
    }

    async fn filters(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        _language: Language,
    ) -> Result<Vec<SavedFilter>, GatewayError> {
        self.enter(Call::Filters)?;
        let (username, _) = self.project_role(organization, project)?;
        let me = account_of(&username);
        Ok(self.with_project_id(project, |found| {
            let mut filters: Vec<SavedFilter> = found
                .filters
                .iter()
                .filter(|filter| filter.shared || filter.owner == me)
                .cloned()
                .collect();
            filters.sort_by_key(|filter| filter.name.to_lowercase());
            filters
        }))
    }

    async fn save_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        draft: &FilterDraft,
        _language: Language,
    ) -> Result<SavedFilter, GatewayError> {
        self.enter(Call::SaveFilter)?;
        let (username, role) = self.project_role(organization, project)?;
        if draft.name.trim().is_empty() {
            return Err(Self::code("filter_name_missing"));
        }
        if draft.shared && role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let id = self.new_id();
        let filter = SavedFilter {
            id,
            name: draft.name.trim().to_owned(),
            query: draft.query.trim().to_owned(),
            columns: draft.columns.clone(),
            shared: draft.shared,
            owner: account_of(&username),
            revision: 1,
        };
        self.with_project_id(project, |found| found.filters.push(filter.clone()));
        self.answer(Call::SaveFilter)?;
        Ok(filter)
    }

    async fn edit_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        filter: &str,
        revision: u64,
        draft: &FilterDraft,
        _language: Language,
    ) -> Result<SavedFilter, GatewayError> {
        self.enter(Call::EditFilter)?;
        let (username, role) = self.project_role(organization, project)?;
        let me = account_of(&username);
        if draft.shared && role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let edited = self.with_project_id(project, |found| {
            let stored = found
                .filters
                .iter_mut()
                .find(|stored| stored.id == filter && stored.owner == me)
                .ok_or_else(|| Self::code("filter_not_found"))?;
            if stored.revision != revision {
                return Err(Self::code("changed_meanwhile"));
            }
            stored.name = draft.name.trim().to_owned();
            stored.query = draft.query.trim().to_owned();
            stored.columns = draft.columns.clone();
            stored.shared = draft.shared;
            stored.revision += 1;
            Ok(stored.clone())
        })?;
        self.answer(Call::EditFilter)?;
        Ok(edited)
    }

    async fn delete_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        filter: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::DeleteFilter)?;
        let (username, role) = self.project_role(organization, project)?;
        let me = account_of(&username);
        self.with_project_id(project, |found| {
            let index = found
                .filters
                .iter()
                .position(|stored| {
                    stored.id == filter
                        && (stored.owner == me || (stored.shared && role == ProjectRole::Admin))
                })
                .ok_or_else(|| Self::code("filter_not_found"))?;
            found.filters.remove(index);
            Ok::<_, GatewayError>(())
        })?;
        self.answer(Call::DeleteFilter)
    }

    async fn list_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<BoardIssue>, GatewayError> {
        self.enter(Call::ListIssues)?;
        self.maybe_release();
        self.project_role(organization, project)?;
        Ok(self.with_project_id(project, |found| found.issues.clone()))
    }

    /// Creates it in the first to-do status, with the rules of the domain
    /// the form does not repeat left to [`FakeServer::fail_next`] (D34).
    async fn create_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &NewIssue,
    ) -> Result<BoardIssue, GatewayError> {
        self.issue_requests.borrow_mut().push(issue.clone());
        self.enter(Call::CreateIssue)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let id = IssueId(self.new_id());
        let created = self.with_project_id(project, |found| {
            let workflow = found
                .workflow
                .as_ref()
                .ok_or_else(|| Self::code("workflow_not_prepared"))?;
            let status = workflow
                .statuses
                .iter()
                .find(|column| column.group == StatusGroup::ToDo && !column.retiring)
                .map(|column| column.id.clone())
                .ok_or_else(|| Self::code("workflow_not_prepared"))?;
            let number = found.next_issue;
            found.next_issue += 1;
            let created = BoardIssue {
                id,
                key: format!("{}-{number}", found.key),
                number,
                issue_type: issue.issue_type,
                title: issue.title.trim().to_owned(),
                description: issue.description.clone(),
                status,
                parent: issue.parent.clone(),
                assignee: None,
                priority: None,
                points: None,
                labels: Vec::new(),
                start_date: None,
                due_date: None,
                sprint: None,
                version: None,
                blocked_by: Vec::new(),
                reporter: None,
                created_at: None,
                updated_at: None,
                revision: 1,
                rank: rank_after_last(&found.issues),
            };
            found.issues.push(created.clone());
            Ok(created)
        })?;
        self.answer(Call::CreateIssue)?;
        Ok(created)
    }

    /// Applies the edit without the rules of the domain, which the
    /// scenarios try with [`FakeServer::fail_next`] (D34, E4-2).
    async fn edit_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        edit: &IssueEdit,
    ) -> Result<BoardIssue, GatewayError> {
        self.edit_requests
            .borrow_mut()
            .push((issue.clone(), edit.clone()));
        self.enter(Call::EditIssue)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let updated = self.with_project_id(project, |found| {
            let known: Vec<IssueId> = found.issues.iter().map(|issue| issue.id.clone()).collect();
            let stored = found
                .issues
                .iter_mut()
                .find(|stored| stored.id == *issue)
                .ok_or_else(|| Self::code("issue_not_found"))?;
            if stored.revision != edit.revision {
                return Err(Self::code("changed_meanwhile"));
            }
            // The sprint, as the server checks it (D55): only a story, a task
            // or a bug takes one, and only an open sprint of the project.
            if edit.sprint.is_some() && edit.sprint != stored.sprint {
                match stored.issue_type {
                    IssueType::Epic => return Err(Self::code("epic_with_sprint")),
                    IssueType::Subtask => return Err(Self::code("subtask_with_sprint")),
                    _ => {}
                }
                match found
                    .sprints
                    .iter()
                    .find(|sprint| Some(&sprint.id) == edit.sprint.as_ref())
                {
                    None => return Err(Self::code("sprint_not_found")),
                    Some(sprint) if sprint.state == SprintState::Closed => {
                        return Err(Self::code("sprint_closed"));
                    }
                    Some(_) => {}
                }
            }
            // The version, the same way (D84): all but a subtask take one, and
            // only an unreleased one of the project.
            if edit.version.is_some() && edit.version != stored.version {
                if stored.issue_type == IssueType::Subtask {
                    return Err(Self::code("subtask_with_version"));
                }
                match found
                    .versions
                    .iter()
                    .find(|version| Some(&version.id) == edit.version.as_ref())
                {
                    None => return Err(Self::code("version_not_found")),
                    Some(version) if version.state == VersionState::Released => {
                        return Err(Self::code("version_released"));
                    }
                    Some(_) => {}
                }
            }
            let mut edited = stored.clone();
            edited.sprint = edit.sprint.clone();
            edited.version = edit.version.clone();
            // What must be done before, as the server checks it (D78).
            if let Some(blockers) = &edit.blocked_by {
                if blockers.iter().any(|blocker| !known.contains(blocker)) {
                    return Err(Self::code("blocker_not_found"));
                }
                edited.blocked_by = blockers.clone();
            }
            edited.title = edit.title.trim().to_owned();
            edited.description = edit.description.clone();
            edited.parent = edit.parent.clone();
            edited.assignee = edit.assignee.clone();
            edited.priority = edit.priority;
            edited.points = edit.points;
            edited.labels = edit.labels.clone();
            edited.start_date = edit.start_date.clone();
            edited.due_date = edit.due_date.clone();
            // As the server does (D45): an edit that changes nothing keeps
            // the revision; one that changes anything raises it once.
            if edited != *stored {
                edited.revision += 1;
                *stored = edited;
            }
            Ok(stored.clone())
        })?;
        self.answer(Call::EditIssue)?;
        Ok(updated)
    }

    /// Moves the issue as the server does (D47): only while it is still in
    /// `from`, and only to a status of the workflow that is not retiring.
    async fn move_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        from: &StatusId,
        to: &StatusId,
        placement: &Placement,
        neighbour_status: Option<&StatusId>,
    ) -> Result<BoardIssue, GatewayError> {
        self.move_requests.borrow_mut().push((
            issue.clone(),
            from.clone(),
            to.clone(),
            placement.clone(),
            neighbour_status.cloned(),
        ));
        self.enter(Call::MoveIssue)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let moved = self.with_project_id(project, |found| {
            let column = found
                .workflow
                .as_ref()
                .and_then(|workflow| workflow.statuses.iter().find(|column| column.id == *to))
                .ok_or_else(|| Self::code("status_not_found"))?;
            // Reordering inside a column being removed is allowed: nothing
            // new goes into it (D54.8).
            if column.retiring && from != to {
                return Err(Self::code("status_retiring"));
            }
            let stored = found
                .issues
                .iter_mut()
                .find(|stored| stored.id == *issue)
                .ok_or_else(|| Self::code("issue_not_found"))?;
            if stored.status != *from {
                return Err(Self::code("changed_meanwhile"));
            }
            // The neighbour is where whoever drops it sees it (D98).
            let seen = neighbour_status.unwrap_or(to);
            let new_rank = rank_next_to(&found.issues, issue, placement, |other| {
                other.status == *seen
            })?;
            let stored = found
                .issues
                .iter_mut()
                .find(|stored| stored.id == *issue)
                .ok_or_else(|| Self::code("issue_not_found"))?;
            if let Some(rank) = new_rank {
                stored.rank = rank;
            }
            if stored.status != *to {
                stored.status = to.clone();
                stored.revision += 1;
            }
            Ok(stored.clone())
        })?;
        self.answer(Call::MoveIssue)?;
        Ok(moved)
    }

    /// Orders the issue in the backlog as the server does (D57): next to
    /// another issue of the project in the same sprint, or like it in
    /// none, whatever its status; the status and the revision stay.
    async fn rank_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        placement: &Placement,
        neighbour_sprint: Option<Option<&str>>,
    ) -> Result<BoardIssue, GatewayError> {
        self.rank_requests
            .borrow_mut()
            .push((issue.clone(), placement.clone()));
        self.rank_sprints
            .borrow_mut()
            .push(neighbour_sprint.map(|sprint| sprint.map(str::to_owned)));
        self.enter(Call::RankIssue)?;
        if *placement == Placement::Keep {
            return Err(Self::code("malformed_request"));
        }
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let ranked = self.with_project_id(project, |found| {
            let stored = found
                .issues
                .iter()
                .find(|stored| stored.id == *issue)
                .ok_or_else(|| Self::code("issue_not_found"))?;
            // An epic or a subtask is not in the backlog view, neither as
            // the issue nor as its neighbour (D57).
            if !Board::listed_in_backlog(stored) {
                return Err(Self::code("issue_not_in_backlog"));
            }
            // The neighbour is where whoever drops it sees it: in the
            // sprint said, or else that of the issue (D100).
            let sprint = match neighbour_sprint {
                Some(seen) => seen.map(str::to_owned),
                None => stored.sprint.clone(),
            };
            let new_rank = rank_next_to(&found.issues, issue, placement, |other| {
                Board::listed_in_backlog(other) && other.sprint == sprint
            })?;
            let stored = found
                .issues
                .iter_mut()
                .find(|stored| stored.id == *issue)
                .ok_or_else(|| Self::code("issue_not_found"))?;
            if let Some(rank) = new_rank {
                stored.rank = rank;
            }
            Ok(stored.clone())
        })?;
        self.answer(Call::RankIssue)?;
        Ok(ranked)
    }

    /// Deletes the issue as the server does (D48): not while an issue has
    /// it as parent, unless they are the subtasks accepted (E2-6).
    async fn delete_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        subtasks: usize,
    ) -> Result<(), GatewayError> {
        self.delete_requests.borrow_mut().push(issue.clone());
        self.accepted_subtasks.borrow_mut().push(subtasks);
        self.enter(Call::DeleteIssue)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        self.with_project_id(project, |found| {
            let index = found
                .issues
                .iter()
                .position(|stored| stored.id == *issue)
                .ok_or_else(|| Self::code("issue_not_found"))?;
            let (own, others): (Vec<_>, Vec<_>) = found
                .issues
                .iter()
                .filter(|child| child.parent.as_ref() == Some(issue))
                .partition(|child| child.issue_type == IssueType::Subtask);
            let accepted = if found.rules.delete_with_subtasks {
                subtasks
            } else {
                0
            };
            if !others.is_empty() || own.len() > accepted {
                return Err(Self::code("issue_has_children"));
            }
            let removed = found.issues.remove(index);
            self.deleted_keys.borrow_mut().push(removed.key);
            found
                .issues
                .retain(|child| child.parent.as_ref() != Some(issue));
            Ok(())
        })?;
        self.answer(Call::DeleteIssue)
    }

    /// Changes each issue without the rules of the domain, which the
    /// scenarios try with `bulk_refusals` (D34).
    async fn change_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issues: &[IssueId],
        change: &IssuesChange,
    ) -> Result<ChangedIssues, GatewayError> {
        self.change_requests
            .borrow_mut()
            .push((issues.to_vec(), change.clone()));
        self.enter(Call::ChangeIssues)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let refusals = self.bulk_refusals.borrow().clone();
        let answer = self.with_project_id(project, |found| {
            let mut answer = ChangedIssues {
                issues: Vec::new(),
                failed: Vec::new(),
            };
            for id in issues {
                let Some(stored) = found.issues.iter_mut().find(|stored| stored.id == *id) else {
                    answer.failed.push(refused(id, "issue_not_found"));
                    continue;
                };
                if let Some(code) = refusals.get(&stored.key) {
                    answer.failed.push(refused(id, code));
                    continue;
                }
                let mut edited = stored.clone();
                if let Some(status) = &change.status {
                    edited.status = status.clone();
                }
                if let Some(assignee) = &change.assignee {
                    edited.assignee = assignee.clone();
                }
                if let Some(priority) = change.priority {
                    edited.priority = priority;
                }
                if let Some(sprint) = &change.sprint {
                    edited.sprint = sprint.clone();
                }
                if let Some(version) = &change.version {
                    edited.version = version.clone();
                }
                edited
                    .labels
                    .retain(|label| !change.remove_labels.contains(label));
                for label in &change.add_labels {
                    if !edited.labels.contains(label) {
                        edited.labels.push(label.clone());
                    }
                }
                if edited != *stored {
                    edited.revision += 1;
                    *stored = edited;
                }
                answer.issues.push(stored.clone());
            }
            answer
        });
        self.answer(Call::ChangeIssues)?;
        Ok(answer)
    }

    /// Reads no query and writes no CSV, as the interface does not (D34).
    async fn export_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        query: &str,
        language: Language,
        separator: Separator,
    ) -> Result<FileContent, GatewayError> {
        self.export_requests
            .borrow_mut()
            .push((query.to_owned(), language, separator));
        self.enter(Call::ExportIssues)?;
        self.project_role(organization, project)?;
        self.answer(Call::ExportIssues)?;
        Ok(FileContent::new(b"Key\r\n"))
    }

    /// Answers what the scenario says of the file, which it does not read.
    async fn preview_import(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        _content: &FileContent,
        create_statuses: bool,
    ) -> Result<ImportPreview, GatewayError> {
        self.looks.borrow_mut().push(create_statuses);
        self.enter(Call::PreviewImport)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        self.answer(Call::PreviewImport)?;
        Ok(self.preview_of(create_statuses))
    }

    /// Creates as many issues as the scenario says, and the statuses the
    /// look said were missing if asked.
    async fn import_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        _content: &FileContent,
        create_statuses: bool,
    ) -> Result<ImportReport, GatewayError> {
        self.imports.borrow_mut().push(create_statuses);
        self.enter(Call::ImportIssues)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let missing = if create_statuses {
            self.preview_of(true).missing_statuses
        } else {
            Vec::new()
        };
        let statuses: Vec<BoardStatus> = missing
            .into_iter()
            .map(|name| BoardStatus {
                id: StatusId(self.new_id()),
                name,
                group: StatusGroup::InProgress,
                retiring: false,
            })
            .collect();
        let created = self.import_creates.get().unwrap_or(1);
        let ids: Vec<IssueId> = (0..created).map(|_| IssueId(self.new_id())).collect();
        self.with_project_id(project, |found| {
            if let Some(workflow) = &mut found.workflow {
                workflow.statuses.extend(statuses);
            }
            for id in ids {
                let number = found.next_issue;
                found.next_issue += 1;
                let mut issue = found.issues[0].clone();
                issue.id = id;
                issue.number = number;
                issue.key = format!("{}-{number}", found.key);
                issue.parent = None;
                issue.revision = 1;
                issue.rank = rank_after_last(&found.issues);
                found.issues.push(issue);
            }
        });
        self.answer(Call::ImportIssues)?;
        Ok(ImportReport {
            created,
            failed: self.import_failures.borrow().clone(),
        })
    }

    /// Deletes each issue as the server does: the subtasks first, and not
    /// one that keeps children (D88).
    async fn delete_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issues: &[IssueId],
    ) -> Result<DeletedIssues, GatewayError> {
        self.bulk_deletions.borrow_mut().push(issues.to_vec());
        self.enter(Call::DeleteIssues)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let refusals = self.bulk_refusals.borrow().clone();
        let answer = self.with_project_id(project, |found| {
            let mut answer = DeletedIssues {
                deleted: Vec::new(),
                failed: Vec::new(),
            };
            let mut chosen = issues.to_vec();
            chosen.sort_by_key(|id| {
                let kind = found
                    .issues
                    .iter()
                    .find(|issue| issue.id == *id)
                    .map(|issue| issue.issue_type);
                match kind {
                    Some(IssueType::Subtask) => 0,
                    Some(IssueType::Epic) => 2,
                    _ => 1,
                }
            });
            for id in &chosen {
                let Some(index) = found.issues.iter().position(|stored| stored.id == *id) else {
                    answer.failed.push(refused(id, "issue_not_found"));
                    continue;
                };
                let has_children = found
                    .issues
                    .iter()
                    .any(|child| child.parent.as_ref() == Some(id));
                if let Some(code) = refusals.get(&found.issues[index].key) {
                    answer.failed.push(refused(id, code));
                } else if has_children {
                    answer.failed.push(refused(id, "issue_has_children"));
                } else {
                    found.issues.remove(index);
                    answer.deleted.push(id.clone());
                }
            }
            answer
        });
        self.answer(Call::DeleteIssues)?;
        Ok(answer)
    }

    async fn list_comments(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueComment>, GatewayError> {
        self.enter(Call::ListComments)?;
        self.project_role(organization, project)?;
        self.with_project_id(project, |found| {
            if !found.issues.iter().any(|stored| stored.id == *issue) {
                return Err(Self::code("issue_not_found"));
            }
            Ok(self
                .comments
                .borrow()
                .iter()
                .filter(|(written, _)| written == issue)
                .map(|(_, comment)| comment.clone())
                .collect())
        })
    }

    async fn add_comment(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        body: &str,
    ) -> Result<IssueComment, GatewayError> {
        self.comment_requests
            .borrow_mut()
            .push((issue.clone(), body.to_owned()));
        self.enter(Call::AddComment)?;
        let (username, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        self.with_project_id(project, |found| {
            if !found.issues.iter().any(|stored| stored.id == *issue) {
                return Err(Self::code("issue_not_found"));
            }
            if body.trim().is_empty() {
                return Err(Self::code("comment_body_missing"));
            }
            Ok(())
        })?;
        let comment = IssueComment {
            id: format!("comment-{}", self.new_id()),
            author: account_of(&username),
            body: body.to_owned(),
        };
        self.comments
            .borrow_mut()
            .push((issue.clone(), comment.clone()));
        Ok(comment)
    }

    async fn list_attachments(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueAttachment>, GatewayError> {
        self.enter(Call::ListAttachments)?;
        self.project_role(organization, project)?;
        let attachments = self.attachments.borrow();
        let of_issue = attachments.iter().filter(|(of, _)| of == issue);
        Ok(of_issue.map(|(_, one)| one.clone()).collect())
    }

    async fn attach_file(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        name: &str,
        content: &FileContent,
    ) -> Result<IssueAttachment, GatewayError> {
        self.enter(Call::AttachFile)?;
        let (username, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let attachment = IssueAttachment {
            id: format!("attachment-{}", self.new_id()),
            uploader: account_of(&username),
            file_name: name.to_owned(),
            image: name.ends_with(".png"),
            size: content.size(),
        };
        self.attachments
            .borrow_mut()
            .push((issue.clone(), attachment.clone()));
        Ok(attachment)
    }

    async fn remove_attachment(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        attachment: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::RemoveAttachment)?;
        let (_, role) = self.project_role(organization, project)?;
        if role == ProjectRole::ReadOnly {
            return Err(Self::code("not_allowed"));
        }
        let mut attachments = self.attachments.borrow_mut();
        let before = attachments.len();
        attachments.retain(|(of, one)| of != issue || one.id != attachment);
        if attachments.len() == before {
            return Err(Self::code("attachment_not_found"));
        }
        Ok(())
    }

    async fn project_github(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<ProjectGitHub, GatewayError> {
        self.enter(Call::ProjectGitHub)?;
        self.managing_project(organization, project)?;
        let on = self.uses("github");
        Ok(ProjectGitHub {
            on,
            can_connect: on && !self.no_secret_key.get(),
            repositories: self.repositories.borrow().clone(),
        })
    }

    async fn connect_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        name: &str,
        token: &str,
    ) -> Result<GitHubRepository, GatewayError> {
        self.enter(Call::ConnectRepository)?;
        self.managing_project(organization, project)?;
        if !name.contains('/') {
            return Err(Self::code("github_name_invalid"));
        }
        let (exists, opens) = self.in_github.borrow().clone().expect("a repository");
        if token != opens {
            return Err(Self::code("github_token_refused"));
        }
        if name != exists {
            return Err(Self::code("github_repository_not_found"));
        }
        let repository = self.connected_with(name);
        self.repositories.borrow_mut().push(repository.clone());
        Ok(repository)
    }

    async fn disconnect_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        repository: &str,
    ) -> Result<(), GatewayError> {
        self.enter(Call::DisconnectRepository)?;
        self.managing_project(organization, project)?;
        self.repositories
            .borrow_mut()
            .retain(|one| one.id != repository);
        Ok(())
    }

    async fn sync_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        repository: &str,
    ) -> Result<GitHubRepository, GatewayError> {
        self.enter(Call::SyncRepository)?;
        self.managing_project(organization, project)?;
        if !self.uses("github") {
            return Err(Self::code("plugin_not_chosen"));
        }
        let mut repositories = self.repositories.borrow_mut();
        let found = repositories
            .iter_mut()
            .find(|one| one.id == repository)
            .ok_or_else(|| Self::code("github_repository_not_connected"))?;
        if self.token_revoked.get() {
            found.problem = Some(GitHubProblem::TokenRefused);
        } else {
            found.synced_at = Some("2026-12-22T15:00:00Z".to_owned());
        }
        Ok(found.clone())
    }

    async fn project_plugins(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<ProjectPlugin>, GatewayError> {
        self.enter(Call::ProjectPlugins)?;
        self.managing_project(organization, project)?;
        Ok(self.plugins_of_project())
    }

    async fn turn_project_plugin(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        plugin: &str,
        on: bool,
    ) -> Result<Vec<ProjectPlugin>, GatewayError> {
        self.enter(Call::TurnProjectPlugin)?;
        self.managing_project(organization, project)?;
        if !self.plugins.borrow().chosen.iter().any(|id| id == plugin) {
            return Err(Self::code("plugin_not_chosen"));
        }
        self.plugins_off.borrow_mut().retain(|off| off != plugin);
        if !on {
            self.plugins_off.borrow_mut().push(plugin.to_owned());
        }
        self.answer(Call::TurnProjectPlugin)?;
        Ok(self.plugins_of_project())
    }

    async fn ai(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<ProjectAi, GatewayError> {
        self.project_role(organization, project)?;
        self.enter(Call::Ai)?;
        self.ai_of(organization, self.uses("ai"))
    }

    async fn connect_ai(
        &self,
        organization: &OrganizationId,
        provider: &str,
        key: Option<&str>,
        model: &str,
    ) -> Result<ProjectAi, GatewayError> {
        self.enter(Call::ConnectAi)?;
        let known = |key: &str| {
            let keys = self.ai_keys.borrow();
            keys.iter().any(|(of, good)| of == provider && good == key)
        };
        if key.is_some_and(|key| !known(key)) {
            return Err(Self::code("ai_key_refused"));
        }
        let connected = self.ai_model.borrow().is_some() && *self.ai_provider.borrow() == provider;
        if key.is_none() && !connected {
            return Err(Self::code("ai_key_invalid"));
        }
        *self.ai_provider.borrow_mut() = provider.to_owned();
        *self.ai_model.borrow_mut() = Some(model.to_owned());
        // The answer is of the organization: it knows nothing of projects.
        let chosen = self.plugins.borrow().chosen.iter().any(|id| id == "ai");
        self.ai_of(organization, chosen)
    }

    async fn disconnect_ai(&self, _organization: &OrganizationId) -> Result<(), GatewayError> {
        self.enter(Call::DisconnectAi)?;
        *self.ai_model.borrow_mut() = None;
        Ok(())
    }

    /// It repeats the question; asked for ideas, it gives two.
    async fn ask_ai(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        turns: &[AiTurn],
    ) -> Result<AiReply, GatewayError> {
        self.enter(Call::AskAi)?;
        self.project_role(organization, project)?;
        if self.ai_model.borrow().is_none() {
            return Err(Self::code("ai_not_connected"));
        }
        *self.ai_turns.borrow_mut() = turns.to_vec();
        let Some(AiTurn::Person(question)) = turns.last() else {
            return Err(Self::code("ai_conversation_invalid"));
        };
        let idea = |title: &str| AiIdea {
            issue_type: IssueType::Story,
            title: title.to_owned(),
            description: String::new(),
        };
        let ideas = if question.contains("ideas") {
            vec![idea("Pagar con tarjeta"), idea("Avisar por correo")]
        } else {
            Vec::new()
        };
        Ok(AiReply {
            text: format!("Sobre {question}"),
            ideas,
            left_out: 0,
        })
    }

    async fn issue_github(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        _issue: &IssueId,
    ) -> Result<IssueGitHub, GatewayError> {
        self.enter(Call::IssueGitHub)?;
        self.project_role(organization, project)?;
        let repositories = self.repositories.borrow();
        let items = repositories.iter().map(|repository| GitHubItem {
            kind: GitHubItemKind::Pull {
                state: PullState::Merged,
                checks: None,
                review: None,
            },
            repository: repository.name.clone(),
            id: "7".to_owned(),
            title: "PC-1 Publicar".to_owned(),
            url: format!("https://github.com/{}/pull/7", repository.name),
            author: None,
        });
        Ok(IssueGitHub {
            on: self.uses("github") && !repositories.is_empty(),
            items: items.collect(),
        })
    }

    async fn list_watchers(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueWatcher>, GatewayError> {
        self.enter(Call::ListWatchers)?;
        self.project_role(organization, project)?;
        self.with_project_id(project, |found| {
            if !found.issues.iter().any(|stored| stored.id == *issue) {
                return Err(Self::code("issue_not_found"));
            }
            Ok(self
                .watchers
                .borrow()
                .iter()
                .filter(|(watched, _)| watched == issue)
                .map(|(_, watcher)| watcher.clone())
                .collect())
        })
    }

    async fn watch_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError> {
        self.enter(Call::WatchIssue)?;
        let (username, _) = self.project_role(organization, project)?;
        self.with_project_id(project, |found| {
            if !found.issues.iter().any(|stored| stored.id == *issue) {
                return Err(Self::code("issue_not_found"));
            }
            Ok(())
        })?;
        let account = account_of(&username);
        self.watch_requests
            .borrow_mut()
            .push((issue.clone(), account.clone()));
        let mut watchers = self.watchers.borrow_mut();
        if !watchers
            .iter()
            .any(|(watched, watcher)| watched == issue && watcher.account == account)
        {
            watchers.push((
                issue.clone(),
                IssueWatcher {
                    account,
                    since: "2026-11-24T15:00:00Z".to_owned(),
                },
            ));
        }
        drop(watchers);
        self.answer(Call::WatchIssue)
    }

    async fn unwatch_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError> {
        self.enter(Call::UnwatchIssue)?;
        let (username, _) = self.project_role(organization, project)?;
        self.with_project_id(project, |found| {
            if !found.issues.iter().any(|stored| stored.id == *issue) {
                return Err(Self::code("issue_not_found"));
            }
            Ok(())
        })?;
        let account = account_of(&username);
        self.watchers
            .borrow_mut()
            .retain(|(watched, watcher)| watched != issue || watcher.account != account);
        self.answer(Call::UnwatchIssue)
    }

    async fn issue_history(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        after: Option<&str>,
    ) -> Result<IssueHistoryPage, GatewayError> {
        self.enter(Call::IssueHistory)?;
        self.history_cursors
            .borrow_mut()
            .push(after.map(str::to_owned));
        self.project_role(organization, project)?;
        let entries = self.with_project_id(project, |found| {
            let Some(found_issue) = found.issues.iter().find(|stored| stored.id == *issue) else {
                return Err(Self::code("issue_not_found"));
            };
            let entries: Vec<_> = self
                .issue_history
                .borrow()
                .iter()
                .filter(|(history_issue, _)| history_issue == issue)
                .map(|(_, entry)| entry.clone())
                .collect();
            if !entries.is_empty() || self.empty_histories.borrow().contains(issue) {
                return Ok(entries);
            }
            Ok(vec![IssueHistoryEntry {
                id: self.new_id(),
                kind: IssueHistoryKind::Created,
                actor: account_of("lucia.m"),
                occurred_at: "2026-11-24T15:00:00Z".to_owned(),
                title: Some(found_issue.title.clone()),
                issue_type: Some(found_issue.issue_type),
                field: None,
                old_value: None,
                new_value: None,
                from_status_name: None,
                to_status_name: None,
                comment_id: None,
                file_name: None,
            }])
        })?;
        // Pages of 50 after the cursor entry, as the server does (D50).
        let start = after.map_or(0, |after| {
            entries
                .iter()
                .position(|entry| entry.id == after)
                .map_or(entries.len(), |index| index + 1)
        });
        let page: Vec<_> = entries
            .iter()
            .skip(start)
            .take(HISTORY_PAGE)
            .cloned()
            .collect();
        let next = (start + page.len() < entries.len())
            .then(|| page.last().map(|entry| entry.id.clone()))
            .flatten();
        Ok(IssueHistoryPage {
            entries: page,
            next,
        })
    }

    async fn project_reports(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: Option<&str>,
    ) -> Result<Reports, GatewayError> {
        self.enter(Call::Reports)?;
        self.project_role(organization, project)?;
        self.with_project_id(project, |found| {
            let burndown = match sprint {
                Some(sprint) => Some(
                    found
                        .burndowns
                        .iter()
                        .find(|burndown| burndown.sprint.id == sprint)
                        .ok_or_else(|| GatewayError::refused(404, "sprint_not_found"))?,
                ),
                // The last one that started, for these steps.
                None => found.burndowns.last(),
            };
            Ok(Reports {
                burndown: burndown.cloned(),
                ..found.reports.clone()
            })
        })
    }

    async fn project_activity(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        after: Option<&str>,
    ) -> Result<ActivityPage, GatewayError> {
        self.enter(Call::Activity)?;
        self.project_role(organization, project)?;
        let entries = self.with_project_id(project, |found| found.activity.clone());
        let start = after.map_or(0, |after| {
            entries
                .iter()
                .position(|entry| entry.id == after)
                .map_or(entries.len(), |index| index + 1)
        });
        let more = entries.len() > start + HISTORY_PAGE;
        let page: Vec<_> = entries.into_iter().skip(start).take(HISTORY_PAGE).collect();
        let next = page.last().filter(|_| more).map(|entry| entry.id.clone());
        Ok(ActivityPage {
            entries: page,
            next,
        })
    }

    async fn workflow(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Workflow, GatewayError> {
        self.enter(Call::Workflow)?;
        self.project_role(organization, project)?;
        self.with_project_id(project, |found| {
            found
                .workflow
                .as_ref()
                .map(shown)
                .ok_or_else(|| Self::code("workflow_not_prepared"))
        })
    }

    /// Applies the change without the rules of the domain, which the
    /// scenarios try with [`FakeServer::fail_next`] (D34).
    async fn change_workflow(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        change: &WorkflowChange,
    ) -> Result<Workflow, GatewayError> {
        self.workflow_changes.borrow_mut().push(change.clone());
        self.enter(Call::ChangeWorkflow)?;
        self.administering(organization, project)?;
        let new_id = StatusId(self.new_id());
        let retiring_first = self.retiring_before_next_change.borrow_mut().take();
        let with_issues = self.statuses_with_issues.borrow().clone();
        let saved = self.with_project_id(project, |found| {
            let active = found
                .sprints
                .iter()
                .any(|sprint| sprint.state == SprintState::Active);
            let workflow = found
                .workflow
                .as_mut()
                .ok_or_else(|| Self::code("workflow_not_prepared"))?;
            if let Some(retiring) = retiring_first
                && let Some(column) = workflow.statuses.iter_mut().find(|s| s.id == retiring)
            {
                column.retiring = true;
            }
            // A retiring status keeps its name, group and place (D42).
            let retiring = |status: &StatusId, workflow: &Workflow| {
                workflow
                    .statuses
                    .iter()
                    .any(|column| column.id == *status && column.retiring)
            };
            match change {
                WorkflowChange::Rename { status, .. }
                | WorkflowChange::Regroup { status, .. }
                | WorkflowChange::MakeDefaultDone(status)
                    if retiring(status, workflow) =>
                {
                    return Err(Self::code("status_retiring"));
                }
                // Marked, then brought back: it has issues.
                WorkflowChange::Remove(status) if with_issues.contains(status) => {
                    if let Some(column) = workflow.statuses.iter_mut().find(|s| s.id == *status) {
                        column.retiring = false;
                    }
                    return Err(Self::code("status_has_issues"));
                }
                _ => {}
            }
            let position = |status: &StatusId, workflow: &Workflow| {
                workflow
                    .statuses
                    .iter()
                    .position(|column| column.id == *status)
                    .ok_or_else(|| Self::code("status_not_found"))
            };
            match change {
                WorkflowChange::Add { name, group } => workflow.statuses.push(BoardStatus {
                    id: new_id,
                    name: name.trim().to_owned(),
                    group: *group,
                    retiring: false,
                }),
                WorkflowChange::Rename { status, name } => {
                    let index = position(status, workflow)?;
                    workflow.statuses[index].name = name.trim().to_owned();
                }
                WorkflowChange::Regroup { status, group } => {
                    let index = position(status, workflow)?;
                    workflow.statuses[index].group = *group;
                }
                WorkflowChange::Reorder(order) => {
                    if order.len() != workflow.statuses.len() {
                        return Err(Self::code("incomplete_status_order"));
                    }
                    // Ordering moves whole columns (D98).
                    for column in shown(workflow).columns {
                        let at: Vec<usize> = column
                            .statuses
                            .iter()
                            .filter_map(|id| order.iter().position(|other| other == id))
                            .collect();
                        if at.windows(2).any(|pair| pair[1] != pair[0] + 1) {
                            return Err(Self::code("column_split"));
                        }
                    }
                    let mut reordered = Vec::new();
                    for status in order {
                        let index = position(status, workflow)?;
                        reordered.push(workflow.statuses[index].clone());
                    }
                    workflow.statuses = reordered;
                }
                WorkflowChange::Remove(status) => {
                    let index = position(status, workflow)?;
                    workflow.statuses.remove(index);
                }
                WorkflowChange::MakeDefaultDone(status) => {
                    position(status, workflow)?;
                    workflow.default_done = status.clone();
                }
                // With an active sprint a board cannot become continuous;
                // the planned ones stay as they are (D100).
                WorkflowChange::SetMode(mode) => {
                    if workflow.mode == *mode {
                        return Err(Self::code("board_mode_unchanged"));
                    }
                    if *mode == BoardMode::Kanban && active {
                        return Err(Self::code("sprint_active"));
                    }
                    workflow.mode = *mode;
                }
                WorkflowChange::ConfigureColumns { from, columns } => {
                    let now: Vec<ColumnDraft> = shown(workflow)
                        .columns
                        .into_iter()
                        .map(|column| ColumnDraft {
                            name: (column.statuses.len() > 1).then_some(column.name),
                            statuses: column.statuses,
                            wip_limit: column.wip_limit,
                        })
                        .collect();
                    if *from != now {
                        return Err(Self::code("changed_meanwhile"));
                    }
                    let named: Vec<&StatusId> =
                        columns.iter().flat_map(|column| &column.statuses).collect();
                    if named.len() != workflow.statuses.len()
                        || workflow.statuses.iter().any(|s| !named.contains(&&s.id))
                    {
                        return Err(Self::code("incomplete_status_order"));
                    }
                    let mut reordered = Vec::new();
                    for status in named {
                        let index = position(status, workflow)?;
                        reordered.push(workflow.statuses[index].clone());
                    }
                    let mut saved = Vec::new();
                    for column in columns {
                        if column.statuses.is_empty() {
                            return Err(Self::code("column_without_statuses"));
                        }
                        if column.wip_limit.is_some_and(|l| !(1..=999).contains(&l)) {
                            return Err(Self::code("column_limit_out_of_range"));
                        }
                        let alone = column.statuses.len() < 2;
                        if alone && column.wip_limit.is_none() {
                            continue;
                        }
                        // A column of one status is named like it, by `shown`.
                        let name = column.name.as_deref().unwrap_or_default().trim();
                        if !alone && name.is_empty() {
                            return Err(Self::code("column_name_missing"));
                        }
                        if name.chars().count() > 40 {
                            return Err(Self::code("column_name_too_long"));
                        }
                        saved.push(BoardColumn {
                            name: name.to_owned(),
                            statuses: column.statuses.clone(),
                            wip_limit: column.wip_limit,
                        });
                    }
                    let before = shown(workflow).columns;
                    workflow.statuses = reordered;
                    workflow.columns = saved;
                    if shown(workflow).columns == before {
                        return Err(Self::code("columns_unchanged"));
                    }
                }
            }
            Ok(shown(workflow))
        })?;
        self.answer(Call::ChangeWorkflow)?;
        Ok(saved)
    }
}

/// The browser storage, in memory.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    pub last_opened: RefCell<HashMap<(String, OrganizationId), ProjectId>>,
    pub organizations: RefCell<HashMap<AccountId, OrganizationId>>,
    pub language: Cell<Option<Language>>,
    /// A private window or blocked site data: reads find nothing and
    /// writes are lost.
    pub broken: Cell<bool>,
}

impl Storage for MemoryStorage {
    fn last_opened(&self, username: &str, organization: &OrganizationId) -> Option<ProjectId> {
        if self.broken.get() {
            return None;
        }
        self.last_opened
            .borrow()
            .get(&(username.to_owned(), organization.clone()))
            .cloned()
    }

    fn remember_last_opened(
        &self,
        username: &str,
        organization: &OrganizationId,
        project: &ProjectId,
    ) {
        if self.broken.get() {
            return;
        }
        self.last_opened
            .borrow_mut()
            .insert((username.to_owned(), organization.clone()), project.clone());
    }

    fn last_organization(&self, account: &AccountId) -> Option<OrganizationId> {
        if self.broken.get() {
            return None;
        }
        self.organizations.borrow().get(account).cloned()
    }

    fn remember_organization(&self, account: &AccountId, organization: &OrganizationId) {
        if !self.broken.get() {
            let mut kept = self.organizations.borrow_mut();
            kept.insert(account.clone(), organization.clone());
        }
    }

    fn language(&self) -> Option<Language> {
        if self.broken.get() {
            return None;
        }
        self.language.get()
    }

    fn remember_language(&self, language: Language) {
        if !self.broken.get() {
            self.language.set(Some(language));
        }
    }
}

/// The clipboard, in memory.
#[derive(Debug, Default)]
pub struct MemoryClipboard {
    pub text: RefCell<Option<String>>,
    /// The browser does not let the page copy (E7-2).
    pub refuses: Cell<bool>,
}

impl Clipboard for MemoryClipboard {
    async fn copy(&self, text: &str) -> bool {
        if self.refuses.get() {
            return false;
        }
        *self.text.borrow_mut() = Some(text.to_owned());
        true
    }
}

/// The rank of an issue created after every issue of the project (D54).
pub fn rank_after_last(issues: &[BoardIssue]) -> String {
    match issues.iter().map(|issue| issue.rank.as_str()).max() {
        Some(last) => rank_between(last, None),
        None => "0000000001i".to_owned(),
    }
}

/// The new rank of `issue` placed as `placement` says (D54, D57): next to
/// its neighbour, which must be another issue of the project the rule
/// `admits`, and the rank right above or below the neighbour's among the
/// other issues of the project. `None` keeps the rank.
fn rank_next_to(
    issues: &[BoardIssue],
    issue: &IssueId,
    placement: &Placement,
    admits: impl Fn(&BoardIssue) -> bool,
) -> Result<Option<String>, GatewayError> {
    let neighbour = match placement {
        Placement::Keep => return Ok(None),
        Placement::After(id) | Placement::Before(id) => id,
    };
    let mut ranks: Vec<String> = Vec::new();
    let mut neighbour_rank = None;
    for other in issues.iter().filter(|other| other.id != *issue) {
        ranks.push(other.rank.clone());
        if other.id == *neighbour && admits(other) {
            neighbour_rank = Some(other.rank.clone());
        }
    }
    let Some(rank) = neighbour_rank else {
        return Err(FakeServer::code("changed_meanwhile"));
    };
    ranks.sort();
    let new_rank = if let Placement::After(_) = placement {
        let upper = ranks.iter().find(|other| **other > rank).cloned();
        rank_between(&rank, upper.as_deref())
    } else {
        let lower = ranks
            .iter()
            .rev()
            .find(|other| **other < rank)
            .cloned()
            .unwrap_or_default();
        rank_between(&lower, Some(&rank))
    };
    Ok(Some(new_rank))
}

/// The rank of the issue the scenarios seed with that number: the default
/// order of the board is the order by number.
pub fn rank_of_number(number: u32) -> String {
    format!("{number:010}i")
}

/// A rank strictly between `lower` (empty for none) and `upper` (`None` for
/// none), in byte order over the alphabet `0-9a-z` (D54). Test-only.
pub fn rank_between(lower: &str, upper: Option<&str>) -> String {
    fn digit(byte: u8) -> u32 {
        if byte.is_ascii_digit() {
            u32::from(byte - b'0')
        } else {
            u32::from(byte - b'a') + 10
        }
    }
    const ALPHABET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let Some(upper) = upper else {
        return format!("{lower}i");
    };
    // Equal or inverted bounds have nothing between them: the loop below
    // would never end, or underflow.
    assert!(
        lower < upper,
        "no rank between {lower:?} and {upper:?}: seed different ranks"
    );
    let (low, high) = (lower.as_bytes(), upper.as_bytes());
    let mut position = 0;
    loop {
        let a = low.get(position).map_or(0, |byte| digit(*byte));
        let b = high.get(position).map_or(0, |byte| digit(*byte));
        if a != b {
            let mut rank: Vec<u8> = low.iter().copied().take(position + 1).collect();
            while rank.len() < position + 1 {
                rank.push(b'0');
            }
            if b - a > 1 {
                rank[position] = ALPHABET[((a + b) / 2) as usize];
                return String::from_utf8_lossy(&rank).into_owned();
            }
            let mut rank = low.to_vec();
            while rank.len() < position + 1 {
                rank.push(b'0');
            }
            rank.push(b'i');
            return String::from_utf8_lossy(&rank).into_owned();
        }
        position += 1;
    }
}

/// Moves the unfinished issues of a closed sprint where its close said
/// (D56).
fn release(found: &mut FakeProject, sprint: &str, move_to: Option<&str>, done: &[StatusId]) {
    for issue in found.issues.iter_mut() {
        if issue.sprint.as_deref() == Some(sprint) && !done.contains(&issue.status) {
            issue.sprint = move_to.map(str::to_owned);
            issue.revision += 1;
        }
    }
}

impl FakeServer {
    /// The move of the issues of a closed sprint, once its reads are over.
    fn maybe_release(&self) {
        let Some(left) = self.release_after_reads.get() else {
            return;
        };
        if self.pending_release.borrow().is_none() {
            return;
        }
        if left > 0 {
            self.release_after_reads.set(Some(left - 1));
            return;
        }
        let Some((key, sprint, move_to)) = self.pending_release.borrow_mut().take() else {
            return;
        };
        self.with_project(&key, |found| {
            let done: Vec<StatusId> = found
                .workflow
                .as_ref()
                .map(|workflow| {
                    workflow
                        .statuses
                        .iter()
                        .filter(|status| status.group == StatusGroup::Done)
                        .map(|status| status.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            release(found, &sprint, move_to.as_deref(), &done);
        });
    }
}

fn refused(issue: &IssueId, code: &str) -> RefusedIssue {
    RefusedIssue {
        issue: issue.clone(),
        code: code.to_owned(),
    }
}

/// The error the server answers with this code, with the HTTP status it
/// gives it (`ceiba-http`, `error_mapping.rs`), and no identifier: the
/// scenarios written before E19-3 name only the code.
pub fn refusal(code: impl Into<String>) -> GatewayError {
    let code = code.into();
    let status = match code.as_str() {
        "invalid_credentials" | "invalid_session" => 401,
        "not_allowed" | "account_deactivated" | "registration_closed" | "removed_from_project" => {
            403
        }
        "too_many_attempts" | "too_many_requests" => 429,
        "server_busy" => 503,
        "internal" | GatewayError::UNREADABLE => 500,
        "changed_meanwhile"
        | "already_expelled"
        | "member_expelled"
        | "ownership_transfer_pending"
        | "already_project_admin"
        | "owner_deactivated"
        | "owner_must_transfer"
        | "not_expelled"
        | "last_project_admin"
        | "workflow_not_prepared"
        | "status_retiring"
        | "status_has_issues"
        | "sprint_closed"
        | "version_released"
        | "sprint_already_active"
        | "sprint_not_active"
        | "another_sprint_active"
        | "issue_has_children"
        | "ai_rejected"
        | "rank_exhausted" => 409,
        taken if taken.ends_with("_taken") => 409,
        already if already.starts_with("already_") || already.starts_with("same_") => 409,
        missing if missing.ends_with("_not_found") => 404,
        _ => 422,
    };
    GatewayError::refused(status, code)
}

/// The version, if it can still change at that revision (D84).
fn unreleased_version<'a>(
    found: &'a mut FakeProject,
    version: &str,
    revision: u64,
) -> Result<&'a mut Version, GatewayError> {
    let stored = found
        .versions
        .iter_mut()
        .find(|stored| stored.id == version)
        .ok_or_else(|| refusal("version_not_found".to_owned()))?;
    if stored.state == VersionState::Released {
        return Err(refusal("version_released".to_owned()));
    }
    if stored.revision != revision {
        return Err(refusal("changed_meanwhile".to_owned()));
    }
    Ok(stored)
}

/// No other version of the project has that name (D84).
fn unique_version_name(
    found: &FakeProject,
    except: Option<&str>,
    name: &str,
) -> Result<(), GatewayError> {
    let taken = found.versions.iter().any(|other| {
        Some(other.id.as_str()) != except && other.name.to_lowercase() == name.trim().to_lowercase()
    });
    if taken {
        Err(refusal("version_name_taken".to_owned()))
    } else {
        Ok(())
    }
}

/// Releases a version, and moves its open issues where asked (D84).
pub fn release_version(found: &mut FakeProject, version: &str, move_to: Option<&str>) -> Version {
    let done: Vec<StatusId> = found
        .workflow
        .iter()
        .flat_map(|workflow| &workflow.statuses)
        .filter(|status| status.group == StatusGroup::Done)
        .map(|status| status.id.clone())
        .collect();
    for issue in &mut found.issues {
        if issue.version.as_deref() == Some(version) && !done.contains(&issue.status) {
            issue.version = move_to.map(str::to_owned);
            issue.revision += 1;
        }
    }
    mark_released(found, version)
}

/// Releases a version whose open issues are still where they were.
fn mark_released(found: &mut FakeProject, version: &str) -> Version {
    let stored = found
        .versions
        .iter_mut()
        .find(|stored| stored.id == version)
        .expect("the version");
    stored.state = VersionState::Released;
    stored.released_at = Some("2026-12-24T15:00:00Z".to_owned());
    stored.revision += 1;
    stored.clone()
}
