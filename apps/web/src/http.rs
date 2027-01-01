//! The `Gateway` adapter of the web: the API of the server (D27, D30).
//!
//! The API is on the page's own origin (D31), or on the origin given at
//! build time in `CEIBA_API_URL` when the interface is deployed apart from
//! the server (D59). The session travels in its `HttpOnly` cookie, which the
//! browser sends on its own; the page never sees it.

use ceiba_ui::Language;
use ceiba_ui::gateway::{
    AccessLevel, AccessTokenInfo, AccessTokenStatus, AccessTokens, AccountId, AiIdea, AiModel,
    AiProvider, AiReply, AiTurn, ChangedIssues, ColumnDraft, DeletedIssues, EmailSettings, Gateway,
    GatewayError, GitHubItem, GitHubItemKind, GitHubProblem, GitHubRepository, IssueGitHub,
    IssuedResetCode, IssuesChange, Me, Mode, MyOrganization, NamedOrganization, NewAccessToken,
    NewAccount, NewOrganization, NewProject, NewSprint, NewWorkspace, Notification,
    NotificationReason, OpenedProject, OrganizationId, OrganizationMember, OrganizationPlugins,
    OrganizationProject, OrganizationRole, OwnershipTransfer, OwnershipTransferId, PluginChoice,
    PluginInfo, ProjectAi, ProjectEdit, ProjectGitHub, ProjectId, ProjectMembership, ProjectPlugin,
    ProjectRole, ProjectRules, ProjectSummary, ProjectTemplate, PullChecks, PullReview, PullState,
    RefusedIssue, RequestId, ServerInfo, SessionId, SessionInfo, SessionStatus, Sprint, SprintEdit,
    SprintState, Version, VersionDraft, VersionState, WorkspaceUse,
};
use ceiba_ui::gateway::{ActivityEntry, ActivityPage, Happened};
use ceiba_ui::gateway::{
    BoardColumn, BoardIssue, BoardMode, BoardStatus, FileContent, IssueAttachment, IssueComment,
    IssueEdit, IssueHistoryEntry, IssueHistoryKind, IssueHistoryPage, IssueId, IssueType,
    IssueWatcher, NewIssue, Placement, Priority, StatusGroup, StatusId, Workflow, WorkflowChange,
};
use ceiba_ui::gateway::{
    Burndown, BurndownStep, Progress, ReportedSprint, Reports, SprintVelocity, StatusShare, Work,
};
use ceiba_ui::gateway::{Column, FilterDraft, SavedFilter, SavedPlugins, SearchResult};
use ceiba_ui::gateway::{ImportFailure, ImportPreview, ImportProblem, ImportReport, Separator};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestCredentials, RequestInit, Response};

use crate::address;

const API: &str = "/api/v1";

/// The origin of the API, read when the interface is built (D59): empty for
/// the page's own origin (D31), or `https://api.example.com` when the
/// interface is served apart from the server.
const API_ORIGIN: &str = match option_env!("CEIBA_API_URL") {
    Some(origin) => origin,
    None => "",
};

// A value without a scheme would be read as a path of the page's own origin:
// the build fails instead.
const _: () = assert!(
    is_api_origin(API_ORIGIN),
    "CEIBA_API_URL must be empty or start with https:// or http://"
);

/// Whether `origin` is empty or starts with `https://` or `http://`.
const fn is_api_origin(origin: &str) -> bool {
    const fn starts_with(text: &[u8], prefix: &[u8]) -> bool {
        if text.len() < prefix.len() {
            return false;
        }
        let mut i = 0;
        while i < prefix.len() {
            if text[i] != prefix[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    let origin = origin.as_bytes();
    origin.is_empty() || starts_with(origin, b"https://") || starts_with(origin, b"http://")
}

/// The address of an API path, on `origin` (empty for the page's own).
fn api_url(origin: &str, path: &str) -> String {
    format!("{}{API}{path}", origin.trim_end_matches('/'))
}

/// The cookie goes to the page's own origin, or also to the API's when it is
/// another one: the server gives that origin CORS (`CEIBA_ALLOWED_ORIGINS`).
fn credentials(origin: &str) -> RequestCredentials {
    if origin.is_empty() {
        RequestCredentials::SameOrigin
    } else {
        RequestCredentials::Include
    }
}

/// The calls of the interface, over HTTP.
#[derive(Debug, Clone, Copy, Default)]
pub struct HttpGateway;

/// An error of the API, in the format of RFC 9457 (D64). The interface
/// reads its stable code and, for a query that is wrong, where (E8-1); the
/// other members are ignored.
#[derive(Deserialize)]
struct ErrorBody {
    code: String,
    #[serde(default)]
    position: Option<u32>,
    #[serde(default)]
    term: Option<String>,
}

/// The error an answer that is not a success says, with its HTTP status
/// and the identifier of its request (E19-3): the status of the answer, not
/// the advisory `status` member of the body (RFC 9457).
fn error_of(text: &str, status: u16, request_id: Option<RequestId>) -> GatewayError {
    let (code, position, term) = match serde_json::from_str::<ErrorBody>(text) {
        Ok(body) => (body.code, body.position, body.term),
        Err(_) => (GatewayError::UNREADABLE.to_owned(), None, None),
    };
    GatewayError::refused(status, code)
        .at(position, term)
        .with_request_id(request_id)
}

#[derive(Serialize)]
struct LogInBody<'a> {
    username: &'a str,
    password: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    device: Option<&'a str>,
}

#[derive(Deserialize)]
struct ServerBody {
    founded: bool,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    open: Option<bool>,
}

#[derive(Deserialize)]
struct CatalogueBody {
    plugins: Vec<PluginBody>,
}

#[derive(Deserialize)]
struct PluginBody {
    id: String,
    ready: bool,
    for_teams: bool,
    suggested_to_teams: bool,
    needs: Option<String>,
    #[serde(default)]
    apart: bool,
}

/// What an organization chose, sent and received (E11-4).
#[derive(Serialize, Deserialize)]
struct PluginChoiceBody {
    r#use: Option<String>,
    chosen: Vec<String>,
    revision: u32,
}

/// What `GET` answers: the choice and which others keep data (E11-2).
#[derive(Deserialize)]
struct OrganizationPluginsBody {
    #[serde(flatten)]
    choice: PluginChoiceBody,
    kept: Vec<String>,
    #[serde(default)]
    missing: Vec<String>,
}

/// What `PUT` answers: the choice and what is to be downloaded (E11-5).
#[derive(Deserialize)]
struct SavedPluginsBody {
    #[serde(flatten)]
    choice: PluginChoiceBody,
    #[serde(default)]
    missing: Vec<String>,
}

fn plugin_choice(body: PluginChoiceBody) -> PluginChoice {
    let workspace_use = match body.r#use.as_deref() {
        Some("personal") => Some(WorkspaceUse::Personal),
        Some("team") => Some(WorkspaceUse::Team),
        _ => None,
    };
    PluginChoice {
        workspace_use,
        chosen: body.chosen,
        revision: body.revision,
    }
}

#[derive(Deserialize)]
struct BellBody {
    on: bool,
    notifications: Vec<NotificationBody>,
}

#[derive(Deserialize)]
struct UnreadBody {
    organizations: Vec<UnreadInBody>,
}

#[derive(Deserialize)]
struct UnreadInBody {
    id: String,
    unread: usize,
}

#[derive(Deserialize)]
struct NotificationBody {
    id: String,
    reason: String,
    status: Option<String>,
    actor: String,
    project_id: String,
    issue_id: String,
    issue_key: String,
    issue_title: String,
    occurred_at: String,
    read: bool,
}

impl NotificationBody {
    /// `None` for a reason of a newer server, which has no words here.
    fn notification(self) -> Option<Notification> {
        let reason = match self.reason.as_str() {
            "assigned" => NotificationReason::Assigned,
            "mentioned" => NotificationReason::Mentioned,
            "commented" => NotificationReason::Commented,
            "attached" => NotificationReason::Attached,
            "status_changed" => NotificationReason::StatusChanged(self.status?),
            _ => return None,
        };
        Some(Notification {
            id: self.id,
            reason,
            actor: self.actor,
            project: ProjectId(self.project_id),
            issue: IssueId(self.issue_id),
            issue_key: self.issue_key,
            issue_title: self.issue_title,
            occurred_at: self.occurred_at,
            read: self.read,
        })
    }
}

#[derive(Serialize)]
struct ReadBody<'a> {
    ids: &'a [String],
}

#[derive(Serialize)]
struct WorkspaceBody<'a> {
    username: &'a str,
    organization_name: &'a str,
}

#[derive(Serialize)]
struct FoundBody<'a> {
    username: &'a str,
    email: &'a str,
    password: &'a str,
    organization_name: &'a str,
}

#[derive(Serialize)]
struct RegisterBody<'a> {
    team_code: &'a str,
    username: &'a str,
    email: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
struct ResetBody<'a> {
    code: &'a str,
    new_password: &'a str,
}

#[derive(Serialize)]
struct DeactivateAccountBody<'a> {
    password: &'a str,
}

#[derive(Serialize)]
struct ChangePasswordBody<'a> {
    current_password: &'a str,
    new_password: &'a str,
}

#[derive(Deserialize)]
struct MeBody {
    account_id: String,
    username: String,
    email: Option<String>,
    organizations: Vec<OrganizationBody>,
    may_found_organizations: bool,
}

#[derive(Deserialize)]
struct OrganizationBody {
    id: String,
    name: String,
    role: String,
    expelled: bool,
}

#[derive(Deserialize)]
struct SessionsBody {
    sessions: Vec<SessionBody>,
}

#[derive(Deserialize)]
struct SessionBody {
    id: String,
    device: Option<String>,
    status: String,
    started_at: String,
    expires_at: String,
    current: bool,
}

#[derive(Deserialize)]
struct AiBody {
    on: bool,
    provider: Option<String>,
    model: Option<String>,
    may_configure: bool,
    can_connect: bool,
    providers: Vec<AiProviderBody>,
}

#[derive(Deserialize)]
struct AiProviderBody {
    id: String,
    models: Vec<AiModelBody>,
}

#[derive(Deserialize)]
struct AiModelBody {
    id: String,
    name: String,
}

impl AiBody {
    fn ai(self) -> ProjectAi {
        let model = |model: AiModelBody| AiModel {
            id: model.id,
            name: model.name,
        };
        let providers = self.providers.into_iter().map(|provider| AiProvider {
            id: provider.id,
            models: provider.models.into_iter().map(model).collect(),
        });
        ProjectAi {
            on: self.on,
            provider: self.provider,
            model: self.model,
            may_configure: self.may_configure,
            can_connect: self.can_connect,
            providers: providers.collect(),
        }
    }
}

#[derive(Serialize)]
struct ConnectAiBody<'a> {
    provider: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<&'a str>,
    model: &'a str,
}

#[derive(Serialize)]
struct AskAiBody<'a> {
    turns: Vec<AiTurnBody<'a>>,
}

#[derive(Serialize)]
struct AiTurnBody<'a> {
    by: &'static str,
    text: &'a str,
    ideas: Vec<AiIdeaBody>,
}

impl<'a> AiTurnBody<'a> {
    fn of(turn: &'a AiTurn) -> Self {
        match turn {
            AiTurn::Person(text) => Self {
                by: "person",
                text,
                ideas: Vec::new(),
            },
            AiTurn::Assistant { text, ideas } => Self {
                by: "assistant",
                text,
                ideas: ideas
                    .iter()
                    .map(|idea| AiIdeaBody {
                        r#type: issue_type_text(idea.issue_type).to_owned(),
                        title: idea.title.clone(),
                        description: idea.description.clone(),
                    })
                    .collect(),
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
struct AiIdeaBody {
    r#type: String,
    title: String,
    description: String,
}

#[derive(Deserialize)]
struct AiReplyBody {
    text: String,
    ideas: Vec<AiIdeaBody>,
    left_out: usize,
}

impl AiReplyBody {
    fn reply(self) -> Result<AiReply, GatewayError> {
        let ideas = self.ideas.into_iter().map(|idea| {
            Ok(AiIdea {
                issue_type: match idea.r#type.as_str() {
                    "epic" => IssueType::Epic,
                    "story" => IssueType::Story,
                    "task" => IssueType::Task,
                    "bug" => IssueType::Bug,
                    _ => return Err(unreadable()),
                },
                title: idea.title,
                description: idea.description,
            })
        });
        Ok(AiReply {
            ideas: ideas.collect::<Result<_, _>>()?,
            text: self.text,
            left_out: self.left_out,
        })
    }
}

#[derive(Deserialize)]
struct ProjectPluginBody {
    id: String,
    on: bool,
}

#[derive(Deserialize)]
struct ProjectPluginsBody {
    plugins: Vec<ProjectPluginBody>,
}

impl ProjectPluginsBody {
    fn plugins(self) -> Vec<ProjectPlugin> {
        let plugins = self.plugins.into_iter();
        plugins
            .map(|one| ProjectPlugin {
                id: one.id,
                on: one.on,
            })
            .collect()
    }
}

#[derive(Deserialize)]
struct ProjectGitHubBody {
    on: bool,
    can_connect: bool,
    repositories: Vec<RepositoryBody>,
}

#[derive(Deserialize)]
struct RepositoryBody {
    id: String,
    name: String,
    synced_at: Option<String>,
    problem: Option<String>,
}

impl RepositoryBody {
    fn repository(self) -> Result<GitHubRepository, GatewayError> {
        Ok(GitHubRepository {
            id: self.id,
            name: self.name,
            synced_at: self.synced_at,
            problem: match self.problem.as_deref() {
                None => None,
                Some("token_refused") => Some(GitHubProblem::TokenRefused),
                Some("repository_not_found") => Some(GitHubProblem::RepositoryNotFound),
                Some("rate_limited") => Some(GitHubProblem::RateLimited),
                Some("unreachable") => Some(GitHubProblem::Unreachable),
                Some("token_unreadable") => Some(GitHubProblem::TokenUnreadable),
                Some(_) => return Err(unreadable()),
            },
        })
    }
}

#[derive(Serialize)]
struct ConnectRepositoryBody<'a> {
    name: &'a str,
    token: &'a str,
}

#[derive(Deserialize)]
struct IssueGitHubBody {
    on: bool,
    items: Vec<GitHubItemBody>,
}

#[derive(Deserialize)]
struct GitHubItemBody {
    kind: String,
    repository: String,
    id: String,
    title: String,
    url: String,
    author: Option<String>,
    state: Option<String>,
    checks: Option<String>,
    review: Option<String>,
}

impl GitHubItemBody {
    fn item(self) -> Result<GitHubItem, GatewayError> {
        let kind = match (self.kind.as_str(), self.state.as_deref()) {
            ("branch", _) => GitHubItemKind::Branch,
            ("commit", _) => GitHubItemKind::Commit,
            ("pull", Some(state)) => GitHubItemKind::Pull {
                state: match state {
                    "draft" => PullState::Draft,
                    "open" => PullState::Open,
                    "merged" => PullState::Merged,
                    "closed" => PullState::Closed,
                    _ => return Err(unreadable()),
                },
                checks: match self.checks.as_deref() {
                    None => None,
                    Some("pending") => Some(PullChecks::Pending),
                    Some("success") => Some(PullChecks::Success),
                    Some("failure") => Some(PullChecks::Failure),
                    Some(_) => return Err(unreadable()),
                },
                review: match self.review.as_deref() {
                    None => None,
                    Some("required") => Some(PullReview::Required),
                    Some("approved") => Some(PullReview::Approved),
                    Some("changes_requested") => Some(PullReview::ChangesRequested),
                    Some(_) => return Err(unreadable()),
                },
            },
            _ => return Err(unreadable()),
        };
        Ok(GitHubItem {
            kind,
            repository: self.repository,
            id: self.id,
            title: self.title,
            url: self.url,
            author: self.author,
        })
    }
}

#[derive(Deserialize)]
struct EmailBody {
    on: bool,
    can_send: bool,
    address: Option<String>,
    wanted: bool,
    language: String,
}

#[derive(Serialize)]
struct ChooseEmailsBody {
    wanted: bool,
    language: &'static str,
}

#[derive(Deserialize)]
struct AccessTokensBody {
    on: bool,
    tokens: Vec<AccessTokenBody>,
}

#[derive(Deserialize)]
struct AccessTokenBody {
    id: String,
    name: String,
    access: String,
    status: String,
    created_at: String,
    expires_at: String,
}

#[derive(Deserialize)]
struct NewAccessTokenBody {
    token: String,
    #[serde(flatten)]
    info: AccessTokenBody,
}

#[derive(Serialize)]
struct CreateAccessTokenBody<'a> {
    name: &'a str,
    access: &'static str,
}

#[derive(Deserialize)]
struct MembersBody {
    members: Vec<MemberBody>,
}

#[derive(Deserialize)]
struct MemberBody {
    account_id: String,
    username: String,
    role: String,
    active: bool,
    expelled: bool,
    left: bool,
    email: Option<String>,
}

#[derive(Deserialize)]
struct TeamCodeBody {
    team_code: String,
}

#[derive(Deserialize)]
struct IssuedBody {
    code: String,
    expires_at: String,
}

#[derive(Deserialize)]
struct ProjectMembersBody {
    members: Vec<ProjectMemberBody>,
}

#[derive(Deserialize)]
struct ProjectMemberBody {
    account_id: String,
    role: String,
}

#[derive(Deserialize)]
struct SprintsBody {
    sprints: Vec<SprintBody>,
}

#[derive(Deserialize)]
struct SprintBody {
    sprint_id: String,
    name: String,
    goal: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    state: String,
    revision: u64,
    created_at: String,
    updated_at: String,
}

#[derive(Serialize)]
struct NewSprintBody<'a> {
    name: &'a str,
    goal: Option<&'a str>,
    start_date: Option<&'a str>,
    end_date: Option<&'a str>,
}

#[derive(Serialize)]
struct EditSprintBody<'a> {
    revision: u64,
    name: &'a str,
    goal: Option<&'a str>,
    start_date: Option<&'a str>,
    end_date: Option<&'a str>,
}

#[derive(Serialize)]
struct StartSprintBody {
    revision: u64,
}

/// What closing a sprint sends (E6-3, D56).
#[derive(Serialize)]
struct CloseSprintBody<'a> {
    revision: u64,
    move_to: Option<&'a str>,
}

#[derive(Serialize)]
struct AddMemberBody<'a> {
    account_id: &'a str,
    role: &'static str,
}

#[derive(Serialize)]
struct RoleBody {
    role: &'static str,
}

#[derive(Deserialize)]
struct OrganizationProjectsBody {
    projects: Vec<OrganizationProjectBody>,
}

#[derive(Deserialize)]
struct OrganizationProjectBody {
    project_id: String,
    key: String,
    name: String,
    members: u32,
    admins: Vec<String>,
    role: Option<String>,
}

#[derive(Serialize)]
struct OfferBody<'a> {
    username: &'a str,
}

#[derive(Deserialize)]
struct OwnershipBody {
    transfer: Option<TransferBody>,
}

#[derive(Deserialize)]
struct TransferBody {
    id: String,
    offered_by: String,
    recipient: String,
    expires_at: String,
}

#[derive(Deserialize)]
struct CodeBody {
    code: String,
}

#[derive(Deserialize)]
struct ProjectsBody {
    projects: Vec<ProjectBody>,
}

#[derive(Deserialize)]
struct ProjectBody {
    project_id: String,
    key: String,
    name: String,
    role: String,
    #[serde(default)]
    template: Option<String>,
    #[serde(default)]
    description: Option<String>,
    /// Missing in the list of projects, which does not use it.
    #[serde(default)]
    revision: u32,
    /// Missing there too.
    #[serde(default)]
    rules: Option<RulesBody>,
}

#[derive(Deserialize)]
struct RulesBody {
    parallel_sprints: bool,
    delete_with_subtasks: bool,
    release_with_open_issues: bool,
}

#[derive(Serialize)]
struct ChangeRulesBody {
    parallel_sprints: bool,
    delete_with_subtasks: bool,
    release_with_open_issues: bool,
    revision: u32,
}

#[derive(Serialize)]
struct EditProjectBody<'a> {
    name: &'a str,
    key: &'a str,
    description: &'a str,
    revision: u32,
}

#[derive(Serialize)]
struct CreateBody<'a> {
    name: &'a str,
    key: &'a str,
    template: &'static str,
    language: &'static str,
}

#[derive(Deserialize)]
struct CreatedBody {
    project_id: String,
}

#[derive(Serialize)]
struct JoinOrganizationBody<'a> {
    team_code: &'a str,
}

#[derive(Serialize)]
struct RenameOrganizationBody<'a> {
    name: &'a str,
    current_name: &'a str,
}

#[derive(Serialize)]
struct FoundAnotherBody<'a> {
    organization_name: &'a str,
}

#[derive(Deserialize)]
struct NamedOrganizationBody {
    organization_id: String,
    name: String,
}

fn named(text: &str) -> Result<NamedOrganization, GatewayError> {
    let body: NamedOrganizationBody = read(text)?;
    Ok(NamedOrganization {
        id: OrganizationId(body.organization_id),
        name: body.name,
    })
}

#[derive(Serialize)]
struct JoinBody<'a> {
    code: &'a str,
}

/// An answer the interface cannot read: as if the server had failed.
fn unreadable() -> GatewayError {
    GatewayError::refused(200, GatewayError::UNREADABLE)
}

fn role(role: &str) -> Result<ProjectRole, GatewayError> {
    match role {
        "admin" => Ok(ProjectRole::Admin),
        "member" => Ok(ProjectRole::Member),
        "read_only" => Ok(ProjectRole::ReadOnly),
        _ => Err(unreadable()),
    }
}

fn role_name(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Admin => "admin",
        ProjectRole::Member => "member",
        ProjectRole::ReadOnly => "read_only",
    }
}

fn organization_role(role: &str) -> Result<OrganizationRole, GatewayError> {
    match role {
        "owner" => Ok(OrganizationRole::Owner),
        "admin" => Ok(OrganizationRole::Admin),
        "member" => Ok(OrganizationRole::Member),
        _ => Err(unreadable()),
    }
}

fn organization_role_name(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Owner => "owner",
        OrganizationRole::Admin => "admin",
        OrganizationRole::Member => "member",
    }
}

fn session_status(status: &str) -> Result<SessionStatus, GatewayError> {
    match status {
        "active" => Ok(SessionStatus::Active),
        "revoked" => Ok(SessionStatus::Revoked),
        "expired" => Ok(SessionStatus::Expired),
        _ => Err(unreadable()),
    }
}

#[derive(Deserialize)]
struct VersionsBody {
    versions: Vec<VersionBody>,
}

#[derive(Deserialize)]
struct VersionBody {
    version_id: String,
    name: String,
    description: Option<String>,
    release_date: Option<String>,
    state: String,
    released_at: Option<String>,
    revision: u64,
}

impl VersionBody {
    fn version(self) -> Result<Version, GatewayError> {
        Ok(Version {
            id: self.version_id,
            name: self.name,
            description: self.description,
            release_date: self.release_date,
            state: match self.state.as_str() {
                "unreleased" => VersionState::Unreleased,
                "released" => VersionState::Released,
                _ => return Err(unreadable()),
            },
            released_at: self.released_at,
            revision: self.revision,
        })
    }
}

fn sprint_state(state: &str) -> Result<SprintState, GatewayError> {
    match state {
        "planned" => Ok(SprintState::Planned),
        "active" => Ok(SprintState::Active),
        "closed" => Ok(SprintState::Closed),
        _ => Err(unreadable()),
    }
}

impl SprintBody {
    fn sprint(self) -> Result<Sprint, GatewayError> {
        Ok(Sprint {
            id: self.sprint_id,
            name: self.name,
            goal: self.goal,
            start_date: self.start_date,
            end_date: self.end_date,
            state: sprint_state(&self.state)?,
            revision: self.revision,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

impl ProjectBody {
    fn summary(self) -> Result<ProjectSummary, GatewayError> {
        Ok(ProjectSummary {
            role: role(&self.role)?,
            id: ProjectId(self.project_id),
            key: self.key,
            name: self.name,
        })
    }

    fn opened(self) -> Result<OpenedProject, GatewayError> {
        Ok(OpenedProject {
            role: role(&self.role)?,
            template: match self.template.as_deref() {
                Some("scrum") => Some(ProjectTemplate::Scrum),
                Some("kanban") => Some(ProjectTemplate::Kanban),
                Some("bugs") => Some(ProjectTemplate::BugTracking),
                _ => None,
            },
            id: ProjectId(self.project_id),
            key: self.key,
            name: self.name,
            description: self.description,
            rules: self
                .rules
                .map(|rules| ProjectRules {
                    parallel_sprints: rules.parallel_sprints,
                    delete_with_subtasks: rules.delete_with_subtasks,
                    release_with_open_issues: rules.release_with_open_issues,
                })
                .unwrap_or_default(),
            revision: self.revision,
        })
    }
}

/// Sends one request and answers the body of a successful response, or the
/// error code of a failed one.
async fn send(method: &str, path: &str, body: Option<String>) -> Result<String, GatewayError> {
    send_identified(method, path, body)
        .await
        .map(|(text, _)| text)
}

/// Sends one request and reads its answer with `decode`. An answer that
/// cannot be read, even one that succeeded, carries the identifier of its
/// request, so its failure of the system has a code to report (E19-3).
async fn fetch<T>(
    method: &str,
    path: &str,
    body: Option<String>,
    decode: impl FnOnce(String) -> Result<T, GatewayError>,
) -> Result<T, GatewayError> {
    let (text, request_id) = send_identified(method, path, body).await?;
    decode_answer(text, request_id, decode)
}

/// Reads a successful answer; if it cannot, the error carries the
/// identifier of the request (E19-3).
fn decode_answer<T>(
    text: String,
    request_id: Option<RequestId>,
    decode: impl FnOnce(String) -> Result<T, GatewayError>,
) -> Result<T, GatewayError> {
    decode(text).map_err(|error| error.with_request_id(request_id))
}

/// Sends one request and answers the body of a successful response with the
/// identifier of its request (`X-Request-Id`, E19-2), or the error of a
/// failed one.
async fn send_identified(
    method: &str,
    path: &str,
    body: Option<String>,
) -> Result<(String, Option<RequestId>), GatewayError> {
    let body = body.map(|body| ("application/json", JsValue::from(body)));
    send_body(method, path, body).await
}

/// The same with a body of any kind: its type and what `fetch` sends.
async fn send_body(
    method: &str,
    path: &str,
    body: Option<(&str, JsValue)>,
) -> Result<(String, Option<RequestId>), GatewayError> {
    let (response, request_id) = respond(method, path, body).await?;
    let text = text_of(&response).await;
    if response.ok() {
        return Ok((text, request_id));
    }
    Err(error_of(&text, response.status(), request_id))
}

/// Sends one `GET` and answers the bytes of a successful response as they
/// are: reading them as text would drop the byte order mark of a CSV file.
async fn download(path: &str) -> Result<FileContent, GatewayError> {
    let (response, request_id) = respond("GET", path, None).await?;
    if !response.ok() {
        let text = text_of(&response).await;
        return Err(error_of(&text, response.status(), request_id));
    }
    // Cut off on its way: as an answer that cannot be read.
    let cut = || unreadable().with_request_id(request_id);
    let promise = response.array_buffer().map_err(|_| cut())?;
    let content = JsFuture::from(promise).await.map_err(|_| cut())?;
    Ok(FileContent::new(
        &js_sys::Uint8Array::new(&content).to_vec(),
    ))
}

async fn text_of(response: &Response) -> String {
    match response.text() {
        Ok(promise) => JsFuture::from(promise)
            .await
            .ok()
            .and_then(|text| text.as_string())
            .unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// Sends one request and answers its response, whatever its status, with the
/// identifier of its request.
async fn respond(
    method: &str,
    path: &str,
    body: Option<(&str, JsValue)>,
) -> Result<(Response, Option<RequestId>), GatewayError> {
    let window = web_sys::window().ok_or(GatewayError::Unreachable)?;
    let init = RequestInit::new();
    init.set_method(method);
    init.set_credentials(credentials(API_ORIGIN));
    if let Some((_, body)) = &body {
        init.set_body(body);
    }
    let request = Request::new_with_str_and_init(&api_url(API_ORIGIN, path), &init)
        .map_err(|_| GatewayError::Unreachable)?;
    if let Some((media_type, _)) = &body {
        request
            .headers()
            .set("content-type", media_type)
            .map_err(|_| GatewayError::Unreachable)?;
    }
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| GatewayError::Unreachable)?;
    let response: Response = response.dyn_into().map_err(|_| GatewayError::Unreachable)?;
    let request_id = response
        .headers()
        .get("x-request-id")
        .ok()
        .flatten()
        .and_then(|id| RequestId::parse(&id));
    Ok((response, request_id))
}

fn read<T: DeserializeOwned>(text: &str) -> Result<T, GatewayError> {
    serde_json::from_str(text).map_err(|_| unreadable())
}

fn write<T: Serialize>(body: &T) -> Result<String, GatewayError> {
    serde_json::to_string(body).map_err(|_| unreadable())
}

fn template(template: ProjectTemplate) -> &'static str {
    match template {
        ProjectTemplate::Scrum => "scrum",
        ProjectTemplate::Kanban => "kanban",
        ProjectTemplate::BugTracking => "bugs",
    }
}

/// The workflow as the API writes it (D38).
#[derive(Deserialize)]
struct WorkflowBody {
    statuses: Vec<StatusBody>,
    default_done: String,
    board: BoardBody,
}

#[derive(Deserialize)]
struct BoardBody {
    mode: String,
    columns: Vec<ColumnBody>,
}

#[derive(Deserialize)]
struct ColumnBody {
    name: String,
    statuses: Vec<String>,
    #[serde(default)]
    wip_limit: Option<u32>,
}

#[derive(Deserialize)]
struct StatusBody {
    status_id: String,
    name: String,
    category: String,
    /// Being removed (D42); absent from a server from before it.
    #[serde(default)]
    retiring: bool,
}

impl WorkflowBody {
    fn workflow(self) -> Result<Workflow, GatewayError> {
        let statuses = self
            .statuses
            .into_iter()
            .map(|status| {
                Ok(BoardStatus {
                    id: StatusId(status.status_id),
                    name: status.name,
                    group: status_group(&status.category)?,
                    retiring: status.retiring,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let columns = self
            .board
            .columns
            .into_iter()
            .map(|column| BoardColumn {
                name: column.name,
                statuses: column.statuses.into_iter().map(StatusId).collect(),
                wip_limit: column.wip_limit,
            })
            .collect();
        Ok(Workflow {
            statuses,
            columns,
            default_done: StatusId(self.default_done),
            mode: board_mode(&self.board.mode)?,
        })
    }
}

/// How the board works, as the API names it (E5-3, D100).
fn board_mode(text: &str) -> Result<BoardMode, GatewayError> {
    match text {
        "sprint" => Ok(BoardMode::Sprint),
        "kanban" => Ok(BoardMode::Kanban),
        _ => Err(unreadable()),
    }
}

fn mode_body(mode: BoardMode) -> serde_json::Value {
    let mode = match mode {
        BoardMode::Sprint => "sprint",
        BoardMode::Kanban => "kanban",
    };
    serde_json::json!({ "mode": mode })
}

/// What `PUT …/issues/{issue}/rank` sends (D57, D100): the neighbour's
/// sprint only when it is not that of the issue, `null` for none.
fn rank_body(placement: &Placement, sprint: Option<Option<&str>>) -> serde_json::Value {
    // The interface never sends `Keep` (D57): a drop in its own place does
    // not ask the server.
    let mut body = match placement {
        Placement::Keep => serde_json::json!({}),
        Placement::After(neighbour) => serde_json::json!({ "after": neighbour.0 }),
        Placement::Before(neighbour) => serde_json::json!({ "before": neighbour.0 }),
    };
    if let Some(sprint) = sprint {
        body["neighbour_sprint"] = sprint.into();
    }
    body
}

/// What `PUT …/workflow/columns` sends: no name for a column of one status.
fn columns_body(from: &[ColumnDraft], columns: &[ColumnDraft]) -> serde_json::Value {
    serde_json::json!({ "from": layout_body(from), "columns": layout_body(columns) })
}

fn layout_body(columns: &[ColumnDraft]) -> Vec<serde_json::Value> {
    columns
        .iter()
        .map(|column| {
            let statuses: Vec<&str> = column.statuses.iter().map(|s| s.0.as_str()).collect();
            let mut body = serde_json::json!({ "statuses": statuses });
            if let Some(name) = &column.name {
                body["name"] = name.as_str().into();
            }
            if let Some(limit) = column.wip_limit {
                body["wip_limit"] = limit.into();
            }
            body
        })
        .collect()
}

fn status_group(group: &str) -> Result<StatusGroup, GatewayError> {
    match group {
        "to_do" => Ok(StatusGroup::ToDo),
        "in_progress" => Ok(StatusGroup::InProgress),
        "done" => Ok(StatusGroup::Done),
        _ => Err(unreadable()),
    }
}

fn group(group: StatusGroup) -> &'static str {
    match group {
        StatusGroup::ToDo => "to_do",
        StatusGroup::InProgress => "in_progress",
        StatusGroup::Done => "done",
    }
}

fn access_token(body: AccessTokenBody) -> Result<AccessTokenInfo, GatewayError> {
    Ok(AccessTokenInfo {
        access: match body.access.as_str() {
            "read" => AccessLevel::Read,
            "write" => AccessLevel::Write,
            _ => return Err(unreadable()),
        },
        status: match body.status.as_str() {
            "active" => AccessTokenStatus::Active,
            "password_changed" => AccessTokenStatus::PasswordChanged,
            "revoked" => AccessTokenStatus::Revoked,
            "expired" => AccessTokenStatus::Expired,
            _ => return Err(unreadable()),
        },
        id: body.id,
        name: body.name,
        created_at: body.created_at,
        expires_at: body.expires_at,
    })
}

/// Where an assistant connects (E14-7): the server of the API, which may not
/// be the one of the page.
fn assistant_address() -> String {
    if API_ORIGIN.is_empty() {
        api_url(&address::origin(), "/mcp")
    } else {
        api_url(API_ORIGIN, "/mcp")
    }
}

fn organization_path(organization: &OrganizationId, rest: &str) -> String {
    format!("/organizations/{}{rest}", organization.0)
}

fn project_path(organization: &OrganizationId, project: &ProjectId, rest: &str) -> String {
    format!(
        "/organizations/{}/projects/{}{rest}",
        organization.0, project.0
    )
}

fn attachments_path(organization: &OrganizationId, project: &ProjectId, issue: &IssueId) -> String {
    let issues = project_path(organization, project, "/issues");
    format!("{issues}/{}/attachments", issue.0)
}

/// The address of the content of a file (E4-6, D82), for the preview of an
/// image or, with `download`, to keep it.
pub(crate) fn attachment_url(
    organization: &OrganizationId,
    project: &ProjectId,
    issue: &IssueId,
    attachment: &str,
    download: bool,
) -> String {
    let path = attachments_path(organization, project, issue);
    let download = if download { "?download=1" } else { "" };
    api_url(API_ORIGIN, &format!("{path}/{attachment}{download}"))
}

impl Gateway for HttpGateway {
    async fn server(&self) -> Result<ServerInfo, GatewayError> {
        fetch("GET", "/server", None, |text| {
            let body: ServerBody = read(&text)?;
            let mode = match body.mode.as_deref() {
                Some("local") => Mode::Local,
                _ => Mode::Server,
            };
            Ok(ServerInfo {
                founded: body.founded,
                mode,
                open: body.open.unwrap_or(false),
            })
        })
        .await
    }

    async fn open_workspace(&self, workspace: &NewWorkspace) -> Result<(), GatewayError> {
        let body = write(&WorkspaceBody {
            username: &workspace.username,
            organization_name: &workspace.organization_name,
        })?;
        send("POST", "/workspace", Some(body)).await.map(|_| ())
    }

    async fn plugin_catalogue(&self) -> Result<Vec<PluginInfo>, GatewayError> {
        fetch("GET", "/plugins", None, |text| {
            let body: CatalogueBody = read(&text)?;
            Ok(body
                .plugins
                .into_iter()
                .map(|plugin| PluginInfo {
                    id: plugin.id,
                    ready: plugin.ready,
                    for_teams: plugin.for_teams,
                    suggested_to_teams: plugin.suggested_to_teams,
                    needs: plugin.needs,
                    apart: plugin.apart,
                })
                .collect())
        })
        .await
    }

    async fn organization_plugins(
        &self,
        organization: &OrganizationId,
    ) -> Result<OrganizationPlugins, GatewayError> {
        let path = organization_path(organization, "/plugins");
        fetch("GET", &path, None, |text| {
            let body: OrganizationPluginsBody = read(&text)?;
            Ok(OrganizationPlugins {
                choice: plugin_choice(body.choice),
                kept: body.kept,
                missing: body.missing,
            })
        })
        .await
    }

    async fn erase_plugin_data(
        &self,
        organization: &OrganizationId,
        plugin: &str,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/plugins/{plugin}/data"));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn choose_plugins(
        &self,
        organization: &OrganizationId,
        choice: &PluginChoice,
    ) -> Result<SavedPlugins, GatewayError> {
        let path = organization_path(organization, "/plugins");
        let body = write(&PluginChoiceBody {
            r#use: choice.workspace_use.map(|workspace_use| {
                match workspace_use {
                    WorkspaceUse::Personal => "personal",
                    WorkspaceUse::Team => "team",
                }
                .to_owned()
            }),
            chosen: choice.chosen.clone(),
            revision: choice.revision,
        })?;
        fetch("PUT", &path, Some(body), |text| {
            let body: SavedPluginsBody = read(&text)?;
            Ok(SavedPlugins {
                choice: plugin_choice(body.choice),
                missing: body.missing,
            })
        })
        .await
    }

    async fn download_plugin(
        &self,
        organization: &OrganizationId,
        plugin: &str,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/plugins/{plugin}/download"));
        send("POST", &path, None).await.map(|_| ())
    }

    async fn notifications(
        &self,
        organization: &OrganizationId,
    ) -> Result<Option<Vec<Notification>>, GatewayError> {
        let path = organization_path(organization, "/notifications");
        fetch("GET", &path, None, |text| {
            let body: BellBody = read(&text)?;
            let told = body.notifications.into_iter();
            Ok(body
                .on
                .then(|| told.filter_map(NotificationBody::notification).collect()))
        })
        .await
    }

    async fn unread_notifications(&self) -> Result<Vec<(OrganizationId, usize)>, GatewayError> {
        fetch("GET", "/account/notifications", None, |text| {
            let body: UnreadBody = read(&text)?;
            let counts = body.organizations.into_iter();
            Ok(counts
                .map(|one| (OrganizationId(one.id), one.unread))
                .collect())
        })
        .await
    }

    async fn mark_notifications_read(
        &self,
        organization: &OrganizationId,
        notifications: &[String],
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, "/notifications/read");
        let body = write(&ReadBody { ids: notifications })?;
        fetch("POST", &path, Some(body), |_| Ok(())).await
    }

    async fn found_organization(&self, organization: &NewOrganization) -> Result<(), GatewayError> {
        let body = write(&FoundBody {
            username: &organization.username,
            email: &organization.email,
            password: &organization.password,
            organization_name: &organization.organization_name,
        })?;
        send("POST", "/organizations", Some(body)).await.map(|_| ())
    }

    async fn join_organization(&self, code: &str) -> Result<NamedOrganization, GatewayError> {
        let body = write(&JoinOrganizationBody { team_code: code })?;
        let answer = |text: String| named(&text);
        fetch("POST", "/organizations/join", Some(body), answer).await
    }

    async fn found_another(&self, name: &str) -> Result<NamedOrganization, GatewayError> {
        let body = write(&FoundAnotherBody {
            organization_name: name,
        })?;
        let answer = |text: String| named(&text);
        fetch("POST", "/account/organizations", Some(body), answer).await
    }

    async fn register(&self, account: &NewAccount) -> Result<(), GatewayError> {
        let body = write(&RegisterBody {
            team_code: &account.team_code,
            username: &account.username,
            email: &account.email,
            password: &account.password,
        })?;
        send("POST", "/accounts", Some(body)).await.map(|_| ())
    }

    async fn complete_password_reset(
        &self,
        code: &str,
        password: &str,
    ) -> Result<(), GatewayError> {
        let body = write(&ResetBody {
            code,
            new_password: password,
        })?;
        send("POST", "/password-resets", Some(body))
            .await
            .map(|_| ())
    }

    async fn log_in(
        &self,
        username: &str,
        password: &str,
        device: Option<&str>,
    ) -> Result<(), GatewayError> {
        let body = write(&LogInBody {
            username,
            password,
            device,
        })?;
        send("POST", "/sessions", Some(body)).await.map(|_| ())
    }

    async fn reactivate_account(
        &self,
        username: &str,
        password: &str,
        device: Option<&str>,
    ) -> Result<(), GatewayError> {
        let body = write(&LogInBody {
            username,
            password,
            device,
        })?;
        send("POST", "/sessions/reactivation", Some(body))
            .await
            .map(|_| ())
    }

    async fn log_out(&self) -> Result<(), GatewayError> {
        send("DELETE", "/sessions/current", None).await.map(|_| ())
    }

    async fn me(&self) -> Result<Me, GatewayError> {
        fetch("GET", "/me", None, |text| {
            let body: MeBody = read(&text)?;
            Ok(Me {
                account_id: AccountId(body.account_id),
                username: body.username,
                email: body.email,
                organizations: body
                    .organizations
                    .into_iter()
                    .map(|organization| {
                        Ok(MyOrganization {
                            role: organization_role(&organization.role)?,
                            id: OrganizationId(organization.id),
                            name: organization.name,
                            expelled: organization.expelled,
                        })
                    })
                    .collect::<Result<_, GatewayError>>()?,
                may_found_organizations: body.may_found_organizations,
            })
        })
        .await
    }

    async fn list_sessions(&self) -> Result<Vec<SessionInfo>, GatewayError> {
        fetch("GET", "/sessions", None, |text| {
            let body: SessionsBody = read(&text)?;
            body.sessions
                .into_iter()
                .map(|session| {
                    Ok(SessionInfo {
                        status: session_status(&session.status)?,
                        id: SessionId(session.id),
                        device: session.device,
                        started_at: session.started_at,
                        expires_at: session.expires_at,
                        current: session.current,
                    })
                })
                .collect()
        })
        .await
    }

    async fn close_session(&self, session: &SessionId) -> Result<(), GatewayError> {
        let path = format!("/sessions/{}", session.0);
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn email_settings(
        &self,
        organization: &OrganizationId,
    ) -> Result<EmailSettings, GatewayError> {
        let path = organization_path(organization, "/email");
        fetch("GET", &path, None, |text| {
            let body: EmailBody = read(&text)?;
            Ok(EmailSettings {
                on: body.on,
                can_send: body.can_send,
                address: body.address,
                wanted: body.wanted,
                language: match body.language.as_str() {
                    "es" => Language::Spanish,
                    "en" => Language::English,
                    _ => return Err(unreadable()),
                },
            })
        })
        .await
    }

    async fn choose_emails(
        &self,
        organization: &OrganizationId,
        wanted: bool,
        language: Language,
    ) -> Result<(), GatewayError> {
        let body = write(&ChooseEmailsBody {
            wanted,
            language: language.tag(),
        })?;
        let path = organization_path(organization, "/email");
        send("PUT", &path, Some(body)).await.map(|_| ())
    }

    async fn access_tokens(
        &self,
        organization: &OrganizationId,
    ) -> Result<AccessTokens, GatewayError> {
        let path = organization_path(organization, "/access-tokens");
        fetch("GET", &path, None, |text| {
            let body: AccessTokensBody = read(&text)?;
            Ok(AccessTokens {
                on: body.on,
                address: assistant_address(),
                tokens: body
                    .tokens
                    .into_iter()
                    .map(access_token)
                    .collect::<Result<_, _>>()?,
            })
        })
        .await
    }

    async fn create_access_token(
        &self,
        organization: &OrganizationId,
        name: &str,
        access: AccessLevel,
    ) -> Result<NewAccessToken, GatewayError> {
        let body = write(&CreateAccessTokenBody {
            name,
            access: match access {
                AccessLevel::Read => "read",
                AccessLevel::Write => "write",
            },
        })?;
        let path = organization_path(organization, "/access-tokens");
        fetch("POST", &path, Some(body), |text| {
            let body: NewAccessTokenBody = read(&text)?;
            Ok(NewAccessToken {
                token: body.token,
                info: access_token(body.info)?,
            })
        })
        .await
    }

    async fn revoke_access_token(
        &self,
        organization: &OrganizationId,
        token: &str,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/access-tokens/{token}"));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn change_password(&self, current: &str, new: &str) -> Result<(), GatewayError> {
        let body = write(&ChangePasswordBody {
            current_password: current,
            new_password: new,
        })?;
        send("PUT", "/account/password", Some(body))
            .await
            .map(|_| ())
    }

    async fn deactivate_account(&self, password: &str) -> Result<(), GatewayError> {
        let body = write(&DeactivateAccountBody { password })?;
        send("POST", "/account/deactivation", Some(body))
            .await
            .map(|_| ())
    }

    async fn list_members(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationMember>, GatewayError> {
        let path = organization_path(organization, "/members");
        fetch("GET", &path, None, |text| {
            let body: MembersBody = read(&text)?;
            body.members
                .into_iter()
                .map(|member| {
                    Ok(OrganizationMember {
                        role: organization_role(&member.role)?,
                        account_id: AccountId(member.account_id),
                        username: member.username,
                        active: member.active,
                        expelled: member.expelled,
                        left: member.left,
                        email: member.email,
                    })
                })
                .collect()
        })
        .await
    }

    async fn team_code(&self, organization: &OrganizationId) -> Result<String, GatewayError> {
        let path = organization_path(organization, "/team-code");
        fetch("GET", &path, None, |text| {
            let body: TeamCodeBody = read(&text)?;
            Ok(body.team_code)
        })
        .await
    }

    async fn rename_organization(
        &self,
        organization: &OrganizationId,
        name: &str,
        seen: &str,
    ) -> Result<NamedOrganization, GatewayError> {
        let path = organization_path(organization, "/name");
        let body = write(&RenameOrganizationBody {
            name,
            current_name: seen,
        })?;
        fetch("PUT", &path, Some(body), |text| named(&text)).await
    }

    async fn leave_organization(&self, organization: &OrganizationId) -> Result<(), GatewayError> {
        let path = organization_path(organization, "/departure");
        send("POST", &path, None).await.map(|_| ())
    }

    async fn regenerate_team_code(
        &self,
        organization: &OrganizationId,
    ) -> Result<String, GatewayError> {
        let path = organization_path(organization, "/team-code");
        fetch("POST", &path, None, |text| {
            let body: TeamCodeBody = read(&text)?;
            Ok(body.team_code)
        })
        .await
    }

    async fn issue_reset_code(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<IssuedResetCode, GatewayError> {
        let path = organization_path(organization, &format!("/members/{username}/password-reset"));
        fetch("POST", &path, None, |text| {
            let body: IssuedBody = read(&text)?;
            Ok(IssuedResetCode {
                code: body.code,
                expires_at: body.expires_at,
            })
        })
        .await
    }

    async fn expel(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/members/{username}/expulsion"));
        send("POST", &path, None).await.map(|_| ())
    }

    async fn readmit(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/members/{username}/expulsion"));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn change_organization_role(
        &self,
        organization: &OrganizationId,
        username: &str,
        role: OrganizationRole,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/members/{username}/role"));
        let body = write(&RoleBody {
            role: organization_role_name(role),
        })?;
        send("PUT", &path, Some(body)).await.map(|_| ())
    }

    async fn organization_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<OrganizationProject>, GatewayError> {
        let path = organization_path(organization, "/administration/projects");
        fetch("GET", &path, None, |text| {
            let body: OrganizationProjectsBody = read(&text)?;
            body.projects
                .into_iter()
                .map(|project| {
                    Ok(OrganizationProject {
                        role: project.role.as_deref().map(role).transpose()?,
                        id: ProjectId(project.project_id),
                        key: project.key,
                        name: project.name,
                        members: project.members,
                        admins: project.admins.into_iter().map(AccountId).collect(),
                    })
                })
                .collect()
        })
        .await
    }

    async fn administer_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError> {
        let path = organization_path(
            organization,
            &format!("/administration/projects/{}", project.0),
        );
        send("POST", &path, None).await.map(|_| ())
    }

    async fn ownership_transfer(
        &self,
        organization: &OrganizationId,
    ) -> Result<Option<OwnershipTransfer>, GatewayError> {
        let path = organization_path(organization, "/ownership-transfer");
        fetch("GET", &path, None, |text| {
            let body: OwnershipBody = read(&text)?;
            Ok(body.transfer.map(|transfer| OwnershipTransfer {
                id: OwnershipTransferId(transfer.id),
                offered_by: transfer.offered_by,
                recipient: transfer.recipient,
                expires_at: transfer.expires_at,
            }))
        })
        .await
    }

    async fn offer_ownership(
        &self,
        organization: &OrganizationId,
        username: &str,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, "/ownership-transfer");
        let body = write(&OfferBody { username })?;
        send("POST", &path, Some(body)).await.map(|_| ())
    }

    async fn cancel_ownership_transfer(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError> {
        let path = organization_path(organization, &format!("/ownership-transfer/{}", transfer.0));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn accept_ownership(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError> {
        let path = organization_path(
            organization,
            &format!("/ownership-transfer/{}/acceptance", transfer.0),
        );
        send("POST", &path, None).await.map(|_| ())
    }

    async fn reject_ownership(
        &self,
        organization: &OrganizationId,
        transfer: &OwnershipTransferId,
    ) -> Result<(), GatewayError> {
        let path = organization_path(
            organization,
            &format!("/ownership-transfer/{}/rejection", transfer.0),
        );
        send("POST", &path, None).await.map(|_| ())
    }

    async fn list_projects(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<ProjectSummary>, GatewayError> {
        let path = format!("/organizations/{}/projects", organization.0);
        fetch("GET", &path, None, |text| {
            let body: ProjectsBody = read(&text)?;
            body.projects
                .into_iter()
                .map(ProjectBody::summary)
                .collect()
        })
        .await
    }

    async fn open_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<OpenedProject, GatewayError> {
        let path = format!("/organizations/{}/projects/{}", organization.0, project.0);
        fetch("GET", &path, None, |text| {
            let body: ProjectBody = read(&text)?;
            body.opened()
        })
        .await
    }

    async fn edit_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        edit: &ProjectEdit,
    ) -> Result<OpenedProject, GatewayError> {
        let path = project_path(organization, project, "");
        let body = write(&EditProjectBody {
            name: &edit.name,
            key: &edit.key,
            description: &edit.description,
            revision: edit.revision,
        })?;
        fetch("PUT", &path, Some(body), |text| {
            read::<ProjectBody>(&text)?.opened()
        })
        .await
    }

    async fn change_project_rules(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        rules: ProjectRules,
        revision: u32,
    ) -> Result<OpenedProject, GatewayError> {
        let path = project_path(organization, project, "/rules");
        let body = write(&ChangeRulesBody {
            parallel_sprints: rules.parallel_sprints,
            delete_with_subtasks: rules.delete_with_subtasks,
            release_with_open_issues: rules.release_with_open_issues,
            revision,
        })?;
        fetch("PUT", &path, Some(body), |text| {
            read::<ProjectBody>(&text)?.opened()
        })
        .await
    }

    async fn delete_project(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<(), GatewayError> {
        let path = project_path(organization, project, "");
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn create_project(
        &self,
        organization: &OrganizationId,
        project: &NewProject,
    ) -> Result<ProjectId, GatewayError> {
        let path = format!("/organizations/{}/projects", organization.0);
        let body = write(&CreateBody {
            name: &project.name,
            key: &project.key,
            template: template(project.template),
            language: project.language.tag(),
        })?;
        fetch("POST", &path, Some(body), |text| {
            let created: CreatedBody = read(&text)?;
            Ok(ProjectId(created.project_id))
        })
        .await
    }

    async fn join_project(
        &self,
        organization: &OrganizationId,
        code: &str,
    ) -> Result<OpenedProject, GatewayError> {
        let path = format!("/organizations/{}/projects/join", organization.0);
        let body = write(&JoinBody { code })?;
        fetch("POST", &path, Some(body), |text| {
            let joined: ProjectBody = read(&text)?;
            joined.opened()
        })
        .await
    }

    async fn list_project_members(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<ProjectMembership>, GatewayError> {
        let path = project_path(organization, project, "/members");
        fetch("GET", &path, None, |text| {
            let body: ProjectMembersBody = read(&text)?;
            body.members
                .into_iter()
                .map(|member| {
                    Ok(ProjectMembership {
                        role: role(&member.role)?,
                        account_id: AccountId(member.account_id),
                    })
                })
                .collect()
        })
        .await
    }

    async fn list_sprints(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<Sprint>, GatewayError> {
        let path = project_path(organization, project, "/sprints");
        fetch("GET", &path, None, |text| {
            let body: SprintsBody = read(&text)?;
            body.sprints.into_iter().map(SprintBody::sprint).collect()
        })
        .await
    }

    async fn create_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &NewSprint,
    ) -> Result<Sprint, GatewayError> {
        let path = project_path(organization, project, "/sprints");
        let body = write(&NewSprintBody {
            name: &sprint.name,
            goal: sprint.goal.as_deref(),
            start_date: sprint.start_date.as_deref(),
            end_date: sprint.end_date.as_deref(),
        })?;
        fetch("POST", &path, Some(body), |text| {
            read::<SprintBody>(&text)?.sprint()
        })
        .await
    }

    async fn edit_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        edit: &SprintEdit,
    ) -> Result<Sprint, GatewayError> {
        let path = format!(
            "{}/{}",
            project_path(organization, project, "/sprints"),
            sprint
        );
        let body = write(&EditSprintBody {
            revision: edit.revision,
            name: &edit.name,
            goal: edit.goal.as_deref(),
            start_date: edit.start_date.as_deref(),
            end_date: edit.end_date.as_deref(),
        })?;
        fetch("PUT", &path, Some(body), |text| {
            read::<SprintBody>(&text)?.sprint()
        })
        .await
    }

    async fn start_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        revision: u64,
    ) -> Result<Sprint, GatewayError> {
        let path = format!(
            "{}/{}/start",
            project_path(organization, project, "/sprints"),
            sprint
        );
        let body = write(&StartSprintBody { revision })?;
        fetch("POST", &path, Some(body), |text| {
            read::<SprintBody>(&text)?.sprint()
        })
        .await
    }

    async fn close_sprint(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: &str,
        revision: u64,
        move_to: Option<&str>,
    ) -> Result<Sprint, GatewayError> {
        let path = format!(
            "{}/{}/close",
            project_path(organization, project, "/sprints"),
            sprint
        );
        let body = write(&CloseSprintBody { revision, move_to })?;
        fetch("POST", &path, Some(body), |text| {
            read::<SprintBody>(&text)?.sprint()
        })
        .await
    }

    async fn list_versions(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<Version>, GatewayError> {
        let path = project_path(organization, project, "/versions");
        fetch("GET", &path, None, |text| {
            let body: VersionsBody = read(&text)?;
            body.versions
                .into_iter()
                .map(VersionBody::version)
                .collect()
        })
        .await
    }

    async fn create_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        draft: &VersionDraft,
    ) -> Result<Version, GatewayError> {
        let path = project_path(organization, project, "/versions");
        let body = serde_json::json!({
            "name": draft.name,
            "description": draft.description,
            "release_date": draft.release_date,
        });
        fetch("POST", &path, Some(body.to_string()), |text| {
            read::<VersionBody>(&text)?.version()
        })
        .await
    }

    async fn edit_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        version: &str,
        revision: u64,
        draft: &VersionDraft,
    ) -> Result<Version, GatewayError> {
        let path = project_path(organization, project, &format!("/versions/{version}"));
        let body = serde_json::json!({
            "revision": revision,
            "name": draft.name,
            "description": draft.description,
            "release_date": draft.release_date,
        });
        fetch("PUT", &path, Some(body.to_string()), |text| {
            read::<VersionBody>(&text)?.version()
        })
        .await
    }

    async fn release_version(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        version: &str,
        revision: u64,
        move_to: Option<&str>,
    ) -> Result<Version, GatewayError> {
        let path = project_path(
            organization,
            project,
            &format!("/versions/{version}/release"),
        );
        let body = serde_json::json!({ "revision": revision, "move_to": move_to });
        fetch("POST", &path, Some(body.to_string()), |text| {
            read::<VersionBody>(&text)?.version()
        })
        .await
    }

    async fn add_project_member(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        member: &ProjectMembership,
    ) -> Result<(), GatewayError> {
        let path = project_path(organization, project, "/members");
        let body = write(&AddMemberBody {
            account_id: &member.account_id.0,
            role: role_name(member.role),
        })?;
        send("POST", &path, Some(body)).await.map(|_| ())
    }

    async fn change_project_role(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        member: &ProjectMembership,
    ) -> Result<(), GatewayError> {
        let path = project_path(
            organization,
            project,
            &format!("/members/{}", member.account_id.0),
        );
        let body = write(&RoleBody {
            role: role_name(member.role),
        })?;
        send("PUT", &path, Some(body)).await.map(|_| ())
    }

    async fn remove_project_member(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        account: &AccountId,
    ) -> Result<(), GatewayError> {
        let path = project_path(organization, project, &format!("/members/{}", account.0));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn project_code(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError> {
        let path = project_path(organization, project, "/code");
        fetch("GET", &path, None, |text| {
            let body: CodeBody = read(&text)?;
            Ok(body.code)
        })
        .await
    }

    async fn regenerate_project_code(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<String, GatewayError> {
        let path = project_path(organization, project, "/code");
        fetch("POST", &path, None, |text| {
            let body: CodeBody = read(&text)?;
            Ok(body.code)
        })
        .await
    }

    async fn workflow(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Workflow, GatewayError> {
        let path = project_path(organization, project, "/workflow");
        fetch("GET", &path, None, |text| {
            read::<WorkflowBody>(&text)?.workflow()
        })
        .await
    }

    async fn change_workflow(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        change: &WorkflowChange,
    ) -> Result<Workflow, GatewayError> {
        let base = project_path(organization, project, "/workflow");
        let (method, path, body) = match change {
            WorkflowChange::Add {
                name,
                group: chosen,
            } => (
                "POST",
                format!("{base}/statuses"),
                Some(serde_json::json!({ "name": name, "category": group(*chosen) })),
            ),
            WorkflowChange::Rename { status, name } => (
                "PUT",
                format!("{base}/statuses/{}/name", status.0),
                Some(serde_json::json!({ "name": name })),
            ),
            WorkflowChange::Regroup {
                status,
                group: chosen,
            } => (
                "PUT",
                format!("{base}/statuses/{}/category", status.0),
                Some(serde_json::json!({ "category": group(*chosen) })),
            ),
            WorkflowChange::Reorder(order) => (
                "PUT",
                format!("{base}/order"),
                Some(serde_json::json!({
                    "statuses": order.iter().map(|status| status.0.as_str()).collect::<Vec<_>>(),
                })),
            ),
            WorkflowChange::Remove(status) => {
                ("DELETE", format!("{base}/statuses/{}", status.0), None)
            }
            WorkflowChange::MakeDefaultDone(status) => (
                "PUT",
                format!("{base}/default-done"),
                Some(serde_json::json!({ "status_id": status.0 })),
            ),
            WorkflowChange::ConfigureColumns { from, columns } => (
                "PUT",
                format!("{base}/columns"),
                Some(columns_body(from, columns)),
            ),
            WorkflowChange::SetMode(mode) => {
                ("PUT", format!("{base}/mode"), Some(mode_body(*mode)))
            }
        };
        let body = body.map(|body| body.to_string());
        fetch(method, &path, body, |text| {
            read::<WorkflowBody>(&text)?.workflow()
        })
        .await
    }

    async fn search(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        query: &str,
        language: Language,
    ) -> Result<SearchResult, GatewayError> {
        let path = search_path(organization, project, query, language);
        fetch("GET", &path, None, |text| {
            Ok(read::<SearchBody>(&text)?.result())
        })
        .await
    }

    async fn filters(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        language: Language,
    ) -> Result<Vec<SavedFilter>, GatewayError> {
        let path = project_path(
            organization,
            project,
            &format!("/filters?language={}", language.tag()),
        );
        fetch("GET", &path, None, |text| {
            let body: FiltersBody = read(&text)?;
            body.filters.into_iter().map(FilterBody::filter).collect()
        })
        .await
    }

    async fn save_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        draft: &FilterDraft,
        language: Language,
    ) -> Result<SavedFilter, GatewayError> {
        let path = project_path(
            organization,
            project,
            &format!("/filters?language={}", language.tag()),
        );
        fetch("POST", &path, Some(filter_body(draft, None)), |text| {
            read::<FilterBody>(&text)?.filter()
        })
        .await
    }

    async fn edit_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        filter: &str,
        revision: u64,
        draft: &FilterDraft,
        language: Language,
    ) -> Result<SavedFilter, GatewayError> {
        let path = project_path(
            organization,
            project,
            &format!("/filters/{filter}?language={}", language.tag()),
        );
        let body = filter_body(draft, Some(revision));
        fetch("PUT", &path, Some(body), |text| {
            read::<FilterBody>(&text)?.filter()
        })
        .await
    }

    async fn delete_filter(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        filter: &str,
    ) -> Result<(), GatewayError> {
        let path = project_path(organization, project, &format!("/filters/{filter}"));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn list_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<BoardIssue>, GatewayError> {
        let path = project_path(organization, project, "/issues");
        fetch("GET", &path, None, |text| {
            read::<IssuesBody>(&text)?
                .issues
                .into_iter()
                .map(IssueBody::issue)
                .collect()
        })
        .await
    }

    async fn create_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &NewIssue,
    ) -> Result<BoardIssue, GatewayError> {
        let path = project_path(organization, project, "/issues");
        let body = serde_json::json!({
            "type": issue_type_text(issue.issue_type),
            "title": issue.title,
            "description": issue.description,
            "parent_id": issue.parent.as_ref().map(|parent| parent.0.as_str()),
        });
        fetch("POST", &path, Some(body.to_string()), |text| {
            read::<IssueBody>(&text)?.issue()
        })
        .await
    }

    async fn edit_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        edit: &IssueEdit,
    ) -> Result<BoardIssue, GatewayError> {
        let path = format!(
            "{}/{}",
            project_path(organization, project, "/issues"),
            issue.0
        );
        let mut body = serde_json::json!({
            "revision": edit.revision,
            "title": edit.title,
            "description": edit.description,
            "parent_id": edit.parent.as_ref().map(|parent| parent.0.as_str()),
            "assignee_id": edit.assignee.as_ref().map(|account| account.0.as_str()),
            "priority": edit.priority.map(priority_text),
            "points": edit.points,
            "labels": edit.labels,
            "start_date": edit.start_date,
            "due_date": edit.due_date,
            "sprint_id": edit.sprint,
            "version_id": edit.version,
        });
        // Without the field, what blocks it stays as it is (D78).
        if let Some(blockers) = &edit.blocked_by {
            body["blocked_by"] = blockers
                .iter()
                .map(|blocker| blocker.0.as_str())
                .collect::<Vec<_>>()
                .into();
        }
        fetch("PUT", &path, Some(body.to_string()), |text| {
            read::<IssueBody>(&text)?.issue()
        })
        .await
    }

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
        let path = format!(
            "{}/{}/status",
            project_path(organization, project, "/issues"),
            issue.0
        );
        let mut body = serde_json::json!({ "from": from.0, "to": to.0 });
        match placement {
            Placement::Keep => {}
            Placement::After(neighbour) => body["after"] = neighbour.0.clone().into(),
            Placement::Before(neighbour) => body["before"] = neighbour.0.clone().into(),
        }
        if let Some(status) = neighbour_status {
            body["neighbour_status"] = status.0.clone().into();
        }
        fetch("PUT", &path, Some(body.to_string()), |text| {
            read::<IssueBody>(&text)?.issue()
        })
        .await
    }

    async fn rank_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        placement: &Placement,
        neighbour_sprint: Option<Option<&str>>,
    ) -> Result<BoardIssue, GatewayError> {
        let path = format!(
            "{}/{}/rank",
            project_path(organization, project, "/issues"),
            issue.0
        );
        let body = rank_body(placement, neighbour_sprint);
        fetch("PUT", &path, Some(body.to_string()), |text| {
            read::<IssueBody>(&text)?.issue()
        })
        .await
    }

    async fn delete_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        subtasks: usize,
    ) -> Result<(), GatewayError> {
        let path = format!(
            "{}/{}?subtasks={subtasks}",
            project_path(organization, project, "/issues"),
            issue.0
        );
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn change_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issues: &[IssueId],
        change: &IssuesChange,
    ) -> Result<ChangedIssues, GatewayError> {
        let path = project_path(organization, project, "/issues/changes");
        fetch("POST", &path, Some(changes_body(issues, change)), |text| {
            read::<ChangedBody>(&text)?.changed()
        })
        .await
    }

    async fn export_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        query: &str,
        language: Language,
        separator: Separator,
    ) -> Result<FileContent, GatewayError> {
        download(&export_path(
            organization,
            project,
            query,
            language,
            separator,
        ))
        .await
    }

    async fn preview_import(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        content: &FileContent,
        create_statuses: bool,
    ) -> Result<ImportPreview, GatewayError> {
        let path = import_path(organization, project, false, create_statuses);
        post_csv(&path, content, |text| {
            read::<PreviewBody>(&text).map(PreviewBody::preview)
        })
        .await
    }

    async fn import_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        content: &FileContent,
        create_statuses: bool,
    ) -> Result<ImportReport, GatewayError> {
        let path = import_path(organization, project, true, create_statuses);
        post_csv(&path, content, |text| {
            read::<ReportBody>(&text).map(ReportBody::report)
        })
        .await
    }

    async fn delete_issues(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issues: &[IssueId],
    ) -> Result<DeletedIssues, GatewayError> {
        let path = project_path(organization, project, "/issues/deletions");
        let body = serde_json::json!({ "issue_ids": identifiers(issues) }).to_string();
        fetch("POST", &path, Some(body), |text| {
            Ok(read::<DeletedBody>(&text)?.deleted())
        })
        .await
    }

    async fn list_comments(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueComment>, GatewayError> {
        let path = format!(
            "{}/{}/comments",
            project_path(organization, project, "/issues"),
            issue.0
        );
        fetch("GET", &path, None, |text| {
            read::<CommentsBody>(&text)?
                .comments
                .into_iter()
                .map(CommentBody::comment)
                .collect()
        })
        .await
    }

    async fn add_comment(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        body: &str,
    ) -> Result<IssueComment, GatewayError> {
        let path = format!(
            "{}/{}/comments",
            project_path(organization, project, "/issues"),
            issue.0
        );
        let body = serde_json::json!({ "body": body });
        fetch("POST", &path, Some(body.to_string()), |text| {
            read::<CommentBody>(&text)?.comment()
        })
        .await
    }

    async fn list_attachments(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueAttachment>, GatewayError> {
        let path = attachments_path(organization, project, issue);
        fetch("GET", &path, None, |text| {
            let body: AttachmentsBody = read(&text)?;
            let attachments = body.attachments.into_iter();
            Ok(attachments.map(AttachmentBody::attachment).collect())
        })
        .await
    }

    async fn attach_file(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        name: &str,
        content: &FileContent,
    ) -> Result<IssueAttachment, GatewayError> {
        let path = attachments_path(organization, project, issue);
        // As the browser writes it in an address: `&`, `#` and `+` too.
        let name = String::from(js_sys::encode_uri_component(name));
        let body = js_sys::Uint8Array::from(content.bytes());
        let (text, request_id) = send_body(
            "POST",
            &format!("{path}?name={name}"),
            Some(("application/octet-stream", body.into())),
        )
        .await?;
        decode_answer(text, request_id, |text| {
            read::<AttachmentBody>(&text).map(AttachmentBody::attachment)
        })
    }

    async fn remove_attachment(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        attachment: &str,
    ) -> Result<(), GatewayError> {
        let path = attachments_path(organization, project, issue);
        send("DELETE", &format!("{path}/{attachment}"), None)
            .await
            .map(|_| ())
    }

    async fn project_github(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<ProjectGitHub, GatewayError> {
        let path = project_path(organization, project, "/github");
        fetch("GET", &path, None, |text| {
            let body: ProjectGitHubBody = read(&text)?;
            Ok(ProjectGitHub {
                on: body.on,
                can_connect: body.can_connect,
                repositories: body
                    .repositories
                    .into_iter()
                    .map(RepositoryBody::repository)
                    .collect::<Result<_, _>>()?,
            })
        })
        .await
    }

    async fn connect_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        name: &str,
        token: &str,
    ) -> Result<GitHubRepository, GatewayError> {
        let body = write(&ConnectRepositoryBody { name, token })?;
        let path = project_path(organization, project, "/github");
        fetch("POST", &path, Some(body), |text| {
            read::<RepositoryBody>(&text)?.repository()
        })
        .await
    }

    async fn disconnect_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        repository: &str,
    ) -> Result<(), GatewayError> {
        let path = project_path(organization, project, &format!("/github/{repository}"));
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn sync_repository(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        repository: &str,
    ) -> Result<GitHubRepository, GatewayError> {
        let path = project_path(organization, project, &format!("/github/{repository}/sync"));
        fetch("POST", &path, None, |text| {
            read::<RepositoryBody>(&text)?.repository()
        })
        .await
    }

    async fn project_plugins(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<Vec<ProjectPlugin>, GatewayError> {
        let path = project_path(organization, project, "/plugins");
        fetch("GET", &path, None, |text| {
            Ok(read::<ProjectPluginsBody>(&text)?.plugins())
        })
        .await
    }

    async fn turn_project_plugin(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        plugin: &str,
        on: bool,
    ) -> Result<Vec<ProjectPlugin>, GatewayError> {
        let path = project_path(organization, project, &format!("/plugins/{plugin}"));
        let body = serde_json::json!({ "on": on });
        fetch("PUT", &path, Some(body.to_string()), |text| {
            Ok(read::<ProjectPluginsBody>(&text)?.plugins())
        })
        .await
    }

    async fn ai(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
    ) -> Result<ProjectAi, GatewayError> {
        let path = project_path(organization, project, "/ai");
        fetch("GET", &path, None, |text| Ok(read::<AiBody>(&text)?.ai())).await
    }

    async fn connect_ai(
        &self,
        organization: &OrganizationId,
        provider: &str,
        key: Option<&str>,
        model: &str,
    ) -> Result<ProjectAi, GatewayError> {
        let body = write(&ConnectAiBody {
            provider,
            key,
            model,
        })?;
        let path = format!("/organizations/{}/ai", organization.0);
        fetch("PUT", &path, Some(body), |text| {
            Ok(read::<AiBody>(&text)?.ai())
        })
        .await
    }

    async fn disconnect_ai(&self, organization: &OrganizationId) -> Result<(), GatewayError> {
        let path = format!("/organizations/{}/ai", organization.0);
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn ask_ai(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        turns: &[AiTurn],
    ) -> Result<AiReply, GatewayError> {
        let body = write(&AskAiBody {
            turns: turns.iter().map(AiTurnBody::of).collect(),
        })?;
        let path = project_path(organization, project, "/ai");
        fetch("POST", &path, Some(body), |text| {
            read::<AiReplyBody>(&text)?.reply()
        })
        .await
    }

    async fn issue_github(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<IssueGitHub, GatewayError> {
        let path = project_path(
            organization,
            project,
            &format!("/issues/{}/github", issue.0),
        );
        fetch("GET", &path, None, |text| {
            let body: IssueGitHubBody = read(&text)?;
            Ok(IssueGitHub {
                on: body.on,
                items: body
                    .items
                    .into_iter()
                    .map(GitHubItemBody::item)
                    .collect::<Result<_, _>>()?,
            })
        })
        .await
    }

    async fn list_watchers(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<Vec<IssueWatcher>, GatewayError> {
        let path = format!(
            "{}/{}/watchers",
            project_path(organization, project, "/issues"),
            issue.0
        );
        fetch("GET", &path, None, |text| {
            read::<WatchersBody>(&text)?
                .watchers
                .into_iter()
                .map(WatcherBody::watcher)
                .collect()
        })
        .await
    }

    async fn watch_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError> {
        let path = format!(
            "{}/{}/watchers/me",
            project_path(organization, project, "/issues"),
            issue.0
        );
        send("PUT", &path, None).await.map(|_| ())
    }

    async fn unwatch_issue(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
    ) -> Result<(), GatewayError> {
        let path = format!(
            "{}/{}/watchers/me",
            project_path(organization, project, "/issues"),
            issue.0
        );
        send("DELETE", &path, None).await.map(|_| ())
    }

    async fn issue_history(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        issue: &IssueId,
        after: Option<&str>,
    ) -> Result<IssueHistoryPage, GatewayError> {
        // The cursor is an event identifier the server gave: a UUID, which
        // needs no escaping in a query.
        let cursor = after
            .map(|after| format!("?after={after}"))
            .unwrap_or_default();
        let path = format!(
            "{}/{}/history{cursor}",
            project_path(organization, project, "/issues"),
            issue.0
        );
        fetch("GET", &path, None, |text| {
            let body = read::<HistoryBody>(&text)?;
            Ok(IssueHistoryPage {
                entries: body
                    .entries
                    .into_iter()
                    .map(HistoryEntryBody::entry)
                    .collect::<Result<_, _>>()?,
                next: body.next,
            })
        })
        .await
    }

    async fn project_reports(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        sprint: Option<&str>,
    ) -> Result<Reports, GatewayError> {
        // The identifier is one of those the server gave.
        let query = sprint
            .map(|sprint| format!("?sprint={sprint}"))
            .unwrap_or_default();
        let path = project_path(organization, project, &format!("/reports{query}"));
        fetch("GET", &path, None, |text| {
            read::<ReportsBody>(&text)?.reports()
        })
        .await
    }

    async fn project_activity(
        &self,
        organization: &OrganizationId,
        project: &ProjectId,
        after: Option<&str>,
    ) -> Result<ActivityPage, GatewayError> {
        // The cursor is a UUID the server gave, as in `issue_history`.
        let cursor = after
            .map(|after| format!("?after={after}"))
            .unwrap_or_default();
        let path = project_path(organization, project, &format!("/activity{cursor}"));
        fetch("GET", &path, None, |text| {
            let body = read::<ActivityBody>(&text)?;
            Ok(ActivityPage {
                entries: body
                    .entries
                    .into_iter()
                    .map(ActivityEntryBody::entry)
                    .collect::<Result<_, _>>()?,
                next: body.next,
            })
        })
        .await
    }
}

/// The reports of a project as the API writes them (E10-1, D97).
#[derive(Deserialize)]
struct ReportsBody {
    sprints: Vec<ReportedSprintBody>,
    burndown: Option<BurndownBody>,
    velocity: Vec<VelocityBody>,
    distribution: DistributionBody,
}

#[derive(Deserialize)]
struct ReportedSprintBody {
    sprint_id: String,
    name: String,
}

#[derive(Deserialize)]
struct WorkBody {
    issues: u32,
    points: u32,
}

#[derive(Deserialize)]
struct BurndownBody {
    #[serde(flatten)]
    sprint: ReportedSprintBody,
    end_date: String,
    closed_at: Option<String>,
    steps: Vec<BurndownStepBody>,
}

#[derive(Deserialize)]
struct BurndownStepBody {
    at: String,
    #[serde(flatten)]
    left: WorkBody,
}

#[derive(Deserialize)]
struct VelocityBody {
    #[serde(flatten)]
    sprint: ReportedSprintBody,
    committed: WorkBody,
    completed: WorkBody,
}

#[derive(Deserialize)]
struct DistributionBody {
    by_status: Vec<StatusShareBody>,
    by_assignee: Vec<AssigneeShareBody>,
    by_type: Vec<TypeShareBody>,
}

#[derive(Deserialize)]
struct StatusShareBody {
    name: String,
    category: String,
    issues: u32,
}

#[derive(Deserialize)]
struct AssigneeShareBody {
    account_id: Option<String>,
    open: u32,
    done: u32,
}

#[derive(Deserialize)]
struct TypeShareBody {
    r#type: String,
    open: u32,
    done: u32,
}

impl From<ReportedSprintBody> for ReportedSprint {
    fn from(body: ReportedSprintBody) -> Self {
        Self {
            id: body.sprint_id,
            name: body.name,
        }
    }
}

impl From<WorkBody> for Work {
    fn from(body: WorkBody) -> Self {
        Self {
            issues: body.issues,
            points: body.points,
        }
    }
}

impl ReportsBody {
    fn reports(self) -> Result<Reports, GatewayError> {
        let distribution = self.distribution;
        Ok(Reports {
            sprints: self.sprints.into_iter().map(Into::into).collect(),
            burndown: self.burndown.map(|body| Burndown {
                sprint: body.sprint.into(),
                end_date: body.end_date,
                closed_at: body.closed_at,
                steps: body
                    .steps
                    .into_iter()
                    .map(|step| BurndownStep {
                        at: step.at,
                        left: step.left.into(),
                    })
                    .collect(),
            }),
            velocity: self
                .velocity
                .into_iter()
                .map(|body| SprintVelocity {
                    sprint: body.sprint.into(),
                    committed: body.committed.into(),
                    completed: body.completed.into(),
                })
                .collect(),
            by_status: distribution
                .by_status
                .into_iter()
                .map(|body| {
                    Ok(StatusShare {
                        group: status_group(&body.category)?,
                        name: body.name,
                        issues: body.issues,
                    })
                })
                .collect::<Result<_, _>>()?,
            by_assignee: distribution
                .by_assignee
                .into_iter()
                .map(|body| {
                    let progress = Progress {
                        open: body.open,
                        done: body.done,
                    };
                    (body.account_id.map(AccountId), progress)
                })
                .collect(),
            by_type: distribution
                .by_type
                .into_iter()
                .map(|body| {
                    let progress = Progress {
                        open: body.open,
                        done: body.done,
                    };
                    Ok((issue_type(&body.r#type)?, progress))
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

/// The activity of a project as the API writes it (E10-2, D96).
#[derive(Deserialize)]
struct ActivityBody {
    entries: Vec<ActivityEntryBody>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct ActivityEntryBody {
    event_id: String,
    actor_id: String,
    occurred_at: String,
    #[serde(flatten)]
    what: HappenedBody,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum HappenedBody {
    IssueCreated {
        issue_id: String,
        issue_number: u32,
        issue_type: String,
        title: String,
    },
    IssueChanged {
        issue_id: String,
        issue_number: u32,
        field: String,
        old_value: Option<String>,
        new_value: Option<String>,
    },
    IssueMoved {
        issue_id: String,
        issue_number: u32,
        from: String,
        to: String,
    },
    IssueCommented {
        issue_id: String,
        issue_number: u32,
    },
    FileAttached {
        issue_id: String,
        issue_number: u32,
        file_name: String,
    },
    FileRemoved {
        issue_id: String,
        issue_number: u32,
        file_name: String,
    },
    IssueDeleted {
        issue_number: u32,
        title: String,
    },
    SprintCreated {
        name: String,
    },
    SprintEdited {
        name: String,
    },
    SprintStarted {
        name: String,
    },
    SprintClosed {
        name: String,
    },
    VersionCreated {
        name: String,
    },
    VersionEdited {
        name: String,
    },
    VersionReleased {
        name: String,
    },
    StatusAdded {
        name: String,
    },
    StatusRenamed {
        from: String,
        to: String,
    },
    StatusRegrouped {
        name: String,
        group: String,
    },
    StatusRemoved {
        name: String,
    },
    ProjectCreated,
    ProjectEdited,
    ProjectRulesChanged,
    BoardModeChanged {
        mode: String,
    },
    MemberAdded {
        account_id: String,
        role: String,
    },
    MemberRoleChanged {
        account_id: String,
        role: String,
    },
    MemberRemoved {
        account_id: String,
    },
}

impl ActivityEntryBody {
    fn entry(self) -> Result<ActivityEntry, GatewayError> {
        let actor = AccountId(self.actor_id);
        // What happened to an issue is told as its history does (E4-7).
        let change = IssueHistoryEntry {
            id: self.event_id.clone(),
            kind: IssueHistoryKind::Commented,
            actor: actor.clone(),
            occurred_at: self.occurred_at.clone(),
            title: None,
            issue_type: None,
            field: None,
            old_value: None,
            new_value: None,
            from_status_name: None,
            to_status_name: None,
            comment_id: None,
            file_name: None,
        };
        let to_issue = |id, number, change| Happened::ToIssue {
            issue: IssueId(id),
            number,
            change: Box::new(change),
        };
        let what = match self.what {
            HappenedBody::IssueCreated {
                issue_id,
                issue_number,
                issue_type: created,
                title,
            } => {
                let change = IssueHistoryEntry {
                    kind: IssueHistoryKind::Created,
                    title: Some(title),
                    issue_type: Some(issue_type(&created)?),
                    ..change
                };
                to_issue(issue_id, issue_number, change)
            }
            HappenedBody::IssueChanged {
                issue_id,
                issue_number,
                field,
                old_value,
                new_value,
            } => {
                let change = IssueHistoryEntry {
                    kind: IssueHistoryKind::FieldChanged,
                    field: Some(field),
                    old_value,
                    new_value,
                    ..change
                };
                to_issue(issue_id, issue_number, change)
            }
            HappenedBody::IssueMoved {
                issue_id,
                issue_number,
                from,
                to,
            } => {
                let change = IssueHistoryEntry {
                    kind: IssueHistoryKind::Transitioned,
                    from_status_name: Some(from),
                    to_status_name: Some(to),
                    ..change
                };
                to_issue(issue_id, issue_number, change)
            }
            HappenedBody::IssueCommented {
                issue_id,
                issue_number,
            } => to_issue(issue_id, issue_number, change),
            HappenedBody::FileAttached {
                issue_id,
                issue_number,
                file_name,
            } => {
                let change = IssueHistoryEntry {
                    kind: IssueHistoryKind::Attached,
                    file_name: Some(file_name),
                    ..change
                };
                to_issue(issue_id, issue_number, change)
            }
            HappenedBody::FileRemoved {
                issue_id,
                issue_number,
                file_name,
            } => {
                let change = IssueHistoryEntry {
                    kind: IssueHistoryKind::Detached,
                    file_name: Some(file_name),
                    ..change
                };
                to_issue(issue_id, issue_number, change)
            }
            HappenedBody::IssueDeleted {
                issue_number,
                title,
            } => Happened::IssueDeleted {
                number: issue_number,
                title,
            },
            HappenedBody::SprintCreated { name } => Happened::SprintCreated(name),
            HappenedBody::SprintEdited { name } => Happened::SprintEdited(name),
            HappenedBody::SprintStarted { name } => Happened::SprintStarted(name),
            HappenedBody::SprintClosed { name } => Happened::SprintClosed(name),
            HappenedBody::VersionCreated { name } => Happened::VersionCreated(name),
            HappenedBody::VersionEdited { name } => Happened::VersionEdited(name),
            HappenedBody::VersionReleased { name } => Happened::VersionReleased(name),
            HappenedBody::StatusAdded { name } => Happened::StatusAdded(name),
            HappenedBody::StatusRenamed { from, to } => Happened::StatusRenamed { from, to },
            HappenedBody::StatusRegrouped { name, group } => {
                Happened::StatusRegrouped(name, status_group(&group)?)
            }
            HappenedBody::StatusRemoved { name } => Happened::StatusRemoved(name),
            HappenedBody::ProjectCreated => Happened::ProjectCreated,
            HappenedBody::ProjectEdited => Happened::ProjectEdited,
            HappenedBody::ProjectRulesChanged => Happened::ProjectRulesChanged,
            HappenedBody::BoardModeChanged { mode } => {
                Happened::BoardModeChanged(board_mode(&mode)?)
            }
            HappenedBody::MemberAdded {
                account_id,
                role: as_,
            } => Happened::MemberAdded(AccountId(account_id), role(&as_)?),
            HappenedBody::MemberRoleChanged {
                account_id,
                role: as_,
            } => Happened::MemberRoleChanged(AccountId(account_id), role(&as_)?),
            HappenedBody::MemberRemoved { account_id } => {
                Happened::MemberRemoved(AccountId(account_id))
            }
        };
        Ok(ActivityEntry {
            id: self.event_id,
            actor,
            occurred_at: self.occurred_at,
            what,
        })
    }
}

/// The comments as the API writes them (E4-4, D49).
#[derive(Deserialize)]
struct CommentsBody {
    comments: Vec<CommentBody>,
}

#[derive(Deserialize)]
struct CommentBody {
    comment_id: String,
    author_id: String,
    body: String,
}

impl CommentBody {
    fn comment(self) -> Result<IssueComment, GatewayError> {
        Ok(IssueComment {
            id: self.comment_id,
            author: AccountId(self.author_id),
            body: self.body,
        })
    }
}

/// The files as the API writes them (E4-6, D82).
#[derive(Deserialize)]
struct AttachmentsBody {
    attachments: Vec<AttachmentBody>,
}

#[derive(Deserialize)]
struct AttachmentBody {
    attachment_id: String,
    uploader_id: String,
    file_name: String,
    image: bool,
    size: u64,
}

impl AttachmentBody {
    fn attachment(self) -> IssueAttachment {
        IssueAttachment {
            id: self.attachment_id,
            uploader: AccountId(self.uploader_id),
            file_name: self.file_name,
            image: self.image,
            size: self.size,
        }
    }
}

#[derive(Deserialize)]
struct WatchersBody {
    watchers: Vec<WatcherBody>,
}

#[derive(Deserialize)]
struct WatcherBody {
    account_id: String,
    since: String,
}

impl WatcherBody {
    fn watcher(self) -> Result<IssueWatcher, GatewayError> {
        Ok(IssueWatcher {
            account: AccountId(self.account_id),
            since: self.since,
        })
    }
}

#[derive(Deserialize)]
struct HistoryBody {
    entries: Vec<HistoryEntryBody>,
    next: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum HistoryEntryBody {
    Created {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        title: String,
        issue_type: String,
        #[serde(rename = "status_id")]
        _status_id: String,
        #[serde(rename = "status_name")]
        _status_name: String,
    },
    FieldChanged {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        field: String,
        old_value: Option<String>,
        new_value: Option<String>,
    },
    Transitioned {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        #[serde(rename = "from_status_id")]
        _from_status_id: String,
        from_status_name: String,
        #[serde(rename = "to_status_id")]
        _to_status_id: String,
        to_status_name: String,
    },
    Commented {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        comment_id: String,
    },
    Attached {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        file_name: String,
    },
    Detached {
        event_id: String,
        actor_id: String,
        occurred_at: String,
        file_name: String,
    },
}

impl HistoryEntryBody {
    fn entry(self) -> Result<IssueHistoryEntry, GatewayError> {
        let (
            id,
            actor,
            occurred_at,
            kind,
            title,
            issue_type,
            field,
            old_value,
            new_value,
            from_status_name,
            to_status_name,
            comment_id,
            file_name,
        ) = match self {
            Self::Created {
                event_id,
                actor_id,
                occurred_at,
                title,
                issue_type,
                _status_id: _,
                _status_name: _,
            } => (
                event_id,
                actor_id,
                occurred_at,
                IssueHistoryKind::Created,
                Some(title),
                Some(issue_type),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ),
            Self::FieldChanged {
                event_id,
                actor_id,
                occurred_at,
                field,
                old_value,
                new_value,
            } => (
                event_id,
                actor_id,
                occurred_at,
                IssueHistoryKind::FieldChanged,
                None,
                None,
                Some(field),
                old_value,
                new_value,
                None,
                None,
                None,
                None,
            ),
            Self::Transitioned {
                event_id,
                actor_id,
                occurred_at,
                _from_status_id: _,
                from_status_name,
                _to_status_id: _,
                to_status_name,
            } => (
                event_id,
                actor_id,
                occurred_at,
                IssueHistoryKind::Transitioned,
                None,
                None,
                None,
                None,
                None,
                Some(from_status_name),
                Some(to_status_name),
                None,
                None,
            ),
            Self::Commented {
                event_id,
                actor_id,
                occurred_at,
                comment_id,
            } => (
                event_id,
                actor_id,
                occurred_at,
                IssueHistoryKind::Commented,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(comment_id),
                None,
            ),
            Self::Attached {
                event_id,
                actor_id,
                occurred_at,
                file_name,
            } => (
                event_id,
                actor_id,
                occurred_at,
                IssueHistoryKind::Attached,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(file_name),
            ),
            Self::Detached {
                event_id,
                actor_id,
                occurred_at,
                file_name,
            } => (
                event_id,
                actor_id,
                occurred_at,
                IssueHistoryKind::Detached,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(file_name),
            ),
        };
        let issue_type = issue_type.map(|name| self::issue_type(&name)).transpose()?;
        Ok(IssueHistoryEntry {
            id,
            kind,
            actor: AccountId(actor),
            occurred_at,
            title,
            issue_type,
            field,
            old_value,
            new_value,
            from_status_name,
            to_status_name,
            comment_id,
            file_name,
        })
    }
}

/// The issues as the API writes them (D43).
#[derive(Deserialize)]
struct IssuesBody {
    issues: Vec<IssueBody>,
}

#[derive(Deserialize)]
struct IssueBody {
    issue_id: String,
    key: String,
    number: u32,
    #[serde(rename = "type")]
    issue_type: String,
    title: String,
    #[serde(default)]
    description: Option<String>,
    status_id: String,
    parent_id: Option<String>,
    assignee_id: Option<String>,
    priority: Option<String>,
    points: Option<u32>,
    #[serde(default)]
    labels: Vec<String>,
    start_date: Option<String>,
    due_date: Option<String>,
    /// E6-2, D55: absent from an older server is no sprint.
    #[serde(default)]
    sprint_id: Option<String>,
    /// E7-1, D84: absent from an older server is no version.
    #[serde(default)]
    version_id: Option<String>,
    /// E4-9, D78: absent from an older server is none.
    #[serde(default)]
    blocked_by: Vec<String>,
    /// E8-3: absent from an older server.
    #[serde(default)]
    reporter_id: Option<String>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    updated_at: Option<String>,
    revision: u64,
    rank: String,
}

impl IssueBody {
    fn issue(self) -> Result<BoardIssue, GatewayError> {
        let issue_type = issue_type(&self.issue_type)?;
        let priority = self
            .priority
            .as_deref()
            .map(|word| Priority::parse(word).ok_or_else(unreadable))
            .transpose()?;
        // Sorted, so that the form tells whether they changed.
        let mut blocked_by: Vec<IssueId> = self.blocked_by.into_iter().map(IssueId).collect();
        blocked_by.sort_unstable();
        Ok(BoardIssue {
            id: IssueId(self.issue_id),
            key: self.key,
            number: self.number,
            issue_type,
            title: self.title,
            description: self.description,
            status: StatusId(self.status_id),
            parent: self.parent_id.map(IssueId),
            assignee: self.assignee_id.map(AccountId),
            priority,
            points: self.points,
            labels: self.labels,
            start_date: self.start_date,
            due_date: self.due_date,
            sprint: self.sprint_id,
            version: self.version_id,
            blocked_by,
            reporter: self.reporter_id.map(AccountId),
            created_at: self.created_at,
            updated_at: self.updated_at,
            revision: self.revision,
            rank: self.rank,
        })
    }
}

fn priority_text(priority: Priority) -> &'static str {
    priority.as_str()
}

#[derive(Deserialize)]
struct SearchBody {
    issue_ids: Vec<String>,
    query: String,
}

impl SearchBody {
    fn result(self) -> SearchResult {
        SearchResult {
            issue_ids: self.issue_ids.into_iter().map(IssueId).collect(),
            query: self.query,
        }
    }
}

#[derive(Deserialize)]
struct FiltersBody {
    filters: Vec<FilterBody>,
}

#[derive(Deserialize)]
struct FilterBody {
    filter_id: String,
    name: String,
    query: String,
    columns: Vec<String>,
    shared: bool,
    owner_id: String,
    revision: u64,
}

impl FilterBody {
    fn filter(self) -> Result<SavedFilter, GatewayError> {
        Ok(SavedFilter {
            id: self.filter_id,
            name: self.name,
            query: self.query,
            columns: self
                .columns
                .iter()
                .map(|column| Column::parse(column).ok_or_else(unreadable))
                .collect::<Result<_, _>>()?,
            shared: self.shared,
            owner: AccountId(self.owner_id),
            revision: self.revision,
        })
    }
}

/// The body that saves a filter; with `revision`, over that one.
fn filter_body(draft: &FilterDraft, revision: Option<u64>) -> String {
    let columns: Vec<&str> = draft.columns.iter().map(|column| column.as_str()).collect();
    let mut body = serde_json::json!({
        "name": draft.name,
        "query": draft.query,
        "columns": columns,
        "shared": draft.shared,
    });
    if let Some(revision) = revision {
        body["revision"] = revision.into();
    }
    body.to_string()
}

fn identifiers(issues: &[IssueId]) -> Vec<&str> {
    issues.iter().map(|issue| issue.0.as_str()).collect()
}

/// The body of a change of many issues (E8-4): what is not chosen is left
/// out, and `null` empties a field.
fn changes_body(issues: &[IssueId], change: &IssuesChange) -> String {
    let mut fields = serde_json::Map::new();
    if let Some(status) = &change.status {
        fields.insert("status_id".to_owned(), status.0.as_str().into());
    }
    if let Some(assignee) = &change.assignee {
        let assignee = assignee.as_ref().map(|account| account.0.as_str());
        fields.insert("assignee_id".to_owned(), assignee.into());
    }
    if let Some(priority) = change.priority {
        fields.insert("priority".to_owned(), priority.map(priority_text).into());
    }
    if let Some(sprint) = &change.sprint {
        fields.insert("sprint_id".to_owned(), sprint.as_deref().into());
    }
    if let Some(version) = &change.version {
        fields.insert("version_id".to_owned(), version.as_deref().into());
    }
    if !change.add_labels.is_empty() {
        fields.insert("add_labels".to_owned(), change.add_labels.clone().into());
    }
    if !change.remove_labels.is_empty() {
        let removed = change.remove_labels.clone();
        fields.insert("remove_labels".to_owned(), removed.into());
    }
    serde_json::json!({ "issue_ids": identifiers(issues), "change": fields }).to_string()
}

#[derive(Deserialize)]
struct RefusedBody {
    issue_id: String,
    code: String,
}

fn refused(failed: Vec<RefusedBody>) -> Vec<RefusedIssue> {
    failed
        .into_iter()
        .map(|refused| RefusedIssue {
            issue: IssueId(refused.issue_id),
            code: refused.code,
        })
        .collect()
}

#[derive(Deserialize)]
struct ChangedBody {
    issues: Vec<IssueBody>,
    failed: Vec<RefusedBody>,
}

impl ChangedBody {
    fn changed(self) -> Result<ChangedIssues, GatewayError> {
        Ok(ChangedIssues {
            issues: self
                .issues
                .into_iter()
                .map(IssueBody::issue)
                .collect::<Result<_, _>>()?,
            failed: refused(self.failed),
        })
    }
}

#[derive(Deserialize)]
struct DeletedBody {
    deleted: Vec<String>,
    failed: Vec<RefusedBody>,
}

impl DeletedBody {
    fn deleted(self) -> DeletedIssues {
        DeletedIssues {
            deleted: self.deleted.into_iter().map(IssueId).collect(),
            failed: refused(self.failed),
        }
    }
}

/// A text written in the query of an address: every byte that is not
/// unreserved (RFC 3986) is percent-encoded.
fn percent_encoded(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn search_path(
    organization: &OrganizationId,
    project: &ProjectId,
    query: &str,
    language: Language,
) -> String {
    project_path(
        organization,
        project,
        &format!(
            "/search?q={}&language={}",
            percent_encoded(query),
            language.tag()
        ),
    )
}

/// The address of the file of a query (E8-5), also for the desktop, which
/// asks for it again to save it.
pub(crate) fn export_url(
    organization: &OrganizationId,
    project: &ProjectId,
    query: &str,
    language: Language,
    separator: Separator,
) -> String {
    let path = export_path(organization, project, query, language, separator);
    api_url(API_ORIGIN, &path)
}

fn export_path(
    organization: &OrganizationId,
    project: &ProjectId,
    query: &str,
    language: Language,
    separator: Separator,
) -> String {
    project_path(
        organization,
        project,
        &format!(
            "/export?q={}&language={}&separator={}",
            percent_encoded(query),
            language.tag(),
            separator.as_str()
        ),
    )
}

fn import_path(
    organization: &OrganizationId,
    project: &ProjectId,
    apply: bool,
    create_statuses: bool,
) -> String {
    project_path(
        organization,
        project,
        &format!("/import?apply={apply}&create_statuses={create_statuses}"),
    )
}

/// Sends the file as it is and reads the answer with `decode`.
async fn post_csv<T>(
    path: &str,
    content: &FileContent,
    decode: impl FnOnce(String) -> Result<T, GatewayError>,
) -> Result<T, GatewayError> {
    let body = js_sys::Uint8Array::from(content.bytes());
    let (text, request_id) = send_body("POST", path, Some(("text/csv", body.into()))).await?;
    decode_answer(text, request_id, decode)
}

#[derive(Deserialize)]
struct PreviewBody {
    rows: u32,
    ready: u32,
    missing_statuses: Vec<String>,
    can_create_statuses: bool,
    unknown_people: Vec<String>,
    unknown_sprints: Vec<String>,
    unknown_versions: Vec<String>,
    ignored_columns: Vec<String>,
    problems: Vec<ProblemBody>,
}

#[derive(Deserialize)]
struct ProblemBody {
    row: u32,
    code: String,
}

impl PreviewBody {
    fn preview(self) -> ImportPreview {
        ImportPreview {
            rows: self.rows,
            ready: self.ready,
            missing_statuses: self.missing_statuses,
            can_create_statuses: self.can_create_statuses,
            unknown_people: self.unknown_people,
            unknown_sprints: self.unknown_sprints,
            unknown_versions: self.unknown_versions,
            ignored_columns: self.ignored_columns,
            problems: self
                .problems
                .into_iter()
                .map(|problem| ImportProblem {
                    row: problem.row,
                    code: problem.code,
                })
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct ReportBody {
    created: u32,
    failed: Vec<FailedRowBody>,
}

#[derive(Deserialize)]
struct FailedRowBody {
    row: u32,
    code: String,
    created: bool,
}

impl ReportBody {
    fn report(self) -> ImportReport {
        ImportReport {
            created: self.created,
            failed: self
                .failed
                .into_iter()
                .map(|failed| ImportFailure {
                    row: failed.row,
                    code: failed.code,
                    created: failed.created,
                })
                .collect(),
        }
    }
}

fn issue_type(name: &str) -> Result<IssueType, GatewayError> {
    match name {
        "epic" => Ok(IssueType::Epic),
        "story" => Ok(IssueType::Story),
        "task" => Ok(IssueType::Task),
        "bug" => Ok(IssueType::Bug),
        "subtask" => Ok(IssueType::Subtask),
        _ => Err(unreadable()),
    }
}

fn issue_type_text(issue_type: IssueType) -> &'static str {
    match issue_type {
        IssueType::Epic => "epic",
        IssueType::Story => "story",
        IssueType::Task => "task",
        IssueType::Bug => "bug",
        IssueType::Subtask => "subtask",
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The columns of the board (E5-5, D98), as the server writes them and
    /// as they are saved.
    #[test]
    fn reads_and_writes_the_columns_of_the_board() {
        let body = r#"{"statuses":[
            {"status_id":"a","name":"Uno","category":"to_do"},
            {"status_id":"b","name":"Dos","category":"done"}],
            "board":{"mode":"sprint","columns":[{"name":"Todo","statuses":["a","b"]}]},
            "default_done":"b"}"#;
        let workflow = read::<WorkflowBody>(body).unwrap().workflow().unwrap();
        let statuses = vec![StatusId("a".into()), StatusId("b".into())];
        assert_eq!(
            workflow.columns,
            vec![BoardColumn {
                name: "Todo".into(),
                statuses: statuses.clone(),
                wip_limit: None,
            }]
        );
        let drafts = [
            ColumnDraft {
                name: Some("Todo".into()),
                statuses,
                wip_limit: None,
            },
            ColumnDraft {
                name: None,
                statuses: vec![StatusId("c".into())],
                wip_limit: None,
            },
        ];
        assert_eq!(
            columns_body(&drafts[1..], &drafts),
            serde_json::json!({ "from": [{ "statuses": ["c"] }], "columns": [
                { "name": "Todo", "statuses": ["a", "b"] },
                { "statuses": ["c"] },
            ]})
        );
    }

    /// The limit of a column (E5-2, D99): read when it is there, written
    /// only when there is one.
    #[test]
    fn reads_and_writes_the_limit_of_a_column() {
        let body = r#"{"statuses":[
            {"status_id":"a","name":"Uno","category":"to_do"},
            {"status_id":"b","name":"Dos","category":"in_progress"},
            {"status_id":"c","name":"Tres","category":"done"}],
            "board":{"mode":"sprint","columns":[
                {"name":"Uno","statuses":["a"],"wip_limit":3},
                {"name":"Dos","statuses":["b"],"wip_limit":null},
                {"name":"Tres","statuses":["c"]}]},
            "default_done":"c"}"#;
        let workflow = read::<WorkflowBody>(body).unwrap().workflow().unwrap();
        let limits: Vec<_> = workflow.columns.iter().map(|c| c.wip_limit).collect();
        assert_eq!(limits, [Some(3), None, None]);
        let column = |id: &str, wip_limit| ColumnDraft {
            name: None,
            statuses: vec![StatusId(id.into())],
            wip_limit,
        };
        assert_eq!(
            columns_body(
                &[column("a", Some(3))],
                &[column("a", None), column("b", Some(999))]
            ),
            serde_json::json!({
                "from": [{ "statuses": ["a"], "wip_limit": 3 }],
                "columns": [{ "statuses": ["a"] }, { "statuses": ["b"], "wip_limit": 999 }],
            })
        );
    }

    /// How the board works (E5-3, D100), and the sprint of a neighbour in
    /// the rank of an issue: sent only when asked to.
    #[test]
    fn reads_and_writes_the_board_mode() {
        let body = |mode: &str| {
            format!(
                r#"{{"statuses":[{{"status_id":"a","name":"Uno","category":"done"}}],
                "board":{{"mode":"{mode}","columns":[]}},"default_done":"a"}}"#
            )
        };
        let mode = |text: &str| {
            read::<WorkflowBody>(&body(text))
                .and_then(WorkflowBody::workflow)
                .map(|workflow| workflow.mode)
        };
        assert_eq!(mode("sprint"), Ok(BoardMode::Sprint));
        assert_eq!(mode("kanban"), Ok(BoardMode::Kanban));
        assert_eq!(mode("scrumban"), Err(unreadable()));
        assert_eq!(
            mode_body(BoardMode::Kanban),
            serde_json::json!({ "mode": "kanban" })
        );
        assert_eq!(
            mode_body(BoardMode::Sprint),
            serde_json::json!({ "mode": "sprint" })
        );
        let after = Placement::After(IssueId("b".into()));
        assert_eq!(rank_body(&after, None), serde_json::json!({ "after": "b" }));
        assert_eq!(
            rank_body(&after, Some(None)),
            serde_json::json!({ "after": "b", "neighbour_sprint": null })
        );
        assert_eq!(
            rank_body(&Placement::Before(IssueId("b".into())), Some(Some("s"))),
            serde_json::json!({ "before": "b", "neighbour_sprint": "s" })
        );
    }

    #[test]
    fn the_activity_is_read_as_the_api_writes_it() {
        let page = read::<ActivityBody>(
            r#"{"entries":[
                {"event_id":"e2","actor_id":"a","occurred_at":"2026-12-29T10:01:00Z",
                 "kind":"issue_moved","issue_id":"i","issue_number":3,"from":"Por hacer","to":"Hecho"},
                {"event_id":"e1","actor_id":"a","occurred_at":"2026-12-29T10:00:00Z",
                 "kind":"project_created"}],"next":"e1"}"#,
        )
        .unwrap();
        assert_eq!(page.next.as_deref(), Some("e1"));
        let entries: Vec<_> = page
            .entries
            .into_iter()
            .map(|entry| entry.entry().unwrap())
            .collect();
        assert_eq!(entries[0].id, "e2");
        let Happened::ToIssue {
            issue,
            number,
            change,
        } = &entries[0].what
        else {
            panic!("a move is of an issue: {:?}", entries[0].what);
        };
        assert_eq!((issue.0.as_str(), *number), ("i", 3));
        assert_eq!(change.kind, IssueHistoryKind::Transitioned);
        assert_eq!(change.to_status_name.as_deref(), Some("Hecho"));
        assert_eq!(entries[1].what, Happened::ProjectCreated);
    }

    #[test]
    fn the_reports_are_read_as_the_api_writes_them() {
        let body = r#"{"sprints":[{"sprint_id":"s","name":"Sprint 1"}],
            "burndown":{"sprint_id":"s","name":"Sprint 1","end_date":"2027-01-08","closed_at":null,
                "steps":[{"at":"2026-12-29T10:00:00Z","issues":2,"points":5}]},
            "velocity":[{"sprint_id":"s","name":"Sprint 1",
                "committed":{"issues":2,"points":5},"completed":{"issues":1,"points":3}}],
            "distribution":{
                "by_status":[{"status_id":"t","name":"Hecho","category":"done","issues":1}],
                "by_assignee":[{"account_id":null,"open":1,"done":0}],
                "by_type":[{"type":"bug","open":0,"done":1}]}}"#;
        let reports = read::<ReportsBody>(body).unwrap().reports().unwrap();
        let burndown = reports.burndown.unwrap();
        assert_eq!(burndown.sprint, reports.sprints[0]);
        assert_eq!(burndown.steps[0].left.points, 5);
        assert_eq!(reports.velocity[0].completed.points, 3);
        assert_eq!(reports.by_status[0].group, StatusGroup::Done);
        assert_eq!(
            reports.by_assignee[0],
            (None, Progress { open: 1, done: 0 })
        );
        assert_eq!(reports.by_type[0].0, IssueType::Bug);
        // A kind of issue this page does not know is not made up.
        let unknown = body.replace("\"bug\"", "\"other\"");
        assert!(read::<ReportsBody>(&unknown).unwrap().reports().is_err());
    }

    #[test]
    fn the_api_is_on_the_page_origin_without_a_build_value() {
        assert_eq!(api_url("", "/me"), "/api/v1/me");
        assert_eq!(credentials(""), RequestCredentials::SameOrigin);
    }

    #[test]
    fn the_api_is_on_another_origin_with_the_cookie() {
        let origin = "https://api.example.com";
        assert_eq!(api_url(origin, "/me"), "https://api.example.com/api/v1/me");
        assert_eq!(
            api_url("https://api.example.com/", "/me"),
            "https://api.example.com/api/v1/me"
        );
        assert_eq!(credentials(origin), RequestCredentials::Include);
    }

    #[test]
    fn an_error_is_read_from_its_problem_details() {
        let body = r#"{"type":"about:blank","title":"Conflict","status":409,"code":"username_taken","request_id":"0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"}"#;
        let id = RequestId::parse("0193b8a2f1c47e3a9d2b5c6e8f0a1b2c");
        assert_eq!(
            error_of(body, 409, id),
            GatewayError::refused(409, "username_taken").with_request_id(id)
        );
    }

    #[test]
    fn the_status_comes_from_the_answer_not_from_the_body() {
        let body = r#"{"type":"about:blank","title":"Conflict","status":409,"code":"internal"}"#;
        assert_eq!(
            error_of(body, 500, None),
            GatewayError::refused(500, "internal")
        );
    }

    #[test]
    fn a_successful_answer_that_cannot_be_read_keeps_its_request_id() {
        let id = RequestId::parse("0193b8a2f1c47e3a9d2b5c6e8f0a1b2c");
        let decoded = decode_answer("<html>".to_owned(), id, |text| {
            read::<ServerBody>(&text).map(|body| body.founded)
        });
        assert_eq!(
            decoded,
            Err(GatewayError::refused(200, "unreadable_response").with_request_id(id))
        );
        assert_eq!(
            decode_answer(r#"{"founded":true}"#.to_owned(), id, |text| {
                read::<ServerBody>(&text).map(|body| body.founded)
            }),
            Ok(true)
        );
    }

    #[test]
    fn an_error_without_a_code_cannot_be_read() {
        let id = RequestId::parse("0193b8a2f1c47e3a9d2b5c6e8f0a1b2c");
        assert_eq!(
            error_of("", 502, id),
            GatewayError::refused(502, "unreadable_response").with_request_id(id)
        );
        assert_eq!(
            error_of(r#"{"error":{"code":"username_taken"}}"#, 409, None).code(),
            Some("unreadable_response")
        );
    }

    #[test]
    fn a_query_error_says_where_it_is() {
        let body = r#"{"status":422,"code":"query_unknown_field","position":4,"term":"prio"}"#;
        assert_eq!(
            error_of(body, 422, None),
            GatewayError::refused(422, "query_unknown_field").at(Some(4), Some("prio".to_owned()))
        );
    }

    #[test]
    fn the_query_of_a_search_is_percent_encoded() {
        assert_eq!(percent_encoded("a b&c=d#é~"), "a%20b%26c%3Dd%23%C3%A9~");
        let organization = OrganizationId("o".to_owned());
        let project = ProjectId("p".to_owned());
        assert_eq!(
            search_path(&organization, &project, "tipo = error", Language::English),
            "/organizations/o/projects/p/search?q=tipo%20%3D%20error&language=en"
        );
    }

    #[test]
    fn an_export_asks_for_the_query_its_words_and_its_separator() {
        let organization = OrganizationId("o".to_owned());
        let project = ProjectId("p".to_owned());
        assert_eq!(
            export_path(
                &organization,
                &project,
                "tipo = error",
                Language::Spanish,
                Separator::Semicolon
            ),
            "/organizations/o/projects/p/export?q=tipo%20%3D%20error&language=es&separator=semicolon"
        );
        assert_eq!(
            export_url(
                &organization,
                &project,
                "",
                Language::English,
                Separator::Comma
            ),
            "/api/v1/organizations/o/projects/p/export?q=&language=en&separator=comma"
        );
    }

    #[test]
    fn an_import_says_whether_it_applies_and_creates_statuses() {
        let organization = OrganizationId("o".to_owned());
        let project = ProjectId("p".to_owned());
        assert_eq!(
            import_path(&organization, &project, false, true),
            "/organizations/o/projects/p/import?apply=false&create_statuses=true"
        );
        assert_eq!(
            import_path(&organization, &project, true, false),
            "/organizations/o/projects/p/import?apply=true&create_statuses=false"
        );
    }

    #[test]
    fn a_look_at_a_file_is_read() {
        let body = r#"{"rows":3,"ready":2,"missing_statuses":["Revisión"],
            "can_create_statuses":true,"unknown_people":["ana"],
            "unknown_sprints":["Sprint 0"],"unknown_versions":["0.9"],
            "ignored_columns":["Watchers"],
            "problems":[{"row":4,"code":"issue_title_missing"}]}"#;
        let text = |text: &str| vec![text.to_owned()];
        assert_eq!(
            read::<PreviewBody>(body).map(PreviewBody::preview),
            Ok(ImportPreview {
                rows: 3,
                ready: 2,
                missing_statuses: text("Revisión"),
                can_create_statuses: true,
                unknown_people: text("ana"),
                unknown_sprints: text("Sprint 0"),
                unknown_versions: text("0.9"),
                ignored_columns: text("Watchers"),
                problems: vec![ImportProblem {
                    row: 4,
                    code: "issue_title_missing".to_owned(),
                }],
            })
        );
    }

    #[test]
    fn an_import_says_which_rows_failed_and_which_were_created_in_part() {
        let body = r#"{"created":2,"failed":[{"row":4,"code":"refused","created":true}]}"#;
        assert_eq!(
            read::<ReportBody>(body).map(ReportBody::report),
            Ok(ImportReport {
                created: 2,
                failed: vec![ImportFailure {
                    row: 4,
                    code: "refused".to_owned(),
                    created: true,
                }],
            })
        );
    }

    #[test]
    fn a_search_and_the_filters_are_read() {
        let found = read::<SearchBody>(r#"{"issue_ids":["b","a"],"query":"tipo = error"}"#)
            .map(SearchBody::result);
        assert_eq!(
            found,
            Ok(SearchResult {
                issue_ids: vec![IssueId("b".to_owned()), IssueId("a".to_owned())],
                query: "tipo = error".to_owned(),
            })
        );
        let body = r#"{"filter_id":"f","name":"Errores","query":"tipo = error",
            "columns":["key","updated"],"shared":true,"owner_id":"u","revision":3}"#;
        let filter = read::<FilterBody>(body).and_then(FilterBody::filter);
        assert_eq!(
            filter,
            Ok(SavedFilter {
                id: "f".to_owned(),
                name: "Errores".to_owned(),
                query: "tipo = error".to_owned(),
                columns: vec![Column::Key, Column::Updated],
                shared: true,
                owner: AccountId("u".to_owned()),
                revision: 3,
            })
        );
        let unknown = body.replace("updated", "colour");
        assert_eq!(
            read::<FilterBody>(&unknown).and_then(FilterBody::filter),
            Err(unreadable())
        );
    }

    #[test]
    fn a_change_of_many_sends_only_what_is_chosen_and_null_to_empty() {
        let issues = [IssueId("a".to_owned()), IssueId("b".to_owned())];
        let change = IssuesChange {
            assignee: Some(None),
            priority: Some(Some(Priority::High)),
            remove_labels: vec!["vieja".to_owned()],
            ..IssuesChange::default()
        };
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&changes_body(&issues, &change)).ok(),
            Some(serde_json::json!({
                "issue_ids": ["a", "b"],
                "change": {
                    "assignee_id": null,
                    "priority": "high",
                    "remove_labels": ["vieja"],
                },
            }))
        );
    }

    #[test]
    fn a_filter_is_sent_with_its_revision_only_when_saved_over() {
        let draft = FilterDraft {
            name: "Errores".to_owned(),
            query: "tipo = error".to_owned(),
            columns: vec![Column::Key],
            shared: false,
        };
        let sent = |revision| {
            serde_json::from_str::<serde_json::Value>(&filter_body(&draft, revision)).ok()
        };
        let new = serde_json::json!({
            "name": "Errores",
            "query": "tipo = error",
            "columns": ["key"],
            "shared": false,
        });
        let mut over = new.clone();
        over["revision"] = 2.into();
        assert_eq!(sent(None), Some(new));
        assert_eq!(sent(Some(2)), Some(over));
    }

    #[test]
    fn an_issue_says_who_reported_it_and_when_if_the_server_does() {
        let body = r#"{"issue_id":"i","key":"PC-1","number":1,"type":"task","title":"T",
            "status_id":"s","parent_id":null,"assignee_id":null,"priority":null,"points":null,
            "start_date":null,"due_date":null,"revision":1,"rank":"i",
            "reporter_id":"u","created_at":"2026-12-24T10:00:00Z",
            "updated_at":"2026-12-25T10:00:00Z"}"#;
        let said = read::<IssueBody>(body)
            .and_then(IssueBody::issue)
            .map(|issue| (issue.reporter, issue.created_at, issue.updated_at));
        assert_eq!(
            said,
            Ok((
                Some(AccountId("u".to_owned())),
                Some("2026-12-24T10:00:00Z".to_owned()),
                Some("2026-12-25T10:00:00Z".to_owned()),
            ))
        );
    }

    #[test]
    fn an_origin_without_a_scheme_is_not_accepted() {
        assert!(is_api_origin(""));
        assert!(is_api_origin("https://api.example.com"));
        assert!(is_api_origin("http://localhost:8080"));
        assert!(!is_api_origin("api.example.com"));
        assert!(!is_api_origin("/api"));
    }
}
